//! G2 BGM presence + ducking — mirror `audio_gates.gate_bgm`.
//! Presence (wav_corr template BGM, informatif) + ducking langsung
//! (mix penuh) + ducking diff (BGM-band) + ducking dinamis (gain BGM
//! per 0,5 dtk). Jumlah jendela dinamis DITURUNKAN dari spec
//! (bgm[0].dur // 30), BUKAN hardcode — lihat audio_gates.py.

use super::audio::{AudioCtx, SignalId, numpy_slice, wav_corr};
use super::report::{GateResult, check, margin_and, py_float_str, py_round, rel_ge};
use serde_json::json;

fn mean_slice(x: &[f64], a: i64, b: i64) -> f64 {
    let (s, e) = numpy_slice(x.len(), a, b);
    if s >= e {
        return f64::NAN; // np.mean([]) = nan (+ warning)
    }
    x[s..e].iter().sum::<f64>() / (e - s) as f64
}

fn mean_all(x: &[f64]) -> f64 {
    if x.is_empty() {
        return f64::NAN;
    }
    x.iter().sum::<f64>() / x.len() as f64
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

pub fn gate_bgm(ctx: &mut AudioCtx) -> Result<GateResult, String> {
    let spec = ctx.spec.clone();
    let duck = spec
        .ducking
        .as_ref()
        .ok_or("spec tidak punya field `ducking`")?;
    if spec.bgm.is_empty() {
        return Err("spec tidak punya field `bgm`".to_string());
    }
    let dec = ctx.decomp()?;
    let diff = dec.diff.clone();
    let mut checks = vec![];

    // --- presence: korelasi template BGM (dilaporkan; bukan penentu) ---
    for bgm in &spec.bgm {
        let tpath = ctx.template_path(&bgm.template);
        let tb = ctx.band(&SignalId::Path(tpath.clone()), bgm.band[0], bgm.band[1])?;
        let fb = ctx.band(&SignalId::F1, bgm.band[0], bgm.band[1])?;
        let (rf, lf) = wav_corr(&tb, &fb, bgm.start, bgm.dur);
        checks.push(check(
            &format!("BGM presence {}", bgm.name),
            None,
            vec![
                ("template_r_f1", json!(py_round(rf, 3))),
                ("template_lag_ms", json!(py_round(lf as f64 / 48.0, 1))),
            ],
        ));
    }

    // --- ducking langsung (mix penuh) + dari diff (pita bgm[0]) ---
    let (blo, bhi) = (spec.bgm[0].band[0], spec.bgm[0].band[1]);
    let (gap_f, voice_f) = (duck.gap_frames, duck.voice_frames);
    let ef1 = ctx.env(&SignalId::F1, blo, bhi)?;
    let gap = mean_slice(&ef1, gap_f[0], gap_f[1]);
    let voice = mean_slice(&ef1, voice_f[0], voice_f[1]);
    let direct_ratio = if voice > 0.0 { gap / voice } else { 0.0 };
    let ed = ctx.env(&SignalId::Diff, blo, bhi)?;
    let dgap = mean_slice(&ed, gap_f[0], gap_f[1]);
    let dvoice = mean_slice(&ed, voice_f[0], voice_f[1]);
    let diff_ratio = if dvoice > 0.0 { dgap / dvoice } else { 0.0 };

    // --- ducking DINAMIS: gain BGM per 0,5 dtk ---
    let spath = ctx.template_path(&duck.scheming_template);
    let bgm_t = ctx.decode(&spath)?;
    let n_win = spec.bgm[0].dur / 30;
    let mut gg: Vec<f64> = vec![];
    let mut vg: Vec<f64> = vec![];
    for w in 0..n_win {
        let s0 = (w * 24000) as usize;
        let s1 = ((w + 1) * 24000) as usize;
        let (ts, te) = numpy_slice(bgm_t.len(), s0 as i64, s1 as i64);
        let (ds, de) = numpy_slice(diff.len(), s0 as i64, s1 as i64);
        if te - ts != de - ds {
            return Err(format!(
                "ducking dinamis jendela {w}: panjang template {} != diff {} (Python: np.dot error)",
                te - ts,
                de - ds
            ));
        }
        let t: Vec<f64> = bgm_t[ts..te].iter().map(|&v| v as f64).collect();
        let d = &diff[ds..de];
        let tt = dot(&t, &t);
        let gw = if tt > 0.0 { dot(d, &t) / tt } else { 0.0 };
        if duck.gap_seconds[0] <= w as f64 * 0.5 && (w as f64 * 0.5) < duck.gap_seconds[1] {
            gg.push(gw);
        } else {
            vg.push(gw);
        }
    }
    let mean_gg = mean_all(&gg);
    let mean_vg = mean_all(&vg);
    let dyn_ratio = if !vg.is_empty() && mean_vg != 0.0 {
        mean_gg / mean_vg
    } else {
        0.0
    };

    checks.push(check(
        "Ducking langsung (mix, gap/voice) — informatif",
        None,
        vec![
            ("gap_rms", json!(py_round(gap, 4))),
            ("voice_rms", json!(py_round(voice, 4))),
            ("ratio", json!(py_round(direct_ratio, 2))),
            (
                "note",
                json!("dialog mendominasi pita di jendela voice; bukan penentu"),
            ),
        ],
    ));
    checks.push(check(
        "Ducking diff (BGM-band, gap/voice)",
        Some(diff_ratio > 1.0),
        vec![
            ("gap_rms", json!(py_round(dgap, 4))),
            ("voice_rms", json!(py_round(dvoice, 4))),
            ("ratio", json!(py_round(diff_ratio, 2))),
        ],
    ));
    checks.push(check(
        "Ducking dinamis (gain/0,5 dtk, gap/voice)",
        Some(dyn_ratio > duck.min_dynamic_ratio),
        vec![
            ("mean_gain_gap", json!(py_round(mean_gg, 3))),
            ("mean_gain_voice", json!(py_round(mean_vg, 3))),
            ("ratio", json!(py_round(dyn_ratio, 2))),
            ("target", json!(duck.min_dynamic_ratio)),
        ],
    ));
    let decisive: Vec<&serde_json::Value> = checks
        .iter()
        .filter(|c| matches!(c.get("ok"), Some(v) if !v.is_null()))
        .collect();
    let ok = decisive
        .iter()
        .all(|c| c.get("ok").and_then(|v| v.as_bool()).unwrap_or(false));
    // Margin (audit §7.2): min atas dua cek penentu — ducking diff
    // (ratio > 1,0) dan ducking dinamis (ratio > target).
    let margin = margin_and(
        rel_ge(diff_ratio, 1.0),
        rel_ge(dyn_ratio, duck.min_dynamic_ratio),
    );
    Ok(GateResult::new(
        "G2",
        "BGM presence + ducking",
        if ok { "PASS" } else { "FAIL" },
        format!(
            "ducking dinamis {:.2}x (target >{}x)",
            dyn_ratio,
            py_float_str(duck.min_dynamic_ratio)
        ),
        json!({"scheming_gain_stable": "lihat gain/0,5 dtk di checks"}),
        checks,
        vec!["Covert template r~0,01 di F1 MAUPUN v5 — korelasi langsung tenggelam oleh voice; bukti presence Covert adalah dekomposisi + ducking, bukan r.".to_string()],
    )
    .with_margin(Some(margin)))
}

//! Stage 3 — angka MENTAH (tanpa pembulatan) G1/G4 Rust.
//!
//! Pakai: cargo run --release --example probe_g1g4 -- <spec.json>
//! Membangun AudioCtx yang sama dengan gerbang native, lalu mencetak
//! intermediate G1 (gain/resid + per-SFX decomp peak/baseline/ratio
//! + template r) dan G4 (corr0 + xcorr lag/peak) TANPA pembulatan,
//! untuk dibandingkan dengan probe_g1g4_py.py. Bukan gerbang.

use clipvid::gates::audio::{AudioCtx, SignalId, numpy_slice, pearson, wav_corr};
use clipvid::gates::dominance::xcorr_lag;
use clipvid::gates::spec::GatesSpec;

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let spec = GatesSpec::load(std::path::Path::new(&args[1])).expect("baca spec");
    let mut ctx = AudioCtx::new(&spec).expect("AudioCtx");
    let dec = ctx.decomp().expect("decomp");
    let mut out = serde_json::json!({
        "spec": args[1],
        "decomp_gain": dec.gain,
        "decomp_resid": dec.resid_dialog_rms,
        "f1_rms": dec.f1_dialog_rms,
        "sfx": [],
    });
    let sfx_arr = out["sfx"].as_array_mut().unwrap();
    for sfx in &spec.sfx {
        let tpath = ctx.template_path(&sfx.template);
        let tsig = SignalId::Path(tpath.clone());
        let (lo, hi) = (sfx.band[0], sfx.band[1]);
        let (start, dur) = (sfx.start, sfx.dur);
        let te_full = ctx.env(&tsig, lo, hi).expect("env template");
        let de_full = ctx.env(&SignalId::Diff, lo, hi).expect("env diff");
        let te = {
            let (s, e) = numpy_slice(te_full.len(), 0, dur);
            &te_full[s..e]
        };
        let de = {
            let (s, e) = numpy_slice(de_full.len(), start, start + dur);
            &de_full[s..e]
        };
        let be = {
            let (s, e) = numpy_slice(
                de_full.len(),
                (start - 240).max(0),
                (start - 30).max(1),
            );
            &de_full[s..e]
        };
        let cd = pearson(te, de);
        let mut be_sorted: Vec<f64> = be.to_vec();
        let bmed = median(&mut be_sorted);
        let peak = de.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let ratio = if bmed > 0.0 { peak / bmed } else { 0.0 };
        let mut row = serde_json::json!({
            "name": sfx.name, "start": start,
            "decomp_env_r": cd, "decomp_peak": peak,
            "decomp_baseline": bmed, "decomp_peak_baseline": ratio,
        });
        if sfx.kind == "wav" {
            let tb = ctx.band(&tsig, lo, hi).expect("band template");
            let fb = ctx.band(&SignalId::F1, lo, hi).expect("band f1");
            let (rf, lf) = wav_corr(&tb, &fb, start, dur);
            row["template_r_f1"] = rf.into();
            row["template_lag"] = lf.into();
            if ctx.has_v5() {
                let vb = ctx.band(&SignalId::V5, lo, hi).expect("band v5");
                let (rv, _) = wav_corr(&tb, &vb, start, dur);
                row["template_r_v5"] = rv.into();
            }
        }
        sfx_arr.push(row);
    }
    // G4 mentah: corr0 + xcorr.
    let mut num = 0.0f64;
    let mut sum_x2 = 0.0f64;
    let mut sum_y2 = 0.0f64;
    for [a, b] in &spec.dominance_corr_windows_frames {
        let xs = (*a as usize * clipvid::gates::audio::SPF).min(ctx.f1.len());
        let xe = (*b as usize * clipvid::gates::audio::SPF).min(ctx.f1.len());
        let ys = (*a as usize * clipvid::gates::audio::SPF).min(ctx.raw.len());
        let ye = (*b as usize * clipvid::gates::audio::SPF).min(ctx.raw.len());
        let n = (xe - xs).min(ye - ys);
        for i in 0..n {
            let x = ctx.f1[xs + i] as f64;
            let y = ctx.raw[ys + i] as f64;
            num += x * y;
            sum_x2 += x * x;
            sum_y2 += y * y;
        }
    }
    out["corr0"] = (num / (sum_x2 * sum_y2).sqrt()).into();
    if ctx.has_v5() {
        let f1_lp = ctx.lowpass(&SignalId::F1, 2000).expect("lp f1");
        let v5_lp = ctx.lowpass(&SignalId::V5, 2000).expect("lp v5");
        let mut xc = vec![];
        for dom in &spec.dominance {
            let bnd = dom.boundary;
            let s1 = ((bnd - 30) * clipvid::gates::audio::SPF as i64).max(0) as usize;
            let s2 = v5_lp
                .len()
                .min(f1_lp.len())
                .min(((bnd + 30) * clipvid::gates::audio::SPF as i64) as usize);
            let (ms, peak) = xcorr_lag(&f1_lp[s1..s2], &v5_lp[s1..s2]);
            xc.push(serde_json::json!({"boundary": bnd, "lag_ms": ms, "peak": peak}));
        }
        out["xcorr"] = xc.into();
    }
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}

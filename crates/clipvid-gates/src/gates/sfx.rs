//! G1 SFX sync — mirror `audio_gates.gate_sfx`.
//!
//! Bukti gabungan template + dekomposisi. Dekomposisi (gain + diff +
//! resid) dipakai ulang dari `AudioCtx::decomp` (dihitung SEKALI,
//! dibagi G1/G2/G4). Per SFX: template wav (decode + cache per path —
//! `faaah_trim.wav` dipakai 5 SFX tapi di-decode 1x), `band()` via
//! sosfiltfilt Stage 2, `wav_corr` (lag-search ±480 sampel, step 48)
//! vs f1 DAN vs v5 (bila ada); kind 'env' (scratch): korelasi envelope
//! + kontrol window [start-300, ...].
//!
//! Quirk numpy yang DIREPLIKASI (bukan diperbaiki — Stage 2):
//! slice negatif -> kosong (via `numpy_slice`); `std==0` -> lewati
//! (di `wav_corr`); `np.corrcoef` atas slice kosong -> NaN (bukan
//! error); panjang tak sama -> error (gate ERROR, seperti Python).
//!
//! Titik paling sensitif suite: Faaah #3 (decomp_peak_baseline 1,37
//! vs ambang 1,25 di spec template — margin 0,12; di spec fixture
//! 1,26-1,27, margin 0,01-0,02). Rasio diukur persis; bila meleset
//! > 0,005 dari Python, itu sinyal investigasi, bukan toleransi.

use super::audio::{AudioCtx, SignalId, numpy_slice, pearson, wav_corr};
use super::report::{
    GateResult, margin_and, margin_or, py_round, rel_ge,
};
use serde_json::json;

/// Median ala `np.median` (rata-rata dua tengah bila n genap).
/// `v` diurutkan di tempat (salinan pemanggil).
fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Korelasi Pearson ala `np.corrcoef(a, b)[0, 1]` dengan semantik
/// numpy: slice kosong -> NaN; panjang tak sama (keduanya tak kosong)
/// -> Err (Python: ValueError -> gate ERROR).
fn corr_or_nan(a: &[f64], b: &[f64]) -> Result<f64, String> {
    if a.is_empty() || b.is_empty() {
        return Ok(f64::NAN);
    }
    if a.len() != b.len() {
        return Err(format!(
            "corrcoef: panjang tak sama {} vs {} (Python: ValueError)",
            a.len(),
            b.len()
        ));
    }
    Ok(pearson(a, b))
}

/// Slice 1-D gaya numpy atas `Vec<f64>` (indeks negatif, jepit, kosong).
fn slice_np(x: &[f64], start: i64, stop: i64) -> &[f64] {
    let (s, e) = numpy_slice(x.len(), start, stop);
    &x[s..e]
}

pub fn gate_sfx(ctx: &mut AudioCtx) -> Result<GateResult, String> {
    let spec = ctx.spec.clone();
    let dec = ctx.decomp()?;
    let gain = dec.gain;
    let resid = dec.resid_dialog_rms;
    let f1_rms = dec.f1_dialog_rms;
    let min_ratio = spec.sfx_decomp_min_peak_baseline;
    let mut checks = vec![];
    // Margin gerbang (audit §7.2): per SFX = max margin jalur OR
    // (template vs dekomposisi — gerbang lolos bila satu jalur lolos);
    // margin gerbang = min atas semua SFX.
    let mut gate_margin = f64::NAN;

    for sfx in &spec.sfx {
        let tpath = ctx.template_path(&sfx.template);
        let tsig = SignalId::Path(tpath.clone());
        let (lo, hi) = (sfx.band[0], sfx.band[1]);
        let (start, dur) = (sfx.start, sfx.dur);
        let tpl_ok: bool;
        // Diisi di kedua cabang (wav/env) sebelum dipakai — tanpa
        // nilai awal supaya compiler tidak mengeluh dead assignment.
        let tpl_margin: f64;
        let mut detail: Vec<(&str, serde_json::Value)> = vec![];
        if sfx.kind == "wav" {
            let tb = ctx.band(&tsig, lo, hi)?;
            let fb = ctx.band(&SignalId::F1, lo, hi)?;
            let (rf, lf) = wav_corr(&tb, &fb, start, dur);
            let (rv, _lv) = if ctx.has_v5() {
                let vb = ctx.band(&SignalId::V5, lo, hi)?;
                let (r, l) = wav_corr(&tb, &vb, start, dur);
                (Some(r), l)
            } else {
                (None, 0)
            };
            tpl_ok = rf > 0.3;
            tpl_margin = rel_ge(rf, 0.3);
            detail.push(("template_r_f1", json!(py_round(rf, 3))));
            detail.push((
                "template_r_v5",
                match rv {
                    Some(v) => json!(py_round(v, 3)),
                    None => json!(null),
                },
            ));
            detail.push(("template_lag_ms", json!(py_round(lf as f64 / 48.0, 1))));
        } else {
            // 'env' — scratch: korelasi envelope + kontrol.
            let te_full = ctx.env(&tsig, lo, hi)?;
            let ef_full = ctx.env(&SignalId::F1, lo, hi)?;
            let te = slice_np(&te_full, 0, dur);
            let ef = slice_np(&ef_full, start, start + dur);
            let ev = if ctx.has_v5() {
                let ev_full = ctx.env(&SignalId::V5, lo, hi)?;
                Some(slice_np(&ev_full, start, start + dur).to_vec())
            } else {
                None
            };
            let cf = slice_np(&ef_full, start - 300, start - 300 + dur);
            let rf = corr_or_nan(te, ef)?;
            let rv = match &ev {
                Some(v) => Some(corr_or_nan(te, v)?),
                None => None,
            };
            let rc = corr_or_nan(te, cf)?;
            tpl_ok = rf > 0.5 && rf > rc + 0.2;
            tpl_margin = margin_and(rel_ge(rf, 0.5), rel_ge(rf, rc + 0.2));
            detail.push(("template_env_r_f1", json!(py_round(rf, 3))));
            detail.push((
                "template_env_r_v5",
                match rv {
                    Some(v) => json!(py_round(v, 3)),
                    None => json!(null),
                },
            ));
            detail.push(("control_r", json!(py_round(rc, 3))));
        }
        // --- (b) dekomposisi: env template vs diff + peak/baseline ---
        let te_full = ctx.env(&tsig, lo, hi)?;
        let te = slice_np(&te_full, 0, dur);
        let de_full = ctx.env(&SignalId::Diff, lo, hi)?;
        let de = slice_np(&de_full, start, start + dur);
        // Python: be = env(diff)[max(0, start-240): max(1, start-30)].
        let be = slice_np(
            &de_full,
            (start - 240).max(0),
            (start - 30).max(1),
        );
        if de.is_empty() {
            return Err(format!(
                "SFX {}: env(diff)[{}:{}] kosong (Python: np.max([]) error)",
                sfx.name, start, start + dur
            ));
        }
        let cd = corr_or_nan(te, de)?;
        let mut be_sorted: Vec<f64> = be.to_vec();
        let bmed = median(&mut be_sorted);
        let peak = de.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let ratio = if bmed > 0.0 { peak / bmed } else { 0.0 };
        let dec_ok = ratio >= min_ratio;
        detail.push(("decomp_env_r", json!(py_round(cd, 3))));
        detail.push(("decomp_peak_baseline", json!(py_round(ratio, 2))));
        detail.push(("decomp_peak", json!(py_round(peak, 4))));
        detail.push(("decomp_baseline", json!(py_round(bmed, 4))));
        let ok = tpl_ok || dec_ok;
        let via = format!(
            "{}{}",
            if tpl_ok { "template" } else { "" },
            if dec_ok { "+decomp" } else { "" }
        );
        // Margin SFX ini: jalur OR — yang menentukan adalah jalur
        // yang (paling) lolos; bila dua-duanya gagal, yang paling
        // dekat dengan ambang (negatif terkecil magnitude-nya).
        gate_margin = margin_and(gate_margin, margin_or(tpl_margin, rel_ge(ratio, min_ratio)));
        let mut extra: Vec<(&str, serde_json::Value)> = vec![
            ("name", json!(sfx.name)),
            ("start_frame", json!(start)),
            ("ok", json!(ok)),
            ("via", json!(via)),
        ];
        extra.extend(detail);
        // `check()` menulis name+ok dulu — di sini urutan Python adalah
        // name, start_frame, ok, via, lalu detail; bangun manual.
        let mut m = serde_json::Map::new();
        for (k, v) in extra {
            m.insert(k.to_string(), v);
        }
        checks.push(serde_json::Value::Object(m));
    }
    let n_ok = checks
        .iter()
        .filter(|c| c.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
        .count();
    let total = checks.len();
    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G1",
        "SFX sync",
        if n_ok == total { "PASS" } else { "FAIL" },
        format!("{n_ok}/{total} SFX terbukti di frame yang benar"),
        json!({
            "decomp_gain_raw_to_f1": py_round(gain, 3),
            "decomp_resid_dialog_rms": py_round(resid, 4),
            "f1_dialog_rms": py_round(f1_rms, 4),
        }),
        checks,
        vec!["Template langsung gagal untuk SFX yang tenggelam di bawah dialog+BGM (scratch, Faaah) — itu keterbatasan metode, bukan cacat render; dekomposisi adalah buktinya.".to_string()],
    )
    .with_margin(margin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_matches_numpy() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
        assert!(median(&mut []).is_nan());
    }

    #[test]
    fn corr_or_nan_semantics() {
        // Kosong -> NaN (numpy: warning + nan, bukan error).
        assert!(corr_or_nan(&[], &[]).unwrap().is_nan());
        // Panjang tak sama -> Err (numpy: ValueError).
        assert!(corr_or_nan(&[1.0, 2.0], &[1.0]).is_err());
        // Identik -> 1.
        assert!((corr_or_nan(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.0]).unwrap() - 1.0).abs() < 1e-12);
    }
}

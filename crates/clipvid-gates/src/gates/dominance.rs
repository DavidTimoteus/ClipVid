//! G4 Dominance + A/V offset — mirror `audio_gates.gate_dominance`.
//!
//! Onset kata pertama tiap batas (REUSE `onset_rise`/`onset_of` yang
//! sama dengan G5 — bukan duplikat logika) + tol spec; korelasi
//! broadband dialog @ lag 0 (F1-vs-RAW, jendela
//! `dominance_corr_windows_frames`, normalisasi gabungan — reuse
//! `AudioCtx`); xcorr_lag F1-vs-v5 per jendela batas (lowpass 2000 via
//! SOS yang SUDAH dibake — `AudioCtx::lowpass`).
//!
//! xcorr: TANPA crate FFT (rustfft tidak ada di cache offline) dan
//! tanpa FFT hand-roll — korelasi LANGSUNG hanya di lag yang dibutuhkan
//! (±2880 sampel, O(n·lags) ≈ 2,8e8 operasi, ~0,5 dtk/jendela di
//! release). Ini EKSKAK sama dengan korelasi sirkular numpy karena
//! `nfft >= 2n-1` (zero-padding membunuh suku wrap-around):
//! `cc[l % nfft] = sum_n a[n]*b[n-l]` atas indeks valid — dibuktikan
//! atas 5 sinyal acak (lag identik, |Δpeak| ≤ 1,2e-16) + jendela nyata
//! kedua klip (lihat `work/stage3-xcorr-verify/`).
//!
//! Titik paling sensitif suite: Nenek corr0 0,914 vs min 0,9 (margin
//! 0,014 di spec/render kini; rencana lama 0,903/0,003 dari render
//! lama). corr0 dihitung f64 (numpy: dot float32) — selisih orde 1e-7,
//! dipantau harness (tol |Δr| ≤ 0,001).

use super::audio::{AudioCtx, SignalId, onset_of, onset_rise};
use super::report::{GateResult, check, margin_and, py_round, rel_ge};
use serde_json::json;

/// `C.xcorr_lag(a, b, max_ms=60, sr=48000)` — lag (ms) + peak korelasi
/// ternormalisasi. Korelasi langsung di lag ±2880 (== sirkular numpy,
/// lihat header modul). `a`, `b` panjang sama (jendela batas).
/// Mengembalikan (lag_ms, peak). Argmax pertama bila seri (np.argmax).
pub fn xcorr_lag(a: &[f64], b: &[f64]) -> (f64, f64) {
    const SR: f64 = 48000.0;
    const MAX_MS: i64 = 60;
    let n = a.len() as i64;
    debug_assert_eq!(a.len(), b.len());
    let m = MAX_MS * SR as i64 / 1000; // 2880
    let mut sum_a2 = 0.0f64;
    let mut sum_b2 = 0.0f64;
    for i in 0..a.len() {
        sum_a2 += a[i] * a[i];
        sum_b2 += b[i] * b[i];
    }
    let norm = (sum_a2 * sum_b2).sqrt();
    let mut best_val = f64::NEG_INFINITY;
    let mut best_lag = -m;
    for lag in -m..=m {
        // val(lag) = sum_n a[n]*b[n-lag], n di [max(0,lag), min(n, n+lag)).
        let n_lo = lag.max(0);
        let n_hi = (n + lag).min(n);
        let mut val = 0.0f64;
        let mut idx = n_lo;
        while idx < n_hi {
            val += a[idx as usize] * b[(idx - lag) as usize];
            idx += 1;
        }
        if val > best_val {
            best_val = val;
            best_lag = lag;
        }
    }
    let peak = if norm > 0.0 { best_val / norm } else { 0.0 };
    (best_lag as f64 / SR * 1000.0, peak)
}

pub fn gate_dominance(ctx: &mut AudioCtx) -> Result<GateResult, String> {
    let spec = ctx.spec.clone();
    let (rise_s, nf) = onset_rise(&ctx.f1);
    let mut checks = vec![];
    // Margin (audit §7.2): min atas semua cek penentu — onset tiap
    // batas ((tol - |d|)/tol) dan korelasi broadband ((corr0-min)/min).
    let mut gate_margin = f64::NAN;
    for dom in &spec.dominance {
        let w = ctx
            .words
            .iter()
            .find(|w| w.text == dom.first_word)
            .ok_or(format!(
                "G4: kata pertama \"{}\" tidak ada di words.js (Python: StopIteration)",
                dom.first_word
            ))?;
        let det = onset_of(&rise_s, nf, w.start);
        let d = det - w.start;
        // Margin onset: (tol - |d|) / tol — 1,0 bila onset tepat.
        gate_margin = margin_and(
            gate_margin,
            (dom.tol as f64 - d.abs() as f64) / (dom.tol as f64).max(1e-12),
        );
        checks.push(check(
            &format!("batas {}: \"{}\" onset", dom.boundary, dom.first_word),
            Some(d.abs() <= dom.tol),
            vec![
                ("detected_frame", json!(det)),
                ("delta_frames", json!(d)),
                ("tol_frames", json!(dom.tol)),
            ],
        ));
    }
    // xcorr F1-vs-v5 per jendela batas (LP 2 kHz) — dilewati bila tak ada v5.
    if ctx.has_v5() {
        let f1_lp = ctx.lowpass(&SignalId::F1, 2000)?;
        let v5_lp = ctx.lowpass(&SignalId::V5, 2000)?;
        for dom in &spec.dominance {
            let b = dom.boundary;
            let s1 = ((b - 30) * super::audio::SPF as i64).max(0) as usize;
            let s2 = (v5_lp.len())
                .min(f1_lp.len())
                .min(((b + 30) * super::audio::SPF as i64) as usize);
            let (ms, peak) = xcorr_lag(&f1_lp[s1..s2], &v5_lp[s1..s2]);
            checks.push(check(
                &format!("xcorr F1-vs-v5 jendela {}..{}f", b - 30, b + 30),
                None,
                vec![
                    ("lag_ms", json!(py_round(ms, 1))),
                    ("r", json!(py_round(peak, 3))),
                ],
            ));
        }
    }
    // Korelasi broadband dialog @ lag 0 (F1-vs-RAW), normalisasi gabungan.
    let mut num = 0.0f64;
    let mut sum_x2 = 0.0f64;
    let mut sum_y2 = 0.0f64;
    for [a, b] in &spec.dominance_corr_windows_frames {
        let xs = (*a as usize * super::audio::SPF).min(ctx.f1.len());
        let xe = (*b as usize * super::audio::SPF).min(ctx.f1.len());
        let ys = (*a as usize * super::audio::SPF).min(ctx.raw.len());
        let ye = (*b as usize * super::audio::SPF).min(ctx.raw.len());
        let n = (xe - xs).min(ye - ys);
        for i in 0..n {
            let x = ctx.f1[xs + i] as f64;
            let y = ctx.raw[ys + i] as f64;
            num += x * y;
            sum_x2 += x * x;
            sum_y2 += y * y;
        }
    }
    let corr0 = if sum_x2 > 0.0 && sum_y2 > 0.0 {
        num / (sum_x2 * sum_y2).sqrt()
    } else {
        0.0
    };
    gate_margin = margin_and(gate_margin, rel_ge(corr0, spec.dominance_corr0_min));
    checks.push(check(
        "Korelasi broadband dialog @ lag 0 (F1-vs-RAW)",
        Some(corr0 >= spec.dominance_corr0_min),
        vec![
            ("r", json!(py_round(corr0, 3))),
            ("min", json!(spec.dominance_corr0_min)),
        ],
    ));
    let decisive: Vec<&serde_json::Value> = checks
        .iter()
        .filter(|c| matches!(c.get("ok"), Some(v) if !v.is_null()))
        .collect();
    let n_ok = decisive
        .iter()
        .filter(|c| c.get("ok").and_then(|v| v.as_bool()).unwrap_or(false))
        .count();
    let ok = n_ok == decisive.len();
    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G4",
        "Dominance + A/V offset",
        if ok { "PASS" } else { "FAIL" },
        format!("{n_ok}/{} cek penentu lolos", decisive.len()),
        json!({}),
        checks,
        vec!["xcorr SELURUH klip -5,1 ms adalah artefak (outro + beda mix), BUKAN offset A/V — yang menentukan adalah korelasi dialog @ lag 0.".to_string()],
    )
    .with_margin(margin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xcorr_lag_matches_numpy_on_shifted_signal() {
        // Sinyal b = a digeser +100 sampel -> lag terbaik harus -100
        // sampel (b tertinggal) atau +100 menurut konvensi numpy;
        // yang dicek: |lag_ms| == 100/48 dan peak ~1.
        // (Nilai eksak numpy untuk kasus ini: lag -2.1 ms, r ~1 —
        // diverifikasi skrip Python work/stage3-xcorr-verify/.)
        let n = 48000usize;
        let a: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.01).sin()).collect();
        let mut b = vec![0.0f64; n];
        for i in 100..n {
            b[i] = a[i - 100];
        }
        let (ms, peak) = xcorr_lag(&a, &b);
        // b[n] = a[n-100] (b tertinggal 100 sampel) -> cc maksimal di
        // lag -100 sampel = -2.083 ms (terverifikasi numpy: -2.0833, r 0.998).
        assert!((ms - (-100.0 / 48.0)).abs() < 1e-9, "lag_ms {ms}");
        assert!(peak > 0.99, "peak {peak}");
        // Sinyal identik -> lag 0, peak 1.
        let (ms0, p0) = xcorr_lag(&a, &a);
        assert_eq!(ms0, 0.0);
        assert!((p0 - 1.0).abs() < 1e-12, "peak self {p0}");
    }
}

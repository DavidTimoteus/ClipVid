//! G3 Loudnorm — mirror `loudnorm_gate.gate_loudnorm` (Python).
//!
//! Kriteria PASS (sama persis — TIDAK dilonggarkan):
//! - Integrated loudness: target ± tol spec.
//! - True peak: TP ≤ max_tp spec.
//!
//! Minggu 5-A (roadmap §8.1): kedua angka kini diukur crate `ebur128`
//! native (lihat `loudness.rs`), BUKAN filter ffmpeg `ebur128` /
//! `loudnorm` single-pass. Parity terukur 7 Des 2026 pada 4 render
//! (Nyolong/Nenek/Bugatti/Freestyle P-7): ΔLUFS ≤ 0,06 vs `loudnorm
//! input_i`, ΔTP = 0,00 dB — ambang §8.1 (< 0,1 / < 0,1 dB) lolos
//! untuk LUFS **dan** true peak, jadi FFmpeg tidak dipertahankan
//! untuk TP. G3 kini memakai 1 invokasi ffmpeg (decode stereo untuk
//! crate), bukan 2 (filter ebur128 + loudnorm).
//!
//! Nama cek dipertahankan (`"Integrated loudness (ebur128)"`,
//! `"True peak (loudnorm input_tp)"`) karena `clipvid-cli/review.rs`
//! membaca G3 lewat nama cek itu — nilainya kini dari crate native,
//! sumbernya didokumentasikan di sini + di `loudness.rs`.
//! Blok bukti-silang `loudnorm single-pass` dihapus bersama
//! invokasinya; bukti silang yang menggantikannya adalah tes parity
//! `loudness::tests::parity_vs_ffmpeg_loudnorm` + tabel di `loudness.rs`.
//! LRA tetap informational (tanpa ambang, ok=None) — nilainya kini
//! dari crate (sama dengan `loudnorm input_lra` pada 3 dari 4 klip;
//! lihat `loudness.rs` untuk pengecualian Bugatti).

use super::loudness;
use super::report::{
    GateResult, check, margin_and, py_float_str, py_fmt2, py_round, rel_band, rel_le,
};
use super::spec::GatesSpec;
use serde_json::json;

pub fn gate_loudnorm(spec: &GatesSpec) -> Result<GateResult, String> {
    let ln = spec
        .loudnorm
        .as_ref()
        .ok_or("spec tidak punya field `loudnorm`")?;
    let m = loudness::measure_native(&spec.render).map_err(|e| {
        format!(
            "pengukuran loudness native gagal untuk {}: {e}",
            spec.render
        )
    })?;
    let integ = m.integrated_lufs;
    let tp = m.true_peak_dbtp;
    let lra = m.lra_lu;
    let mut checks = vec![];
    let mut notes = vec![];

    let ok_i = (integ - ln.target_lufs).abs() <= ln.tol;
    let ok_tp = tp <= ln.max_tp;

    checks.push(check(
        "Integrated loudness (ebur128)",
        Some(ok_i),
        vec![
            ("value_lufs", json!(py_round(integ, 2))),
            ("target", json!(ln.target_lufs)),
            ("tol", json!(ln.tol)),
        ],
    ));
    checks.push(check(
        "True peak (loudnorm input_tp)",
        Some(ok_tp),
        vec![
            ("value_dbtp", json!(py_round(tp, 2))),
            ("max", json!(ln.max_tp)),
        ],
    ));
    checks.push(check(
        "Loudness range (ebur128)",
        None,
        vec![("value_lu", json!(py_round(lra, 2)))],
    ));
    notes.push(
        "LUFS + true peak diukur crate ebur128 native (roadmap §8.1) — parity vs ffmpeg loudnorm: ΔLUFS ≤ 0,06, ΔTP 0,00 dB (4 render, 7 Des 2026)."
            .to_string(),
    );
    notes.push(
        "Kalibrasi master gain fframes tidak 1:1 (limiter -1 dBFS memangkas ~1,9 dB di gain 0) — selisih 0,3 LU dari target masih di dalam toleransi, tidak dikejar."
            .to_string(),
    );
    let ok = ok_i && ok_tp;
    // Margin (audit §7.2): min atas dua cek penentu — loudness dalam
    // pita target ± tol, dan true peak ≤ max.
    let margin = margin_and(
        rel_band(integ, ln.target_lufs, ln.tol),
        rel_le(tp, ln.max_tp),
    );
    // Summary Python: f"ebur128 {integ} LUFS, TP {tp} dBTP (target ...)"
    // — nilai native dibulatkan 2 desimal (seperti cetakan lama yang
    // berasal dari parse 0,1/2-desimal ffmpeg); tanpa ini summary
    // mencetak float penuh (-14.3356907...).
    let summary = format!(
        "ebur128 {} LUFS, TP {} dBTP (target {} ±{}, TP ≤ {})",
        py_fmt2(integ),
        py_fmt2(tp),
        py_float_str(ln.target_lufs),
        py_float_str(ln.tol),
        py_float_str(ln.max_tp)
    );
    let result = GateResult::new(
        "G3",
        "Loudnorm",
        if ok { "PASS" } else { "FAIL" },
        summary,
        json!({
            "ebur128": {
                "integrated": py_round(integ, 2),
                "true_peak": py_round(tp, 2),
                "lra": py_round(lra, 2),
                "source": "ebur128-native-0.1.11",
            },
            "loudnorm_single_pass": json!(null),
        }),
        checks,
        notes,
    )
    .with_margin(Some(margin));
    Ok(result)
}

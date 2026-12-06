//! G3 Loudnorm — mirror `loudnorm_gate.gate_loudnorm` (Python).
//!
//! Kriteria PASS (sama persis):
//! - Integrated loudness ebur128: target ± tol spec.
//! - True peak dari loudnorm single-pass `input_tp`: TP ≤ max_tp spec.
//! loudnorm input_i hanya bukti silang (bukan penentu).
//! Nol kode numerik — 100% ffmpeg (ebur128 + loudnorm), jadi angka
//! IDENTIK by construction selama parse-nya sama.

use super::ffmpeg;
use super::report::{
    GateResult, check, margin_and, py_fmt2, py_float_str, py_round, rel_band, rel_le,
};
use super::spec::GatesSpec;
use serde_json::json;

pub fn gate_loudnorm(spec: &GatesSpec) -> Result<GateResult, String> {
    let ln = spec
        .loudnorm
        .as_ref()
        .ok_or("spec tidak punya field `loudnorm`")?;
    let eb = ffmpeg::ebur128(&spec.render);
    let lnm = ffmpeg::loudnorm_measure(&spec.render, -14.0, -1.0, 11.0);
    let mut checks = vec![];
    let mut notes = vec![];

    if eb.is_none() && lnm.is_none() {
        return Ok(GateResult::new(
            "G3",
            "Loudnorm",
            "FAIL",
            "ebur128 + loudnorm gagal di-parse".to_string(),
            json!({}),
            vec![],
            vec!["ffmpeg -af ebur128 / loudnorm tidak menghasilkan ringkasan.".to_string()],
        )
        .with_band("kritis"));
    }

    let integ = eb
        .as_ref()
        .and_then(|e| e.get("integrated"))
        .and_then(|v| v.as_f64());
    let lra = eb
        .as_ref()
        .and_then(|e| e.get("lra"))
        .and_then(|v| v.as_f64());
    let tp = lnm
        .as_ref()
        .and_then(|l| l.get("input_tp"))
        .and_then(|v| v.as_f64());
    let ok_i = integ.map(|v| (v - ln.target_lufs).abs() <= ln.tol).unwrap_or(false);
    let ok_tp = tp.map(|v| v <= ln.max_tp).unwrap_or(false);

    checks.push(check(
        "Integrated loudness (ebur128)",
        Some(ok_i),
        vec![
            ("value_lufs", integ.map(serde_json::Value::from).unwrap_or(json!(null))),
            ("target", json!(ln.target_lufs)),
            ("tol", json!(ln.tol)),
        ],
    ));
    checks.push(check(
        "True peak (loudnorm input_tp)",
        Some(ok_tp),
        vec![
            ("value_dbtp", tp.map(serde_json::Value::from).unwrap_or(json!(null))),
            ("max", json!(ln.max_tp)),
        ],
    ));
    if let Some(l) = lra {
        checks.push(check(
            "Loudness range (ebur128)",
            None,
            vec![("value_lu", json!(py_round(l, 2)))],
        ));
    }
    if let Some(l) = &lnm {
        checks.push(check(
            "loudnorm single-pass (bukti silang)",
            None,
            vec![
                ("input_i", l["input_i"].clone()),
                ("input_tp", l["input_tp"].clone()),
                ("input_lra", l["input_lra"].clone()),
                ("target_offset", l["target_offset"].clone()),
            ],
        ));
        if let (Some(ii), Some(ig)) = (
            l.get("input_i").and_then(|v| v.as_f64()),
            integ,
        ) {
            if (ii - ig).abs() > 0.5 {
                notes.push(format!(
                    "PERHATIAN: loudnorm input_i {} berbeda {} LU dari ebur128 {} — seperti outlier Fase 0; yang menentukan tetap ebur128.",
                    py_float_str(ii),
                    py_fmt2((ii - ig).abs()),
                    py_float_str(ig)
                ));
            }
        }
    }
    notes.push(
        "Kalibrasi master gain fframes tidak 1:1 (limiter -1 dBFS memangkas ~1,9 dB di gain 0) — selisih 0,3 LU dari target masih di dalam toleransi, tidak dikejar."
            .to_string(),
    );
    let ok = ok_i && ok_tp;
    // Margin (audit §7.2): min atas dua cek penentu — loudness dalam
    // pita target ± tol, dan true peak ≤ max. Bila parse gagal (None),
    // margin ikut None dan band kritis (gerbang sudah FAIL).
    let margin = match (integ, tp) {
        (Some(v), Some(t)) => Some(margin_and(
            rel_band(v, ln.target_lufs, ln.tol),
            rel_le(t, ln.max_tp),
        )),
        _ => None,
    };
    let margin_band = if margin.is_none() {
        Some("kritis".to_string())
    } else {
        None
    };
    // Summary Python: f"ebur128 {integ} LUFS, TP {tp} dBTP (target ...)"
    // — None dicetak "None" bila parse gagal.
    let integ_s = integ.map(py_float_str).unwrap_or_else(|| "None".to_string());
    let tp_s = tp.map(py_float_str).unwrap_or_else(|| "None".to_string());
    let summary = format!(
        "ebur128 {integ_s} LUFS, TP {tp_s} dBTP (target {} ±{}, TP ≤ {})",
        py_float_str(ln.target_lufs),
        py_float_str(ln.tol),
        py_float_str(ln.max_tp)
    );
    let mut result = GateResult::new(
        "G3",
        "Loudnorm",
        if ok { "PASS" } else { "FAIL" },
        summary,
        json!({
            "ebur128": eb.unwrap_or(json!(null)),
            "loudnorm_single_pass": lnm.unwrap_or(json!(null)),
        }),
        checks,
        notes,
    )
    .with_margin(margin);
    if let Some(b) = margin_band {
        result = result.with_band(&b);
    }
    Ok(result)
}

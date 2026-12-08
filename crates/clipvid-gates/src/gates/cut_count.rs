//! G6 CUT COUNT — mirror `video_gates.gate_cut_count` (Python).
//! blackdetect default, 0 segmen = PASS. Nol kode numerik — 100% ffmpeg.

use super::ffmpeg;
use super::report::{GateResult, check};
use super::spec::GatesSpec;
use serde_json::json;

pub fn gate_cut_count(spec: &GatesSpec) -> Result<GateResult, String> {
    let segs = ffmpeg::blackdetect(&spec.render)?;
    let ok = segs.is_empty();
    let segs_json: Vec<serde_json::Value> = segs.iter().map(|(s, e, d)| json!([s, e, d])).collect();
    // Gerbang biner (0 segmen = PASS, tidak ada ambang numerik):
    // margin None, band dari status (audit §7.2).
    Ok(GateResult::new(
        "G6",
        "CUT COUNT",
        if ok { "PASS" } else { "FAIL" },
        format!("{} segmen hitam (blackdetect default)", segs.len()),
        json!({ "black_segments": segs_json }),
        vec![check(
            "segmen hitam",
            Some(ok),
            vec![("count", json!(segs.len()))],
        )],
        vec![
            "blackdetect=d=0.1 default + -an (pic_th BUKAN ambang piksel — pelajaran 1 Des)."
                .to_string(),
        ],
    )
    .with_band(if ok { "aman" } else { "kritis" }))
}

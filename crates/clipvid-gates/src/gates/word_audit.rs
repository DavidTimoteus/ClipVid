//! G5 Word audit — mirror `audio_gates.gate_word_audit`.
//! Onset max-rise tiap kata (VTT) vs timing kata; PASS bila jumlah kata
//! dalam ±tol >= min_count spec. Semua delta_frames HARUS identik
//! dengan Python (onset ±0 frame, §3.1).

use super::audio::{AudioCtx, onset_of, onset_rise};
use super::report::{GateResult, check, rel_ge};
use serde_json::json;

pub fn gate_word_audit(ctx: &mut AudioCtx) -> Result<GateResult, String> {
    let wa = ctx
        .spec
        .word_audit
        .as_ref()
        .ok_or("spec tidak punya field `word_audit`")?;
    let (rise_s, nf) = onset_rise(&ctx.f1);
    let tol = wa.tol_frames;
    let mut ok_n = 0usize;
    let mut flags = vec![];
    for w in &ctx.words {
        let det = onset_of(&rise_s, nf, w.start);
        let d = det - w.start;
        if d.abs() <= tol {
            ok_n += 1;
        } else {
            flags.push(json!({"word": w.text, "delta_frames": d}));
        }
    }
    let total = ctx.words.len();
    let passed = ok_n as i64 >= wa.min_count;
    // Margin (audit §7.2): (kata lolos - min_count) / min_count.
    let margin = rel_ge(ok_n as f64, wa.min_count as f64);
    Ok(GateResult::new(
        "G5",
        "Word audit",
        if passed { "PASS" } else { "FAIL" },
        format!(
            "{ok_n}/{total} kata dalam ±{tol}f (band v5: {}/{total})",
            wa.min_count
        ),
        json!({"flags": flags}),
        vec![check(
            "kata dalam toleransi",
            Some(passed),
            vec![
                ("count", json!(ok_n)),
                ("total", json!(total)),
                ("min_count", json!(wa.min_count)),
            ],
        )],
        vec!["Flag yang tersisa sejenis artefak metode (kata tengah kalimat, serangan lembut) — sama polanya di v5.".to_string()],
    )
    .with_margin(Some(margin)))
}

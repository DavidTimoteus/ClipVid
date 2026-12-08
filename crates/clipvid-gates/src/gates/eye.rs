//! G9 Eye-check — mirror `eye_gate.gate_eye_check` (Python).
//! Probe angka tiap frame (luma full + crop gameplay) + contact sheet
//! 4x3. PASS = semua probe angka lolos. `eye_check_human_required: true`
//! SELALU — verdict final tetap mata manusia (aturan Motion Klip).

use super::FrameCache;
use super::pixels::{contact_sheet, frame_luma, load_rgb};
use super::report::{GateResult, check, margin_and, py_round, rel_ge};
use super::spec::GatesSpec;
use serde_json::json;
use std::path::PathBuf;

pub fn gate_eye_check(
    spec: &GatesSpec,
    frames: &FrameCache,
    workdir: &std::path::Path,
) -> Result<GateResult, String> {
    let eye = spec
        .eye_check
        .as_ref()
        .ok_or("spec tidak punya field `eye_check`")?;
    let crop = spec
        .probes
        .as_ref()
        .ok_or("spec tidak punya field `probes`")?
        .crop_final;
    let mut checks = vec![];
    let mut n_ok = 0usize;
    let mut thumbs = vec![];
    let mut frame_paths: Vec<String> = vec![];
    // Margin (audit §7.2): min atas semua frame probe — pre-outro:
    // full dan gameplay vs ambang masing-masing; outro: full vs ambang.
    let mut gate_margin = f64::NAN;
    for f in &eye.frames {
        let path = frames
            .get(f)
            .ok_or(format!("frame eye {f} tidak ada di cache ekstraksi"))?;
        let img = load_rgb(path)?;
        let full = frame_luma(&img, None);
        let game = frame_luma(&img, Some(crop));
        // Frame pre-outro TIDAK BOLEH hitam; frame outro boleh gelap
        // (fade-in dari hitam) tapi tidak boleh 0 total setelah 800.
        let ok = if *f < spec.outro_start {
            full > eye.min_full_luma_pre_outro && game > eye.min_game_luma
        } else {
            full > eye.min_full_luma_outro
        };
        let frame_margin = if *f < spec.outro_start {
            margin_and(
                rel_ge(full, eye.min_full_luma_pre_outro),
                rel_ge(game, eye.min_game_luma),
            )
        } else {
            rel_ge(full, eye.min_full_luma_outro)
        };
        gate_margin = margin_and(gate_margin, frame_margin);
        n_ok += ok as usize;
        checks.push(check(
            &format!("frame {f}"),
            Some(ok),
            vec![
                ("full_luma", json!(py_round(full, 1))),
                ("gameplay_crop_luma", json!(py_round(game, 1))),
            ],
        ));
        thumbs.push(img);
        frame_paths.push(path.to_string_lossy().to_string());
    }
    // Contact sheet 4 kolom x 3 baris (thumbnail 270x480).
    // Python: sheet_path = <workdir>/eye_contact_sheet.jpg.
    let sheet_path: PathBuf = workdir.join("eye_contact_sheet.jpg");
    contact_sheet(&thumbs, &sheet_path)?;
    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G9",
        "Eye-check (probe otomatis + daftar mata)",
        if n_ok == checks.len() { "PASS" } else { "FAIL" },
        format!(
            "{n_ok}/{} frame lolos probe angka; mata manusia tetap wajib melihat contact sheet",
            checks.len()
        ),
        json!({
            "contact_sheet": sheet_path.to_string_lossy(),
            "frames": frame_paths,
            "eye_check_human_required": true,
        }),
        checks,
        vec!["Probe angka TIDAK menggantikan mata: lubang hitam Fase 1 ketemu justru karena mata melihat f500 — probe ini hanya jaring pengaman pertama.".to_string()],
    )
    .with_margin(margin))
}

/// Frame-frame yang dibutuhkan G9 (untuk ekstraksi terstruktur).
pub fn needed_frames(spec: &GatesSpec) -> Vec<i64> {
    spec.eye_check
        .as_ref()
        .map(|e| e.frames.clone())
        .unwrap_or_default()
}

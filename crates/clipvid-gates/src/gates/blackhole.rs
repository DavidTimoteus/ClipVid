//! G6b Regresi lubang-hitam — mirror `blackhole_gate.gate_blackhole`.
//! Untuk tiap batas dissolve: sample tiap frame di jendela [B-30, B+30],
//! ukur luma crop gameplay + luma full-frame. FAIL bila satu frame pun
//! di bawah ambang absolut spec. Ambang absolut (bukan relatif).

use super::FrameCache;
use super::pixels::{frame_luma, load_rgb};
use super::report::{GateResult, check, margin_and, py_round, rel_ge};
use super::spec::GatesSpec;
use serde_json::json;

pub fn gate_blackhole(spec: &GatesSpec, frames: &FrameCache) -> Result<GateResult, String> {
    let dis = spec
        .dissolve
        .as_ref()
        .ok_or("spec tidak punya field `dissolve`")?;
    let crop = spec
        .probes
        .as_ref()
        .ok_or("spec tidak punya field `probes`")?
        .crop_final;
    let mut checks = vec![];
    // worst: mirror Python — game/frame/boundary hanya di-update bila
    // game membaik (strict <); full hanya nilainya (tanpa frame).
    let mut worst_game: f64 = 255.0;
    let mut worst_full: f64 = 255.0;
    let mut worst_frame: Option<i64> = None;
    let mut worst_boundary: Option<i64> = None;
    let mut n_fail = 0usize;
    for b in &dis.boundaries {
        let lo = (*b - dis.half_window).max(0);
        let hi = (*b + dis.half_window).min(spec.total_frames - 1);
        let mut idxs: Vec<i64> = (lo..=hi).step_by(dis.step.max(1) as usize).collect();
        if !idxs.contains(b) {
            idxs.push(*b);
        }
        idxs.sort_unstable();
        for f in idxs {
            let path = frames
                .get(&f)
                .ok_or(format!("frame dissolve {f} tidak ada di cache ekstraksi"))?;
            let img = load_rgb(path)?;
            let game = frame_luma(&img, Some(crop));
            let full = frame_luma(&img, None);
            if game < worst_game {
                worst_game = game;
                worst_frame = Some(f);
                worst_boundary = Some(*b);
            }
            if full < worst_full {
                worst_full = full;
            }
            let ok = game >= dis.min_game_luma_f64() && full >= dis.min_full_luma_f64();
            if !ok {
                n_fail += 1;
            }
            checks.push(check(
                &format!("dissolve {b}: frame {f}"),
                Some(ok),
                vec![
                    ("gameplay_crop_luma", json!(py_round(game, 1))),
                    ("full_luma", json!(py_round(full, 1))),
                    ("min_game_luma", dis.min_game_luma.clone()),
                    ("min_full_luma", dis.min_full_luma.clone()),
                ],
            ));
        }
    }
    let passed = n_fail == 0;
    // Margin (audit §7.2): min atas luma gameplay terburuk vs ambang
    // dan luma full terburuk vs ambang.
    let margin = margin_and(
        rel_ge(worst_game, dis.min_game_luma_f64()),
        rel_ge(worst_full, dis.min_full_luma_f64()),
    );
    Ok(GateResult::new(
        "G6b",
        "Regresi lubang-hitam (dissolve)",
        if passed { "PASS" } else { "FAIL" },
        if passed {
            "tidak ada frame hitam di jendela dissolve".to_string()
        } else {
            format!("{n_fail} frame hitam di jendela dissolve")
        },
        json!({
            "worst_frame": {
                "game": worst_game,
                "full": worst_full,
                "frame": worst_frame,
                "boundary": worst_boundary,
            },
            "boundaries": dis.boundaries,
            "half_window": dis.half_window,
        }),
        checks,
        vec!["Ambang absolut (bukan relatif): dissolve benar antara dua scene terang tidak pernah menghasilkan frame hampir-hitam.".to_string()],
    )
    .with_margin(Some(margin)))
}

/// Frame-frame yang dibutuhkan G6b (untuk ekstraksi terstruktur).
/// Mirror logika idxs Python per boundary (range step + boundary).
pub fn needed_frames(spec: &GatesSpec) -> Vec<i64> {
    let mut out = vec![];
    if let Some(dis) = &spec.dissolve {
        for b in &dis.boundaries {
            let lo = (*b - dis.half_window).max(0);
            let hi = (*b + dis.half_window).min(spec.total_frames - 1);
            let mut idxs: Vec<i64> = (lo..=hi).step_by(dis.step.max(1) as usize).collect();
            if !idxs.contains(b) {
                idxs.push(*b);
            }
            out.extend(idxs);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

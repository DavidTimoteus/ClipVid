//! G10 Outro residue — mirror `video_gates.gate_outro` (Python).
//! Biru outro HARUS 0 sebelum outro_start dan ADA sesudahnya.
//! Fraksi biru = piksel di band bawah im[1750:1920] dengan B > R+30 & B > 80.

use super::FrameCache;
use super::pixels::{frac_where, load_rgb};
use super::report::{GateResult, check, margin_and, py_round, rel_ge, rel_le};
use super::spec::GatesSpec;
use serde_json::json;

pub fn gate_outro(spec: &GatesSpec, frames: &FrameCache) -> Result<GateResult, String> {
    let out = spec
        .outro
        .as_ref()
        .ok_or("spec tidak punya field `outro`")?;
    let mut checks = vec![];
    let mut n_ok = 0usize;
    // Margin (audit §7.2): per frame — bila outro diharapkan ADA:
    // (fraksi - min)/min; bila diharapkan TIDAK ADA: (min - fraksi)/min.
    // Margin gerbang = min atas semua frame.
    let mut gate_margin = f64::NAN;
    for f in &out.frames {
        let path = frames
            .get(f)
            .ok_or(format!("frame outro {f} tidak ada di cache ekstraksi"))?;
        let img = load_rgb(path)?;
        let b = frac_where(&img, 1750, 1920, 0, img.width() as i64, |r, _g, b| {
            (b as i32) > (r as i32) + 30 && b > 80
        });
        let expect = *f >= spec.outro_start;
        let ok = (b > out.min_blue_frac) == expect;
        let frame_margin = if expect {
            rel_ge(b, out.min_blue_frac)
        } else {
            rel_le(b, out.min_blue_frac)
        };
        gate_margin = margin_and(gate_margin, frame_margin);
        n_ok += ok as usize;
        checks.push(check(
            &format!("frame {f}"),
            Some(ok),
            vec![
                ("outro_blue_frac", json!(py_round(b, 3))),
                ("expected", json!(if expect { "ADA" } else { "TIDAK ADA" })),
            ],
        ));
    }
    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G10",
        "Outro residue",
        if n_ok == checks.len() { "PASS" } else { "FAIL" },
        format!("{n_ok}/{} frame outro benar", checks.len()),
        json!({}),
        checks,
        vec!["Frame 780 TIDAK dicek — outro fade-in dari hitam (v5 f780 juga 0,000).".to_string()],
    )
    .with_margin(margin))
}

/// Frame-frame yang dibutuhkan G10 (untuk ekstraksi terstruktur).
pub fn needed_frames(spec: &GatesSpec) -> Vec<i64> {
    spec.outro
        .as_ref()
        .map(|o| o.frames.clone())
        .unwrap_or_default()
}

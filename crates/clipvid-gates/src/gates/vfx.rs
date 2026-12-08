//! G8 VFX presence — mirror `video_gates.gate_vfx` (Python).
//! Pixel check di frame final asli: sticker merah, cash-pop emas,
//! badge hijau, gold flash luma lift (mask lingkaran np.mgrid).

use super::FrameCache;
use super::pixels::{circle_luma, frac_where, load_rgb};
use super::report::{GateResult, check, margin_and, py_round, rel_ge};
use super::spec::GatesSpec;
use serde_json::json;
use std::collections::BTreeSet;

pub fn gate_vfx(spec: &GatesSpec, frames: &FrameCache) -> Result<GateResult, String> {
    let vfx = spec.vfx.as_ref().ok_or("spec tidak punya field `vfx`")?;
    let mut checks = vec![];
    let mut n_ok = 0usize;
    // Margin (audit §7.2): min atas semua cek (fraksi warna/lift vs
    // ambang masing-masing).
    let mut gate_margin = f64::NAN;

    for s in &vfx.stickers {
        let (x, y, pop) = (s[0], s[1], s[2]);
        let path = frames.get(&(pop + 10)).ok_or(format!(
            "frame sticker {} tidak ada di cache ekstraksi",
            pop + 10
        ))?;
        let img = load_rgb(path)?;
        let red = frac_where(&img, y, y + 92, x, x + 279, |r, g, b| {
            r > 180 && g < 80 && b < 80
        });
        let ok = red > vfx.sticker_min_red;
        n_ok += ok as usize;
        gate_margin = margin_and(gate_margin, rel_ge(red, vfx.sticker_min_red));
        checks.push(check(
            &format!("sticker ({x},{y}) pop {pop}"),
            Some(ok),
            vec![
                ("red_frac", json!(py_round(red, 3))),
                ("min", json!(vfx.sticker_min_red)),
            ],
        ));
    }
    if let Some(cp) = &vfx.cash_pop {
        let path = frames.get(&cp.frame).ok_or(format!(
            "frame cash-pop {} tidak ada di cache ekstraksi",
            cp.frame
        ))?;
        let img = load_rgb(path)?;
        let [y0, y1, x0, x1] = cp.box_;
        let gold = frac_where(&img, y0, y1, x0, x1, |r, g, b| {
            r > 200 && g > 180 && b < 100
        });
        let ok = gold > cp.min_frac;
        n_ok += ok as usize;
        gate_margin = margin_and(gate_margin, rel_ge(gold, cp.min_frac));
        checks.push(check(
            &format!("cash-pop f{}", cp.frame),
            Some(ok),
            vec![
                ("gold_frac", json!(py_round(gold, 3))),
                ("min", json!(cp.min_frac)),
            ],
        ));
    }
    if let Some(bd) = &vfx.badge {
        let path = frames.get(&bd.frame).ok_or(format!(
            "frame badge {} tidak ada di cache ekstraksi",
            bd.frame
        ))?;
        let img = load_rgb(path)?;
        let [y0, y1, x0, x1] = bd.box_;
        let grn = frac_where(&img, y0, y1, x0, x1, |r, g, b| {
            r < 100 && g > 180 && b < 150
        });
        let ok = grn > bd.min_frac;
        n_ok += ok as usize;
        gate_margin = margin_and(gate_margin, rel_ge(grn, bd.min_frac));
        checks.push(check(
            &format!("badge f{}", bd.frame),
            Some(ok),
            vec![
                ("green_frac", json!(py_round(grn, 3))),
                ("min", json!(bd.min_frac)),
            ],
        ));
    }
    if let Some(fl) = &vfx.flash {
        let p0 = frames.get(&fl.f0).ok_or(format!(
            "frame flash f0 {} tidak ada di cache ekstraksi",
            fl.f0
        ))?;
        let p1 = frames.get(&fl.f1).ok_or(format!(
            "frame flash f1 {} tidak ada di cache ekstraksi",
            fl.f1
        ))?;
        let a0 = load_rgb(p0)?;
        let a1 = load_rgb(p1)?;
        // np.mgrid[0:1920, 0:1080]: yy=baris, xx=kolom; center=[cx, cy].
        let [cx, cy] = fl.center;
        let lift = circle_luma(&a1, cx, cy, fl.radius) - circle_luma(&a0, cx, cy, fl.radius);
        let ok = lift > fl.min_lift;
        n_ok += ok as usize;
        gate_margin = margin_and(gate_margin, rel_ge(lift, fl.min_lift));
        checks.push(check(
            "gold flash luma lift",
            Some(ok),
            vec![
                ("lift", json!(py_round(lift, 2))),
                ("min", json!(fl.min_lift)),
                ("frames", json!([fl.f0, fl.f1])),
            ],
        ));
    }

    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G8",
        "VFX presence",
        if n_ok == checks.len() { "PASS" } else { "FAIL" },
        format!("{n_ok}/{} cek VFX lolos", checks.len()),
        json!({}),
        checks,
        vec![],
    )
    .with_margin(margin))
}

/// Frame-frame yang dibutuhkan G8 (untuk ekstraksi terstruktur).
/// Mirror `need` di Python: pop+10 per sticker + frame cash_pop/badge +
/// f0/f1 flash (set, diurutkan di ekstraksi).
pub fn needed_frames(spec: &GatesSpec) -> Vec<i64> {
    let mut need = BTreeSet::new();
    if let Some(vfx) = &spec.vfx {
        for s in &vfx.stickers {
            need.insert(s[2] + 10);
        }
        if let Some(cp) = &vfx.cash_pop {
            need.insert(cp.frame);
        }
        if let Some(bd) = &vfx.badge {
            need.insert(bd.frame);
        }
        if let Some(fl) = &vfx.flash {
            need.insert(fl.f0);
            need.insert(fl.f1);
        }
    }
    need.into_iter().collect()
}

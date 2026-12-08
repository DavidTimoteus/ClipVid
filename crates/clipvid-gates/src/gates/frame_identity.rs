//! G7 Frame identity — mirror `video_gates.gate_frame_identity`.
//!
//! Probe clip→VOD (segments), frame VOD (cache legacy bila ada, kalau
//! tidak ekstraksi dari VOD) + frame render + frame referensi v5_final
//! (boleh null); crop final vs crop src, resize crop src ke
//! `probe.resize` dengan resize Lanczos KOMPA TIBEL-PIL
//! (`pixels::resize_lanczos_pil` — BUKAN crate `image` Lanczos3; lihat
//! catatan drift di pixels.rs), mean|diff| + Pearson r; penengah
//! referensi bila direct gagal (dv < max_diff DAN r < arbiter_max_r).
//!
//! Ekstraksi frame dilakukan runner (union render + v5 + src); modul
//! ini hanya menghitung dari map frame yang sudah ada. Frame render
//! (fin) diambil dari cache ekstraksi gabungan (`all_*`, byte-identik
//! dengan ekstraksi per-gerbang Python — Stage 1).

use super::FrameCache;
use super::pixels::{crop_gray, load_luma, probe_luma_diff, resize_lanczos_pil};
use super::report::{GateResult, check, margin_and, margin_or, py_round, rel_le};
use super::spec::GatesSpec;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Clip frame -> detik VOD (mirror `clip_to_vod` Python).
pub fn clip_to_vod(spec: &GatesSpec, clip: i64) -> Option<f64> {
    for [cs, ce, vs] in &spec.segments {
        if (*cs as i64) <= clip && (clip as f64) < *ce {
            return Some(vs + (clip as f64 - *cs) / 60.0);
        }
    }
    None
}

/// Indeks frame VOD untuk tiap probe point (mirror Python:
/// `int(round(clip_to_vod(c) * 60))`).
pub fn vod_idxs(spec: &GatesSpec) -> Result<Vec<i64>, String> {
    let probes = spec
        .probes
        .as_ref()
        .ok_or("spec tidak punya field `probes`")?;
    let mut out = vec![];
    for c in &probes.points {
        let v = clip_to_vod(spec, *c).ok_or(format!("probe clip {c} di luar segmen (segments)"))?;
        out.push((v * 60.0).round() as i64);
    }
    Ok(out)
}

/// Frame render yang dibutuhkan G7 (untuk ekstraksi gabungan runner).
pub fn needed_frames(spec: &GatesSpec) -> Vec<i64> {
    spec.probes
        .as_ref()
        .map(|p| p.points.clone())
        .unwrap_or_default()
}

/// Path frame src dari cache legacy (`src_frame_cache`), bila SEMUA
/// file ada — mirror logika Python (`src = {...}` bila lengkap).
/// Mengembalikan None bila cache tidak lengkap (runner mengekstrak
/// dari VOD).
pub fn legacy_src_paths(spec: &GatesSpec) -> Option<BTreeMap<i64, PathBuf>> {
    let legacy = spec.src_frame_cache.as_ref()?;
    let probes = spec.probes.as_ref()?;
    let idxs = vod_idxs(spec).ok()?;
    let mut out = BTreeMap::new();
    for (i, _) in probes.points.iter().enumerate() {
        let name = legacy
            .pattern
            .replacen("{:02d}", &format!("{:02}", i + 1), 1);
        let p = PathBuf::from(&legacy.dir).join(name);
        if !p.is_file() {
            return None;
        }
        out.insert(idxs[i], p);
    }
    Some(out)
}

pub fn gate_frame_identity(
    spec: &GatesSpec,
    fin_frames: &FrameCache,
    v5_frames: &Option<FrameCache>,
    src_frames: &BTreeMap<i64, PathBuf>,
) -> Result<GateResult, String> {
    let probes = spec
        .probes
        .as_ref()
        .ok_or("spec tidak punya field `probes`")?;
    let idxs = vod_idxs(spec)?;
    let (rw, rh) = (probes.resize[0], probes.resize[1]);
    let mut checks = vec![];
    let mut n_ok = 0usize;
    // Margin (audit §7.2): per probe = max margin jalur OR (langsung
    // vs VOD vs penengah-ref — gerbang lolos bila satu jalur lolos);
    // margin gerbang = min atas semua probe. Arbiter vs_ref adalah
    // ATURAN RESMI, bukan pengecualian (lihat skills/clipvid/
    // references/gates.md): bila direct gagal tapi ref lolos, margin
    // dihitung dari vs_ref.
    let mut gate_margin = f64::NAN;
    for (i, clip) in probes.points.iter().enumerate() {
        let fin_path = fin_frames
            .get(clip)
            .ok_or(format!("frame render {clip} tidak ada di cache ekstraksi"))?;
        let src_path = src_frames.get(&idxs[i]).ok_or(format!(
            "frame VOD {} tidak ada di cache/ekstraksi src",
            idxs[i]
        ))?;
        let fin = load_luma(fin_path)?;
        let src = load_luma(src_path)?;
        let fr = crop_gray(&fin, probes.crop_final);
        let sc = crop_gray(&src, probes.crop_src);
        let sr = resize_lanczos_pil(&sc, rw as u32, rh as u32);
        let (d, r) = probe_luma_diff(&fr, &sr);
        let (mut dv, mut rv) = (None, None);
        if let Some(v5map) = v5_frames {
            let ref_path = v5map
                .get(clip)
                .ok_or(format!("frame v5 {clip} tidak ada di cache ekstraksi"))?;
            let v5 = load_luma(ref_path)?;
            let rc = crop_gray(&v5, probes.crop_final);
            let rr = resize_lanczos_pil(&rc, rw as u32, rh as u32);
            let (dd, rr_) = probe_luma_diff(&fr, &rr);
            dv = Some(dd);
            rv = Some(rr_);
        }
        // Aturan penengah: probe vs VOD lolos langsung, ATAU (F1-vs-ref
        // lolos DAN probe vs VOD tidak andal — r rendah).
        let direct = d < probes.max_diff;
        let arbiter = match (dv, rv) {
            (Some(dd), Some(_)) => dd < probes.max_diff && r < probes.arbiter_max_r,
            _ => false,
        };
        let ok = direct || arbiter;
        // Margin probe: jalur langsung (vs_vod vs max_diff) ATAU jalur
        // penengah (vs_ref vs max_diff, dan r vs arbiter_max_r).
        let direct_margin = rel_le(d, probes.max_diff);
        let arbiter_margin = match (dv, rv) {
            (Some(dd), Some(_)) => {
                margin_and(rel_le(dd, probes.max_diff), rel_le(r, probes.arbiter_max_r))
            }
            _ => f64::NAN,
        };
        gate_margin = margin_and(gate_margin, margin_or(direct_margin, arbiter_margin));
        n_ok += ok as usize;
        let vod_s = clip_to_vod(spec, *clip).unwrap_or(0.0);
        checks.push(check(
            &format!("clip {clip} (VOD {vod_s:.2})"),
            Some(ok),
            vec![
                ("vs_vod_mean_diff", json!(py_round(d, 2))),
                ("vs_vod_r", json!(py_round(r, 3))),
                (
                    "vs_ref_mean_diff",
                    match dv {
                        Some(v) => json!(py_round(v, 2)),
                        None => json!(null),
                    },
                ),
                (
                    "vs_ref_r",
                    match rv {
                        Some(v) => json!(py_round(v, 3)),
                        None => json!(null),
                    },
                ),
                (
                    "via",
                    json!(if direct {
                        "langsung"
                    } else if arbiter {
                        "penengah-ref"
                    } else {
                        "gagal"
                    }),
                ),
            ],
        ));
    }
    let total = probes.points.len();
    let margin = if gate_margin.is_nan() {
        None
    } else {
        Some(gate_margin)
    };
    Ok(GateResult::new(
        "G7",
        "Frame identity",
        if n_ok == total { "PASS" } else { "FAIL" },
        format!(
            "{n_ok}/{total} probe lolos (max mean|diff| {})",
            // Python mencetak max_diff apa adanya dari JSON (int 12 -> "12",
            // bukan "12.0"): tiru itu, bukan py_float_str (yang menulis "12.0").
            if probes.max_diff.fract() == 0.0 {
                format!("{}", probes.max_diff as i64)
            } else {
                format!("{}", probes.max_diff)
            }
        ),
        json!({}),
        checks,
        vec!["Probe HARUS menghindari area sticker/overlay, atau pakai F1-vs-referensi sebagai penengah (pelajaran §6.3 Fase 1: probe clip 700 tertutup 3 sticker).".to_string()],
    )
    .with_margin(margin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_to_vod_matches_python_segments() {
        // Segments Nyolong: [0,452,949.92], [452,532,1004.76], [532,774,1179.3].
        let spec = GatesSpec {
            segments: vec![
                [0.0, 452.0, 949.92],
                [452.0, 532.0, 1004.76],
                [532.0, 774.0, 1179.3],
            ],
            ..Default::default()
        };
        // Python: clip 200 -> 949.92 + 200/60 = 953.2533; vod_idx 57195.
        assert!((clip_to_vod(&spec, 200).unwrap() - 953.2533333333333).abs() < 1e-9);
        assert!((clip_to_vod(&spec, 500).unwrap() - 1005.56).abs() < 1e-9);
        assert!((clip_to_vod(&spec, 700).unwrap() - 1182.1).abs() < 1e-9);
        assert_eq!(clip_to_vod(&spec, 774), None);
    }
}

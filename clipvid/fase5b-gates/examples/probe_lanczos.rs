//! Stage 3 — probe drift resize: `resize_lanczos_pil` (pixels.rs) vs PIL LANCZOS.
//!
//! Pakai: cargo run --release --example probe_lanczos -- <spec.json> <frames-dir> [--save-resized <dir>]
//! Membaca PNG yang SAMA dengan probe_pil.py (fin/v5 + src cache),
//! menghitung _probe_luma_diff dengan resize kompatibel-PIL,
//! mencetak d/r mentah per probe sebagai JSON. Bila --save-resized:
//! simpan crop src hasil resize sebagai PNG grayscale untuk
//! perbandingan piksel-vs-piksel dengan PIL.
//!
//! Catatan: ini HANYA probe ukur-drift, bukan gerbang. Keputusan
//! G7 diambil dari angka di sini (dan dari parity harness).

use clipvid::gates::pixels::{crop_gray, load_luma, probe_luma_diff, resize_lanczos_pil};
use image::GrayImage;
use std::path::PathBuf;

fn probe_diff(fin: &GrayImage, src: &GrayImage, cf: [i64; 4], cs: [i64; 4], resize: [u32; 2]) -> (f64, f64, GrayImage) {
    let fr = crop_gray(fin, cf);
    let sc = crop_gray(src, cs);
    let sr = resize_lanczos_pil(&sc, resize[0], resize[1]);
    let (d, r) = probe_luma_diff(&fr, &sr);
    (d, r, sr)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let spec_path = &args[1];
    let frames = PathBuf::from(&args[2]);
    let mut save_dir: Option<PathBuf> = None;
    if let Some(i) = args.iter().position(|a| a == "--save-resized") {
        save_dir = Some(PathBuf::from(&args[i + 1]));
        std::fs::create_dir_all(save_dir.as_ref().unwrap()).unwrap();
    }
    let text = std::fs::read_to_string(spec_path).expect("baca spec");
    let spec: serde_json::Value = serde_json::from_str(&text).expect("spec JSON");
    let probe = &spec["probes"];
    let cf: [i64; 4] = serde_json::from_value(probe["crop_final"].clone()).unwrap();
    let cs: [i64; 4] = serde_json::from_value(probe["crop_src"].clone()).unwrap();
    let resize: [u32; 2] = serde_json::from_value(probe["resize"].clone()).unwrap();
    let points: Vec<i64> = serde_json::from_value(probe["points"].clone()).unwrap();
    let segs: Vec<[f64; 3]> = serde_json::from_value(spec["segments"].clone()).unwrap();
    let clip_to_vod = |clip: i64| -> f64 {
        for [a, b, vs] in &segs {
            if (*a as i64) <= clip && (clip as f64) < *b {
                return vs + (clip as f64 - *a) / 60.0;
            }
        }
        panic!("clip {clip} di luar segmen");
    };
    let vod_idxs: Vec<i64> = points.iter().map(|c| (clip_to_vod(*c) * 60.0).round() as i64).collect();
    // src: cache legacy bila lengkap, kalau tidak frames/src_*.png
    let mut src_paths: Vec<PathBuf> = vec![];
    if let Some(legacy) = spec.get("src_frame_cache") {
        let dir = legacy["dir"].as_str().unwrap();
        let pat = legacy["pattern"].as_str().unwrap();
        let cands: Vec<PathBuf> = (0..points.len())
            .map(|i| PathBuf::from(dir).join(pat.replacen("{:02d}", &format!("{:02}", i + 1), 1)))
            .collect();
        if cands.iter().all(|p| p.is_file()) {
            src_paths = cands;
        }
    }
    if src_paths.is_empty() {
        src_paths = (0..points.len())
            .map(|i| frames.join(format!("src_{:04}.png", i + 1)))
            .collect();
    }
    let has_v5 = spec["references"]["v5_final"].is_string();
    let mut rows = vec![];
    for (i, clip) in points.iter().enumerate() {
        let fin = load_luma(&frames.join(format!("fin_{:04}.png", i + 1))).expect("baca fin");
        let src = load_luma(&src_paths[i]).expect("baca src");
        let (d, r, sr) = probe_diff(&fin, &src, cf, cs, resize);
        let mut row = serde_json::json!({
            "clip": clip, "vod_idx": vod_idxs[i],
            "vs_vod_d": d, "vs_vod_r": r,
        });
        if let Some(sd) = &save_dir {
            let p = sd.join(format!("rs_src_{clip}.png"));
            sr.save(&p).unwrap();
            row["crate_resized"] = serde_json::Value::String(p.to_string_lossy().to_string());
        }
        if has_v5 {
            let v5 = load_luma(&frames.join(format!("v5_{:04}.png", i + 1))).expect("baca v5");
            let (dv, rv, _) = probe_diff(&fin, &v5, cf, cf, resize);
            row["vs_ref_d"] = dv.into();
            row["vs_ref_r"] = rv.into();
        }
        rows.push(row);
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({
        "spec": spec_path, "vod_idxs": vod_idxs, "probes": rows,
    })).unwrap());
}

//! Gerbang parity e2e modul cutout: mask Rust vs mask referensi rembg.
//!
//! Dijalankan dengan `cargo test --release --test e2e_mask_parity`.
//! Butuh:
//! - `ORT_DYLIB_PATH` menunjuk `libonnxruntime.so` (1.32.0 dari
//!   `rembg-venv` — lihat README; tanpa ini sesi gagal dibuat dan tes
//!   di-SKIP, bukan gagal, supaya `cargo test` tetap hijau di mesin
//!   tanpa model).
//! - `U2NET_MODEL` (opsional): path `u2net.onnx`; default path rembg-venv.
//!
//! Satu tes, satu sesi (batasan singleton Environment ort 1.16.3),
//! tiga gambar uji. Ambang = gerbang GO modul (ditetapkan di awal 5c,
//! TIDAK dilonggarkan): IoU ≥ 0,999 DAN mean|diff| ≤ 1,0 per gambar.

use clipvid_thumbnail::CutoutSession;
use image::GrayImage;
use std::path::PathBuf;

const HOME: &str = env!("HOME");

fn test_images() -> [(&'static str, PathBuf); 3] {
    [
        (
            "kartu_facecam",
            PathBuf::from(HOME).join(
                "workspace/motion-klip/kartu-rahasia/out/thumb_work/face_crop_raw.png",
            ),
        ),
        (
            "cilukba_facecam",
            PathBuf::from(HOME).join(
                "workspace/motion-klip/cilukba-brankas/out/thumb_work/webcam_cand_701.5.png",
            ),
        ),
        (
            "kartu_frame",
            PathBuf::from(HOME).join(
                "workspace/motion-klip/kartu-rahasia/out/thumb_work/frame_390.png",
            ),
        ),
    ]
}

fn ref_mask(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("data")
        .join(format!("ref_{name}.png"))
}

fn compare(ref_img: &GrayImage, got: &GrayImage) -> (f64, f64) {
    assert_eq!(ref_img.dimensions(), got.dimensions(), "size mismatch");
    let mut inter: u64 = 0;
    let mut union: u64 = 0;
    let mut sum_abs: u64 = 0;
    for (a, b) in ref_img.pixels().zip(got.pixels()) {
        let (a, b) = (a.0[0], b.0[0]);
        let ab = a >= 128;
        let bb = b >= 128;
        if ab && bb {
            inter += 1;
        }
        if ab || bb {
            union += 1;
        }
        sum_abs += (a as i32 - b as i32).unsigned_abs() as u64;
    }
    let iou = if union == 0 {
        1.0
    } else {
        inter as f64 / union as f64
    };
    let mean_abs = sum_abs as f64 / (ref_img.width() as f64 * ref_img.height() as f64);
    (iou, mean_abs)
}

#[test]
fn mask_parity_vs_rembg() {
    let model = std::env::var("U2NET_MODEL").unwrap_or_else(|_| {
        format!("{HOME}/workspace/motion-klip/rembg-venv/models/models/u2net/u2net.onnx")
    });
    let model = PathBuf::from(model);
    if !model.exists() {
        eprintln!("SKIP e2e: model tidak ada: {}", model.display());
        return;
    }
    if std::env::var("ORT_DYLIB_PATH").is_err() {
        eprintln!("SKIP e2e: ORT_DYLIB_PATH tidak di-set (lihat README)");
        return;
    }
    // Satu sesi untuk ketiga gambar (singleton Environment).
    let mut session = CutoutSession::new(&model, 2).expect("load u2net.onnx");
    assert_eq!(session.input_name, "input.1");
    for (name, path) in test_images() {
        let img = image::open(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        let res = session.mask(&img).unwrap_or_else(|e| panic!("{name}: {e}"));
        let reference = image::open(ref_mask(name)).unwrap().to_luma8();
        let (iou, mean_abs) = compare(&reference, &res.mask);
        println!(
            "{name}: IoU={iou:.6} mean|diff|={mean_abs:.4} inference_ms={:.0}",
            res.timings.inference.as_secs_f64() * 1000.0
        );
        assert!(
            iou >= 0.999,
            "{name}: IoU {iou:.6} < 0.999 (gerbang GO 5c)"
        );
        assert!(
            mean_abs <= 1.0,
            "{name}: mean|diff| {mean_abs:.4} > 1.0 (gerbang GO 5c)"
        );
    }
}

//! Gerbang parity e2e modul GFPGAN: pipeline Rust vs referensi torch
//! fixed-noise (`work/tahap4/torch/`).
//!
//! Dijalankan dengan `cargo test --release --test e2e_gfpgan_parity`.
//! Butuh:
//! - `ORT_DYLIB_PATH` menunjuk `libonnxruntime.so` (1.32.0 dari
//!   `rembg-venv` — lihat README; tanpa ini tes di-SKIP, bukan gagal,
//!   supaya `cargo test` tetap hijau di mesin tanpa model — pola yang sama
//!   dengan `e2e_mask_parity.rs`).
//! - Model ONNX di `models/` (hasil export Tahap 4, SHA-256 terverifikasi).
//! - Referensi torch di `work/tahap4/torch/` (+ `inputs/<tag>.png`).
//!
//! Satu tes, satu sesi (batasan singleton Environment ort 1.16.3),
//! tiga wajah uji. Gerbang GO (ditetapkan di awal Tahap 4, TIDAK
//! dilonggarkan — koreksi koordinator: diukur pada wajah aligned 512x512,
//! BUKAN pada gambar paste-back):
//! - PSNR restored 512x512 (u8) vs torch fixed-noise >= 60 dB per wajah.
//! - Mask IoU (soft mask bin > 0,5) vs torch `softmask_float.npy` >= 0,999.
//! - Argmax ParseNet agreement >= 0,999 (dilaporkan; ambang sama).
//! - PSNR final paste-back (u8) dilaporkan sebagai angka sekunder
//!   (TIDAK digerbankan: metrik ini didominasi artefak truncasi uint8 —
//!   lihat CATATAN_IMPLEMENTASI_TAHAP4.md §5; float paste beda <= 6e-05).
//! - SSIM diukur harness Python resmi (`scripts/measure_gfpgan.py`,
//!   scikit-image) di luar tes ini; hasilnya dicatat di laporan.

use clipvid_thumbnail::gfpgan::GfpganSession;
use image::RgbImage;
use std::path::PathBuf;

const HOME: &str = env!("HOME");

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn test_images() -> [(&'static str, PathBuf); 3] {
    [
        ("kartu", manifest_dir().join("work/tahap4/inputs/kartu.png")),
        (
            "cilukba",
            manifest_dir().join("work/tahap4/inputs/cilukba.png"),
        ),
        (
            "prinsip",
            manifest_dir().join("work/tahap4/inputs/prinsip.png"),
        ),
    ]
}

/// PSNR u8 antara dua RgbImage (piksel RGB; PSNR tidak peduli urutan kanal
/// selama keduanya sama).
fn psnr_u8(a: &RgbImage, b: &RgbImage) -> f64 {
    assert_eq!(a.dimensions(), b.dimensions(), "size mismatch");
    let mut se = 0f64;
    let n = (a.width() * a.height() * 3) as f64;
    for (x, y) in a.as_raw().iter().zip(b.as_raw().iter()) {
        let d = *x as f64 - *y as f64;
        se += d * d;
    }
    let mse = se / n;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        20.0 * (255.0 / mse.sqrt()).log10()
    }
}

/// Baca `.npy` v1.0 float32 C-order (header dict sederhana).
/// Mengembalikan (shape, data f32). Hanya dipakai untuk
/// `softmask_float.npy` referensi torch (512, 512).
fn read_npy_f32(path: &PathBuf) -> (Vec<usize>, Vec<f32>) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    assert_eq!(&bytes[0..6], b"\x93NUMPY", "not a .npy file");
    assert_eq!(bytes[6], 1, "only .npy v1.0 supported");
    let hlen = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
    let header = std::str::from_utf8(&bytes[10..10 + hlen]).expect("npy header utf8");
    assert!(
        header.contains("'<f4'") || header.contains("\"<f4\""),
        "expected float32 .npy, got header: {header}"
    );
    // shape: (512, 512) — parse semua integer di dalam tanda kurung shape.
    let shape_part = header.split("'shape'").nth(1).expect("npy shape");
    let shape_part = shape_part.split(')').next().unwrap();
    let shape: Vec<usize> = shape_part
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == ',')
        .collect::<String>()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().expect("shape int"))
        .collect();
    let data_start = 10 + hlen;
    let n: usize = shape.iter().product();
    assert_eq!(bytes.len(), data_start + n * 4, "npy data length");
    let mut data = Vec::with_capacity(n);
    for i in 0..n {
        let o = data_start + i * 4;
        data.push(f32::from_le_bytes([
            bytes[o],
            bytes[o + 1],
            bytes[o + 2],
            bytes[o + 3],
        ]));
    }
    (shape, data)
}

#[test]
fn gfpgan_parity_vs_torch_fixed_noise() {
    if std::env::var_os("ORT_DYLIB_PATH").is_none() {
        eprintln!("SKIP e2e_gfpgan_parity: ORT_DYLIB_PATH not set");
        return;
    }
    let models_dir = manifest_dir().join("models");
    for m in ["GFPGANv1.4.onnx", "retinaface_resnet50.onnx", "parsenet.onnx"] {
        if !models_dir.join(m).exists() {
            eprintln!("SKIP e2e_gfpgan_parity: model {m} missing");
            return;
        }
    }
    let mut session = GfpganSession::new(&models_dir, 2).expect("load GfpganSession");
    let torch_dir = manifest_dir().join("work/tahap4/torch");

    for (tag, input_path) in test_images() {
        let img = image::open(&input_path)
            .unwrap_or_else(|e| panic!("open {}: {e}", input_path.display()))
            .to_rgb8();
        let (w, h) = (img.width(), img.height());
        // to_rgb8 -> BGR (cv2.imread membuang alpha; kanal dipertukarkan).
        let raw = img.as_raw();
        let mut bgr = vec![0u8; raw.len()];
        for p in 0..(w * h) as usize {
            bgr[p * 3] = raw[p * 3 + 2];
            bgr[p * 3 + 1] = raw[p * 3 + 1];
            bgr[p * 3 + 2] = raw[p * 3];
        }
        let res = session
            .enhance(&bgr, w, h, 2)
            .unwrap_or_else(|e| panic!("{tag}: enhance: {e}"))
            .result
            .unwrap_or_else(|| panic!("{tag}: no face detected"));
        // restored 512: BGR -> RgbImage untuk bandingkan dengan referensi
        // (referensi dibaca via crate image = RGB; piksel BGR Rust
        // dipertukarkan kembali ke RGB di sini — kedua sisi konsisten).
        let mut restored_rgb = vec![0u8; res.restored_bgr.len()];
        for p in 0..(512 * 512) as usize {
            restored_rgb[p * 3] = res.restored_bgr[p * 3 + 2];
            restored_rgb[p * 3 + 1] = res.restored_bgr[p * 3 + 1];
            restored_rgb[p * 3 + 2] = res.restored_bgr[p * 3];
        }
        let restored_img =
            RgbImage::from_raw(512, 512, restored_rgb).expect("restored buffer");
        let ref_restored = image::open(torch_dir.join(format!("{tag}.restored.png")))
            .unwrap_or_else(|e| panic!("open ref restored {tag}: {e}"))
            .to_rgb8();
        let psnr = psnr_u8(&restored_img, &ref_restored);
        println!("[{tag}] restored 512 PSNR vs torch = {psnr:.2} dB");
        assert!(
            psnr >= 60.0,
            "{tag}: restored PSNR {psnr:.2} dB < gate 60 dB"
        );

        // Mask IoU (bin > 0,5) vs torch softmask_float.npy.
        let (shape, ref_soft) =
            read_npy_f32(&torch_dir.join(format!("{tag}.softmask_float.npy")));
        assert_eq!(shape, vec![512, 512], "{tag}: softmask shape");
        let mut inter: u64 = 0;
        let mut union: u64 = 0;
        for (a, &b) in ref_soft.iter().zip(res.soft_mask.iter()) {
            let ba = *a > 0.5;
            let bb = b > 0.5;
            if ba && bb {
                inter += 1;
            }
            if ba || bb {
                union += 1;
            }
        }
        let iou = inter as f64 / union as f64;
        println!("[{tag}] soft-mask IoU vs torch = {iou:.6}");
        assert!(iou >= 0.999, "{tag}: mask IoU {iou:.6} < gate 0,999");

        // Argmax agreement vs torch argmax.png.
        let ref_argmax = image::open(torch_dir.join(format!("{tag}.argmax.png")))
            .unwrap_or_else(|e| panic!("open ref argmax {tag}: {e}"))
            .to_luma8();
        let mut agree: u64 = 0;
        for (a, &b) in ref_argmax.pixels().zip(res.argmax.iter()) {
            if a.0[0] == b {
                agree += 1;
            }
        }
        let agreement = agree as f64 / (512.0 * 512.0);
        println!("[{tag}] argmax agreement vs torch = {agreement:.6}");
        assert!(
            agreement >= 0.999,
            "{tag}: argmax agreement {agreement:.6} < 0,999"
        );

        // E2E final: angka sekunder (dilaporkan, tidak digerbankan).
        let mut final_rgb = vec![0u8; res.final_bgr.len()];
        for p in 0..(res.final_width * res.final_height) as usize {
            final_rgb[p * 3] = res.final_bgr[p * 3 + 2];
            final_rgb[p * 3 + 1] = res.final_bgr[p * 3 + 1];
            final_rgb[p * 3 + 2] = res.final_bgr[p * 3];
        }
        let final_img = RgbImage::from_raw(res.final_width, res.final_height, final_rgb)
            .expect("final buffer");
        let ref_final = image::open(torch_dir.join(format!("{tag}.final.png")))
            .unwrap_or_else(|e| panic!("open ref final {tag}: {e}"))
            .to_rgb8();
        let psnr_e2e = psnr_u8(&final_img, &ref_final);
        println!("[{tag}] final E2E PSNR vs torch = {psnr_e2e:.2} dB (sekunder)");
    }
}

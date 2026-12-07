//! Gerbang parity e2e modul upscale Real-ESRGAN: Rust vs referensi.
//!
//! Dijalankan dengan `cargo test --release --test e2e_upscale_parity`.
//! Butuh:
//! - `ORT_DYLIB_PATH` menunjuk `libonnxruntime.so` (1.32.0 dari
//!   `rembg-venv` — lihat README; tanpa ini sesi gagal dibuat dan tes
//!   di-SKIP, bukan gagal, supaya `cargo test` tetap hijau di mesin
//!   tanpa model).
//! - `REALESRGAN_MODEL` (opsional): path `RealESRGAN_x2plus.onnx`;
//!   default `models/RealESRGAN_x2plus.onnx` di workdir ini. **File ini
//!   sedang dibuat agen lain secara paralel — bila belum ada, tes SKIP
//!   dengan jelas (bukan gagal).**
//! - `REALESRGAN_INPUT` (opsional): gambar uji; default facecam Kartu v4
//!   (`face_crop_raw.png`, 280×260 → output 560×520).
//! - `REALESRGAN_REF` (opsional): PNG referensi Python (`enhance` torch,
//!   tile=200/pad=10/pre_pad=0, threads=2). Bila diset, gerbang parity
//!   ditegakkan: **PSNR ≥ 60 dB** (gerbang findings-b §4.3 — Real-ESRGAN
//!   torch-vs-torch bit-identik, PSNR inf, jadi 60 dB realistis).
//!
//! Tanpa referensi, tes tetap memeriksa: ukuran output = 2× input dan
//! determinisme (dua run → byte-identik, md5 sama).
//! Satu tes, satu sesi (batasan singleton Environment ort 1.16.3).

use clipvid_thumbnail::upscale::UpscaleSession;
use image::RgbImage;
use std::path::PathBuf;

const HOME: &str = env!("HOME");

fn default_model() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("models")
        .join("RealESRGAN_x2plus.onnx")
}

fn default_input() -> PathBuf {
    PathBuf::from(HOME).join(
        "workspace/motion-klip/kartu-rahasia/out/thumb_work/face_crop_raw.png",
    )
}

fn psnr(ref_img: &RgbImage, got: &RgbImage) -> (f64, f64, u8) {
    assert_eq!(ref_img.dimensions(), got.dimensions(), "size mismatch");
    let n = (ref_img.width() as f64) * (ref_img.height() as f64) * 3.0;
    let mut sse: f64 = 0.0;
    let mut sum_abs: u64 = 0;
    let mut max_abs: u8 = 0;
    for (a, b) in ref_img.pixels().zip(got.pixels()) {
        for c in 0..3 {
            let d = a.0[c] as i32 - b.0[c] as i32;
            sse += (d * d) as f64;
            sum_abs += d.unsigned_abs() as u64;
            max_abs = max_abs.max(d.unsigned_abs() as u8);
        }
    }
    let mse = sse / n;
    let psnr = if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    };
    (psnr, sum_abs as f64 / n, max_abs)
}

#[test]
fn upscale_parity_vs_python() {
    let model = std::env::var("REALESRGAN_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_model());
    if !model.exists() {
        eprintln!(
            "SKIP e2e_upscale_parity: model not found at {} (ONNX export still in progress by parallel agent)",
            model.display()
        );
        return;
    }
    let input_path = std::env::var("REALESRGAN_INPUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_input());
    if !input_path.exists() {
        eprintln!("SKIP e2e_upscale_parity: input not found at {}", input_path.display());
        return;
    }
    let img = match image::open(&input_path) {
        Ok(im) => im.to_rgb8(),
        Err(e) => {
            eprintln!("SKIP e2e_upscale_parity: cannot open {}: {e}", input_path.display());
            return;
        }
    };
    let (w, h) = (img.width(), img.height());

    let mut session = match UpscaleSession::new(&model, 2, 200, 10, 2) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("SKIP e2e_upscale_parity: cannot load model {}: {e}", model.display());
            return;
        }
    };
    println!("input_name={}", session.input_name);
    println!("load_ms={:.1}", session.load_time.as_secs_f64() * 1000.0);

    let res1 = session.upscale(&img).expect("upscale run 1");
    assert_eq!(
        (res1.image.width(), res1.image.height()),
        (w * 2, h * 2),
        "output must be exactly 2x input"
    );
    println!(
        "run1: inference_ms={:.1}",
        res1.timings.inference.as_secs_f64() * 1000.0
    );

    // Determinisme: Real-ESRGAN torch-vs-torch bit-identik (findings-b §4);
    // dua run Rust harus byte-identik juga.
    let res2 = session.upscale(&img).expect("upscale run 2");
    assert_eq!(
        res1.image.as_raw(),
        res2.image.as_raw(),
        "two Rust runs must be byte-identical"
    );
    println!("determinism: run1 == run2 byte-identical");

    // Gerbang parity vs referensi Python, bila disediakan.
    match std::env::var("REALESRGAN_REF") {
        Ok(ref_path) => {
            let ref_img = image::open(&ref_path)
                .expect("cannot open REALESRGAN_REF")
                .to_rgb8();
            let (p, mean_abs, max_abs) = psnr(&ref_img, &res1.image);
            println!("parity vs {ref_path}: PSNR={p:.2} dB mean|diff|={mean_abs:.4} max|diff|={max_abs}");
            assert!(
                p >= 60.0,
                "PSNR {p:.2} dB < 60 dB gate vs Python reference"
            );
            assert!(
                mean_abs <= 1.0,
                "mean|diff| {mean_abs:.4} > 1.0 gate vs Python reference"
            );
        }
        Err(_) => {
            eprintln!(
                "NOTE e2e_upscale_parity: no REALESRGAN_REF set — parity gate not enforced; only 2x size + determinism checked"
            );
        }
    }
}

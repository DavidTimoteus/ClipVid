//! CLI upscale Real-ESRGAN — thin wrapper atas `clipvid_thumbnail::UpscaleSession`.
//!
//! Pemakaian:
//!   ORT_DYLIB_PATH=<libonnxruntime.so> upscale --model <RealESRGAN_x2plus.onnx> \
//!       --input <gambar.png|jpg> --output <gambar-2x.png> [--tile 200] [--tile-pad 10]
//!       [--rgba] [--alpha-out <alpha-2x.png>]
//!
//! Default `--model`: `models/RealESRGAN_x2plus.onnx` di workdir fase5c-thumbnail
//! (file ONNX hasil export Tahap 2 — dibuat agen lain secara paralel).
//! Satu proses = satu sesi (batasan singleton Environment ort 1.16.3).
//!
//! `--rgba` (Tahap 5, SPEC §1.2): input RGBA -> output RGBA 2x — RGB lewat
//! model (seperti biasa), alpha di-resize PIL LANCZOS 2x (`resize_gray_pil`,
//! port yang sama dengan mask Tahap 1) — pasangan persis
//! `upscale_kartu_390.py:55-56`. Alpha 2x juga ditulis terpisah lewat
//! `--alpha-out` (default `<output-stem>.alpha.png`) untuk langkah GFPGAN
//! (SPEC §2.2: ekstraksi dilakukan binary ini, bukan wrapper).
//! Tanpa `--rgba`: perilaku lama (RGB saja + peringatan stderr bila input
//! ber-alpha) TIDAK BERUBAH.

use clipvid_thumbnail::peak_rss_kib;
use clipvid_thumbnail::pil_resize::resize_gray_pil;
use clipvid_thumbnail::upscale::{UpscaleSession, DEFAULT_TILE, DEFAULT_TILE_PAD, SCALE};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

fn usage() -> ! {
    eprintln!(
        "upscale --model <RealESRGAN_x2plus.onnx> --input <gambar> --output <gambar-2x.png> [--tile 200] [--tile-pad 10] [--threads 2] [--rgba] [--alpha-out <alpha-2x.png>]"
    );
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut model: Option<PathBuf> = None;
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut tile: u32 = DEFAULT_TILE;
    let mut tile_pad: u32 = DEFAULT_TILE_PAD;
    let mut threads: i16 = 2;
    let mut rgba_mode = false;
    let mut alpha_out: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--model" => {
                i += 1;
                model = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--input" => {
                i += 1;
                input = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--output" => {
                i += 1;
                output = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--tile" => {
                i += 1;
                tile = args
                    .get(i)
                    .unwrap_or_else(|| usage())
                    .parse()
                    .unwrap_or_else(|_| usage());
            }
            "--tile-pad" => {
                i += 1;
                tile_pad = args
                    .get(i)
                    .unwrap_or_else(|| usage())
                    .parse()
                    .unwrap_or_else(|_| usage());
            }
            "--threads" => {
                i += 1;
                threads = args
                    .get(i)
                    .unwrap_or_else(|| usage())
                    .parse()
                    .unwrap_or_else(|_| usage());
            }
            "--rgba" => {
                rgba_mode = true;
            }
            "--alpha-out" => {
                i += 1;
                alpha_out = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            _ => usage(),
        }
        i += 1;
    }
    let model = model.unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "~".to_string());
        PathBuf::from(home).join(
            "workspace/motion-klip/super-engine-rust/fase5c-thumbnail/models/RealESRGAN_x2plus.onnx",
        )
    });
    let input = input.unwrap_or_else(|| usage());
    let output = output.unwrap_or_else(|| usage());

    let img = match image::open(&input) {
        Ok(im) => im,
        Err(e) => {
            eprintln!("upscale: cannot open {}: {e}", input.display());
            return ExitCode::from(1);
        }
    };
    if rgba_mode && !img.color().has_alpha() {
        eprintln!(
            "upscale: --rgba butuh input ber-alpha, {} tidak punya alpha",
            input.display()
        );
        return ExitCode::from(1);
    }
    if !rgba_mode && img.color().has_alpha() {
        eprintln!(
            "upscale: WARNING input {} has alpha — RGB only is upscaled; \
             alpha must be upscaled separately (PIL LANCZOS 2x, see upscale_cilukba.py:55-56). \
             Pakai --rgba untuk output RGBA.",
            input.display()
        );
    }
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());
    // Alpha input (hanya dipakai --rgba): kanal A gambar RGBA.
    let alpha_in: Option<image::GrayImage> = if rgba_mode {
        let rgba = img.to_rgba8();
        let mut a = image::GrayImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                a.put_pixel(x, y, image::Luma([rgba.get_pixel(x, y)[3]]));
            }
        }
        Some(a)
    } else {
        None
    };

    let t0 = Instant::now();
    let mut session = match UpscaleSession::new(&model, SCALE, tile, tile_pad, threads) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("upscale: {e}");
            return ExitCode::from(1);
        }
    };
    let load_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let res = match session.upscale(&rgb) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("upscale: {e}");
            return ExitCode::from(1);
        }
    };
    if rgba_mode {
        let alpha = alpha_in.expect("--rgba: alpha input");
        let alpha2 = resize_gray_pil(&alpha, w * SCALE, h * SCALE);
        let mut out_rgba = image::RgbaImage::new(w * SCALE, h * SCALE);
        for y in 0..(h * SCALE) {
            for x in 0..(w * SCALE) {
                let px = res.image.get_pixel(x, y).0;
                let a = alpha2.get_pixel(x, y).0[0];
                out_rgba.put_pixel(x, y, image::Rgba([px[0], px[1], px[2], a]));
            }
        }
        if let Err(e) = out_rgba.save(&output) {
            eprintln!("upscale: cannot save {}: {e}", output.display());
            return ExitCode::from(1);
        }
        let alpha_path = alpha_out.unwrap_or_else(|| {
            let stem = output
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "alpha".to_string());
            output
                .parent()
                .map(|p| p.join(format!("{stem}.alpha.png")))
                .unwrap_or_else(|| PathBuf::from(format!("{stem}.alpha.png")))
        });
        if let Err(e) = alpha2.save(&alpha_path) {
            eprintln!("upscale: cannot save {}: {e}", alpha_path.display());
            return ExitCode::from(1);
        }
        println!("alpha_saved={}", alpha_path.display());
    } else if let Err(e) = res.image.save(&output) {
        eprintln!("upscale: cannot save {}: {e}", output.display());
        return ExitCode::from(1);
    }
    let rss_mib = peak_rss_kib().map(|k| k as f64 / 1024.0);
    println!("input={}x{} output={}x{} model={}", w, h, res.image.width(), res.image.height(), model.display());
    println!("input_name={} scale={} tile={} tile_pad={}", session.input_name, session.scale, session.tile, session.tile_pad);
    println!("load_ms={:.1}", load_ms);
    println!(
        "preprocess_ms={:.1} inference_ms={:.1} postprocess_ms={:.1}",
        res.timings.preprocess.as_secs_f64() * 1000.0,
        res.timings.inference.as_secs_f64() * 1000.0,
        res.timings.postprocess.as_secs_f64() * 1000.0
    );
    println!(
        "total_ms={:.1}",
        load_ms
            + res.timings.preprocess.as_secs_f64() * 1000.0
            + res.timings.inference.as_secs_f64() * 1000.0
            + res.timings.postprocess.as_secs_f64() * 1000.0
    );
    match rss_mib {
        Some(m) => println!("peak_rss_mib={:.1}", m),
        None => println!("peak_rss_mib=unknown"),
    }
    println!("upscaled_saved={}", output.display());
    ExitCode::SUCCESS
}

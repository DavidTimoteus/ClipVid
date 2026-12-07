//! CLI cutout u2net — thin wrapper atas `clipvid_thumbnail::CutoutSession`.
//!
//! Pemakaian:
//!   ORT_DYLIB_PATH=<libonnxruntime.so> cutout --model <u2net.onnx> \
//!       --input <gambar.png|jpg> --output <mask.png> [--threads 2]
//!       [--rgba-out <cutout.png>]
//!
//! Default `--model`: `~/workspace/motion-klip/rembg-venv/models/models/u2net/u2net.onnx`
//! (model resmi rembg, md5 `60024c5c889badc19c04ad937298a77b`).
//! Satu proses = satu sesi (batasan singleton Environment ort 1.16.3).
//!
//! `--rgba-out` (Tahap 5, SPEC §1.1): tulis juga RGBA cutout =
//! RGB input di-premultiply dengan mask + A = mask — pasangan persis
//! `rembg.naive_cutout` (`Image.composite(img, empty, mask)`), rumus
//! `(RGB*A+127)//255` (terukur 100,00% eksak vs `face_kartu_cutout.png`).
//! Model produksi Kartu adalah `u2net_human_seg` — berikan path itu
//! lewat `--model`. Tanpa flag: perilaku lama (mask saja) TIDAK BERUBAH.
//!
//! Flag diagnosis (bukan jalur produksi):
//!   --dump-pre320 <png>  simpan RGB 320x320 hasil resize Rust (pre-normalisasi)
//!   --dump-raw <bin>     simpan output mentah d0 f32 LE 320x320 (pre-min-max)

use clipvid_thumbnail::{peak_rss_kib, premultiply_rgb, CutoutSession, MaskDebug};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

fn usage() -> ! {
    eprintln!(
        "cutout --model <u2net.onnx> --input <gambar> --output <mask.png> [--threads 2] [--rgba-out <cutout.png>]"
    );
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut model: Option<PathBuf> = None;
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut dump_pre320: Option<PathBuf> = None;
    let mut dump_raw: Option<PathBuf> = None;
    let mut rgba_out: Option<PathBuf> = None;
    let mut threads: i16 = 2;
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
            "--threads" => {
                i += 1;
                threads = args
                    .get(i)
                    .unwrap_or_else(|| usage())
                    .parse()
                    .unwrap_or_else(|_| usage());
            }
            "--dump-pre320" => {
                i += 1;
                dump_pre320 = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--dump-raw" => {
                i += 1;
                dump_raw = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--rgba-out" => {
                i += 1;
                rgba_out = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            _ => usage(),
        }
        i += 1;
    }
    let model = model.unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "~".to_string());
        PathBuf::from(home).join(
            "workspace/motion-klip/rembg-venv/models/models/u2net/u2net.onnx",
        )
    });
    let input = input.unwrap_or_else(|| usage());
    let output = output.unwrap_or_else(|| usage());

    let img = match image::open(&input) {
        Ok(im) => im,
        Err(e) => {
            eprintln!("cutout: cannot open {}: {e}", input.display());
            return ExitCode::from(1);
        }
    };
    let (w, h) = (img.width(), img.height());

    let t0 = Instant::now();
    let mut session = match CutoutSession::new(&model, threads) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cutout: {e}");
            return ExitCode::from(1);
        }
    };
    let load_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let res = match session.mask_debug(
        &img,
        &MaskDebug {
            pre320_path: dump_pre320.as_deref(),
            raw_path: dump_raw.as_deref(),
        },
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("cutout: {e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = res.mask.save(&output) {
        eprintln!("cutout: cannot save {}: {e}", output.display());
        return ExitCode::from(1);
    }
    if let Some(rgba_path) = &rgba_out {
        // RGBA produksi: RGB premultiply + A = mask (lihat premultiply_rgb).
        let rgba = premultiply_rgb(&img.to_rgb8(), &res.mask);
        if let Err(e) = rgba.save(rgba_path) {
            eprintln!("cutout: cannot save {}: {e}", rgba_path.display());
            return ExitCode::from(1);
        }
        println!("rgba_saved={}", rgba_path.display());
    }
    let rss_mib = peak_rss_kib().map(|k| k as f64 / 1024.0);
    println!("input={}x{} model={}", w, h, model.display());
    println!("input_name={}", session.input_name);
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
    println!("mask_saved={}", output.display());
    ExitCode::SUCCESS
}

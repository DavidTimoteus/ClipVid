//! CLI pipeline GFPGAN — thin wrapper atas `clipvid_thumbnail::gfpgan::GfpganSession`.
//!
//! Pemakaian:
//!   ORT_DYLIB_PATH=<libonnxruntime.so> gfpgan --input <gambar.png|jpg> \
//!       --out-dir <dir> [--tag kartu] [--models models/] [--upscale 2] [--threads 2]
//!       [--alpha <alpha2.png>]
//!
//! Menulis ke `--out-dir`:
//!   `<tag>.aligned_512.png` — wajah aligned 512x512 (BGR, PNG)
//!   `<tag>.restored.png`    — wajah hasil restore 512x512 (BGR, PNG)
//!   `<tag>.argmax.png`      — argmax ParseNet 512x512 (L, kelas 0..18)
//!   `<tag>.softmask.png`    — soft mask (soft*255, round-half-even, L)
//!   `<tag>.final.png`       — hasil paste-back (H*upscale, W*upscale, BGR)
//!   `<tag>.final_rgba.png`  — final + alpha passthrough (hanya bila `--alpha`)
//!   `<tag>.meta.json`       — deteksi + affine + waktu tiap tahap + peak RSS + md5
//! Satu proses = satu sesi (batasan singleton Environment ort 1.16.3).
//!
//! CATATAN: `--upscale` default 2 mengikuti harness parity Tahap 4
//! (`scripts/parity_tahap4.py`, UPSCALE=2 — inputnya facecam crop 200-280 px).
//! Produksi Kartu (`GFPGANer.enhance`, input 560x520) memakai upscale=1;
//! pipeline ini diparameterisasi faktor itu, bukan di-hardcode.
//!
//! `--alpha` (Tahap 5, SPEC §1.3): pasangan `np.dstack([restored_rgb,
//! alpha2])` — alpha 560x520 dari langkah Real-ESRGAN ditempel lagi
//! byte-identik ke final RGB, tanpa resize/filter. Dipakai jalur native
//! untuk membangun HD RGBA 560x520. Tanpa flag: perilaku lama (tanpa
//! `final_rgba.png`) TIDAK BERUBAH.

use clipvid_thumbnail::gfpgan::{bgr_to_rgb_image, rgb_image_to_bgr, GfpganSession};
use clipvid_thumbnail::peak_rss_kib;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

fn usage() -> ! {
    eprintln!(
        "gfpgan --input <gambar> --out-dir <dir> [--tag <nama>] [--models <dir>] [--upscale 2] [--threads 2] [--alpha <alpha.png>]"
    );
    std::process::exit(2);
}

fn md5_hex(bytes: &[u8]) -> String {
    format!("{:x}", md5::compute(bytes))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut tag: Option<String> = None;
    let mut models: Option<PathBuf> = None;
    let mut upscale: u32 = 2;
    let mut threads: i16 = 2;
    let mut dump_float = false;
    let mut alpha: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => {
                i += 1;
                input = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--out-dir" => {
                i += 1;
                out_dir = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--tag" => {
                i += 1;
                tag = Some(args.get(i).unwrap_or_else(|| usage()).clone());
            }
            "--models" => {
                i += 1;
                models = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            "--upscale" => {
                i += 1;
                upscale = args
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
            "--dump-float" => {
                dump_float = true;
            }
            "--alpha" => {
                i += 1;
                alpha = Some(PathBuf::from(args.get(i).unwrap_or_else(|| usage())));
            }
            _ => usage(),
        }
        i += 1;
    }
    let input = input.unwrap_or_else(|| usage());
    let out_dir = out_dir.unwrap_or_else(|| usage());
    let tag = tag.unwrap_or_else(|| {
        input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "face".to_string())
    });
    let models = models.unwrap_or_else(|| {
        let home = std::env::var("HOME").unwrap_or_else(|_| "~".to_string());
        PathBuf::from(home).join(
            "workspace/motion-klip/super-engine-rust/fase5c-thumbnail/models",
        )
    });

    let img = match image::open(&input) {
        Ok(im) => im,
        Err(e) => {
            eprintln!("gfpgan: cannot open {}: {e}", input.display());
            return ExitCode::from(1);
        }
    };
    if img.color().has_alpha() {
        eprintln!(
            "gfpgan: NOTE input {} has alpha — cv2.imread drops it; RGB channels only are used",
            input.display()
        );
    }
    let rgb = img.to_rgb8();
    let (w, h) = (rgb.width(), rgb.height());
    let bgr = rgb_image_to_bgr(&rgb);
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("gfpgan: cannot create {}: {e}", out_dir.display());
        return ExitCode::from(1);
    }

    let t0 = Instant::now();
    let mut session = match GfpganSession::new(&models, threads) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("gfpgan: {e}");
            return ExitCode::from(1);
        }
    };
    let load_s = t0.elapsed().as_secs_f64();

    let outcome = match session.enhance(&bgr, w, h, upscale) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("gfpgan: {e}");
            return ExitCode::from(1);
        }
    };
    let n_faces_detected = outcome.n_faces_detected;
    let Some(res) = outcome.result else {
        // Tidak ada wajah — perilaku enhance asli: final = background saja.
        // CLI ini tidak menulis final (tidak ada wajah untuk di-restore);
        // meta tetap ditulis agar pemanggil bisa membedakan.
        let meta = format!(
            "{{\n  \"tag\": \"{tag}\",\n  \"input\": \"{}\",\n  \"input_shape_hw\": [{h}, {w}],\n  \"n_faces\": 0,\n  \"n_faces_detected\": {n_faces_detected},\n  \"load_s\": {load_s:.3},\n  \"peak_rss_mib\": {}\n}}\n",
            input.display(),
            peak_rss_kib()
                .map(|k| format!("{:.1}", k as f64 / 1024.0))
                .unwrap_or_else(|| "null".to_string())
        );
        if let Err(e) = std::fs::write(out_dir.join(format!("{tag}.meta.json")), meta) {
            eprintln!("gfpgan: cannot write meta: {e}");
            return ExitCode::from(1);
        }
        eprintln!("gfpgan: [{tag}] no face detected (n_faces=0)");
        return ExitCode::from(0);
    };

    let save_png = |name: &str, img: &image::RgbImage| -> Result<String, String> {
        let path = out_dir.join(name);
        img.save(&path)
            .map_err(|e| format!("save {}: {e}", path.display()))?;
        let bytes = std::fs::read(&path).map_err(|e| format!("read back {name}: {e}"))?;
        Ok(md5_hex(&bytes))
    };
    let save_gray = |name: &str, img: &image::GrayImage| -> Result<String, String> {
        let path = out_dir.join(name);
        img.save(&path)
            .map_err(|e| format!("save {}: {e}", path.display()))?;
        let bytes = std::fs::read(&path).map_err(|e| format!("read back {name}: {e}"))?;
        Ok(md5_hex(&bytes))
    };

    let aligned_img = bgr_to_rgb_image(&res.aligned_bgr, 512, 512);
    let restored_img = bgr_to_rgb_image(&res.restored_bgr, 512, 512);
    let final_img = bgr_to_rgb_image(&res.final_bgr, res.final_width, res.final_height);
    let argmax_img = image::GrayImage::from_raw(512, 512, res.argmax.clone())
        .expect("argmax buffer 512x512");
    let soft_u8: Vec<u8> = res
        .soft_mask
        .iter()
        .map(|&v| ((v * 255.0).round_ties_even() as i64).clamp(0, 255) as u8)
        .collect();
    let soft_img =
        image::GrayImage::from_raw(512, 512, soft_u8).expect("softmask buffer 512x512");

    let mut md5s = Vec::new();
    for (name, result) in [
        (format!("{tag}.aligned_512.png"), save_png(&format!("{tag}.aligned_512.png"), &aligned_img)),
        (format!("{tag}.restored.png"), save_png(&format!("{tag}.restored.png"), &restored_img)),
        (format!("{tag}.final.png"), save_png(&format!("{tag}.final.png"), &final_img)),
    ] {
        match result {
            Ok(m) => md5s.push((name, m)),
            Err(e) => {
                eprintln!("gfpgan: {e}");
                return ExitCode::from(1);
            }
        }
    }
    for (name, result) in [
        (format!("{tag}.argmax.png"), save_gray(&format!("{tag}.argmax.png"), &argmax_img)),
        (format!("{tag}.softmask.png"), save_gray(&format!("{tag}.softmask.png"), &soft_img)),
    ] {
        match result {
            Ok(m) => md5s.push((name, m)),
            Err(e) => {
                eprintln!("gfpgan: {e}");
                return ExitCode::from(1);
            }
        }
    }
    let md5_of = |name: &str| {
        md5s.iter()
            .find(|(n, _)| n == name)
            .map(|(_, m)| m.clone())
            .unwrap_or_default()
    };
    // --alpha (Tahap 5): final RGBA = final RGB + alpha passthrough
    // byte-identik (pasangan np.dstack([restored_rgb, alpha2])).
    // Alpha WAJIB L dengan dimensi == final; bila tidak cocok -> gagal
    // (bukan diam-diam di-resize — ukuran alpha adalah kontrak langkah 2).
    let mut final_rgba_md5: Option<String> = None;
    if let Some(alpha_path) = &alpha {
        let alpha_img = match image::open(alpha_path) {
            Ok(im) => im.to_luma8(),
            Err(e) => {
                eprintln!("gfpgan: cannot open alpha {}: {e}", alpha_path.display());
                return ExitCode::from(1);
            }
        };
        if (alpha_img.width(), alpha_img.height()) != (res.final_width, res.final_height) {
            eprintln!(
                "gfpgan: alpha {} berukuran {}x{}, harus {}x{} (= final)",
                alpha_path.display(),
                alpha_img.width(),
                alpha_img.height(),
                res.final_width,
                res.final_height
            );
            return ExitCode::from(1);
        }
        let mut rgba = image::RgbaImage::new(res.final_width, res.final_height);
        for y in 0..res.final_height {
            for x in 0..res.final_width {
                let rgb = final_img.get_pixel(x, y).0;
                let a = alpha_img.get_pixel(x, y).0[0];
                rgba.put_pixel(x, y, image::Rgba([rgb[0], rgb[1], rgb[2], a]));
            }
        }
        let rgba_name = format!("{tag}.final_rgba.png");
        let rgba_path = out_dir.join(&rgba_name);
        if let Err(e) = rgba.save(&rgba_path) {
            eprintln!("gfpgan: cannot save {}: {e}", rgba_path.display());
            return ExitCode::from(1);
        }
        let bytes = match std::fs::read(&rgba_path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("gfpgan: cannot read back {rgba_name}: {e}");
                return ExitCode::from(1);
            }
        };
        final_rgba_md5 = Some(md5_hex(&bytes));
    }
    let t = &res.timings;
    let det = &res.detection;
    let final_rgba_json = match &final_rgba_md5 {
        Some(m) => format!("\"{m}\""),
        None => "null".to_string(),
    };
    let meta = format!(
        "{{\n  \"tag\": \"{tag}\",\n  \"input\": \"{}\",\n  \"input_shape_hw\": [{h}, {w}],\n  \"n_faces\": 1,\n  \"n_faces_detected\": {n_faces_detected},\n  \"det_box_xyxy\": [{:.3}, {:.3}, {:.3}, {:.3}],\n  \"det_score\": {:.6},\n  \"det_landmarks_5\": [[{:.3}, {:.3}], [{:.3}, {:.3}], [{:.3}, {:.3}], [{:.3}, {:.3}], [{:.3}, {:.3}]],\n  \"affine\": [[{:.6}, {:.6}, {:.6}], [{:.6}, {:.6}, {:.6}]],\n  \"aligned_512_md5\": \"{}\",\n  \"restored_md5\": \"{}\",\n  \"final_md5\": \"{}\",\n  \"final_rgba_md5\": {final_rgba_json},\n  \"final_shape_hw\": [{}, {}],\n  \"times_s\": {{\"load_s\": {:.3}, \"retinaface_s\": {:.3}, \"align_s\": {:.3}, \"gfpgan_s\": {:.3}, \"parsenet_s\": {:.3}, \"paste_s\": {:.3}}},\n  \"peak_rss_mib\": {},\n  \"upscale\": {upscale},\n  \"threads\": {threads}\n}}\n",
        input.display(),
        det.box_xyxy[0], det.box_xyxy[1], det.box_xyxy[2], det.box_xyxy[3],
        det.score,
        det.landmarks[0][0], det.landmarks[0][1],
        det.landmarks[1][0], det.landmarks[1][1],
        det.landmarks[2][0], det.landmarks[2][1],
        det.landmarks[3][0], det.landmarks[3][1],
        det.landmarks[4][0], det.landmarks[4][1],
        res.affine[0][0], res.affine[0][1], res.affine[0][2],
        res.affine[1][0], res.affine[1][1], res.affine[1][2],
        md5_of(&format!("{tag}.aligned_512.png")),
        md5_of(&format!("{tag}.restored.png")),
        md5_of(&format!("{tag}.final.png")),
        res.final_height, res.final_width,
        load_s,
        t.detect.as_secs_f64(), t.align.as_secs_f64(), t.gfpgan.as_secs_f64(),
        t.parsenet.as_secs_f64(), t.paste.as_secs_f64(),
        peak_rss_kib()
            .map(|k| format!("{:.1}", k as f64 / 1024.0))
            .unwrap_or_else(|| "null".to_string()),
    );
    if let Err(e) = std::fs::write(out_dir.join(format!("{tag}.meta.json")), meta) {
        eprintln!("gfpgan: cannot write meta: {e}");
        return ExitCode::from(1);
    }
    if dump_float {
        // .npy v1.0, f32 LE, shape (512,512) — untuk bandingkan float langsung
        // dengan work/tahap4/torch/<tag>.softmask_float.npy.
        let header = "{'descr': '<f4', 'fortran_order': False, 'shape': (512, 512), }";
        let mut bytes = vec![0x93u8, b'N', b'U', b'M', b'P', b'Y', 1, 0];
        let mut h = header.as_bytes().to_vec();
        // Pad header (total setelah 10 byte magic+len) ke kelipatan 64.
        let total = 10 + h.len() + 1;
        let pad = (64 - total % 64) % 64;
        h.extend(std::iter::repeat(b' ').take(pad));
        h.push(b'\n');
        bytes.extend_from_slice(&(h.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&h);
        for &v in &res.soft_mask {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        if let Err(e) = std::fs::write(out_dir.join(format!("{tag}.softmask_float.npy")), bytes) {
            eprintln!("gfpgan: cannot write softmask float: {e}");
            return ExitCode::from(1);
        }
        // Dump intermediate paste-back (diagnosis): inv_restored + mask warp.
        let inv_img = bgr_to_rgb_image(&res.inv_restored_bgr, res.final_width, res.final_height);
        if let Err(e) = inv_img.save(out_dir.join(format!("{tag}.inv_restored.png"))) {
            eprintln!("gfpgan: cannot write inv_restored: {e}");
            return ExitCode::from(1);
        }
        let mw_u8: Vec<u8> = res
            .mask_warped
            .iter()
            .map(|&v| ((v * 255.0).round_ties_even() as i64).clamp(0, 255) as u8)
            .collect();
        let mw_img = image::GrayImage::from_raw(res.final_width, res.final_height, mw_u8)
            .expect("mask_warped buffer");
        if let Err(e) = mw_img.save(out_dir.join(format!("{tag}.mask_warped.png"))) {
            eprintln!("gfpgan: cannot write mask_warped: {e}");
            return ExitCode::from(1);
        }
    }
    println!(
        "[{tag}] det=1 score={:.6} times={{load {:.2}s, retina {:.2}s, align {:.3}s, gfpgan {:.2}s, parse {:.2}s, paste {:.3}s}} rss={:.1} MiB",
        det.score,
        load_s,
        t.detect.as_secs_f64(),
        t.align.as_secs_f64(),
        t.gfpgan.as_secs_f64(),
        t.parsenet.as_secs_f64(),
        t.paste.as_secs_f64(),
        peak_rss_kib().map(|k| k as f64 / 1024.0).unwrap_or(0.0),
    );
    ExitCode::from(0)
}

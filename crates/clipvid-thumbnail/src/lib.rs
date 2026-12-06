//! Fase 5c Tahap 1 — port modul cutout u2net (rembg 2.0.87) ke Rust native.
//!
//! Replikasi PERSIS pipeline Python (bukti kode di `rembg-venv`):
//! - `rembg/sessions/base.py::normalize`: RGB → resize LANCZOS 320×320 → bagi
//!   dengan max-piksel gambar (`/ max(np.max(im_ary), 1e-6)`, BUKAN /255) →
//!   `(x - mean) / std` ImageNet per kanal (f64 → f32) → NCHW fp32.
//! - `rembg/sessions/u2net.py::predict`: run ONNX, ambil **output 0 saja**
//!   dari 7 output → min-max PER GAMBAR `(pred-mi)/(ma-mi)` → `clip(0,1)*255`
//!   → uint8 (truncasi, bukan round) → resize LANCZOS ke ukuran asli.
//!
//! Catatan drift yang diketahui (diukur, bukan diasumsikan — lihat README):
//! crate `image` Lanczos3 ≠ PIL LANCZOS (aritmetika fixed-point vs f32).
//! Dampaknya diukur di gerbang parity (IoU + mean|diff|), bukan diabaikan.
//!
//! Batasan `ort` 1.16.3: hanya SATU `Environment` per proses (singleton).
//! `CutoutSession::new` hanya boleh dipanggil sekali per proses — CLI dan
//! tes e2e mematuhi ini (satu sesi dipakai untuk semua gambar).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{DynamicImage, GrayImage, RgbImage};
use ndarray::{Array, CowArray};
use ort::{Environment, GraphOptimizationLevel, LoggingLevel, Session, SessionBuilder, Value};

pub mod composite;
pub mod gfpgan;
pub mod numpy_rng;
pub mod pil;
pub mod pil_draw;
pub mod pil_resize;
pub mod text;
pub mod thumbnail_json;
pub mod upscale;
pub mod ziggurat;

/// Ukuran input model u2net (fixed `[1,3,320,320]`).
pub const INPUT_SIZE: u32 = 320;

/// ImageNet mean/std persis seperti `rembg/sessions/u2net.py`.
pub const IMAGENET_MEAN: [f64; 3] = [0.485, 0.456, 0.406];
pub const IMAGENET_STD: [f64; 3] = [0.229, 0.224, 0.225];

/// Nama input graf u2net (dipakai bila metadata sesi tidak menyebutkannya).
pub const FALLBACK_INPUT_NAME: &str = "input.1";

/// Waktu tiap tahap pipeline (diukur per panggilan `mask`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Timings {
    /// Resize 320 + normalisasi (di luar model).
    pub preprocess: Duration,
    /// `session.run` saja.
    pub inference: Duration,
    /// Min-max + u8 + resize balik (di luar model).
    pub postprocess: Duration,
}

/// Hasil satu pemanggilan cutout.
#[derive(Debug)]
pub struct MaskResult {
    /// Mask alpha (L, 0–255) pada ukuran ASLI gambar input.
    pub mask: GrayImage,
    pub timings: Timings,
}

/// Premultiply RGB dengan mask alpha — pasangan `rembg.naive_cutout`
/// (`rembg/bg.py:99-112`): `Image.composite(img, empty, mask)` dengan
/// `empty` RGBA transparan (0,0,0,0).
///
/// Terukur Tahap 5 (100,00% eksak vs `face_kartu_cutout.png`):
/// `RGB_out = (RGB_in * A + 127) // 255` per kanal (round-half-up;
/// `.5` eksak tidak pernah terjadi karena `RGB*A` bilangan bulat dan
/// `/255 = k+0,5` butuh `RGB*A = 255k+127,5`). Alpha = mask apa adanya.
/// KOREKSI terhadap SPEC_TAHAP5 §1.1 ("RGB byte-identik"): kalimat itu
/// SALAH — RGB cutout produksi TERBUKTI premultiplied (PSNR vs raw
/// 10,57 dB; rumus ini 100% eksak; PIL composite re-run 100%).
/// Tanpa premultiply, Real-ESRGAN menerima RGB mentah dan PSNR-vs-torch
/// jatuh ke 10,49 dB (G5-0b gagal) — lihat CATATAN_IMPLEMENTASI_TAHAP5.md.
pub fn premultiply_rgb(rgb: &RgbImage, mask: &GrayImage) -> image::RgbaImage {
    debug_assert_eq!((rgb.width(), rgb.height()), (mask.width(), mask.height()));
    let (w, h) = (rgb.width(), rgb.height());
    let mut out = image::RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let src = rgb.get_pixel(x, y).0;
            let a = mask.get_pixel(x, y).0[0] as u32;
            let mut px = [0u8; 4];
            for c in 0..3 {
                px[c] = ((src[c] as u32 * a + 127) / 255) as u8;
            }
            px[3] = a as u8;
            out.put_pixel(x, y, image::Rgba(px));
        }
    }
    out
}

/// Resize RGB ke 320×320 dengan LANCZOS **Pillow** (pasangan
/// `Image.resize((320,320), LANCZOS)` di `base.py::normalize`).
/// Sengaja TIDAK memakai `imageops::Lanczos3` — drift-nya terukur
/// (mean|diff| 0,064, max 12) dan cukup menggagalkan gerbang parity.
pub fn resize_320(rgb: &RgbImage) -> RgbImage {
    pil_resize::resize_rgb_pil(rgb, INPUT_SIZE, INPUT_SIZE)
}

/// Normalisasi rembg (`base.py::normalize`) untuk gambar yang SUDAH 320×320.
///
/// Urutan operasi dipertahankan persis seperti numpy (f64 lalu cast f32):
/// `im_ary / max(np.max(im_ary), 1e-6)` → `(x-mean)/std` per kanal → NCHW.
/// Keluar: flat `[1,3,320,320]` NCHW fp32 (panjang 307_200).
pub fn normalize_320(rgb320: &RgbImage) -> Vec<f32> {
    debug_assert_eq!(rgb320.width(), INPUT_SIZE);
    debug_assert_eq!(rgb320.height(), INPUT_SIZE);
    let raw = rgb320.as_raw();
    let max_px = raw.iter().fold(0u8, |a, &b| a.max(b));
    let scale = (max_px as f64).max(1e-6);
    let mut out = vec![0f32; 3 * 320 * 320];
    for (i, &px) in raw.iter().enumerate() {
        // `np.array(im)` HWC interleaved: piksel i -> kanal c = i % 3,
        // posisi spasial p = i / 3. NCHW: out[c*320*320 + p].
        let c = i % 3;
        let p = i / 3;
        let x = (px as f64) / scale;
        out[c * 320 * 320 + p] = ((x - IMAGENET_MEAN[c]) / IMAGENET_STD[c]) as f32;
    }
    out
}

/// Post-processing rembg (`u2net.py::predict`) untuk output mentah d0.
///
/// `raw`: output 0 model, `[1,1,320,320]` flat (panjang 102_400), f32.
/// Min-max PER GAMBAR → `clip(0,1)*255` → uint8 truncasi.
/// Kasus tepi `ma == mi` (output model konstan): `(x-mi)/(ma-mi)` = NaN di
/// f32, `clamp` melewatkan NaN, `as u8` (saturating cast Rust) → 0 — sama
/// dengan perilaku numpy `astype("uint8")` atas NaN di x86-64 (0).
pub fn postprocess_mask(raw: &[f32]) -> GrayImage {
    debug_assert_eq!(raw.len(), 320 * 320);
    let (mut mi, mut ma) = (f32::INFINITY, f32::NEG_INFINITY);
    for &v in raw {
        if v < mi {
            mi = v;
        }
        if v > ma {
            ma = v;
        }
    }
    let range = ma - mi;
    let mut buf = Vec::with_capacity(320 * 320);
    for &v in raw {
        let n = (v - mi) / range;
        buf.push((n.clamp(0.0, 1.0) * 255.0) as u8);
    }
    GrayImage::from_raw(INPUT_SIZE, INPUT_SIZE, buf)
        .expect("postprocess_mask: buffer 320x320")
}

/// Resize mask 320×320 kembali ke ukuran asli (pasangan
/// `mask.resize(img.size, LANCZOS)` di `u2net.py::predict`).
/// LANCZOS Pillow — lihat `resize_320` untuk alasannya.
pub fn resize_mask_back(mask320: &GrayImage, width: u32, height: u32) -> GrayImage {
    pil_resize::resize_gray_pil(mask320, width, height)
}

/// Opsi diagnosis untuk `CutoutSession::mask_debug` (bukan jalur produksi).
#[derive(Debug, Default)]
pub struct MaskDebug<'a> {
    /// Bila `Some`, simpan RGB 320×320 hasil resize Rust (pre-normalisasi).
    pub pre320_path: Option<&'a Path>,
    /// Bila `Some`, simpan output mentah d0 f32 LE 320×320 (pre-min-max).
    pub raw_path: Option<&'a Path>,
}

/// Sesi cutout u2net: satu `ort::Session` + `Environment` (sekali per proses).
pub struct CutoutSession {
    session: Session,
    /// Dipegang supaya `Environment` (singleton) hidup selama sesi dipakai.
    _env: Arc<Environment>,
    /// Nama input graf (dari metadata sesi; `"input.1"` untuk u2net resmi).
    pub input_name: String,
    /// Waktu memuat model (Environment + SessionBuilder + baca file).
    pub load_time: Duration,
}

impl CutoutSession {
    /// Muat `u2net.onnx` dari `model_path`.
    ///
    /// `intra_threads`: jumlah thread ORT (dikunci 2 di gerbang parity —
    /// sama dengan `torch.set_num_threads(2)` di skrip kerja; thread
    /// memengaruhi urutan reduksi floating-point).
    /// Optimasi graf: Level1 (Basic) — sama seperti rekomendasi STUDI-RUST.
    /// Arena CPU dibiarkan default (`ort` 1.16.3 tidak mengekspos
    /// penonaktifan arena di `SessionBuilder`); RSS diukur apa adanya.
    ///
    /// Dylib ONNX Runtime dimuat runtime via `ORT_DYLIB_PATH`
    /// (feature `load-dynamic`); `ort` 1.16.3 hanya panic bila minor
    /// dylib < 16 — dylib 1.32.0 dari `rembg-venv` hanya memicu warning.
    pub fn new(model_path: &Path, intra_threads: i16) -> Result<Self, String> {
        let t0 = Instant::now();
        let env = Environment::builder()
            .with_name("clipvid-cutout")
            .with_log_level(LoggingLevel::Warning)
            .build()
            .map_err(|e| format!("ort Environment: {e:?}"))?;
        let env = Arc::new(env);
        let session = SessionBuilder::new(&env)
            .map_err(|e| format!("ort SessionBuilder: {e:?}"))?
            .with_optimization_level(GraphOptimizationLevel::Level1)
            .map_err(|e| format!("ort optimization level: {e:?}"))?
            .with_intra_threads(intra_threads)
            .map_err(|e| format!("ort intra threads: {e:?}"))?
            .with_model_from_file(model_path)
            .map_err(|e| format!("ort load model {}: {e:?}", model_path.display()))?;
        let input_name = session
            .inputs
            .first()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| FALLBACK_INPUT_NAME.to_string());
        Ok(Self {
            session,
            _env: env,
            input_name,
            load_time: t0.elapsed(),
        })
    }

    /// Cutout satu gambar: mask alpha (L) pada ukuran asli input.
    ///
    /// Hanya output 0 dari 7 output model yang dipakai (rembg juga begitu);
    /// 6 side-output tidak pernah diminta/diolah.
    pub fn mask(&self, img: &DynamicImage) -> Result<MaskResult, String> {
        self.mask_debug(img, &MaskDebug::default())
    }

    /// Seperti `mask`, dengan dump tahap tengah untuk diagnosis drift.
    pub fn mask_debug(
        &self,
        img: &DynamicImage,
        debug: &MaskDebug,
    ) -> Result<MaskResult, String> {
        let rgb = img.to_rgb8();
        let (w, h) = (rgb.width(), rgb.height());

        let t0 = Instant::now();
        let small = resize_320(&rgb);
        if let Some(p) = debug.pre320_path {
            small
                .save(p)
                .map_err(|e| format!("dump pre320 {}: {e}", p.display()))?;
        }
        let input = normalize_320(&small);
        let preprocess = t0.elapsed();

        let array = CowArray::from(
            Array::from_shape_vec((1, 3, 320, 320), input)
                .map_err(|e| format!("input shape: {e}"))?
                .into_dyn(),
        );
        let value = Value::from_array(self.session.allocator(), &array)
            .map_err(|e| format!("ort input tensor: {e:?}"))?;

        let t0 = Instant::now();
        let outputs = self
            .session
            .run(vec![value])
            .map_err(|e| format!("ort run: {e:?}"))?;
        let inference = t0.elapsed();

        let t0 = Instant::now();
        let out0 = outputs.into_iter().next().ok_or("ort run: no outputs")?;
        let tensor = out0
            .try_extract::<f32>()
            .map_err(|e| format!("ort extract output 0: {e:?}"))?;
        let view = tensor.view();
        let view = &*view;
        if view.shape() != [1, 1, 320, 320] {
            return Err(format!("output 0 shape unexpected: {:?}", view.shape()));
        }
        let raw = view
            .as_slice()
            .ok_or("output 0 not contiguous")?;
        if let Some(p) = debug.raw_path {
            let bytes: Vec<u8> = raw.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(p, bytes)
                .map_err(|e| format!("dump raw {}: {e}", p.display()))?;
        }
        let mask320 = postprocess_mask(raw);
        let mask = resize_mask_back(&mask320, w, h);
        let postprocess = t0.elapsed();

        Ok(MaskResult {
            mask,
            timings: Timings {
                preprocess,
                inference,
                postprocess,
            },
        })
    }
}

/// RSS puncak proses ini (VmHWM, KiB) — untuk laporan waktu/RAM.
/// `None` bila `/proc/self/status` tidak bisa dibaca.
pub fn peak_rss_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))
        .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Nilai harapan dihitung dari `rembg/sessions/base.py::normalize`
    /// (rembg-venv, Python 3.12) pada gambar 320×320 sintetis — lihat
    /// `tests/` di README untuk perintah yang menghasilkannya. Gambar uji:
    /// semua piksel (10, 20, 30) kecuali piksel (0,0) = (255, 128, 64)
    /// (max gambar 255 → scale 255) dan piksel (319,319) = (0, 0, 0).
    fn expected_normalized() -> (usize, f32, f32, f32) {
        // Indeks NCHW: kanal c, posisi p = y*320+x.
        // p=0 (0,0): (255,128,64)/255 -> (1.0, 0.50196..., 0.25098...)
        //   c0: (1.0-0.485)/0.229 = 2.2489083
        //   c1: (0.50196078-0.456)/0.224 = 0.20518206
        //   c2: (0.25098039-0.406)/0.225 = -0.68897585
        // p=1 (1,0): (10,20,30)/255 -> (0.039215686, 0.078431375, 0.11764706)
        //   c0: (0.039215686-0.485)/0.229 = -1.9466547
        //   c1: (0.078431375-0.456)/0.224 = -1.6855743
        //   c2: (0.11764706-0.406)/0.225 = -1.2815685
        // p=102399 (319,319): (0,0,0) -> (-0.485/0.229, -0.456/0.224, -0.406/0.225)
        //   = (-2.1179039, -2.0357144, -1.8044444)
        (0, 2.2489083, 0.20518206, -0.68897585)
    }

    #[test]
    fn preprocessing_matches_rembg_python() {
        let mut img = RgbImage::new(320, 320);
        for p in img.pixels_mut() {
            *p = Rgb([10, 20, 30]);
        }
        img.put_pixel(0, 0, Rgb([255, 128, 64]));
        img.put_pixel(319, 319, Rgb([0, 0, 0]));
        let out = normalize_320(&img);
        assert_eq!(out.len(), 3 * 320 * 320);
        let (p, e0, e1, e2) = expected_normalized();
        // f64->f32 Python vs Rust: toleransi 1e-6 (satu ulp f32 di ~2.0).
        assert!((out[p] - e0).abs() < 1e-6, "ch0 p0: {} vs {e0}", out[p]);
        assert!((out[320 * 320 + p] - e1).abs() < 1e-6, "ch1 p0");
        assert!((out[2 * 320 * 320 + p] - e2).abs() < 1e-6, "ch2 p0");
        // Piksel (1,0): nilai dari rumus yang sama, dihitung mandiri di sini.
        let px = |v: f64, m: f64, s: f64| (((v / 255.0) - m) / s) as f32;
        assert!((out[1] - px(10.0, 0.485, 0.229)).abs() < 1e-6);
        assert!((out[320 * 320 + 1] - px(20.0, 0.456, 0.224)).abs() < 1e-6);
        assert!((out[2 * 320 * 320 + 1] - px(30.0, 0.406, 0.225)).abs() < 1e-6);
        // Piksel (319,319) = (0,0,0): (-mean/std).
        let last = 320 * 320 - 1;
        assert!((out[last] - (-0.485 / 0.229) as f32).abs() < 1e-6);
        assert!((out[320 * 320 + last] - (-0.456 / 0.224) as f32).abs() < 1e-6);
        assert!((out[2 * 320 * 320 + last] - (-0.406 / 0.225) as f32).abs() < 1e-6);
    }

    #[test]
    fn preprocessing_relative_max_boosts_dark_image() {
        // Jebakan findings-b §8 butir 6: pembagi = max GAMBAR, bukan 255.
        // Gambar max=51 -> scale 51, jadi piksel 51 -> 1.0 (bukan 0.2).
        let mut img = RgbImage::new(320, 320);
        for p in img.pixels_mut() {
            *p = Rgb([51, 51, 51]);
        }
        let out = normalize_320(&img);
        let expect = (((51.0f64 / 51.0) - 0.485) / 0.229) as f32;
        assert!((out[0] - expect).abs() < 1e-6, "{} vs {expect}", out[0]);
        // Dan gambar hitam total (max=0) tidak boleh NaN/inf: scale=1e-6.
        let black = RgbImage::new(320, 320);
        let out = normalize_320(&black);
        assert!(out.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn postprocess_minmax_and_truncation() {
        // raw 320x320: semua 0.0 kecuali satu piksel 2.0 dan satu -1.0.
        // mi=-1, ma=2 -> (v+1)/3: 0.0->1/3, 2.0->1.0, -1.0->0.0.
        // u8 truncasi: (1/3*255)=85.0 -> 85; 1.0*255=255; 0.0->0.
        let mut raw = vec![0.0f32; 320 * 320];
        raw[0] = 2.0;
        raw[1] = -1.0;
        let mask = postprocess_mask(&raw);
        assert_eq!(mask.get_pixel(0, 0).0[0], 255);
        assert_eq!(mask.get_pixel(1, 0).0[0], 0);
        assert_eq!(mask.get_pixel(2, 0).0[0], 85);
        // Kasus tepi ma==mi -> semua NaN -> u8 0 (bukan panic).
        let flat = vec![0.5f32; 320 * 320];
        let mask = postprocess_mask(&flat);
        assert!(mask.pixels().all(|p| p.0[0] == 0));
    }

    #[test]
    fn resize_roundtrip_keeps_size() {
        let img = RgbImage::new(280, 260);
        let small = resize_320(&img);
        assert_eq!((small.width(), small.height()), (320, 320));
        let mask = GrayImage::new(320, 320);
        let back = resize_mask_back(&mask, 280, 260);
        assert_eq!((back.width(), back.height()), (280, 260));
    }

    #[test]
    fn premultiply_matches_pil_composite() {
        // Nilai dari face_kartu_cutout.png vs face_crop_raw.png (Tahap 5):
        // rumus (v*a+127)//255 = 100,00% eksak. Kasus tepi:
        // a=255 -> v apa adanya; a=0 -> 0; a=128, v=161 -> (161*128+127)/255
        // = 20735/255 = 81 (81,31... -> 81).
        let mut rgb = RgbImage::new(2, 1);
        rgb.put_pixel(0, 0, Rgb([161, 33, 255]));
        rgb.put_pixel(1, 0, Rgb([200, 100, 50]));
        let mut mask = GrayImage::new(2, 1);
        mask.put_pixel(0, 0, image::Luma([128]));
        mask.put_pixel(1, 0, image::Luma([255]));
        let out = premultiply_rgb(&rgb, &mask);
        assert_eq!(out.get_pixel(0, 0).0, [81, 17, 128, 128]);
        assert_eq!(out.get_pixel(1, 0).0, [200, 100, 50, 255]);
        // a=0 -> RGB 0, alpha 0.
        mask.put_pixel(0, 0, image::Luma([0]));
        let out = premultiply_rgb(&rgb, &mask);
        assert_eq!(out.get_pixel(0, 0).0, [0, 0, 0, 0]);
    }
}

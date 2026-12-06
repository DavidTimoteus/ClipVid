//! Fase 5b — operasi piksel di atas PNG (crate `image`).
//!
//! KALIBRASI LUMA (diukur 5 Des 2026, frame nyata Nyolong — lihat
//! LAPORAN_FASE5B_STAGE1.md §2):
//! PIL `convert("L")` = rumus INTEGER 16-bit fixed-point
//! `(R*19595 + G*38470 + B*7471 + 0x8000) >> 16` — DIBUKTIKAN 0 piksel
//! berbeda vs PIL pada 3 frame nyata (all_0008, fin_01, src_01).
//! Rumus `(R*299+G*587+B*114+500)//1000` yang mula-mula dipakai SALAH:
//! 3.539/2.073.600 piksel berbeda 1 level (semua searah) → mean meleset
//! 0,0017 dan membalik 3 angka round-1 desimal di parity pertama.
//! Rumus float 0,299/0,587/0,114 juga salah (meleset s.d. 0,04 di crop).
//!
//! PNG di-decode crate `image` (lossless — RGB sama persis dengan PIL).

use image::{RgbImage, imageops::FilterType};
use std::path::Path;

/// Luma Rec.601 PIL per piksel (u8): (R*19595 + G*38470 + B*7471 + 0x8000) >> 16.
/// Koefisien 16-bit fixed-point Pillow (libImaging/Convert.c) — BUKAN
/// (299, 587, 114)/1000: yang itu meleset 1 level di ~0,17% piksel.
#[inline]
pub fn luma601_pixel(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 19595 + g as u32 * 38470 + b as u32 * 7471 + 0x8000) >> 16) as u8
}

/// Muat PNG sebagai RGB8. Gagal bila file bukan PNG / rusak.
pub fn load_rgb(path: &Path) -> Result<RgbImage, String> {
    let img = image::open(path)
        .map_err(|e| format!("gagal membuka PNG {}: {e}", path.display()))?;
    Ok(img.to_rgb8())
}

/// Mean luma (0-255) satu frame; crop = [y0, y1, x0, x1] atau None.
/// Mirror `common.frame_luma` (PIL convert("L") + mean).
/// Penjumlahan f64 sekuensial — mean dibulatkan Python ke 1 desimal di
/// semua pemakaian gerbang, jadi selisih urutan-jumlah (orde 1e-10)
/// tidak pernah mengubah angka tampil.
pub fn frame_luma(img: &RgbImage, crop: Option<[i64; 4]>) -> f64 {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let (y0, y1, x0, x1) = match crop {
        Some([a, b, c, d]) => (a, b, c, d),
        None => (0, h, 0, w),
    };
    let (y0, y1, x0, x1) = (
        y0.clamp(0, h),
        y1.clamp(0, h),
        x0.clamp(0, w),
        x1.clamp(0, w),
    );
    let mut sum: f64 = 0.0;
    let mut n: f64 = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x as u32, y as u32);
            sum += luma601_pixel(p[0], p[1], p[2]) as f64;
            n += 1.0;
        }
    }
    if n == 0.0 {
        0.0
    } else {
        sum / n
    }
}

/// Fraksi piksel di kotak [y0,y1) x [x0,x1) yang memenuhi predikat RGB.
/// Mirror pola `((box[...,0] > ..) & (..)).mean()` di video_gates.py.
pub fn frac_where(img: &RgbImage, y0: i64, y1: i64, x0: i64, x1: i64, pred: impl Fn(u8, u8, u8) -> bool) -> f64 {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let (y0, y1, x0, x1) = (
        y0.clamp(0, h),
        y1.clamp(0, h),
        x0.clamp(0, w),
        x1.clamp(0, w),
    );
    let mut hit: f64 = 0.0;
    let mut n: f64 = 0.0;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x as u32, y as u32);
            if pred(p[0], p[1], p[2]) {
                hit += 1.0;
            }
            n += 1.0;
        }
    }
    if n == 0.0 {
        0.0
    } else {
        hit / n
    }
}

/// Mean luma di dalam mask lingkaran (xx-cx)^2 + (yy-cy)^2 < r^2.
/// Mirror G8 flash: `np.mgrid[0:1920, 0:1080]` → yy = baris (0..1919),
/// xx = kolom (0..1079); center = [cx, cy] = [kolom, baris].
pub fn circle_luma(img: &RgbImage, cx: i64, cy: i64, radius: i64) -> f64 {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let r2 = radius * radius;
    let mut sum: f64 = 0.0;
    let mut n: f64 = 0.0;
    for y in 0..h {
        for x in 0..w {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy < r2 {
                let p = img.get_pixel(x as u32, y as u32);
                sum += luma601_pixel(p[0], p[1], p[2]) as f64;
                n += 1.0;
            }
        }
    }
    if n == 0.0 {
        0.0
    } else {
        sum / n
    }
}

/// Contact sheet G9: 4 kolom x 3 baris, thumbnail 270x480, background
/// (20,20,20), JPEG quality 85 — mirror eye_gate.py.
///
/// JUJUR (dicatat juga di laporan): sheet ini TIDAK dituntut md5-identik
/// dengan PIL — resize PIL default BICUBIC + encoder libjpeg ≠ crate
/// `image` (CatmullRom + zune-jpeg). Yang di-parity-kan hanya angka probe
/// luma + verdict + daftar frame. Resize di sini CatmullRom (pendekatan
/// bicubic yang tersedia di crate `image`).
pub fn contact_sheet(
    thumbs: &[RgbImage],
    out_path: &Path,
) -> Result<(), String> {
    let cols: u32 = 4;
    let rows: u32 = 3;
    let (tw, th) = (270u32, 480u32);
    let mut sheet = RgbImage::new(cols * tw, rows * th);
    for px in sheet.pixels_mut() {
        *px = image::Rgb([20, 20, 20]);
    }
    for (i, im) in thumbs.iter().enumerate() {
        let small = image::imageops::resize(im, tw, th, FilterType::CatmullRom);
        let ox = ((i as u32) % cols) * tw;
        let oy = ((i as u32) / cols) * th;
        image::imageops::overlay(&mut sheet, &small, ox as i64, oy as i64);
    }
    let f = std::fs::File::create(out_path)
        .map_err(|e| format!("gagal membuat {}: {e}", out_path.display()))?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(f, 85);
    enc.encode_image(&sheet)
        .map_err(|e| format!("gagal menulis JPEG {}: {e}", out_path.display()))?;
    Ok(())
}

/// Resize Lanczos KOMPATIBEL-PIL untuk citra grayscale u8.
///
/// Replikasi empiris `PIL.Image.resize(..., Image.LANCZOS)` (Pillow
/// 10.2.0), ditemukan Stage 3 lewat prototipe numpy atas 6 crop src
/// nyata (lihat `work/stage3-g7-drift/proto_pil_resize.py`):
/// - kernel Lanczos support 3, `sinc(x)*sinc(x/3)`, |x| < 3;
/// - pusat piksel output `center = (o + 0.5) * (in/out) - 0.5`;
/// - bobot dihitung f64 lalu **dinormalisasi SETELAH dipotong ke
///   rentang valid** (tepi: bobot piksel di luar gambar dibuang dulu,
///   baru dibagi jumlah — bukan sebaliknya; ini yang membedakan dari
///   crate `image`, yang menormalisasi sebelum memotong);
/// - **intermediate horizontal DIBULATKAN ke u8** (`floor(x+0.5)`,
///   dijepit 0..255) sebelum pass vertikal — tanpa ini 8-10% piksel
///   beda 1 level; dengan ini 0-14 piksel dari ~192 ribu;
/// - hasil akhir `floor(x+0.5)`, dijepit 0..255.
/// - penjumlahan SEQUENSIAL per piksel output (urutan indeks naik),
///   seperti loop C PIL — bukan matmul/BLAS.
///
/// Hasil: pada 6 crop nyata, 0-14 piksel beda vs PIL (dari ~192 ribu,
/// maks |Δ| = 1 level) dan SEMUA nilai G7 yang dibulatkan (mean|diff|
/// 2 desimal, r 3 desimal) IDENTIK dengan PIL — termasuk probe kritis
/// Nyolong f700 (0 piksel beda). Crate `image` Lanczos3 (f32, tanpa
/// pembulatan intermediate, normalisasi sebelum potong) memberi
/// 11-19 ribu piksel beda + drift mean|diff| s.d. -0,004 (f700:
/// 11,9945 vs PIL 11,9959 → tampil 11.99 vs 12.00) — DITOLAK untuk G7.
///
/// Hanya dipakai G7 (upscale ~1,28x di kedua klip + resize identitas
/// untuk vs_ref). Untuk downscale, `fscale = max(1, in/out)` melebarkan
/// support seperti PIL — belum diuji atas data nyata (tidak dipakai
/// suite ini); bila dipakai di luar G7, ukur dulu.
pub fn resize_lanczos_pil(img: &image::GrayImage, out_w: u32, out_h: u32) -> image::GrayImage {
    fn lanczos(x: f64) -> f64 {
        if x.abs() >= 3.0 {
            return 0.0;
        }
        if x == 0.0 {
            return 1.0;
        }
        let pix = std::f64::consts::PI * x;
        let s1 = pix.sin() / pix;
        let pix3 = pix / 3.0;
        let s2 = pix3.sin() / pix3;
        s1 * s2
    }
    /// Bobot satu sumbu: per piksel output, daftar (indeks input, bobot).
    fn axis_weights(n_in: usize, n_out: usize) -> Vec<Vec<(usize, f64)>> {
        let scale = n_in as f64 / n_out as f64;
        let fscale = scale.max(1.0);
        let mut all = Vec::with_capacity(n_out);
        for o in 0..n_out {
            let center = (o as f64 + 0.5) * scale - 0.5;
            let lo = (center - 3.0 * fscale).ceil() as i64;
            let hi = (center + 3.0 * fscale).floor() as i64;
            let mut ws: Vec<(usize, f64)> = vec![];
            for i in lo..=hi {
                if i < 0 || i as usize >= n_in {
                    continue;
                }
                ws.push((i as usize, lanczos((i as f64 - center) / fscale)));
            }
            // Normalisasi SETELAH potong (aturan tepi PIL).
            let sum: f64 = ws.iter().map(|(_, w)| w).sum();
            if sum != 0.0 {
                for (_, w) in ws.iter_mut() {
                    *w /= sum;
                }
            } else {
                // Jaring pengaman (tak pernah terjadi di G7 — bobot piksel
                // terdekat ke pusat selalu > 0): piksel terdekat saja.
                let nearest = (center.round() as i64).clamp(0, n_in as i64 - 1) as usize;
                ws = vec![(nearest, 1.0)];
            }
            all.push(ws);
        }
        all
    }
    fn round_u8(x: f64) -> u8 {
        // floor(x + 0.5), dijepit — pembulatan PIL (half-up, bukan half-even).
        (x + 0.5).floor().clamp(0.0, 255.0) as u8
    }
    let (w_in, h_in) = (img.width() as usize, img.height() as usize);
    let (w_out, h_out) = (out_w as usize, out_h as usize);
    let wx = axis_weights(w_in, w_out);
    let wy = axis_weights(h_in, h_out);
    // Pass horizontal -> intermediate u8 (pembulatan PIL).
    let mut horiz = vec![0u8; h_in * w_out];
    for y in 0..h_in {
        for (ox, ws) in wx.iter().enumerate() {
            let mut s = 0.0f64;
            for &(ix, wgt) in ws {
                s += img.get_pixel(ix as u32, y as u32)[0] as f64 * wgt;
            }
            horiz[y * w_out + ox] = round_u8(s);
        }
    }
    // Pass vertikal -> hasil akhir u8.
    let mut out = image::GrayImage::new(out_w, out_h);
    for (oy, ws) in wy.iter().enumerate() {
        for x in 0..w_out {
            let mut s = 0.0f64;
            for &(iy, wgt) in ws {
                s += horiz[iy * w_out + x] as f64 * wgt;
            }
            out.put_pixel(x as u32, oy as u32, image::Luma([round_u8(s)]));
        }
    }
    out
}

/// `mean|diff|` + Pearson r antara dua citra L (ukuran SAMA) — mirror
/// `_probe_luma_diff` (video_gates.py): `np.abs(fr - sr).mean()` +
/// `np.corrcoef(fr.ravel(), sr.ravel())[0, 1]` (f64).
pub fn probe_luma_diff(fr: &image::GrayImage, sr: &image::GrayImage) -> (f64, f64) {
    let (w, h) = (fr.width() as usize, fr.height() as usize);
    debug_assert_eq!((w, h), (sr.width() as usize, sr.height() as usize));
    let n = (w * h) as f64;
    let mut sum_abs = 0.0f64;
    let mut fa = Vec::with_capacity(w * h);
    let mut sa = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let f = fr.get_pixel(x as u32, y as u32)[0] as f64;
            let s = sr.get_pixel(x as u32, y as u32)[0] as f64;
            sum_abs += (f - s).abs();
            fa.push(f);
            sa.push(s);
        }
    }
    let d = sum_abs / n;
    let ma = fa.iter().sum::<f64>() / n;
    let mb = sa.iter().sum::<f64>() / n;
    let (mut num, mut va, mut vb) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..fa.len() {
        let da = fa[i] - ma;
        let db = sa[i] - mb;
        num += da * db;
        va += da * da;
        vb += db * db;
    }
    let r = num / (va * vb).sqrt();
    (d, r)
}

/// Crop citra L [y0,y1) x [x0,x1) — mirror slice numpy `im[y0:y1, x0:x1]`.
pub fn crop_gray(img: &image::GrayImage, crop: [i64; 4]) -> image::GrayImage {
    let (y0, y1, x0, x1) = (crop[0] as u32, crop[1] as u32, crop[2] as u32, crop[3] as u32);
    image::imageops::crop_imm(img, x0, y0, x1 - x0, y1 - y0).to_image()
}

/// Muat PNG sebagai citra L (luma601 Pillow, eksak — Stage 2).
pub fn load_luma(path: &Path) -> Result<image::GrayImage, String> {
    let rgb = load_rgb(path)?;
    let (w, h) = rgb.dimensions();
    let mut g = image::GrayImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let p = rgb.get_pixel(x, y);
            g.put_pixel(x, y, image::Luma([luma601_pixel(p[0], p[1], p[2])]));
        }
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma601_matches_pil_on_real_frames() {
        // Nilai PIL yang diukur langsung (python3 + PIL, 5 Des 2026):
        // fin_01.png (frame 200 Nyolong, 1080x1920): full 70.064365...,
        // crop_final [1300,1700,300,780] 50.118088... — bandingkan
        // mean Rust (dibulatkan 1 desimal seperti gerbang) + mentah.
        let p = std::path::Path::new(
            "/home/hatch/workspace/motion-klip/super-engine-rust/fase1-prototype/work/gate_video/fin_01.png",
        );
        if !p.is_file() {
            return;
        }
        let img = load_rgb(p).expect("PNG fixture harus bisa dibuka");
        assert_eq!((img.width(), img.height()), (1080, 1920));
        let full = frame_luma(&img, None);
        let crop = frame_luma(&img, Some([1300, 1700, 300, 780]));
        // PIL: full 70.06436535493827, crop 50.118088541666665.
        // Per-piksel kini IDENTIK dengan PIL (rumus 19595/38470/7471),
        // jadi mean hanya bisa berbeda oleh urutan penjumlahan (~1e-11).
        assert!(
            (full - 70.06436535493827).abs() < 1e-9,
            "mean luma full Rust {full} vs PIL 70.064365..."
        );
        assert!(
            (crop - 50.118088541666665).abs() < 1e-9,
            "mean luma crop Rust {crop} vs PIL 50.118088..."
        );
        // Dan setelah round Python 1 desimal: 70.1 / 50.1.
        // (fin_01.png adalah frame 200 render F1 — BUKAN render template;
        // angka 70.0 di laporan template berasal dari file lain. Yang
        // dicek di sini hanya kesetaraan rumus vs PIL pada file yang sama.)
    }

    #[test]
    fn resize_lanczos_pil_identity_and_constant() {
        // Resize identitas (480x400 -> 480x400, kasus vs_ref G7) harus
        // mengembalikan piksel yang sama persis.
        let mut g = image::GrayImage::new(8, 6);
        for y in 0..6 {
            for x in 0..8 {
                g.put_pixel(x, y, image::Luma([((x * 31 + y * 17) % 256) as u8]));
            }
        }
        let r = resize_lanczos_pil(&g, 8, 6);
        assert_eq!(r.as_raw(), g.as_raw());
        // Citra konstan harus tetap konstan (bobot ternormalisasi).
        let c = image::GrayImage::from_pixel(10, 7, image::Luma([123u8]));
        let rc = resize_lanczos_pil(&c, 13, 9);
        assert!(rc.pixels().all(|p| p[0] == 123));
        // probe_luma_diff: citra identik -> d=0, r=1.
        let (d, r) = probe_luma_diff(&g, &g);
        assert_eq!(d, 0.0);
        assert!((r - 1.0).abs() < 1e-12);
    }

    #[test]
    fn luma601_pixel_spot_values() {
        // (R*19595+G*38470+B*7471+0x8000)>>16 — sama dengan PIL convert("L"):
        assert_eq!(luma601_pixel(255, 255, 255), 255);
        assert_eq!(luma601_pixel(0, 0, 0), 0);
        assert_eq!(luma601_pixel(255, 0, 0), 76); // PIL: 76
        assert_eq!(luma601_pixel(0, 255, 0), 150); // PIL: 150
        assert_eq!(luma601_pixel(0, 0, 255), 29); // PIL: 29
        assert_eq!(luma601_pixel(128, 128, 128), 128);
    }
}

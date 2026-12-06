//! Port setia Pillow 13.0.0 `src/libImaging/Resample.c` (filter LANCZOS,
//! 8-bit) ke Rust — dipakai sebagai pengganti `imageops::Lanczos3`.
//!
//! Alasan: `image` Lanczos3 ≠ PIL LANCZOS (terukur: mean|diff| 0,064,
//! max 12 pada resize 280×270 → 320×320; 6,15% piksel berubah ±1).
//! Drift sekecil itu saja, lewat min-max mask u2net (×255), menjadi
//! mean|diff| mask 1,15 — cukup menggagalkan gerbang IoU ≥ 0,999 /
//! mean|diff| ≤ 1,0 pada cilukba_facecam. Satu-satunya jalan ke parity
//! adalah mereplikasi aritmetika PIL persis, bukan "Lanczos yang mirip".
//!
//! Yang direplikasi (dari `Resample.c`, Pillow 13.0.0 — sdist resmi,
//! diunduh via pip 5 Des 2026):
//! - `precompute_coeffs`: koefisien `double`; center = (xx+0,5)*scale;
//!   support = 3*filterscale (filterscale = max(scale,1)); xmin/xmax =
//!   `(int)(center ∓ support + 0,5)` dijepit ke [0, inSize]; bobot
//!   `lanczos((x+xmin-center+0,5)/filterscale)`; normalisasi bagi jumlah
//!   bobot (ww); tap di luar jendela = 0.
//! - `lanczos`: `-3,0 <= x < 3,0` → `sinc(x)*sinc(x/3)`; `sinc(0)=1`,
//!   `sinc(x)=sin(πx)/(πx)` — `f64::sin` Rust memanggil libm sistem yang
//!   sama dengan yang dipakai C, jadi hasilnya identik.
//! - `normalize_coeffs_8bpc`: kuantisasi fixed-point `PRECISION_BITS=22`:
//!   `kk = (int)(±0,5 + w * (1<<22))` (pembulatan ke terdekat, arah
//!   menjauhi nol untuk negatif — `as i32` Rust memotong ke nol, sama
//!   dengan cast C).
//! - Pass horizontal lalu vertikal (urutan `ImagingResampleInner`,
//!   `horizontal_first` — berlaku untuk semua ukuran yang dipakai modul
//!   ini): tiap pass mengakumulasi `ss = 1<<21 + Σ px*k` (i64 di sini;
//!   C memakai `int` — nilainya muat, ≤ ~1,5e9 < 2^31) lalu
//!   `clip8(ss) = clamp(ss >> 22, 0, 255)` (lookup table Pillow ekuivalen
//!   dengan clamp — transisi tabel di 0 dan 255, terverifikasi dari sumber).
//!   Keluaran tiap pass DIKUANTISASI ke u8 (bukan float) — pass kedua
//!   membaca u8 hasil pass pertama, persis seperti Pillow.
//! - Optimasi baris `ybox_first..ybox_last` di Pillow TIDAK direplikasi
//!   (hanya melewati baris yang tak terpakai; nilainya identik).
//!
//! Batasan: hanya mode 8-bit (RGB/L), box penuh (0,0,w,h) — persis yang
//! dipakai `rembg` (`resize(size, LANCZOS)` tanpa box).

use image::{GrayImage, RgbImage};

/// `PRECISION_BITS` Pillow (`32 - 8 - 2`).
const PRECISION_BITS: i32 = 22;
/// Offset pembulatan di akumulator (`1 << (PRECISION_BITS-1)`).
const ROUNDING: i64 = 1 << (PRECISION_BITS - 1);

fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let x = x * std::f64::consts::PI;
        x.sin() / x
    }
}

fn lanczos(x: f64) -> f64 {
    if (-3.0..3.0).contains(&x) {
        sinc(x) * sinc(x / 3.0)
    } else {
        0.0
    }
}

/// Satu sumbu: untuk tiap piksel output, (xmin, jumlah tap) + bobot
/// fixed-point (panjang `out_size * ksize`, tap di luar jendela = 0).
struct AxisCoeffs {
    ksize: usize,
    /// (xmin, count) per posisi output.
    bounds: Vec<(i32, i32)>,
    /// Bobot terkuantisasi, baris-major `[out][ksize]`.
    kk: Vec<i32>,
}

fn precompute_coeffs(in_size: i32, out_size: i32) -> AxisCoeffs {
    // box penuh: in0 = 0, in1 = in_size (float di C; eksak untuk integer).
    let scale = in_size as f64 / out_size as f64;
    let filterscale = if scale < 1.0 { 1.0 } else { scale };
    let support = 3.0 * filterscale;
    let ksize = support.ceil() as usize * 2 + 1;
    let inv_filterscale = 1.0 / filterscale;
    let mut bounds = Vec::with_capacity(out_size as usize);
    let mut kk = vec![0i32; out_size as usize * ksize];
    for xx in 0..out_size {
        let center = (xx as f64 + 0.5) * scale;
        // Cast C `(int)` memotong ke nol — `as i32` Rust sama.
        let mut xmin = (center - support + 0.5) as i32;
        if xmin < 0 {
            xmin = 0;
        }
        let mut xmax = (center + support + 0.5) as i32;
        if xmax > in_size {
            xmax = in_size;
        }
        let count = xmax - xmin;
        let mut weights = vec![0.0f64; ksize];
        let mut ww = 0.0f64;
        for x in 0..count {
            let w = lanczos((x as f64 + xmin as f64 - center + 0.5) * inv_filterscale);
            weights[x as usize] = w;
            ww += w;
        }
        if ww != 0.0 {
            for w in weights.iter_mut().take(count as usize) {
                *w /= ww;
            }
        }
        let base = xx as usize * ksize;
        for (i, &w) in weights.iter().enumerate() {
            // normalize_coeffs_8bpc: (int)(±0.5 + w * (1<<22)).
            kk[base + i] = if w < 0.0 {
                (-0.5 + w * (1i64 << PRECISION_BITS) as f64) as i32
            } else {
                (0.5 + w * (1i64 << PRECISION_BITS) as f64) as i32
            };
        }
        bounds.push((xmin, count));
    }
    AxisCoeffs { ksize, bounds, kk }
}

/// `clip8` Pillow: `clip8_lookups[(ss >> 22) + 640]` — ekuivalen dengan
/// `clamp(ss >> 22, 0, 255)` (transisi tabel tepat di 0 dan 255).
fn clip8(ss: i64) -> u8 {
    ((ss >> PRECISION_BITS) as i32).clamp(0, 255) as u8
}

/// Pass horizontal 8-bit: `src` (in_w × in_h, `channels` byte/px) →
/// (out_w × in_h). `channels` = 1 (L) atau 3 (RGB).
fn horizontal(src: &[u8], in_w: i32, in_h: i32, out_w: i32, channels: usize) -> Vec<u8> {
    let coeffs = precompute_coeffs(in_w, out_w);
    let mut out = vec![0u8; out_w as usize * in_h as usize * channels];
    for y in 0..in_h as usize {
        for x in 0..out_w as usize {
            let (xmin, count) = coeffs.bounds[x];
            let k = &coeffs.kk[x * coeffs.ksize..];
            for c in 0..channels {
                let mut ss: i64 = ROUNDING;
                for t in 0..count as usize {
                    let px = src[(y * in_w as usize + (xmin as usize + t)) * channels + c];
                    ss += px as i64 * k[t] as i64;
                }
                out[(y * out_w as usize + x) * channels + c] = clip8(ss);
            }
        }
    }
    out
}

/// Pass vertikal 8-bit: `src` (in_w × in_h) → (in_w × out_h).
fn vertical(src: &[u8], in_w: i32, in_h: i32, out_h: i32, channels: usize) -> Vec<u8> {
    let coeffs = precompute_coeffs(in_h, out_h);
    let mut out = vec![0u8; in_w as usize * out_h as usize * channels];
    for y in 0..out_h as usize {
        let (ymin, count) = coeffs.bounds[y];
        let k = &coeffs.kk[y * coeffs.ksize..];
        for x in 0..in_w as usize {
            for c in 0..channels {
                let mut ss: i64 = ROUNDING;
                for t in 0..count as usize {
                    let px = src[((ymin as usize + t) * in_w as usize + x) * channels + c];
                    ss += px as i64 * k[t] as i64;
                }
                out[(y * in_w as usize + x) * channels + c] = clip8(ss);
            }
        }
    }
    out
}

fn resample(src: &[u8], in_w: u32, in_h: u32, out_w: u32, out_h: u32, channels: usize) -> Vec<u8> {
    let (in_w, in_h, out_w, out_h) = (in_w as i32, in_h as i32, out_w as i32, out_h as i32);
    let need_horizontal = out_w != in_w;
    let need_vertical = out_h != in_h;
    if !need_horizontal && !need_vertical {
        return src.to_vec();
    }
    // Urutan ImagingResampleInner: horizontal dulu, kecuali tinggi mengecil
    // lebih dari 2× penurunan lebar.
    let horizontal_first = !((in_h - out_h) > 0 && (in_h - out_h) > (in_w - out_w) * 2);
    if horizontal_first {
        let tmp = if need_horizontal {
            horizontal(src, in_w, in_h, out_w, channels)
        } else {
            src.to_vec()
        };
        if need_vertical {
            vertical(&tmp, out_w, in_h, out_h, channels)
        } else {
            tmp
        }
    } else {
        let tmp = if need_vertical {
            vertical(src, in_w, in_h, out_h, channels)
        } else {
            src.to_vec()
        };
        if need_horizontal {
            horizontal(&tmp, in_w, out_h, out_w, channels)
        } else {
            tmp
        }
    }
}

/// Resize RGB persis `Image.resize((w,h), Image.Resampling.LANCZOS)`.
pub fn resize_rgb_pil(src: &RgbImage, out_w: u32, out_h: u32) -> RgbImage {
    let buf = resample(src.as_raw(), src.width(), src.height(), out_w, out_h, 3);
    RgbImage::from_raw(out_w, out_h, buf).expect("resize_rgb_pil: buffer size")
}

/// Resize L persis `Image.resize((w,h), Image.Resampling.LANCZOS)`.
pub fn resize_gray_pil(src: &GrayImage, out_w: u32, out_h: u32) -> GrayImage {
    let buf = resample(src.as_raw(), src.width(), src.height(), out_w, out_h, 1);
    GrayImage::from_raw(out_w, out_h, buf).expect("resize_gray_pil: buffer size")
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    /// Fixture: gambar 7×5 acak deterministis + tepi tajam.
    /// Nilai harapan = Pillow 13.0.0 `resize(..., LANCZOS)`, dibuat oleh
    /// `scripts/make_resize_fixtures.py`; file tersimpan di `tests/data/`.
    fn load_fixture(name: &str) -> RgbImage {
        let path = format!(
            "{}/tests/data/{}",
            env!("CARGO_MANIFEST_DIR"),
            name
        );
        image::open(path).unwrap().to_rgb8()
    }

    #[test]
    fn pil_resize_matches_pillow_up_and_down() {
        let src = load_fixture("resize_src.png");
        for (name, w, h) in [
            ("resize_up_16x11.png", 16, 11),
            ("resize_down_4x3.png", 4, 3),
            ("resize_320x320.png", 320, 320),
        ] {
            let expected = load_fixture(name);
            let got = resize_rgb_pil(&src, w, h);
            assert_eq!(got.dimensions(), (w, h), "{name}: size");
            let diff: u32 = got
                .pixels()
                .zip(expected.pixels())
                .map(|(a, b)| {
                    a.0.iter()
                        .zip(b.0.iter())
                        .map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs())
                        .sum::<u32>()
                })
                .sum();
            assert_eq!(diff, 0, "{name}: total |diff| vs Pillow = {diff}");
        }
    }

    #[test]
    fn pil_resize_gray_matches_pillow() {
        // Sumber L = Pillow convert("L") dari sumber RGB yang sama (Rec.601);
        // JANGAN image::to_luma8 (Rec.709) — itu luma yang berbeda.
        let src = image::open(format!(
            "{}/tests/data/resize_src_gray.png",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
        .to_luma8();
        let expected = image::open(format!(
            "{}/tests/data/resize_gray_16x11.png",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
        .to_luma8();
        let got = resize_gray_pil(&src, 16, 11);
        let diff: u32 = got
            .pixels()
            .zip(expected.pixels())
            .map(|(a, b)| (a.0[0] as i32 - b.0[0] as i32).unsigned_abs())
            .sum();
        assert_eq!(diff, 0, "gray total |diff| vs Pillow = {diff}");
    }

    #[test]
    fn pil_resize_identity_is_copy() {
        let mut src = RgbImage::new(9, 7);
        for (x, y, p) in src.enumerate_pixels_mut() {
            *p = Rgb([x as u8, y as u8, (x + y) as u8]);
        }
        let got = resize_rgb_pil(&src, 9, 7);
        assert_eq!(got.as_raw(), src.as_raw());
    }
}

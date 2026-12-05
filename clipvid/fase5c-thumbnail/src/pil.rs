//! Port operasi piksel Pillow 10.2.0 (yang dipakai builder v4) ke Rust.
//!
//! Setiap fungsi mereplikasi aritmetika sumber C Pillow yang dikutip di
//! komentarnya — bukan "operasi yang mirip". Sumber:
//! `/tmp/pillow-10.2.0/src/libImaging/{BoxBlur,UnsharpMask,Blend,Convert,
//! AlphaComposite,RankFilter}.c` + `src/PIL/ImageEnhance.py` +
//! `lucia_v2_facecam.py::cover_crop/smootherstep`.
//!
//! Konvensi yang dijaga di semua fungsi:
//! - Cast ke u8 = **truncasi** (seperti cast C / `astype(np.uint8)` numpy),
//!   KECUALI dinyatakan lain (mis. `clip8` UnsharpMask yang juga truncasi
//!   lewat cast C setelah `clip8`).
//! - Aritmetika float Pillow = f32 (`float` C); numpy builder = f32/f64
//!   sesuai dtype array-nya (disebut per fungsi di `composite.rs`).
//! - `as u8` Rust = truncasi ke nol untuk nilai dalam jangkauan (sama
//!   seperti cast C); untuk nilai di luar jangkauan dipakai clip eksplisit
//!   dulu (C punya perilaku UB di sana — builder tidak pernah memicunya).

use image::{GrayImage, RgbImage, RgbaImage};

use crate::pil_resize::{resize_gray_pil, resize_rgb_pil};

// ---------------------------------------------------------------------------
// Utilitas integer Pillow (ImagingUtils.h)
// ---------------------------------------------------------------------------

/// `SHIFTFORDIV255(a) = (((a >> 8) + a) >> 8)`.
#[inline]
pub fn shift_for_div255(a: u32) -> u32 {
    ((a >> 8) + a) >> 8
}

/// `DIV255(a)`: `(tmp = a + 128, SHIFTFORDIV255(tmp))`.
#[inline]
pub fn div255(a: u32) -> u32 {
    shift_for_div255(a + 128)
}

/// `BLEND(mask, in1, in2) = DIV255(in1*(255-mask) + in2*mask)`.
#[inline]
pub fn blend_u8(mask: u8, in1: u8, in2: u8) -> u8 {
    div255(in1 as u32 * (255 - mask as u32) + in2 as u32 * mask as u32) as u8
}

/// `MULDIV255(a, b) = SHIFTFORDIV255(a*b + 128)`.
#[inline]
pub fn muldiv255(a: u32, b: u32) -> u32 {
    shift_for_div255(a * b + 128)
}

/// `clip8` UnsharpMask.c: `>=255 -> 255, <=0 -> 0, else v`.
#[inline]
pub fn clip8(v: i32) -> u8 {
    if v >= 255 {
        255
    } else if v <= 0 {
        0
    } else {
        v as u8
    }
}

/// Pembulatan Python `round()` (half-even) untuk f64 — dipakai `cover_crop`
/// (`round(w*s)`) dan `measure_grid`/`SHIFT` (via `round` di builder).
/// `f32::round` Rust = half-away — JANGAN dipakai di sini.
pub fn round_half_even_f64(v: f64) -> f64 {
    let fl = v.floor();
    let frac = v - fl;
    if frac < 0.5 {
        fl
    } else if frac > 0.5 {
        fl + 1.0
    } else if fl % 2.0 == 0.0 {
        fl
    } else {
        fl + 1.0
    }
}

/// `smootherstep(x) = x^3 (x(6x-15)+10)` — f64, seperti Python di
/// `lucia_v2_facecam.py`.
pub fn smootherstep(x: f64) -> f64 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

// ---------------------------------------------------------------------------
// GaussianBlur — BoxBlur.c: ImagingGaussianBlur + ImagingBoxBlur +
// ImagingHorizontalBoxBlur + ImagingLineBoxBlur{8,32}
// ---------------------------------------------------------------------------

/// `_gaussian_blur_radius(radius, passes=3)` — f32, persis C.
fn gaussian_blur_radius(radius: f32, passes: f32) -> f32 {
    let sigma2 = radius * radius / passes;
    let l = ((12.0 * sigma2 + 1.0).sqrt() - 1.0) / 2.0;
    let l = l.floor();
    let a = (2.0 * l + 1.0) * (l * (l + 1.0) - 3.0 * sigma2)
        / (6.0 * (sigma2 - (l + 1.0) * (l + 1.0)));
    l + a
}

struct BoxBlurParams {
    radius: i32,
    ww: u32,
    fw: u32,
    edge_a: i32,
    edge_b: i32,
}

fn box_blur_params(float_radius: f32, xsize: i32) -> BoxBlurParams {
    let radius = float_radius as i32; // cast C (int): truncasi ke nol
    let ww = ((1u32 << 24) as f32 / (float_radius * 2.0 + 1.0)) as u32;
    let fw = ((1u32 << 24).wrapping_sub(((radius * 2 + 1) as u32).wrapping_mul(ww))) / 2;
    let edge_a = (radius + 1).min(xsize);
    let edge_b = (xsize - radius - 1).max(0);
    BoxBlurParams {
        radius,
        ww,
        fw,
        edge_a,
        edge_b,
    }
}

/// `ImagingLineBoxBlur8` — satu baris u8. `line_in`/`line_out` panjang xsize.
fn line_box_blur_8(line_out: &mut [u8], line_in: &[u8], p: &BoxBlurParams) {
    let lastx = line_in.len() as i32 - 1;
    let radius = p.radius;
    // acc awal: lineIn[0]*(radius+1) + sum lineIn[0..edgeA-2] + lineIn[last]*(radius-edgeA+1)
    let mut acc: u32 = line_in[0] as u32 * (radius + 1) as u32;
    for x in 0..(p.edge_a - 1) {
        acc = acc.wrapping_add(line_in[x as usize] as u32);
    }
    acc = acc.wrapping_add(line_in[lastx as usize] as u32 * (radius - p.edge_a + 1) as u32);
    // Tiga cabang persis C (edgeA <= edgeB vs >).
    if p.edge_a <= p.edge_b {
        for x in 0..p.edge_a {
            acc = acc
                .wrapping_add(line_in[(x + radius) as usize] as u32)
                .wrapping_sub(line_in[0] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[0] as u32 + line_in[(x + radius + 1) as usize] as u32)
                    .wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
        for x in p.edge_a..p.edge_b {
            acc = acc
                .wrapping_add(line_in[(x + radius) as usize] as u32)
                .wrapping_sub(line_in[(x - radius - 1) as usize] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[(x - radius - 1) as usize] as u32
                    + line_in[(x + radius + 1) as usize] as u32)
                    .wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
        for x in p.edge_b..=lastx {
            acc = acc
                .wrapping_add(line_in[lastx as usize] as u32)
                .wrapping_sub(line_in[(x - radius - 1) as usize] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[(x - radius - 1) as usize] as u32 + line_in[lastx as usize] as u32)
                    .wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
    } else {
        for x in 0..p.edge_b {
            acc = acc
                .wrapping_add(line_in[(x + radius) as usize] as u32)
                .wrapping_sub(line_in[0] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[0] as u32 + line_in[(x + radius + 1) as usize] as u32)
                    .wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
        for x in p.edge_b..p.edge_a {
            acc = acc
                .wrapping_add(line_in[lastx as usize] as u32)
                .wrapping_sub(line_in[0] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[0] as u32 + line_in[lastx as usize] as u32).wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
        for x in p.edge_a..=lastx {
            acc = acc
                .wrapping_add(line_in[lastx as usize] as u32)
                .wrapping_sub(line_in[(x - radius - 1) as usize] as u32);
            let bulk = acc.wrapping_mul(p.ww).wrapping_add(
                (line_in[(x - radius - 1) as usize] as u32 + line_in[lastx as usize] as u32)
                    .wrapping_mul(p.fw),
            );
            line_out[x as usize] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
        }
    }
}

/// `ImagingLineBoxBlur32` — satu baris RGBA (4 kanal, masing-masing u8).
/// `line_in`/`line_out`: slice piksel `[r,g,b,a]` datar, panjang xsize*4.
fn line_box_blur_32(line_out: &mut [u8], line_in: &[u8], p: &BoxBlurParams) {
    let npx = line_in.len() / 4;
    let lastx = npx as i32 - 1;
    let radius = p.radius;
    let mut acc = [0u32; 4];
    for c in 0..4 {
        acc[c] = line_in[c] as u32 * (radius + 1) as u32;
        for x in 0..(p.edge_a - 1) {
            acc[c] = acc[c].wrapping_add(line_in[(x as usize) * 4 + c] as u32);
        }
        acc[c] = acc[c]
            .wrapping_add(line_in[(lastx as usize) * 4 + c] as u32 * (radius - p.edge_a + 1) as u32);
    }
    // Implementasi eksplisit per cabang (C memakai left/right berbeda dari
    // sub/add di dua tempat) — tulis langsung supaya tidak salah.
    if p.edge_a <= p.edge_b {
        for x in 0..p.edge_a {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[((x + radius) as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[c] as u32 + line_in[((x + radius + 1) as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
        for x in p.edge_a..p.edge_b {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[((x + radius) as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[((x - radius - 1) as usize) * 4 + c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[((x - radius - 1) as usize) * 4 + c] as u32
                        + line_in[((x + radius + 1) as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
        for x in p.edge_b..=lastx {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[(lastx as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[((x - radius - 1) as usize) * 4 + c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[((x - radius - 1) as usize) * 4 + c] as u32
                        + line_in[(lastx as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
    } else {
        for x in 0..p.edge_b {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[((x + radius) as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[c] as u32 + line_in[((x + radius + 1) as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
        for x in p.edge_b..p.edge_a {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[(lastx as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[c] as u32 + line_in[(lastx as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
        for x in p.edge_a..=lastx {
            for c in 0..4 {
                acc[c] = acc[c]
                    .wrapping_add(line_in[(lastx as usize) * 4 + c] as u32)
                    .wrapping_sub(line_in[((x - radius - 1) as usize) * 4 + c] as u32);
                let bulk = acc[c].wrapping_mul(p.ww).wrapping_add(
                    (line_in[((x - radius - 1) as usize) * 4 + c] as u32
                        + line_in[(lastx as usize) * 4 + c] as u32)
                        .wrapping_mul(p.fw),
                );
                line_out[(x as usize) * 4 + c] = ((bulk.wrapping_add(1 << 23)) >> 24) as u8;
            }
        }
    }
}

/// Satu pass box-blur horizontal pada buffer u8 (1 kanal), in-place aman
/// (tiap baris dibaca utuh dulu — sama seperti C yang memakai lineOut
/// sementara bila in==out).
fn box_blur_horizontal_8(buf: &mut [u8], w: usize, h: usize, float_radius: f32) {
    if float_radius == 0.0 {
        return;
    }
    let p = box_blur_params(float_radius, w as i32);
    let mut line_in = vec![0u8; w];
    let mut line_out = vec![0u8; w];
    for y in 0..h {
        line_in.copy_from_slice(&buf[y * w..(y + 1) * w]);
        line_box_blur_8(&mut line_out, &line_in, &p);
        buf[y * w..(y + 1) * w].copy_from_slice(&line_out);
    }
}

/// Satu pass box-blur vertikal pada buffer u8 (1 kanal): kumpulkan kolom,
/// blur sebagai baris, sebar kembali. Ekuivalen dengan transpose → blur
/// horizontal → transpose (transpose adalah permutasi eksak, tanpa aritmetika).
fn box_blur_vertical_8(buf: &mut [u8], w: usize, h: usize, float_radius: f32) {
    if float_radius == 0.0 {
        return;
    }
    let p = box_blur_params(float_radius, h as i32);
    let mut col_in = vec![0u8; h];
    let mut col_out = vec![0u8; h];
    for x in 0..w {
        for y in 0..h {
            col_in[y] = buf[y * w + x];
        }
        line_box_blur_8(&mut col_out, &col_in, &p);
        for y in 0..h {
            buf[y * w + x] = col_out[y];
        }
    }
}

fn box_blur_horizontal_32(buf: &mut [u8], w: usize, h: usize, float_radius: f32) {
    if float_radius == 0.0 {
        return;
    }
    let p = box_blur_params(float_radius, w as i32);
    let mut line_in = vec![0u8; w * 4];
    let mut line_out = vec![0u8; w * 4];
    for y in 0..h {
        line_in.copy_from_slice(&buf[y * w * 4..(y + 1) * w * 4]);
        line_box_blur_32(&mut line_out, &line_in, &p);
        buf[y * w * 4..(y + 1) * w * 4].copy_from_slice(&line_out);
    }
}

fn box_blur_vertical_32(buf: &mut [u8], w: usize, h: usize, float_radius: f32) {
    if float_radius == 0.0 {
        return;
    }
    let p = box_blur_params(float_radius, h as i32);
    let mut col_in = vec![0u8; h * 4];
    let mut col_out = vec![0u8; h * 4];
    for x in 0..w {
        for y in 0..h {
            col_in[y * 4..(y + 1) * 4].copy_from_slice(&buf[(y * w + x) * 4..(y * w + x) * 4 + 4]);
        }
        line_box_blur_32(&mut col_out, &col_in, &p);
        for y in 0..h {
            buf[(y * w + x) * 4..(y * w + x) * 4 + 4]
                .copy_from_slice(&col_out[y * 4..(y + 1) * 4]);
        }
    }
}

/// `ImageFilter.GaussianBlur(radius)` pada 'L' — `ImagingGaussianBlur(..., 3)`.
pub fn gaussian_blur_gray(img: &GrayImage, radius: f32) -> GrayImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut buf = img.as_raw().to_vec();
    let r = gaussian_blur_radius(radius, 3.0);
    for _ in 0..3 {
        box_blur_horizontal_8(&mut buf, w, h, r);
    }
    for _ in 0..3 {
        box_blur_vertical_8(&mut buf, w, h, r);
    }
    GrayImage::from_raw(w as u32, h as u32, buf).expect("gaussian_blur_gray: buffer")
}

/// `ImageFilter.GaussianBlur(radius)` pada RGBA (32-bit path).
pub fn gaussian_blur_rgba(img: &RgbaImage, radius: f32) -> RgbaImage {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut buf = img.as_raw().to_vec();
    let r = gaussian_blur_radius(radius, 3.0);
    for _ in 0..3 {
        box_blur_horizontal_32(&mut buf, w, h, r);
    }
    for _ in 0..3 {
        box_blur_vertical_32(&mut buf, w, h, r);
    }
    RgbaImage::from_raw(w as u32, h as u32, buf).expect("gaussian_blur_rgba: buffer")
}

// ---------------------------------------------------------------------------
// MaxFilter — RankFilter.c: expand(size//2, fill=0) + rank max.
// Untuk max, padding 0 == jendela terpotong (nilai 0 tidak pernah menang
// kecuali semua 0). Separable: max persegi = max baris lalu max kolom.
// ---------------------------------------------------------------------------

/// Sliding max 1D, jendela [i-r, i+r], di luar gambar = 0 (deque, O(n)).
fn sliding_max_1d(input: &[u8], r: usize) -> Vec<u8> {
    let n = input.len();
    let w = 2 * r + 1;
    // Pad 0 di kedua sisi, lalu sliding max standar.
    let mut padded = vec![0u8; n + 2 * r];
    padded[r..r + n].copy_from_slice(input);
    let mut out = vec![0u8; n];
    let mut deque: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    for i in 0..padded.len() {
        while let Some(&back) = deque.back() {
            if padded[back] <= padded[i] {
                deque.pop_back();
            } else {
                break;
            }
        }
        deque.push_back(i);
        if i >= w - 1 {
            let start = i + 1 - w;
            while let Some(&front) = deque.front() {
                if front < start {
                    deque.pop_front();
                } else {
                    break;
                }
            }
            if start < n {
                out[start] = padded[*deque.front().unwrap()];
            }
        }
    }
    out
}

/// `ImageFilter.MaxFilter(size)` pada 'L' (size ganjil).
pub fn max_filter_gray(img: &GrayImage, size: u32) -> GrayImage {
    debug_assert!(size % 2 == 1);
    let r = (size / 2) as usize;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let mut buf = img.as_raw().to_vec();
    // Horizontal.
    for y in 0..h {
        let row = sliding_max_1d(&buf[y * w..(y + 1) * w], r);
        buf[y * w..(y + 1) * w].copy_from_slice(&row);
    }
    // Vertikal.
    let mut col_in = vec![0u8; h];
    let mut col_out;
    for x in 0..w {
        for y in 0..h {
            col_in[y] = buf[y * w + x];
        }
        col_out = sliding_max_1d(&col_in, r);
        for y in 0..h {
            buf[y * w + x] = col_out[y];
        }
    }
    GrayImage::from_raw(w as u32, h as u32, buf).expect("max_filter_gray: buffer")
}

// ---------------------------------------------------------------------------
// UnsharpMask — UnsharpMask.c (blur Gaussian radius, lalu koreksi per piksel)
// ---------------------------------------------------------------------------

/// `ImageFilter.UnsharpMask(radius, percent, threshold)` pada RGB.
/// `diff * percent / 100` = pembagian integer C (truncasi ke nol).
pub fn unsharp_mask_rgb(img: &RgbImage, radius: f32, percent: i32, threshold: i32) -> RgbImage {
    let (w, h) = (img.width(), img.height());
    // Blur dilakukan pada RGB sebagai 3 kanal (path image32 Pillow mem-blur
    // ke-4 kanal termasuk alpha=255 yang tetap 255; hasil RGB-nya sama).
    let mut blurred = img.clone();
    {
        let mut buf = Vec::with_capacity((w * h * 3) as usize);
        for px in img.pixels() {
            buf.extend_from_slice(&px.0);
        }
        // Blur per kanal via jalur 8-bit (sama seperti blur 32-bit per kanal,
        // karena tiap kanal independen).
        for c in 0..3 {
            let mut ch: Vec<u8> = img.pixels().map(|px| px.0[c]).collect();
            let r = gaussian_blur_radius(radius, 3.0);
            for _ in 0..3 {
                box_blur_horizontal_8(&mut ch, w as usize, h as usize, r);
            }
            for _ in 0..3 {
                box_blur_vertical_8(&mut ch, w as usize, h as usize, r);
            }
            for (i, v) in ch.into_iter().enumerate() {
                buf[i * 3 + c] = v;
            }
        }
        blurred = RgbImage::from_raw(w, h, buf).expect("unsharp blur buffer");
    }
    let mut out = RgbImage::new(w, h);
    for (i, (a, b)) in img.pixels().zip(blurred.pixels()).enumerate() {
        let mut px = [0u8; 3];
        for c in 0..3 {
            let diff = a.0[c] as i32 - b.0[c] as i32;
            px[c] = if diff.abs() > threshold {
                clip8(a.0[c] as i32 + diff * percent / 100)
            } else {
                a.0[c]
            };
        }
        out.put_pixel((i as u32) % w, (i as u32) / w, image::Rgb(px));
    }
    out
}

// ---------------------------------------------------------------------------
// Blend / Enhance — Blend.c + ImageEnhance.py
// ---------------------------------------------------------------------------

/// `Image.blend(a, b, alpha)` — f32, truncasi ke u8 (alpha dalam [0,1]);
/// cabang ekstrapolasi (alpha di luar [0,1]) dengan clip.
pub fn blend_u8_scalar(a: u8, b: u8, alpha: f32) -> u8 {
    if alpha == 0.0 {
        a
    } else if alpha == 1.0 {
        b
    } else if (0.0..=1.0).contains(&alpha) {
        (a as f32 + alpha * (b as f32 - a as f32)) as u8
    } else {
        let temp = a as f32 + alpha * (b as f32 - a as f32);
        if temp <= 0.0 {
            0
        } else if temp >= 255.0 {
            255
        } else {
            temp as u8
        }
    }
}

pub fn blend_gray(a: &GrayImage, b: &GrayImage, alpha: f32) -> GrayImage {
    debug_assert_eq!(a.dimensions(), b.dimensions());
    let buf: Vec<u8> = a
        .pixels()
        .zip(b.pixels())
        .map(|(x, y)| blend_u8_scalar(x.0[0], y.0[0], alpha))
        .collect();
    GrayImage::from_raw(a.width(), a.height(), buf).expect("blend_gray: buffer")
}

pub fn blend_rgb(a: &RgbImage, b: &RgbImage, alpha: f32) -> RgbImage {
    debug_assert_eq!(a.dimensions(), b.dimensions());
    let mut buf = Vec::with_capacity(a.as_raw().len());
    for (x, y) in a.as_raw().iter().zip(b.as_raw().iter()) {
        buf.push(blend_u8_scalar(*x, *y, alpha));
    }
    RgbImage::from_raw(a.width(), a.height(), buf).expect("blend_rgb: buffer")
}

/// `ImageEnhance.Brightness(img).enhance(f)` = blend(hitam, img, f).
pub fn brightness_rgb(img: &RgbImage, factor: f32) -> RgbImage {
    let black = RgbImage::new(img.width(), img.height());
    blend_rgb(&black, img, factor)
}

pub fn brightness_gray(img: &GrayImage, factor: f32) -> GrayImage {
    let black = GrayImage::new(img.width(), img.height());
    blend_gray(&black, img, factor)
}

/// Rata-rata (mean) gambar 'L' sebagai f64 — `ImageStat.Stat(L).mean[0]`.
pub fn gray_mean(img: &GrayImage) -> f64 {
    let sum: u64 = img.pixels().map(|p| p.0[0] as u64).sum();
    sum as f64 / (img.width() as f64 * img.height() as f64)
}

/// `ImageEnhance.Contrast(img).enhance(f)`: degenerate = abu solid
/// `int(mean_L + 0.5)`; lalu blend(degenerate, img, f).
pub fn contrast_rgb(img: &RgbImage, factor: f32) -> RgbImage {
    let mean = (gray_mean(&grayscale(img)) + 0.5) as u8;
    let deg = RgbImage::from_pixel(img.width(), img.height(), image::Rgb([mean, mean, mean]));
    blend_rgb(&deg, img, factor)
}

pub fn contrast_gray(img: &GrayImage, factor: f32) -> GrayImage {
    let mean = (gray_mean(img) + 0.5) as u8;
    let deg = GrayImage::from_pixel(img.width(), img.height(), image::Luma([mean]));
    blend_gray(&deg, img, factor)
}

// ---------------------------------------------------------------------------
// Grayscale — Convert.c rgb2l: L = (R*19595 + G*38470 + B*7471 + 0x8000) >> 16
// ---------------------------------------------------------------------------

pub fn grayscale(rgb: &RgbImage) -> GrayImage {
    let buf: Vec<u8> = rgb
        .pixels()
        .map(|p| {
            let [r, g, b] = p.0;
            ((r as i32 * 19595 + g as i32 * 38470 + b as i32 * 7471 + 0x8000) >> 16) as u8
        })
        .collect();
    GrayImage::from_raw(rgb.width(), rgb.height(), buf).expect("grayscale: buffer")
}

// ---------------------------------------------------------------------------
// Alpha composite — AlphaComposite.c (PRECISION_BITS 7)
// ---------------------------------------------------------------------------

/// `ImagingAlphaComposite` — `src` di atas `dst`, ukuran sama. RGBA+RGBA.
pub fn alpha_composite(dst: &mut RgbaImage, src: &RgbaImage) {
    debug_assert_eq!(dst.dimensions(), src.dimensions());
    for (d, s) in dst.pixels_mut().zip(src.pixels()) {
        if s.0[3] == 0 {
            continue; // salin dst (tidak berubah)
        }
        let blend = d.0[3] as u32 * (255 - s.0[3] as u32);
        let outa255 = s.0[3] as u32 * 255 + blend;
        let coef1 = s.0[3] as u32 * 255 * 255 * (1 << 7) / outa255;
        let coef2 = 255 * (1 << 7) - coef1;
        let mut out = [0u8; 4];
        for c in 0..3 {
            let tmp = s.0[c] as u32 * coef1 + d.0[c] as u32 * coef2;
            out[c] = (shift_for_div255(tmp + (0x80 << 7)) >> 7) as u8;
        }
        out[3] = shift_for_div255(outa255 + 0x80) as u8;
        *d = image::Rgba(out);
    }
}

/// `Image.alpha_composite(im, dest=(dx,dy))` — composite `src` di atas `dst`
/// pada offset, hanya daerah yang tumpang tindih (crop + paste kembali).
pub fn alpha_composite_at(dst: &mut RgbaImage, src: &RgbaImage, dx: i32, dy: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let x0 = dx.max(0);
    let y0 = dy.max(0);
    let x1 = (dx + sw).min(dw);
    let y1 = (dy + sh).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let d = dst.get_pixel_mut(x as u32, y as u32);
            let s = src.get_pixel((x - dx) as u32, (y - dy) as u32);
            if s.0[3] == 0 {
                continue;
            }
            let blend = d.0[3] as u32 * (255 - s.0[3] as u32);
            let outa255 = s.0[3] as u32 * 255 + blend;
            let coef1 = s.0[3] as u32 * 255 * 255 * (1 << 7) / outa255;
            let coef2 = 255 * (1 << 7) - coef1;
            let mut out = [0u8; 4];
            for c in 0..3 {
                let tmp = s.0[c] as u32 * coef1 + d.0[c] as u32 * coef2;
                out[c] = (shift_for_div255(tmp + (0x80 << 7)) >> 7) as u8;
            }
            out[3] = shift_for_div255(outa255 + 0x80) as u8;
            *d = image::Rgba(out);
        }
    }
}

// ---------------------------------------------------------------------------
// Konversi / paste / resize — semantik PIL
// ---------------------------------------------------------------------------

/// `Image.convert('RGBA')` dari RGB: alpha 255.
pub fn rgba_from_rgb(rgb: &RgbImage) -> RgbaImage {
    let mut out = RgbaImage::new(rgb.width(), rgb.height());
    for (i, px) in rgb.pixels().enumerate() {
        out.put_pixel(
            (i as u32) % rgb.width(),
            (i as u32) / rgb.width(),
            image::Rgba([px.0[0], px.0[1], px.0[2], 255]),
        );
    }
    out
}

/// `Image.convert('RGB')` dari RGBA: alpha dibuang (tanpa blending).
pub fn rgb_from_rgba(rgba: &RgbaImage) -> RgbImage {
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (i, px) in rgba.pixels().enumerate() {
        out.put_pixel(
            (i as u32) % rgba.width(),
            (i as u32) / rgba.width(),
            image::Rgb([px.0[0], px.0[1], px.0[2]]),
        );
    }
    out
}

/// `Image.putalpha(L)`: ganti kanal alpha.
pub fn put_alpha(img: &mut RgbaImage, alpha: &GrayImage) {
    debug_assert_eq!(img.dimensions(), alpha.dimensions());
    for (px, a) in img.pixels_mut().zip(alpha.pixels()) {
        px.0[3] = a.0[0];
    }
}

/// `Image.paste(src, (dx,dy))` 'L' ke 'L', terpotong di tepi (shm.paste).
pub fn paste_gray(dst: &mut GrayImage, src: &GrayImage, dx: i32, dy: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let x0 = dx.max(0);
    let y0 = dy.max(0);
    let x1 = (dx + sw).min(dw);
    let y1 = (dy + sh).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let v = src.get_pixel((x - dx) as u32, (y - dy) as u32).0[0];
            dst.put_pixel(x as u32, y as u32, image::Luma([v]));
        }
    }
}

/// `Image.paste(src_rgb, (dx,dy))` ke layer RGBA (alpha 255) — dipakai
/// `game_layer.paste(game_ext, (0,860))`.
pub fn paste_rgb_onto_rgba(dst: &mut RgbaImage, src: &RgbImage, dx: i32, dy: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let x0 = dx.max(0);
    let y0 = dy.max(0);
    let x1 = (dx + sw).min(dw);
    let y1 = (dy + sh).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let px = src.get_pixel((x - dx) as u32, (y - dy) as u32);
            dst.put_pixel(
                x as u32,
                y as u32,
                image::Rgba([px.0[0], px.0[1], px.0[2], 255]),
            );
        }
    }
}

/// `Image.paste(src_rgb, (dx,dy))` ke RGB.
pub fn paste_rgb(dst: &mut RgbImage, src: &RgbImage, dx: i32, dy: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let x0 = dx.max(0);
    let y0 = dy.max(0);
    let x1 = (dx + sw).min(dw);
    let y1 = (dy + sh).min(dh);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let px = *src.get_pixel((x - dx) as u32, (y - dy) as u32);
            dst.put_pixel(x as u32, y as u32, px);
        }
    }
}

/// Resize RGBA dengan LANCZOS Pillow — tiap kanal di-resize terpisah dengan
/// `pil_resize` (Resample.c C memproses tiap kanal independen dengan
/// koefisien yang sama + kuantisasi u8 per pass — hasilnya bit-identik).
/// Dipakai untuk facecam RGBA (560×440 → 1092×858) + watermark (150→68).
/// `Image.resize` PIL pada RGBA (Image.py 10.2.0):
/// `convert("RGBa")` → resize per-band → `convert("RGBA")`.
/// Convert.c `rgbA2rgba` (premultiply): `MULDIV255(rgb, alpha)` per
/// kanal, alpha utuh. Convert.c `rgba2rgbA` (un-premultiply): bila
/// alpha 0/255 → RGB utuh; bila tidak `CLIP8((255*in)/alpha)`
/// (pembagian integer C, trunc).
///
/// Resize RGBA per-kanal TANPA premultiply SALAH (terbukti di Kartu v4:
/// 19,7% piksel cut2 beda, max 254 — RGB di bawah alpha parsial ikut
/// ter-filter mentah; PIL mem-filter RGB yang sudah di-premultiply).
/// Berlaku untuk SEMUA resize RGBA (facecam 1092×858 + watermark 68×68);
/// resize RGB/L tidak terpengaruh (tanpa alpha).
pub fn resize_rgba_pil(img: &RgbaImage, out_w: u32, out_h: u32) -> RgbaImage {
    // 1. Premultiply (RGBa).
    let mut pre = RgbaImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let a = p[3] as u32;
        pre.put_pixel(
            x,
            y,
            image::Rgba([
                muldiv255(p[0] as u32, a) as u8,
                muldiv255(p[1] as u32, a) as u8,
                muldiv255(p[2] as u32, a) as u8,
                p[3],
            ]),
        );
    }
    // 2. Resize per kanal (RGBa = 4 band, Resample.c yang sama).
    let mut chans = Vec::with_capacity(4);
    for c in 0..4 {
        let g: Vec<u8> = pre.pixels().map(|p| p.0[c]).collect();
        let gray = GrayImage::from_raw(pre.width(), pre.height(), g)
            .expect("resize_rgba_pil: gray buffer");
        chans.push(resize_gray_pil(&gray, out_w, out_h));
    }
    // 3. Un-premultiply (RGBa -> RGBA).
    let mut buf = Vec::with_capacity((out_w * out_h * 4) as usize);
    for i in 0..(out_w * out_h) as usize {
        let a = chans[3].as_raw()[i] as u32;
        for c in 0..4 {
            let v = chans[c].as_raw()[i] as u32;
            let out = if c == 3 || a == 0 || a == 255 {
                v as u8
            } else {
                clip8(((255 * v) / a) as i32)
            };
            buf.push(out);
        }
    }
    RgbaImage::from_raw(out_w, out_h, buf).expect("resize_rgba_pil: buffer")
}

/// `cover_crop(im, tw, th, x_bias, y_bias)` dari `lucia_v2_facecam.py`.
/// `round()` Python = half-even f64; `int()` = truncasi ke nol.
pub fn cover_crop_rgb(img: &RgbImage, tw: u32, th: u32, x_bias: f64, y_bias: f64) -> RgbImage {
    let (w, h) = (img.width() as f64, img.height() as f64);
    let s = (tw as f64 / w).max(th as f64 / h);
    let nw = round_half_even_f64(w * s) as u32;
    let nh = round_half_even_f64(h * s) as u32;
    let resized = resize_rgb_pil(img, nw, nh);
    let max_x0 = nw as i32 - tw as i32;
    let max_y0 = nh as i32 - th as i32;
    let x0 = (max_x0 as f64 * (0.5 + x_bias * 0.5)) as i32;
    let y0 = (max_y0 as f64 * (0.5 + y_bias * 0.5)) as i32;
    let mut out = RgbImage::new(tw, th);
    for y in 0..th {
        for x in 0..tw {
            let px = *resized.get_pixel((x0 + x as i32) as u32, (y0 + y as i32) as u32);
            out.put_pixel(x, y, px);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Luma, Rgb};

    /// Fixture PIL dibuat `scripts/make_pil_fixtures.py` (bila ada) — tes di
    /// sini memakai nilai yang dihitung langsung dari rumus C di atas.
    #[test]
    fn grayscale_matches_l24_formula() {
        let img = RgbImage::from_pixel(1, 1, Rgb([200, 100, 50]));
        let g = grayscale(&img);
        let expect = ((200i32 * 19595 + 100 * 38470 + 50 * 7471 + 0x8000) >> 16) as u8;
        assert_eq!(g.get_pixel(0, 0).0[0], expect);
    }

    #[test]
    fn blend_matches_pillow_blend() {
        // alpha=0.92: out = trunc(0 + 0.92*(200-0)) = trunc(184.0) = 184.
        assert_eq!(blend_u8_scalar(0, 200, 0.92), 184);
        // alpha=0.85, in1=50, in2=200: 50 + 0.85*150 = 177.5 -> trunc 177.
        assert_eq!(blend_u8_scalar(50, 200, 0.85), 177);
        // alpha=1.2 (ekstrapolasi): 50 + 1.2*150 = 230 -> 230.
        assert_eq!(blend_u8_scalar(50, 200, 1.2), 230);
        // alpha=1.03: 200*1.03 = 206.0 (f32: 205.99999?) -> trunc; PIL sama.
        assert_eq!(blend_u8_scalar(0, 200, 1.03), (200f32 * 1.03f32) as u8);
    }

    #[test]
    fn alpha_composite_formula_spot_check() {
        // src (255,0,0,128) di atas dst (0,0,255,255):
        // blend = 255*(255-128) = 32385; outa255 = 128*255+32385 = 65025
        // coef1 = 128*255*255*128/65025 = 16384; coef2 = 32640-16384 = 16256
        // R: tmpr = 255*16384 + 0 = 4177920; div = SHIFTFORDIV255(4177920+16384)>>7
        let mut dst = RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 255, 255]));
        let src = RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 128]));
        alpha_composite(&mut dst, &src);
        let px = dst.get_pixel(0, 0).0;
        let outa255 = 128u32 * 255 + 255 * (255 - 128);
        let coef1 = 128u32 * 255 * 255 * 128 / outa255;
        let coef2 = 255 * 128 - coef1;
        let tmpr = 255u32 * coef1 + 0u32 * coef2;
        let expect_r = (shift_for_div255(tmpr + (0x80 << 7)) >> 7) as u8;
        let tmpb = 0u32 * coef1 + 255u32 * coef2;
        let expect_b = (shift_for_div255(tmpb + (0x80 << 7)) >> 7) as u8;
        assert_eq!(px[0], expect_r);
        assert_eq!(px[2], expect_b);
        assert_eq!(px[3], shift_for_div255(outa255 + 0x80) as u8);
    }

    #[test]
    fn max_filter_matches_naive() {
        let mut img = GrayImage::new(7, 5);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = Luma([((x * 37 + y * 11) % 251) as u8]);
        }
        let got = max_filter_gray(&img, 3);
        for y in 0..5 {
            for x in 0..7 {
                let mut m = 0u8;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                        if (0..7).contains(&xx) && (0..5).contains(&yy) {
                            m = m.max(img.get_pixel(xx as u32, yy as u32).0[0]);
                        }
                    }
                }
                assert_eq!(got.get_pixel(x, y).0[0], m, "maxfilter ({x},{y})");
            }
        }
    }

    #[test]
    fn round_half_even_matches_python() {
        assert_eq!(round_half_even_f64(2.5), 2.0);
        assert_eq!(round_half_even_f64(3.5), 4.0);
        assert_eq!(round_half_even_f64(1080.0 * 0.9814814814814815), 1060.0);
        assert_eq!(round_half_even_f64(1050.0 * 1.4722222222222223), 1546.0);
    }
}

//! Compositing Kartu v4 → Rust (SPEC §1, otoritas: kedua builder
//! `build_thumbnails_v4_9x16.py` / `build_thumbnails_v4_3x4.py` +
//! `lucia_v2_facecam.py`).
//!
//! Urutan operasi = urutan kode builder, kata-per-kata. Presisi angka
//! mengikuti dtype numpy di tiap langkah (bukan "kira-kira f64"):
//! - B&W kontras + soft knee: **f32** (array numpy float32; skalar
//!   Python di-cast ke f32 oleh numpy).
//! - Cahaya neon + `lit`: **f64** (xx/lp/lc float64; rgb f32 dipromosikan).
//! - Kurva sobek (`_torn_curve_x`) + shift curve: **f64**; `std`
//!   populasi (ddof=0); konvolusi kernel 61 tap simetris, `mode='valid'`
//!   pada raw yang di-pad edge 30.
//! - Opasitas shadow (`*0.35`) + tekstur kertas (`* (0.85+0.15*tex)`):
//!   **f32**.
//! - Semua cast array → u8 = **truncasi** (Rust `as u8` pada f32/f64
//!   yang sudah di-clip ke [0,255] — sama dengan `.astype(np.uint8)`).
//! - `round()` Python = half-even (`pil::round_half_even_f64`) —
//!   dipakai SHIFT + `_shift_rows`.
//! - `int()` Python = trunc ke nol (`as i32` pada f64 positif).
//!
//! RNG: `numpy_rng::DefaultRng` (SeedSequence + PCG64 + ziggurat,
//! bit-identik numpy 1.26.4 — 4 test parity di `numpy_rng.rs`).
//! Stream yang dipakai: `default_rng(11).normal(0,1,1172)` (kurva
//! sobek bawah), `default_rng(7).random((938,1172))` (noise kertas),
//! `default_rng(7).normal(0,1,938)` (shift curve).
//!
//! KOREKSI terhadap SPEC §1.1.2/§1.2 (dikonfirmasi harness, 5 Des 2026):
//! garis grid lebar-2 menempati **[coord, coord+1]**, BUKAN
//! [coord−1, coord] seperti tertulis di SPEC. Port `pil_draw::line`
//! (WideLine) menghasilkan itu secara alami; parity draw 0 px beda.
//!
//! Aset facecam input = A1 pinned (`windah_kartu_390_hd_trim440.png`,
//! md5 dicek `thumbnail_json.rs`) — TANPA re-cut/re-upscale. Modul
//! Tahap 1/2 tidak dijalankan di sini (SPEC §2.3).

use std::f64::consts::PI;
use std::path::Path;

use image::{GrayImage, RgbImage, RgbaImage};

use crate::numpy_rng::DefaultRng;
use crate::pil::{
    alpha_composite_at, brightness_gray, brightness_rgb, clip8, contrast_gray,
    contrast_rgb, cover_crop_rgb, gaussian_blur_gray, gaussian_blur_rgba,
    grayscale, max_filter_gray, paste_gray, paste_rgb, paste_rgb_onto_rgba,
    put_alpha, rgb_from_rgba, rgba_from_rgb, round_half_even_f64,
    smootherstep, unsharp_mask_rgb,
};
use crate::pil_draw::{
    arc_rgba, ellipse_fill_gray, ellipse_fill_rgba, ellipse_outline_rgba,
    line_rgba, rectangle_fill_rgba, rounded_rectangle_fill_gray,
    rounded_rectangle_fill_rgba,
};
use crate::pil_resize::{resize_gray_pil, resize_rgb_pil};
use crate::text::{draw_text_rgba, Font};
use crate::thumbnail_json::{Format, ThumbnailSpec};

// ---------------------------------------------------------------------------
// Helper gambar kecil (setara operasi PIL satu baris).
// ---------------------------------------------------------------------------

/// `ImageOps.expand(img, border=(l,t,r,b), fill)` — di sini selalu
/// border seragam + fill transparan (satu-satunya pemakaian: pad 40).
fn expand_rgba(img: &RgbaImage, border: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = RgbaImage::new(w + 2 * border, h + 2 * border);
    paste_rgba(&mut out, img, border as i32, border as i32);
    out
}

/// `Image.paste(src)` RGBA→RGBA tanpa mask (salin langsung, klip tepi).
fn paste_rgba(dst: &mut RgbaImage, src: &RgbaImage, dx: i32, dy: i32) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (sw, sh) = (src.width() as i32, src.height() as i32);
    let x0 = dx.max(0);
    let y0 = dy.max(0);
    let x1 = (dx + sw).min(dw);
    let y1 = (dy + sh).min(dh);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let p = *src.get_pixel((x - dx) as u32, (y - dy) as u32);
            dst.put_pixel(x as u32, y as u32, p);
        }
    }
}

/// `Image.crop((x0, y0, x1, y1))` RGB (semua crop di sini di dalam kanvas).
fn crop_rgb(img: &RgbImage, x0: u32, y0: u32, x1: u32, y1: u32) -> RgbImage {
    let mut out = RgbImage::new(x1 - x0, y1 - y0);
    for y in y0..y1 {
        for x in x0..x1 {
            out.put_pixel(x - x0, y - y0, *img.get_pixel(x, y));
        }
    }
    out
}

/// `Image.crop((x0, y0, x1, y1))` RGBA.
fn crop_rgba(img: &RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32) -> RgbaImage {
    let mut out = RgbaImage::new(x1 - x0, y1 - y0);
    for y in y0..y1 {
        for x in x0..x1 {
            out.put_pixel(x - x0, y - y0, *img.get_pixel(x, y));
        }
    }
    out
}

/// Trim HD facecam: iris baris `[0:rows]` — pasangan `hd[0:440]` produksi
/// (SPEC §1.4; SPEC_TAHAP3 §2.3: `trim440 == hd[0:440]` persis, mean|diff|
/// 0,0). Tanpa resampling, tanpa geser, tanpa perubahan alpha.
/// Error bila `rows > tinggi` (bukan diam-diam memotong lebih pendek).
pub fn trim_rows_rgba(hd: &RgbaImage, rows: u32) -> Result<RgbaImage, String> {
    if rows > hd.height() {
        return Err(format!(
            "trim {} baris melebihi tinggi HD {}",
            rows,
            hd.height()
        ));
    }
    Ok(crop_rgba(hd, 0, 0, hd.width(), rows))
}

/// `np.linspace(0, 1, n)` float64: `i * (1/(n-1))`, elemen terakhir
/// persis 1.0 (numpy men-set `y[-1] = stop`).
fn linspace_0_1(n: usize) -> Vec<f64> {
    let step = 1.0 / (n as f64 - 1.0);
    let mut v: Vec<f64> = (0..n).map(|i| i as f64 * step).collect();
    if n > 0 {
        v[n - 1] = 1.0;
    }
    v
}

/// `np.clip(x, lo, hi)` f64.
#[inline]
fn clip_f64(v: f64, lo: f64, hi: f64) -> f64 {
    v.clamp(lo, hi)
}

// ---------------------------------------------------------------------------
// Kurva sobek low-freq (`_torn_curve_x` + `_smooth_shift_curve`).
// Resep identik; beda n/seed saja.
// ---------------------------------------------------------------------------

/// Kurva sobek low-freq: sine + noise Gaussian yang dihaluskan
/// (kernel 61 tap, σ=10), dinormalisasi std, clip ±`clip`.
/// `n` = panjang; `seed` = 11 (sobek bawah) / 7 (shift kertas).
pub fn low_freq_curve(n: usize, seed: u64, clip: f64) -> Vec<f64> {
    let mut rng = DefaultRng::new(seed);
    let raw: Vec<f64> = (0..n).map(|_| rng.standard_normal()).collect();
    // Kernel Gaussian σ=10, ±30 tap, dinormalisasi (jumlah = 1).
    let mut k: Vec<f64> = (-30..=30)
        .map(|i| (-0.5 * (i as f64 / 10.0).powi(2)).exp())
        .collect();
    let ksum: f64 = k.iter().sum();
    for v in k.iter_mut() {
        *v /= ksum;
    }
    // np.convolve(pad(raw, 30, edge), k, mode='valid') — kernel
    // simetris jadi flip konvolusi tidak berpengaruh; akumulasi
    // berurutan j=0..60 seperti numpy.
    let padded: Vec<f64> = (0..n + 60)
        .map(|i| {
            if i < 30 {
                raw[0]
            } else if i < n + 30 {
                raw[i - 30]
            } else {
                raw[n - 1]
            }
        })
        .collect();
    let mut lp: Vec<f64> = Vec::with_capacity(n);
    for i in 0..n {
        let mut s = 0.0f64;
        for j in 0..61 {
            s += padded[i + j] * k[j];
        }
        lp.push(s);
    }
    // std populasi (numpy default ddof=0).
    let mean: f64 = lp.iter().sum::<f64>() / n as f64;
    let var: f64 = lp.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n as f64;
    let std = var.sqrt();
    let lp: Vec<f64> = lp.iter().map(|v| v / (std + 1e-9) * 1.5).collect();
    (0..n)
        .map(|i| {
            let x = i as f64;
            let sine = 2.0 * (2.0 * PI * x / 97.0 + 0.7).sin()
                + 1.5 * (2.0 * PI * x / 61.0 + 2.1).sin();
            clip_f64(sine + lp[i], -clip, clip)
        })
        .collect()
}

/// `_shift_rows(m, shifts)` — geser tiap baris sebesar
/// `round(shift)` px (Python round = half-even), isi 0, TANPA np.roll.
/// `m` = matriks f32 baris-mayor (h × w), dikembalikan dengan bentuk sama.
fn shift_rows(m: &[f32], h: usize, w: usize, shifts: &[f64]) -> Vec<f32> {
    debug_assert_eq!(m.len(), h * w);
    debug_assert_eq!(shifts.len(), h);
    let mut out = vec![0.0f32; h * w];
    for y in 0..h {
        let s = round_half_even_f64(shifts[y]) as i32;
        let row = &m[y * w..(y + 1) * w];
        let orow = &mut out[y * w..(y + 1) * w];
        if s == 0 {
            orow.copy_from_slice(row);
        } else if s > 0 {
            let s = s as usize;
            if s < w {
                orow[s..].copy_from_slice(&row[..w - s]);
            }
        } else {
            let s = (-s) as usize;
            if s < w {
                orow[..w - s].copy_from_slice(&row[s..]);
            }
        }
    }
    out
}

/// `apply_arc_torn(layer, arc_base, cx, w_norm, arc_coeff, seed)` —
/// potong alpha mengikuti arc dada, tepi sobek tegas, transisi
/// anti-alias 1 px.
/// `edge(x) = arc_base − arc_coeff·((x−cx)/(w_norm/2))² + torn(x)`;
/// `t = clip((edge+0,5−y)/1, 0, 1)`; `alpha *= t` (f64; cast u8 trunc).
pub fn apply_arc_torn(
    layer: &mut RgbaImage,
    arc_base: f64,
    cx: f64,
    w_norm: f64,
    arc_coeff: f64,
    seed: u64,
) {
    let (w, h) = (layer.width() as usize, layer.height() as usize);
    let torn = low_freq_curve(w, seed, 5.0);
    let half = w_norm / 2.0;
    for x in 0..w {
        let d = (x as f64 - cx) / half;
        let edge = arc_base - arc_coeff * d * d + torn[x];
        for y in 0..h {
            let t = clip_f64((edge + 0.5 - y as f64) / 1.0, 0.0, 1.0);
            if t < 1.0 {
                let p = layer.get_pixel_mut(x as u32, y as u32);
                let a = p[3] as f64 * t;
                p[3] = clip_f64(a, 0.0, 255.0) as u8;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Combo facecam (§1.0) — identik 9:16 dan 3:4.
// ---------------------------------------------------------------------------

/// Hasil `build_facecam_cut_arc` + shadow + SHIFT terukur.
pub struct FacecamCombo {
    /// Combo RGBA 1172×938 (kertas + orang, sudah arc-cut).
    pub combo: RgbaImage,
    /// Mask kertas `edge` ('L', 1172×938).
    pub paper_mask: GrayImage,
    /// Shadow RGBA 1172×938 (hitam, alpha = kertas geser + blur + arc-cut).
    pub shadow: RgbaImage,
    /// SHIFT hitung-ulang dari combo (harus == pin JSON 54).
    pub shift: i32,
    /// LEFT = LEFT0 + SHIFT (harus −124).
    pub left: i32,
    /// TOP (pin −69).
    pub top: i32,
}

fn load_rgba(path: &Path) -> Result<RgbaImage, String> {
    Ok(image::open(path)
        .map_err(|e| format!("buka {}: {e}", path.display()))?
        .to_rgba8())
}

fn load_rgb(path: &Path) -> Result<RgbImage, String> {
    Ok(image::open(path)
        .map_err(|e| format!("buka {}: {e}", path.display()))?
        .to_rgb8())
}

/// `build_facecam_cut_arc` (builder v4) — resize + pad, B&W v22,
/// cahaya GTA VI, potong orang di arc, kertas dari alpha terpotong,
/// lalu shadow. Mengembalikan combo + paper_mask + shadow + SHIFT.
///
/// Memuat facecam HD dari `facecam_path()` (aset pinned, Tahap 3).
/// Untuk input HD lain (mis. trim440 native Tahap 5) pakai
/// `build_facecam_from_rgba` — fungsi inilah yang berisi seluruh logika.
pub fn build_facecam(spec: &ThumbnailSpec) -> Result<FacecamCombo, String> {
    let cut = load_rgba(&spec.facecam_path())?;
    build_facecam_from_rgba(spec, &cut)
}

/// Seperti `build_facecam`, tapi atas RGBA yang sudah dimuat pemanggil
/// (Tahap 5: trim440 native dari langkah GFPGAN — bukan aset pinned).
/// Kontrak ukuran SAMA: RGBA harus `asset_hd_size` (560x440 Kartu),
/// bila tidak -> error (bukan diam-diam di-resize). Tanpa override,
/// `build_facecam` memanggil fungsi ini — perilaku identik Tahap 3.
pub fn build_facecam_from_rgba(
    spec: &ThumbnailSpec,
    cut: &image::RgbaImage,
) -> Result<FacecamCombo, String> {
    let fc = &spec.facecam;
    let scale = fc.scale;
    let pad = fc.pad;
    // --- Langkah 1: resize + pad ---
    let (hw, hh) = (cut.width(), cut.height());
    if (hw, hh) != (fc.asset_hd_size[0], fc.asset_hd_size[1]) {
        return Err(format!(
            "ukuran facecam HD {hw}x{hh}, harap {}x{}",
            fc.asset_hd_size[0], fc.asset_hd_size[1]
        ));
    }
    let rw = round_half_even_f64(hw as f64 * scale) as u32;
    let rh = round_half_even_f64(hh as f64 * scale) as u32;
    let cut2 = crate::pil::resize_rgba_pil(&cut, rw, rh);
    let cut2 = expand_rgba(&cut2, pad);
    let (cw, ch) = (cut2.width(), cut2.height());
    let mut alpha = GrayImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            alpha.put_pixel(x, y, image::Luma([cut2.get_pixel(x, y)[3]]));
        }
    }
    let alpha = gaussian_blur_gray(&alpha, 1.0);

    // --- Langkah 2: B&W v22 + soft knee (f32!) ---
    let gray = grayscale(&rgb_from_rgba(&cut2));
    let mut bw = RgbImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let mut g = (gray.get_pixel(x, y)[0] as f32 - 128.0) * 1.15f32 + 128.0;
            if g > 230.0 {
                g = 230.0 + (g - 230.0) * 0.2f32;
            }
            let v = clip8(g as i32);
            bw.put_pixel(x, y, image::Rgb([v, v, v]));
        }
    }

    // --- Langkah 3: cahaya GTA VI (f64) ---
    let xx = linspace_0_1(cw as usize);
    let pink = fc.neon_pink;
    let cyan = fc.neon_cyan;
    let mut lit_img = RgbaImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let xi = x as usize;
            let lp = clip_f64(1.0 - xx[xi] * 2.2, 0.0, 1.0);
            let lc = clip_f64(xx[xi] * 2.2 - 1.2, 0.0, 1.0);
            let src = bw.get_pixel(x, y);
            let mut out = [0u8; 4];
            for c in 0..3 {
                let neon =
                    lp * pink[c] as f64 + lc * cyan[c] as f64;
                let rgb = src[c] as f64;
                let lit = 255.0 - (255.0 - rgb) * (255.0 - fc.neon_strength * neon) / 255.0;
                out[c] = clip_f64(lit, 0.0, 255.0) as u8;
            }
            out[3] = alpha.get_pixel(x, y)[0];
            lit_img.put_pixel(x, y, image::Rgba(out));
        }
    }

    // --- (1) POTONG ORANG dulu di arc (seed 11) ---
    let edge_base = fc.arc_base as f64 - fc.facecam_top as f64; // 779
    let cx_combo = fc.pupil_hd[0] * scale + pad as f64; // 717,6
    apply_arc_torn(
        &mut lit_img,
        edge_base,
        cx_combo,
        cw as f64,
        fc.arc_coeff,
        fc.torn_seed_bottom,
    );

    // --- (2) KERTAS dari alpha orang YANG SUDAH DIPOTONG ---
    let mut a = GrayImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            a.put_pixel(x, y, image::Luma([lit_img.get_pixel(x, y)[3]]));
        }
    }
    let a = gaussian_blur_gray(&a, 2.0);
    let blob = max_filter_gray(&a, fc.paper_dilate);
    let (bw2, bh2) = (cw as usize, ch as usize);
    let bn: Vec<f64> = (0..bw2 * bh2)
        .map(|i| {
            let (x, y) = (i % bw2, i / bw2);
            blob.get_pixel(x as u32, y as u32)[0] as f64
        })
        .collect();
    let mut rng = DefaultRng::new(fc.torn_seed_paper);
    let noise: Vec<f64> = (0..bw2 * bh2).map(|_| rng.next_double()).collect();
    let mut noise_img = GrayImage::new(cw, ch);
    for i in 0..bw2 * bh2 {
        let (x, y) = (i % bw2, i / bw2);
        noise_img.put_pixel(
            x as u32,
            y as u32,
            image::Luma([(noise[i] * 255.0) as u8]),
        );
    }
    let noise_img = gaussian_blur_gray(&noise_img, 18.0);
    let noise: Vec<f64> = (0..bw2 * bh2)
        .map(|i| {
            let (x, y) = (i % bw2, i / bw2);
            noise_img.get_pixel(x as u32, y as u32)[0] as f64 / 255.0
        })
        .collect();
    let mut torn: Vec<f32> = (0..bw2 * bh2)
        .map(|i| {
            let v = clip_f64(bn[i] + (noise[i] - 0.5) * fc.paper_noise_amp, 0.0, 255.0);
            if v > fc.paper_threshold as f64 {
                255.0f32
            } else {
                0.0f32
            }
        })
        .collect();
    let mut torn_img = GrayImage::new(cw, ch);
    for i in 0..bw2 * bh2 {
        let (x, y) = (i % bw2, i / bw2);
        torn_img.put_pixel(x as u32, y as u32, image::Luma([torn[i] as u8]));
    }
    let torn_img = gaussian_blur_gray(&torn_img, 1.0);
    torn = (0..bw2 * bh2)
        .map(|i| {
            let (x, y) = (i % bw2, i / bw2);
            torn_img.get_pixel(x as u32, y as u32)[0] as f32
        })
        .collect();
    let shifts = low_freq_curve(bh2, fc.torn_seed_paper, fc.torn_clip);
    torn = shift_rows(&torn, bh2, bw2, &shifts);
    let mut edge_img = GrayImage::new(cw, ch);
    for i in 0..bw2 * bh2 {
        let (x, y) = (i % bw2, i / bw2);
        let v = torn[i].clamp(0.0, 255.0) as u8;
        edge_img.put_pixel(x as u32, y as u32, image::Luma([v]));
    }
    let edge = gaussian_blur_gray(&edge_img, 2.5);

    // Isi kertas: putih + tekstur kusut (f32).
    let mut tex = grayscale(&rgb_from_rgba(&load_rgba(Path::new(
        &spec.assets.paper_tex,
    ))?));
    tex = resize_gray_pil(&tex, cw, ch);
    tex = brightness_gray(&tex, 1.03);
    tex = contrast_gray(&tex, 0.95);
    let mut paper = RgbaImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let t = tex.get_pixel(x, y)[0] as f32 / 255.0;
            let v = (255.0f32 * (0.85f32 + 0.15f32 * t)).clamp(0.0, 255.0) as u8;
            paper.put_pixel(
                x,
                y,
                image::Rgba([v, v, v, edge.get_pixel(x, y)[0]]),
            );
        }
    }

    let mut combo = RgbaImage::new(cw, ch);
    alpha_composite_at(&mut combo, &paper, 0, 0);
    alpha_composite_at(&mut combo, &lit_img, 0, 0);

    // --- Langkah 6: shadow ---
    let mut shm = GrayImage::new(cw, ch);
    paste_gray(
        &mut shm,
        &edge,
        fc.shadow_offset[0],
        fc.shadow_offset[1],
    );
    let shm = gaussian_blur_gray(&shm, fc.shadow_blur as f32);
    let mut sha = GrayImage::new(cw, ch);
    for y in 0..ch {
        for x in 0..cw {
            let v = (shm.get_pixel(x, y)[0] as f32 * fc.shadow_opacity as f32)
                .clamp(0.0, 255.0) as u8;
            sha.put_pixel(x, y, image::Luma([v]));
        }
    }
    let mut sh = RgbaImage::new(cw, ch);
    put_alpha(&mut sh, &sha);
    // Dipotong di tepi LUAR kertas bawah: EDGE_BASE+18 (literal builder).
    apply_arc_torn(
        &mut sh,
        edge_base + 18.0,
        cx_combo,
        cw as f64,
        fc.arc_coeff,
        fc.torn_seed_bottom,
    );

    // --- SHIFT dari measure_grid (y350/y422), pin 54 ---
    // LEFT0 = round(540 − cx_combo) — Python round = half-even.
    let left0 = round_half_even_f64(540f64 - cx_combo) as i32; // −178
    let (shift, left) = measure_shift(&combo, left0, fc.facecam_top);
    if shift != fc.shift {
        return Err(format!(
            "SHIFT hitung-ulang {shift}, pin JSON {} — FAIL",
            fc.shift
        ));
    }
    if left != fc.facecam_left {
        return Err(format!(
            "LEFT hitung-ulang {left}, pin JSON {} — FAIL",
            fc.facecam_left
        ));
    }
    Ok(FacecamCombo {
        combo,
        paper_mask: edge,
        shadow: sh,
        shift,
        left,
        top: fc.facecam_top,
    })
}

/// `measure_grid(combo, left, top)` + SHIFT dari y350/y422:
/// `((360−lk)−(rk−720))/2` dirata-rata, lalu `int(round(...))`
/// (Python round = half-even).
fn measure_shift(combo: &RgbaImage, left0: i32, top: i32) -> (i32, i32) {
    let mut shifts: Vec<f64> = Vec::new();
    for y in [350i32, 422] {
        let row = y - top;
        if row < 0 || row >= combo.height() as i32 {
            continue;
        }
        let mut lk: Option<i32> = None;
        let mut rk: Option<i32> = None;
        for x in 0..combo.width() as i32 {
            if combo.get_pixel(x as u32, row as u32)[3] > 128 {
                if lk.is_none() {
                    lk = Some(x);
                }
                rk = Some(x);
            }
        }
        if let (Some(l), Some(r)) = (lk, rk) {
            let lk = l + left0;
            let rk = r + left0;
            shifts.push(((360 - lk) - (rk - 720)) as f64 / 2.0);
        }
    }
    let shift = if shifts.is_empty() {
        0
    } else {
        let mean: f64 = shifts.iter().sum::<f64>() / shifts.len() as f64;
        round_half_even_f64(mean) as i32
    };
    (shift, left0 + shift)
}

// ---------------------------------------------------------------------------
// Perakitan kanvas (§1.1 / §1.2).
// ---------------------------------------------------------------------------

/// Font yang dipakai render (dimuat sekali per render).
struct Fonts {
    anton62: Font,
    bold36: Font,
    regular38: Font,
}

impl Fonts {
    fn load(spec: &ThumbnailSpec) -> Result<Self, String> {
        Ok(Fonts {
            anton62: Font::new(Path::new(&spec.assets.font_anton), 62)?,
            bold36: Font::new(Path::new(&spec.assets.font_bold), 36)?,
            regular38: Font::new(Path::new(&spec.assets.font_regular), 38)?,
        })
    }
}

/// Konstanta layout per format (di-resolve dari JSON + override 3:4).
struct Layout {
    w: u32,
    h: u32,
    card_y0: i32,
    sun_h: u32,
    game_y: i32,
    cf_y0: i32,
    cf_span: f64,
    cf_full_from: i32,
    grid_h: Vec<i32>,
    strip_y0: i32,
    strip_y1: i32,
    label_y: i32,
    bar_y0: i32,
    mini_at: [i32; 2],
    shutter_cy: i32,
    flip_c: [i32; 2],
}

fn resolve_layout(spec: &ThumbnailSpec, format: Format) -> Result<Layout, String> {
    let fs = spec.format_spec(format)?;
    let (w, h) = (fs.size[0], fs.size[1]);
    let card_y0 = match format {
        Format::NineSixteen => spec.card.y0,
        Format::ThreeFour => fs
            .overrides
            .as_ref()
            .and_then(|o| o.card_y0)
            .ok_or_else(|| "formats.3x4.overrides.card_y0 tidak ada".to_string())?,
    };
    let sun_h = match format {
        Format::NineSixteen => spec.gameplay.crop[1],
        Format::ThreeFour => {
            let seam = fs
                .seam
                .ok_or_else(|| "formats.3x4.seam tidak ada".to_string())?;
            (seam + 60) as u32
        }
    };
    let label_y = match format {
        Format::NineSixteen => spec.label_strip.text_dy_9x16,
        Format::ThreeFour => fs.strip.y0 + 19,
    };
    Ok(Layout {
        w,
        h,
        card_y0,
        sun_h,
        game_y: fs.crossfade.y0,
        cf_y0: fs.crossfade.y0,
        cf_span: (fs.crossfade.y1 - fs.crossfade.y0 - 1) as f64,
        cf_full_from: fs.crossfade.y1,
        grid_h: fs.grid_horizontals.clone(),
        strip_y0: fs.strip.y0,
        strip_y1: fs.strip.y1,
        label_y,
        bar_y0: fs.bar_y0,
        mini_at: fs.mini_thumb_at,
        shutter_cy: fs.shutter_cy,
        flip_c: fs.flip_c,
    })
}

/// Validasi dinamis pin font (butuh font ter-load):
/// - kartu: `max_w` di 62 harus ≤ 664 (loop auto-fit berhenti) dan
///   sama dengan `max_w_measured` 528,56 (±0,01);
/// - label: di 36 semua gap ≥ 10; di 38 ada gap < 10 (jadi 36 adalah
///   hasil auto-fit yang benar, bukan sekadar "berhasil").
fn validate_font_pins(spec: &ThumbnailSpec, fonts: &Fonts) -> Result<f64, String> {
    let mut max_w = 0.0f64;
    for line in &spec.card.lines {
        let w: f64 = line
            .iter()
            .map(|(t, _)| fonts.anton62.getlength(t))
            .collect::<Result<Vec<f64>, String>>()?
            .iter()
            .sum();
        if w > max_w {
            max_w = w;
        }
    }
    if max_w > spec.card.max_w {
        return Err(format!(
            "auto-fit kartu: max_w {max_w} > {} di ukuran 62 — pin 62 salah",
            spec.card.max_w
        ));
    }
    if (max_w - spec.card.max_w_measured).abs() >= 0.01 {
        return Err(format!(
            "auto-fit kartu: max_w {max_w}, pin max_w_measured {}",
            spec.card.max_w_measured
        ));
    }
    let bold38 = Font::new(Path::new(&spec.assets.font_bold), 38)?;
    let mut gap36_min = f64::INFINITY;
    let mut gap38_min = f64::INFINITY;
    for (size, gap_min) in [(36u32, &mut gap36_min), (38u32, &mut gap38_min)] {
        let f = if size == 36 {
            &fonts.bold36
        } else {
            &bold38
        };
        let mut prev_end: Option<f64> = None;
        for (name, cx) in spec
            .label_strip
            .labels
            .iter()
            .zip(spec.label_strip.centers.iter())
        {
            let lw = f.getlength(name)?;
            // Builder: int(W*c - w/2) — trunc; gap = x_berikut − (x + w).
            let lx = (1080.0 * cx - lw / 2.0).trunc();
            if let Some(pe) = prev_end {
                let gap = lx - pe;
                if gap < *gap_min {
                    *gap_min = gap;
                }
            }
            prev_end = Some(lx + lw);
        }
    }
    if gap36_min < spec.label_strip.min_gap {
        return Err(format!(
            "auto-fit label: gap min di 36 = {gap36_min}, harus ≥ {}",
            spec.label_strip.min_gap
        ));
    }
    if gap38_min >= spec.label_strip.min_gap {
        return Err(format!(
            "auto-fit label: gap min di 38 = {gap38_min}, harus < {} (pin 36 salah)",
            spec.label_strip.min_gap
        ));
    }
    Ok(max_w)
}

fn color3(c: [u8; 3]) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}

fn named_color(spec: &ThumbnailSpec, name: &str) -> Result<[u8; 3], String> {
    let c = &spec.colors;
    match name {
        "black" => Ok(c.black),
        "pink" => Ok(c.pink),
        "white" => Ok(c.white),
        "gold" => Ok(c.gold),
        other => Err(format!("nama warna tidak dikenal: {other:?}")),
    }
}

/// Render satu format penuh → RGB. `facecam` dibangun sekali oleh
/// pemanggil (`build_facecam`) dan dipakai ulang untuk kedua format.
pub fn render(
    spec: &ThumbnailSpec,
    format: Format,
    facecam: &FacecamCombo,
) -> Result<RgbImage, String> {
    let lay = resolve_layout(spec, format)?;
    let fonts = Fonts::load(spec)?;
    let max_w = validate_font_pins(spec, &fonts)?;
    let (w, h) = (lay.w, lay.h);
    let base = spec.colors.base;

    // ---------- 1. Sunset + gameplay, cross-fade ----------
    let mut img = RgbImage::new(w, h);
    for p in img.pixels_mut() {
        *p = image::Rgb(base);
    }
    let sun = load_rgb(Path::new(&spec.assets.sunset))?;
    let mut sun_ext = cover_crop_rgb(&sun, w, lay.sun_h, 0.0, 0.0);
    sun_ext = brightness_rgb(&sun_ext, spec.gameplay.sunset_brightness as f32);
    paste_rgb(&mut img, &sun_ext, 0, 0);
    let gp = load_rgb(&spec.gameplay_path())?;
    let mut game_ext = cover_crop_rgb(&gp, w, spec.gameplay.crop[1], spec.gameplay.x_bias, 0.0);
    game_ext = brightness_rgb(&game_ext, spec.gameplay.brightness as f32);
    game_ext = contrast_rgb(&game_ext, spec.gameplay.contrast as f32);
    game_ext = unsharp_mask_rgb(
        &game_ext,
        spec.gameplay.unsharp.radius as f32,
        spec.gameplay.unsharp.percent,
        spec.gameplay.unsharp.threshold,
    );
    let mut blend = GrayImage::new(w, h);
    for y in lay.cf_y0..=lay.cf_y0 + lay.cf_span as i32 {
        let v = (smootherstep((y - lay.cf_y0) as f64 / lay.cf_span) * 255.0) as u8;
        for x in 0..w {
            blend.put_pixel(x, y as u32, image::Luma([v]));
        }
    }
    for y in lay.cf_full_from..h as i32 {
        for x in 0..w {
            blend.put_pixel(x, y as u32, image::Luma([255]));
        }
    }
    let mut game_layer = RgbaImage::new(w, h);
    paste_rgb_onto_rgba(&mut game_layer, &game_ext, 0, lay.game_y);
    put_alpha(&mut game_layer, &blend);
    let mut img_rgba = rgba_from_rgb(&img);
    alpha_composite_at(&mut img_rgba, &game_layer, 0, 0);
    img = rgb_from_rgba(&img_rgba);

    // ---------- 2. Grid (background) ----------
    let mut grid = RgbaImage::new(w, h);
    let grid_ink = [255, 255, 255, spec.grid.alpha];
    for x in &spec.grid.verticals {
        line_rgba(&mut grid, *x, 0, *x, h as i32, grid_ink, spec.grid.width);
    }
    for y in &lay.grid_h {
        line_rgba(&mut grid, 0, *y, w as i32, *y, grid_ink, spec.grid.width);
    }
    img_rgba = rgba_from_rgb(&img);
    alpha_composite_at(&mut img_rgba, &grid, 0, 0);

    // ---------- 3. Facecam + shadow ----------
    alpha_composite_at(&mut img_rgba, &facecam.shadow, facecam.left, facecam.top);
    alpha_composite_at(&mut img_rgba, &facecam.combo, facecam.left, facecam.top);

    // ---------- 4. Watermark ----------
    let wm = load_rgba(Path::new(&spec.assets.watermark))?;
    let wm = crate::pil::resize_rgba_pil(&wm, spec.watermark.size, spec.watermark.size);
    alpha_composite_at(
        &mut img_rgba,
        &wm,
        spec.watermark.at[0],
        spec.watermark.at[1],
    );

    // ---------- 5. Logo Rockstar (crop v22) ----------
    let rs = load_rgb(Path::new(&spec.assets.rockstar))?;
    let mut logo = crop_rgb(&rs, 128, 102, 349, 349);
    logo = resize_rgb_pil(&logo, 48, 54);
    let mut lmask = GrayImage::new(48, 54);
    rounded_rectangle_fill_gray(&mut lmask, 0, 0, 47, 53, 10, 255);
    let mut logo_rgba = rgba_from_rgb(&logo);
    put_alpha(&mut logo_rgba, &lmask);

    // ---------- 6. Logo GTA VI lingkaran ----------
    let gvi = load_rgb(Path::new(&spec.assets.gtavi_logo))?;
    let gvi_crop = crop_rgb(&gvi, 2, 411, 619, 886);
    let (gw, gh) = (gvi_crop.width(), gvi_crop.height());
    let s = gw.max(gh);
    let mut sq = RgbImage::new(s, s);
    paste_rgb(&mut sq, &gvi_crop, ((s - gw) / 2) as i32, ((s - gh) / 2) as i32);
    let logo_d = spec.card.logo_d;
    let sq = resize_rgb_pil(&sq, logo_d, logo_d);
    let mut cmask = GrayImage::new(logo_d, logo_d);
    ellipse_fill_gray(
        &mut cmask,
        0,
        0,
        logo_d as i32 - 1,
        logo_d as i32 - 1,
        255,
    );
    let mut logo_mid_rgba = rgba_from_rgb(&sq);
    put_alpha(&mut logo_mid_rgba, &cmask);

    // ---------- 7. Kartu putih 700×460 ----------
    let card_x0 = (w as i32 - spec.card.size[0] as i32) / 2; // 190
    let card_x1 = card_x0 + spec.card.size[0] as i32; // 890
    let card_y0 = lay.card_y0;
    let card_y1 = card_y0 + spec.card.size[1] as i32;
    let sh = &spec.card.shadow;
    let mut sh2 = RgbaImage::new(w, h);
    rounded_rectangle_fill_rgba(
        &mut sh2,
        card_x0 + sh.dx,
        card_y0 + sh.dy,
        card_x1 + sh.dx,
        card_y1 + sh.dy,
        spec.card.radius,
        [0, 0, 0, sh.alpha],
    );
    sh2 = gaussian_blur_rgba(&sh2, sh.blur as f32);
    alpha_composite_at(&mut img_rgba, &sh2, 0, 0);
    let mut card = RgbaImage::new(w, h);
    rounded_rectangle_fill_rgba(
        &mut card,
        card_x0,
        card_y0,
        card_x1,
        card_y1,
        spec.card.radius,
        color3(spec.colors.white),
    );
    alpha_composite_at(&mut img_rgba, &card, 0, 0);

    // ---------- 8. Teks kartu dua baris ----------
    let block_h = spec.card.line_h * 2 + spec.card.line_gap; // 156
    let block_y0 = card_y0 + 28;
    let hl_x0 = ((w as f64 - max_w) / 2.0) as i32 - spec.card.hl_pad[0];
    let hl_x1 = ((w as f64 + max_w) / 2.0) as i32 + spec.card.hl_pad[0];
    let hl_y0 = block_y0 - spec.card.hl_pad[1];
    let hl_y1 = block_y0 + block_h + spec.card.hl_pad[1];
    let mut hl = RgbaImage::new(w, h);
    rectangle_fill_rgba(
        &mut hl,
        hl_x0,
        hl_y0,
        hl_x1,
        hl_y1,
        color3(spec.colors.hl_blue),
    );
    alpha_composite_at(&mut img_rgba, &hl, 0, 0);
    let mut tx = RgbaImage::new(w, h);
    let f_size = spec.card.font_size_final as i32;
    for (i, line) in spec.card.lines.iter().enumerate() {
        let full: String = line.iter().map(|(t, _)| t.as_str()).collect();
        let tw: f64 = line
            .iter()
            .map(|(t, _)| fonts.anton62.getlength(t))
            .collect::<Result<Vec<f64>, String>>()?
            .iter()
            .sum();
        let tb = fonts.anton62.getbbox(&full)?;
        let ty = block_y0
            + (i as i32) * (spec.card.line_h + spec.card.line_gap)
            + (spec.card.line_h - f_size) / 2
            - tb.1;
        let mut x = ((w as f64 - tw) / 2.0) as i32 as f64;
        for (t, cname) in line {
            let ink = color3(named_color(spec, cname)?);
            draw_text_rgba(&mut tx, &fonts.anton62, (x, ty as f64), t, ink)?;
            x += fonts.anton62.getlength(t)?;
        }
    }
    alpha_composite_at(&mut img_rgba, &tx, 0, 0);

    // ---------- 9. Logo + divider + baris "GTA VI" ----------
    let prof_y0 = hl_y1 + spec.card.logo_gap_after_hl;
    let prof_x0 = (w as i32 - logo_d as i32) / 2;
    alpha_composite_at(&mut img_rgba, &logo_mid_rgba, prof_x0, prof_y0);
    let mut ring = RgbaImage::new(w, h);
    ellipse_outline_rgba(
        &mut ring,
        prof_x0 - 2,
        prof_y0 - 2,
        prof_x0 + logo_d as i32 + 2,
        prof_y0 + logo_d as i32 + 2,
        color3(spec.colors.ring),
        3,
    );
    alpha_composite_at(&mut img_rgba, &ring, 0, 0);
    let div_y = prof_y0 + logo_d as i32 + spec.card.divider_gap;
    let mut dv = RgbaImage::new(w, h);
    line_rgba(
        &mut dv,
        card_x0 + 10,
        div_y,
        card_x1 - 10,
        div_y,
        color3(spec.colors.divider),
        2,
    );
    alpha_composite_at(&mut img_rgba, &dv, 0, 0);
    let ay_y = div_y + spec.card.row_gap;
    let mut row = RgbaImage::new(w, h);
    let w_ay = fonts.regular38.getlength("GTA VI")?;
    let total_w =
        48.0 + spec.card.row_icon_gap as f64 + w_ay;
    let start_x = ((w as f64 - total_w) / 2.0) as i32;
    alpha_composite_at(&mut row, &logo_rgba, start_x, ay_y);
    draw_text_rgba(
        &mut row,
        &fonts.regular38,
        (
            (start_x + 48 + spec.card.row_icon_gap) as f64,
            (ay_y + 6) as f64,
        ),
        "GTA VI",
        color3(spec.colors.row_text),
    )?;
    alpha_composite_at(&mut img_rgba, &row, 0, 0);

    img = rgb_from_rgba(&img_rgba);

    // ---------- 10. Label strip ----------
    let fs = spec.format_spec(format)?;
    let mut strip = RgbaImage::new(w, h);
    rectangle_fill_rgba(
        &mut strip,
        0,
        fs.strip.y0,
        w as i32,
        fs.strip.y1,
        [0, 0, 0, spec.label_strip.strip_alpha],
    );
    img_rgba = rgba_from_rgb(&img);
    alpha_composite_at(&mut img_rgba, &strip, 0, 0);
    let mut lab = RgbaImage::new(w, h);
    for (idx, (name, cx)) in spec
        .label_strip
        .labels
        .iter()
        .zip(spec.label_strip.centers.iter())
        .enumerate()
    {
        let lw = fonts.bold36.getlength(name)?;
        let lx = (w as f64 * cx - lw / 2.0) as i32;
        let col = if spec.label_strip.gold_last && idx == spec.label_strip.labels.len() - 1 {
            spec.colors.gold
        } else {
            spec.colors.white
        };
        draw_text_rgba(
            &mut lab,
            &fonts.bold36,
            (lx as f64, lay.label_y as f64),
            name,
            color3(col),
        )?;
    }
    alpha_composite_at(&mut img_rgba, &lab, 0, 0);

    // ---------- 11. Bar kontrol kamera ----------
    let mut bar = RgbaImage::new(w, h);
    for y in lay.bar_y0..h as i32 {
        let a = (200.0 * (y - lay.bar_y0) as f64 / (h as i32 - lay.bar_y0) as f64) as u8;
        for x in 0..w {
            bar.put_pixel(x, y as u32, image::Rgba([0, 0, 0, a]));
        }
    }
    alpha_composite_at(&mut img_rgba, &bar, 0, 0);
    let thumb = cover_crop_rgb(&gp, 90, 90, 0.0, 0.0);
    let mut thumb_rgba = rgba_from_rgb(&thumb);
    let mut tmask = GrayImage::new(90, 90);
    rounded_rectangle_fill_gray(&mut tmask, 0, 0, 89, 89, 12, 255);
    put_alpha(&mut thumb_rgba, &tmask);
    alpha_composite_at(&mut img_rgba, &thumb_rgba, lay.mini_at[0], lay.mini_at[1]);
    let mut shut = RgbaImage::new(w, h);
    let scy = lay.shutter_cy;
    ellipse_outline_rgba(
        &mut shut,
        w as i32 / 2 - 55,
        scy - 55,
        w as i32 / 2 + 55,
        scy + 55,
        [255, 255, 255, 255],
        6,
    );
    ellipse_fill_rgba(
        &mut shut,
        w as i32 / 2 - 42,
        scy - 42,
        w as i32 / 2 + 42,
        scy + 42,
        [255, 255, 255, 255],
    );
    alpha_composite_at(&mut img_rgba, &shut, 0, 0);
    let mut flip = RgbaImage::new(w, h);
    let (fcx, fcy, fr) = (lay.flip_c[0], lay.flip_c[1], 35);
    arc_rgba(
        &mut flip,
        fcx - fr,
        fcy - fr,
        fcx + fr,
        fcy + fr,
        200.0,
        340.0,
        [255, 255, 255, 255],
        5,
    );
    arc_rgba(
        &mut flip,
        fcx - fr,
        fcy - fr,
        fcx + fr,
        fcy + fr,
        20.0,
        160.0,
        [255, 255, 255, 255],
        5,
    );
    line_rgba(
        &mut flip,
        fcx + 20,
        fcy - 20,
        fcx + 20,
        fcy + 20,
        [255, 255, 255, 255],
        5,
    );
    line_rgba(
        &mut flip,
        fcx + 20,
        fcy - 20,
        fcx + 8,
        fcy - 12,
        [255, 255, 255, 255],
        5,
    );
    line_rgba(
        &mut flip,
        fcx + 20,
        fcy + 20,
        fcx + 8,
        fcy + 12,
        [255, 255, 255, 255],
        5,
    );
    alpha_composite_at(&mut img_rgba, &flip, 0, 0);

    Ok(rgb_from_rgba(&img_rgba))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn spec() -> ThumbnailSpec {
        ThumbnailSpec::load(&PathBuf::from("thumbnail_kartu_v4.json")).unwrap()
    }

    fn read_curve(name: &str) -> Vec<f64> {
        let text = std::fs::read_to_string(format!("tests/data/curves/{name}")).unwrap();
        text.lines()
            .map(|l| l.trim().parse::<f64>().unwrap())
            .collect()
    }

    #[test]
    fn torn_curve_matches_numpy() {
        // Fixture: _torn_curve_x(1172, seed=11) numpy 1.26.4.
        let want = read_curve("torn_curve_1172_seed11.txt");
        let got = low_freq_curve(1172, 11, 5.0);
        assert_eq!(got.len(), want.len());
        let mut max_diff = 0.0f64;
        let mut exact = 0usize;
        for (a, b) in got.iter().zip(want.iter()) {
            let d = (a - b).abs();
            if d > max_diff {
                max_diff = d;
            }
            if d == 0.0 {
                exact += 1;
            }
        }
        assert!(
            max_diff < 1e-9,
            "torn curve max|diff| vs numpy: {max_diff} (exact {exact}/1172)"
        );
    }

    #[test]
    fn shift_curve_matches_numpy() {
        // Fixture: _smooth_shift_curve(938, seed=7) numpy 1.26.4.
        let want = read_curve("shift_curve_938_seed7.txt");
        let got = low_freq_curve(938, 7, 5.0);
        assert_eq!(got.len(), want.len());
        let mut max_diff = 0.0f64;
        let mut exact = 0usize;
        for (a, b) in got.iter().zip(want.iter()) {
            let d = (a - b).abs();
            if d > max_diff {
                max_diff = d;
            }
            if d == 0.0 {
                exact += 1;
            }
        }
        assert!(
            max_diff < 1e-9,
            "shift curve max|diff| vs numpy: {max_diff} (exact {exact}/938)"
        );
    }

    #[test]
    fn facecam_combo_shift_54() {
        // Build combo penuh dari aset nyata; SHIFT hitung-ulang harus 54,
        // LEFT −124, combo 1172×938 (build_facecam sudah assert pin).
        let spec = spec();
        let fc = build_facecam(&spec).unwrap();
        assert_eq!(fc.combo.dimensions(), (1172, 938));
        assert_eq!(fc.paper_mask.dimensions(), (1172, 938));
        assert_eq!(fc.shadow.dimensions(), (1172, 938));
        assert_eq!(fc.shift, 54);
        assert_eq!(fc.left, -124);
        assert_eq!(fc.top, -69);
    }

    #[test]
    fn render_9x16_dimensions() {
        let spec = spec();
        let fc = build_facecam(&spec).unwrap();
        let img = render(&spec, Format::NineSixteen, &fc).unwrap();
        assert_eq!(img.dimensions(), (1080, 1920));
    }

}

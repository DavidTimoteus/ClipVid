//! Port of Pillow 10.2.0 `src/libImaging/Draw.c` + the Python-level
//! `ImageDraw.py` dispatch (`ellipse`/`arc`/`pieslice`/`rectangle`/
//! `rounded_rectangle`/`line`) used by the Kartu v4 builder.
//!
//! Faithful port, not a reimplementation: every rounding, loop bound and
//! branch follows the C source line by line, so pixel output matches PIL
//! bit-for-bit on the shapes the builder uses.
//!
//! SEMANTIK DRAW — KOREKSI PENTING (ditemukan lewat parity harness,
//! 5 Des 2026): `DRAWINIT` di Draw.c memilih `draw32` vs `draw32rgba`
//! dari parameter **`op` = `self->blend`**, BUKAN dari mode gambar.
//! `ImageDraw.__init__` menyetel `blend = 1` HANYA bila menggambar RGBA
//! di atas gambar RGB; untuk `Draw(gambar RGBA)` biasa `blend = 0`,
//! jadi SEMUA draw v4 memakai **`draw32` = SET langsung nilai ink
//! 32-bit (termasuk alpha)** — bukan blend. Akibatnya:
//! - garis grid (255,255,255,90) pada layer RGBA menjadi piksel
//!   (255,255,255,90), BUKAN (90,90,90,0);
//! - shadow kartu (0,0,0,130) dan strip (0,0,0,90) benar-benar punya
//!   alpha 130/90 di layernya (baru terlihat saat alpha_composite);
//! - fill opaque (255,255,255,255) juga menyetel alpha ke 255.
//! Varian blend (`draw32rgba`, blend=1) tetap di-port sebagai fungsi
//! `*_blend` terpisah, tapi TIDAK dipakai pipeline v4.
//!
//! KOREKSI GRID (harness, tervalidasi dari PNG referensi — BUKAN klaim
//! SPEC §1.1.2/§5.4): garis lebar-2 menempati **[coord, coord+1]**,
//! bukan [coord-1, coord]. Port `wide_line` ini menghasilkan itu secara
//! alami: garis horizontal y=1280 lebar 2 menghasilkan quad dengan
//! simpul y=1280 dan y=1281, jadi baris 1280–1281 terisi dan baris 1279
//! tetap latar. JANGAN "memperbaiki" posisi garis dengan -1.
//!
//! Catatan: `draw_bitmap` (teks) TIDAK memakai DRAWINIT — ia memakai
//! `ImagingFill2`/`fill_mask_L` sendiri (lihat `text.rs` nanti).

use image::{GrayImage, RgbaImage};

use crate::pil::blend_u8;

// ---------------------------------------------------------------------------
// ROUND_UP / ROUND_DOWN — makro C di Draw.c
//
//   #define ROUND_UP(f)   ((int)((f) >= 0.0 ? floor((f)+0.5F) : -floor(fabs(f)+0.5F)))
//   #define ROUND_DOWN(f) ((int)((f) >= 0.0 ? ceil((f)-0.5F)  : -ceil(fabs(f)-0.5F)))
//
// Diterapkan ke nilai f32 (scanline polygon) maupun f64 (WideLine);
// perhitungannya di f64 — untuk nilai f32 hasilnya identik karena f32
// persis terwakili di f64 dan +0.5/-0.5 eksak.
// ---------------------------------------------------------------------------

/// ROUND_UP C: bulatkan ke terdekat, seri (.5) ke +inf / menjauhi nol.
pub fn round_up(f: f64) -> i32 {
    if f >= 0.0 {
        (f + 0.5).floor() as i32
    } else {
        -((f.abs() + 0.5).floor()) as i32
    }
}

/// ROUND_DOWN C: bulatkan ke terdekat, seri (.5) ke -inf / mendekati nol.
pub fn round_down(f: f64) -> i32 {
    if f >= 0.0 {
        (f - 0.5).ceil() as i32
    } else {
        -((f.abs() - 0.5).ceil()) as i32
    }
}

// ---------------------------------------------------------------------------
// hline / point — handler per mode
// ---------------------------------------------------------------------------

/// `hline8` (Draw.c): set piksel [x0..=x1] pada baris y ke ink (mode 'L').
pub fn hline_gray(img: &mut GrayImage, x0: i32, y: i32, x1: i32, ink: u8) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if y < 0 || y >= h {
        return;
    }
    let mut x0 = x0;
    let mut x1 = x1;
    if x0 < 0 {
        x0 = 0;
    } else if x0 >= w {
        return;
    }
    if x1 < 0 {
        return;
    } else if x1 >= w {
        x1 = w - 1;
    }
    if x0 <= x1 {
        for x in x0..=x1 {
            img.put_pixel(x as u32, y as u32, image::Luma([ink]));
        }
    }
}

/// `hline32` (Draw.c, jalur `draw32` — yang dipakai v4, blend=0):
/// set piksel [x0..=x1] pada baris y ke nilai ink 32-bit PENUH
/// (termasuk alpha). BUKAN blend.
pub fn hline_rgba(img: &mut RgbaImage, x0: i32, y: i32, x1: i32, ink: [u8; 4]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if y < 0 || y >= h {
        return;
    }
    let mut x0 = x0;
    let mut x1 = x1;
    if x0 < 0 {
        x0 = 0;
    } else if x0 >= w {
        return;
    }
    if x1 < 0 {
        return;
    } else if x1 >= w {
        x1 = w - 1;
    }
    if x0 <= x1 {
        for x in x0..=x1 {
            img.put_pixel(x as u32, y as u32, image::Rgba(ink));
        }
    }
}

/// `hline32rgba` (Draw.c, jalur `draw32rgba` — blend=1, HANYA untuk
/// menggambar RGBA di atas gambar RGB; TIDAK dipakai pipeline v4):
/// blend RGB piksel ke arah ink RGB dengan mask = ink alpha; alpha
/// tujuan TIDAK diubah.
pub fn hline_rgba_blend(img: &mut RgbaImage, x0: i32, y: i32, x1: i32, ink: [u8; 4]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if y < 0 || y >= h {
        return;
    }
    let mut x0 = x0;
    let mut x1 = x1;
    if x0 < 0 {
        x0 = 0;
    } else if x0 >= w {
        return;
    }
    if x1 < 0 {
        return;
    } else if x1 >= w {
        x1 = w - 1;
    }
    if x0 <= x1 {
        for x in x0..=x1 {
            let p = img.get_pixel_mut(x as u32, y as u32);
            p[0] = blend_u8(ink[3], p[0], ink[0]);
            p[1] = blend_u8(ink[3], p[1], ink[1]);
            p[2] = blend_u8(ink[3], p[2], ink[2]);
        }
    }
}

/// `point8` (Draw.c).
pub fn point_gray(img: &mut GrayImage, x: i32, y: i32, ink: u8) {
    if x >= 0 && x < img.width() as i32 && y >= 0 && y < img.height() as i32 {
        img.put_pixel(x as u32, y as u32, image::Luma([ink]));
    }
}

/// `point32` (Draw.c, jalur v4): set piksel ke ink penuh.
pub fn point_rgba(img: &mut RgbaImage, x: i32, y: i32, ink: [u8; 4]) {
    if x >= 0 && x < img.width() as i32 && y >= 0 && y < img.height() as i32 {
        img.put_pixel(x as u32, y as u32, image::Rgba(ink));
    }
}

/// `point32rgba` (Draw.c, jalur blend=1): blend RGB saja, alpha tetap.
pub fn point_rgba_blend(img: &mut RgbaImage, x: i32, y: i32, ink: [u8; 4]) {
    if x >= 0 && x < img.width() as i32 && y >= 0 && y < img.height() as i32 {
        let p = img.get_pixel_mut(x as u32, y as u32);
        p[0] = blend_u8(ink[3], p[0], ink[0]);
        p[1] = blend_u8(ink[3], p[1], ink[1]);
        p[2] = blend_u8(ink[3], p[2], ink[2]);
    }
}

// ---------------------------------------------------------------------------
// Bresenham line — `line8` / `line32rgba` (Draw.c).
// Perhatian: loop `i < n` (n = max(dx,dy)) — titik AKHIR TIDAK digambar.
// ---------------------------------------------------------------------------

fn bresenham(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    mut point: impl FnMut(i32, i32),
) {
    let (mut dx, mut dy) = (x1 - x0, y1 - y0);
    let xs = if dx < 0 {
        dx = -dx;
        -1
    } else {
        1
    };
    let ys = if dy < 0 {
        dy = -dy;
        -1
    } else {
        1
    };
    let (mut x0, mut y0) = (x0, y0);
    if dx == 0 {
        // vertikal
        for _ in 0..dy {
            point(x0, y0);
            y0 += ys;
        }
    } else if dy == 0 {
        // horizontal
        for _ in 0..dx {
            point(x0, y0);
            x0 += xs;
        }
    } else if dx > dy {
        // Bresenham, kemiringan horizontal
        let mut n = dx;
        let mut dy2 = dy + dy;
        let mut e = dy2 - dx;
        let mut dx2 = dx + dx;
        for _ in 0..n {
            point(x0, y0);
            if e >= 0 {
                y0 += ys;
                e -= dx2;
            }
            e += dy2;
            x0 += xs;
        }
    } else {
        // Bresenham, kemiringan vertikal
        let mut n = dy;
        let mut dx2 = dx + dx;
        let mut e = dx2 - dy;
        let mut dy2 = dy + dy;
        for _ in 0..n {
            point(x0, y0);
            if e >= 0 {
                x0 += xs;
                e -= dy2;
            }
            e += dx2;
            y0 += ys;
        }
    }
}

// (Bresenham dipakai lewat `line_gray`/`line_rgba` dispatch di bawah;
// helper `line_gray_bresenham` / `line_rgba_bresenham` ada di sana.)

// ---------------------------------------------------------------------------
// Polygon engine — `Edge` / `add_edge` / `polygon_generic` (Draw.c)
// ---------------------------------------------------------------------------

/// Deskriptor edge mesin polygon (Draw.c).
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub d: i32,
    pub x0: i32,
    pub y0: i32,
    pub xmin: i32,
    pub ymin: i32,
    pub xmax: i32,
    pub ymax: i32,
    pub dx: f32,
}

/// `add_edge` (Draw.c) — verbatim.
pub fn add_edge(x0: i32, y0: i32, x1: i32, y1: i32) -> Edge {
    let (xmin, xmax) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let (ymin, ymax) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    let (d, dx) = if y0 == y1 {
        (0, 0.0f32)
    } else {
        let dx = (x1 - x0) as f32 / (y1 - y0) as f32;
        let d = if y0 == ymin { 1 } else { -1 };
        (d, dx)
    };
    Edge {
        d,
        x0,
        y0,
        xmin,
        ymin,
        xmax,
        ymax,
        dx,
    }
}

/// `draw_horizontal_lines` (Draw.c) — dipakai jalur hasAlpha (RGBA).
fn draw_horizontal_lines(
    edges: &[Edge],
    hline: &mut dyn FnMut(i32, i32, i32),
    x_pos: &mut i32,
    y: i32,
) {
    for e in edges {
        if e.ymin == y && e.ymin == e.ymax {
            let mut xmin = e.xmin;
            if *x_pos != -1 && *x_pos < xmin {
                // Garis akan berada setelah posisi saat ini
                continue;
            }
            let xmax = e.xmax;
            if *x_pos > xmin {
                xmin = *x_pos;
                if xmax < xmin {
                    continue;
                }
            }
            hline(xmin, y, xmax);
            *x_pos = xmax + 1;
        }
    }
}

/// `polygon_generic` (Draw.c) — verbatim, termasuk quirk `xx[k]` pada
/// blok connect-corner (indeks ke array xx, BUKAN ke edge yang berpotongan).
///
/// `hline(x0, y, x1)`, `has_alpha` = 1 untuk RGBA (polygon32rgba),
/// 0 untuk 'L' (polygon8). `ysize` = tinggi gambar.
pub fn polygon_fill(
    edges: &[Edge],
    has_alpha: bool,
    ysize: i32,
    hline: &mut dyn FnMut(i32, i32, i32),
) {
    let n = edges.len();
    if n == 0 {
        return;
    }
    let mut ymin = ysize - 1;
    let mut ymax = 0i32;
    let mut edge_table: Vec<&Edge> = Vec::with_capacity(n);
    for e in edges {
        if ymin > e.ymin {
            ymin = e.ymin;
        }
        if ymax < e.ymax {
            ymax = e.ymax;
        }
        if e.ymin == e.ymax {
            if !has_alpha {
                hline(e.xmin, e.ymin, e.xmax);
            }
            continue;
        }
        edge_table.push(e);
    }
    if ymin < 0 {
        ymin = 0;
    }
    if ymax > ysize {
        ymax = ysize;
    }
    let edge_count = edge_table.len();
    let mut xx = vec![0.0f32; edge_count * 2];
    let mut y = ymin;
    while y <= ymax {
        let mut j = 0usize;
        for i in 0..edge_count {
            let current = edge_table[i];
            if y >= current.ymin && y <= current.ymax {
                xx[j] = (y - current.y0) as f32 * current.dx + current.x0 as f32;
                j += 1;
                if y == current.ymax && y < ymax {
                    // Needed to draw consistent polygons
                    xx[j] = xx[j - 1];
                    j += 1;
                } else if current.dx != 0.0 && xx[j - 1].round() == xx[j - 1] {
                    // Connect discontiguous corners
                    for k in 0..i {
                        let other = edge_table[k];
                        if (current.dx > 0.0 && other.dx <= 0.0)
                            || (current.dx < 0.0 && other.dx >= 0.0)
                        {
                            continue;
                        }
                        if ((y == current.ymin && y == other.ymin)
                            || (y == current.ymax && y == other.ymax))
                            && xx[j - 1]
                                == (y - other.y0) as f32 * other.dx + other.x0 as f32
                        {
                            let offset = if y == ymax { -1 } else { 1 };
                            let adjacent_line_x =
                                (y + offset - current.y0) as f32 * current.dx
                                    + current.x0 as f32;
                            let adjacent_line_x_other =
                                (y + offset - other.y0) as f32 * other.dx
                                    + other.x0 as f32;
                            if y == current.ymax {
                                if current.dx > 0.0 {
                                    xx[k] = adjacent_line_x
                                        .max(adjacent_line_x_other)
                                        + 1.0;
                                } else {
                                    xx[k] = adjacent_line_x
                                        .min(adjacent_line_x_other)
                                        - 1.0;
                                }
                            } else if current.dx > 0.0 {
                                xx[k] = adjacent_line_x.min(adjacent_line_x_other);
                            } else {
                                xx[k] = adjacent_line_x.max(adjacent_line_x_other)
                                    + 1.0;
                            }
                            break;
                        }
                    }
                }
            }
        }
        // qsort(xx, j, ...) — sort stabil; nilai sama menghasilkan hline
        // yang sama, jadi urutan antar nilai sama tidak berpengaruh.
        xx[..j].sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if has_alpha {
            let mut x_pos = if j == 0 { -1 } else { 0 };
            let mut i = 1usize;
            while i < j {
                let x_end = round_down(xx[i] as f64);
                if x_end < x_pos {
                    i += 2;
                    continue;
                }
                draw_horizontal_lines(edges, hline, &mut x_pos, y);
                if x_end < x_pos {
                    i += 2;
                    continue;
                }
                let mut x_start = round_up(xx[i - 1] as f64);
                if x_pos > x_start {
                    x_start = x_pos;
                    if x_end < x_start {
                        i += 2;
                        continue;
                    }
                }
                hline(x_start, y, x_end);
                x_pos = x_end + 1;
                i += 2;
            }
            draw_horizontal_lines(edges, hline, &mut x_pos, y);
        } else {
            let mut i = 1usize;
            while i < j {
                hline(round_up(xx[i - 1] as f64), y, round_down(xx[i] as f64));
                i += 2;
            }
        }
        y += 1;
    }
}

/// Isi polygon (titik-titik sudut, urutan seperti PIL) pada 'L'.
pub fn polygon_fill_gray(img: &mut GrayImage, points: &[(i32, i32)], ink: u8) {
    let mut edges: Vec<Edge> = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let (x0, y0) = points[i];
        let (x1, y1) = points[(i + 1) % points.len()];
        edges.push(add_edge(x0, y0, x1, y1));
    }
    let h = img.height() as i32;
    let w = img.width();
    let ptr = img.as_mut_ptr();
    let mut hline = |x0: i32, y: i32, x1: i32| {
        if y < 0 || y >= h {
            return;
        }
        let mut x0 = x0;
        let mut x1 = x1;
        if x0 < 0 {
            x0 = 0;
        } else if x0 >= w as i32 {
            return;
        }
        if x1 < 0 {
            return;
        } else if x1 >= w as i32 {
            x1 = w as i32 - 1;
        }
        if x0 <= x1 {
            for x in x0..=x1 {
                unsafe {
                    *ptr.add((y as usize) * (w as usize) + (x as usize)) = ink;
                }
            }
        }
    };
    polygon_fill(&edges, false, h, &mut hline);
}

/// Isi polygon pada RGBA — jalur v4 (`draw32`, blend=0): SET piksel ke
/// ink penuh, `hasAlpha = 0` (polygon32).
pub fn polygon_fill_rgba(img: &mut RgbaImage, points: &[(i32, i32)], ink: [u8; 4]) {
    let mut edges: Vec<Edge> = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let (x0, y0) = points[i];
        let (x1, y1) = points[(i + 1) % points.len()];
        edges.push(add_edge(x0, y0, x1, y1));
    }
    let h = img.height() as i32;
    let w = img.width();
    let ptr = img.as_mut_ptr();
    let mut hline = |x0: i32, y: i32, x1: i32| {
        if y < 0 || y >= h {
            return;
        }
        let mut x0 = x0;
        let mut x1 = x1;
        if x0 < 0 {
            x0 = 0;
        } else if x0 >= w as i32 {
            return;
        }
        if x1 < 0 {
            return;
        } else if x1 >= w as i32 {
            x1 = w as i32 - 1;
        }
        if x0 <= x1 {
            for x in x0..=x1 {
                unsafe {
                    let p = ptr.add(((y as usize) * (w as usize) + (x as usize)) * 4);
                    *p = ink[0];
                    *p.add(1) = ink[1];
                    *p.add(2) = ink[2];
                    *p.add(3) = ink[3];
                }
            }
        }
    };
    polygon_fill(&edges, false, h, &mut hline);
}

/// Isi polygon pada RGBA — jalur blend=1 (`draw32rgba`, polygon32rgba):
/// blend RGB, alpha tetap. TIDAK dipakai pipeline v4; disimpan demi
/// kesetiaan port.
pub fn polygon_fill_rgba_blend(img: &mut RgbaImage, points: &[(i32, i32)], ink: [u8; 4]) {
    let mut edges: Vec<Edge> = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let (x0, y0) = points[i];
        let (x1, y1) = points[(i + 1) % points.len()];
        edges.push(add_edge(x0, y0, x1, y1));
    }
    let h = img.height() as i32;
    let w = img.width();
    let ptr = img.as_mut_ptr();
    let mut hline = |x0: i32, y: i32, x1: i32| {
        if y < 0 || y >= h {
            return;
        }
        let mut x0 = x0;
        let mut x1 = x1;
        if x0 < 0 {
            x0 = 0;
        } else if x0 >= w as i32 {
            return;
        }
        if x1 < 0 {
            return;
        } else if x1 >= w as i32 {
            x1 = w as i32 - 1;
        }
        if x0 <= x1 {
            for x in x0..=x1 {
                unsafe {
                    let p = ptr.add(((y as usize) * (w as usize) + (x as usize)) * 4);
                    *p = blend_u8(ink[3], *p, ink[0]);
                    *p.add(1) = blend_u8(ink[3], *p.add(1), ink[1]);
                    *p.add(2) = blend_u8(ink[3], *p.add(2), ink[2]);
                }
            }
        }
    };
    polygon_fill(&edges, true, h, &mut hline);
}

// ---------------------------------------------------------------------------
// WideLine + line (dispatch ImageDraw.line: width 0/1 -> Bresenham,
// width > 1 -> WideLine) + rectangle
// ---------------------------------------------------------------------------

/// `ImagingDrawWideLine` (Draw.c) pada 'L'.
pub fn wide_line_gray(
    img: &mut GrayImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: u8,
    width: i32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    if dx == 0 && dy == 0 {
        point_gray(img, x0, y0, ink);
        return;
    }
    let big_hyp = (dx as f64).hypot(dy as f64);
    let small_hyp = (width - 1) as f64 / 2.0;
    let ratio_max = round_up(small_hyp) as f64 / big_hyp;
    let ratio_min = round_down(small_hyp) as f64 / big_hyp;
    let dxmin = round_down(ratio_min * dy as f64);
    let dxmax = round_down(ratio_max * dy as f64);
    let dymin = round_down(ratio_min * dx as f64);
    let dymax = round_down(ratio_max * dx as f64);
    let vertices = [
        (x0 - dxmin, y0 + dymax),
        (x1 - dxmin, y1 + dymax),
        (x1 + dxmax, y1 - dymin),
        (x0 + dxmax, y0 - dymin),
    ];
    polygon_fill_gray(img, &vertices, ink);
}

/// `ImagingDrawWideLine` (Draw.c) pada RGBA.
pub fn wide_line_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: [u8; 4],
    width: i32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    if dx == 0 && dy == 0 {
        point_rgba(img, x0, y0, ink);
        return;
    }
    let big_hyp = (dx as f64).hypot(dy as f64);
    let small_hyp = (width - 1) as f64 / 2.0;
    let ratio_max = round_up(small_hyp) as f64 / big_hyp;
    let ratio_min = round_down(small_hyp) as f64 / big_hyp;
    let dxmin = round_down(ratio_min * dy as f64);
    let dxmax = round_down(ratio_max * dy as f64);
    let dymin = round_down(ratio_min * dx as f64);
    let dymax = round_down(ratio_max * dx as f64);
    let vertices = [
        (x0 - dxmin, y0 + dymax),
        (x1 - dxmin, y1 + dymax),
        (x1 + dxmax, y1 - dymin),
        (x0 + dxmax, y0 - dymin),
    ];
    polygon_fill_rgba(img, &vertices, ink);
}

/// `ImageDraw.line` (satu segmen): width 0/1 → Bresenham, >1 → WideLine.
pub fn line_gray(img: &mut GrayImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: u8, width: i32) {
    if width <= 1 {
        line_gray_bresenham(img, x0, y0, x1, y1, ink);
    } else {
        wide_line_gray(img, x0, y0, x1, y1, ink, width);
    }
}

/// `ImageDraw.line` (satu segmen) pada RGBA.
pub fn line_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: [u8; 4],
    width: i32,
) {
    if width <= 1 {
        line_rgba_bresenham(img, x0, y0, x1, y1, ink);
    } else {
        wide_line_rgba(img, x0, y0, x1, y1, ink, width);
    }
}

/// Nama internal agar tidak bentrok dengan dispatch `line_gray`/`line_rgba`.
fn line_gray_bresenham(img: &mut GrayImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: u8) {
    let w = img.width();
    let h = img.height();
    let ptr = img.as_mut_ptr();
    bresenham(x0, y0, x1, y1, |x, y| {
        if x >= 0 && (x as u32) < w && y >= 0 && (y as u32) < h {
            unsafe {
                *ptr.add((y as usize) * (w as usize) + (x as usize)) = ink;
            }
        }
    });
}

fn line_rgba_bresenham(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: [u8; 4]) {
    let w = img.width();
    let h = img.height();
    let ptr = img.as_mut_ptr();
    bresenham(x0, y0, x1, y1, |x, y| {
        if x >= 0 && (x as u32) < w && y >= 0 && (y as u32) < h {
            unsafe {
                let p = ptr.add(((y as usize) * (w as usize) + (x as usize)) * 4);
                *p = ink[0];
                *p.add(1) = ink[1];
                *p.add(2) = ink[2];
                *p.add(3) = ink[3];
            }
        }
    });
}

/// `ImagingDrawRectangle` fill (Draw.c) pada 'L'.
pub fn rectangle_fill_gray(img: &mut GrayImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: u8) {
    let (mut y0, mut y1) = if y0 > y1 { (y1, y0) } else { (y0, y1) };
    let h = img.height() as i32;
    if y0 < 0 {
        y0 = 0;
    } else if y0 >= h {
        return;
    }
    if y1 < 0 {
        return;
    } else if y1 > h {
        y1 = h;
    }
    for y in y0..=y1 {
        hline_gray(img, x0, y, x1, ink);
    }
}

/// `ImagingDrawRectangle` fill (Draw.c) pada RGBA.
pub fn rectangle_fill_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: [u8; 4],
) {
    let (mut y0, mut y1) = if y0 > y1 { (y1, y0) } else { (y0, y1) };
    let h = img.height() as i32;
    if y0 < 0 {
        y0 = 0;
    } else if y0 >= h {
        return;
    }
    if y1 < 0 {
        return;
    } else if y1 > h {
        y1 = h;
    }
    for y in y0..=y1 {
        hline_rgba(img, x0, y, x1, ink);
    }
}

// ---------------------------------------------------------------------------
// Mesin ellipse — Draw.c baris ~850-1620 (quarter_* / ellipse_* /
// clip tree / arc_init / pie_init / clip_ellipse_next / ellipseNew /
// clipEllipseNew). Port literal; chord/chord_line/pie_side TIDAK dipakai
// builder v4 jadi tidak di-port.
// ---------------------------------------------------------------------------

/// `quarter_state` (Draw.c).
#[derive(Clone, Copy, Default)]
struct QuarterState {
    a: i32,
    b: i32,
    cx: i32,
    cy: i32,
    ex: i32,
    ey: i32,
    a2: i64,
    b2: i64,
    a2b2: i64,
    finished: bool,
}

fn quarter_init(s: &mut QuarterState, a: i32, b: i32) {
    if a < 0 || b < 0 {
        s.finished = true;
    } else {
        s.a = a;
        s.b = b;
        s.cx = a;
        s.cy = b % 2;
        s.ex = a % 2;
        s.ey = b;
        s.a2 = (a as i64) * (a as i64);
        s.b2 = (b as i64) * (b as i64);
        s.a2b2 = s.a2 * s.b2;
        s.finished = false;
    }
}

/// `quarter_delta` (Draw.c): |a²y² + b²x² − a²b²|.
fn quarter_delta(s: &QuarterState, x: i64, y: i64) -> i64 {
    (s.a2 * y * y + s.b2 * x * x - s.a2b2).abs()
}

/// `quarter_next` (Draw.c): `Some((x, y))` atau `None` bila selesai.
/// Perhatian: bila `None`, cx/cy TIDAK diubah (C tidak menulis *ret_*).
fn quarter_next(s: &mut QuarterState) -> Option<(i32, i32)> {
    if s.finished {
        return None;
    }
    let ret = (s.cx, s.cy);
    if s.cx == s.ex && s.cy == s.ey {
        s.finished = true;
    } else {
        // Algoritma Bresenham, 3 kandidat titik berikut.
        let mut nx = s.cx;
        let mut ny = s.cy + 2;
        let mut ndelta = quarter_delta(s, nx as i64, ny as i64);
        if nx > 1 {
            let mut newdelta = quarter_delta(s, (s.cx - 2) as i64, (s.cy + 2) as i64);
            if ndelta > newdelta {
                nx = s.cx - 2;
                ny = s.cy + 2;
                ndelta = newdelta;
            }
            newdelta = quarter_delta(s, (s.cx - 2) as i64, s.cy as i64);
            if ndelta > newdelta {
                nx = s.cx - 2;
                ny = s.cy;
            }
        }
        s.cx = nx;
        s.cy = ny;
    }
    Some(ret)
}

/// `ellipse_state` (Draw.c).
#[derive(Default)]
struct EllipseState {
    st_o: QuarterState,
    st_i: QuarterState,
    py: i32,
    pl: i32,
    pr: i32,
    cy: [i32; 4],
    cl: [i32; 4],
    cr: [i32; 4],
    bufcnt: i32,
    finished: bool,
    leftmost: i32,
}

fn ellipse_init(s: &mut EllipseState, a: i32, b: i32, w: i32) {
    s.bufcnt = 0;
    s.leftmost = a % 2;
    quarter_init(&mut s.st_o, a, b);
    match quarter_next(&mut s.st_o) {
        None => {
            s.finished = true;
        }
        Some((pr, py)) => {
            s.finished = false;
            quarter_init(&mut s.st_i, a - 2 * (w - 1), b - 2 * (w - 1));
            s.pr = pr;
            s.py = py;
            s.pl = s.leftmost;
        }
    }
}

/// `ellipse_next` (Draw.c): `Some((x0, y, x1))` atau `None`.
fn ellipse_next(s: &mut EllipseState) -> Option<(i32, i32, i32)> {
    if s.bufcnt == 0 {
        if s.finished {
            return None;
        }
        let y = s.py;
        let mut l = s.pl;
        let r = s.pr;
        let mut cx = 0i32;
        let mut cy = 0i32;
        // while ((next_ret = quarter_next(&st_o, &cx, &cy)) != -1 && cy <= y) {}
        let mut finished_o = false;
        loop {
            match quarter_next(&mut s.st_o) {
                None => {
                    finished_o = true;
                    break;
                }
                Some((x, yy)) => {
                    cx = x;
                    cy = yy;
                    if cy > y {
                        break;
                    }
                }
            }
        }
        if finished_o {
            s.finished = true;
        } else {
            s.pr = cx;
            s.py = cy;
        }
        // while ((next_ret = quarter_next(&st_i, &cx, &cy)) != -1 && cy <= y) { l = cx; }
        let mut finished_i = false;
        loop {
            match quarter_next(&mut s.st_i) {
                None => {
                    finished_i = true;
                    break;
                }
                Some((x, yy)) => {
                    cx = x;
                    cy = yy;
                    if cy > y {
                        break;
                    }
                    l = cx;
                }
            }
        }
        s.pl = if finished_i { s.leftmost } else { cx };

        if (l > 0 || l < r) && y > 0 {
            s.cl[s.bufcnt as usize] = if l == 0 { 2 } else { l };
            s.cy[s.bufcnt as usize] = y;
            s.cr[s.bufcnt as usize] = r;
            s.bufcnt += 1;
        }
        if y > 0 {
            s.cl[s.bufcnt as usize] = -r;
            s.cy[s.bufcnt as usize] = y;
            s.cr[s.bufcnt as usize] = -l;
            s.bufcnt += 1;
        }
        if l > 0 || l < r {
            s.cl[s.bufcnt as usize] = if l == 0 { 2 } else { l };
            s.cy[s.bufcnt as usize] = -y;
            s.cr[s.bufcnt as usize] = r;
            s.bufcnt += 1;
        }
        s.cl[s.bufcnt as usize] = -r;
        s.cy[s.bufcnt as usize] = -y;
        s.cr[s.bufcnt as usize] = -l;
        s.bufcnt += 1;
    }
    s.bufcnt -= 1;
    Some((
        s.cl[s.bufcnt as usize],
        s.cy[s.bufcnt as usize],
        s.cr[s.bufcnt as usize],
    ))
}

// --- Clip tree ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ClipType {
    And,
    Or,
    Clip,
}

#[derive(Clone, Copy, Debug)]
struct ClipNode {
    ty: ClipType,
    a: f64,
    b: f64,
    c: f64,
    l: Option<usize>,
    r: Option<usize>,
}

impl ClipNode {
    fn clip(a: f64, b: f64, c: f64) -> Self {
        ClipNode {
            ty: ClipType::Clip,
            a,
            b,
            c,
            l: None,
            r: None,
        }
    }
    fn combine(ty: ClipType) -> Self {
        ClipNode {
            ty,
            a: 0.0,
            b: 0.0,
            c: 0.0,
            l: None,
            r: None,
        }
    }
}

/// `clip_ellipse_state` (Draw.c) — node disimpan di Vec, anak dirujuk
/// lewat indeks (C memakai pointer ke `nodes[7]`).
struct ClipEllipseState {
    st: EllipseState,
    nodes: Vec<ClipNode>,
    root: Option<usize>,
    head: std::collections::VecDeque<(i32, i8)>,
    y: i32,
}

impl ClipEllipseState {
    fn new() -> Self {
        ClipEllipseState {
            st: EllipseState::default(),
            nodes: Vec::with_capacity(7),
            root: None,
            head: std::collections::VecDeque::new(),
            y: 0,
        }
    }

    fn alloc(&mut self, node: ClipNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// `clip_tree_transpose` (Draw.c): cerminkan semua node CLIP terhadap
    /// garis y = x (tukar a dan b).
    fn clip_tree_transpose(&mut self) {
        fn walk(nodes: &mut [ClipNode], idx: Option<usize>) {
            if let Some(i) = idx {
                if nodes[i].ty == ClipType::Clip {
                    let t = nodes[i].a;
                    nodes[i].a = nodes[i].b;
                    nodes[i].b = t;
                }
                let (l, r) = (nodes[i].l, nodes[i].r);
                walk(nodes, l);
                walk(nodes, r);
            }
        }
        let root = self.root;
        walk(&mut self.nodes, root);
    }

    /// `clip_tree_do_clip` (Draw.c) — mengembalikan daftar event
    /// (x, type) terurut: 1 = ujung kiri, -1 = ujung kanan.
    fn clip_tree_do_clip(
        &self,
        root: Option<usize>,
        mut x0: i32,
        y: i32,
        mut x1: i32,
    ) -> Vec<(i32, i8)> {
        let Some(ri) = root else {
            return vec![(x0, 1), (x1, -1)];
        };
        let node = self.nodes[ri];
        if node.ty == ClipType::Clip {
            let eps = 1e-9f64;
            let (a, b, c) = (node.a, node.b, node.c);
            if a.abs() < eps {
                if b * (y as f64) + c < -eps {
                    x0 = 1;
                    x1 = 0;
                }
            } else {
                // X perpotongan
                let ix = -(b * (y as f64) + c) / a;
                if a * (x0 as f64) + b * (y as f64) + c < eps {
                    x0 = f64::max(x0 as f64, ix).round() as i32;
                }
                if a * (x1 as f64) + b * (y as f64) + c < eps {
                    x1 = f64::min(x1 as f64, ix).round() as i32;
                }
            }
            if x0 <= x1 {
                vec![(x0, 1), (x1, -1)]
            } else {
                vec![]
            }
        } else {
            let l1 = self.clip_tree_do_clip(node.l, x0, y, x1);
            let l2 = self.clip_tree_do_clip(node.r, x0, y, x1);
            let mut out: Vec<(i32, i8)> = Vec::new();
            let mut tail_type: Option<i8> = None;
            let (mut i1, mut i2) = (0usize, 0usize);
            let (mut k1, mut k2) = (0i32, 0i32);
            while i1 < l1.len() || i2 < l2.len() {
                let t: (i32, i8);
                if i2 >= l2.len()
                    || (i1 < l1.len()
                        && (l1[i1].0 < l2[i2].0
                            || (l1[i1].0 == l2[i2].0 && l1[i1].1 > l2[i2].1)))
                {
                    t = l1[i1];
                    k1 += t.1 as i32;
                    i1 += 1;
                } else {
                    t = l2[i2];
                    k2 += t.1 as i32;
                    i2 += 1;
                }
                let emit = if node.ty == ClipType::Or {
                    (t.1 == 1 && (tail_type.is_none() || tail_type == Some(-1)))
                        || (t.1 == -1 && k1 == 0 && k2 == 0)
                } else {
                    (t.1 == 1
                        && (tail_type.is_none() || tail_type == Some(-1))
                        && k1 > 0
                        && k2 > 0)
                        || (t.1 == -1
                            && tail_type == Some(1)
                            && (k1 == 0 || k2 == 0))
                };
                if emit {
                    out.push(t);
                    tail_type = Some(t.1);
                }
            }
            out
        }
    }

    /// `clip_ellipse_next` (Draw.c).
    fn clip_ellipse_next(&mut self) -> Option<(i32, i32, i32)> {
        while self.head.is_empty() {
            let (x0, y, x1) = ellipse_next(&mut self.st)?;
            let ev = self.clip_tree_do_clip(self.root, x0, y, x1);
            self.y = y;
            for e in ev {
                self.head.push_back(e);
            }
        }
        let (x0, _) = self.head.pop_front().unwrap();
        let (x1, _) = self.head.pop_front().expect("event list harus berpasangan");
        Some((x0, self.y, x1))
    }
}

/// `normalize_angles` (Draw.c) — hasil: 0 <= al < 360, al <= ar <= al+360.
/// Sudut f32; `fmod` C == operator `%` Rust untuk f32.
fn normalize_angles(al: &mut f32, ar: &mut f32) {
    if *ar - *al >= 360.0 {
        *al = 0.0;
        *ar = 360.0;
    } else {
        // Baris pertama memakai *al LAMA; baris kedua memakai *al BARU.
        *al = if *al < 0.0 {
            (360.0 - (-*al % 360.0)) % 360.0
        } else {
            *al % 360.0
        };
        let diff = if *ar < *al {
            360.0 - ((*al - *ar) % 360.0)
        } else {
            *ar - *al
        };
        *ar = *al + diff % 360.0;
    }
}

/// `arc_init` (Draw.c).
fn arc_init(s: &mut ClipEllipseState, a: i32, b: i32, w: i32, al: f32, ar: f32) {
    if a < b {
        // Transposisi sistem koordinat.
        arc_init(s, b, a, w, 90.0 - ar, 90.0 - al);
        ellipse_init(&mut s.st, a, b, w);
        s.clip_tree_transpose();
    } else {
        // a >= b, berdasarkan elips "lebar".
        ellipse_init(&mut s.st, a, b, w);
        s.head.clear();
        s.nodes.clear();
        s.root = None;
        let (mut al, mut ar) = (al, ar);
        normalize_angles(&mut al, &mut ar);
        if ar == al + 360.0 {
            s.root = None;
        } else {
            let lc = s.alloc(ClipNode::clip(0.0, 0.0, 0.0));
            let rc = s.alloc(ClipNode::clip(0.0, 0.0, 0.0));
            s.nodes[lc].a = -(a as f64) * ((al as f64) * std::f64::consts::PI / 180.0).sin();
            s.nodes[lc].b = (b as f64) * ((al as f64) * std::f64::consts::PI / 180.0).cos();
            s.nodes[lc].c = ((a * a - b * b) as f64)
                * ((al as f64) * std::f64::consts::PI / 90.0).sin()
                / 2.0;
            s.nodes[rc].a = (a as f64) * ((ar as f64) * std::f64::consts::PI / 180.0).sin();
            s.nodes[rc].b = -(b as f64) * ((ar as f64) * std::f64::consts::PI / 180.0).cos();
            s.nodes[rc].c = ((b * b - a * a) as f64)
                * ((ar as f64) * std::f64::consts::PI / 90.0).sin()
                / 2.0;
            if al % 180.0 == 0.0 || ar % 180.0 == 0.0 {
                let root = s.alloc(ClipNode::combine(if ar - al < 180.0 {
                    ClipType::And
                } else {
                    ClipType::Or
                }));
                s.nodes[root].l = Some(lc);
                s.nodes[root].r = Some(rc);
                s.root = Some(root);
            } else if ((al / 180.0) as i32 + (ar / 180.0) as i32) % 2 == 1 {
                let root = s.alloc(ClipNode::combine(ClipType::Or));
                let root_l = s.alloc(ClipNode::combine(ClipType::And));
                let root_l_l = s.alloc(ClipNode::clip(0.0, 0.0, 0.0));
                s.nodes[root].l = Some(root_l);
                s.nodes[root_l].l = Some(root_l_l);
                s.nodes[root_l].r = Some(lc);
                let root_r = s.alloc(ClipNode::combine(ClipType::And));
                let root_r_l = s.alloc(ClipNode::clip(0.0, 0.0, 0.0));
                s.nodes[root].r = Some(root_r);
                s.nodes[root_r].l = Some(root_r_l);
                s.nodes[root_r].r = Some(rc);
                s.nodes[root_l_l].b = if (al / 180.0) as i32 % 2 == 0 { 1.0 } else { -1.0 };
                s.nodes[root_r_l].b = if (ar / 180.0) as i32 % 2 == 0 { 1.0 } else { -1.0 };
                s.root = Some(root);
            } else {
                let ty = if ar - al < 180.0 {
                    ClipType::And
                } else {
                    ClipType::Or
                };
                let root = s.alloc(ClipNode::combine(ty));
                let root_l = s.alloc(ClipNode::combine(ty));
                let root_r = s.alloc(ClipNode::clip(
                    0.0,
                    if ar < 180.0 || ar > 540.0 { 1.0 } else { -1.0 },
                    0.0,
                ));
                s.nodes[root].l = Some(root_l);
                s.nodes[root].r = Some(root_r);
                s.nodes[root_l].l = Some(lc);
                s.nodes[root_l].r = Some(rc);
                s.root = Some(root);
            }
        }
    }
}

/// `pie_init` (Draw.c).
fn pie_init(s: &mut ClipEllipseState, a: i32, b: i32, w: i32, al: f32, ar: f32) {
    ellipse_init(&mut s.st, a, b, w);
    s.head.clear();
    s.nodes.clear();
    s.root = None;

    // Persamaan garis untuk sisi-sisi pie.
    let xl = (a as f64) * ((al as f64) * std::f64::consts::PI / 180.0).cos();
    let xr = (a as f64) * ((ar as f64) * std::f64::consts::PI / 180.0).cos();
    let yl = (b as f64) * ((al as f64) * std::f64::consts::PI / 180.0).sin();
    let yr = (b as f64) * ((ar as f64) * std::f64::consts::PI / 180.0).sin();

    let lc = s.alloc(ClipNode::clip(-yl, xl, 0.0));
    let rc = s.alloc(ClipNode::clip(yr, -xr, 0.0));
    let root = s.alloc(ClipNode::combine(if ar - al < 180.0 {
        ClipType::And
    } else {
        ClipType::Or
    }));
    s.nodes[root].l = Some(lc);
    s.nodes[root].r = Some(rc);
    s.root = Some(root);

    // Satu semiplane tambahan untuk menghindari spike.
    if ar - al < 90.0 {
        let old_root = root;
        let spike = s.alloc(ClipNode::clip((xl + xr) / 2.0, (yl + yr) / 2.0, 0.0));
        let new_root = s.alloc(ClipNode::combine(ClipType::And));
        s.nodes[new_root].l = Some(old_root);
        s.nodes[new_root].r = Some(spike);
        s.root = Some(new_root);
    }
}

// --- Driver ellipse / arc / pie --------------------------------------------

enum EllipseKind {
    Fill,
    Outline(i32),
    Pie(f32, f32),
}

/// `ellipseNew` / `clipEllipseNew` (Draw.c) — loop hline dengan
/// `x0 + (X0 + a)/2, y0 + (Y + b)/2, x0 + (X1 + a)/2` (pembagian integer C).
fn ellipse_driver(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    kind: EllipseKind,
    hline: &mut dyn FnMut(i32, i32, i32),
) {
    let a = x1 - x0;
    let b = y1 - y0;
    if a < 0 || b < 0 {
        return;
    }
    match kind {
        EllipseKind::Fill => {
            let mut st = EllipseState::default();
            ellipse_init(&mut st, a, b, a + b);
            while let Some((x0e, yy, x1e)) = ellipse_next(&mut st) {
                hline(x0 + (x0e + a) / 2, y0 + (yy + b) / 2, x0 + (x1e + a) / 2);
            }
        }
        EllipseKind::Outline(w) => {
            let mut st = EllipseState::default();
            ellipse_init(&mut st, a, b, w);
            while let Some((x0e, yy, x1e)) = ellipse_next(&mut st) {
                hline(x0 + (x0e + a) / 2, y0 + (yy + b) / 2, x0 + (x1e + a) / 2);
            }
        }
        EllipseKind::Pie(start, end) => {
            let mut s = ClipEllipseState::new();
            pie_init(&mut s, a, b, a + b, start, end);
            while let Some((x0e, yy, x1e)) = s.clip_ellipse_next() {
                hline(x0 + (x0e + a) / 2, y0 + (yy + b) / 2, x0 + (x1e + a) / 2);
            }
        }
    }
}

fn arc_driver(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    start: f32,
    end: f32,
    width: i32,
    hline: &mut dyn FnMut(i32, i32, i32),
) {
    let a = x1 - x0;
    let b = y1 - y0;
    if a < 0 || b < 0 {
        return;
    }
    let mut s = ClipEllipseState::new();
    arc_init(&mut s, a, b, width, start, end);
    while let Some((x0e, yy, x1e)) = s.clip_ellipse_next() {
        hline(x0 + (x0e + a) / 2, y0 + (yy + b) / 2, x0 + (x1e + a) / 2);
    }
}

// --- Wrapper publik (dispatch ImageDraw.py) --------------------------------

/// `ImageDraw.ellipse(xy, fill=ink)` → fill=1.
pub fn ellipse_fill_gray(img: &mut GrayImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: u8) {
    let mut hline = |a: i32, y: i32, b: i32| hline_gray(img, a, y, b, ink);
    ellipse_driver(x0, y0, x1, y1, EllipseKind::Fill, &mut hline);
}

/// `ImageDraw.ellipse(xy, fill=ink)` pada RGBA.
pub fn ellipse_fill_rgba(img: &mut RgbaImage, x0: i32, y0: i32, x1: i32, y1: i32, ink: [u8; 4]) {
    let mut hline = |a: i32, y: i32, b: i32| hline_rgba(img, a, y, b, ink);
    ellipse_driver(x0, y0, x1, y1, EllipseKind::Fill, &mut hline);
}

/// `ImageDraw.ellipse(xy, outline=ink, width=w)` → fill=0.
pub fn ellipse_outline_gray(
    img: &mut GrayImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: u8,
    width: i32,
) {
    let mut hline = |a: i32, y: i32, b: i32| hline_gray(img, a, y, b, ink);
    ellipse_driver(x0, y0, x1, y1, EllipseKind::Outline(width), &mut hline);
}

/// `ImageDraw.ellipse(xy, outline=ink, width=w)` pada RGBA.
pub fn ellipse_outline_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    ink: [u8; 4],
    width: i32,
) {
    let mut hline = |a: i32, y: i32, b: i32| hline_rgba(img, a, y, b, ink);
    ellipse_driver(x0, y0, x1, y1, EllipseKind::Outline(width), &mut hline);
}

/// `ImageDraw.arc(xy, start, end, fill=ink, width=w)` →
/// `ImagingDrawArc`: normalisasi sudut; 360° penuh → ellipse outline;
/// start == end → tidak ada.
pub fn arc_gray(
    img: &mut GrayImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    start: f32,
    end: f32,
    ink: u8,
    width: i32,
) {
    let (mut s, mut e) = (start, end);
    normalize_angles(&mut s, &mut e);
    if s + 360.0 == e {
        ellipse_outline_gray(img, x0, y0, x1, y1, ink, width);
    } else if s != e {
        let mut hline = |a: i32, y: i32, b: i32| hline_gray(img, a, y, b, ink);
        arc_driver(x0, y0, x1, y1, s, e, width, &mut hline);
    }
}

/// `ImageDraw.arc` pada RGBA.
pub fn arc_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    start: f32,
    end: f32,
    ink: [u8; 4],
    width: i32,
) {
    let (mut s, mut e) = (start, end);
    normalize_angles(&mut s, &mut e);
    if s + 360.0 == e {
        ellipse_outline_rgba(img, x0, y0, x1, y1, ink, width);
    } else if s != e {
        let mut hline = |a: i32, y: i32, b: i32| hline_rgba(img, a, y, b, ink);
        arc_driver(x0, y0, x1, y1, s, e, width, &mut hline);
    }
}

/// `ImageDraw.pieslice(xy, start, end, fill=ink)` → fill=1,
/// width = x1 + y1 - x0 - y0 (Draw.c `ImagingDrawPieslice`).
pub fn pieslice_fill_gray(
    img: &mut GrayImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    start: f32,
    end: f32,
    ink: u8,
) {
    let (mut s, mut e) = (start, end);
    normalize_angles(&mut s, &mut e);
    if s + 360.0 == e {
        ellipse_fill_gray(img, x0, y0, x1, y1, ink);
    } else if s != e {
        let mut hline = |a: i32, y: i32, b: i32| hline_gray(img, a, y, b, ink);
        ellipse_driver(x0, y0, x1, y1, EllipseKind::Pie(s, e), &mut hline);
    }
}

/// `ImageDraw.pieslice(xy, start, end, fill=ink)` pada RGBA.
pub fn pieslice_fill_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    start: f32,
    end: f32,
    ink: [u8; 4],
) {
    let (mut s, mut e) = (start, end);
    normalize_angles(&mut s, &mut e);
    if s + 360.0 == e {
        ellipse_fill_rgba(img, x0, y0, x1, y1, ink);
    } else if s != e {
        let mut hline = |a: i32, y: i32, b: i32| hline_rgba(img, a, y, b, ink);
        ellipse_driver(x0, y0, x1, y1, EllipseKind::Pie(s, e), &mut hline);
    }
}

/// `ImageDraw.rounded_rectangle(xy, radius, fill=ink)` — jalur fill saja
/// (builder v4 tidak memakai outline); semua sudut (corners default).
/// Logika Python verbatim, termasuk cabang full_x / full_y.
pub fn rounded_rectangle_fill_gray(
    img: &mut GrayImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    fill: u8,
) {
    let mut d = radius * 2;
    let full_x = d >= x1 - x0 - 1;
    if full_x {
        d = x1 - x0;
    }
    let full_y = d >= y1 - y0 - 1;
    if full_y {
        d = y1 - y0;
    }
    if full_x && full_y {
        ellipse_fill_gray(img, x0, y0, x1, y1, fill);
        return;
    }
    if d == 0 {
        rectangle_fill_gray(img, x0, y0, x1, y1, fill);
        return;
    }
    let r = d / 2;
    if full_x {
        pieslice_fill_gray(img, x0, y0, x0 + d, y0 + d, 180.0, 360.0, fill);
        pieslice_fill_gray(img, x0, y1 - d, x0 + d, y1, 0.0, 180.0, fill);
        rectangle_fill_gray(img, x0, y0 + r + 1, x1, y1 - r - 1, fill);
    } else if full_y {
        pieslice_fill_gray(img, x0, y0, x0 + d, y0 + d, 90.0, 270.0, fill);
        pieslice_fill_gray(img, x1 - d, y0, x1, y0 + d, 270.0, 90.0, fill);
        rectangle_fill_gray(img, x0 + r + 1, y0, x1 - r - 1, y1, fill);
    } else {
        pieslice_fill_gray(img, x0, y0, x0 + d, y0 + d, 180.0, 270.0, fill);
        pieslice_fill_gray(img, x1 - d, y0, x1, y0 + d, 270.0, 360.0, fill);
        pieslice_fill_gray(img, x1 - d, y1 - d, x1, y1, 0.0, 90.0, fill);
        pieslice_fill_gray(img, x0, y1 - d, x0 + d, y1, 90.0, 180.0, fill);
        rectangle_fill_gray(img, x0 + r + 1, y0, x1 - r - 1, y1, fill);
        rectangle_fill_gray(img, x0, y0 + r + 1, x0 + r, y1 - r - 1, fill);
        rectangle_fill_gray(img, x1 - r, y0 + r + 1, x1, y1 - r - 1, fill);
    }
}

/// `ImageDraw.rounded_rectangle(xy, radius, fill=ink)` pada RGBA.
pub fn rounded_rectangle_fill_rgba(
    img: &mut RgbaImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    radius: i32,
    fill: [u8; 4],
) {
    let mut d = radius * 2;
    let full_x = d >= x1 - x0 - 1;
    if full_x {
        d = x1 - x0;
    }
    let full_y = d >= y1 - y0 - 1;
    if full_y {
        d = y1 - y0;
    }
    if full_x && full_y {
        ellipse_fill_rgba(img, x0, y0, x1, y1, fill);
        return;
    }
    if d == 0 {
        rectangle_fill_rgba(img, x0, y0, x1, y1, fill);
        return;
    }
    let r = d / 2;
    if full_x {
        pieslice_fill_rgba(img, x0, y0, x0 + d, y0 + d, 180.0, 360.0, fill);
        pieslice_fill_rgba(img, x0, y1 - d, x0 + d, y1, 0.0, 180.0, fill);
        rectangle_fill_rgba(img, x0, y0 + r + 1, x1, y1 - r - 1, fill);
    } else if full_y {
        pieslice_fill_rgba(img, x0, y0, x0 + d, y0 + d, 90.0, 270.0, fill);
        pieslice_fill_rgba(img, x1 - d, y0, x1, y0 + d, 270.0, 90.0, fill);
        rectangle_fill_rgba(img, x0 + r + 1, y0, x1 - r - 1, y1, fill);
    } else {
        pieslice_fill_rgba(img, x0, y0, x0 + d, y0 + d, 180.0, 270.0, fill);
        pieslice_fill_rgba(img, x1 - d, y0, x1, y0 + d, 270.0, 360.0, fill);
        pieslice_fill_rgba(img, x1 - d, y1 - d, x1, y1, 0.0, 90.0, fill);
        pieslice_fill_rgba(img, x0, y1 - d, x0 + d, y1, 90.0, 180.0, fill);
        rectangle_fill_rgba(img, x0 + r + 1, y0, x1 - r - 1, y1, fill);
        rectangle_fill_rgba(img, x0, y0 + r + 1, x0 + r, y1 - r - 1, fill);
        rectangle_fill_rgba(img, x1 - r, y0 + r + 1, x1, y1 - r - 1, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, RgbaImage};

    fn gray_row(img: &GrayImage, y: u32) -> Vec<u32> {
        (0..img.width())
            .filter(|&x| img.get_pixel(x, y)[0] != 0)
            .collect()
    }

    #[test]
    fn hline_rgba_sets_full_ink_including_alpha() {
        // Jalur v4 (draw32, blend=0): SET nilai ink 32-bit penuh.
        // Grid (255,255,255,90) -> piksel (255,255,255,90), BUKAN (90,90,90,0).
        let mut img = RgbaImage::new(10, 10);
        hline_rgba(&mut img, 2, 3, 5, [255, 255, 255, 90]);
        assert_eq!(*img.get_pixel(3, 3), image::Rgba([255, 255, 255, 90]));
        assert_eq!(*img.get_pixel(1, 3), image::Rgba([0, 0, 0, 0]));
        assert_eq!(*img.get_pixel(2, 3), image::Rgba([255, 255, 255, 90]));
        assert_eq!(*img.get_pixel(5, 3), image::Rgba([255, 255, 255, 90]));
        assert_eq!(*img.get_pixel(6, 3), image::Rgba([0, 0, 0, 0]));
    }

    #[test]
    fn hline_rgba_blend_variant_kept_separate() {
        // Jalur blend=1 (draw32rgba) — TIDAK dipakai v4, disimpan terpisah.
        // BLEND(90, 0, 255) = 90; alpha tujuan tetap 0.
        let mut img = RgbaImage::new(10, 10);
        hline_rgba_blend(&mut img, 2, 3, 5, [255, 255, 255, 90]);
        assert_eq!(*img.get_pixel(3, 3), image::Rgba([90, 90, 90, 0]));
        assert_eq!(*img.get_pixel(1, 3), image::Rgba([0, 0, 0, 0]));
    }

    #[test]
    fn wide_line_horizontal_width2_rows() {
        // KOREKSI GRID: garis horizontal y=5 lebar 2 menempati baris 5-6
        // ([coord, coord+1]), BUKAN 4-5.
        let mut img = RgbaImage::new(20, 20);
        wide_line_rgba(&mut img, 2, 5, 8, 5, [255, 255, 255, 255], 2);
        for y in [5u32, 6] {
            for x in 2..=8u32 {
                assert_eq!(img.get_pixel(x, y)[0], 255, "x={x} y={y}");
            }
            assert_eq!(img.get_pixel(1, y)[0], 0);
            assert_eq!(img.get_pixel(9, y)[0], 0);
        }
        assert_eq!(img.get_pixel(5, 4)[0], 0);
        assert_eq!(img.get_pixel(5, 7)[0], 0);
    }

    #[test]
    fn wide_line_vertical_width2_cols() {
        // Garis vertikal x=5 lebar 2 menempati kolom 5-6.
        let mut img = RgbaImage::new(20, 20);
        wide_line_rgba(&mut img, 5, 2, 5, 8, [255, 255, 255, 255], 2);
        for x in [5u32, 6] {
            for y in 2..=8u32 {
                assert_eq!(img.get_pixel(x, y)[0], 255, "x={x} y={y}");
            }
        }
        assert_eq!(img.get_pixel(4, 5)[0], 0);
        assert_eq!(img.get_pixel(7, 5)[0], 0);
    }

    #[test]
    fn rounded_rectangle_probe_pil() {
        // Probe PIL (diukur pre-checkpoint): rounded_rectangle
        // [5,5,54,54] r=10 -> baris 5: x12-47; baris 15: x5-54.
        let mut img = GrayImage::new(60, 60);
        rounded_rectangle_fill_gray(&mut img, 5, 5, 54, 54, 10, 255);
        let row5 = gray_row(&img, 5);
        assert_eq!(row5.first().copied(), Some(12));
        assert_eq!(row5.last().copied(), Some(47));
        let row15 = gray_row(&img, 15);
        assert_eq!(row15.first().copied(), Some(5));
        assert_eq!(row15.last().copied(), Some(54));
        let row54 = gray_row(&img, 54);
        assert_eq!(row54.first().copied(), Some(12));
        assert_eq!(row54.last().copied(), Some(47));
    }

    #[test]
    fn ellipse_fill_probe_pil() {
        // Probe PIL: ellipse [0,0,59,59] fill -> baris 0: 10 px x25-34;
        // baris 29: x0-59 penuh.
        let mut img = GrayImage::new(60, 60);
        ellipse_fill_gray(&mut img, 0, 0, 59, 59, 255);
        let row0 = gray_row(&img, 0);
        assert_eq!(row0.len(), 10);
        assert_eq!(row0.first().copied(), Some(25));
        assert_eq!(row0.last().copied(), Some(34));
        let row29 = gray_row(&img, 29);
        assert_eq!(row29.len(), 60);
        assert_eq!(row29.first().copied(), Some(0));
        assert_eq!(row29.last().copied(), Some(59));
    }

    #[test]
    fn arc_runs_and_stays_in_quadrant() {
        // Arc flip-icon 200-340 pada bbox 110x110: ada piksel, dan pusat
        // bbox tidak ikut terisi (arc = outline, bukan pie).
        let mut img = RgbaImage::new(120, 120);
        arc_rgba(&mut img, 5, 5, 115, 115, 200.0, 340.0, [255, 255, 255, 255], 5);
        let mut count = 0u32;
        for p in img.pixels() {
            if p[0] != 0 {
                count += 1;
            }
        }
        assert!(count > 50, "arc kosong? count={count}");
        assert_eq!(img.get_pixel(60, 60)[0], 0, "pusat harus kosong");
    }

    #[test]
    fn pieslice_quarter_fills_corner() {
        // Pieslice 180-270 (kuadran kiri-atas) pada bbox 40x40.
        // Ground truth PIL: (10,10)=255; (5,5)=0 (di luar elips);
        // (20,20)=0 (pusat, di luar wedge); sudut lain 0.
        let mut img = GrayImage::new(40, 40);
        pieslice_fill_gray(&mut img, 0, 0, 39, 39, 180.0, 270.0, 255);
        assert_ne!(img.get_pixel(10, 10)[0], 0);
        assert_eq!(img.get_pixel(5, 5)[0], 0);
        assert_eq!(img.get_pixel(35, 5)[0], 0);
        assert_eq!(img.get_pixel(5, 35)[0], 0);
        assert_eq!(img.get_pixel(35, 35)[0], 0);
        assert_eq!(img.get_pixel(20, 20)[0], 0);
    }
}

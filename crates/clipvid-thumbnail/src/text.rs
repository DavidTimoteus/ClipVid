//! Port of Pillow 10.2.0 `_imagingft.c` (text layout + render) +
//! `ImageFont.py` (`getmask2`/`getbbox`/`getlength`) + `ImageDraw.py`
//! `text` + `Paste.c` `fill_mask_L` (draw_bitmap ke RGBA).
//!
//! LAYOUT PAKAI HARFBUZZ (raqm-equivalent): Pillow di VM ini memakai
//! raqm (HarfBuzz 8.3.0) — jalur fallback `_imagingft.c` (FT_Get_Kerning
//! dari tabel `kern`) SALAH di sini karena Anton/Noto tidak punya tabel
//! `kern` (kerning hanya di GPOS). Shaping dilakukan rustybuzz 0.20.0
//! (port HarfBuzz murni Rust; TANPA `set_pixels_per_em` — itu justru
//! memperburuk hasil), lalu posisi diskalakan persis rumus HarfBuzz:
//! `mult = round((size*64 << 16) / upem)` (dibulatkan, BUKAN trunc)
//! dan `scaled = (v * mult + 0x8000) >> 16` per glyph (advance +
//! offset). Terverifikasi per-glyph BIT-IDENTIK dengan HarfBuzz 8.3.0
//! sistem (`hb-shape` lewat program C) + PIL untuk 8 string v4:
//! "KARTU TCG GTA 6?!", "GUA ORANG PERTAMA?!", MOTION/KLIP/WINDAH/
//! BASUDARA/"GTA VI" (Noto Bold 36), "GTA VI" (Noto Regular 38).
//! Raster glyph tetap FreeType (mode GRAY, pitch positif) seperti PIL.
//!
//! Hanya jalur yang dipakai builder Kartu v4: mode "L", anchor default
//! "la", stroke_width 0, teks satu baris, font TrueType outline
//! (Anton, NotoSans). Varian MONO/GRAY2/GRAY4 didukung lewat ekspansi
//! bit persis `FT_Bitmap_Convert`; pitch negatif ditolak eksplisit
//! (tidak pernah terjadi pada font outline yang dirender FreeType).
//!
//! Ukuran font: PIL memakai `FT_Request_Size` NOMINAL, width=height=
//! size*64 — sama dengan `FT_Set_Char_Size(0, size*64, 0, 0)` yang
//! dipakai di sini (FreeType mengimplementasikan Set_Char_Size lewat
//! Request_Size NOMINAL).
//!
//! Perilaku yang HARUS sama dengan PIL (dan diuji parity):
//! - layout HarfBuzz: kerning GPOS diterapkan HarfBuzz ke x_advance
//!   glyph pertama pasangan; advance + offset diskalakan rumus di atas;
//! - `PIXEL(x) = (((x+32) & -64) >> 6)` pada nilai 26.6;
//! - `getlength` = jumlah x_advance (26.6) / 64;
//! - `bounding_box`: garis pen (0..advanced) ikut masuk bbox; anchor
//!   "la": x_anchor=0, y_anchor=PIXEL(ascender);
//! - `font_render`: dua pass; pen awal
//!   `x = (-x_min + x_start) * 64` (float→int, trunc), lalu per glyph
//!   `xx = px + bitmap_left`, `yy = -(py + bitmap_top)`; blend mask:
//!   `target = target>0 ? CLIP8(src + MULDIV255(target, 255-src)) : src`;
//! - `ImageDraw.text`: `coord = int(xy)` (trunc), `start = modf(xy)`
//!   (fraksi bertanda), lalu `draw_bitmap(coord + offset, mask, ink)`;
//! - `fill_mask_L` ke RGBA: bila alpha tujuan 0 dan mask != 0 maka
//!   channel_mask = 255 (teks RGB = warna ink penuh, A = coverage),
//!   bila tidak channel_mask = mask; lalu `BLEND(channel_mask, out, ink)`.

use std::path::Path;

use freetype::face::LoadFlag;
use freetype::{Face, Library};
use image::{GrayImage, RgbaImage};

use crate::pil::{blend_u8, clip8, muldiv255};

/// `PIXEL(x)` (_imagingft.c): 26.6 → piksel (bulat ke terdekat,
/// seri .5 ke atas — `((x+32) & -64) >> 6`).
#[inline]
fn pixel(v: i32) -> i32 {
    ((v + 32) & -64) >> 6
}

/// `GlyphInfo` (_imagingft.c `text_layout_fallback`).
/// Semua nilai dalam 26.6 kecuali `index`.
#[derive(Clone, Copy, Debug, Default)]
struct GlyphInfo {
    index: u32,
    x_offset: i32,
    x_advance: i32,
    y_offset: i32,
    y_advance: i32,
}

/// Font FreeType pada satu ukuran (satuan PIL: `ImageFont.truetype(path, size)`).
pub struct Font {
    /// Dideklarasikan dulu supaya di-drop dulu (sebelum `library`).
    face: Face,
    /// Dipegang supaya `FT_Library` hidup selama `face` dipakai.
    _library: Library,
    /// Byte font mentah — sumber Face rustybuzz di `layout()`.
    data: Vec<u8>,
    /// Ukuran nominal (pt) — untuk pesan error saja.
    pub size: u32,
}

impl Font {
    /// Muat font + `FT_Set_Char_Size(0, size*64, 0, 0)` (= Request NOMINAL).
    pub fn new(path: &Path, size: u32) -> Result<Self, String> {
        let data = std::fs::read(path)
            .map_err(|e| format!("baca font {}: {e}", path.display()))?;
        let library = Library::init().map_err(|e| format!("freetype init: {e:?}"))?;
        let face = library
            .new_face(path, 0)
            .map_err(|e| format!("freetype new_face {}: {e:?}", path.display()))?;
        face.set_char_size(0, (size as isize) * 64, 0, 0)
            .map_err(|e| format!("freetype set_char_size {size}: {e:?}"))?;
        Ok(Font {
            face,
            _library: library,
            data,
            size,
        })
    }

    /// Layout HarfBuzz (setara `text_layout_raqm` PIL): shape dengan
    /// rustybuzz (tanpa `set_pixels_per_em` — posisi mentah dalam font
    /// units), lalu skalakan tiap posisi persis rumus HarfBuzz C:
    /// `mult = round((size*64 << 16) / upem)`,
    /// `scaled = (v * mult + 0x8000) >> 16` (26.6).
    /// Pembulatan mult BUKAN trunc (trunc kehilangan 1 unit 26.6 di
    /// "BASUDARA" g2 dan "GTA VI" g0); pembulatan langsung
    /// `round(v * size*64 / upem)` juga salah (gagal di "GTA VI" g0).
    fn layout(&self, text: &str) -> Result<Vec<GlyphInfo>, String> {
        let rb_face = rustybuzz::Face::from_slice(&self.data, 0)
            .ok_or_else(|| "rustybuzz Face::from_slice gagal".to_string())?;
        let upem = rb_face.units_per_em() as i64;
        let x_scale = self.size as i64 * 64;
        // round((x_scale << 16) / upem) — setengah ke atas.
        let mult = ((x_scale << 16) * 2 + upem) / (2 * upem);
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(text);
        buf.set_direction(rustybuzz::Direction::LeftToRight);
        let out = rustybuzz::shape(&rb_face, &[], buf);
        let scale = |v: i32| ((v as i64 * mult + 0x8000) >> 16) as i32;
        Ok(out
            .glyph_infos()
            .iter()
            .zip(out.glyph_positions().iter())
            .map(|(info, pos)| GlyphInfo {
                index: info.glyph_id,
                x_offset: scale(pos.x_offset),
                x_advance: scale(pos.x_advance),
                y_offset: scale(pos.y_offset),
                y_advance: scale(pos.y_advance),
            })
            .collect())
    }

    /// `font_getlength` → `ImageFont.getlength`: jumlah x_advance / 64.
    pub fn getlength(&self, text: &str) -> Result<f64, String> {
        let infos = self.layout(text)?;
        let total: i32 = infos.iter().map(|g| g.x_advance).sum();
        Ok(total as f64 / 64.0)
    }

    /// `bounding_box_and_anchors` (anchor "la", horizontal) → (width,
    /// height, x_offset, y_offset). Teks kosong → semua 0 (blok anchor
    /// C dilewati bila count == 0).
    fn bounding_box(&self, infos: &[GlyphInfo]) -> Result<(i32, i32, i32, i32), String> {
        if infos.is_empty() {
            return Ok((0, 0, 0, 0));
        }
        let mut position: i32 = 0;
        let (mut x_min, mut x_max, mut y_min, mut y_max) = (0i32, 0i32, 0i32, 0i32);
        for info in infos {
            let px = pixel(position + info.x_offset);
            let py = pixel(info.y_offset);
            position += info.x_advance;
            let advanced = pixel(position);
            if advanced > x_max {
                x_max = advanced;
            }
            self.face
                .load_glyph(info.index, LoadFlag::DEFAULT)
                .map_err(|e| format!("bbox load_glyph {}: {e:?}", info.index))?;
            let glyph = self
                .face
                .glyph()
                .get_glyph()
                .map_err(|e| format!("bbox get_glyph: {e:?}"))?;
            let b = glyph.get_cbox(freetype::ffi::FT_GLYPH_BBOX_PIXELS);
            // FT_GLYPH_BBOX_PIXELS: nilai sudah piksel (integer).
            let (mut bx0, mut bx1, mut by0, mut by1) =
                (b.xMin as i32, b.xMax as i32, b.yMin as i32, b.yMax as i32);
            bx1 += px;
            if bx1 > x_max {
                x_max = bx1;
            }
            bx0 += px;
            if bx0 < x_min {
                x_min = bx0;
            }
            by1 += py;
            if by1 > y_max {
                y_max = by1;
            }
            by0 += py;
            if by0 < y_min {
                y_min = by0;
            }
        }
        // Anchor "la": x_anchor = 0, y_anchor = PIXEL(ascender).
        let ascender = self
            .face
            .size_metrics()
            .map(|m| m.ascender)
            .unwrap_or(0);
        let y_anchor = pixel(ascender as i32);
        let width = x_max - x_min;
        let height = y_max - y_min;
        let x_offset = x_min; // -x_anchor + x_min, x_anchor = 0
        let y_offset = y_anchor - y_max; // -(-y_anchor + y_max)
        Ok((width, height, x_offset, y_offset))
    }

    /// `ImageFont.getbbox` (stroke 0): (left, top, right, bottom).
    pub fn getbbox(&self, text: &str) -> Result<(i32, i32, i32, i32), String> {
        let infos = self.layout(text)?;
        let (w, h, ox, oy) = self.bounding_box(&infos)?;
        Ok((ox, oy, ox + w, oy + h))
    }

    /// `font_render` (_imagingft.c, mask "L", stroke 0, anchor "la"):
    /// render teks ke mask 'L' + offset (x_offset, y_offset).
    /// `x_start`/`y_start` = fraksi koordinat awal (modf), float.
    pub fn render_mask(
        &self,
        text: &str,
        x_start: f32,
        y_start: f32,
    ) -> Result<(GrayImage, (i32, i32)), String> {
        let infos = self.layout(text)?;
        let (mut width, mut height, x_offset, y_offset) = self.bounding_box(&infos)?;
        width += x_start.ceil() as i32;
        height += y_start.ceil() as i32;
        let mut mask = GrayImage::new(width.max(0) as u32, height.max(0) as u32);
        if infos.is_empty() || width == 0 || height == 0 {
            return Ok((mask, (x_offset, y_offset)));
        }
        let load_flags = LoadFlag::DEFAULT | LoadFlag::RENDER;

        // Pass 1: x_min / y_max (harus cocok dengan getsize atau terpotong).
        let (mut x, mut y) = (0i32, 0i32);
        let (mut x_min, mut y_max) = (0i32, 0i32);
        for info in &infos {
            let px = pixel(x + info.x_offset);
            let py = pixel(y + info.y_offset);
            self.face
                .load_glyph(info.index, load_flags)
                .map_err(|e| format!("render pass1 load_glyph: {e:?}"))?;
            let slot = self.face.glyph();
            if slot.bitmap_top() + py > y_max {
                y_max = slot.bitmap_top() + py;
            }
            if slot.bitmap_left() + px < x_min {
                x_min = slot.bitmap_left() + px;
            }
            x += info.x_advance;
            y += info.y_advance;
        }

        // Setel pen ke origin teks (float -> int = trunc, seperti C).
        let mut x = (((-x_min) as f32 + x_start) * 64.0) as i32;
        let mut y = (((-y_max) as f32 - y_start) * 64.0) as i32;

        // Pass 2: gambar tiap glyph ke mask.
        for info in &infos {
            let px = pixel(x + info.x_offset);
            let py = pixel(y + info.y_offset);
            self.face
                .load_glyph(info.index, load_flags)
                .map_err(|e| format!("render pass2 load_glyph: {e:?}"))?;
            let slot = self.face.glyph();
            let bitmap = slot.bitmap();
            let xx = px + slot.bitmap_left();
            let yy = -(py + slot.bitmap_top());
            let pitch = bitmap.pitch();
            if pitch < 0 {
                return Err("bitmap pitch negatif tidak didukung".to_string());
            }
            let mode = bitmap
                .pixel_mode()
                .map_err(|e| format!("bitmap pixel_mode: {e:?}"))?;
            let buf = bitmap.buffer();
            let (bw, rows) = (bitmap.width(), bitmap.rows());
            let mut x0 = 0i32;
            let mut x1 = bw;
            if xx < 0 {
                x0 = -xx;
            }
            if xx + x1 > mask.width() as i32 {
                x1 = mask.width() as i32 - xx;
            }
            for row in 0..rows {
                let yy_row = yy + row;
                if yy_row < 0 || yy_row >= mask.height() as i32 {
                    continue;
                }
                let row_base = (row * pitch) as usize;
                for k in x0..x1 {
                    let src = coverage(&mode, buf, row_base, k);
                    if src > 0 {
                        let tx = (xx + k) as u32;
                        let t = mask.get_pixel(tx, yy_row as u32)[0];
                        let nv = if t > 0 {
                            clip8(src as i32 + muldiv255(t as u32, 255 - src) as i32)
                        } else {
                            src as u8
                        };
                        mask.put_pixel(tx, yy_row as u32, image::Luma([nv]));
                    }
                }
            }
            x += info.x_advance;
            y += info.y_advance;
        }
        Ok((mask, (x_offset, y_offset)))
    }
}

/// Nilai coverage (0-255) piksel ke-`k` pada satu baris bitmap FreeType,
/// mengikuti `FT_Bitmap_Convert` untuk mode non-GRAY:
/// MONO: bit MSB-first -> 0/255; GRAY2: 2 bit -> *85; GRAY4: 4 bit -> *17.
/// `row_base` = offset byte awal baris (= row * pitch, pitch >= 0).
fn coverage(
    mode: &freetype::bitmap::PixelMode,
    buf: &[u8],
    row_base: usize,
    k: i32,
) -> u32 {
    use freetype::bitmap::PixelMode::*;
    match mode {
        Gray => buf.get(row_base + k as usize).copied().unwrap_or(0) as u32,
        Mono => {
            let byte = buf.get(row_base + (k as usize) / 8).copied().unwrap_or(0);
            if byte & (0x80 >> ((k as usize) % 8)) != 0 {
                255
            } else {
                0
            }
        }
        Gray2 => {
            let byte = buf.get(row_base + (k as usize) / 4).copied().unwrap_or(0);
            let v = (byte >> (6 - 2 * ((k as usize) % 4))) & 0x03;
            (v as u32) * (255 / 3)
        }
        Gray4 => {
            let byte = buf.get(row_base + (k as usize) / 2).copied().unwrap_or(0);
            let v = (byte >> (4 - 4 * ((k as usize) % 2))) & 0x0F;
            (v as u32) * (255 / 15)
        }
        _ => 0,
    }
}

/// `fill_mask_L` (Paste.c) untuk mask 'L' ke tujuan RGBA, dengan kliping
/// ala `ImagingFill2` (hanya daerah tumpang tindih yang ditulis).
pub fn fill_mask_l_rgba(
    dst: &mut RgbaImage,
    mask: &GrayImage,
    ink: [u8; 4],
    dx: i32,
    dy: i32,
) {
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let (mw, mh) = (mask.width() as i32, mask.height() as i32);
    let (mut sx, mut sy) = (0i32, 0i32);
    let (mut dx, mut dy) = (dx, dy);
    let (mut w, mut h) = (mw, mh);
    if dx < 0 {
        sx = -dx;
        w += dx;
        dx = 0;
    }
    if dy < 0 {
        sy = -dy;
        h += dy;
        dy = 0;
    }
    if dx + w > dw {
        w = dw - dx;
    }
    if dy + h > dh {
        h = dh - dy;
    }
    if w <= 0 || h <= 0 {
        return;
    }
    for yy in 0..h {
        for xx in 0..w {
            let m = mask.get_pixel((sx + xx) as u32, (sy + yy) as u32)[0];
            let out = dst.get_pixel_mut((dx + xx) as u32, (dy + yy) as u32);
            for i in 0..4 {
                let mut channel_mask = m as i32;
                if i != 3 && channel_mask != 0 {
                    // (255 - out[3]) / 255 (pembagian integer C): 0 bila
                    // out[3] >= 1, 1 bila out[3] == 0.
                    channel_mask =
                        255 - (255 - channel_mask) * (1 - (255 - out[3] as i32) / 255);
                }
                out[i] = blend_u8(channel_mask as u8, out[i], ink[i]);
            }
        }
    }
}

/// `ImageDraw.text` (satu baris, fontmode "L", stroke 0, anchor default)
/// pada RGBA: `coord = int(xy)`, `start = modf(xy)`, mask dari
/// `render_mask`, lalu `draw_bitmap(coord + offset, mask, ink)`.
pub fn draw_text_rgba(
    img: &mut RgbaImage,
    font: &Font,
    xy: (f64, f64),
    text: &str,
    ink: [u8; 4],
) -> Result<(), String> {
    let (cx, cy) = (xy.0.trunc() as i32, xy.1.trunc() as i32);
    let (sx, sy) = (xy.0.fract() as f32, xy.1.fract() as f32);
    let (mask, (ox, oy)) = font.render_mask(text, sx, sy)?;
    fill_mask_l_rgba(img, &mask, ink, cx + ox, cy + oy);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn font_path(name: &str) -> PathBuf {
        // Jalur aset dari SPEC §2 (dipakai juga oleh composite).
        match name {
            "anton" => PathBuf::from(
                "/home/hatch/workspace/motion-klip/lucia-puji-baju/out/thumb_work/v2work/Anton-Regular.ttf",
            ),
            "noto-bold" => PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"),
            "noto" => PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
            _ => unreachable!(),
        }
    }

    #[test]
    fn anton_62_tcg_golden_bbox() {
        // Golden eksak dari PIL (bukan pembulatan SPEC §1.3.1):
        // getlength = 429,609375; textbbox = (0, 20, 430, 73).
        let font = Font::new(&font_path("anton"), 62).unwrap();
        let len = font.getlength("KARTU TCG GTA 6?!").unwrap();
        assert!(
            (len - 429.609375).abs() < 1e-9,
            "panjang baris 1: {len} (harap 429,609375)"
        );
        let bb = font.getbbox("KARTU TCG GTA 6?!").unwrap();
        assert_eq!(bb, (0, 20, 430, 73), "bbox baris 1: {bb:?}");
    }

    #[test]
    fn noto_bold_36_basudara_length() {
        // Lebar eksak PIL: BASUDARA = 195,46875 (SPEC menulis 195,5).
        let font = Font::new(&font_path("noto-bold"), 36).unwrap();
        let len = font.getlength("BASUDARA").unwrap();
        assert!(
            (len - 195.46875).abs() < 1e-9,
            "panjang BASUDARA: {len} (harap 195,46875)"
        );
    }

    #[test]
    fn noto_regular_38_gta_vi_length() {
        // Lebar eksak PIL: "GTA VI" Noto Regular 38 = 115,96875 (SPEC 116,0).
        let font = Font::new(&font_path("noto"), 38).unwrap();
        let len = font.getlength("GTA VI").unwrap();
        assert!(
            (len - 115.96875).abs() < 1e-9,
            "panjang GTA VI: {len} (harap 115,96875)"
        );
    }

    #[test]
    fn all_golden_lengths() {
        // Semua string v4 — nilai eksak PIL (getlength, px).
        // Anton 62: baris kartu 1+2; Noto Bold 36: 5 label strip;
        // Noto Regular 38: row "GTA VI" di bawah kartu.
        let anton = Font::new(&font_path("anton"), 62).unwrap();
        assert_eq!(anton.getlength("GUA ORANG PERTAMA?!").unwrap(), 528.5625);
        let bold = Font::new(&font_path("noto-bold"), 36).unwrap();
        assert_eq!(bold.getlength("MOTION").unwrap(), 154.296875);
        assert_eq!(bold.getlength("KLIP").unwrap(), 80.859375);
        assert_eq!(bold.getlength("WINDAH").unwrap(), 156.390625);
        assert_eq!(bold.getlength("GTA VI").unwrap(), 116.0);
    }

    #[test]
    fn render_mask_matches_pil() {
        // Parity mask 'L' getmask2 PIL vs render_mask Rust (0 px beda).
        // Fixture dibuat scripts di tests/data/text/ (lihat fixtures.json).
        let cases = [
            ("anton", 62u32, "KARTU TCG GTA 6?!", "mask_anton62_kartu.png", (0i32, 20i32)),
            ("anton", 62, "GUA ORANG PERTAMA?!", "mask_anton62_gua.png", (0, 20)),
            ("noto-bold", 36, "BASUDARA", "mask_notobold36_basudara.png", (0, 13)),
            ("noto", 38, "GTA VI", "mask_notoreg38_gtavi.png", (0, 14)),
        ];
        for (font_name, size, text, file, want_off) in cases {
            let font = Font::new(&font_path(font_name), size).unwrap();
            let (mask, off) = font.render_mask(text, 0.0, 0.0).unwrap();
            assert_eq!(off, want_off, "offset {text:?}");
            let want = image::open(format!("tests/data/text/{file}"))
                .unwrap()
                .to_luma8();
            assert_eq!(
                mask.dimensions(),
                want.dimensions(),
                "ukuran mask {text:?}"
            );
            let mut diff = 0u64;
            for (a, b) in mask.pixels().zip(want.pixels()) {
                if a[0] != b[0] {
                    diff += 1;
                }
            }
            assert_eq!(diff, 0, "piksel mask berbeda {text:?}: {diff}");
        }
    }

    #[test]
    fn draw_text_rgba_matches_pil() {
        // Parity ImageDraw.text PIL (RGBA, ink hitam opaque) vs
        // draw_text_rgba — 0 px beda (menguji fill_mask_L juga).
        let font = Font::new(&font_path("anton"), 62).unwrap();
        let mut img = RgbaImage::new(500, 120);
        draw_text_rgba(&mut img, &font, (35.0, 17.0), "KARTU TCG GTA 6?!", [10, 10, 10, 255])
            .unwrap();
        let want = image::open("tests/data/text/canvas_anton62_kartu.png")
            .unwrap()
            .to_rgba8();
        assert_eq!(img.dimensions(), want.dimensions());
        let mut diff = 0u64;
        for (a, b) in img.pixels().zip(want.pixels()) {
            if a.0 != b.0 {
                diff += 1;
            }
        }
        assert_eq!(diff, 0, "piksel canvas berbeda: {diff}");
    }

    #[test]
    fn empty_text_bbox_zero() {
        let font = Font::new(&font_path("anton"), 62).unwrap();
        assert_eq!(font.getbbox("").unwrap(), (0, 0, 0, 0));
        assert_eq!(font.getlength("").unwrap(), 0.0);
        let (mask, off) = font.render_mask("", 0.0, 0.0).unwrap();
        assert_eq!(mask.dimensions(), (0, 0));
        assert_eq!(off, (0, 0));
    }
}

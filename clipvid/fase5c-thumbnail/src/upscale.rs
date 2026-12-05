//! Fase 5c Tahap 2 — port modul upscale Real-ESRGAN x2plus ke Rust native.
//!
//! Replikasi PERSIS `RealESRGANer` dari
//! `upscaler-venv/lib/python3.12/site-packages/realesrgan/utils.py`
//! (realesrgan 0.3.0, yang dipakai semua skrip kerja `upscaler-venv/work/`).
//! Setiap keputusan di bawah mengutip file:baris sumber itu. Bila sumber
//! tidak menyebut sesuatu, modul ini TIDAK menebaknya — lihat "Batasan".
//!
//! # Keputusan replikasi (sumber: `realesrgan/utils.py`)
//!
//! 1. **Preprocessing — `enhance` L194–216 + `pre_process` L88–111.**
//!    Input Python adalah BGR uint8 (skrip kerja membaliknya dari RGB:
//!    `upscale_cilukba.py:49 bgr = rgb[:, :, [2, 1, 0]]`), lalu
//!    `enhance` L216 `cv2.COLOR_BGR2RGB` membalikkannya lagi — jadi tensor
//!    model = RGB asli. Rust menerima `RgbImage` (RGB, cara `image` crate
//!    memuat PNG) dan TIDAK men-swap kanal: hasilnya tensor yang sama.
//!    `enhance` L197–203: `astype(np.float32)`, `max_range = 65535` bila
//!    `np.max(img) > 256` else `255`, lalu `img / max_range`. Untuk input
//!    u8, max ≤ 255 sehingga **selalu /255**; cabang 16-bit tidak mungkin
//!    tercapai dari u8 (findings-b §8 butir 8) dan tidak diimplementasi
//!    (CLI hanya menerima gambar 8-bit via `image` crate).
//!    `pre_process` L91: transpose HWC → CHW fp32, batch dim 1.
//!    `pre_pad`: skrip kerja memakai `pre_pad=0` (mis.
//!    `upscale_cilukba.py:48`), jadi L96–98 tidak berjalan — modul ini
//!    mengunci `PRE_PAD = 0` dan TIDAK mengimplementasi reflect pre-pad.
//!    `mod_scale`: L100–103 `scale == 2 → 2`, `scale == 1 → 4`, dan
//!    **untuk `scale == 4 mod_scale tetap `None`** (tidak ada cabang) —
//!    jadi x4plus TIDAK mendapat mod-pad. Perilaku aneh ini direplikasi
//!    apa adanya di `mod_pad()` (lihat tes `mod_pad_scale4_has_no_pad`).
//!    Mod-pad L104–111: `F.pad(..., 'reflect')` hanya ke kanan + bawah
//!    (`(0, mod_pad_w, 0, mod_pad_h)`), sebesar
//!    `(mod_scale - dim % mod_scale)` bila `dim % mod_scale != 0`.
//!
//! 2. **Tiling — `tile_process` L117–180 (skrip kerja: `tile=200`,
//!    `tile_pad=10`).** Grid `tiles_x = ceil(W / tile)`,
//!    `tiles_y = ceil(H / tile)` (L130–131); tiap tile dipotong dengan
//!    pad 10 yang **dijepit ke tepi** (`max(start-pad, 0)` /
//!    `min(end+pad, dim)`, L147–151); hasil tile dipotong kembali ke area
//!    tanpa-pad (L169–175) dan **DITEMPEL LANGSUNG** (assignment,
//!    L178–180) — **TANPA seam-blend / feather**. Port yang mem-blend
//!    akan DIVERGEN dari baseline Python (findings-b §8 butir 4).
//!    Tiling berjalan pada gambar yang SUDAH pre-pad + mod-pad
//!    (`self.img` setelah `pre_process`), jadi `tile_grid()` menerima
//!    dimensi PADDED.
//!
//! 3. **Postprocessing — `post_process` L182–191 + `enhance` L225–226,
//!    L252–254.** Buang `mod_pad * scale` (kanan/bawah) lalu
//!    `pre_pad * scale` (nol di sini). `clamp_(0, 1)` (L225), lalu
//!    `output_img[[2, 1, 0]]` (L226) menukar kanal RGB → BGR untuk array
//!    numpy yang dikembalikan — TAPI skrip kerja langsung membalikkannya
//!    lagi (`upscale_cilukba.py:52 rgb2 = out_bgr[:, :, [2, 1, 0]]`),
//!    jadi RGB akhir = urutan kanal model. Rust mengembalikan `RgbImage`
//!    dengan kanal model apa adanya: replikasi bersih, tanpa swap ganda.
//!    Konversi u8 L254: `(output_img * 255.0).round().astype(np.uint8)` —
//!    **`.round()` numpy = round-half-to-EVEN (banker), BUKAN
//!    round-half-away dan BUKAN truncasi** (berbeda dari cutout Tahap 1
//!    yang memakai truncasi!). `postprocess()` memakai
//!    `round_half_even()` f32 agar bit-tepat pada nilai .5.
//!    `outscale != scale` (L256–260, resize `INTER_LANCZOS4`) TIDAK
//!    terjadi di skrip kerja (`outscale=2=scale`) dan TIDAK
//!    diimplementasi — CLI menolak `scale` selain 2 untuk saat ini
//!    (model x2plus); x4plus butuh `scale=4` + verifikasi terpisah.
//!
//! # Yang TIDAK direplikasi di modul ini (di luar `RealESRGANer`)
//!
//! - Jalur RGBA `enhance` L204–213 / L230–249: skrip kerja TIDAK
//!   memakainya — mereka menjalankan `enhance(bgr)` pada RGB saja lalu
//!   meng-upscale alpha sendiri dengan **PIL LANCZOS 2×**
//!   (`upscale_cilukba.py:55-56`). Alpha BUKAN tanggung jawab modul ini;
//!   pemanggil (atau modul compositing Tahap 2 lanjutan) yang menangani.
//! - Jalur gray `L` (L204–206, L227–228): `image::open(...).to_rgb8()`
//!   sudah mereplikasi `GRAY2RGB` (kanal digandakan 3×) sebelum masuk.
//! - `half=True` (fp16): semua skrip kerja `half=False`; modul ini fp32.
//!
//! # Batasan `ort` 1.16.3
//! Sama seperti `CutoutSession`: hanya SATU `Environment` per proses.
//! `UpscaleSession::new` hanya boleh dipanggil sekali per proses.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbImage;
use ndarray::{Array, CowArray};
use ort::{Environment, GraphOptimizationLevel, LoggingLevel, Session, SessionBuilder, Value};

/// Skala model RealESRGAN_x2plus (satu-satunya yang didukung CLI saat ini).
pub const SCALE: u32 = 2;

/// `pre_pad` yang dipakai SEMUA skrip kerja (`upscale_*.py`: `pre_pad=0`).
/// `pre_process` L96–98 tidak berjalan bila 0 — dikunci, bukan parameter.
pub const PRE_PAD: u32 = 0;

/// Default tiling skrip kerja (`upscale_*.py`: `tile=200, tile_pad=10`).
pub const DEFAULT_TILE: u32 = 200;
pub const DEFAULT_TILE_PAD: u32 = 10;

/// Nama input graf bila metadata sesi tidak menyebutkannya.
/// (Nama input ONNX hasil export belum diketahui — akan diisi dari
/// metadata saat file ONNX ada; fallback ini hanya penjaga.)
pub const FALLBACK_INPUT_NAME: &str = "input";

/// Waktu tiap tahap pipeline (diukur per panggilan `upscale`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Timings {
    /// Preprocess (tensor + mod-pad reflect).
    pub preprocess: Duration,
    /// Semua `session.run` tile (terakumulasi).
    pub inference: Duration,
    /// Perakitan tile + crop + postprocess u8.
    pub postprocess: Duration,
}

/// Hasil satu pemanggilan upscale.
#[derive(Debug)]
pub struct UpscaleResult {
    /// Gambar RGB ukuran `input * scale` (2× untuk x2plus).
    pub image: RgbImage,
    pub timings: Timings,
}

/// Satu tile dari grid `tile_process` (`utils.py` L130–180).
///
/// Semua koordinat dalam piksel gambar PADDED (setelah mod-pad);
/// koordinat output sudah dikali `scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// Indeks grid (kolom, baris).
    pub gx: u32,
    pub gy: u32,
    /// Area input TANPA pad (L140–143): `[in_x0, in_x1) × [in_y0, in_y1)`.
    pub in_x0: u32,
    pub in_y0: u32,
    pub in_x1: u32,
    pub in_y1: u32,
    /// Area input DENGAN pad, dijepit ke tepi (L147–151).
    pub pad_x0: u32,
    pub pad_y0: u32,
    pub pad_x1: u32,
    pub pad_y1: u32,
    /// Area tujuan di output penuh (L165–168): `[out_x0, out_x1) × ...`.
    pub out_x0: u32,
    pub out_y0: u32,
    pub out_x1: u32,
    pub out_y1: u32,
    /// Offset area tanpa-pad DI DALAM output tile (L171–175).
    pub crop_x0: u32,
    pub crop_y0: u32,
}

impl Tile {
    /// Lebar/tinggi tile ber-pad (ukuran tensor input tile).
    pub fn padded_width(&self) -> u32 {
        self.pad_x1 - self.pad_x0
    }
    pub fn padded_height(&self) -> u32 {
        self.pad_y1 - self.pad_y0
    }
    /// Lebar/tinggi area tanpa-pad (ukuran area yang ditempel).
    pub fn width(&self) -> u32 {
        self.in_x1 - self.in_x0
    }
    pub fn height(&self) -> u32 {
        self.in_y1 - self.in_y0
    }
}

/// Preprocessing (`enhance` L197–203 + L216 + `pre_process` L91).
///
/// Input: RGB u8 HWC (cara `image` crate memuat gambar). Output: flat
/// `[3, H, W]` NCHW fp32, kanal R,G,B, nilai `u8 / 255.0`.
/// Urutan kanal: lihat header modul butir 1 — BGR→RGB Python (L216)
/// membatalkan swap BGR skrip kerja, jadi RGB langsung = tensor model.
pub fn preprocess(rgb: &RgbImage) -> Vec<f32> {
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    let raw = rgb.as_raw();
    let mut out = vec![0f32; 3 * w * h];
    for (i, &px) in raw.iter().enumerate() {
        // HWC interleaved: piksel i -> kanal c = i % 3, posisi p = i / 3.
        let c = i % 3;
        let p = i / 3;
        out[c * w * h + p] = (px as f32) / 255.0;
    }
    out
}

/// Mod-pad (`pre_process` L100–111): `(mod_pad_w, mod_pad_h)`.
///
/// `scale == 2 → mod_scale = 2`; `scale == 1 → mod_scale = 4`;
/// **`scale == 4 → mod_scale None → pad (0, 0)`** (L100–103 tidak punya
/// cabang scale 4 — perilaku asli direplikasi, bukan "diperbaiki").
/// Pad = `mod_scale - dim % mod_scale` bila bersisa, else 0.
pub fn mod_pad(width: u32, height: u32, scale: u32) -> (u32, u32) {
    let mod_scale = match scale {
        2 => 2,
        1 => 4,
        _ => return (0, 0),
    };
    let pw = if width % mod_scale == 0 {
        0
    } else {
        mod_scale - width % mod_scale
    };
    let ph = if height % mod_scale == 0 {
        0
    } else {
        mod_scale - height % mod_scale
    };
    (pw, ph)
}

/// Indeks cermin untuk `F.pad(..., 'reflect')` (L98/L111): pantulan
/// TANPA mengulang nilai tepi — posisi `len` memetakan ke `len - 2`.
/// `len <= 1`: tidak ada yang bisa dipantulkan, kembalikan 0 (kasus ini
/// tidak terjadi untuk gambar nyata; torch akan error bila pad ≥ dim).
fn reflect_index(i: u32, len: u32) -> u32 {
    if i < len || len <= 1 {
        return i.min(len.saturating_sub(1));
    }
    let period = 2 * (len - 1);
    let mut j = i % period;
    if j >= len {
        j = period - j;
    }
    j
}

/// Reflect-pad kanan + bawah (`F.pad((0, pad_w, 0, pad_h), 'reflect')`,
/// L111) pada tensor CHW flat `[3, H, W]` → `[3, H+pad_h, W+pad_w]`.
pub fn reflect_pad_right_bottom(
    chw: &[f32],
    width: u32,
    height: u32,
    pad_w: u32,
    pad_h: u32,
) -> Vec<f32> {
    debug_assert_eq!(chw.len(), (3 * width * height) as usize);
    let (w, h) = (width as usize, height as usize);
    let (pw, ph) = (pad_w as usize, pad_h as usize);
    let (ow, oh) = (w + pw, h + ph);
    let mut out = vec![0f32; 3 * ow * oh];
    for c in 0..3 {
        for y in 0..oh {
            let sy = reflect_index(y as u32, height) as usize;
            for x in 0..ow {
                let sx = reflect_index(x as u32, width) as usize;
                out[c * ow * oh + y * ow + x] = chw[c * w * h + sy * w + sx];
            }
        }
    }
    out
}

/// Grid tiling (`tile_process` L130–131 + L137–151 + L165–175).
///
/// `width`/`height` = dimensi PADDED (setelah mod-pad). `tile` = ukuran
/// tile (`tile_size`), `tile_pad` = pad tiap tile. `scale` = faktor
/// upscale (2 untuk x2plus). Urutan: baris-demi-baris (y luar, x dalam),
/// sama seperti loop L134–135. `tile` HARUS > 0 (tile=0 berarti
/// `process()` tanpa tiling, L220–223 — bukan grid).
pub fn tile_grid(
    width: u32,
    height: u32,
    tile: u32,
    tile_pad: u32,
    scale: u32,
) -> Vec<Tile> {
    assert!(tile > 0, "tile_grid: tile must be > 0 (tile=0 means no tiling)");
    let tiles_x = width.div_ceil(tile);
    let tiles_y = height.div_ceil(tile);
    let mut tiles = Vec::with_capacity((tiles_x * tiles_y) as usize);
    for gy in 0..tiles_y {
        for gx in 0..tiles_x {
            let ofs_x = gx * tile;
            let ofs_y = gy * tile;
            let in_x0 = ofs_x;
            let in_x1 = (ofs_x + tile).min(width);
            let in_y0 = ofs_y;
            let in_y1 = (ofs_y + tile).min(height);
            let pad_x0 = in_x0.saturating_sub(tile_pad);
            let pad_x1 = (in_x1 + tile_pad).min(width);
            let pad_y0 = in_y0.saturating_sub(tile_pad);
            let pad_y1 = (in_y1 + tile_pad).min(height);
            tiles.push(Tile {
                gx,
                gy,
                in_x0,
                in_y0,
                in_x1,
                in_y1,
                pad_x0,
                pad_y0,
                pad_x1,
                pad_y1,
                out_x0: in_x0 * scale,
                out_y0: in_y0 * scale,
                out_x1: in_x1 * scale,
                out_y1: in_y1 * scale,
                crop_x0: (in_x0 - pad_x0) * scale,
                crop_y0: (in_y0 - pad_y0) * scale,
            });
        }
    }
    tiles
}

/// Round-half-to-even (banker) pada f32 — pasangan `ndarray.round()`
/// numpy di `enhance` L254. Berbeda dari `f32::round()` (half-away):
/// 0.5 → 0, 1.5 → 2, 2.5 → 2, 3.5 → 4.
pub fn round_half_even(v: f32) -> f32 {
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

/// Postprocessing (`enhance` L225 + L254, tanpa swap kanal — lihat header).
///
/// Input: output model CHW fp32 `[3, H, W]` SUDAH di-crop ke ukuran
/// final (mod-pad dibuang pemanggil). Per piksel/kanal:
/// `clamp(0, 1) → * 255.0 → round-half-even → u8`.
/// Nilai .5 yang tepat diuji di unit test (jebakan: truncasi atau
/// half-away akan memberi angka berbeda).
pub fn postprocess(raw: &[f32], width: u32, height: u32) -> RgbImage {
    debug_assert_eq!(raw.len(), (3 * width * height) as usize);
    let (w, h) = (width as usize, height as usize);
    let mut buf = vec![0u8; 3 * w * h];
    for c in 0..3 {
        for p in 0..(w * h) {
            let v = raw[c * w * h + p].clamp(0.0, 1.0) * 255.0;
            buf[p * 3 + c] = round_half_even(v) as u8;
        }
    }
    RgbImage::from_raw(width, height, buf).expect("postprocess: buffer size")
}

/// Tempel satu tile output ke buffer output penuh — assignment LANGSUNG
/// (`tile_process` L178–180), TANPA blend.
///
/// `output`: buffer CHW `[3, out_h, out_w]` (nol di awal, L129
/// `new_zeros`); `tile_out`: output model tile ber-pad `[3, th*scale,
/// tw*scale]`; `tile`: koordinat dari `tile_grid()`.
pub fn paste_tile(
    output: &mut [f32],
    out_w: u32,
    out_h: u32,
    tile: &Tile,
    tile_out: &[f32],
    scale: u32,
) {
    let (ow, oh) = (out_w as usize, out_h as usize);
    let tw = tile.padded_width() as usize * scale as usize;
    let th = tile.padded_height() as usize * scale as usize;
    debug_assert_eq!(tile_out.len(), 3 * tw * th);
    let (cw, ch) = (
        tile.width() as usize * scale as usize,
        tile.height() as usize * scale as usize,
    );
    let (cx0, cy0) = (tile.crop_x0 as usize, tile.crop_y0 as usize);
    let (ox0, oy0) = (tile.out_x0 as usize, tile.out_y0 as usize);
    for c in 0..3 {
        for y in 0..ch {
            for x in 0..cw {
                output[c * ow * oh + (oy0 + y) * ow + (ox0 + x)] =
                    tile_out[c * tw * th + (cy0 + y) * tw + (cx0 + x)];
            }
        }
    }
}

/// Potong buffer output CHW `[3, H, W]` ke `[3, h, w]` (buang kanan +
/// bawah) — pasangan `post_process` L184–190: buang `mod_pad * scale`
/// lalu `pre_pad * scale` (nol). `w`/`h` = ukuran final.
pub fn crop_chw(raw: &[f32], width: u32, height: u32, w: u32, h: u32) -> Vec<f32> {
    debug_assert!(w <= width && h <= height);
    let (iw, ih) = (width as usize, height as usize);
    let (ow, oh) = (w as usize, h as usize);
    let mut out = vec![0f32; 3 * ow * oh];
    for c in 0..3 {
        for y in 0..oh {
            for x in 0..ow {
                out[c * ow * oh + y * ow + x] = raw[c * iw * ih + y * iw + x];
            }
        }
    }
    out
}

/// Sesi upscale Real-ESRGAN: satu `ort::Session` + `Environment`
/// (sekali per proses — batasan singleton `ort` 1.16.3, sama seperti
/// `CutoutSession`).
pub struct UpscaleSession {
    session: Session,
    /// Dipegang supaya `Environment` hidup selama sesi dipakai.
    _env: Arc<Environment>,
    /// Nama input graf (dari metadata sesi).
    pub input_name: String,
    /// Faktor upscale model (2 untuk x2plus).
    pub scale: u32,
    /// Ukuran tile; 0 = tanpa tiling (`process()`, L220–223).
    pub tile: u32,
    /// Pad tiap tile (10 di skrip kerja).
    pub tile_pad: u32,
    /// Waktu memuat model.
    pub load_time: Duration,
}

impl UpscaleSession {
    /// Muat model ONNX Real-ESRGAN dari `model_path`.
    ///
    /// `intra_threads`: dikunci 2 di gerbang parity (sama seperti
    /// `torch.set_num_threads(2)` di skrip kerja; thread memengaruhi
    /// urutan reduksi floating-point — findings-b §8 butir 11).
    /// Optimasi graf Level1, sama seperti `CutoutSession`.
    pub fn new(
        model_path: &Path,
        scale: u32,
        tile: u32,
        tile_pad: u32,
        intra_threads: i16,
    ) -> Result<Self, String> {
        let t0 = Instant::now();
        let env = Environment::builder()
            .with_name("clipvid-upscale")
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
            scale,
            tile,
            tile_pad,
            load_time: t0.elapsed(),
        })
    }

    /// Jalankan SATU tile (atau gambar penuh bila `tile == 0`) lewat model.
    ///
    /// Input/output: CHW fp32 `[3, H, W]` ↔ `[3, H*scale, W*scale]`.
    fn run_tile(&self, input: &[f32], width: u32, height: u32) -> Result<Vec<f32>, String> {
        let array = CowArray::from(
            Array::from_shape_vec((1, 3, height as usize, width as usize), input.to_vec())
                .map_err(|e| format!("input shape: {e}"))?
                .into_dyn(),
        );
        let value = Value::from_array(self.session.allocator(), &array)
            .map_err(|e| format!("ort input tensor: {e:?}"))?;
        let outputs = self
            .session
            .run(vec![value])
            .map_err(|e| format!("ort run: {e:?}"))?;
        let out0 = outputs.into_iter().next().ok_or("ort run: no outputs")?;
        let tensor = out0
            .try_extract::<f32>()
            .map_err(|e| format!("ort extract output 0: {e:?}"))?;
        let view = tensor.view();
        let view = &*view;
        let expect = [1, 3, (height * self.scale) as usize, (width * self.scale) as usize];
        if view.shape() != expect {
            return Err(format!(
                "output 0 shape unexpected: {:?}, expected {expect:?}",
                view.shape()
            ));
        }
        let slice = view.as_slice().ok_or("output 0 not contiguous")?;
        Ok(slice.to_vec())
    }

    /// Upscale satu gambar RGB → RGB ukuran `scale`×.
    ///
    /// Alur persis `enhance` (tanpa cabang RGBA/gray/outscale):
    /// preprocess → mod-pad reflect → tile (atau penuh) → rakit
    /// hard-cut → crop mod-pad → postprocess (clamp + round-half-even).
    pub fn upscale(&self, img: &RgbImage) -> Result<UpscaleResult, String> {
        let (w, h) = (img.width(), img.height());
        if w == 0 || h == 0 {
            return Err("upscale: empty image".to_string());
        }

        let t0 = Instant::now();
        let input = preprocess(img);
        let (mod_pw, mod_ph) = mod_pad(w, h, self.scale);
        let padded = reflect_pad_right_bottom(&input, w, h, mod_pw, mod_ph);
        let (pw, ph) = (w + mod_pw, h + mod_ph);
        let preprocess_d = t0.elapsed();

        let t0 = Instant::now();
        let mut inference_d = Duration::ZERO;
        // Buffer output penuh (nol — `new_zeros`, L129), ukuran padded × scale.
        let (ow, oh) = (pw * self.scale, ph * self.scale);
        let mut output = vec![0f32; (3 * ow * oh) as usize];
        if self.tile == 0 {
            let t = Instant::now();
            let tile_out = self.run_tile(&padded, pw, ph)?;
            inference_d += t.elapsed();
            output.copy_from_slice(&tile_out);
        } else {
            let grid = tile_grid(pw, ph, self.tile, self.tile_pad, self.scale);
            for tile in &grid {
                // Potong tile ber-pad dari tensor padded (L154).
                let tw = tile.padded_width() as usize;
                let th = tile.padded_height() as usize;
                let mut tile_in = vec![0f32; 3 * tw * th];
                for c in 0..3 {
                    for y in 0..th {
                        for x in 0..tw {
                            tile_in[c * tw * th + y * tw + x] = padded[c * (pw as usize)
                                * (ph as usize)
                                + (tile.pad_y0 as usize + y) * (pw as usize)
                                + (tile.pad_x0 as usize + x)];
                        }
                    }
                }
                let t = Instant::now();
                let tile_out = self.run_tile(
                    &tile_in,
                    tile.padded_width(),
                    tile.padded_height(),
                )?;
                inference_d += t.elapsed();
                paste_tile(&mut output, ow, oh, tile, &tile_out, self.scale);
            }
        }
        let _ = t0; // inference diukur per-tile di atas (akumulasi).

        let t0 = Instant::now();
        // Crop mod-pad × scale (L184–186); pre-pad 0 → crop kedua no-op.
        let cropped = crop_chw(&output, ow, oh, w * self.scale, h * self.scale);
        let image = postprocess(&cropped, w * self.scale, h * self.scale);
        let postprocess_d = t0.elapsed();

        Ok(UpscaleResult {
            image,
            timings: Timings {
                preprocess: preprocess_d,
                inference: inference_d,
                postprocess: postprocess_d,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn preprocess_rgb_divides_by_255_and_transposes_to_chw() {
        // Gambar 2×1: piksel (0,0)=(255,0,128), (1,0)=(0,255,64).
        // enhance L197-203: /255; L216 net RGB (lihat header); L91 HWC->CHW.
        let mut img = RgbImage::new(2, 1);
        img.put_pixel(0, 0, Rgb([255, 0, 128]));
        img.put_pixel(1, 0, Rgb([0, 255, 64]));
        let out = preprocess(&img);
        assert_eq!(out.len(), 3 * 2 * 1);
        // Kanal R (c=0): [1.0, 0.0]; G: [0.0, 1.0]; B: [128/255, 64/255].
        assert_eq!(out[0], 1.0);
        assert_eq!(out[1], 0.0);
        assert_eq!(out[2], 0.0);
        assert_eq!(out[3], 1.0);
        assert!((out[4] - 128.0 / 255.0).abs() < 1e-7);
        assert!((out[5] - 64.0 / 255.0).abs() < 1e-7);
    }

    #[test]
    fn round_half_even_matches_numpy_round() {
        // numpy .round() (L254): banker — 0.5->0, 1.5->2, 2.5->2, 3.5->4.
        assert_eq!(round_half_even(0.5), 0.0);
        assert_eq!(round_half_even(1.5), 2.0);
        assert_eq!(round_half_even(2.5), 2.0);
        assert_eq!(round_half_even(3.5), 4.0);
        assert_eq!(round_half_even(254.5), 254.0);
        assert_eq!(round_half_even(0.4), 0.0);
        assert_eq!(round_half_even(0.6), 1.0);
        // f32::round() akan GAGAL di sini (0.5->1, 2.5->3) — itu jebakannya.
        assert_ne!(0.5f32.round(), round_half_even(0.5));
        assert_ne!(2.5f32.round(), round_half_even(2.5));
    }

    #[test]
    fn postprocess_clamps_and_rounds_half_even_not_truncates() {
        // CHW 1×1: R=1.5/255 (->1.5->2), G=0.5/255 (->0.5->0), B=2.5/255 (->2).
        // Truncasi akan memberi (1,0,2); round-half-even memberi (2,0,2).
        let raw = [1.5f32 / 255.0, 0.5f32 / 255.0, 2.5f32 / 255.0];
        let img = postprocess(&raw, 1, 1);
        assert_eq!(img.get_pixel(0, 0).0, [2, 0, 2]);
        // Clamp: -0.1 -> 0, 1.2 -> 255 (clamp_ L225 sebelum *255).
        let raw = [-0.1f32, 1.2f32, 0.0f32];
        let img = postprocess(&raw, 1, 1);
        assert_eq!(img.get_pixel(0, 0).0, [0, 255, 0]);
        // 84.6 -> 85 (round, bukan trunc 84 seperti cutout Tahap 1).
        let raw = [84.6f32 / 255.0, 0.0, 0.0];
        let img = postprocess(&raw, 1, 1);
        assert_eq!(img.get_pixel(0, 0).0[0], 85);
    }

    #[test]
    fn postprocess_keeps_model_channel_order_rgb() {
        // Model CHW: R=1.0, G=0.0, B=0.5 -> piksel RGB (255,0,128).
        // Swap ganda Python (L226 lalu skrip kerja) membatalkan diri —
        // Rust TIDAK men-swap (lihat header modul).
        let raw = [1.0f32, 0.0f32, 0.5f32];
        let img = postprocess(&raw, 1, 1);
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 128]);
    }

    #[test]
    fn mod_pad_scale2_pads_odd_dims_by_one() {
        // pre_process L104-111: mod_scale=2 (scale=2).
        assert_eq!(mod_pad(280, 260, 2), (0, 0));
        assert_eq!(mod_pad(281, 261, 2), (1, 1));
        assert_eq!(mod_pad(281, 260, 2), (1, 0));
        assert_eq!(mod_pad(1, 1, 2), (1, 1));
    }

    #[test]
    fn mod_pad_scale4_has_no_pad() {
        // L100-103: scale==4 TIDAK punya cabang -> mod_scale None -> (0,0),
        // bahkan untuk dimensi ganjil. Direplikasi apa adanya.
        assert_eq!(mod_pad(281, 261, 4), (0, 0));
        assert_eq!(mod_pad(280, 260, 1), (0, 0)); // scale 1 -> mod 4, genap
        assert_eq!(mod_pad(281, 261, 1), (3, 3));
    }

    #[test]
    fn reflect_pad_mirrors_without_repeating_edge() {
        // 1 piksel pad kanan+bawah pada 3×2: kolom terakhir = kolom ke-2
        // (indeks 1), baris terakhir = baris ke-1 — BUKAN pengulangan tepi.
        let chw: Vec<f32> = vec![
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, // R
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // G
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // B
        ];
        let out = reflect_pad_right_bottom(&chw, 3, 2, 1, 1);
        assert_eq!(out.len(), 3 * 4 * 3);
        // Kanal R, ukuran 4×3: baris 0: [1,2,3,2]; baris 2: [4,5,6,5].
        let r = &out[0..12];
        assert_eq!(r, &[1.0, 2.0, 3.0, 2.0, 4.0, 5.0, 6.0, 5.0, 1.0, 2.0, 3.0, 2.0]);
    }

    #[test]
    fn tile_grid_facecam_280x260_matches_python() {
        // Kasus nyata skrip kerja: input 280×260, tile=200, pad=10, scale=2.
        // Python: tiles_x=ceil(280/200)=2, tiles_y=ceil(260/200)=2.
        let grid = tile_grid(280, 260, 200, 10, 2);
        assert_eq!(grid.len(), 4);
        // Tile (0,0): in 0..200 × 0..200, pad 0..210 × 0..210 (tepi kiri/atas
        // dijepit ke 0 — L147/149), crop offset (0,0), out 0..400 × 0..400.
        let t = grid[0];
        assert_eq!((t.gx, t.gy), (0, 0));
        assert_eq!((t.in_x0, t.in_y0, t.in_x1, t.in_y1), (0, 0, 200, 200));
        assert_eq!((t.pad_x0, t.pad_y0, t.pad_x1, t.pad_y1), (0, 0, 210, 210));
        assert_eq!((t.out_x0, t.out_y0, t.out_x1, t.out_y1), (0, 0, 400, 400));
        assert_eq!((t.crop_x0, t.crop_y0), (0, 0));
        // Tile (1,0): in 200..280, pad dijepit kanan 280 (bukan 290),
        // pad kiri 190; crop_x0=(200-190)*2=20; out 400..560.
        let t = grid[1];
        assert_eq!((t.gx, t.gy), (1, 0));
        assert_eq!((t.in_x0, t.in_y0, t.in_x1, t.in_y1), (200, 0, 280, 200));
        assert_eq!((t.pad_x0, t.pad_y0, t.pad_x1, t.pad_y1), (190, 0, 280, 210));
        assert_eq!((t.out_x0, t.out_y0, t.out_x1, t.out_y1), (400, 0, 560, 400));
        assert_eq!((t.crop_x0, t.crop_y0), (20, 0));
        // Tile (0,1): in_y 200..260, pad_y 190..260, crop_y0=20.
        let t = grid[2];
        assert_eq!((t.gx, t.gy), (0, 1));
        assert_eq!((t.in_x0, t.in_y0, t.in_x1, t.in_y1), (0, 200, 200, 260));
        assert_eq!((t.pad_x0, t.pad_y0, t.pad_x1, t.pad_y1), (0, 190, 210, 260));
        assert_eq!((t.crop_x0, t.crop_y0), (0, 20));
        // Tile (1,1): sudut kanan-bawah, kedua pad dijepit.
        let t = grid[3];
        assert_eq!((t.gx, t.gy), (1, 1));
        assert_eq!((t.in_x0, t.in_y0, t.in_x1, t.in_y1), (200, 200, 280, 260));
        assert_eq!((t.pad_x0, t.pad_y0, t.pad_x1, t.pad_y1), (190, 190, 280, 260));
        assert_eq!((t.out_x0, t.out_y0, t.out_x1, t.out_y1), (400, 400, 560, 520));
        assert_eq!((t.crop_x0, t.crop_y0), (20, 20));
    }

    #[test]
    fn tile_grid_exact_multiple_has_no_edge_tile() {
        // 400×200: tepat 2×1 tile; tile terakhir pad kanan dijepit 400.
        let grid = tile_grid(400, 200, 200, 10, 2);
        assert_eq!(grid.len(), 2);
        assert_eq!((grid[1].pad_x0, grid[1].pad_x1), (190, 400));
        assert_eq!((grid[1].in_x0, grid[1].in_x1), (200, 400));
        // 200×200: satu tile, pad = seluruh gambar (dijepit dua sisi).
        let grid = tile_grid(200, 200, 200, 10, 2);
        assert_eq!(grid.len(), 1);
        assert_eq!((grid[0].pad_x0, grid[0].pad_y0, grid[0].pad_x1, grid[0].pad_y1), (0, 0, 200, 200));
    }

    #[test]
    fn paste_tile_is_hard_cut_no_blend() {
        // Dua tile berdampingan, output tile bernilai konstan berbeda
        // (10.0 vs 20.0). Batas harus TAJAM: piksel batas = nilai tile
        // pemiliknya, BUKAN rata-rata (blend akan memberi 15.0).
        // Gambar padded 400×200, scale=2 -> output 800×400.
        let grid = tile_grid(400, 200, 200, 10, 2);
        let mut out = vec![0f32; 3 * 800 * 400];
        // Tile 0: input ber-pad 210×200 -> output 420×400, isi 10.0.
        let t0_out = vec![10.0f32; 3 * 420 * 400];
        paste_tile(&mut out, 800, 400, &grid[0], &t0_out, 2);
        // Tile 1: input ber-pad 210×200 -> output 420×400, isi 20.0.
        let t1_out = vec![20.0f32; 3 * 420 * 400];
        paste_tile(&mut out, 800, 400, &grid[1], &t1_out, 2);
        // Piksel output x=399 (tile 0) = 10.0; x=400 (tile 1) = 20.0.
        assert_eq!(out[399], 10.0);
        assert_eq!(out[400], 20.0);
        // Area pad tile 1 (x<400 di output tile) TIDAK boleh bocor ke output.
        assert_eq!(out[0], 10.0);
    }

    #[test]
    fn crop_chw_drops_right_and_bottom() {
        let raw: Vec<f32> = (0..(3 * 4 * 3) as u32).map(|v| v as f32).collect();
        let out = crop_chw(&raw, 4, 3, 3, 2);
        assert_eq!(out.len(), 3 * 3 * 2);
        // Kanal 0 baris 0: [0,1,2]; baris 1: [4,5,6] (kolom 3 dibuang).
        assert_eq!(&out[0..6], &[0.0, 1.0, 2.0, 4.0, 5.0, 6.0]);
    }
}

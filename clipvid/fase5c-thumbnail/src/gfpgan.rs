//! Fase 5c Tahap 4 — port pipeline GFPGAN (RetinaFace + GFPGAN + ParseNet +
//! paste-back) ke Rust native via ONNX/ORT.
//!
//! Replikasi PERSIS glue Python `scripts/parity_tahap4.py` (yang menyalin
//! kode asli `gfpgan` 1.3.8 / `facexlib` 0.3.0 — lihat `SPEC_TAHAP4.md`):
//! - RetinaFace: mean BGR (104,117,123) tanpa /255 → PriorBox + decode +
//!   conf > 0,97 + sort skor menurun + NMS IoU 0,4 (torchvision semantics).
//! - Align: template 5 titik FFHQ 512 + affine partial 2x3 + warpAffine
//!   (512x512, border (135,133,132) BGR, INTER_LINEAR).
//! - GFPGAN: `img2tensor` (/255 f64 -> f32, BGR->RGB) + normalize 0,5 ->
//!   forward `randomize_noise=False` (15 buffer noise SUDAH jadi initializer
//!   ONNX hasil export — batch DIKUNCI 1) -> `tensor2img` (clamp, (x+1)/2,
//!   x255, round-half-even) -> BGR uint8.
//! - ParseNet: argmax 19 kelas -> colormap -> GaussianBlur (101,101) sigma 11
//!   DUA kali -> nol-kan border 10 px -> /255.
//! - Paste-back: `upscale_factor` (2 di harness parity ini, sama seperti
//!   `parity_tahap4.py`; produksi Kartu memakai 1) — background resize
//!   LANCZOS4, `extra_offset = 0.5*upscale`, warp wajah INTER_LINEAR,
//!   warp mask INTER_AREA (terbukti == INTER_LINEAR di sini, SPEC Lampiran A3
//!   terjawab: cv2 AREA vs LINEAR pada mask ini max diff 0,0), blend float32
//!   lalu TRUNCASI ke uint8.
//!
//! `weight=0.5` adalah NO-OP di gfpgan 1.3.8 (SPEC §4.5) — TIDAK di-port.
//!
//! Dua keputusan implementasi yang MENYIMPANG dari kode asli tapi terbukti
//! setara (diukur di Python sebelum port, lihat CATATAN_IMPLEMENTASI_TAHAP4):
//! 1. Affine: least-squares partial-affine (4 parameter, 5 titik), BUKAN
//!    `cv2.estimateAffinePartial2D` LMEDS. Selisih matriks vs LMEDS <= 6e-05
//!    pada 3 wajah uji; warp hasil LS vs LMEDS identik statistiknya
//!    (max|diff| 1, mean sama, % piksel berubah sama). LMEDS deterministik
//!    antar run (terukur: repeat maxdiff 0,0) tapi butuh port RNG OpenCV;
//!    LS deterministik by construction dan cukup dekat.
//! 2. Warp: `cv2.warpAffine(M)` meng-invert M secara internal — sampling
//!    dilakukan di `inv(M) * dst` (terbukti: bilinear f64 + round-half-even
//!    vs cv2 max|diff| 1, mean 3e-05, 0,007% piksel berubah).
//!
//! Batasan `ort` 1.16.3: hanya SATU `Environment` per proses. `GfpganSession`
//! membuat satu Environment yang dipakai ketiga sesi model; CLI dan tes e2e
//! mematuhi ini (satu sesi per proses).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbImage;
use ndarray::{Array, CowArray};
use ort::{Environment, GraphOptimizationLevel, LoggingLevel, Session, SessionBuilder, Value};

/// Template 5 titik FFHQ 512x512 (FaceRestoreHelper, template_3points=False).
pub const FACE_TEMPLATE: [[f64; 2]; 5] = [
    [192.98138, 239.94708],
    [318.90277, 240.19360],
    [256.63416, 314.01935],
    [201.26117, 371.41043],
    [313.08905, 371.15118],
];

/// Colormap mask ParseNet (19 kelas CelebAMask-HQ).
pub const MASK_COLORMAP: [u8; 19] = [
    0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 255, 0, 0, 0,
];

/// Mean BGR RetinaFace.
pub const RETINA_MEAN_BGR: [f32; 3] = [104.0, 117.0, 123.0];
/// Ambang confidence deteksi (bukan 0,8 default — helper memanggil 0,97).
pub const CONF_THRESHOLD: f32 = 0.97;
/// NMS IoU threshold.
pub const NMS_THRESHOLD: f32 = 0.4;
/// Filter jarak mata minimum (px).
pub const EYE_DIST_THRESHOLD: f32 = 5.0;
/// Ukuran wajah aligned.
pub const FACE_SIZE: u32 = 512;
/// Border warp align (BGR).
pub const WARP_BORDER_BGR: [u8; 3] = [135, 133, 132];

/// Waktu tiap tahap pipeline (diukur per panggilan `enhance`).
#[derive(Debug, Clone, Copy, Default)]
pub struct GfpganTimings {
    pub detect: Duration,
    pub align: Duration,
    pub gfpgan: Duration,
    pub parsenet: Duration,
    pub paste: Duration,
}

/// Satu deteksi wajah: box + skor + 5 landmark (koordinat gambar asli, px).
#[derive(Debug, Clone)]
pub struct Detection {
    pub box_xyxy: [f32; 4],
    pub score: f32,
    /// [mata kiri, mata kanan, hidung, mulut kiri, mulut kanan] (x, y).
    pub landmarks: [[f32; 2]; 5],
}

/// Hasil `enhance()` — termasuk jumlah wajah terdeteksi (K6, SPEC §2.4:
/// wrapper harus fail-fast bila `n_faces_detected != 1`; jumlah dihitung
/// SEBELUM mengambil wajah pertama).
#[derive(Debug)]
pub struct EnhanceOutcome {
    /// `Some` bila ada ≥1 wajah (wajah pertama, skor tertinggi);
    /// `None` bila tidak ada wajah (final = background saja, perilaku
    /// `enhance` asli — CLI menulis meta tanpa `final.png`).
    pub result: Option<EnhanceResult>,
    /// Jumlah deteksi RetinaFace di atas ambang (conf > 0,97, NMS 0,4).
    pub n_faces_detected: usize,
}

/// Hasil satu panggilan pipeline penuh.
#[derive(Debug)]
pub struct EnhanceResult {
    /// Wajah aligned 512x512 BGR uint8 (input GFPGAN).
    pub aligned_bgr: Vec<u8>,
    /// Wajah hasil restore 512x512 BGR uint8.
    pub restored_bgr: Vec<u8>,
    /// Argmax ParseNet 512x512 (kelas 0..18).
    pub argmax: Vec<u8>,
    /// Soft mask ParseNet 512x512 float32 [0,1] (sesudah blur + potong tepi).
    pub soft_mask: Vec<f32>,
    /// Gambar akhir paste-back (H*upscale, W*upscale, 3) BGR uint8.
    pub final_bgr: Vec<u8>,
    pub final_width: u32,
    pub final_height: u32,
    /// Wajah restore hasil warp balik (diagnosis; sama ukuran dengan final).
    pub inv_restored_bgr: Vec<u8>,
    /// Soft mask hasil warp balik (diagnosis; float32 [0,1]).
    pub mask_warped: Vec<f32>,
    pub detection: Detection,
    /// Matriks affine 2x3 (LS, f64) — src(input) -> dst(aligned).
    pub affine: [[f64; 3]; 2],
    pub timings: GfpganTimings,
}

/// PriorBox RetinaFace: anchor (cx, cy, s_kx, s_ky) ternormalisasi [0,1].
/// Dihitung dalam f64 lalu cast f32 — sama seperti `torch.Tensor(list)` di
/// `PriorBox.forward` (Python float64 -> f32).
pub fn prior_box(width: u32, height: u32) -> Vec<[f32; 4]> {
    const MIN_SIZES: [[u32; 2]; 3] = [[16, 32], [64, 128], [256, 512]];
    const STEPS: [u32; 3] = [8, 16, 32];
    let (w, h) = (width as f64, height as f64);
    let mut anchors = Vec::new();
    for k in 0..3 {
        let step = STEPS[k] as f64;
        let fm_h = (h / step).ceil() as u32;
        let fm_w = (w / step).ceil() as u32;
        for i in 0..fm_h {
            for j in 0..fm_w {
                for &min_size in &MIN_SIZES[k] {
                    let s_kx = min_size as f64 / w;
                    let s_ky = min_size as f64 / h;
                    let cx = (j as f64 + 0.5) * step / w;
                    let cy = (i as f64 + 0.5) * step / h;
                    anchors.push([cx as f32, cy as f32, s_kx as f32, s_ky as f32]);
                }
            }
        }
    }
    anchors
}

/// Decode box ala `retinaface_utils.decode` (f32, urutan operasi torch).
/// `loc`: [N,4] (dx, dy, dw, dh); `priors`: [N,4] (cx, cy, w, h).
/// Keluar: [N,4] (x1, y1, x2, y2) ternormalisasi [0,1].
pub fn decode_boxes(loc: &[[f32; 4]], priors: &[[f32; 4]]) -> Vec<[f32; 4]> {
    loc.iter()
        .zip(priors.iter())
        .map(|(l, p)| {
            let cx = p[0] + l[0] * 0.1 * p[2];
            let cy = p[1] + l[1] * 0.1 * p[3];
            let w = p[2] * (l[2] * 0.2).exp();
            let h = p[3] * (l[3] * 0.2).exp();
            // Urutan torch: [:,:2] -= [:,2:]/2 lalu [:,2:] += [:,:2] (yang baru).
            let x1 = cx - w / 2.0;
            let y1 = cy - h / 2.0;
            let x2 = w + x1;
            let y2 = h + y1;
            [x1, y1, x2, y2]
        })
        .collect()
}

/// Decode landmark ala `retinaface_utils.decode_landm` (f32).
/// `pre`: [N,10]; keluar [N,5] titik (x, y) ternormalisasi.
pub fn decode_landmarks(pre: &[[f32; 10]], priors: &[[f32; 4]]) -> Vec<[[f32; 2]; 5]> {
    pre.iter()
        .zip(priors.iter())
        .map(|(pr, p)| {
            let mut pts = [[0f32; 2]; 5];
            for k in 0..5 {
                pts[k][0] = p[0] + pr[2 * k] * 0.1 * p[2];
                pts[k][1] = p[1] + pr[2 * k + 1] * 0.1 * p[3];
            }
            pts
        })
        .collect()
}

/// IoU dua box (x1,y1,x2,y2), area = (x2-x1)*(y2-y1) — torchvision.ops.nms.
fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    let x2 = a[2].min(b[2]);
    let y2 = a[3].min(b[3]);
    let w = (x2 - x1).max(0.0);
    let h = (y2 - y1).max(0.0);
    let inter = w * h;
    let area_a = (a[2] - a[0]) * (a[3] - a[1]);
    let area_b = (b[2] - b[0]) * (b[3] - b[1]);
    let union = area_a + area_b - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

/// NMS greedy atas kandidat yang SUDAH terurut skor menurun.
/// `dets`: (box, score, landmark). Keluar: indeks yang dipertahankan.
pub fn nms_sorted(
    boxes: &[[f32; 4]],
    scores: &[f32],
    threshold: f32,
) -> Vec<usize> {
    let mut keep: Vec<usize> = Vec::new();
    for (i, _) in scores.iter().enumerate() {
        let mut suppressed = false;
        for &j in &keep {
            if iou(&boxes[i], &boxes[j]) > threshold {
                suppressed = true;
                break;
            }
        }
        if !suppressed {
            keep.push(i);
        }
    }
    keep
}

/// Jarak Euclidean mata kiri-kanan (px gambar asli).
pub fn eye_dist(landmarks: &[[f32; 2]; 5]) -> f32 {
    let dx = landmarks[0][0] - landmarks[1][0];
    let dy = landmarks[0][1] - landmarks[1][1];
    (dx * dx + dy * dy).sqrt()
}

/// Estimasi affine partial 2x3 least-squares dari 5 titik src -> dst.
/// Model: [a -b tx; b a ty] — skala+rotasi+translasi, tanpa shear.
/// Diselesaikan lewat persamaan normal 4x4 (eliminasi Gauss, f64).
pub fn ls_partial_affine(src: &[[f64; 2]; 5], dst: &[[f64; 2]; 5]) -> [[f64; 3]; 2] {
    // A^T A (4x4) dan A^T b (4). Baris: [x,-y,1,0]->u ; [y,x,0,1]->v.
    let mut ata = [[0f64; 4]; 4];
    let mut atb = [0f64; 4];
    for k in 0..5 {
        let (x, y) = (src[k][0], src[k][1]);
        let (u, v) = (dst[k][0], dst[k][1]);
        let rows = [([x, -y, 1.0, 0.0], u), ([y, x, 0.0, 1.0], v)];
        for (r, rhs) in rows {
            for i in 0..4 {
                atb[i] += r[i] * rhs;
                for j in 0..4 {
                    ata[i][j] += r[i] * r[j];
                }
            }
        }
    }
    // Eliminasi Gauss dengan partial pivoting.
    let mut m = ata;
    let mut b = atb;
    for col in 0..4 {
        let mut piv = col;
        for r in col + 1..4 {
            if m[r][col].abs() > m[piv][col].abs() {
                piv = r;
            }
        }
        m.swap(col, piv);
        b.swap(col, piv);
        let d = m[col][col];
        for r in col + 1..4 {
            let f = m[r][col] / d;
            for c in col..4 {
                m[r][c] -= f * m[col][c];
            }
            b[r] -= f * b[col];
        }
    }
    let mut sol = [0f64; 4];
    for i in (0..4).rev() {
        let mut s = b[i];
        for j in i + 1..4 {
            s -= m[i][j] * sol[j];
        }
        sol[i] = s / m[i][i];
    }
    let (a, bb, tx, ty) = (sol[0], sol[1], sol[2], sol[3]);
    [[a, -bb, tx], [bb, a, ty]]
}

/// Invers matriks affine 2x3 [a b c; d e f].
pub fn invert_affine(m: &[[f64; 3]; 2]) -> [[f64; 3]; 2] {
    let (a, b, c) = (m[0][0], m[0][1], m[0][2]);
    let (d, e, f) = (m[1][0], m[1][1], m[1][2]);
    let det = a * e - b * d;
    [
        [e / det, -b / det, (b * f - e * c) / det],
        [-d / det, a / det, (d * c - a * f) / det],
    ]
}

/// Matriks inverse-affine untuk paste-back (dipakai `enhance` untuk warp
/// wajah restore + warp mask).
///
/// Persis facexlib `FaceRestoreHelper` (dua tempat):
/// - `get_inverse_affine` (face_restoration_helper.py:266-271):
///   `inverse = invertAffineTransform(affine); inverse *= upscale_factor`
///   (SEMUA entri dikali upscale, termasuk translasi).
/// - `paste_faces_to_input_image` (:295-299): extra_offset pada kolom
///   translasi — `0.5 * upscale` bila `upscale > 1`, **`0` bila
///   `upscale == 1`** ("for more precise back alignment").
///
/// KOREKSI Tahap 5 (G5-0d): Tahap 4 memakai `0.5 * upscale` tanpa syarat —
/// benar di upscale=2 (offset 1.0) tapi SALAH di upscale=1 (offset 0.5
/// padahal torch 0), sehingga paste-back produksi bergeser setengah piksel
/// (E2E Rust-vs-torch-fixed 38,95 dB, max|diff| 111, padahal wajah-512
/// 74,59 dB). Perilaku upscale=2 TIDAK BERUBAH — parity Tahap 4 tetap
/// berlaku.
pub fn paste_inverse_affine(affine: &[[f64; 3]; 2], upscale: u32) -> [[f64; 3]; 2] {
    let mut inv = invert_affine(affine);
    let s = upscale as f64;
    for row in inv.iter_mut() {
        for v in row.iter_mut() {
            *v *= s;
        }
    }
    let extra_offset = if upscale > 1 { 0.5 * s } else { 0.0 };
    inv[0][2] += extra_offset;
    inv[1][2] += extra_offset;
    inv
}

/// Bilinear sampling satu titik dari gambar u8 BGR (border konstan).
/// `inv`: matriks sampling (dst -> src) — pemanggil sudah meng-invert
/// matriks warp seperti yang dilakukan cv2.warpAffine secara internal.
fn sample_bilinear_u8(
    src: &[u8],
    sw: u32,
    sh: u32,
    sx: f64,
    sy: f64,
    border: [u8; 3],
) -> [u8; 3] {
    let x0 = sx.floor() as i64;
    let y0 = sy.floor() as i64;
    let fx = sx - x0 as f64;
    let fy = sy - y0 as f64;
    let mut out = [0u8; 3];
    for c in 0..3 {
        let mut acc = 0f64;
        for (dx, dy, w) in [
            (0i64, 0i64, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let (px, py) = (x0 + dx, y0 + dy);
            let v = if px >= 0 && px < sw as i64 && py >= 0 && py < sh as i64 {
                src[((py as u32 * sw + px as u32) as usize) * 3 + c] as f64
            } else {
                border[c] as f64
            };
            acc += w * v;
        }
        // cv2 membulatkan ke terdekat (rint = half-even) — terverifikasi
        // prototipe numpy: max|diff| 1, mean 3e-05 vs cv2.warpAffine.
        out[c] = (acc.round_ties_even() as i64).clamp(0, 255) as u8;
    }
    out
}

/// `cv2.warpAffine(src, mat, (out_w, out_h), borderMode=CONSTANT,
/// borderValue=...)` untuk gambar BGR uint8. `mat` adalah matriks seperti
/// yang diberikan ke cv2 (forward src->dst); fungsi ini meng-invert-nya
/// secara internal, persis seperti OpenCV.
pub fn warp_affine_u8(
    src: &[u8],
    sw: u32,
    sh: u32,
    mat: &[[f64; 3]; 2],
    out_w: u32,
    out_h: u32,
    border: [u8; 3],
) -> Vec<u8> {
    let inv = invert_affine(mat);
    let mut out = vec![0u8; (out_w * out_h * 3) as usize];
    for y in 0..out_h {
        for x in 0..out_w {
            let sx = inv[0][0] * x as f64 + inv[0][1] * y as f64 + inv[0][2];
            let sy = inv[1][0] * x as f64 + inv[1][1] * y as f64 + inv[1][2];
            let px = sample_bilinear_u8(src, sw, sh, sx, sy, border);
            let o = ((y * out_w + x) * 3) as usize;
            out[o..o + 3].copy_from_slice(&px);
        }
    }
    out
}

/// `cv2.warpAffine` untuk mask float32 satu kanal (border 0).
/// INTER_AREA == INTER_LINEAR untuk warp ini (terukur cv2: max diff 0,0),
/// jadi satu implementasi bilinear dipakai untuk keduanya.
pub fn warp_affine_f32(
    src: &[f32],
    sw: u32,
    sh: u32,
    mat: &[[f64; 3]; 2],
    out_w: u32,
    out_h: u32,
) -> Vec<f32> {
    let inv = invert_affine(mat);
    let mut out = vec![0f32; (out_w * out_h) as usize];
    for y in 0..out_h {
        for x in 0..out_w {
            let sx = inv[0][0] * x as f64 + inv[0][1] * y as f64 + inv[0][2];
            let sy = inv[1][0] * x as f64 + inv[1][1] * y as f64 + inv[1][2];
            let x0 = sx.floor() as i64;
            let y0 = sy.floor() as i64;
            let fx = sx - x0 as f64;
            let fy = sy - y0 as f64;
            let mut acc = 0f64;
            for (dx, dy, w) in [
                (0i64, 0i64, (1.0 - fx) * (1.0 - fy)),
                (1, 0, fx * (1.0 - fy)),
                (0, 1, (1.0 - fx) * fy),
                (1, 1, fx * fy),
            ] {
                let (px, py) = (x0 + dx, y0 + dy);
                let v = if px >= 0 && px < sw as i64 && py >= 0 && py < sh as i64 {
                    src[(py as u32 * sw + px as u32) as usize] as f64
                } else {
                    0.0
                };
                acc += w * v;
            }
            out[(y * out_w + x) as usize] = acc as f32;
        }
    }
    out
}

/// Kernel Gaussian 1-D ala `cv2.getGaussianKernel(ksize, sigma)`.
pub fn gaussian_kernel_1d(ksize: usize, sigma: f64) -> Vec<f64> {
    let center = (ksize as f64 - 1.0) / 2.0;
    let mut k: Vec<f64> = (0..ksize)
        .map(|i| {
            let x = i as f64 - center;
            (-0.5 * (x / sigma) * (x / sigma)).exp()
        })
        .collect();
    let s: f64 = k.iter().sum();
    for v in &mut k {
        *v /= s;
    }
    k
}

/// Indeks border REFLECT_101 (OpenCV BORDER_DEFAULT): cermin tanpa mengulang
/// tepi — periode 2n-2.
fn reflect101(i: i64, n: i64) -> i64 {
    if n <= 1 {
        return 0;
    }
    let period = 2 * n - 2;
    let mut v = i.rem_euclid(period);
    if v >= n {
        v = period - v;
    }
    v
}

/// Satu pass blur separable (horizontal) atas gambar float satu kanal.
fn blur_horizontal(src: &[f32], w: usize, h: usize, kernel: &[f64]) -> Vec<f64> {
    let r = (kernel.len() / 2) as i64;
    let mut out = vec![0f64; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0f64;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sx = reflect101(x as i64 + ki as i64 - r, w as i64);
                acc += kv * src[y * w + sx as usize] as f64;
            }
            out[y * w + x] = acc;
        }
    }
    out
}

/// Satu pass blur separable (vertikal) atas buffer f64.
fn blur_vertical(src: &[f64], w: usize, h: usize, kernel: &[f64]) -> Vec<f32> {
    let r = (kernel.len() / 2) as i64;
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0f64;
            for (ki, &kv) in kernel.iter().enumerate() {
                let sy = reflect101(y as i64 + ki as i64 - r, h as i64);
                acc += kv * src[sy as usize * w + x];
            }
            out[y * w + x] = acc as f32;
        }
    }
    out
}

/// `cv2.GaussianBlur(mask, (101,101), 11)` — separable dua pass 1-D,
/// border REFLECT_101. Terverifikasi prototipe: max|diff| 2,3e-04 vs cv2.
pub fn gaussian_blur_101(mask: &[f32], w: usize, h: usize) -> Vec<f32> {
    let kernel = gaussian_kernel_1d(101, 11.0);
    let tmp = blur_horizontal(mask, w, h, &kernel);
    blur_vertical(&tmp, w, h, &kernel)
}

/// `sinc(x) = sin(pi x)/(pi x)`, sinc(0)=1 (numpy sinc).
fn sinc(x: f64) -> f64 {
    if x == 0.0 {
        1.0
    } else {
        let px = x * std::f64::consts::PI;
        px.sin() / px
    }
}

/// `cv2.resize(img, (out_w, out_h), INTER_LANCZOS4)` untuk gambar BGR uint8.
/// Kernel Lanczos a=4, separable, border REPLICATE (terverifikasi prototipe:
/// max|diff| 1, PSNR 72-75 dB vs cv2 pada upscale 2x; border REFLECT_101
/// justru max 14-38). Perhitungan f64, pembulatan half-even di akhir.
pub fn resize_lanczos4_bgr(src: &[u8], sw: u32, sh: u32, out_w: u32, out_h: u32) -> Vec<u8> {
    // Koefisien per sumbu: (indeks sumber, bobot) per posisi output.
    let axis = |in_n: u32, out_n: u32| -> Vec<(Vec<i64>, Vec<f64>)> {
        let scale = in_n as f64 / out_n as f64;
        let fs = scale.max(1.0);
        let sup = 4.0 * fs;
        let mut v = Vec::with_capacity(out_n as usize);
        for x in 0..out_n {
            let c = (x as f64 + 0.5) * scale - 0.5;
            let lo = (c - sup).floor() as i64 + 1;
            let hi = (c + sup).ceil() as i64;
            let mut idx = Vec::new();
            let mut ws = Vec::new();
            let mut sum = 0f64;
            for i in lo..hi {
                let t = (i as f64 - c) / fs;
                let w = if t == 0.0 {
                    1.0
                } else if t.abs() >= 4.0 {
                    0.0
                } else {
                    sinc(t) * sinc(t / 4.0)
                };
                // Border REPLICATE: jepit indeks ke [0, in_n).
                idx.push(i.clamp(0, in_n as i64 - 1));
                ws.push(w);
                sum += w;
            }
            if sum != 0.0 {
                for w in &mut ws {
                    *w /= sum;
                }
            }
            v.push((idx, ws));
        }
        v
    };
    let cx = axis(sw, out_w);
    let cy = axis(sh, out_h);
    // Pass horizontal -> f64.
    let mut tmp = vec![0f64; (sh as usize) * (out_w as usize) * 3];
    for y in 0..sh as usize {
        for (x, (idx, ws)) in cx.iter().enumerate() {
            for c in 0..3 {
                let mut acc = 0f64;
                for (k, &w) in ws.iter().enumerate() {
                    acc += w * src[(y * sw as usize + idx[k] as usize) * 3 + c] as f64;
                }
                tmp[(y * out_w as usize + x) * 3 + c] = acc;
            }
        }
    }
    // Pass vertikal -> u8 (round-half-even).
    let mut out = vec![0u8; (out_w as usize) * (out_h as usize) * 3];
    for (y, (idx, ws)) in cy.iter().enumerate() {
        for x in 0..out_w as usize {
            for c in 0..3 {
                let mut acc = 0f64;
                for (k, &w) in ws.iter().enumerate() {
                    acc += w * tmp[(idx[k] as usize * out_w as usize + x) * 3 + c];
                }
                out[(y * out_w as usize + x) * 3 + c] =
                    (acc.round_ties_even() as i64).clamp(0, 255) as u8;
            }
        }
    }
    out
}

/// Normalisasi GFPGAN/ParseNet: BGR uint8 -> tensor CHW RGB float32 [-1,1].
/// Urutan persis `img2tensor(cropped/255., bgr2rgb=True, float32=True)` +
/// `normalize(0.5)`: bagi 255 dalam f64, cast f32, lalu (x-0.5)/0.5 (f32).
pub fn normalize_bgr_to_rgb_chw(bgr: &[u8], width: u32, height: u32) -> Vec<f32> {
    let n = (width * height) as usize;
    let mut out = vec![0f32; 3 * n];
    for p in 0..n {
        for c in 0..3 {
            // Kanal RGB c <- kanal BGR (2-c).
            let v = bgr[p * 3 + (2 - c)];
            let x = (v as f64 / 255.0) as f32;
            out[c * n + p] = (x - 0.5f32) / 0.5f32;
        }
    }
    out
}

/// `tensor2img` (basicsr): clamp(-1,1) -> (x+1)/2 -> *255 -> round-half-even
/// -> uint8, RGB -> BGR. Input CHW RGB float32 [-1,1]-ish.
pub fn tensor2img_bgr(chw_rgb: &[f32], width: u32, height: u32) -> Vec<u8> {
    let n = (width * height) as usize;
    debug_assert_eq!(chw_rgb.len(), 3 * n);
    let mut out = vec![0u8; 3 * n];
    for p in 0..n {
        for c in 0..3 {
            let x = chw_rgb[c * n + p].clamp(-1.0, 1.0);
            let y = ((x + 1.0) / 2.0) * 255.0;
            let v = (y.round_ties_even() as i64).clamp(0, 255) as u8;
            // BGR channel (2-c) <- RGB channel c.
            out[p * 3 + (2 - c)] = v;
        }
    }
    out
}

/// BGR Vec<u8> -> RgbImage (untuk simpan PNG via crate `image`).
pub fn bgr_to_rgb_image(bgr: &[u8], width: u32, height: u32) -> RgbImage {
    let mut buf = vec![0u8; bgr.len()];
    for p in 0..(width * height) as usize {
        buf[p * 3] = bgr[p * 3 + 2];
        buf[p * 3 + 1] = bgr[p * 3 + 1];
        buf[p * 3 + 2] = bgr[p * 3];
    }
    RgbImage::from_raw(width, height, buf).expect("bgr_to_rgb_image: buffer")
}

/// RgbImage -> BGR Vec<u8> (cv2.imread membuang alpha; `to_rgb8` juga).
pub fn rgb_image_to_bgr(img: &RgbImage) -> Vec<u8> {
    let raw = img.as_raw();
    let mut buf = vec![0u8; raw.len()];
    for p in 0..(img.width() * img.height()) as usize {
        buf[p * 3] = raw[p * 3 + 2];
        buf[p * 3 + 1] = raw[p * 3 + 1];
        buf[p * 3 + 2] = raw[p * 3];
    }
    buf
}

/// Sesi pipeline GFPGAN: tiga model ONNX dalam satu Environment.
pub struct GfpganSession {
    s_retina: Session,
    s_gfpgan: Session,
    s_parse: Session,
    /// Dipegang supaya Environment (singleton) hidup selama sesi dipakai.
    _env: Arc<Environment>,
    pub load_time: Duration,
    pub intra_threads: i16,
}

impl GfpganSession {
    fn build_session(
        env: &Arc<Environment>,
        model_path: &Path,
        intra_threads: i16,
    ) -> Result<Session, String> {
        SessionBuilder::new(env)
            .map_err(|e| format!("ort SessionBuilder: {e:?}"))?
            .with_optimization_level(GraphOptimizationLevel::Level1)
            .map_err(|e| format!("ort optimization level: {e:?}"))?
            .with_intra_threads(intra_threads)
            .map_err(|e| format!("ort intra threads: {e:?}"))?
            .with_model_from_file(model_path)
            .map_err(|e| format!("ort load model {}: {e:?}", model_path.display()))
    }

    /// Muat ketiga model dari `models_dir` (`GFPGANv1.4.onnx`,
    /// `retinaface_resnet50.onnx`, `parsenet.onnx`).
    pub fn new(models_dir: &Path, intra_threads: i16) -> Result<Self, String> {
        let t0 = Instant::now();
        let env = Environment::builder()
            .with_name("clipvid-gfpgan")
            .with_log_level(LoggingLevel::Warning)
            .build()
            .map_err(|e| format!("ort Environment: {e:?}"))?;
        let env = Arc::new(env);
        let s_retina = Self::build_session(
            &env,
            &models_dir.join("retinaface_resnet50.onnx"),
            intra_threads,
        )?;
        let s_gfpgan =
            Self::build_session(&env, &models_dir.join("GFPGANv1.4.onnx"), intra_threads)?;
        let s_parse =
            Self::build_session(&env, &models_dir.join("parsenet.onnx"), intra_threads)?;
        Ok(Self {
            s_retina,
            s_gfpgan,
            s_parse,
            _env: env,
            load_time: t0.elapsed(),
            intra_threads,
        })
    }

    /// Jalankan satu sesi ORT atas satu input NCHW f32; kembalikan semua
    /// output sebagai Vec f32 (flat) + bentuknya.
    fn run_ort(
        session: &Session,
        input_name: &str,
        input: Vec<f32>,
        shape: [usize; 4],
    ) -> Result<Vec<(Vec<i64>, Vec<f32>)>, String> {
        let array = CowArray::from(
            Array::from_shape_vec(
                (shape[0], shape[1], shape[2], shape[3]),
                input,
            )
            .map_err(|e| format!("input shape: {e}"))?
            .into_dyn(),
        );
        let value = Value::from_array(session.allocator(), &array)
            .map_err(|e| format!("ort input tensor: {e:?}"))?;
        let outputs = session
            .run(vec![value])
            .map_err(|e| format!("ort run: {e:?}"))?;
        let _ = input_name;
        let mut out = Vec::new();
        for o in outputs {
            let tensor = o
                .try_extract::<f32>()
                .map_err(|e| format!("ort extract: {e:?}"))?;
            let view = tensor.view();
            let view = &*view;
            let shape_vec: Vec<i64> = view.shape().iter().map(|&d| d as i64).collect();
            let slice = view
                .as_slice()
                .ok_or("ort output not contiguous")?;
            out.push((shape_vec, slice.to_vec()));
        }
        Ok(out)
    }

    /// RetinaFace mentah: (bbox [1,N,4], conf [1,N,2], landmark [1,N,10]).
    fn retina_forward(
        &self,
        input: Vec<f32>,
        width: u32,
        height: u32,
    ) -> Result<(Vec<[f32; 4]>, Vec<[f32; 2]>, Vec<[f32; 10]>), String> {
        let name = self
            .s_retina
            .inputs
            .first()
            .map(|i| i.name.clone())
            .unwrap_or_else(|| "input".to_string());
        let _ = name;
        let outs = Self::run_ort(
            &self.s_retina,
            "input",
            input,
            [1, 3, height as usize, width as usize],
        )?;
        let mut bbox: Option<Vec<[f32; 4]>> = None;
        let mut conf: Option<Vec<[f32; 2]>> = None;
        let mut ldm: Option<Vec<[f32; 10]>> = None;
        for (shape, data) in outs {
            if shape.len() == 3 {
                let n = shape[1] as usize;
                let last = shape[2] as usize;
                match last {
                    4 => {
                        bbox = Some(
                            data.chunks_exact(4)
                                .take(n)
                                .map(|c| [c[0], c[1], c[2], c[3]])
                                .collect(),
                        );
                    }
                    2 => {
                        conf = Some(
                            data.chunks_exact(2)
                                .take(n)
                                .map(|c| [c[0], c[1]])
                                .collect(),
                        );
                    }
                    10 => {
                        ldm = Some(
                            data.chunks_exact(10)
                                .take(n)
                                .map(|c| {
                                    let mut a = [0f32; 10];
                                    a.copy_from_slice(c);
                                    a
                                })
                                .collect(),
                        );
                    }
                    _ => {}
                }
            }
        }
        match (bbox, conf, ldm) {
            (Some(b), Some(c), Some(l)) => Ok((b, c, l)),
            _ => Err("retinaface: output shapes unexpected (need 4/2/10 last dims)".to_string()),
        }
    }

    /// Deteksi wajah (replikasi `RetinaFace.detect_faces`, conf 0,97,
    /// NMS 0,4, filter jarak mata 5 px). Input BGR uint8 gambar penuh.
    pub fn detect(&self, bgr: &[u8], width: u32, height: u32) -> Result<Vec<Detection>, String> {
        let n = (width * height) as usize;
        let mut input = vec![0f32; 3 * n];
        for p in 0..n {
            for c in 0..3 {
                // NCHW, BGR asli (tanpa /255), kurang mean per kanal.
                input[c * n + p] = bgr[p * 3 + c] as f32 - RETINA_MEAN_BGR[c];
            }
        }
        let (loc, conf, ldm) = self.retina_forward(input, width, height)?;
        let priors = prior_box(width, height);
        if loc.len() != priors.len() {
            return Err(format!(
                "retinaface: {} loc vs {} priors ({}x{})",
                loc.len(),
                priors.len(),
                width,
                height
            ));
        }
        let boxes_norm = decode_boxes(&loc, &priors);
        let ldm_norm = decode_landmarks(&ldm, &priors);
        let (w, h) = (width as f32, height as f32);
        // Filter conf > 0,97, skala ke piksel, urut skor menurun.
        let mut cand: Vec<(f32, [f32; 4], [[f32; 2]; 5])> = Vec::new();
        for i in 0..loc.len() {
            let score = conf[i][1];
            if score > CONF_THRESHOLD {
                let b = boxes_norm[i];
                let box_px = [b[0] * w, b[1] * h, b[2] * w, b[3] * h];
                let mut lm = [[0f32; 2]; 5];
                for k in 0..5 {
                    lm[k] = [ldm_norm[i][k][0] * w, ldm_norm[i][k][1] * h];
                }
                cand.push((score, box_px, lm));
            }
        }
        cand.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let boxes: Vec<[f32; 4]> = cand.iter().map(|c| c.1).collect();
        let scores: Vec<f32> = cand.iter().map(|c| c.0).collect();
        let keep = nms_sorted(&boxes, &scores, NMS_THRESHOLD);
        let mut out = Vec::new();
        for &i in &keep {
            let det = Detection {
                box_xyxy: cand[i].1,
                score: cand[i].0,
                landmarks: cand[i].2,
            };
            if eye_dist(&det.landmarks) >= EYE_DIST_THRESHOLD {
                out.push(det);
            }
        }
        Ok(out)
    }

    /// GFPGAN forward fixed-noise atas wajah aligned BGR 512x512.
    /// Keluar: restored BGR uint8 512x512.
    pub fn restore_face(&self, aligned_bgr: &[u8]) -> Result<Vec<u8>, String> {
        let input = normalize_bgr_to_rgb_chw(aligned_bgr, FACE_SIZE, FACE_SIZE);
        let outs = Self::run_ort(
            &self.s_gfpgan,
            "input",
            input,
            [1, 3, 512, 512],
        )?;
        let (shape, data) = outs.into_iter().next().ok_or("gfpgan: no outputs")?;
        if shape != [1, 3, 512, 512] {
            return Err(format!("gfpgan: output shape unexpected: {shape:?}"));
        }
        Ok(tensor2img_bgr(&data, FACE_SIZE, FACE_SIZE))
    }

    /// ParseNet -> (argmax 512x512, soft mask f32 512x512).
    pub fn parse_soft_mask(&self, restored_bgr: &[u8]) -> Result<(Vec<u8>, Vec<f32>), String> {
        let input = normalize_bgr_to_rgb_chw(restored_bgr, FACE_SIZE, FACE_SIZE);
        let outs = Self::run_ort(
            &self.s_parse,
            "input",
            input,
            [1, 3, 512, 512],
        )?;
        let mut mask_logits: Option<Vec<f32>> = None;
        for (shape, data) in outs {
            if shape == [1, 19, 512, 512] {
                mask_logits = Some(data);
            }
        }
        let logits = mask_logits.ok_or("parsenet: mask output (19ch) not found")?;
        let n = (512 * 512) as usize;
        let mut argmax = vec![0u8; n];
        for p in 0..n {
            let mut best_c = 0usize;
            let mut best_v = logits[p];
            for c in 1..19 {
                let v = logits[c * n + p];
                if v > best_v {
                    best_v = v;
                    best_c = c;
                }
            }
            argmax[p] = best_c as u8;
        }
        let mut mask = vec![0f32; n];
        for (p, &c) in argmax.iter().enumerate() {
            mask[p] = MASK_COLORMAP[c as usize] as f32;
        }
        // GaussianBlur (101,101) sigma 11, DUA kali.
        let mask = gaussian_blur_101(&mask, 512, 512);
        let mask = gaussian_blur_101(&mask, 512, 512);
        let mut mask = mask;
        // Nol-kan border 10 px.
        for y in 0..512usize {
            for x in 0..512usize {
                if y < 10 || y >= 502 || x < 10 || x >= 502 {
                    mask[y * 512 + x] = 0.0;
                }
            }
        }
        for v in &mut mask {
            *v /= 255.0;
        }
        Ok((argmax, mask))
    }

    /// Pipeline penuh atas satu gambar BGR (wajah pertama, skor tertinggi).
    /// `upscale`: faktor paste-back (2 = harness parity Tahap 4, 1 = produksi
    /// Kartu). Bila tidak ada wajah: `result` = `None` (final = background
    /// resize saja, perilaku `enhance` asli — tidak ada exception) dan
    /// `n_faces_detected` = 0.
    pub fn enhance(
        &self,
        bgr: &[u8],
        width: u32,
        height: u32,
        upscale: u32,
    ) -> Result<EnhanceOutcome, String> {
        let t0 = Instant::now();
        let dets = self.detect(bgr, width, height)?;
        let detect_d = t0.elapsed();
        let n_faces_detected = dets.len();
        let (w_up, h_up) = (width * upscale, height * upscale);
        // Background: resize LANCZOS4 (identik bila upscale==1 — terukur
        // cv2 same-size = bit-identik; resize_lanczos4 juga identitas di
        // sana karena sinc bilangan bulat = 0).
        let bg = resize_lanczos4_bgr(bgr, width, height, w_up, h_up);
        if dets.is_empty() {
            return Ok(EnhanceOutcome {
                result: None,
                n_faces_detected: 0,
            });
        }
        let det = dets.into_iter().next().unwrap();
        let landmarks_f64: [[f64; 2]; 5] = det
            .landmarks
            .map(|p| [p[0] as f64, p[1] as f64]);

        let t0 = Instant::now();
        let affine = ls_partial_affine(&landmarks_f64, &FACE_TEMPLATE);
        let aligned = warp_affine_u8(
            bgr,
            width,
            height,
            &affine,
            FACE_SIZE,
            FACE_SIZE,
            WARP_BORDER_BGR,
        );
        let align_d = t0.elapsed();

        let t0 = Instant::now();
        let restored = self.restore_face(&aligned)?;
        let gfpgan_d = t0.elapsed();

        let t0 = Instant::now();
        let (argmax, soft_mask) = self.parse_soft_mask(&restored)?;
        let parse_d = t0.elapsed();

        let t0 = Instant::now();
        // Inverse affine (paste-back) — lihat `paste_inverse_affine`:
        // invertAffineTransform(affine) * upscale + extra_offset.
        let inv = paste_inverse_affine(&affine, upscale);
        let inv_restored = warp_affine_u8(
            &restored,
            FACE_SIZE,
            FACE_SIZE,
            &inv,
            w_up,
            h_up,
            [0, 0, 0],
        );
        let mask_warped = warp_affine_f32(&soft_mask, FACE_SIZE, FACE_SIZE, &inv, w_up, h_up);
        // Blend float32 -> truncasi uint8 (persis `paste.astype(uint8)`).
        let n_up = (w_up * h_up) as usize;
        let mut final_bgr = vec![0u8; n_up * 3];
        for p in 0..n_up {
            let m = mask_warped[p];
            for c in 0..3 {
                let v = m * inv_restored[p * 3 + c] as f32
                    + (1.0 - m) * bg[p * 3 + c] as f32;
                final_bgr[p * 3 + c] = v as u8;
            }
        }
        let paste_d = t0.elapsed();

        Ok(EnhanceOutcome {
            result: Some(EnhanceResult {
                aligned_bgr: aligned,
                restored_bgr: restored,
                argmax,
                soft_mask,
                final_bgr,
                final_width: w_up,
                final_height: h_up,
                inv_restored_bgr: inv_restored,
                mask_warped,
                detection: det,
                affine,
                timings: GfpganTimings {
                    detect: detect_d,
                    align: align_d,
                    gfpgan: gfpgan_d,
                    parsenet: parse_d,
                    paste: paste_d,
                },
            }),
            n_faces_detected,
        })
    }
}

/// RSS puncak proses ini (VmHWM, KiB) — untuk laporan waktu/RAM.
pub fn peak_rss_kib() -> Option<u64> {
    crate::peak_rss_kib()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_inverse_affine_extra_offset_is_conditional() {
        // Regresi Tahap 5 (G5-0d): facexlib hanya menambah extra_offset
        // bila upscale > 1 (face_restoration_helper.py:295-299).
        // Affine identitas -> invers identitas; skala + offset:
        //   upscale=1 -> translasi tetap 0 (Tahap 4: +0.5 = BUG).
        //   upscale=2 -> translasi +1.0 (0.5*2); skala 2x.
        //   upscale=4 -> translasi +2.0 (0.5*4); skala 4x.
        let ident = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let inv1 = paste_inverse_affine(&ident, 1);
        assert_eq!(inv1, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        let inv2 = paste_inverse_affine(&ident, 2);
        assert_eq!(inv2, [[2.0, 0.0, 1.0], [0.0, 2.0, 1.0]]);
        let inv4 = paste_inverse_affine(&ident, 4);
        assert_eq!(inv4, [[4.0, 0.0, 2.0], [0.0, 4.0, 2.0]]);
        // Affine non-trivial: translasi diskala upscale, lalu offset.
        // affine = skala 2 + translasi (10, -6); invers = skala 0.5 +
        // translasi (-5, 3); upscale=1 -> (-5, 3) tanpa offset tambahan.
        let aff = [[2.0, 0.0, 10.0], [0.0, 2.0, -6.0]];
        let inv = paste_inverse_affine(&aff, 1);
        assert!((inv[0][0] - 0.5).abs() < 1e-12);
        assert!((inv[0][2] + 5.0).abs() < 1e-12);
        assert!((inv[1][2] - 3.0).abs() < 1e-12);
        // upscale=2: skala 1.0, translasi (-10, 6) + offset (1, 1).
        let inv = paste_inverse_affine(&aff, 2);
        assert!((inv[0][0] - 1.0).abs() < 1e-12);
        assert!((inv[0][2] + 9.0).abs() < 1e-12);
        assert!((inv[1][2] - 7.0).abs() < 1e-12);
    }

    #[test]
    fn prior_box_count_matches_formula() {
        // Kartu 280x260 (W=280,H=260): step8: 33x35x2=2310; step16: 17x18x2=612;
        // step32: 9x9x2=162; total 3084.
        assert_eq!(prior_box(280, 260).len(), 3084);
        // 560x520 (SPEC §2.4): 65x70x2 + 33x35x2 + 17x18x2 = 12022.
        assert_eq!(prior_box(560, 520).len(), 12022);
    }

    #[test]
    fn decode_boxes_zero_loc_is_prior_center_size() {
        let priors = vec![[0.5f32, 0.5, 0.1, 0.2]];
        let loc = vec![[0f32; 4]];
        let b = decode_boxes(&loc, &priors);
        assert!((b[0][0] - 0.45).abs() < 1e-7);
        assert!((b[0][1] - 0.40).abs() < 1e-7);
        assert!((b[0][2] - 0.55).abs() < 1e-7);
        assert!((b[0][3] - 0.60).abs() < 1e-7);
    }

    #[test]
    fn nms_keeps_highest_and_drops_overlap() {
        let boxes = vec![
            [0f32, 0.0, 10.0, 10.0],
            [1.0, 1.0, 11.0, 11.0], // IoU ~0.68 > 0,4 -> ditekan
            [20.0, 20.0, 30.0, 30.0],
        ];
        let scores = vec![0.99f32, 0.98, 0.97];
        assert_eq!(nms_sorted(&boxes, &scores, 0.4), vec![0, 2]);
    }

    #[test]
    fn ls_affine_identity_and_scale() {
        let src = [
            [0.0, 0.0],
            [10.0, 0.0],
            [0.0, 10.0],
            [10.0, 10.0],
            [5.0, 5.0],
        ];
        let dst = src;
        let m = ls_partial_affine(&src, &dst);
        assert!((m[0][0] - 1.0).abs() < 1e-9);
        assert!(m[0][1].abs() < 1e-9);
        assert!(m[0][2].abs() < 1e-9);
        assert!((m[1][1] - 1.0).abs() < 1e-9);
        // Skala 2 + translasi (3, -4): dst = 2*src + (3,-4).
        let dst2: [[f64; 2]; 5] = src.map(|p| [2.0 * p[0] + 3.0, 2.0 * p[1] - 4.0]);
        let m2 = ls_partial_affine(&src, &dst2);
        assert!((m2[0][0] - 2.0).abs() < 1e-9);
        assert!((m2[0][2] - 3.0).abs() < 1e-9);
        assert!((m2[1][2] + 4.0).abs() < 1e-9);
    }

    #[test]
    fn warp_affine_identity_is_noop() {
        let mut src = vec![0u8; 4 * 3 * 3];
        for (i, v) in src.iter_mut().enumerate() {
            *v = (i % 251) as u8;
        }
        let ident = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let out = warp_affine_u8(&src, 4, 3, &ident, 4, 3, [0, 0, 0]);
        assert_eq!(out, src);
    }

    #[test]
    fn gaussian_kernel_sums_to_one_and_symmetric() {
        let k = gaussian_kernel_1d(101, 11.0);
        assert_eq!(k.len(), 101);
        let s: f64 = k.iter().sum();
        assert!((s - 1.0).abs() < 1e-12);
        for i in 0..50 {
            assert!((k[i] - k[100 - i]).abs() < 1e-15);
        }
    }

    #[test]
    fn normalize_and_tensor2img_roundtrip() {
        // BGR (0,128,255) -> normalize -> tensor2img harus kembali ~sama.
        let bgr = vec![0u8, 128, 255];
        let t = normalize_bgr_to_rgb_chw(&bgr, 1, 1);
        assert_eq!(t.len(), 3);
        let back = tensor2img_bgr(&t, 1, 1);
        assert_eq!(back, bgr);
        // tensor2img: clamp + round-half-even: 0,5/255 -> 0 atau 1?
        // x=0.0 -> (0+1)/2*255 = 127,5 -> round-half-even = 128.
        let img = tensor2img_bgr(&[0.0, 0.0, 0.0], 1, 1);
        assert_eq!(img, vec![128, 128, 128]);
    }

    #[test]
    fn resize_lanczos4_same_size_is_identity() {
        // Sinc bilangan bulat = 0 -> resize ukuran-sama harus identitas.
        let mut src = vec![0u8; 8 * 6 * 3];
        for (i, v) in src.iter_mut().enumerate() {
            *v = ((i * 37) % 256) as u8;
        }
        let out = resize_lanczos4_bgr(&src, 8, 6, 8, 6);
        assert_eq!(out, src);
    }

    #[test]
    fn eye_dist_filters_close_eyes() {
        let lm = [
            [0.0, 0.0],
            [3.0, 4.0],
            [0.0, 0.0],
            [0.0, 0.0],
            [0.0, 0.0],
        ];
        assert!((eye_dist(&lm) - 5.0).abs() < 1e-6);
    }
}

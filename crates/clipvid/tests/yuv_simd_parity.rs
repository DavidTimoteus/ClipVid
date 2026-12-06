//! Paritas YUV SIMD (§8.5): jalur konversi RGBA→YUV420 `accelerated`
//! (yuvutils-rs, BT.709 limited range, runtime SIMD dispatch) vs jalur
//! skalar `base` pada frame checkpoint Nyolong/Nenek.
//!
//! Gerbang: mean |diff| < 0,5 — diukur pada plane YUV mentah DAN pada
//! frame RGB hasil decode-balik (BT.709 limited), supaya angkanya
//! sebanding dengan ambang mean diff frame checkpoint. Waktu konversi
//! dicetak (median 5 run, frame 1080x1920) sebagai bukti percepatan;
//! bukan assert (waktu bervariasi antar mesin).
//!
//! Jalankan dengan `-- --nocapture` untuk melihat angka per frame.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use fframes::pix_fmt::{
    YuvMatrix, fill_yuv420_from_rgba_pixmap_accelerated, fill_yuv420_from_rgba_pixmap_base,
};

/// Frame checkpoint golden (tests/golden): 5 per klip, 1080x1920 RGB.
const CHECKPOINTS: [(&str, &str); 10] = [
    ("nyolong", "frame_0000.png"),
    ("nyolong", "frame_0300.png"),
    ("nyolong", "frame_0500.png"),
    ("nyolong", "frame_0800.png"),
    ("nyolong", "frame_1000.png"),
    ("nenek", "frame_0000.png"),
    ("nenek", "frame_0400.png"),
    ("nenek", "frame_0700.png"),
    ("nenek", "frame_1100.png"),
    ("nenek", "frame_1400.png"),
];

/// Linesize seperti AVFrame yuv420p ffmpeg untuk lebar 1080 (align 32).
const Y_LINESIZE: i32 = 1088;
const C_LINESIZE: i32 = 544;

fn golden_path(clip: &str, file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(clip)
        .join(file)
}

fn load_rgba(path: &PathBuf) -> (u32, u32, Vec<u8>) {
    let img = image::open(path).unwrap_or_else(|e| panic!("buka {}: {e}", path.display()));
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    (w, h, rgba.into_raw())
}

struct YuvPlanes {
    y: Vec<u8>,
    cb: Vec<u8>,
    cr: Vec<u8>,
}

fn convert(
    accelerated: bool,
    matrix: YuvMatrix,
    width: i32,
    height: i32,
    rgba: &[u8],
) -> YuvPlanes {
    // Buffer SEPANJANG PENUH linesize*rows (kontrak yuvutils-rs:
    // `chunks_exact(stride)` diam-diam melewatkan pasangan baris
    // terakhir bila slice sepanjang gaya FFmpeg `(rows-1)*stride+cols`).
    // Konverter skalar hanya memakai awal buffer, jadi panjang penuh
    // aman untuk kedua jalur.
    let y_len = (Y_LINESIZE * height) as usize;
    let (cw, ch) = ((width + 1) / 2, (height + 1) / 2);
    let c_len = (C_LINESIZE * ch) as usize;
    let _ = cw;
    let mut y = vec![0u8; y_len];
    let mut cb = vec![0u8; c_len];
    let mut cr = vec![0u8; c_len];
    let f = if accelerated {
        fill_yuv420_from_rgba_pixmap_accelerated
    } else {
        fill_yuv420_from_rgba_pixmap_base
    };
    unsafe {
        f(
            matrix,
            width,
            height,
            Y_LINESIZE,
            C_LINESIZE,
            C_LINESIZE,
            rgba,
            y.as_mut_ptr(),
            cb.as_mut_ptr(),
            cr.as_mut_ptr(),
        );
    }
    YuvPlanes { y, cb, cr }
}

fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let sum: u64 = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as u64)
        .sum();
    sum as f64 / a.len() as f64
}

/// Decode-balik YUV420 (BT.709 limited) ke RGB, chroma nearest 2x2 —
/// model yang sama dipakai pemain saat membaca stream bertag bt709.
/// Dipakai untuk mengukur mean diff pada tingkat frame, bukan plane.
fn yuv420_to_rgb_bt709_limited(planes: &YuvPlanes, width: usize, height: usize) -> Vec<u8> {
    // Bobot BT.709 limited range (kebalikan matriks fframes):
    // R = Y' + 1.5748 (Cr-128); G = Y' - 0.1873 (Cb-128) - 0.4681 (Cr-128);
    // B = Y' + 1.8556 (Cb-128), dengan Y' = (Y-16) * 255/219.
    let mut rgb = vec![0u8; width * height * 3];
    for row in 0..height {
        for col in 0..width {
            let y = planes.y[row * Y_LINESIZE as usize + col] as f64;
            let cb = planes.cb[(row / 2) * C_LINESIZE as usize + col / 2] as f64;
            let cr = planes.cr[(row / 2) * C_LINESIZE as usize + col / 2] as f64;
            let yp = (y - 16.0) * 255.0 / 219.0;
            let cbn = cb - 128.0;
            let crn = cr - 128.0;
            let o = (row * width + col) * 3;
            rgb[o] = (yp + 1.5748 * crn).round().clamp(0.0, 255.0) as u8;
            rgb[o + 1] = (yp - 0.1873 * cbn - 0.4681 * crn).round().clamp(0.0, 255.0) as u8;
            rgb[o + 2] = (yp + 1.8556 * cbn).round().clamp(0.0, 255.0) as u8;
        }
    }
    rgb
}

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// Tulis plane YUV420 rapat (tanpa padding linesize) untuk pemeriksaan
/// encode-decode ffmpeg: `ffmpeg -f rawvideo -pix_fmt yuv420p -s 1080x1920
/// -i <file>.yuv -c:v libx264 -pix_fmt yuv420p -color_primaries bt709
/// -color_trc bt709 -colorspace bt709 <file>.mp4`. Hanya untuk diagnosis
/// manual — bukan bagian gerbang (gerbang = tes paritas di atas).
#[test]
fn yuv_dump_planes_for_encode_check() {
    let out = PathBuf::from("/tmp/yuv-spike");
    std::fs::create_dir_all(&out).unwrap();
    for (clip, file) in CHECKPOINTS {
        let path = golden_path(clip, file);
        let (w, h, rgba) = load_rgba(&path);
        for (label, accelerated) in [("base", false), ("simd", true)] {
            let planes = convert(accelerated, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
            let mut tight = Vec::with_capacity((w * h + w * h / 2) as usize);
            for row in 0..h as usize {
                tight.extend_from_slice(
                    &planes.y[row * Y_LINESIZE as usize..row * Y_LINESIZE as usize + w as usize],
                );
            }
            for row in 0..(h as usize / 2) {
                tight.extend_from_slice(
                    &planes.cb
                        [row * C_LINESIZE as usize..row * C_LINESIZE as usize + w as usize / 2],
                );
            }
            for row in 0..(h as usize / 2) {
                tight.extend_from_slice(
                    &planes.cr
                        [row * C_LINESIZE as usize..row * C_LINESIZE as usize + w as usize / 2],
                );
            }
            let name = format!("{clip}_{}_{label}.yuv", file.replace(".png", ""));
            std::fs::write(out.join(name), tight).unwrap();
        }
    }
    println!("plane YUV420 rapat ditulis ke /tmp/yuv-spike/");
}

#[test]
fn yuv_simd_parity_nyolong_nenek() {
    let matrix = YuvMatrix::Bt709;
    let mut worst_plane = 0.0f64;
    let mut worst_frame = 0.0f64;
    let mut failures = Vec::new();
    for (clip, file) in CHECKPOINTS {
        let path = golden_path(clip, file);
        let (w, h, rgba) = load_rgba(&path);
        assert_eq!((w, h), (1080, 1920), "checkpoint harus 1080x1920");
        let base = convert(false, matrix, w as i32, h as i32, &rgba);
        let simd = convert(true, matrix, w as i32, h as i32, &rgba);
        let dy = mean_abs_diff(&base.y, &simd.y);
        let dcb = mean_abs_diff(&base.cb, &simd.cb);
        let dcr = mean_abs_diff(&base.cr, &simd.cr);
        let plane_max = dy.max(dcb).max(dcr);
        let rgb_base = yuv420_to_rgb_bt709_limited(&base, w as usize, h as usize);
        let rgb_simd = yuv420_to_rgb_bt709_limited(&simd, w as usize, h as usize);
        let frame_diff = mean_abs_diff(&rgb_base, &rgb_simd);
        worst_plane = worst_plane.max(plane_max);
        worst_frame = worst_frame.max(frame_diff);
        println!(
            "{clip}/{file}: mean|diff| Y={dy:.4} Cb={dcb:.4} Cr={dcr:.4} | frame RGB={frame_diff:.4}"
        );
        if plane_max >= 0.5 {
            failures.push(format!("{clip}/{file}: plane {plane_max:.4} >= 0,5"));
        }
        if frame_diff >= 0.5 {
            failures.push(format!("{clip}/{file}: frame {frame_diff:.4} >= 0,5"));
        }
    }
    println!("terburuk: plane {worst_plane:.4}, frame {worst_frame:.4} (ambang 0,5)");
    assert!(
        failures.is_empty(),
        "gerbang §8.5 gagal:\n{}",
        failures.join("\n")
    );
}

/// Waktu konversi skalar vs SIMD pada satu frame 1080x1920 (median 5 run).
#[test]
fn yuv_simd_timing_1080x1920() {
    let path = golden_path("nyolong", "frame_0300.png");
    let (w, h, rgba) = load_rgba(&path);
    // Pemanasan sekali (isi cache instruksi + deteksi SIMD runtime),
    // lalu tiap ronde bergantian urutan supaya tidak ada jalur yang
    // selalu dapat cache dingin/panas.
    let _ = convert(false, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
    let _ = convert(true, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
    let mut scalar = Vec::new();
    let mut simd = Vec::new();
    for round in 0..5 {
        if round % 2 == 0 {
            let t = Instant::now();
            let _ = convert(false, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
            scalar.push(t.elapsed());
            let t = Instant::now();
            let _ = convert(true, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
            simd.push(t.elapsed());
        } else {
            let t = Instant::now();
            let _ = convert(true, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
            simd.push(t.elapsed());
            let t = Instant::now();
            let _ = convert(false, YuvMatrix::Bt709, w as i32, h as i32, &rgba);
            scalar.push(t.elapsed());
        }
    }
    let s = median(scalar);
    let v = median(simd);
    println!(
        "waktu konversi 1080x1920 (median 5 run): skalar {s:?} vs SIMD {v:?} ({:.2}x)",
        s.as_secs_f64() / v.as_secs_f64()
    );
}

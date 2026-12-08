# Perbandingan Sistem — ClipVid vs HyperFrames vs Remotion

Dibuat 5 Des 2026, setelah Boss memberi GO ClipVid sebagai engine utama (23:09 WIB).
Semua angka dari pengukuran sendiri di VM (Fase 0–5c), bukan klaim upstream.

| Aspek | ClipVid (Rust) | HyperFrames | Remotion Studio |
|---|---|---|---|
| **Kecepatan render (klip nyata)** | **2,5–3,3× lebih cepat.** Nyolong: 254 dtk vs 695 dtk (2,73×). Jendela 10 dtk: 103 dtk vs 342 dtk (3,32×) | 695 dtk untuk Nyolong v5 (video-only, belum mix audio) | ~25 menit per klip |
| **Mesin** | Rust native, satu binary `clip` | Node + Chrome (headless) | React + Chrome, 18 tab |
| **Butuh Chrome?** | **Tidak** | Ya | Ya |
| **Gates audit** | **11/11 native Rust**, satu perintah `clip gates`, 0 detik Python | 11 gerbang Python (ffmpeg ~90% waktu) | Manual / sebagian |
| **Thumbnail** | **Rust end-to-end**, tanpa Python; SSIM 0,999 vs Python, audit 22/22 | Python (Real-ESRGAN + GFPGAN) | Manual |
| **Warna & audio** | Bt709 + 48 kHz, −14 LUFS tepat | Bt601 (warna lama, Δ luma ~2,7) | Tergantung setup |
| **Determinisme** | GFPGAN fixed-noise → bit-identik antar run | Non-deterministik (default) | — |
| **Satu perintah** | `clip` = render + gates + thumbnail | render.sh + skrip Python terpisah | Studio + render manual |
| **Kelemahan** | Build awal 51 menit (sekali saja); VFX per-hit sprite belum di-template | Lambat; overlay 21+ layer ≈ 2 fps | Paling lambat; Chrome berat |
| **Status** | ✅ **Engine utama (GO 23:09 WIB)** | Jalur lama / cadangan | Jalur lama / cadangan |

## Catatan jujur

- **"30× lebih cepat" itu stress test SVG** (99.000 lingkaran, GPU) — bukan workload klip. Angka jujur di klip nyata: **2,5–3,3×**.
- Kecepatan gates di Rust **bukan** karena Rust-nya — ~90% waktu suite adalah ffmpeg. Yang Rust beri: satu binary, satu perintah, hasil konsisten.
- ClipVid menang di kecepatan, otomatisasi, dan konsistensi. HyperFrames/Remotion tetap berguna sebagai **pembanding + cadangan** bila ClipVid bermasalah di satu klip.

## Sumber angka

- Fase 0: `fase0-trial/LAPORAN_FASE0.md` (102,9 vs 342,0 dtk)
- Fase 1: `fase1-prototype/LAPORAN_FASE1.md` (254,5 vs 695,4 dtk)
- Fase 5b: `fase5b-gates/LAPORAN_FASE5B.md` (gates −33%/−38%)
- Fase 5c Tahap 5: `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP5.md` (SSIM 0,999431/0,999240)
- Benchmark HyperFrames: `hiu-hyperframes/work/bench/benchmark-baseline.json`

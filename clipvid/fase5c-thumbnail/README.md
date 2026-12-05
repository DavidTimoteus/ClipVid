# Fase 5c Tahap 1 — Cutout u2net (Rust native via `ort` 1.16.3)

Port modul cutout thumbnail ClipVid dari rembg 2.0.87 (Python) ke Rust
native. Satu-satunya modul 5c Tahap 1: **u2net saja** (bukan Real-ESRGAN /
GFPGAN — itu tahap berikut).

## Verdict modul: ✅ GO

Gerbang GO (ditetapkan di awal, tidak dilonggarkan): mask Rust vs rembg
Python pada 3 gambar uji — **IoU ≥ 0,999 DAN mean|diff| ≤ 1,0** per gambar.

| Gambar uji | Ukuran | IoU | mean\|diff\| | max\|diff\| |
|---|---|---|---|---|
| Kartu v4 facecam (`face_crop_raw.png`) | 280×260 | 1,000000 | 0,016 | 1 |
| Cilukba facecam (`webcam_cand_701.5.png`) | 280×270 | 1,000000 | 0,0003 | 1 |
| Kartu frame 390 (`frame_390.png`) | 1280×720 | 1,000000 | 0,0000 | 1 |

Semua angka dari run asli 5 Des 2026 (lihat "Cara mereproduksi" di bawah).
Sisa selisih hanya ±1 level pada ≤1,6% piksel — artefak batas kuantisasi
u8 dari selisih mentah d0 ~2e-5 (lihat "Drift Lanczos").

## Waktu + RAM (3 run per gambar, VM 4 vCPU / 7,7 GiB)

| Gambar | Rust inferensi (mean) | Python `predict` (mean) | Rust peak RSS | Python peak RSS |
|---|---|---|---|---|
| Kartu facecam | 1,34 dtk | 1,83 dtk | ~435 MiB | ~815 MiB* |
| Cilukba facecam | 1,28 dtk | 2,02 dtk | ~435 MiB | ~1095 MiB* |
| Kartu frame | 1,24 dtk | 1,92 dtk | ~440 MiB | ~1100 MiB* |

\* RSS Python = puncak kumulatif proses baseline (3 gambar berurutan,
`ru_maxrss`); angka per gambar pertama 804–815 MiB. Rust = VmHWM per
proses CLI (1 gambar + load model). Load model Rust 0,29–0,80 dtk
(run pertama 0,80 dtk termasuk muat dylib; Python `new_session` 0,89 dtk).
Pre/post-processing Rust: ~7 ms (facecam) / ~26–32 ms + ~13 ms (frame
1280×720 — didominasi resize PIL 2 arah). Waktu bervariasi dengan beban
VM bersamaan (rentang inferensi Rust 1,16–1,95 dtk antar run).

## Yang direplikasi (persis, dari kode rembg)

- `rembg/sessions/base.py::normalize`: RGB → resize LANCZOS 320×320 →
  bagi max-piksel gambar (`/ max(np.max, 1e-6)`, BUKAN /255) → `(x-mean)/std`
  ImageNet (f64 → f32) → NCHW fp32. Unit test membuktikan nilai identik
  dengan Python sampai 1e-6.
- `rembg/sessions/u2net.py::predict`: ONNX, **output 0 saja** dari 7 output
  → min-max per gambar → `clip(0,1)*255` → uint8 truncasi → resize LANCZOS
  ke ukuran asli. Kasus tepi `ma == mi` → NaN → u8 0 (sama seperti numpy
  di x86-64; ada unit test-nya).
- Model: `rembg-venv/models/models/u2net/u2net.onnx`, md5
  `60024c5c889badc19c04ad937298a77b` = checksum resmi rembg (bukan re-export).
  Input graf `input.1`, `[1,3,320,320]` fp32, opset 11.

## Drift Lanczos — temuan utama

`image` crate Lanczos3 **≠** PIL LANCZOS. Iterasi 1 (crate `image`):
cilukba_facecam GAGAL (IoU 0,998637, mean|diff| 1,1485) sementara 2 gambar
lain lolos. Diagnosis per tahap (dump `--dump-pre320` / `--dump-raw`):

- Resize 320 PIL-vs-crate: mean|diff| 0,064, max 12, 6,15% piksel berubah.
- ORT Python (semua level optimasi graf) vs ORT Rust pada input tensor
  yang sama: mean|diff| raw d0 = 0,000001 — **model + runtime identik**.
- Jadi seluruh selisih berasal dari resize input; min-max (×255)
  menguatkannya menjadi mean|diff| mask 1,15.
- Thread ORT (1/2/4) TIDAK berpengaruh (mask identik sampai 6 desimal).

Iterasi 2: port setia Pillow 13.0.0 `Resample.c` ke Rust
(`src/pil_resize.rs`: koefisien `double`, kuantisasi fixed-point 22-bit,
akumulasi `1<<21 + Σ px·k`, `clip8` = clamp, dua pass u8). Hasil:
resize Rust vs PIL = **0 piksel berbeda** pada fixture + gambar nyata,
dan gerbang lolos 3/3 dengan margin besar (IoU 1,000000).

## `ort` 1.16.3 — catatan vendor

`ort` 1.16.0–1.16.3 **yanked** di crates.io (diketahui 5 Des 2026) —
cargo menolak memilihnya untuk resolusi baru. Keputusan Boss Q5 tetap
mem-pin 1.16.3 (stabil, bukan RC), jadi sumber crate di-vendor dari arsip
resmi crates.io ke `vendor/ort-1.16.3/` — SHA-256 terverifikasi cocok
dengan `cksum` sparse index:
`889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d`
(lihat `VENDOR.md`). Dipakai sebagai path dependency +
`default-features = false, features = ["load-dynamic"]` — tidak ada
download binary ORT 1.16 dari GitHub saat build.

Dylib ONNX Runtime dimuat runtime via `ORT_DYLIB_PATH` — dipakai yang
dari `rembg-venv` (1.32.0). `ort` 1.16.3 hanya panic bila minor dylib
< 16; 1.32 → warning saja, dan inferensi terbukti identik dengan
onnxruntime Python 1.32.0 sampai 2e-5 (raw d0). Bila suatu saat tersedia
dylib 1.16.x resmi, tinggal ganti `ORT_DYLIB_PATH` — tanpa ubah kode.

Batasan `ort` 1.16.3: **satu `Environment` per proses** (singleton).
`CutoutSession::new` hanya boleh dipanggil sekali per proses.

## Cara build + run

```sh
cd ~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail
export PATH="$HOME/.cargo/bin:$PATH"
export ORT_DYLIB_PATH="$HOME/workspace/motion-klip/rembg-venv/lib/python3.12/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0"

cargo build --release        # target dir SENDIRI di workdir ini
cargo test --release         # 7 unit test + 1 e2e (butuh model + ORT_DYLIB_PATH)

# Satu gambar -> mask PNG (stdout: waktu + RSS):
./target/release/cutout --input <gambar.png> --output <mask.png> [--threads 2]
# Flag diagnosis: --dump-pre320 <png> --dump-raw <f32-le-bin>
```

Tidak butuh ffmpeg / x264 / nasm / yasm / clang — crate ini tidak
me-link apa pun dari toolchain itu (build bersih tanpa instalasi).

## Cara mereproduksi gerbang

```sh
# 1. Baseline rembg (mask referensi; sudah tersimpan di tests/data/ref_*.png):
rembg-venv/bin/python scripts/baseline_rembg.py
# 2. Mask Rust (3 gambar uji) + bandingkan:
./target/release/cutout --input <gambar> --output /tmp/mask.png
rembg-venv/bin/python scripts/compare_masks.py tests/data/ref_<nama>.png /tmp/mask.png
#    exit 0 = PASS (IoU>=0.999 dan mean|diff|<=1.0)
# 3. Atau sekaligus lewat cargo test (e2e):
cargo test --release --test e2e_mask_parity -- --nocapture
```

## Struktur

- `src/lib.rs` — `CutoutSession`, `normalize_320`, `postprocess_mask`,
  `resize_320` / `resize_mask_back`, unit test (preprocessing vs nilai
  Python, min-max/truncasi, kasus tepi).
- `src/pil_resize.rs` — port Pillow 13.0.0 `Resample.c` (LANCZOS 8-bit)
  + unit test vs fixture Pillow (byte-identik).
- `src/bin/cutout.rs` — CLI `cutout`.
- `scripts/baseline_rembg.py` — baseline rembg asli + `tests/data/ref_*.png`.
- `scripts/compare_masks.py` — IoU + mean|diff| + gate PASS/FAIL.
- `scripts/make_resize_fixtures.py` — generator fixture resize.
- `tests/e2e_mask_parity.rs` — gerbang parity sebagai cargo test.
- `vendor/ort-1.16.3/` + `VENDOR.md` — sumber `ort` 1.16.3 terverifikasi.
- `Cargo.toml` / `Cargo.lock` — `ort` 1.16.3 (vendored), `ndarray` 0.15.6,
  `image` 0.25.10 (`default-features=false` + png/jpeg saja, pelajaran
  higiene 5e — tanpa rav1e/exr/webp/tiff).

## Tahap 2 — Upscale Real-ESRGAN x2plus (Rust native via `ort` 1.16.3)

Scaffold modul upscale selesai 5 Des 2026 (Tugas C). **Status: unit test
+ e2e HIJAU, termasuk gerbang parity vs torch: PSNR 92,23 dB (≥ 60 dB),
mean|diff| 0,0000, max|diff| 1** pada facecam Kartu 280×260 → 560×520
(referensi torch `/tmp/re2x_ref.png`, dibuat 5 Des 2026 dengan parameter
skrip kerja; bukan bit-identik — selisih maks 1 level, konsisten dengan
beda urutan reduksi fp32 ORT-vs-torch, jauh di bawah gerbang).

- `src/upscale.rs` — `UpscaleSession`, `preprocess`, `postprocess`,
  `tile_grid`, `paste_tile`, `mod_pad`, `reflect_pad_right_bottom`,
  `round_half_even`; 11 unit test (data sintetis, tanpa model).
- `src/bin/upscale.rs` — CLI `upscale` (RGB saja; alpha TIDAK ikut —
  skrip kerja meng-upscale alpha terpisah via PIL LANCZOS 2×).
- `tests/e2e_upscale_parity.rs` — SKIP jelas bila model belum ada;
  bila ada: ukuran output 2× + determinisme byte-identik + (bila
  `REALESRGAN_REF` diset) gerbang **PSNR ≥ 60 dB, mean|diff| ≤ 1,0**.
- Model: `models/RealESRGAN_x2plus.onnx` (67.075.983 B, md5
  `db3db41f8b2c2b784c91c922a21f69db`, opset 14, producer pytorch 2.15.0,
  input `input` [batch,3,height,width] dinamis, 1232 node, checker OK)
  — dibuat agen paralel dari `.pth` resmi (bukan unduhan komunitas).
- Yang direplikasi persis dari `realesrgan/utils.py` (0.3.0):
  preprocess `/255` + HWC→CHW (BGR→RGB Python membatalkan swap BGR
  skrip kerja, jadi RGB langsung = tensor model); `pre_pad=0`;
  mod-pad reflect kanan+bawah (scale=2 → mod 2; **scale=4 → TANPA
  mod-pad**, perilaku asli L100–103); grid `ceil(W/200)×ceil(H/200)`,
  pad 10 dijepit tepi, tempel hard-cut TANPA seam-blend; postprocess
  `clamp(0,1) → *255 → round-half-to-EVEN → u8` (bukan truncasi seperti
  cutout, bukan half-away seperti `f32::round`).
- Hasil ukur (facecam Kartu 280×260 → 560×520, 4 tile): load 0,3–0,9 dtk;
  inferensi 10–19 dtk (bervariasi beban VM); peak RSS ~299 MiB;
  dua run Rust byte-identik.
- Tidak ada crate baru (dependensi yang sudah ada saja); modul cutout,
  template, dan kode 5a/5b TIDAK diubah.

```sh
./target/release/upscale --input <gambar.png> --output <gambar-2x.png> [--tile 200] [--tile-pad 10]
# e2e (butuh models/RealESRGAN_x2plus.onnx + ORT_DYLIB_PATH):
cargo test --release --test e2e_upscale_parity -- --nocapture
# dengan gerbang parity vs referensi torch:
REALESRGAN_REF=/tmp/re2x_ref.png cargo test --release --test e2e_upscale_parity -- --nocapture
```

## Langkah berikut (untuk koordinator 5c)

1. Modul cutout DINYATAKAN GO — siap dipakai sebagai pengganti rembg
   u2net di pipeline thumbnail (tahap integrasi: `clip thumbnail` /
   builder memanggil modul ini; di luar tugas ini).
2. Catatan integrasi: mask Rust = alpha L 0–255 ukuran asli; pemakaian
   di builder sama seperti `remove()` rembg (alpha dipasang ke RGBA).
   Perilaku `ma == mi` (gambar kosong) = mask nol — sama seperti numpy.
3. Modul 5c berikut: Real-ESRGAN x2plus ONNX (export dulu dari `.pth`
   resmi — belum ada ONNX-nya di disk) lalu compositing, GFPGAN terakhir.
   Port PIL-resize di `src/pil_resize.rs` dapat dipakai ulang untuk
   resize alpha 2× (Real-ESRGAN) — drift yang sama mengintai di sana.

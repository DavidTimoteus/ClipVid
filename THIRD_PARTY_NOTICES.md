# THIRD_PARTY_NOTICES.md — Pemberitahuan Pihak Ketiga (ClipVid)

> Dokumen ini mencatat semua komponen pihak ketiga yang dipakai ClipVid —
> dependensi, model ONNX, font, dan aset — beserta lisensinya.
> Dibuat 6 Des 2026 sebagai tindak lanjut audit §5 (P0 — Lisensi).
> Setiap klaim di bawah ini diverifikasi dari sumber lokal (file di VM) atau
> sumber resmi upstream pada 6 Des 2026. Klaim yang TIDAK bisa diverifikasi
> ditandai jujur sebagai **belum terverifikasi** — jangan ditebak.
> Dokumen ini bukan nasihat hukum.

## 1. Lisensi proyek ini

ClipVid dilisensikan di bawah **GNU General Public License v3.0 or later
(GPL-3.0-or-later)** — lihat file `LICENSE` di root repo.

Alasan GPL (bukan MIT/Apache): binary `clip` terikat GPL karena memakai
`fframes` dengan fitur `libav-agree-gpl` + `h264` (encoder x264, GPL).
Selama fitur itu aktif, binary hasil build adalah karya turunan GPL dan
harus didistribusikan di bawah GPL-3.0-or-later.

### Implikasi GPL untuk binary `clip` (ringkas)

- Binary `clip` yang dibagikan/didistribusikan ke pihak lain **harus**
  disertai atau ditawari Corresponding Source lengkap (kode sumber ClipVid
  + skrip build) di bawah GPL-3.0, dan penerima berhak memakai,
  memodifikasi, dan mendistribusikan ulang di bawah GPL yang sama.
- Menjalankan binary untuk kebutuhan sendiri (mis. render klip channel
  sendiri) **bukan** distribusi — kewajiban GPL di atas aktif saat binary
  dibagikan ke pihak lain.
- Output video hasil render **bukan** karya turunan binary: klip yang
  dihasilkan bebas dipakai/dimonetisasi sesuai hak atas footage-nya
  sendiri; GPL mengikat programnya, bukan keluarannya.
- Melepas fitur `libav-agree-gpl`/`h264` (mis. ganti encoder non-GPL)
  adalah satu-satunya jalan bila suatu saat binary ingin keluar dari GPL —
  itu keputusan arsitektur, bukan sekadar ganti file LICENSE.

## 2. Dependensi Rust

### 2.1 fframes — v1.4.2, rev `779928ac`

- **Lisensi: MIT OR Apache-2.0** — terverifikasi dari `license` field di
  `fframes/Cargo.toml` (`license = "MIT OR Apache-2.0"`) dan teks MIT di
  `LICENSE.txt` (Copyright (c) 2025-2026 Dmitriy Kovalenko).
- **Upstream:** <https://github.com/dmtrkovalenko/fframes>
- **Versi yang dipakai:** v1.4.2, commit `779928ac7f6deee550cf30a6865b689a0186ad08`
  (`fix(webvtt): accept a leading byte-order mark (#293)`), checkout lokal
  `~/workspace/fframes-analysis/` (path dependency, bukan crates.io).
- **Catatan:** fframes dipakai dengan fitur `cli`, `captions`,
  `compile-time-svgtree`, `h264`, `libav-agree-gpl`, `build-portable`.
  Fitur `h264` + `libav-agree-gpl` inilah yang membuat binary `clip`
  terikat GPL (lihat §1).

### 2.2 ort — 1.16.3 (vendored, yanked)

> **CATATAN 7 Des 2026:** salinan vendor di `crates/clipvid-thumbnail/vendor/` DIHAPUS bersama
> modul thumbnail (pindah ke ThumbClip, mesin mandiri). Salinan di `fase5c-thumbnail/vendor/`
> tetap ada sebagai riwayat beku. Rencana migrasi ort 2.x kini urusan ThumbClip.

- **Lisensi: MIT/Apache-2.0** — terverifikasi dari `license` field di
  `vendor/ort-1.16.3/Cargo.toml` (`license = "MIT/Apache-2.0"`) di
  `fase5c-thumbnail/vendor/ort-1.16.3/`.
- **Status yanked:** `ort` 1.16.0–1.16.3 **yanked** di crates.io (diketahui
  5 Des 2026) — cargo menolak memilihnya untuk resolusi baru.
- **Sumber vendored:** arsip resmi crates.io
  `https://static.crates.io/crates/ort/ort-1.16.3.crate`,
  SHA-256 `889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d`
  (cocok dengan `cksum` entri 1.16.3 di sparse index crates.io —
  terverifikasi 5 Des 2026 dari `~/.cargo/registry/index/.../.cache/3/o/ort`).
  Isi di-unpack apa adanya ke `vendor/ort-1.16.3/` (tidak ada patch).
  Sumber: `fase5c-thumbnail/VENDOR.md`.
- **Pemakaian:** `Cargo.toml` memakai path dependency +
  `default-features = false` + `features = ["load-dynamic"]` — tidak ada
  download binary ORT 1.16 dari GitHub saat build; dylib dimuat runtime
  via `ORT_DYLIB_PATH`. Dylib ONNX Runtime itu sendiri **tidak ada di repo**;
  lisensinya tidak diverifikasi di sini.
- **Rencana migrasi:** migrasi ke **ort 2.x** (jalur stabil) kini diputuskan di ThumbClip,
  bukan di ClipVid. Keputusan Boss Q5 (pin 1.16.3) sudah tidak berlaku di ClipVid sejak
  modul thumbnail dipindah 7 Des 2026.

### 2.3 facexlib 0.3.0 (lingkungan Python, bukan dependensi Rust)

- **Lisensi: MIT** — terverifikasi dari
  <https://github.com/xinntao/facexlib/blob/master/LICENSE>
  (Copyright (c) 2020 Xintao Wang). Dipakai di `upscaler-venv` untuk
  pipeline GFPGAN/RetinaFace/ParseNet (Tahap 4, export ONNX).

## 3. Model ONNX (dipakai `fase5c-thumbnail/`)

Semua file ONNX di bawah ini di-export sendiri dari `.pth` resmi
(bukan ONNX komunitas yang diunduh) — lihat `fase5c-thumbnail/EXPORT.md`
dan `EXPORT_TAHAP4.md`. SHA-256 di bawah diukur ulang langsung dari disk
pada 6 Des 2026 dan cocok dengan laporan Tahap 2/Tahap 4.

| Model | File ONNX | Ukuran | SHA-256 | Opset / IR |
|---|---|---|---|---|
| Real-ESRGAN x2plus | `models/RealESRGAN_x2plus.onnx` | 67.075.983 B | `7be9134a164902c49c9e5a65278da9eb4abfbf2b0c7dd1221daec2748421da00` | 14 / 7 |
| GFPGANv1.4 | `models/GFPGANv1.4.onnx` | 340.357.338 B | `2caa3b376cbb9154bfe05245ac3de7c4c61c5af302078c409dce85c914a0dbe6` | 14 / 7 |
| RetinaFace ResNet50 | `models/retinaface_resnet50.onnx` | 109.111.446 B | `805e23f717542ef5de79c5b684cf292ec74eff5632a65a243dd14e9c6c0993c7` | 14 / 7 |
| ParseNet | `models/parsenet.onnx` | 85.337.384 B | `ee0b3149756233b10dd13bfb87633dadf4556ba52bd899a3354527d5af34fb12` | 14 / 7 |
| u2net | `rembg-venv/models/models/u2net/u2net.onnx` | 175.997.641 B | `8d10d2f3bb75ae3b6d527c77944fc5e7dcd94b29809d47a739a7a728a912b491` | 11 / 6 |
| u2net_human_seg | `rembg-venv/models/models/u2net_human_seg/u2net_human_seg.onnx` | 175.997.641 B | `01eb6a29a5c4d8edb30b56adad9bb3a2a0535338e480724a213e0acfd2d1c73c` | 11 / 6 |

Catatan: SHA-256 u2net di atas cocok dengan checksum resmi rembg
(md5 `60024c5c889badc19c04ad937298a77b` — artefak rilis resmi
danielgatis/rembg, bukan re-export). Sumber: `fase5-re-analysis/findings-b-onnx.md` §1.

**File model TIDAK ada di repo GitHub** (diabaikan `.gitignore`: `*.onnx`,
`*.pth`, `*.pt`, `*.safetensors`). Tabel SHA-256 di atas adalah bukti
asal-usulnya; unduh/export ulang dari sumber `.pth` resmi bila perlu.

### 3.1 u2net / u2net_human_seg — Apache License 2.0 ✅ terverifikasi

- Upstream: <https://github.com/xuebinqin/U-2-Net>, file `LICENSE`
  (Apache License 2.0). Terverifikasi 6 Des 2026 dari halaman LICENSE
  GitHub upstream.
- ONNX `u2net.onnx` yang dipakai adalah artefak rilis resmi rembg
  (proyek rembg sendiri MIT — <https://github.com/danielgatis/rembg>).

### 3.2 Real-ESRGAN x2plus — BSD 3-Clause ✅ terverifikasi

- Upstream: <https://github.com/xinntao/Real-ESRGAN>, file `LICENSE`
  (BSD 3-Clause, Copyright (c) 2021 Xintao Wang). Terverifikasi 6 Des 2026
  dari teks LICENSE upstream.
- `.pth` sumber: `upscaler-venv/models/RealESRGAN_x2plus.pth`
  (67.061.725 B, SHA-256 `49fafd45f8fd7aa8d31ab2a22d14d91b536c34494a5cfe31eb5d89c2fa266abb`).

### 3.3 GFPGAN v1.4 — Apache 2.0 (kode) ⚠️ bobot: BELUM TERVERIFIKASI untuk pemakaian komersial

- **Kode:** Apache License 2.0 — terverifikasi dari
  <https://github.com/TencentARC/GFPGAN/blob/master/LICENSE>
  (Copyright (C) 2021 THL A29 Limited, Tencent).
- **Bobot `GFPGANv1.4.pth` → ONNX: belum terverifikasi — cek sebelum
  pemakaian komersial.** Alasan jujur: file LICENSE GFPGAN sendiri
  mencantumkan komponen pihak ketiga di dalam GFPGAN, yaitu
  **StyleGAN2** (lisensi NVIDIA — klausul §3.3 membatasi pemakaian hanya
  untuk non-komersial/riset) dan **DFDNet** (CC BY-NC-SA 4.0 —
  non-komersial). GFPGANv1.4 diturunkan dari arsitektur StyleGAN2,
  sehingga status lisensi bobotnya tidak bisa disimpulkan "Apache 2.0"
  begitu saja. Jangan pakai bobot ini untuk produk komersial sebelum ada
  kepastian tertulis.
- `.pth` sumber: `upscaler-venv/models/GFPGANv1.4.pth` (348.632.874 B).

### 3.4 RetinaFace ResNet50 — kode MIT, bobot NON-KOMERSIAL (riset saja) ⚠️

- **Kode:** MIT — InsightFace merilis kodenya di bawah MIT
  (<https://github.com/deepinsight/insightface>).
- **Bobot `detection_Resnet50_Final.pth` → ONNX: hanya untuk riset
  non-komersial.** README InsightFace menyatakan: *"The code of
  InsightFace is released under the MIT License… The training data…
  (and the models trained with these data) are available for
  non-commercial research purposes only."* Terverifikasi 6 Des 2026 dari
  README upstream (arsip 2023-06-03 + dokumentasi 2026).
- Bobot ini dipakai ClipVid via distribusi GFPGAN/facexlib (bukan unduhan
  langsung InsightFace) — tapi kebijakan non-komersial InsightFace tetap
  berlaku untuk bobotnya. **Cek sebelum pemakaian komersial.**

### 3.5 ParseNet (BiSeNet face parsing) — MIT ✅ terverifikasi

- Upstream: <https://github.com/zllrunning/face-parsing.PyTorch>
  (BiSeNet untuk face parsing, 19 kelas CelebAMask-HQ). Repo upstream
  mencantumkan **MIT License** dan file `LICENSE` di root repo.
  Terverifikasi 6 Des 2026 dari metadata lisensi repo GitHub upstream.
- Bobot `parsing_parsenet.pth` didistribusikan lewat facexlib (MIT, §2.3)
  dan dipakai apa adanya.

## 4. Font

### 4.1 Kanit — SIL Open Font License 1.1 ✅ terverifikasi

- Upstream: <https://github.com/google/fonts/tree/main/ofl/kanit>
  (`OFL.txt`, Copyright 2020 The Kanit Project Authors).
  Terverifikasi 6 Des 2026 dari teks OFL upstream.

### 4.2 Anton — SIL Open Font License 1.1 ✅ terverifikasi

- Upstream: <https://github.com/google/fonts/tree/main/ofl/anton>
  (`OFL.txt`, Copyright 2020 The Anton Project Authors).
  Terverifikasi 6 Des 2026 dari teks OFL upstream.

Catatan OFL: font boleh dipakai, di-embed, dan dibundel dengan software
apa pun (termasuk komersial), asal tidak dijual sendiri dan lisensi OFL
tetap disertakan; dokumen yang dibuat dengan font tidak terikat OFL.

## 5. Aset channel (bukan open source)

- **Watermark, outro, dan aset grafis channel: All rights reserved —
  milik channel @kacaunk, tidak di repo.** File-file ini (`watermark_*.png`,
  `grain.png`, outro video) sengaja diabaikan `.gitignore` dan tidak
  didistribusikan bersama ClipVid.

## 6. Ringkasan status verifikasi (6 Des 2026)

| Komponen | Lisensi yang dicantumkan | Status |
|---|---|---|
| ClipVid (proyek ini) | GPL-3.0-or-later | ✅ teks LICENSE = teks resmi GNU GPL-3.0 (674 baris, 35.149 B, SHA-256 `3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986`) |
| fframes v1.4.2 | MIT OR Apache-2.0 | ✅ Cargo.toml + LICENSE.txt lokal |
| ort 1.16.3 (vendored) | MIT/Apache-2.0 | ✅ Cargo.toml vendored + SHA-256 arsip crates.io |
| facexlib 0.3.0 | MIT | ✅ LICENSE upstream |
| u2net / u2net_human_seg | Apache-2.0 | ✅ LICENSE upstream + SHA-256 lokal cocok rembg |
| Real-ESRGAN x2plus | BSD-3-Clause | ✅ LICENSE upstream + SHA-256 lokal |
| GFPGAN v1.4 (kode) | Apache-2.0 | ✅ LICENSE upstream |
| GFPGAN v1.4 (bobot) | — | ⚠️ **belum terverifikasi** — komponen StyleGAN2 (NVIDIA, non-komersial) + DFDNet (CC BY-NC-SA 4.0) tercantum di LICENSE GFPGAN; cek sebelum pemakaian komersial |
| RetinaFace ResNet50 (bobot) | Non-komersial (riset saja) | ⚠️ kode MIT, bobot non-komersial per README InsightFace; cek sebelum pemakaian komersial |
| ParseNet | MIT | ✅ LICENSE upstream (face-parsing.PyTorch) |
| Kanit, Anton | SIL OFL 1.1 | ✅ OFL.txt upstream (google/fonts) |
| Aset channel | All rights reserved | ✅ milik @kacaunk, tidak di repo |

Perubahan lisensi upstream setelah tanggal ini tidak tercermin di sini —
periksa ulang sebelum rilis/distribusi binary baru.

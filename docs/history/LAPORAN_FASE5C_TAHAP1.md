# LAPORAN FASE 5c TAHAP 1 — Fondasi thumbnail native + modul cutout u2net

**Status: ✅ TAHAP 1 SELESAI.** Fondasi 5c terbangun (referensi GO + inventaris model + baseline fixed-noise) dan modul pertama — cutout u2net → Rust native — **GO** (parity lolos 3/3, `cargo test` hijau). Tidak ada push GitHub, simpan Drive, upload YouTube, atau kontak Boss.
**Tanggal:** 5 Des 2026. **Workdir:** `fase5c-thumbnail/`. **Koordinator:** verifikasi first-hand atas semua klaim tiga tugas (md5 + rerun test + baca file hasil).
**Rencana:** `../RENCANA-FASE5-FULL-RUST.md` §6 Fase 5c + §4.3 + §8 (Q1–Q6) + §11.1(b). **Keputusan Boss yang mengikat:** Q3 GFPGAN tetap dipakai (drop hanya bila alternatif JAUH lebih baik + bukti uji buta); Q4 ONNX komunitas BOLEH (SHA-256 tercatat); Q5 `ort` 1.16.3 stabil, bukan RC.

---

## 1. Ringkasan eksekutif

| Item Tahap 1 | Verdict | Bukti |
|---|---|---|
| RENCANA §6 diperbarui (5b SELESAI, 5c Tahap 1 dimulai) | ✅ | RENCANA baris 148 + 152 (dicek koordinator) |
| Referensi GO lokal = Kartu v4 | ✅ | 9:16 + 3:4 md5 cocok persis; 16:9 v4 TIDAK ada |
| Inventaris model (.pth + ONNX) | ✅ | 7 model ada, SHA-256 cocok findings-b §1 |
| ONNX RE/GFPGAN/RetinaFace/ParseNet | ⚠️ HILANG | Tidak ada rilis resmi — jalur = export sendiri dari .pth |
| Baseline GFPGAN fixed-noise | ✅ TERBUKTI | Default PSNR 56,31 dB; fixed-noise bit-identik (md5 sama) |
| Modul cutout u2net → Rust (`ort` 1.16.3) | ✅ GO | IoU 1,000000 3/3; mean\|diff\| ≤ 0,016; `cargo test` 7+1 hijau (rerun koordinator) |

---

## 2. Tugas A — RENCANA + referensi + inventaris model

### 2.1 RENCANA §6 (dicek koordinator dari file)
- Fase 5b: **Status SELESAI — GO 5 Des ~17:26 WIB**, binary md5 `e8c0469b…`, gates 11/11 native, fallback 0, `cargo test` 42/42.
- Fase 5c: **Status TAHAP 1 DIMULAI 5 Des ~17:27 WIB** + ringkasan verifikasi Kartu v4 + inventaris model.

### 2.2 Referensi GO lokal — Kartu v4 (md5 diukur koordinator sendiri)

| Format | Path | Ukuran | md5 terukur | md5 LAPORAN_FASE5A.md |
|---|---|---|---|---|
| 9:16 | `kartu-rahasia/out/thumbnail_9x16_v4.png` | 1.497.312 B | `2e7ad1e53ad06bc0d16d8cc5c945e704` | ✅ cocok |
| 3:4 | `kartu-rahasia/out/thumbnail_3x4_v4.png` | 1.085.362 B | `d4d30bdbf78d8c9d7d55ca9f5ae4c882` | ✅ cocok |
| 16:9 | — | — | — | ⚠️ v4 TIDAK PERNAH dibuat (hanya v1/v2 di `kartu-rahasia/out/`) |

Kartu v4 siap sebagai referensi GO lokal 5c (menggantikan Bayi Alien v22 yang hanya ada di Drive). Catatan: gerbang GO 5c per format 16:9 belum punya referensi v4 — bila 16:9 diuji nanti, pakai v2 atau buat v4 dulu.

### 2.3 Inventaris model (md5 + SHA-256 terukur, cocok findings-b §1)

| Model | Path (relatif `~/workspace/motion-klip/`) | Ukuran | md5 | Status |
|---|---|---|---|---|
| u2net.onnx | `rembg-venv/models/models/u2net/u2net.onnx` | 175.997.641 B | `60024c5c…937298a77b` | ✅ ADA — checksum resmi rembg |
| RealESRGAN_x2plus.pth | `upscaler-venv/models/RealESRGAN_x2plus.pth` | 67.061.725 B | `f2a8176b…dfebbf2c7` | ✅ ADA (.pth resmi xinntao v0.1.0) |
| RealESRGAN_x4plus.pth | `upscaler-venv/models/RealESRGAN_x4plus.pth` | 67.040.989 B | `99ec365d…a24f44ca` | ✅ ADA (.pth resmi xinntao v0.1.0) |
| GFPGANv1.4.pth | `upscaler-venv/models/GFPGANv1.4.pth` | 348.632.874 B | `94d73507…47bc44f8` | ✅ ADA (.pth resmi TencentARC) |
| RetinaFace | `upscaler-venv/work/gfpgan/weights/detection_Resnet50_Final.pth` | 109.497.761 B | `bce939bc…932e56e` | ✅ ADA (.pth facexlib/GFPGANer) |
| ParseNet | `upscaler-venv/work/gfpgan/weights/parsing_parsenet.pth` | 85.331.193 B | `33d99568…a28496` | ✅ ADA (.pth facexlib/GFPGANer) |
| YuNet | `clip-prep/models/face_detection_yunet_2023mar.onnx` | 232.589 B | `4ae92eeb…38b8167` | ✅ ADA (clip-prep, bukan thumbnail) |

### 2.4 Kekurangan jujur — ONNX hasil export TIDAK ada di disk
`find` di seluruh `~/workspace/motion-klip` kosong untuk `*realesrgan*.onnx` / `*gfpgan*.onnx` / `*retinaface*.onnx` / `*parsenet*.onnx`. **Tidak ada unduhan dilakukan — sengaja dan benar:** repo resmi xinntao/Real-ESRGAN hanya merilis `.pth` (+ script konversi `scripts/pytorch2onnx.py`), begitu pula TencentARC/GFPGAN; ONNX yang beredar (Hugging Face: moonbox-dev, rippertnt, wide-video, liangmu261004) adalah komunitas/mirror pihak ketiga. Q4 Boss memang membolehkan ONNX komunitas (SHA-256 tercatat), tapi keputusan provenance itu masih terbuka per findings-b §8 butir 4 — dan untuk Tahap 1 ini, **jalur yang benar adalah export ONNX sendiri dari `.pth` resmi yang sudah ada di disk**. Itu pekerjaan Tahap 2 (Real-ESRGAN dulu), bukan kekurangan Tahap 1.

---

## 3. Tugas B — Baseline GFPGAN fixed-noise ✅ TERBUKTI

Klaim RE (5 Des) direproduksi independen pada wajah nyata yang BERBEDA (facecam Kartu v4, bukan cutout Cilukba): default non-deterministik, `randomize_noise=False` bit-identik.

| Perbandingan (512×512, 2 run) | max\|diff\| | mean\|diff\| | % piksel berubah | PSNR |
|---|---|---|---|---|
| (a) Default run1 vs run2 | 9,0 | 0,138 | 28,55% | **56,31 dB** |
| (b) Fixed-noise run1 vs run2 | **0,0** | 0,000 | 0,00% | **inf** |
| Cross-check A1 vs B1 | 8,0 | 0,137 | 28,44% | 56,37 dB |

Bukti byte-level (dicek koordinator): `run_b1_fixednoise.png == run_b2_fixednoise.png == md5 07caa0241902046e58886cd26571b5fa`; A1/A2 md5 berbeda (`33013ec4…` vs `3a5012fc…`). Angka (a) dalam toleransi tugas (PSNR 40–70 dB, max\|diff\| 1–20) — tidak identik dengan RE (6,0 / 19,30% / 54,80 dB) karena input wajah berbeda, tapi orde + kesimpulan sama. File: `/tmp/gfpgan-fixed-noise/` (`exp_fixed_noise.py`, `results.json`, 4 PNG output).

**Dua temuan metode penting (wajib diingat harness parity nanti):**
1. `GFPGANer.enhance()` di gfpgan 1.3.8 **TIDAK punya parameter `randomize_noise`** — ia selalu memanggil forward dengan default `randomize_noise=True`. Fixed-noise hanya bisa dicapai dengan mem-patch forward di level instance atau memanggil forward langsung (seperti yang dilakukan RE + eksperimen ini — 2 panggilan forward tercatat menerima `False`). Jangan asumsikan ada parameter `enhance(..., randomize_noise=False)`.
2. Dengan `has_aligned=True`, `enhance()` mengembalikan `restored_img=None`; wajah hasil restore ada di `restored_faces[0]`.
3. Implikasi gerbang: **parity GFPGAN WAJIB fixed-noise** — baseline satu run acak punya lantai PSNR ~56 dB, jadi gerbang PSNR ≥ 60 dB mustahil dipenuhi tanpa fix. Model: GFPGANv1.4.pth (sha256 cocok RE §1); 15 buffer noise (`noise0…noise14`) terkonfirmasi ada. Waktu: init 4,1 dtk; tiap run 8,0–10,2 dtk; RAM puncak 1.703 MiB (lebih cepat dari RE 17,5 dtk — beban mesin berbeda saat run).

---

## 4. Tugas C — Modul cutout u2net → Rust native ✅ GO

**Gerbang GO (ditetapkan di awal, tidak dilonggarkan): IoU ≥ 0,999 DAN mean|diff| ≤ 1,0 per gambar — lolos 3/3 dengan margin besar.**

| Gambar uji | Ukuran | IoU | mean\|diff\| | max\|diff\| |
|---|---|---|---|---|
| Kartu v4 facecam (`face_crop_raw.png`) | 280×260 | **1,000000** | **0,016** | 1 |
| Cilukba facecam (`webcam_cand_701.5.png`) | 280×270 | **1,000000** | **0,0003** | 1 |
| Kartu frame 390 (`frame_390.png`) | 1280×720 | **1,000000** | **0,0000** | 1 |

Waktu + RAM (3 run/gambar, VM 4 vCPU): Rust inferensi 1,24–1,34 dtk vs Python rembg `predict` 1,83–2,02 dtk; Rust peak RSS ~435–440 MiB vs Python ~815–1.100 MiB (catatan jujur: RSS Python = puncak kumulatif proses baseline 3 gambar, Rust = VmHWM per proses CLI 1 gambar — tidak apel-ke-apel penuh, tapi orde-nya jelas). Load model Rust 0,29–0,80 dtk (Python `new_session` 0,89 dtk). Rust bit-identik antar run (max\|diff\| 0, 2 run).

### 4.1 Dua iterasi — temuan utama: drift Lanczos
- **Iterasi 1** (`image` Lanczos3): Cilukba **GAGAL** (IoU 0,998637, mean\|diff\| 1,1485), 2 gambar lain lolos. Diagnosis per tahap: resize 320 PIL-vs-crate mean\|diff\| 0,064, max 12, 6,15% piksel berubah; sementara ORT Python vs ORT Rust pada tensor input yang sama = mean\|diff\| raw d0 **0,000001** (model + runtime identik; level optimasi graf tidak berpengaruh). Seluruh selisih berasal dari resize; min-max (×255) menguatkannya jadi 1,15. Thread ORT (1/2/4) tidak berpengaruh.
- **Iterasi 2**: port setia Pillow 13.0.0 `Resample.c` ke Rust (`src/pil_resize.rs`: koefisien `double`, kuantisasi fixed-point 22-bit, akumulasi `1<<21 + Σ px·k`, `clip8` = clamp, dua pass u8). Hasil: resize Rust vs PIL = **0 piksel berbeda** (fixture + gambar nyata), gerbang lolos 3/3.
- Sisa selisih hanya ±1 level pada ≤1,6% piksel — artefak batas kuantisasi u8 dari selisih mentah d0 ~2e-5, tidak bisa dihilangkan tanpa ORT yang bit-identik; jauh di bawah gerbang. **Port PIL-resize ini dapat dipakai ulang untuk resize alpha 2× di Real-ESRGAN (drift yang sama mengintai di sana).**

### 4.2 Replikasi persis + temuan lain
- Normalisasi max-gambar (bukan /255 — ada unit test jebakan gambar gelap), output 0 saja dari 7 output, min-max per gambar, uint8 truncasi, kasus tepi `ma==mi` → mask 0 (sama seperti numpy).
- `cargo test --release`: **7 unit test + 1 e2e parity hijau — koordinator rerun sendiri (e2e 5,47 dtk).**
- `image` 0.25.10 `default-features=false` + png/jpeg saja — `cargo tree` memastikan **tanpa rav1e/avif/exr** (higiene 5e dijaga).
- Model terverifikasi: `rembg-venv/models/models/u2net/u2net.onnx`, md5 `60024c5c…` = checksum resmi rembg. Tidak ada unduhan model. Tidak butuh ffmpeg/x264/nasm/yasm/clang.
- Tidak ada kode ClipVid/template/fase5a/5b yang diubah.

### 4.3 ⚠️ Temuan penting — `ort` 1.16.3 di-YANK dari crates.io
Saat `cargo fetch`, cargo menolak memilih `ort` 1.16.0–1.16.3: **versi-versi itu yanked di crates.io** (diketahui 5 Des 2026). Keputusan Boss Q5 mem-pin 1.16.3 stabil (bukan RC 2.0) tetap dipertahankan dengan **mem-vendor sumber crate dari arsip resmi crates.io** — SHA-256 `889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d` terverifikasi cocok dengan `cksum` entri 1.16.3 di sparse index (`VENDOR.md`); dipakai sebagai path dependency + `default-features=false, features=["load-dynamic"]` (tanpa download binary ORT 1.16 dari GitHub). Ini menjaga keputusan Boss, tapi **catatan pemeliharaan**: 1.16.3 yanked berarti tidak ada update keamanan/bugfix lewat jalur normal — bila suatu hari vendor ini bermasalah, opsinya (a) pindah ke `ort` 2.x stabil (bila sudah rilis stabil — saat ini masih RC), atau (b) tetap vendor. Keputusan itu untuk nanti, bukan Tahap 1.
- **Spike S-3.1 TERJAWAB:** `ort` 1.16.3 jalan dengan `libonnxruntime.so` 1.32.0 dari `rembg-venv` — `ort` 1.16.3 hanya panic bila minor dylib < 16; 1.32 → warning saja, inferensi terbukti identik dengan onnxruntime Python 1.32.0 sampai 2e-5 (raw d0). Bila ada dylib 1.16.x resmi, tinggal ganti `ORT_DYLIB_PATH`, tanpa ubah kode.

### 4.4 Deliverable modul (workdir `fase5c-thumbnail/`)
- `src/lib.rs` — `CutoutSession`, preprocessing/postprocessing, unit test
- `src/pil_resize.rs` — port Pillow `Resample.c`
- `src/bin/cutout.rs` — CLI `cutout`
- `README.md` — cara build/run/reproduksi gerbang + tabel hasil
- `VENDOR.md` + `vendor/ort-1.16.3/` — sumber `ort` 1.16.3 terverifikasi
- `scripts/` — `baseline_rembg.py`, `compare_masks.py`, `make_resize_fixtures.py`
- `tests/e2e_mask_parity.rs` + `tests/data/` — mask referensi rembg + fixture resize Pillow
- `Cargo.toml` / `Cargo.lock` — `ort` 1.16.3 (vendored), `ndarray` 0.15.6, `image` 0.25.10
- Build/run: `export ORT_DYLIB_PATH=~/workspace/motion-klip/rembg-venv/lib/python3.12/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0` lalu `cargo build --release` / `cargo test --release` / `./target/release/cutout --input <gambar> --output <mask.png>`

---

## 5. Catatan jujur + batasan Tahap 1

1. **ONNX Real-ESRGAN/GFPGAN/RetinaFace/ParseNet belum ada** — export dari `.pth` resmi adalah pekerjaan Tahap 2. Tanpa itu, modul (ii)–(iv) belum bisa dimulai.
2. **16:9 v4 Kartu tidak ada** — gerbang GO 5c per format 16:9 belum punya referensi.
3. **`ort` 1.16.3 yanked** (lihat §4.3) — keputusan Boss dipertahankan via vendoring; risiko pemeliharaan dicatat, bukan disembunyikan.
4. **Sisa selisih mask ±1 level** (≤1,6% piksel) — artefak kuantisasi u8, di bawah gerbang dengan margin besar, tapi bukan nol mutlak.
5. **Perbandingan RSS Rust-vs-Python tidak apel-ke-apel penuh** (metode ukur berbeda, lihat §4) — klaim kecepatan yang kuat adalah waktu inferensi (1,24–1,34 vs 1,83–2,02 dtk), bukan RAM.
6. **Waktu inferensi bervariasi dengan beban VM bersamaan** — angka Tahap 1 indikatif, bukan benchmark ketat.
7. Selama Tahap 1, toolchain apt sempat dicek di awal (nasm/yasm/clang ada; cargo 1.100.1) — tidak ada insiden hilang kali ini; modul cutout tidak butuh ffmpeg/x264.

---

## 6. Langkah berikut (Tahap 2 — di luar laporan ini)

1. **Export Real-ESRGAN x2plus → ONNX dari `.pth` resmi** (script konversi resmi xinntao `scripts/pytorch2onnx.py` atau `torch.onnx.export` setara) + ukur PSNR ONNX-vs-torch (gerbang: PSNR ≥ 60 dB) + waktu/RAM inferensi ORT di VM ini. Baru setelah itu modul (ii) bisa di-port.
2. **Modul (iii) compositing non-AI** — kertas/arc/teks/grid vs builder Python (SSIM/PSNR) + `thumbnail.json` generik (field dari LAPORAN_FASE5A.md; `FACE_T` tidak ada).
3. **GFPGAN terakhir** — export ONNX GFPGAN + RetinaFace + ParseNet dari `.pth` resmi; pipeline deteksi+align+paste-back (mask ParseNet, bukan kotak); parity WAJIB fixed-noise (baseline §3 sudah terbukti); `enhance()` tidak mengekspos flag noise — harness harus patch forward / panggil forward langsung.
4. **Integrasi cutout ke `clip thumbnail`** — mask Rust = alpha L 0–255 ukuran asli, pemakaian sama seperti `remove()` rembg (di luar Tahap 1; perlu diputuskan apakah integrasi menunggu Real-ESRGAN atau jalan dulu untuk cutout saja).
5. **Keputusan terbuka untuk Boss (bukan Tahap 1):** provenance ONNX komunitas vs export-sendiri (Tahap 2 memakai export-sendiri, jadi tidak mendesak); nasib `ort` 1.16.3 yanked bila vendor bermasalah (lihat §4.3).

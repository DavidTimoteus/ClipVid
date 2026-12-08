# LAPORAN FASE 5c TAHAP 5 — Integrasi thumbnail native ke `clip thumbnail`

**Status: ✅ TAHAP 5 SELESAI — verdict GO.** Satu perintah `clip thumbnail --spec thumbnail_kartu_v4_native.json` kini menjalankan pipeline Rust end-to-end (cutout → Real-ESRGAN 2× → GFPGAN → compositing), tanpa satu pun proses Python. Rebuild Kartu v4 9:16 + 3:4 lolos semua gerbang integrasi. Semua modul 5c kini native Rust DAN terintegrasi; yang tersisa dari 5c hanya uji buta Boss (gerbang GO §4.3 — disiapkan paketnya, verdict TIDAK diminta di tahap ini).
**Tanggal:** 5 Des 2026. **Workdir:** `fase5c-thumbnail/`. **Koordinator:** verifikasi first-hand atas semua klaim tiga tugas (md5 + PSNR/SSIM saya hitung sendiri dari PNG di disk + re-run `clip thumbnail` sendiri + `cargo test` saya rerun sendiri), bukan hanya dari laporan anak.
**Rencana:** `../RENCANA-FASE5-FULL-RUST.md` §6 Fase 5c + §4.3 + §8 (Q3/Q4/Q5). Tidak ada kontak Boss, push GitHub, simpan Drive, atau upload YouTube.

---

## 1. Ringkasan eksekutif

| Item Tahap 5 | Verdict | Bukti |
|---|---|---|
| Desain integrasi (SPEC_TAHAP5.md) | ✅ | 933 baris, md5 `84cafedc…` (saya cek) |
| Implementasi integrasi end-to-end | ✅ GO | Semua gerbang G5-0a–G5-8 LOLOS dari run asli |
| Harness ukur + audit + paket uji buta | ✅ | Tervalidasi; paket final DIBANGUN koordinator |
| Rebuild Kartu v4 9:16 + 3:4 | ✅ GO | PSNR 55,51 / 54,16 dB, SSIM 0,999431 / 0,999240, audit 22/22 (saya ukur sendiri) |
| Zero Python | ✅ | Sabotase `python`=/bin/false → exit 0, md5 identik (run-report.json saya baca) |
| Determinisme | ✅ | Re-run `clip` oleh koordinator: md5 IDENTIK |
| `cargo test --release` | ✅ | fase5c 73/73 + wrapper 20/20 (saya rerun sendiri) |
| RENCANA §6 diperbarui | ✅ | Tahap 5 SELESAI GO, uji buta berikutnya |

**Gerbang GO integrasi (ditetapkan di awal, tidak dilonggarkan):** rebuild Kartu v4 9:16 + 3:4 end-to-end tanpa satu pun proses Python — SSIM ≥ 0,98 + PSNR ≥ 35 dB per format + audit 22/22 + determinisme 2 run piksel-identik + `cargo test` hijau — **lolos semua, dengan margin ~20 dB / ~0,019**. Target ambisius bit-identik TIDAK tercapai end-to-end (54–55 dB, dalam prediksi SPEC A4 40–65 dB) — itu BUKAN kegagalan: gerbang mengikatnya §4.3, dan penyebabnya teridentifikasi (lihat §5).

---

## 2. Tugas A — Desain integrasi (agen cfe3f61a)

**Deliverable:** `SPEC_TAHAP5.md` (933 baris, md5 `84cafedcb60d478824e2337933f026d9` — saya cek sendiri) + Lampiran A (12 butir BELUM DIKETAHUI) + Lampiran B (diff `thumbnail_kartu_v4_native.json`) + Lampiran C (20+ sumber dengan nomor baris). Konvensi FAKTA / INFERENSI / BELUM DIKETAHUI seperti SPEC_TAHAP3/4. Tidak ada kode diubah.

### 2.1 Keputusan seam: (a) subprocess 4 binary Rust native
`wrapper.rs::run_thumbnail` memanggil `cutout`, `upscale`, `gfpgan`, `thumbnail` (binary `fase5c-thumbnail`) berurutan bila `upscale.mode == "native"`. Opsi (b) in-process **DITOLAK** — alasan penentu: singleton `ort::Environment` (ketiga sesi membangun Environment sendiri: `lib.rs:168`, `upscale.rs:430`, `gfpgan.rs:649`); menyeret ort-vendored + freetype + rustybuzz ke binary `clip` (fframes, build 51 menit, target bersama, LTO dilarang) berisiko menginvalidasi binary GO 5a; jalur Python tetap utuh sebagai fallback. CLI `clip thumbnail` TIDAK berubah — tetap `--spec` saja; pemilihan native lewat field spec `upscale.mode` (`"pinned"` default / `"native"`). Jalur Python TIDAK dihapus di Tahap 5 (penghapusan butuh 4 kondisi + perintah Boss).

### 2.2 Temuan terpenting dari kode asli (bukan ringkasan)
1. **Urutan produksi = cutout → Real-ESRGAN 2× → GFPGAN (`upscale=1`) → trim 440 → composite** — FAKTA dari `upscale_kartu_390.py:62-72`. Bukan GFPGAN-dulu.
2. **Model cutout produksi = `u2net_human_seg`, BUKAN `u2net`** — FAKTA dari `make_cutout.py:30`. File `u2net_human_seg.onnx` ada di disk (md5 `c09ddc2e…`, ukuran sama 175.997.641 B, graf identik: input `input.1`, 7 output, opset 11), tapi Tahap 1 mem-port `u2net` biasa — selisih masknya belum pernah diukur sebelum Tahap 5 (risiko tertinggi R1, gerbang G5-0a).
3. **`face_crop_raw.png` == crop (1000,460,1280,720) dari `frame_390.png`, piksel-identik** (max|diff| 0, diverifikasi agen) — titik awal mentah rebuild sah.
4. **A4 — PSNR final vs referensi v4 diperkirakan ~40–65 dB, bukan bit-identik** (referensi mengandung noise acak). Terukur 54–55 dB — di dalam prediksi.
5. **A2** — parity GFPGAN Rust pada konfigurasi produksi (`upscale=1`, input 560×520) belum pernah diukur sebelum Tahap 5 (Tahap 4 memakai upscale=2). **A6** — multi-wajah/tanpa wajah: Rust hanya wajah pertama; Tahap 5 dikunci fail-fast bila `n_faces_detected != 1`.

---

## 3. Tugas B — Implementasi integrasi (agen 1144475f)

**Deliverable:** pipeline native end-to-end + `thumbnail_kartu_v4_native.json` (baru) + `work/tahap5/CATATAN_IMPLEMENTASI_TAHAP5.md` (16.272 B, saya baca penuh) + `work/tahap5/run-native/run-report.json` (verdict PASS, saya baca dari disk). Binary `clip` baru: `fase0-trial/target/release/clip`, md5 `f25e4f9de8c09002b2fa2180d5b2ecf9` (saya cek).

### 3.1 Hasil rebuild (saya ukur sendiri — lihat §4; angka agen cocok persis)

| Format | PSNR vs v4 (gate ≥35) | SSIM (gate ≥0,98) | md5 PNG | Audit |
|---|---|---|---|---|
| 9:16 | **55,51 dB** | **0,999431** | `c41a6a4801c9008f64f1bfee0b76f9de` | 22/22 PASS |
| 3:4 | **54,16 dB** | **0,999240** | `fd7f967101879cb8a32a025e56e3cee8` | 22/22 PASS |

- **Determinisme (G5-5):** 7/7 md5 identik — 2 run `clip` + 1 run manual (agen) + **1 re-run `clip` oleh koordinator (lihat §4.2)**.
- **Zero Python (G5-1):** sabotase `python` + `venv_python` = `/bin/false` → exit 0, md5 tetap identik (run-report.json sabotase saya baca: spec `thumbnail_kartu_v4_native_sabotage.json`, verdict PASS, 5 langkah exit 0); grep: 0 kemunculan "python" di `run_thumbnail_native` (saya cek ulang: `Command::new` di jalur native hanya `run_native_step` generik + `md5sum`/`date` di jalur lain; `python3` di baris 357 adalah jalur `clip gates`, bukan thumbnail).
- **Pinned regression (G5-7):** `clip thumbnail --spec thumbnail_kartu_v4.json` exit 0, output md5 = referensi v4 persis (`2e7ad1e5…` / `d4d30bdb…`).
- **Preflight negatif (G5-8):** 4/4 exit 2 (mode bogus, dir binary hilang, md5 raw salah, model cutout hilang).
- **Gerbang pra-integrasi:** G5-0a IoU 1,000000 (human_seg — saya spot-check sendiri, §4.3); G5-0b PSNR 96,40 dB; G5-0c 0 px beda; G5-0d restored-512 PSNR 74,59 dB.
- **Waktu:** run native ~59 dtk (run koordinator 56,2 dtk) vs pinned ~19 dtk — wajar (pinned tidak menjalankan ulang ONNX); tetap jauh di bawah pipeline Python penuh.

### 3.2 File yang berubah
- **`fase5c-thumbnail/`** (aditif; `Cargo.toml`/`Cargo.lock` TIDAK berubah): `src/gfpgan.rs` (paste-back fix + `n_faces_detected`), `src/lib.rs` (`premultiply_rgb`), `src/bin/{cutout,upscale,gfpgan,thumbnail}.rs` (flag baru), `src/composite.rs`, `src/thumbnail_json.rs` (field native), `tests/e2e_gfpgan_parity.rs`, `thumbnail_kartu_v4_native.json` (baru).
- **`fase5a-wrapper/src/wrapper.rs`** (satu-satunya file di crate ini): dispatch `upscale.mode`, `run_thumbnail_native()` + preflight + `run-report.json`, `thumbnail_usage()` baru, field `FacecamSpec`/`ThumbnailSpec` baru; `clip.rs`, `Cargo.toml`, `examples/` TIDAK berubah.
- **Perbaikan sampingan (bukan Tahap 5, tapi wajib):** `ThumbnailSpec` punya `deny_unknown_fields` tapi tidak mengenal field top-level `colors`/`grid`/`watermark` yang ada di spec Kartu v4 asli (pinned DAN native) — ditambah sebagai `Option<Value>`. Tanpa ini `clip thumbnail` tidak bisa membaca spec Kartu v4 sama sekali.

### 3.3 Dua koreksi terhadap SPEC / kode Tahap 4 (dicatat agen, saya teruskan)
1. **SPEC §1.1 salah soal RGB cutout.** Spec mengklaim RGB = input byte-identik. Terukur: RGB cutout produksi adalah **premultiplied** (`rembg.naive_cutout` = `Image.composite(img, empty, mask)`; rumus `(RGB*A+127)//255`, **100,00% eksak** vs `face_kartu_cutout.png`). Memberi RGB mentah ke Real-ESRGAN memberi PSNR 10,49 dB vs torch. Implementasi memakai `premultiply_rgb()` + `--rgba-out`.
2. **Bug laten Tahap 4 di `src/gfpgan.rs` paste-back — DIPERBAIKI di Tahap 5.** Tahap 4 menambah `0.5*upscale` ke translasi inverse-affine tanpa syarat; torch (`face_restoration_helper.py:295-299`) hanya bila `upscale > 1`. Pada `upscale=1` ini menggeser paste-back setengah piksel (E2E 38,95 dB → **71,57 dB** sesudah `paste_inverse_affine()` + unit test regresi). Perilaku `upscale=2` tidak berubah — parity Tahap 4 (PSNR aligned-512 71,93–73,83 dB) tetap berdiri; angka E2E sekunder Tahap 4 (62–68 dB) kini lebih baik bila diukur ulang, tapi TIDAK saya ubah laporan Tahap 4 (catatan ini yang jadi koreksinya).

---

## 4. Verifikasi koordinator (first-hand — saya jalankan sendiri)

### 4.1 PSNR/SSIM/audit — dua kali, dua cara, angka sama
- **Hitungan saya (numpy, independen):** 9:16 PSNR **55,51 dB**, 3:4 PSNR **54,16 dB**; px beda 115.555 / 2.073.600 (5,57%) dan 115.607 / 1.555.200 (7,43%); max|diff| 16 / 22.
- **Harness Tahap 5 (saya jalankan):** `scripts/measure_e2e.py` → 9:16 PSNR **55,5127 dB**, SSIM **0,999431**; 3:4 PSNR **54,163 dB**, SSIM **0,999240**; audit **22/22** kedua format; **VERDICT E2E: PASS** (`/tmp/tahap5-measure.json`).
- Zona non-facecam PSNR inf / 0 px beda (compositing bit-identik, seperti Tahap 3) — semua selisih terkurung di zona facecam/kertas.

### 4.2 Determinisme — re-run `clip` oleh koordinator
Perintah: `../fase0-trial/target/release/clip thumbnail --spec thumbnail_kartu_v4_native.json` (56,2 dtk, exit 0). Output md5 **IDENTIK** dengan run agen: 9:16 `c41a6a48…`, 3:4 `fd7f9671…`. (Backup md5 di `/tmp/tahap5-backup/` cocok sebelum re-run.)

### 4.3 Spot-check G5-0a (risiko tertinggi A1) — saya hitung sendiri
Mask `u2net_human_seg` Rust vs alpha produksi: **IoU 1,000000, mean|diff| 0,0971, max 1, 0 px > 1** — persis klaim agen. Kontrol: `u2net` biasa vs produksi **IoU 0,876523** — temuan A1 BENAR, dan memakai u2net biasa pasti gagal (IoU 0,88 < 0,999).

### 4.4 `cargo test --release` — saya rerun sendiri
- fase5c: **73/73 hijau** (lib 61 + e2e GFPGAN 1 + mask 1 + upscale 1 + parity 9). Catatan: run PERTAMA saya gagal 1 test (`upscale_parity_vs_python`) karena `ORT_DYLIB_PATH` tidak di-set di shell saya — `libonnxruntime.so` tidak ditemukan. BUKAN cacat kode: dengan `ORT_DYLIB_PATH` seperti Tahap 1–4, semua hijau. Syarat env ini harus didokumentasikan (sudah ada di VENDOR/CATATAN — wrapper menyetel default sendiri, jadi `clip thumbnail` tidak kena).
- wrapper: **20/20 hijau** (rerun saya, `CARGO_TARGET_DIR=../fase0-trial/target`).

### 4.5 Harness Tugas C — saya cek + pakai
`scripts/measure_e2e.py` + `make_side_by_side.py` + `VALIDASI_HARNESS_TAHAP5.md` + `HASIL_UKUR.md` (saya baca penuh). Validasi harness: self inf/1,0; corrupt 15,37/14,51 dB (cocok persis Tahap 3); sanity Tahap 3 0 px beda. **Paket uji buta final DIBANGUN OLEH KOORDINATOR** (agen C hanya menyiapkan kerangka): `work/tahap5/paket_uji_buta/` kini berisi `sbs_916.png` (638.000 B), `sbs_34.png` (487.835 B), `contact_916.png` (1.171.335 B), `contact_34.png` (1.153.878 B), `kunci.txt` (454 B) + README. Pemetaan run ini: **A = Rust integrasi di kedua format** (dari output generator; kunci tercatat di `kunci.txt` — **JANGAN ikut dikirim ke Boss**).

### 4.6 Yang saya cek dari file (bukan hanya laporan anak)
SPEC_TAHAP5.md md5 `84cafedc…` ✓; `run-report.json` verdict PASS + 5 langkah exit 0 + md5 output cocok run1-md5s.txt ✓; binary `clip` md5 `f25e4f9d…` ✓; `thumbnail_kartu_v4_native.json` ada ✓; `src/gfpgan.rs` ada ✓; `wrapper.rs` — `run_thumbnail_native` (baris 909) + `run_native_step` (857), tanpa probe `python` di jalur native ✓.

---

## 5. Dari mana selisih 54–55 dB berasal (jujur, bukan cacat)

1. **Mask ±1 teramplifikasi Real-ESRGAN** (terbukti agen): Rust-RE(input premult native) vs Rust-RE(input premult produksi) = **60,52 dB — IDENTIK** dengan Rust-RE(native) vs torch-RE(produksi). Jadi seluruh penurunan 96,40 → 60,52 dB adalah amplifikasi selisih input ±1 mask (8.918 px input ±1) oleh Real-ESRGAN, BUKAN masalah parity model.
2. **Realisasi noise GFPGAN fixed-vs-random** (torch fixed vs torch default saja 64,83 dB) — referensi v4 mengandung satu realisasi noise acak yang tidak bisa direproduksi bit-identik.
3. Selisih terkurung di zona facecam/kertas; zona lain 0 px beda; max|diff| hanya 16/22 level — tidak terlihat mata (SSIM 0,999+). Inilah yang akan diuji buta Boss.

---

## 6. Catatan jujur + batasan Tahap 5

1. **Tidak bit-identik end-to-end** (54–55 dB) — dalam prediksi A4, di atas gerbang dengan margin besar. Jangan klaim bit-identik untuk jalur integrasi (klaim itu hanya berlaku untuk compositing Tahap 3 dengan A1 pinned).
2. **16:9 tidak diuji** — v4 16:9 Kartu tidak ada (hanya v1/v2). Integrasi 16:9 memakai jalur yang sama, tapi belum ada bukti pengukurannya.
3. **Satu wajah saja** — fail-fast bila `n_faces_detected != 1` (kunci K6). Multi-wajah / tanpa wajah belum ditangani.
4. **`cargo test` butuh `ORT_DYLIB_PATH`** di env shell (tanpa itu e2e upscale parity gagal load `libonnxruntime.so`). `clip thumbnail` tidak kena (wrapper menyetel default sendiri).
5. **Toolchain apt hilang ke-8 kalinya** selama Tahap 5 (libclang + libx264) — dipulihkan via apt + `.deb` persisten; build wrapper wajib `CARGO_TARGET_DIR=../fase0-trial/target`.
6. **Perilaku lama terkonfirmasi (bukan bug Tahap 5):** builder Python pinned mengabaikan `out_dir` wrapper (menulis ke path bake-an builder). Mengubah `out_dir` saja membuat validasi gagal — invarian 5a: `out_dir` == direktori output builder.
7. **1 exec gagal** tercatat di handoff agen implementasi (exit 1) — kegagalan iterasi selama pengembangan, bukan keadaan akhir (akhir terverifikasi hijau penuh di §4).
8. **SPEC §2.2 vs implementasi (run-dir):** satu kalimat spec menyebut `<dir-spec>/tahap5-work/` — inkonsisten dengan daftar file konkret di paragraf yang sama; implementasi mengikuti daftar konkret (`work/tahap5/run-native/`). Koreksi editorial spec, bukan kode.

---

## 7. Langkah berikut

1. **Uji buta Boss** (gerbang GO 5c §4.3 — satu-satunya gerbang 5c yang butuh Boss): paket SIAP di `work/tahap5/paket_uji_buta/` (`sbs_916.png`, `sbs_34.png`, `contact_916.png`, `contact_34.png` + README + pertanyaan di README). **JANGAN kirim `kunci.txt` ke Boss** — kunci dibuka SETELAH Boss menjawab. Bila Boss menyatakan setara → 5c GO PENUH; bila membedakan (Rust lebih jelek) → modul penyebab kembali ke Python (hibrida) atau diperbaiki.
2. Bila 5c GO: perbarui PRD.md/design.md dari hasil Fase 4–5 + sinkronisasi repo ClipVid via custom.github-pat (sebelum PAT kedaluwarsa ~11 Des) + kabari Moni (aturan berbagi: 4 generalisasi gate sudah disampaikan? — cek; bila belum, sampaikan bersama hasil 5c).
3. Keputusan terbuka untuk Boss (bukan Tahap 5): provenance ONNX komunitas vs export-sendiri (Tahap 2–4 memakai export-sendiri); nasib `ort` 1.16.3 yanked bila vendor bermasalah.

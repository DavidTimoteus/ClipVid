# LAPORAN FASE 5e — Perbaikan Engine: Bt709 + 48 kHz + Higiene Build

**Tanggal:** 5 Des 2026 · **Status: SELESAI — GO BERSYARAT eye-check Boss**
**Persetujuan Boss:** Q7 "Ya, lanjut 5e (Bt709)" — 5 Des 09:29 WIB
**Lokasi kerja:** `~/workspace/motion-klip/super-engine-rust/fase5e/` (salinan template Fase 3; `fase3-skill/template` TIDAK diubah)
**Aturan:** NO GitHub push · NO Drive save · NO YouTube upload · NO kontak Boss langsung — eye-check disiapkan untuk parent

---

## Ringkasan eksekutif

| Paket | Isi | Hasil |
|---|---|---|
| **L1** | Matriks warna Bt601 → Bt709 (`color_matrix = Bt709`) | ✅ DONE — ffprobe kedua render: `bt709/bt709/bt709` (lama: `smpte170m/unknown/unknown`) |
| **L2** | Audio 48 kHz (`sample_rate: 48000`) | ✅ DONE — ffprobe kedua render: `48000 Hz` (lama: 44100 Hz); loudness tetap −14 LUFS, tanpa delay baru |
| **L4** | Hemat raster `image_at_width(360)` | ❌ GAGAL — facecam jadi blur total, **di-revert** |
| **L5** | Hoist watermark statis | ➖ TIDAK DIKERJAKAN — pengukuran A/B: hemat ≈ 0 (0,07%) |
| **Higiene** | `image` default-features=false · LTO+strip · selidiki RSS 3,6 GB + ~57 dtk startup · x264 statis/bundle | ✅ **SELESAI + TERBUKTI** — binary 40.338.680 → 27.475.112 B (−31,9%, md5 `1a92c3b6…`); LTO dibatalkan; strip terverifikasi di copy (−11,6%); jebakan rebuild ffmpeg + toolchain hilang + x264 163-vs-164 ditemukan + diperbaiki (§5); re-render Nyolong + gates higiene 11/11 + frame f200/500/700 bit-identik (§5.7) |

**Gerbang paket:** re-render penuh Nyolong + pilot Nenek v2 dengan engine 5e → **gates 11/11 PASS di kedua klip** (angka lengkap §1). Frame side-by-side old-vs-new: **8 gambar siap** untuk eye-check Boss (§3).

**Verdict sementara: GO BERSYARAT eye-check Boss.** L1+L2 lolos semua gerbang angka. Satu catatan jujur yang TIDAK boleh diklaim sebaliknya: ekspektasi "G7 vs_vod membaik" **TIDAK terbukti** (§2) — vs_vod praktis tidak berubah; yang terbukti berubah hanyalah tag warna + angka luma mentah. Keputusan akhir tetap di mata Boss atas frame SBS.

---

## §1 — L1 + L2: perubahan kode & hasil verifikasi

### Perubahan kode (hanya di salinan `fase5e/`, bukan template)

- `src/lib.rs:19,21-22,356-366` — import `EncoderOptions` + `fframes::pix_fmt::YuvMatrix`; `RenderOptions` menambah `video_encoder_options { color_matrix: Bt709 }` + `audio_encoder_options { sample_rate: 48000 }`.
- `components.rs:691-694` — hanya komentar revert L4; kode kembali ke `facecam.image(...)`.
- `cargo test --release` **12/12 PASS** (2 tes awalnya gagal karena artefak lokasi salinan — symlink media 5 level → 4, path tes Nenek `../../` → `../` — diperbaiki di salinan, didokumentasikan).

### Bukti ffprobe (dicek ulang koordinator, bukan hanya klaim agen)

| File | color_space | primaries / transfer | audio |
|---|---|---|---|
| Nyolong 5e `16e642ee…` | **bt709** | **bt709 / bt709** | **48000 Hz** |
| Nenek v2 5e `e9df84bf…` | **bt709** | **bt709 / bt709** | **48000 Hz** |
| Lama (Fase 1 / template) | smpte170m | unknown / unknown | 44100 Hz |

### Nyolong 5e — gates 11/11 PASS

- **File:** `out/nyolong_5e.mp4` — md5 `16e642ee29adb5120ac018e8b92c53da`, 21.193.074 B, render 416,1 dtk
- **Gates:** `work/gates_nyolong_5e/gates_report.json` — `verdict: PASS`, `gates_pass: 11`, `gates_total: 11`, elapsed 119,3 dtk
- G1 SFX sync 11/11 — Faaah #3 peak/baseline **1,37** (baseline template 1,27 — margin 0,02 → 0,12)
- G2 ducking **1,83×** (identik dengan template)
- G3 loudnorm **−14,3 LUFS**, TP −4,37 dBTP (target −14,0 ±0,5, TP ≤ −1,0)
- G4 onset +2/−3 frame (di batas toleransi, sama seperti template), corr broadband dialog @ lag 0 **0,976** (dulu 0,986)
- G5 word audit **18/31** kata dalam ±3f (identik)
- G6 CUT COUNT 0 segmen hitam · G6b worst game luma **12,87** (frame 444, batas 452)
- G7 vs_vod **8,27 / 4,64 / 12,00** (baseline template 8,26 / 4,79 / 11,94); vs_v5 **6,03 / 4,35 / 3,69** (dulu 6,08 / 4,32 / 3,67)
- G8 VFX 8/8 · G9 eye-probe 12/12 · G10 outro 5/5

### Nenek Horor v2 5e — gates 11/11 PASS

- **File:** `out/nenek_horor_v2_5e.mp4` — md5 `e9df84bf66e8c0dda8d82a39f9b2377f`, 27.980.292 B, render 577,3 dtk
- **Gates:** `work/gates_nenek_5e/gates_report.json` — `verdict: PASS`, `gates_pass: 11`, `gates_total: 11`, elapsed 63,7 dtk
- G1 SFX sync 1/1 — dun_dun peak/baseline **4,99** (dulu 5,07)
- G2 ducking **3,20×** (identik)
- G3 loudnorm **−14,0 LUFS**, TP −3,22 dBTP
- G4 corr broadband dialog @ lag 0 **0,914** (dulu 0,903 — margin tipis 0,003 → 0,014)
- G5 word audit **30/48** kata dalam ±3f (identik)
- G6 CUT COUNT 0 · G6b trivial (tanpa boundary dissolve)
- G7 vs_vod **2,00 / 1,86 / 2,07** (dulu 1,96 / 1,88 / 2,08)
- G8 VFX 1/1 · G9 eye-probe 12/12 · G10 outro 5/5

### Catatan waktu render (jujur, bukan klaim regresi)

Render 5e ~1,5–1,6× lebih lambat dari Fase 4 (Nyolong 416 vs 280 dtk; Nenek 577 vs 377 dtk). Hampir pasti kontensi VM: load 10,35 / 4,98 saat render, proses `clip` lain di 109% CPU selama run Nenek; pace awal 0,24–0,28 dtk/frame sama seperti Fase 4 lalu melambat. **Bukan bukti regresi L1/L2** — tapi tidak ada render pembanding di VM sepi untuk membuktikannya. Bila 5e diadopsi, ukur ulang sekali di VM sepi.

### ⚠️ Margin tipis yang harus dicatat

- **Nyolong f700 vs_vod 12,00 — TEPAT di ambang 12** (dulu 11,94), margin nol. Probe ini sensitif terhadap perubahan piksel apa pun; jangan heran bila render ulang di masa depan menggesernya melewati ambang karena noise codec.
- **Nenek G4 0,914 vs ambang 0,9** — margin membaik (0,003 → 0,014) tapi tetap tipis.

---

## §2 — Re-baseline G7: ekspektasi "vs_vod membaik" TIDAK terbukti

Hipotesis §6: karena matriks kini cocok sumber (Bt709), G7 vs_vod seharusnya membaik. **Hasil ukur: tidak.**

| Klip | Probe | vs_vod lama (template) | vs_vod 5e | Δ |
|---|---|---|---|---|
| Nyolong | f200 / f500 / f700 | 8,26 / 4,79 / 11,94 | 8,27 / 4,64 / 12,00 | +0,01 / −0,15 / +0,06 |
| Nenek v2 | f251 / f700 / f1150 | 1,96 / 1,88 / 2,08 | 2,00 / 1,86 / 2,07 | +0,04 / −0,02 / −0,01 |
| Nyolong | vs_v5 f200 / f500 / f700 | 6,08 / 4,32 / 3,67 | 6,03 / 4,35 / 3,69 | ≤ 0,05 |

Perubahan ≤ 0,15 di semua probe — dalam noise codec. **Yang terbukti berubah hanyalah tag warna (ffprobe) — bukan kesamaan piksel vs VOD.** Kemungkinan penyebab: probe G7 (resize + konversi PIL `L` berbobot 601) tidak sensitif terhadap perbedaan matriks ini pada crop yang diprobe. **JANGAN klaim "vs_vod membaik" di laporan mana pun.** Keputusan akhir tetap di mata Boss atas frame SBS (§3).

Baseline yang dipakai untuk perbandingan ini sudah dicek ulang koordinator: Nyolong template = render Fase 4 step-1 (md5 `67147fd5…`, BUKAN prototipe Fase 1); Nenek v2 = `fase2-gates/results/nenek_v2-20261204-155207/gates_report.json`.

---

## §3 — Side-by-side old-vs-new untuk eye-check Boss

**8 gambar** di `fase5e/work/sbs/` — kiri "LAMA — Bt601 / smpte170m", kanan "BARU 5e — Bt709":

| File | mean\|diff\| RGB old-vs-new (full / center-strip) |
|---|---|
| `sbs_nyolong_f200.png` | 1,58 / 1,77 |
| `sbs_nyolong_f500.png` | 3,65 / 4,85 |
| `sbs_nyolong_f700.png` | 2,67 / 4,60 |
| `sbs_nyolong_f800.png` | 2,38 / 2,46 |
| `sbs_neneng_f251.png` → `sbs_nenek_f251.png` | 1,42 / 1,52 |
| `sbs_nenek_f450.png` | 1,51 / 1,59 |
| `sbs_nenek_f700.png` | 1,27 / 1,31 |
| `sbs_nenek_f1150.png` | 2,06 / 2,14 |

Koordinator melihat langsung 4 dari 8 gambar (Nyolong f500 + f700, Nenek f251 + f450) dalam ukuran penuh: **frame ter-render benar, caption terbaca, old-vs-new nyaris identik di mata** — perbedaan terukur kecil (1,3–4,9 mean|diff|). Frame f700 Nyolong (G7 tepat di ambang) juga dilihat: tidak ada artefak kasat mata. **4 gambar sisanya belum dilihat manusia** — parent/Boss dapat memeriksanya dari folder yang sama sebelum verdict final.

Preview 480p kedua render juga tersedia: `out/preview_480p_nyolong_5e.mp4` (md5 tercantum di log render) dan `out/preview_480p_nenek_v2_5e.mp4`.

---

## §4 — L4 (GAGAL, di-revert) & L5 (tidak dikerjakan)

### L4 — `image_at_width(360)`: GAGAL

`image_at_width` me-resize SELURUH frame 1920px → 360px, sehingga crop facecam 360px menjadi ~67px lalu di-upscale 16× oleh tiny-skia. Hasil: facecam blur total — mata jadi noda, alis + helai rambut hilang (terlihat di `work/l4_probe/`). Bukti angka: zona facecam frame 200 mean|diff| vs render 5e = **4,31** (kontrol gameplay 2,60 = lantai noise codec); setelah revert = **2,50** (= lantai codec). **L4 ditutup sebagai gagal;** percobaan ulang butuh crop-first di level Clip/frame, bukan resize frame utuh.

### L5 — hoist watermark statis: hemat ≈ 0

A/B 360 frame Nyolong: watermark penuh 152,3 dtk vs hampir-mati 152,2 dtk (selisih 0,1 dtk / 0,07%) — di bawah noise. Refactor TIDAK dilakukan. L5 ditutup.

---

## §5 — Higiene build — SELESAI + TERBUKTI (binary −31,9%, nol piksel berubah)

> **STATUS:** binary higiene berhasil di-build (BUILD6_EXIT=0) + re-render Nyolong + gates higiene 11/11 + spot-check frame bit-identik — semua terverifikasi (§5.7). Gerbang higiene LOLOS penuh.

### 5.1 `image` default-features=false — patch terpasang + TERBUKTI lewat build

`~/workspace/fframes-analysis/fframes/Cargo.toml:50`:
```toml
image = { version = "0.25.0", default-features = false, features = ["png", "jpeg"] }
```
Dasar (agen B, diverifikasi koordinator dari file): `fframes-media/Cargo.toml:29` SUDAH `default-features = false, ["png","jpeg"]` (versi 0.25.6); yang mengaktifkan kembali beban mati adalah `fframes/Cargo.toml:50` (`image = "0.25.0"`). Jalur ClipVid hanya memakai `load_from_memory` PNG, `save_buffer` PNG, `RgbaImage::from_raw`. Risiko residu: media non-PNG/JPEG di masa depan gagal fail-fast.

**Hasil ukur (bukan estimasi): binary 40.338.680 → 27.475.112 B — hemat 12.863.568 B (31,9%)**, jauh di atas estimasi awal ±2,9 MiB (estimasi itu hanya menghitung rav1e; default-features `image` ternyata menarik jauh lebih banyak codec: tiff/exr/webp/gif/qoi/dll). md5 binary baru `1a92c3b62369105a4e3b2386181d6637`. Binary lama (L1+L2) diarsipkan di `work/binary-pre-hygiene/clip-symbols-40338680`.

### 5.2 LTO + codegen-units — DIBATALKAN (pemicu jebakan rebuild ffmpeg)

`lto = "fat"` + `codegen-units = 1` sempat ditambahkan ke `[profile.release]` `fase5e/Cargo.toml`, lalu **di-revert** setelah build pertama gagal (BUILD_EXIT=101). Mekanisme: perubahan profil menginvalidasi fingerprint build script `ffmpeg-sys-fframes` → script re-run → ekstraksi tarball prebuilt gagal chown → fallback compile-from-source → configure gagal (nasm tidak ada). Lihat §5.4. Estimasi hemat LTO (0,3–1,0 MB, hanya menyentuh ~8,62 MB kode Rust) tetap TIDAK terukur. **JANGAN aktifkan LTO sebelum §5.4 teratasi permanen.** `strip=true` dan `panic="abort"` sudah ditolak sejak awal (strip manual atas copy + arsip binary ber-simbol terpisah; `panic="abort"` dilarang karena `frame_guard.rs:41` memakai `catch_unwind`).

### 5.3 Strip — terverifikasi di copy: −11,6%

Diukur koordinator sendiri di copy `/tmp/clip-strip-test`: **40.338.680 → 35.655.360 B, hemat 4.683.320 B (11,6%)** — cocok dengan hitungan agen B (4.683.056 B atas binary 40.338.416 B; selisih 264 B = binary L1+L2 yang 264 B lebih besar). Strip TIDAK butuh rebuild dan TIDAK diterapkan pada binary live (binary sudah jauh lebih kecil lewat 5.1; strip tambahan opsional, ~11,6% lagi bila diperlukan).

### 5.4 Jebakan rebuild ffmpeg-sys-fframes — DITEMUKAN + DIPERBAIKI (2 patch lokal + 1 temuan toolchain)

**Rantai gagal (terbukti 4×, build 1, 2, 3, 3b):**

1. Perubahan APAPUN pada `fframes/Cargo.toml` atau `[profile.release]` template menginvalidasi fingerprint build script `ffmpeg-sys-fframes` → script re-run di direktori fingerprint BARU.
2. Script mencoba ekstrak tarball prebuilt (`~/.cache/ffmpeg-sys-fframes/binaries-9.0.0/…tar.gz`) dengan `tar -xzf … -C <out>/dist`. Tarball menyimpan uid/gid 1001; VM memblokir syscall `chown` bahkan untuk root (tanpa CAP_CHOWN — sama seperti kasus firebase-tools/write-file-atomic di TOOLS.md). `tar` gagal EPERM **walau semua file berhasil diekstrak**, exit nonzero → `run()` di `build_prebuilt.rs` mengembalikan Err → script MENGHAPUS tarball cache lalu jatuh ke compile-from-source.
3. Compile-from-source gagal di `configure`: `nasm not found or too old`.
4. Hasil: BUILD_EXIT=101; binary lama tetap utuh (40.338.680 B, 5 Des 03:05).

**Perbaikan 1 — patch tar (tidak cukup sendirian):** `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/ffmpeg-sys-fframes-9.0.0/build_prebuilt.rs` — tar dipanggil dengan `--no-same-owner` + komentar penjelas. **Build 3 & 3b TETAP gagal dengan tar call lama** — patch tidak berpengaruh karena cargo memakai build script YANG SUDAH DIKOMPILASI SEBELUMNYA (sumber registry dianggap immutable; fingerprint tidak mencakup isi sumber registry). Pelajaran: **edit sumber registry TIDAK memicu recompile build script; hapus direktori build crate itu (`rm -rf target/release/build/ffmpeg-sys-fframes`) untuk memaksa recompile.** Setelah penghapusan itu (build 4), log menunjukkan `Using prebuilt` ×4 — patch bekerja. Patch ini hidup di cache registry dan **HILANG bila sumber crate di-extract ulang** — cara pasang ulang didokumentasikan di komentar patch itu sendiri.

**Perbaikan 2 — toolchain yang hilang (ditemukan saat build 4):** setelah prebuilt berhasil, build 4 gagal di bindgen: `Unable to find libclang`. Pengecekan: `nasm`, `yasm`, `clang` **TIDAK ADA** — `which` kosong, `dpkg -l` kosong. Ini bertentangan dengan catatan Fase 3 (Sye memverifikasi nasm 2.16.01 + yasm + clang 18.1.3 ada di PATH, 4 Des 20:47). Penyebab hilangnya belum diketahui — **tindak lanjut terpisah, bukan bagian 5e.** Dipulihkan 5 Des ~10:3x WIB: `apt-get update` (52,8 MB) + `apt-get install -y nasm yasm clang libclang-dev` → nasm/yasm/clang 18.1.3 + libclang-18.so kembali ada.

**Perbaikan 3 — x264 API 163 vs 164 (ditemukan saat build 5):** build 5 lolos bindgen + kompilasi, gagal di LINK: `rust-lld: error: undefined symbol: x264_encoder_open_163 (did you mean: x264_encoder_open_164)`. Penyebab: prebuilt `libavcodec.a` (binaries-9.0.0) dikompilasi terhadap x264 API **163**, sedangkan noble hanya menyediakan libx264.so.**164**. Diperbaiki dengan memasang `libx264-163` dari .deb mantic (`libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`, 591.486 B, `dpkg -i`; `nm -D` mengonfirmasi `x264_encoder_open_163` ada) + symlink `dist/lib/libx264.so` diarahkan ke `.163` (kedua direktori fingerprint baru). **Runbook `scripts/ensure-libx264.sh` diperbarui**: `SRC` kini `/usr/lib/x86_64-linux-gnu/libx264.so.163` + komentar alasannya — JANGAN kembalikan ke .164, link akan gagal lagi. (Misteri: bagaimana link 4 Des berhasil dengan .164 — kemungkinan ada libx264.so.163 di sistem saat itu yang ikut hilang bersama toolchain; bukti lama ikut terhapus saat `rm -rf` build dirs di build 4. Tidak dapat dibuktikan lagi; yang penting kondisi sekarang konsisten + terdokumentasi.)

**Urutan build yang benar setelah patch (pola 2 langkah, sesuai runbook):** build #1 (build script re-run → OUT_DIR baru → prebuilt terekstrak OK → kompilasi jalan → link MUNGKIN gagal `-lx264` karena `dist/lib` baru belum punya symlink) → jalankan `ensure-libx264.sh` → build #2 (OUT_DIR dipakai ulang, fingerprint stabil → link sukses). Pada build 6, symlink sudah diperbaiki sebelum build, jadi sekali jalan langsung sukses (1m 18d).

### 5.5 RSS 3,6 GB + ~57 dtk startup — dikonfirmasi + diurai (agen B, read-only)

- ~57 dtk berada DI LUAR timer render (`process_media_source()` jalan sebelum `cli::new().run()` di template `src/lib.rs:322-331`) ≈ decode SELURUH audio VOD 110 menit (~2,53 GB) — ini L3, butuh fork (backlog §6).
- `clip --help`: wall 0,008 dtk / RSS 11,2 MB → page-in binary BUKAN penyebab.
- `/usr/bin/time` TIDAK ADA di VM ini — metode benar: wrapper Python `resource.getrusage`.
- Bonus tanpa fork: `FFRAMES_NUM_THREADS=1/2`, `--draft`/`--scale 0.5` (¼ piksel, smoke only), `segment_frames` = panjang video (tidak disarankan) — semuanya TIDAK menyentuh preload 2,5 GB (L3).

### 5.6 x264 statis/bundle — dikonfirmasi (agen B, read-only)

- `config.mak`: FFmpeg `--enable-static --disable-shared --enable-libx264`, `EXTRALIBS-avcodec=-lx264`; `nm libavcodec.a` = 1 undefined `x264_encoder_open_163` → **x264 dinamis**. (Koreksi: agen B menulis `_164`; pengecekan langsung 5 Des membuktikan `_163` — inilah akar gagal link build 5, lihat §5.4.)
- Sistem semula hanya punya `libx264.so.164` (1.883.704 B) — TIDAK ADA `libx264.a`, `x264.h`, `x264.pc` (paket runtime saja). Kini JUGA ada `libx264.so.163` (1.863.256 B, dari .deb mantic — lihat §5.4); tetap TIDAK ADA `libx264.a`/`x264.h`/`x264.pc`.
- Opsi termurah: bundle `.so` + rpath, tanpa rebuild FFmpeg. Statis butuh build x264 dari source + ~51 menit rebuild FFmpeg + gates ulang. **Tidak dikerjakan di 5e** (di luar gerbang paket; dicatat sebagai opsi).

### 5.7 Verifikasi higiene: re-render Nyolong + gates + spot-check frame — ✅ LOLOS PENUH

Binary higiene: 27.475.112 B, md5 `1a92c3b62369105a4e3b2386181d6637`, `ldd` → `libx264.so.163`.

- **`cargo test --release`: 12/12 PASS** (0 failed). Catatan: log rantai verifikasi sempat menampilkan "0 passed" — itu baris terakhir dari binary tes kosong; hasil lengkap: 12 passed.
- **Re-render Nyolong** (spec identik 5e, binary higiene): `out/nyolong_5e_hygiene.mp4`, md5 `40800358ed9c8d5772a055c26adadade`, 21.193.074 B, 375,7 dtk (vs 416,1 dtk render 5e — lebih cepat karena VM lebih sepi, BUKAN klaim speedup engine). ffprobe: **bt709/bt709/bt709 + 48000 Hz** — L1+L2 utuh di binary higiene.
- **Gates higiene:** `work/gates_nyolong_hygiene/gates_report.json` — `verdict: PASS`, **11/11**, elapsed 119,7 dtk. Angka tiap gerbang **IDENTIK** dengan run 5e: G1 11/11 · G2 ducking 1,83× · G3 −14,3 LUFS, TP −4,37 · G4 3/3 · G5 18/31 · G6 0 · G6b lolos · G7 3/3 · G8 8/8 · G9 12/12 · G10 5/5.
- **Spot-check frame (bukti nol-piksel-berubah):** frame f200/f500/f700 diekstrak dari KEDUA render (5e vs higiene) — **md5 PNG IDENTIK** di ketiganya (`64750d56…` / `7fc3e7af…` / `baf69bf9…`), **mean|diff| = 0,0, max diff = 0,0**. File `work/spot_old_f*.png` + `work/spot_new_f*.png`.
- **Catatan md5 file:** md5 FILE render higiene (`40800358…`) berbeda dari render 5e (`16e642ee…`) — ini noise kuantisasi x264 antar-build yang sudah diketahui (dua render x264 dari konten identik berbeda byte-nya); kesamaan frame dinilai dari piksel ter-decode, bukan md5 file (pelajaran AGENTS.md 2 Des). Ukuran file yang persis sama (21.193.074 B) adalah kebetulan, bukan bukti.
- **Gerbang higiene: LOLOS.** Binary mengecil 31,9% dengan nol piksel berubah (gates 11/11 + frame bit-identik).

---

## §6 — Backlog (JANGAN dikerjakan sekarang)

- **L3 — preload audio ~2,5 GB / invocation:** decode seluruh audio VOD 110 menit padahal hanya ~20 dtk dipakai. Butuh fork/proposal upstream (bukan patch lokal).
- **L8 — SIMD x86:** raster RGBA→yuv420p masih skalar di x86_64 (SIMD hanya ARM neon).

---

## §7 — Penilaian gerbang paket (§6 RENCANA)

| Gerbang | Syarat | Hasil |
|---|---|---|
| L1+L2 | Gates 11/11 + G7 vs_vod tidak memburuk + Boss menilai frame baru ≥ lama | Gates 11/11 ✅ kedua klip; vs_vod tidak memburuk ✅ (tidak membaik juga — §2); **eye-check Boss ⏳ MENUNGGU** |
| L4+L5 | Waktu render tidak memburuk + gates + eye-check | L4 GAGAL (revert) · L5 hemat ≈ 0 — keduanya ditutup, bukan penghambat |
| Higiene | Binary mengecil dengan nol piksel berubah (gates 11/11 + md5 spot-check frame identik) | ✅ **LOLOS** — binary 40.338.680 → 27.475.112 B (−31,9%); gates higiene 11/11; frame f200/500/700 bit-identik (mean\|diff\| 0,0) (§5.7) |
| NO-GO | L1 membuat G7 vs_vod memburuk, atau Boss menilai warna baru lebih buruk → revert ke Bt601 | Tidak terpicu sejauh ini (vs_vod tidak memburuk) |

**Verdict sementara: GO BERSYARAT eye-check Boss (L1+L2).** Bila Boss menilai frame baru sama/lebih baik dari lama → 5e dinyatakan GO dan perubahan boleh dipromosikan ke template (baru saat itu). Bila Boss menilai warna baru lebih buruk → revert L1 ke Bt601, catat sebagai keputusan, L1 ditutup.

---

## Lampiran — file & md5

- Spec: `fase5e/nyolong_5e.json`, `fase5e/nenek_v2_5e.json` (salinan spec template + patch 5e)
- Render: `out/nyolong_5e.mp4` md5 `16e642ee29adb5120ac018e8b92c53da` (21.193.074 B) · `out/nenek_horor_v2_5e.mp4` md5 `e9df84bf66e8c0dda8d82a39f9b2377f` (27.980.292 B)
- Preview 480p: `out/preview_480p_nyolong_5e.mp4` · `out/preview_480p_nenek_v2_5e.mp4`
- Gates: `work/gates_nyolong_5e/gates_report.json` · `work/gates_nenek_5e/gates_report.json` (+ `.md`, `frames/`)
- SBS: `work/sbs/sbs_{nyolong,nenek}_f*.png` (8 gambar)
- **Higiene:** render `out/nyolong_5e_hygiene.mp4` md5 `40800358ed9c8d5772a055c26adadade` (21.193.074 B) · gates `work/gates_nyolong_hygiene/gates_report.json` (PASS 11/11) · spec `nyolong_5e_hygiene.json` · spot-check `work/spot_old_f{200,500,700}.png` + `work/spot_new_f{200,500,700}.png` (md5 identik) · log render `work/render_nyolong_hygiene.log` · log gates `work/gates_nyolong_hygiene.log`
- Catatan agen: `work/agen-a-l1l2.md` (L1+L2, L4, L5) · `work/agen-b-higiene.md` (234 baris, higiene read-only)
- Probe: `work/l4_probe/` · `work/l5_probe/` · `work/binary-pre-hygiene/clip-symbols-40338680`
- Log build: `work/build-hygiene.log` (gagal 1) · `work/build-hygiene2.log` (gagal 2) · `work/build-hygiene3.log` + `work/build-hygiene3b.log` (gagal 3/3b, patch belum berpengaruh) · `work/build-hygiene4.log` + `work/build-hygiene4b.log` (gagal 4/4b, prebuilt OK tapi bindgen libclang hilang) · `work/build-hygiene5.log` (gagal 5, link x264 _163 vs _164) · `work/build-hygiene6.log` (**sukses**, BUILD6_EXIT=0, binary 27.475.112 B)
- **Peringatan biner bersama:** `fase0-trial/target/release/clip` kini berisi build L1+L2 (40.338.680 B). Render template lama dengan binary ini ikut mendapat Bt709/48kHz; rebuild dari template menimpanya kembali.

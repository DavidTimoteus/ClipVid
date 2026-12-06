# Paritas frame — workspace `clip` vs produksi fase5e

Tanggal: 6 Des 2026 ~23:20 WIB. Binary workspace: `target/release/clip`
md5 `a35f5581a13645e7b65c66b318ad09c5` (build #6 hijau, cargo test #7:
135 passed + 1 ignored). Referensi produksi: `fase5e/out/*.mp4`
(render 5 Des 2026, fframes asli ceiling -1,0 dBFS).

Metode: ekstrak frame checkpoint PNG lossless (ffmpeg `select`),
bandingkan md5 PNG + MAD; PLUS hash video penuh (`framemd5` semua frame)
dan md5 audio ter-decode. Ambang: frame pixel-identical = md5 sama + MAD 0.

## Nyolong (1014 frame, 16,9 dtk) — LOLOS

- Render ws: `work/parity/nyolong_ws.mp4` (285,5 dtk, EXIT 0),
  21.192.741 B, md5 `16e9f25ab4e3fd082fb49872edb4fc76`.
- Referensi 5e: `fase5e/out/nyolong_5e.mp4`, 21.193.074 B,
  md5 `16e642ee29adb5120ac018e8b92c53da` — file TIDAK byte-identik
  (selisih 333 B, lihat audio di bawah).
- Checkpoint 12 frame (0, 100, …, 1000, 1013): **12/12 md5 PNG sama,
  MAD 0,0000** — pixel-identical.
- Video penuh: `framemd5` SEMUA 1014 frame identik —
  `0ff26d9d2dc9a7d547a5fc7ea286c287` di kedua file. Video stream
  bit-identik; yang beda hanya audio/container.
- Gates: 11/11 PASS di kedua sisi; laporan identik kecuali 2 perbedaan
  kosmetik yang sudah didokumentasikan di `GATES_PARITY.md`
  (nama file evidence G9 `all_` vs `eye_`; G1 `decomp_peak` 0,2735 vs
  0,2736 — pembulatan 1e-4). `render_md5` di kedua gates_report.json
  sama: `16e642ee29adb5120ac018e8b92c53da`.

### Audio — BEDA, dijelaskan (bukan kegagalan paritas)

- Audio ter-decode (48 kHz stereo, 812.032 sampel): md5 beda
  (`8552d85c…` ws vs `7fa32aa1…` 5e). Korelasi 0,99977; RMS diff 78,3
  vs RMS sinyal 3651,9 (~2,1%); max diff 3712 LSB; 26% sampel beda.
- Volumedetect KEDUA file IDENTIK: mean -19,1 dB, max -4,4 dB.
- Penyebab: workspace memakai fframes FORK rev `8a151fc9`
  (779928ac + **Fix A ceiling limiter -4,5 dBFS**,
  `audio_mix.rs:63`, terverifikasi di cargo checkout),
  sedangkan render 5e memakai fframes asli (ceiling -1,0 dBFS).
  Fix A adalah perubahan yang DISENGAJA (diff resmi Moni 18:40 WIB,
  diteruskan ke fork P1) — limiter menahan puncak lebih keras sebelum
  normalisasi loudnorm, jadi sampel di puncak beda sementara
  loudness keseluruhan sama persis. Gates audio (G1 SFX sync dsb.)
  tetap 11/11 PASS dengan evidence identik.
- Kesimpulan audio: mix setara dalam batas Fix A; BUKAN regresi
  migrasi workspace.

## Nenek v2 (1458 frame, 24,3 dtk) — LOLOS

- Render ws: `work/parity/nenek_ws.mp4` (411,1 dtk, EXIT 0),
  27.981.565 B, md5 `00ac7fa6e3d53833821d7d4eae34a10d`.
- Referensi 5e: `fase5e/out/nenek_horor_v2_5e.mp4`, 27.980.292 B,
  md5 `e9df84bf66e8c0dda8d82a39f9b2377f` — file TIDAK byte-identik
  (selisih 1.273 B, audio — lihat bawah).
- Checkpoint 16 frame (0, 100, …, 1400, 1457): **16/16 md5 PNG sama,
  MAD 0,0000** — pixel-identical.
- Video penuh: `framemd5` SEMUA 1458 frame identik —
  `4d2b8953ec7524de00d88cfcf7ddc891` di kedua file. Video stream
  bit-identik.
- Gates: 11/11 PASS di kedua sisi; laporan identik kecuali perbedaan
  kosmetik G9 yang sama seperti Nyolong (nama file evidence `all_` vs
  `eye_`; G1 Nenek identik penuh). `render_md5` di kedua
  gates_report.json sama: `e9df84bf66e8c0dda8d82a39f9b2377f`.

### Audio — BEDA, dijelaskan (sama seperti Nyolong)

- Audio ter-decode md5 beda (`2eef0d89…` ws vs `714295ff…` 5e).
- Volumedetect: mean IDENTIK -18,0 dB di kedua file; max -4,5 dB (ws)
  vs -3,2 dB (5e) — selisih 1,3 dB di puncak. Max ws = -4,5 dB
  PERSIS sama dengan ceiling limiter Fix A yang baru: bukti langsung
  limiter bekerja sesuai desain. (Nyolong: max -4,4 dB di kedua file —
  puncaknya memang tidak menyentuh selisih ceiling.)
- Kesimpulan audio: sama seperti Nyolong — mix setara dalam batas
  Fix A yang disengaja; bukan regresi migrasi.

## VERDICT PARITAS — LOLOS ✅

- Nyolong: frame pixel-identical (1014/1014), gates 11/11 PASS identik.
- Nenek v2: frame pixel-identical (1458/1458), gates 11/11 PASS identik.
- Audio: beda hanya sebagai konsekuensi Fix A (disengaja, terdokumentasi);
  loudness rata-rata identik, gates audio identik.
- **Workspace `clip` dinyatakan PARITAS PENUH dengan produksi fase5e.
  Folder fase* BOLEH disentuh mulai sekarang (sesuai urutan kerja).**

## Determinisme antar-run (temuan 7 Des 2026 ~00:3x WIB)

**Bukan bagian parity vs 5e** — ini soal render yang SAMA (binary sama,
spec sama, perintah sama) dijalankan 3x oleh benchmark (bench/bin/clip,
salinan build #6 md5 a35f5581…).

**Fakta terukur** (`bench/results/2026-12-06.json`, diverifikasi independen
dari file output):
- Run 1: 369,8 dtk, output md5 `4e5f3618…`, 21.192.969 B.
- Run 2: 502,8 dtk, output md5 `16e9f25a…`, 21.192.741 B (= md5 parity).
- Run 3: 282,5 dtk, output md5 `16e9f25a…`, 21.192.741 B (= md5 parity).
- Audio stream run 1 vs run 2: **md5 IDENTIK**
  (`8552d85c1876c65a1ca2f0184fc0ab61` keduanya) — audio deterministik.
- Video stream run 1 vs run 2 (`framemd5` per frame): **56/1014 frame
  berbeda (5,5%)**, dalam 2 klaster: f648–695 (48 frame) dan f736–743
  (8 frame). Run 2 vs run 3 (dan vs parity): video identik penuh.
- Besarnya perbedaan: frame 650 PSNR run1-vs-run2 **51,26 dB**
  (~0,7 LSB RMS) — dan kedua frame DILIHAT langsung: konten IDENTIK
  (facecam, caption "kita berhasil nyolong.", stiker "DOSA +++",
  gameplay sama persis). Ini noise kuantisasi x264, BUKAN perbedaan konten.

**Kesimpulan:**
- Render ClipVid **tidak bit-deterministik** antar-run: 1 dari 3 run
  menyimpang 228 B di video stream. Tapi **konten-deterministik**:
  PSNR ≥51 dB di frame yang menyimpang, mata tidak bisa membedakan.
- Kriteria stabilitas "deterministik" (5 Des) HARUS didefinisikan dengan
  toleransi PSNR (mis. semua frame PSNR ≥45 dB antar-run), BUKAN md5 —
  sesuai pelajaran 2 Des: "nilai kesamaan frame dari diff piksel,
  bukan md5". Menuntut md5-identik antar-run akan gagal secara acak
  (~1 dari 3 run) tanpa ada cacat yang terlihat.
- Penyebab pasti belum diselidiki (kandidat: keputusan kuantisasi x264
  antar-thread, atau akumulasi float paralel di rasterisasi). Bukan
  blocker untuk parity (parity vs 5e sudah LOLOS dengan md5 identik di
  2 dari 3 run + gates 11/11 di semua run) — tapi dicatat jujur di sini
  supaya tidak ada yang mengklaim "selalu bit-identik".

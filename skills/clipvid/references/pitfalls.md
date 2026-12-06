# Jebakan ClipVid — pelajaran Fase 0/1/2 (tiap butir pernah merusak satu render)

Baca ini SEBELUM debugging. Tiap jebakan di bawah sudah pernah terjadi dan
sudah ada gerbang/perbaikannya — mengulanginya berarti membuang satu render
(±4.5 menit Nyolong, ±30 menit Tawuran).

## 1. Lubang hitam 30f di batas segmen (Fase 1 §6.3 — CACAT TERBESAR)

- Gejala: frame di tengah dissolve (f500) hitam total; semua gerbang audio
  lolos; VFX pixel-check lolos (overlay di level video, tidak kena opacity
  scene). Hanya probe G7 clip 500 + eye-check f500 yang menangkap.
- Akar: `Overlap::Previous(0.5)` memperpanjang scene 30f, tapi fade-out
  dihitung dari durasi NOMINAL. S2 memudar ke 0 di global 472–502, S3 baru
  mulai 502.
- Perbaikan: `dur = frames + 30 bila fade_in` (satu baris, `components.rs`).
- Gerbang: G6b (probe luma tiap frame di [B−30, B+30]) + G6 + G7 + G9
  sebagai jaring pengaman. Fixture negatif HARUS gagal.

## 2. Ducking BGM flat (Fase 1 §6.1)

- Gejala: gap/voice BGM-band 1.01x (v5: 1.32x); gain BGM konstan.
- Akar: ducking fframes RANGE-based, bukan level-based. Satu voice track
  per segmen = ducking konstan sepanjang segmen.
- Perbaikan: voice per-CUE VTT + gap-filler tanpa `.voice()`.
- Jangan "perbaiki" dengan menaikkan depth_db — itu mengecilkan BGM di
  mana-mana, bukan membuatnya dinamis.

## 3. Audio game hilang di gap dialog (Fase 1 §6.2)

- Gejala: BGM-band RMS gap jatuh 0.0698 → 0.0098; LRA melonjak 9.4 → 16.1.
- Akar: efek samping split voice — gap antar-cue jadi sunyi kecuali BGM.
- Perbaikan: gap-filler track (VOD audio di gap, tanpa `.voice()`).
- Tanda: LRA jauh dari v5 padahal LUFS sudah -14.

## 4. Grade menghancurkan darks (Fase 1 §6.4 no. 3)

- Gejala: smoke f200 F1/RAW 0.62–0.68 di zona gameplay, facecam normal.
- Akar: SVG default `color-interpolation-filters="linearRGB"` — tiny-skia
  menerapkan matriks sRGB ke nilai linear.
- Perbaikan: `color-interpolation-filters="sRGB"` di SEMUA filter grade
  (di defs lib.rs — jangan dihapus saat refactor).

## 5. Vignette terlalu gelap di tepi bawah (Fase 1 §6.4 no. 4)

- Gejala: F1/RAW 0.82 di tepi bawah (v5: 1.00).
- Akar: radius radial-gradient % dihitung dari SETENGAH dimensi — padahal
  CSS/SVG % ellipse = LEBAR/TINGGI PENUH.
- Perbaikan: r = 0.75 (rx 810, ry 1035 — dalam 4% dari v5).

## 6. Gameplay menampilkan 60% BAWAH VOD + 480px hitam (Fase 1 §6.4 no. 1)

- Akar: image gameplay di y=0 (wrapper-local) — padahal tidak ada
  translate(0,540); koordinat image = ABSOLUT kanvas.
- Perbaikan: gameplay image y=540 (dari spec `gameplay.display`).
- Aturan: JANGAN pernah pakai koordinat wrapper-local; semua angka di
  spec adalah koordinat kanvas absolut.

## 7. Watermark/banner menembus outro (Fase 1 §6.4 no. 5)

- Gejala: f800 masih menampilkan pill + banner (v5 f800 bersih).
- Akar: range tampil 48..930 (dari catatan VERIFIKASI_v5 yang salah baca).
- Perbaikan: tampil 48..774 (segmen saja — outro_start).

## 8. Koordinat facecam dari ringkasan (Fase 0 §5 no. 7)

- Gejala: PiP menampilkan dinding/area salah di kedua engine.
- Akar: (996,404) dari ringkasan = koordinat ruang kerja 1280-lebar,
  BUKAN piksel VOD 1920×1080. Benar: (1560,820) 360×180 dari
  `hf/index.html`.
- Aturan: geometri komponen otoritatif MENGALAHKAN catatan ringkasan.
  Selalu baca komponen/sumber asli.

## 9. Font "Kanit Black" tidak ditemukan (Fase 0 §5 no. 4)

- Akar: family name TTF (nameID 16) = "Kanit", subfamily (17) = "Black".
  fframes resolve by family name.
- Perbaikan: `.font("Kanit", 72)` + `font-family="Kanit"`.

## 10. Link `libx264` hilang (Fase 1 §6.5, Fase 2 §7)

- Gejala: rebuild pasca-restart gagal `rust-lld: error: unable to find
  library -lx264`.
- Akar: tidak ada dev symlink (hanya runtime berversi `libx264.so.164`);
  symlink di `target/.../dist/lib` HILANG bila `cargo clean`.
- Perbaikan: `scripts/ensure-libx264.sh` (idempotent) + cadangan
  `~/.local/lib/libx264.so`. Jalankan sebelum build bila ragu.
- **DILARANG:** `.cargo/config.toml` rustflags `-L` — menginvalidasi
  fingerprint SEMUA crate → rebuild ffmpeg 9.0 dari source + configure
  gagal (terbukti Fase 2, dipulihkan 65 dtk setelah symlink dikembalikan).

## 11. Ekstraksi frame `select` dari VOD 3.1 GB SANGAT lambat

- ~15–20 menit untuk 3 frame (frame 70926 butuh 20 menit CPU).
- Aturan gerbang: ekstrak sekali, pakai ulang (skip bila file ada); jangan
  re-ekstrak tiap run. Cache VOD Fase 1 (`work/gate_video/src_*.png`)
  dipakai langsung via `spec.src_frame_cache`.

## 12. Korelasi template mentah TIDAK VALID untuk SFX dalam mix keras

- Pearson waveform mentah gagal untuk: pulsa jarang (lockon r=0.013),
  ramp halus (riser r=0.030), boom frekuensi-rendah (braam r=0.394).
- Uji kehadiran SFX pakai dekomposisi energi/spektral di pita yang benar
  (peak/baseline ≥ 1.25x) — BUKAN r ≥ 0.7.
- Korelasi template langsung gagal untuk SFX yang tenggelam di bawah
  dialog+BGM (scratch, Faaah) — itu keterbatasan metode, bukan cacat render.

## 13. Loudnorm single-pass bisa outlier

- Fase 0: loudnorm `input_i` -12.68 pada file yang ebur128-nya -14.0
  (dua implementasi BS.1770 independen sepakat -14.0).
- loudnorm HANYA bukti silang; penentu = ebur128 + `audio analyze`.

## 14. Cold build 51 menit — biaya satu kali, bukan per klip

- `ffmpeg-sys-fframes` membangun ffmpeg 9.0 dari source 2x (prebuilt
  tidak terunduh). Target dir bersama Fase 0 WAJIB dipakai ulang
  (`CARGO_TARGET_DIR=.../fase0-trial/target`) — JANGAN `cargo clean`
  target dir itu, JANGAN build dengan target dir lain.
- Bila VM di-reset dan toolchain apt hilang (nasm/yasm/clang — terjadi
  4 Des malam): install ulang via apt (`apt-get update && apt-get
  install -y nasm yasm clang`) SEBELUM build apa pun yang butuh rebuild
  ffmpeg. Dan pin `Cargo.lock` template ke Fase 0 (lock fresh me-resolve
  versi crate build-script berbeda → fingerprint berubah → ffmpeg
  rebuild dari source).
- `cargo`/`rustc` TIDAK di PATH default — rustup di `~/.cargo/bin`.

## 15. `sed -i` GAGAL di VM ini (EPERM) — pakai `muse.edit`

- VM memblokir syscall tertentu bahkan untuk root. Jangan buang waktu
  mengulang perintah yang sama — pakai tool yang bekerja.

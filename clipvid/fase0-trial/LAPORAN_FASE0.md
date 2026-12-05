# LAPORAN FASE 0 — Trial fframes untuk ClipVid (super engine Rust)

**Tanggal:** 4 Desember 2026 (15:45–17:05 WIB)
**Perintah:** Boss 4 Des 12:45 WIB — "kerjakan setelah tawuran" (Tawuran Bar v2d live 15:36 WIB, duplikat dihapus 15:43 WIB → trial jalan 15:45 WIB)
**Lokasi kerja:** `~/workspace/motion-klip/super-engine-rust/fase0-trial/`
**Referensi:** `~/workspace/motion-klip/super-engine-rust/RENCANA.md`, `PRD.md`, `design.md` (DRAFT — TBD menunggu trial ini); analisis fframes di `~/workspace/fframes-analysis/ANALISIS.md`
**Status:** SELESAI — verdict di §8

---

## 1. Ringkasan eksekutif

- **fframes v1.4.2 (commit 779928ac) BERHASIL me-render klip portrait 1080×1920 @ 60fps di VM ini** — backend CPU tiny-skia (VM tidak punya GPU; backend Skia GPU + preview window tidak dicoba, sesuai rencana).
- **Kecepatan render (konten + resolusi + jumlah frame SAMA, 600 frame / 10 dtk): fframes 102,9 dtk vs HyperFrames 342,0 dtk → 3,32× lebih cepat** (rentang semua kombinasi run: 2,2–3,7×). Bukan "30×" — angka upstream itu bench stress-test SVG, bukan workload klip (sudah diperingatkan di ANALISIS.md, sekarang terkonfirmasi oleh pengukuran sendiri).
- **TBD (a) — facecam PiP + border torn-cut: YA, BISA.** `Clip::new` + `clipPath` SVG + poligon putih = PiP facecam ter-crop benar (wajah Windah terverifikasi di frame 5,4 dtk). Tidak butuh komponen di luar SVG polos.
- **TBD (b) — `normalize_lufs` ganti loudnorm −14 LUFS: YA.** File hasil render diukur independen (ffmpeg ebur128, BS.1770): **−14,0 LUFS, true peak −2,4 dBTP** — tepat sasaran.
- **Verdict: GO (bersyarat) → lanjut Fase 1** (prototype satu klip pendek end-to-end). Syaratnya di §8: Fase 1 harus membuktikan fitur yang BELUM diuji di trial ini (dissolve antar-segmen, SFX per-hit, mix multi-track + ducking, VFX sprite, watermark/outro) sebelum ada keputusan produksi.

---

## 2. Apa yang di-render

### 2.1. `captions-portrait` — contoh captions bawaan fframes, di canvas portrait
- Port dari `examples/captions/` (clone lokal `~/workspace/fframes-analysis/`): satu treatment **Highlight**, `CaptionRect(90, 1300, 900, 420)`, DM Sans 58/500, warna aktif `#77e6cf` / upcoming `#64748b` / spoken `#f4f7fb`, outline `#0c1423` 2.0.
- Canvas **1080×1920 @ 60fps, 8 dtk (480 frame)**, tanpa audio.
- Output: `out/captions_portrait.mp4` — 826.647 B, 480f, 60fps, H.264.
- Verifikasi visual: frame 2,2 dtk dilihat — "One track, four **ways** to read." dengan kata aktif teal, kata sudah-diucap putih, kata mendatang abu-abu. Benar.

### 2.2. `tawuran-clip` — satu jendela Clip dari footage VOD nyata
- Sumber: `~/workspace/motion-klip/tawuran-bar-lucia/raw/tawuran_bar_3vs1_raw.mp4` (md5 `d09f09daf0aae8a261490896635ef468`, 1920×1080 60fps, VOD-GAMEPLAY #2).
- Jendela: **raw 20,0–30,0 dtk = frame klip 1200–1800** (adegan lingkaran, tamparan di frame 1366/1430/1505). Durasi 10 dtk (600 frame).
- Komposisi (semua angka terukur dari build Tawuran v2d):
  - Footage utama cover-fit: display 3413,33×1920 di x=−1166,67 (`preserveAspectRatio="none"`).
  - Facecam PiP: crop source rect **(1560,820) 360×180** (kotak webcam dalam piksel VOD) ke box 360×180 di (40,1560), skala 1,0; border torn-cut = poligon putih jagged (±4px) di belakangnya.
  - Captions: `CaptionRect(60, 1150, 960, 280)`, Kanit 64/900, Highlight, aktif `#ffd166` / upcoming `#c0c5ce` / spoken `#ffffff`, outline hitam 3.0.
  - Word-track: 12 kata dari `hf/words.js` (timing VTT asli, relatif-video): "gua tampar ah. Oh, gua selepet Sini ayo. Gua udah nge-gym nih." (cue 1,933–10,0 dtk). **Tidak ada timing yang dikarang.**
  - Label: "FASE 0 — TAWURAN 20–30s" (Kanit 900, 28px).
  - Audio: `AudioTrack::new("tawuran_raw.mp4", 0..10s).offset(20.).normalize_lufs(-14.)`.
- Output: `out/tawuran_clip.mp4` — md5 `9257f89c02c01cc3f04dcfba29e672e7`, 600f video + audio AAC 44,1 kHz stereo 193 kbps, 10,000 dtk.
- Verifikasi visual: frame 2,2 / 5,4 / 9,4 dtk dilihat. Kata aktif tepat ("tampar" di 2,2 dtk, "Sini" di 5,4 dtk, gold). PiP menampilkan wajah Windah (mata + bahu) di dalam border putih — **benar setelah perbaikan koordinat (lihat §5 no. 7)**.

### 2.3. `hf-10s` — pembanding HyperFrames, konten IDENTIK
- Proyek minimal di `hf-10s/` (index.html + words-10s.js + gsap.min.js + Kanit-Black.ttf + source.mp4 symlink ke raw Tawuran; node_modules symlink ke `hiu-hyperframes/hf/node_modules`, hyperframes 0.10.10 terverifikasi).
- Geometri dicerminkan 1:1 dari tawuran-clip: main video 3413,33×1920 di left −1166,67; PiP border (34,1554,372,192) + box (40,1560,360,180) + video 1920×1080 di (−1520,740); #subs top 1150 left 60 width 960, Kanit 900 64px; label (36,36,560,52); `<audio>` 0–10 dtk, data-media-start 20.
- `hyperframes check` LOLOS (0 error, 0 warning).
- Output: `out/hf_10s_final.mp4` — 600f, 60fps, 1080×1920, H.264 + AAC 48 kHz, 10,000 dtk.

---

## 3. Angka ukur (hanya yang diukur di VM ini)

### 3.1. Build pertama (cold build) — BUKAN waktu render
| Item | Angka |
|---|---|
| Cold build `cargo build --release` (fframes + ffmpeg-sys) | **3064 dtk (51 mnt 03 dtk)**, exit 0 |
| `target/` setelah cold build | ~2,4 GB |
| Binary `captions-portrait` / `tawuran-clip` | ~39,9 MB / ~40,0 MB |
| Incremental rebuild (1 file berubah) | 54,58 dtk dan 57,64 dtk (2 kali ukur) |

**Catatan cold build:** `ffmpeg-sys-fframes` membangun **ffmpeg 9.0 dari source, DUA kali** (dua build unit dengan fingerprint berbeda, masing-masing pohon ffmpeg-9.0 sendiri) — download prebuilt TIDAK terjadi, fallback ke source. `make -j 4`. RAM sempat turun ke 549 MB tersedia di tengah build (tidak OOM). Ini biaya satu kali; rebuild berikutnya hitungan detik–menit.

### 3.2. Render — konten + resolusi + frame SAMA (600 frame, 1080×1920, 60fps)
| Engine | Run | Wall time | fps render | Catatan |
|---|---|---|---|---|
| fframes `tawuran-clip` | 1 | 137,7 dtk | 4,36 | PiP crop masih salah (996,404) — lihat §5 no. 7 |
| fframes `tawuran-clip` | 2 (final) | **102,9 dtk** | **5,83** | Kode final, PiP benar |
| fframes `captions-portrait` | 1 | 9,1 dtk (480f) | 52,6 | Tanpa video/audio — hanya SVG + teks |
| HyperFrames `final` (high, 60fps) | 1 | 379,1 dtk | 1,58 | PiP crop masih salah (offset lama) |
| HyperFrames `final` (high, 60fps) | 2 (final) | **342,0 dtk** | **1,75** | Kode final, PiP benar; capture 321,1 dtk |
| HyperFrames `preview` (draft, FPS=60) | 1 | **299,8 dtk** | **2,00** | Sekunder; capture 267,8 dtk (draft ~17% lebih cepat dari high) |

**Rasio (headline): 342,0 / 102,9 = 3,32×** fframes lebih cepat dari HyperFrames final. Rentang semua kombinasi run yang diukur: **2,2–3,7×** (terendah 299,8/137,7 vs preview; tertinggi 379,1/102,9 vs final). Terhadap profil preview (draft) pun fframes masih 2,2–2,9× lebih cepat. Varians antar-run di VM bersama ini nyata (fframes 102,9↔137,7 dtk; HF 342,0↔379,1 dtk) — angka single-run berisik, tapi **fframes lebih cepat di SEMUA kombinasi**.

**Breakdown HyperFrames** (dari report.json): run 1 — compile 7,7 dtk · extract 21,0 dtk · audio 29,2 dtk · probe 3,0 dtk · setup 0,0 dtk · **capture 331,2 dtk (5 mnt 31 dtk — 87% waktu)** · encode (selama capture) 331,2 dtk · assemble 1,0 dtk. Peak RSS ≈ 2139 MB. Run 2 — compile 3,4 dtk · extract 0,0 dtk · audio 26,8 dtk · probe 2,6 dtk · setup 0,1 dtk · **capture 321,1 dtk** · assemble 0,9 dtk. Peak RSS ≈ 2292 MB. Capture per-frame Chrome (~0,55 dtk/frame) adalah bottleneck HyperFrames; fframes menghabiskan waktunya di decode video + rasterisasi tiny-skia + encode x264.

**Proyeksi ke klip penuh 56,7 dtk (Tawuran v2d):** fframes ≈ 103 × 5,67 ≈ **9,7 menit**; HyperFrames final ≈ 342 × 5,67 ≈ **32,3 menit**. Penghematan nyata ~22 menit per klip — TAPI proyeksi ini linear dari jendela 10 dtk dan belum termasuk elemen klip penuh (multi-segmen, SFX, VFX) yang belum diuji.

### 3.3. Lingkungan saat ukur
VM: 4 CPU (1,5 efektif), 7,7 GB RAM (~1,3 GB tersedia saat render), 60 GB disk kosong, root. **Tidak ada benchmark:baseline yang berjalan bersamaan** saat render diukur (dicek via `ps` sebelum tiap run; cron benchmark tidak terlihat aktif). Render fframes dan HyperFrames TIDAK pernah dijalankan bersamaan.

---

## 4. Jawaban TBD

### (a) Apakah `Clip::new` cukup untuk facecam PiP + border torn-cut putih?
**YA — terbukti dengan render + mata.** Mekanismenya:
- `Clip::new("tawuran_raw.mp4", 20.0..30.0)` dipakai DUA kali (footage utama + PiP) — dua decode independen dari file yang sama, keduanya jalan.
- Crop PiP = SVG `clipPath` rect + `<image>` dengan offset negatif (pola yang sama seperti CSS overflow di HyperFrames). Terverifikasi visual: wajah Windah tampil benar di box 360×180.
- Border torn-cut = **poligon SVG putih biasa** (titik-titik jagged ±4px) di belakang box. Render dengan benar; tidak butuh shader, tidak butuh komponen khusus fframes.
- **Batasan yang dicatat:** poligon trial ini kasar (±4px, 12 titik) — tampilan torn-cut "kertas sobek" yang halus seperti di klip produksi butuh poligon lebih rapat + mungkin dua lapis (bayangan + putih). Itu pekerjaan detailing di Fase 1, bukan blocker arsitektur. Yang juga BELUM diuji: PiP yang ukurannya berubah per-frame (zoom/pan facecam) — secara API itu hanya mengubah atribut `x/y/width/height` per frame, jadi tidak ada alasan arsitektural ia gagal, tapi belum dibuktikan.

### (b) Apakah `normalize_lufs` fframes bisa menggantikan loudnorm −14 LUFS?
**YA — terukur independen.**
| Metode ukur | Integrated | True peak |
|---|---|---|
| fframes `tawuran-clip audio analyze` (mix internal) | −14,0 LUFS | −2,8 dBTP |
| ffmpeg `ebur128` pada `out/tawuran_clip.mp4` (BS.1770) | **−14,0 LUFS** | **−2,4 dBFS** |
| ffmpeg `loudnorm` single-pass `input_i` pada file yang sama | −12,68 LUFS | −2,39 dBTP |

- Dua implementasi BS.1770 yang independen (fframes analyze + ffmpeg ebur128) **sepakat di −14,0 LUFS** — target tercapai tepat, TP jauh di bawah batas −1 dBTP, 0 clipped sample.
- Angka loudnorm `input_i` −12,68 adalah **outlier** (kemungkinan artefak pengukuran single-pass loudnorm itu sendiri — ia mengukur sambil menormalisasi dinamis; `output_i` −12,96 dengan `target_offset` −1,04 mengonfirmasi jalurnya berbeda). Saya tidak menyembunyikan angka ini, tapi saya percaya ebur128 + analyze karena keduanya implementasi BS.1770 murni tanpa normalisasi aktif.
- **Catatan:** audio output fframes = **44,1 kHz** (mix rate internal fframes), sumber 48 kHz → di-resample. AAC 193 kbps. Untuk klip produksi, resample 48→44,1 kHz ini perlu dicatat di gate (bukan masalah kualitas yang terdengar, tapi spesifikasi output berubah dari standar klip −14 LUFS/48 kHz).

---

## 5. Masalah yang ditemui + solusi

| # | Masalah | Solusi |
|---|---|---|
| 1 | Rust BELUM terpasang di VM | rustup: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh && sh /tmp/rustup-init.sh -y --default-toolchain stable --profile minimal` → rustc/cargo **1.100.1** di `~/.cargo/bin`. |
| 2 | Dependensi sistem belum ada | apt (root): yasm, nasm, clang, libclang-dev, ninja-build, libx264-dev, libx265-dev, libopus-dev, libvpx-dev, libasound2-dev, pkg-config. `APT_EXIT=0`. |
| 3 | Cold build 51 menit — ffmpeg 9.0 di-build dari source 2× | Diterima sebagai biaya satu kali; dicatat terpisah dari waktu render. Penyebab: prebuilt ffmpeg tidak terunduh (kemungkinan tidak ada artefak yang cocok untuk target ini) → fallback source. Rebuild inkremental 55–58 dtk. |
| 4 | `inspect` gagal: font "Kanit Black" tidak ditemukan | Akar: family name TTF (nameID 16) = **"Kanit"**, subfamily (17) = "Black" — fframes resolve by family name. Perbaiki: `.font("Kanit", 64)` + `font-family="Kanit"`. Re-inspect: 41 frame, no problems. **Pelajaran: baca komponen/sumber asli, jangan percaya ringkasan nama font.** |
| 5 | `/home/hatch` mode 2770 → HyperFrames CLI menolak cache group-writable | `chmod go-w` (750), sama seperti `apply-vm-tuning.sh`. |
| 6 | HyperFrames `check`: kontras kata upcoming #aeb4c0 = 2,5:1 (< 3:1) | Upcoming → **#c0c5ce** di KEDUA engine (supaya perbandingan tetap identik). Check lolos 0 error. |
| 7 | **PiP crop SALAH di kedua engine** — koordinat (996,404) dari ringkasan, BUKAN piksel VOD | Akar: (996,404) adalah koordinat ruang kerja 1280-lebar dari catatan v2d, bukan piksel VOD 1920×1080. Koordinat benar dari `hf/index.html` Tawuran: **crop 360×180 @ (1560,820)**. Diperbaiki di `tawuran_clip.rs` (skala 1,0; image 1920×1080 di (−1520,740)) DAN `hf-10s/index.html` (video 1920×1080 di left −1520px, top 740px). Diverifikasi mata: frame 5,4 dtk fframes kini menampilkan wajah Windah. **Pelajaran: geometri komponen otoritatif mengalahkan catatan ringkasan (pelajaran lama yang terulang).** |

---

## 6. Yang TIDAK diuji di Fase 0 (jangan diklaim sudah terbukti)

- **Multi-segmen + dissolve 0,5 dtk antar-segmen** (trial ini 1 segmen kontinu 10 dtk).
- **SFX per-hit dengan timing 1–2f sebelum kontak + VFX sprite** (tidak ada SFX/VFX di trial ini).
- **Mix multi-track + ducking BGM di bawah dialog** (hanya 1 track audio file).
- **Watermark + outro 4 dtk + loudnorm akhir multi-track.**
- **Skala penuh 56,7 dtk** — proyeksi §3.2 linear, belum diukur.
- **Perbedaan warna antar-engine (ditemukan, belum dipecahkan):** frame yang sama (5,4 dtk) diukur mean luma **fframes 41,9 vs HyperFrames 39,2** (Δ2,7, ~6,5% lebih gelap di HF); di 2,2 dtk 42,0 vs 40,6 (Δ1,4). Kemungkinan penyebab: konversi YUV→RGB limited-range (video Chrome) vs full-range (ffmpeg swscale di fframes) + perbedaan encode. Selisihnya kecil tapi NYATA dan terlihat mata — **Fase 1 wajib memeriksa pipeline warna fframes terhadap tampilan produksi** (frame referensi v2d) sebelum ada klaim "pixel-equivalent".
- **Shader VFX** — sengaja TIDAK diuji: butuh backend GPU Skia, VM tidak punya GPU. VFX produksi harus SVG polos (sesuai desain).
- **Preview window / web editor** — tidak bisa jalan di VM headless (tanpa GPU/display).
- **Peak RAM fframes** — tidak diukur presisi (render jalan lancar dengan ~1,3 GB tersedia; HF peak 2139 MB tercatat untuk perbandingan).

---

## 7. File & artefak trial

- Crate: `~/workspace/motion-klip/super-engine-rust/fase0-trial/` — `Cargo.toml`, `src/bin/captions_portrait.rs`, `src/bin/tawuran_clip.rs`, `media/` (tawuran_raw.mp4 symlink, Kanit-Black.ttf, DMSans-Medium.ttf, speech.json, tawuran_words.captions.json), `hf-10s/` (proyek pembanding), `out/` (hasil render), `strip.png`, `frames_check/` + `frames_check2/` + `frames_captions/` + `frames_hf/` (frame verifikasi visual).
- `out/captions_portrait.mp4` (826.647 B, 480f), `out/tawuran_clip.mp4` md5 `9257f89c02c01cc3f04dcfba29e672e7`, `out/hf_10s_final.mp4` md5 `b500e29ddd55a0d7f74c289bfa35da42` (run 2 final; run 1 md5 `4dc0b3943be305566087c9fcedf28103`), `out/hf_10s_preview60.mp4` md5 `65a4c2c35077ca64807db7636e7c121e` (preview, draft, FPS 60).
- Report HyperFrames: `hf-10s/work/runs/20261204-094929-253795/report.json` (final run 1), `hf-10s/work/runs/20261204-095846-277026/report.json` (final run 2), `hf-10s/work/runs/20261204-100532-2942/report.json` (preview).
- **Tidak ada yang di-push ke GitHub, tidak ada yang disimpan ke Drive** (sesuai perintah).

---

## 8. VERDIK: **GO (bersyarat) → lanjut Fase 1**

**Alasan GO:** kriteria Fase 0 adalah "menang JELAS di workload klip nyata ATAU berhenti". Pada workload klip nyata yang diuji (footage VOD + PiP + captions kata-per-kata + audio −14 LUFS, 600 frame portrait 60fps), fframes CPU **2,2–3,7× lebih cepat** dari HyperFrames (headline 3,32× vs profil final) — itu kemenangan yang jelas, bukan noise (fframes lebih cepat di SEMUA kombinasi run, termasuk melawan profil preview/draft). Kedua TBD terjawab YA dengan bukti render + pengukuran independen. Cold build 51 menit itu biaya satu kali, bukan biaya per klip.

**Syarat (mengikat untuk Fase 1):**
1. Fase 1 = rebuild SATU klip pendek yang sudah valid, end-to-end di Rust — **BUKAN Tawuran** (terlalu kompleks untuk prototype pertama).
2. Fase 1 WAJIB membuktikan yang belum diuji di sini: dissolve antar-segmen, SFX per-hit (onset 1–2f sebelum kontak), mix multi-track + ducking, VFX sprite SVG, watermark + outro — dan lolos 10/10 gerbang audit yang sama seperti klip HyperFrames.
3. Bila salah satu dari (2) gagal atau render penuh 56,7 dtk tidak lebih cepat secara signifikan, **berhenti** — jangan paksakan migrasi.
4. Tetap: tidak ada shader VFX (CPU-only), tidak ada klaim "30×", semua angka dari pengukuran VM ini.

**Yang harus diperbarui di PRD.md / design.md (masih DRAFT) setelah trial ini:**
- **NFR-1 (target kecepatan render): isi dengan angka ukur — ~3,3× vs HyperFrames final pada 600f portrait (bukan 30×).**
- TBD (a) → TERJAWAB: Clip + clipPath + poligon SVG cukup untuk PiP + torn-cut.
- TBD (b) → TERJAWAB: normalize_lufs(−14) menghasilkan file −14,0 LUFS / TP −2,4 dBTP (ebur128); catat output audio 44,1 kHz.
- Tambah catatan: cold build ~51 mnt (ffmpeg 9.0 dari source 2×); font di-resolve by family name ("Kanit", bukan "Kanit Black"); koordinat facecam otoritatif = (1560,820) 360×180 dalam piksel VOD.

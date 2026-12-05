# Temuan RE (c) — Profiling Gates Python ClipVid

**Tanggal:** 5 Des 2026 · **Riset saja** — tidak ada kode diubah, tidak ada push,
tidak ada kontak Boss.
**Otorisasi (skill REA):** proyek milik Boss sendiri (ClipVid / super-engine-rust)
— gate kondisi 1 terpenuhi (user owns the artifact).
**Yang dibaca:** `RENCANA-FASE5-FULL-RUST.md` §3, `fase2-gates/LAPORAN_FASE2.md`,
`run_gates.py` + `gates/*.py` + `specs/*.json` + semua `results/*/gates_report.json`.
**Yang dijalankan:** SATU run gates lengkap (Nyolong, spec `nyolong_f1.json`,
5 Des 2026) + penghitung invokasi ffmpeg via PATH-shim (tanpa ubah kode).

---

## §1 — Peta kode per gerbang (dari sumber asli)

Lokasi: `~/workspace/motion-klip/super-engine-rust/fase2-gates/`

### Baris kode — klaim rencana TERVERIFIKASI

| Bagian | Baris |
|---|---|
| `run_gates.py` | 203 |
| `gates/audio_gates.py` (G1, G2, G4, G5) | 318 |
| `gates/video_gates.py` (G6, G7, G8, G10) | 232 |
| `gates/common.py` | 259 |
| `gates/loudnorm_gate.py` (G3) | 68 |
| `gates/eye_gate.py` (G9) | 71 |
| `gates/blackhole_gate.py` (G6b) | 80 |
| `gates/__init__.py` | 1 |
| **Subtotal runner + gates** | **1.232** (= klaim rencana "1.232") |
| `fixtures/make_blackhole_fixture.py` | 60 |
| **Total incl. fixture** | **1.292** (= klaim rencana "1.292") |
| `run_gates.sh` | 11 |

Import di seluruh suite — **hanya** `numpy 1.26.4`, `scipy.signal`
(`butter`, `sosfiltfilt`), `PIL 10.2.0`, stdlib, dan `ffmpeg` CLI via
`subprocess`. **Tidak ada librosa / torch / OpenCV** — klaim rencana benar.

### Tabel per gerbang

| Gerbang | Input | Library / fungsi | Sensitif numerik? |
|---|---|---|---|
| **G1** SFX sync (`audio_gates.py:38`) | render + RAW dialog + v5_final + template SFX per klip (spec `sfx[]`) | `common.decode_audio` (ffmpeg f32le 48 kHz), `common.band` (butter 4th-order SOS + `sosfiltfilt`), `common.env` (RMS/frame), `common.wav_corr` (lag-search Pearson ±480 sampel, step 48), least-squares gain `g = dot(f1,raw)/dot(raw,raw)`, `peak/median` envelope diff | **YA — paling sensitif ke-2.** Rasio `peak/baseline` dekomposisi; template-r untuk Faaah di level noise (0,04–0,20) sehingga argmax lag tidak stabil, TAPI template-r bukan penentu untuk Faaah (hanya rasio dekomposisi yang menentukan). Untuk SFX yang diputuskan template (ka-ching 0,512; sub-bass 0,813; BRUH 0,657) margin ≥ 0,2 — aman. |
| **G2** BGM + ducking (`audio_gates.py:106`) | render + RAW + template BGM + template Scheming (spec `bgm[]`, `ducking`) | Sama seperti G1: `decode_audio`, `band`, `env`, least-squares gain, dot-product gain per jendela 0,5 dtk | Sedang. Filter SOS sama seperti G1 (validasi silang gratis bila G2 di-port duluan). Margin verdict besar (lihat §3). |
| **G3** Loudnorm (`loudnorm_gate.py:18`) | render saja | **ffmpeg CLI saja**: `ebur128=framelog=verbose` + `loudnorm` single-pass (print_format=json); parse teks/JSON | **TIDAK — nol kode numerik.** Angka dihitung binary ffmpeg yang sama; port Rust = panggil subprocess + parse. Catatan: ebur128 ffmpeg 8.1.2 TIDAK mencetak true peak — TP diambil dari `loudnorm input_tp` (sudah benar di kode). |
| **G4** Dominance + A/V (`audio_gates.py:190`) | render + v5_final + RAW + WORDS (spec `dominance[]`, `dominance_corr_windows_frames`, `dominance_corr0_min`) | `common.onset_rise` (RMS/frame → rise → smooth 3-tap), `onset_of` (argmax ±6f), `common.lowpass` (butter low 2 kHz), `common.xcorr_lag` (FFT rfft, lag ±60 ms), korelasi broadband gabungan jendela `num/sqrt(sum_x2·sum_y2)` | **YA — PALING sensitif.** Onset = argmax integer; delta persis di tol (±2/±3). Korelasi broadband Nenek 0,903 vs min 0,9 (margin 0,003 — lihat §4.1). |
| **G5** Word audit (`audio_gates.py:277`) | render + WORDS (spec `word_audit`) | `onset_rise` + `onset_of` per kata (sama seperti G4) | Sedang. Berbagi `onset_rise` dengan G4; verdict = hitungan kata (margin 3 kata Nyolong, 7 kata Nenek). |
| **G6** CUT COUNT (`video_gates.py:38`) | render saja | **ffmpeg CLI saja**: `blackdetect=d=0.1 -an` (default); parse `black_start/end` | **TIDAK — nol kode numerik.** |
| **G6b** Lubang-hitam (`blackhole_gate.py:47`) | render (spec `dissolve`, `probes.crop_final`) | `extract_frames` (ffmpeg `select`, step 2, ±30f per boundary) + `frame_luma` (PIL `convert("L")` + mean) + ambang absolut | Ringan. Satu-satunya operasi numerik = mean luma PIL. Margin ambang tipis (12,82 vs 12 — §3). Wajib hand-roll luma 601. |
| **G7** Frame identity (`video_gates.py:46`) | render + VOD (cache) + v5_final (spec `segments`, `probes`) | `extract_frames`, PIL `convert("L")`, **`Image.LANCZOS` resize crop VOD** (`video_gates.py:34`), `mean|diff|`, Pearson r, logika penengah (arbiter bila `r < arbiter_max_r` 0,5) | **YA — paling sensitif ke-3.** `mean|diff|` clip 700 = 12,02 vs maks 12 (margin 0,02 = 0,17%). Luma 601 vs 709 dan Lanczos PIL vs crate `image` adalah risiko utamanya. Verdict DILINDUNGI arbiter (vs_ref 4,67). |
| **G8** VFX presence (`video_gates.py:105`) | render (spec `vfx`) | `extract_frames`, `frame_rgb`, threshold RGB (merah >180/<80/<80; emas >200/>180/<100; hijau <100/>180/<150), flash = selisih mean luma dalam lingkaran (PIL `convert("L")`) | Ringan. Semua cek berbasis fraksi piksel dengan margin 3–25× (§3). |
| **G9** Eye-check (`eye_gate.py:36`) | render (spec `eye_check`, `probes.crop_final`) | `extract_frames`, `frame_luma` (PIL `convert("L")`), contact sheet PIL `resize((270,480))` **default resample (BICUBIC, bukan Lanczos)** + paste | Ringan (angka). Contact sheet hanya untuk mata manusia — parity piksel tidak dituntut. Verdict akhir tetap manusia (`eye_check_human_required: true` di JSON). |
| **G10** Outro residue (`video_gates.py:190`) | render (spec `outro`) | `extract_frames`, `frame_rgb`, fraksi piksel biru (`B > R+30` dan `B > 80`) di band bawah 1750–1920 | Ringan. Nilai biner (0,000 / 1,000) vs ambang 0,3 — margin total. |

### Fungsi sensitif numerik — lokasi persis

- `common.py:47-48` — `band()`: `butter(4, [lo,hi], btype="band", fs=48000, output="sos")` + `sosfiltfilt`. **Satu-satunya pemakaian butter/sosfiltfilt di suite** (klaim rencana benar). Dipakai G1, G2, dan (via `lowpass`, `common.py:52-53`) G4.
- `common.py:56-61` — `wav_corr()`: lag-search Pearson, `step=48`, `span=480`.
- `common.py:64-77` — `xcorr_lag()`: FFT `rfft` + normalisasi `sqrt(sum a² · sum b²)`.
- `common.py:80-94` — `onset_rise()` / `onset_of()`: RMS/frame (SPF=800), `rise[2:] = rms[2:]-rms[:-2]`, smooth `ones(3)/3`, argmax ±6 frame.
- `common.py:148` + `video_gates.py:27-28,181-182` — PIL `convert("L")` = **ITU-R 601** (0,299/0,587/0,114). Dipakai G6b, G7, G8 (flash), G9.
- `video_gates.py:34` — `Image.LANCZOS` resize crop VOD ke `probe["resize"]` (480×400). **Satu-satunya Lanczos di suite.**
- `common.py:155` — `ebur128()` parse; `common.py:180` — `loudnorm_measure()` parse JSON; `common.py:216` — `blackdetect()` parse. Semua via ffmpeg CLI.

---

## §2 — Profiling: pembagian waktu per gerbang

### Run baru (5 Des 2026, satu-satunya re-run) — Nyolong, spec `nyolong_f1.json`

Perintah (PATH-shim penghitung ffmpeg, tanpa ubah kode):

```
PATH=/tmp/ffmpeg-count:$PATH python3 run_gates.py --spec specs/nyolong_f1.json \
    --out results/re-c-gates-nyolong-f1
```

Hasil: **VERDIK PASS — 11/11 PASS, 177,0 dtk**, render md5 `3e7bd4c8…`
(cocok spec). Laporan: `fase2-gates/results/re-c-gates-nyolong-f1/gates_report.json`.

| Gerbang | Run baru 5 Des | Run Fase 2 (4 Des, `nyolong_f1-verify`) | Keterangan |
|---|---|---|---|
| G6b | **67,5 dtk (38%)** | 33,3 dtk (38%) | 2× ekstraksi `select`, 31 frame/boundary |
| G7 | **33,7 dtk (19%)** | 17,4 dtk (20%) | 2× ekstraksi (render + v5), s.d. f700 |
| G9 | 21,6 dtk (12%) | 9,5 dtk (11%) | 1× ekstraksi 12 frame s.d. f800 + contact sheet |
| G10 | 18,4 dtk (10%) | 5,2 dtk (6%) | 1× ekstraksi 5 frame s.d. f1000 |
| G8 | 12,8 dtk (7%) | 6,4 dtk (7%) | 1× ekstraksi ~10 frame |
| G3 | 12,5 dtk (7%) | 8,2 dtk (9%) | 2× pass audio penuh (ebur128 + loudnorm) |
| G6 | 5,3 dtk (3%) | 3,1 dtk (4%) | 1× blackdetect (decode penuh 16,9 dtk) |
| G1 | 2,9 dtk (2%) | 3,0 dtk (3%) | 11 template decode + filter numpy |
| G2 | 0,6 dtk | 0,6 dtk | filter numpy |
| G4 | 0,1 dtk | 0,1 dtk | numpy |
| G5 | 0,0 dtk | 0,0 dtk | numpy |
| **Total** | **177,0 dtk** | **87,6 dtk** | |
| build_ctx + tulis laporan | ~1,6 dtk | ~0,8 dtk | decode 3 audio (f1+v5+raw) |

### Run historis lain (dari `results/*/gates_report.json`, tidak di-re-run)

| Run | Total | G6b | G7 | G3 | G9 |
|---|---|---|---|---|---|
| `nyolong_f1-20261204-141801` (PASS) | 91,9 dtk | 33,8 | 19,2 | 8,7 | 9,4 |
| `sye-verify` (PASS) | 86,9 dtk | 33,0 | 17,5 | 7,0 | 9,6 |
| `nyolong_template-fase4step1` (PASS) | 87,8 dtk | 33,6 | 18,3 | 7,1 | 9,3 |
| `blackhole-fixture` (FAIL, harus gagal) | 118,4 dtk | 40,1 | 21,2 | 13,8 | 12,9 |
| `nenek_v2-20261204-155207` (PASS) | 45,0 dtk | 0,0 | 5,9 | 10,3 | 11,2 |
| `nenek-fase4pilot2` (PASS) | 46,0 dtk | 0,0 | 6,0 | 10,3 | 11,8 |

Nenek total ~45 dtk meski klip lebih panjang (24,3 dtk vs 16,9 dtk):
G6b 0,0 dtk (spec `dissolve.boundaries` kosong), G1 0,3 dtk (1 SFX vs 11).

### Temuan profiling utama

1. **~90% waktu wall = ffmpeg, bukan Python.** Pada run baru, gerbang video
   (G6+G6b+G7+G8+G9+G10) = 159,3 dtk dari 177,0 (90%). Kerja numerik
   Python murni (G1+G2+G4+G5) = **3,6 dtk (2%)**. G3 (12,5 dtk) juga 100%
   ffmpeg. **Implikasi port: mem-port gerbang ke Rust TIDAK mempercepat
   suite secara material selama ekstraksi frame/decode tetap ffmpeg
   subprocess — kecepatan bukan alasan port; alasan port hanyalah
   single-binary.**
2. **27 invokasi ffmpeg per run Nyolong (terhitung dari log shim):**
   17× decode audio f32le (3 di `build_ctx` + 11 template SFX di G1 +
   2 template BGM + 1 Scheming di G2), 7× ekstraksi frame `select`,
   1× ebur128, 1× loudnorm, 1× blackdetect. Klaim rencana "5 pemakaian"
   benar sebagai **5 jenis** pemakaian; jumlah invokasinya 27.
3. **Biaya dominan = decode prefix berulang.** Tiap `extract_frames`
   adalah 1 invokasi ffmpeg yang men-decode dari frame 0 sampai frame
   tertinggi yang diminta (tanpa `-ss` seek). G6b 2 invokasi (s.d. f482
   dan f562), G7 2 invokasi (s.d. f700), G9 1 (s.d. f800), G10 1 (s.d.
   f1000), G8 1 — total 7× decode prefix video 1080×1920. Satu ekstraksi
   gabungan (semua frame yang dibutuhkan semua gerbang dalam 1 invokasi)
   akan memangkas waktu gerbang video berkali-kali lipat **tanpa mengubah
   satu angka pun** (frame keluar identik) — tapi itu perubahan runner,
   bukan port gerbang, dan di luar cakupan Fase 5b.
4. **Waktu absolut tidak stabil antar hari: 87,6 dtk (4 Des) → 177,0 dtk
   (5 Des), 2,02× lebih lambat, kode/spec/render SAMA.** Semua gerbang
   ffmpeg melambat ~2× (G6b 33,3→67,5; G7 17,4→33,7; G10 5,2→18,4),
   sementara gerbang numpy murni TIDAK berubah (G1 3,0→2,9; G2 0,6→0,6;
   G4 0,1→0,1; G5 0,0→0,0). Penyebab: beban CPU VM bersama, bukan kode.
   **Kesimpulan: waktu absolut run gates bukan metrik yang bisa
   dibandingkan antar hari; yang stabil adalah pembagian relatif
   (G6b ~38%, G7 ~20% di semua run Nyolong).** Klaim rencana "1 run
   Nyolong ≈ 92 dtk" benar untuk 4 Des, tapi hari ini 177 dtk — angka
   itu harus dikutip sebagai rentang tergantung beban VM.

---

## §3 — Verifikasi margin kritis (klaim rencana vs JSON asli)

Ambang dari `specs/nyolong_f1.json`: `sfx_decomp_min_peak_baseline: 1.25`,
`probes.max_diff: 12`, `arbiter_max_r: 0.5`, `dominance tol` 2/3,
`loudnorm target -14.0 ±0.5, TP ≤ -1.0`, `word_audit min 15/31`,
`dissolve min_game_luma: 12`.

### 3.1 G1 Faaah #3 — klaim rencana 1,27 vs 1,25: TERVERIFIKASI, dengan nuansa

| Sumber | Faaah #3 peak/baseline | Ambang | Margin |
|---|---|---|---|
| `results/re-c-gates-nyolong-f1/gates_report.json` (run baru, 5 Des) | **1,27** | 1,25 | 0,02 |
| `results/nyolong_template-fase4reverify*.json` (render template, 4 Des) | 1,27 | 1,25 | 0,02 |
| `results/nyolong_f1-verify/gates_report.json` (LAPORAN_FASE2) | **1,26** | 1,25 | **0,01** |
| `results/sye-verify/gates_report.json` | 1,26 | 1,25 | 0,01 |
| `results/blackhole-fixture/gates_report.json` | 1,26 | 1,25 | 0,01 |

**Nuansa penting:** angka 1,26 vs 1,27 BUKAN noise run-to-run — ini efek
**perubahan spec**. `specs/nyolong_f1.json` saat ini memakai start Faaah
641/666/691/716/741 (koreksi Fase 3: "frame SFX sebenarnya = sticker pop
−3f"), sedangkan run LAPORAN_FASE2 memakai 644/669/694/719/744. Render
yang sama + spec lama = 1,26; render yang sama + spec baru = 1,27.
Bukti: `decomp_gain_raw_to_f1` identik 0,424 di kedua run, dan semua cek
G6/G8/G9/G10 identik byte-per-byte antara run baru dan `nyolong_f1-verify`
— hanya cek Faaah yang berubah (start_frame 644→641 dst.). Jadi:
**margin sebenarnya adalah 0,01–0,02 tergantung versi spec; rencana
mengutip ujung yang longgar (0,02).** Rasio Faaah lain (spec baru):
#1 2,76; #2 2,08; #4 1,62; #5 1,41 — #3 tetap minimum. Template-r Faaah
tetap jauh di bawah ambang 0,3 (0,097–0,202) — dekomposisi satu-satunya
penentu, tanpa fallback.

### 3.2 G4 onset — klaim rencana TERVERIFIKASI PERSIS

`results/re-c-gates-nyolong-f1/gates_report.json` (identik dengan
`nyolong_f1-verify`):

- batas 452 "guys,": delta **+2 vs tol ±2** — persis di batas.
- batas 532 "Nice.": delta **−3 vs tol ±3** — persis di batas.
- Korelasi broadband dialog @ lag 0 (F1-vs-RAW): **0,986 vs min 0,9**
  (margin 0,086 — aman).
- xcorr F1-vs-v5 informatif: 0,837 / 0,639 (bukan penentu).

### 3.3 G7 clip 700 — klaim rencana TERVERIFIKASI PERSIS

`results/re-c-gates-nyolong-f1/gates_report.json` (identik dengan
`nyolong_f1-verify`):

- clip 700: `vs_vod_mean_diff` **12,02** vs maks 12 — **lewat 0,02**;
  `vs_vod_r` −0,041 (probe tidak andal, < `arbiter_max_r` 0,5);
  `vs_ref_mean_diff` **4,67**, `vs_ref_r` 0,887 → lolos via
  **penengah-ref**. Clip 200: 8,26 (langsung); clip 500: 4,71 (langsung).

### 3.4 Margin lain (konteks port)

| Gerbang | Angka | Ambang | Margin | Penilaian |
|---|---|---|---|---|
| G2 ducking dinamis (Nyolong) | 1,83× | >1,15× | 0,68 (59%) | Aman |
| G2 ducking diff (Nyolong) | 2,17× | >1,0 | 1,17 | Aman |
| G2 ducking dinamis (Nenek v2) | 3,20× | >1,15× | 2,05 | Aman |
| G3 ebur128 (Nyolong) | −14,3 LUFS | −14,0 ±0,5 | 0,2 dari batas | Aman; ffmpeg |
| G3 ebur128 (Nenek v2) | −14,0 LUFS | −14,0 ±0,5 | tepat di target | Aman; ffmpeg |
| G3 TP (Nyolong / Nenek) | −4,52 / −3,31 dBTP | ≤ −1,0 | 3,52 / 2,31 | Aman |
| G5 kata (Nyolong) | 18/31 | min 15 | 3 kata | Sedang |
| G5 kata (Nenek v2) | 30/48 | min 23 | 7 kata | Aman |
| G6b frame legit tergelap (Nyolong f444) | luma gameplay **12,82** | min 12 | **0,82** | Tipis — sudah dicatat LAPORAN_FASE2 §0 |
| G8 sticker merah (Nyolong) | 0,148–0,150 | >0,05 | ~3× | Aman |
| G8 cash-pop / badge / flash | 0,289 / 0,249 / 49,36 | 0,02 / 0,02 / 2,0 | 14× / 12× / 25× | Sangat aman |
| G9 min full luma (Nyolong / Nenek) | 41,1 / 80,0 | >8 | 5× / 10× | Aman |
| G10 outro blue frac | 0,000 / 1,000 | ambang 0,3 | biner | Sangat aman |

---

## §4 — Temuan baru (tidak ada di rencana §3)

### 4.1 Margin tertipis di seluruh suite justru di Nenek G4 — rencana tidak menyebutnya

`results/nenek_v2-20261204-155207/gates_report.json` (dan kedua run pilot
`nenek-fase4pilot`, `nenek-fase4pilot2` — **nilai sama persis 0,903 di
ketiga run, dua render berbeda**):

- G4 Nenek v2: korelasi broadband dialog @ lag 0 = **0,903 vs min 0,9 —
  margin 0,003**. Ini margin absolut terkecil di suite (lebih tipis dari
  G1 Faaah #3: 0,01–0,02, dan dari G7 clip 700: 0,02).
- Nenek tidak punya cek onset (`dominance: []`, `v5_final: null`) — corr0
  adalah SATU-SATUNYA cek penentu G4 di klip tanpa referensi v5. Tidak ada
  fallback.
- **Implikasi:** toleransi §3.1 yang diusulkan `|Δr| ≤ 0,001` memakan
  sepertiga margin Nenek G4. Port G4 yang meleset 0,003 saja membalik
  verdict Nenek. Ini memperkuat posisi G4 sebagai gerbang TERAKHIR, dan
  membuat "onset ±0 frame" (diusulkan rencana) menjadi keharusan, bukan
  pilihan. Catatan: corr0 dihitung dari sinyal mentah (dot product +
  sqrt) — tanpa filter SOS — sehingga drift port seharusnya kecil bila
  akumulasi float64 dipakai; risiko terbesar adalah resample/decode audio
  yang berbeda (tetap ffmpeg di rencana, jadi risiko ini tertutup).

### 4.2 Angka G1 bergantung pada versi spec, bukan hanya pada render

Lihat §3.1: perubahan start Faaah −3 frame (koreksi Fase 3) menggeser
rasio #3 dari 1,26 → 1,27 dan rasio #5 dari 1,47 → 1,41. **GO parity
Fase 5b harus mengunci pasangan (render + spec) yang dibandingkan** —
membandingkan run Python lama (spec lama) dengan run Rust baru (spec
baru) akan tampak sebagai drift padahal hanya spec yang berubah.
Rekomendasi: harness parity memakai spec yang sama persis + render yang
sama persis (md5 tercatat di `gates_report.json`).

### 4.3 `decomp_env_r` Faaah tidak stabil tanda — tapi bukan penentu

Pada run baru vs run Fase 2, `decomp_env_r` Faaah #1: 0,098 → −0,719;
#3: −0,312 → +0,467; #5: 0,238 → −0,075. Korelasi envelope dekomposisi
untuk SFX yang tenggelam adalah noise (template vs diff tidak cocok
bentuknya — sudah dicatat di docstring G1). Tidak memengaruhi verdict
(hanya `peak/baseline` + `template_r` yang menentukan), tapi **jangan
jadikan `decomp_env_r` bagian dari kriteria parity** — angka ini tidak
reprodusibel secara bermakna antar versi spec.

### 4.4 G7: risiko terbesar adalah Lanczos, bukan luma

Rencana benar soal luma 601 vs 709 (wajib hand-roll). Tambahan dari kode:
satu-satunya resize Lanczos di suite adalah resize crop **VOD** ke
480×400 di `video_gates.py:34` (crop final dipakai apa adanya). Drift
PIL Lanczos vs `image`-crate Lanczos3 **belum terukur** dan tidak bisa
di-bake (algoritma, bukan koefisien). Perkiraan kasar: beda per-piksel
~0,5 gray level → geser `mean|diff|` ~0,05–0,2 — **melewati toleransi
§3.1 yang diusulkan (|Δmean diff| ≤ 0,05) dan melewati margin clip 700
(0,02)**. Tapi verdict G7 dilindungi arbiter (margin 7,33 via ref).
Lihat §6.

---

## §5 — Urutan port 5b yang DIPERHALUS

Rencana: G6 → G10 → G8 → G6b → G9 → G5 → G3 → G2 → G1 → G7 → G4.

### Urutan yang diusulkan (perubahan ditandai ★)

| # | Gerbang | Alasan (berbasis profiling §2 + margin §3–§4) |
|---|---|---|
| 1 | **G6** | Sama seperti rencana. Nol kode numerik (ffmpeg blackdetect + parse). Risiko 0. |
| 2 | **G3** ★ (rencana: #7) | **Satu kelas risiko dengan G6**: nol kode numerik, 100% ffmpeg (ebur128 + loudnorm) + parse. Tidak ada alasan menundanya sampai #7 — rencana sendiri menetapkan loudnorm tetap subprocess. Pindah ke depan tidak menambah risiko apa pun dan menutup 2 dari 3 gerbang "murni subprocess" sekaligus. |
| 3 | **G10** | Sama seperti rencana. Threshold RGB biner (0,000/1,000 vs 0,3). Risiko ~0. |
| 4 | **G8** | Sama seperti rencana. Fraksi RGB, margin 3–25×. Risiko ~0. |
| 5 | **G6b** | Sama seperti rencana. Hanya mean luma + ambang; margin 0,82 unit luma menuntut luma 601 hand-roll benar — verifikasi sekali, lalu murah. |
| 6 | **G9** | Sama seperti rencana. Mean luma + contact sheet (paritas piksel sheet tidak dituntut; mata yang menilai). |
| 7 | **G5** | Sama seperti rencana. Port `onset_rise` sekali di sini; margin hitungan kata 3–7 kata. |
| 8 | **G2** | Sama seperti rencana. Filter SOS + envelope; margin ducking besar (59–205%). Port ini **memvalidasi mesin SOS** yang kemudian dipakai ulang G1 — alasan menaruhnya sebelum G1. |
| 9 | **G7** ★ (rencana: #10) | **Ditukar dengan G1.** Alasan: verdict G7 dilindungi arbiter (margin 7,33 via ref) — drift angka Lanczos mengubah "via" (langsung → penengah) tapi TIDAK membalik verdict; sedangkan G1 tidak punya fallback apa pun. Untuk kriteria GO "verdict identik", G7 lebih aman duluan. Angka mentahnya tetap paling rapuh (§6 butir b) — tapi itu soal toleransi angka, bukan verdict. |
| 10 | **G1** ★ (rencana: #9) | **Ditukar dengan G7.** Verdict Faaah #3 bergantung pada SATU rasio tanpa fallback, margin 0,01–0,02, dan rasio ini terbukti sensitif terhadap penempatan jendela (±3 frame → ±0,01). Port setelah mesin SOS tervalidasi lewat G2. |
| 11 | **G4** | Sama seperti rencana — TETAP TERAKHIR. Onset persis di toleransi (±2/±3) + corr0 Nenek margin 0,003 (temuan §4.1). Tidak ada gerbang yang lebih sensitif. |

**Ringkasnya, hanya dua perubahan terhadap rencana:** (a) G3 naik dari #7
ke #2 (kelas risiko sama dengan G6); (b) G1 ↔ G7 ditukar (G7 verdict-nya
berarbiter, G1 tidak). Sisanya dipertahankan — urutan rencana sudah
benar secara umum.

---

## §6 — Toleransi §3.1 mana yang perlu diubah

Usulan rencana: verdict identik + `|Δr| ≤ 0,001`, `|ΔLUFS| ≤ 0,01`,
`|Δmean diff| ≤ 0,05`, onset ±0 frame (Nyolong + Nenek).

| Toleransi | Penilaian | Rekomendasi |
|---|---|---|
| `|Δr| ≤ 0,001` (Pearson r) | **PERTAHANKAN, dengan catatan.** Cukup untuk template-r (margin ≥0,2) dan xcorr. Tapi untuk corr0 Nenek (margin 0,003) ini memakan ⅓ margin — masih aman, tapi jangan longgarkan. Syarat implisit: akumulasi float64 di Rust (jangan float32) untuk dot product corr0. | Pertahankan 0,001. |
| `|ΔLUFS| ≤ 0,01` | **MOOT — tidak perlu diuji ketat.** G3 tetap ffmpeg subprocess (diusulkan naik ke #2 justru karena ini): LUFS/TP dihitung binary yang sama → identik by construction. Pertahankan sebagai dokumentasi, bukan sebagai gerbang yang bisa gagal. | Pertahankan (formalitas). |
| `|Δmean diff| ≤ 0,05` (G7) | **TERLALU KETAT — perlu diubah.** Drift PIL Lanczos vs crate `image` Lanczos3 belum terukur; perkiraan 0,05–0,2. Menuntut 0,05 berisiko memblokir G7 selamanya padahal verdict-nya aman via arbiter. | **Ubah jadi dua lapis:** (i) verdict identik + via-path boleh berubah (langsung ↔ penengah) selama verdict sama; (ii) `|Δmean diff| ≤ 0,2` SEMENTARA, lalu ketatkan setelah spike ukur drift Lanczos aktual pada 3 probe Nyolong + 3 probe Nenek. Bila drift terukur ≤0,05, kembalikan ke 0,05. Jangan tetapkan 0,05 sebelum spike. |
| Onset ±0 frame (G4/G5) | **PERTAHANKAN — benar dan perlu.** Onset Nyolong persis di tol; ±1 frame saja = FAIL. Ini keharusan, bukan aspirasi. Catatan: onset G5 (hitungan kata) punya margin 3–7 kata sehingga ±0 frame di tiap kata individual tidak semuanya kritis — tapi onset G4 (2 kata batas) kritis penuh. | Pertahankan ±0 frame. |
| *(tidak ada di rencana)* `|Δpeak/baseline| ` (G1) | **TAMBAH.** Rencana tidak memberi toleransi untuk rasio dekomposisi — padahal ini SATU-SATUNYA penentu Faaah #3. | **Tetapkan `|Δratio| ≤ 0,005`** (margin 0,01 pada render F1 / 0,02 pada render template → headroom 2–4×). Mitigasi: rasio peak/baseline dari sinyal diff yang sama sebagian membatalkan galat filter (peak & baseline sama-sama dari filter yang sama); koefisien SOS di-bake (sudah diusulkan rencana). Verifikasi dengan spike: hitung rasio via SOS Rust (koefisien bake) vs scipy pada sinyal diff Nyolong sebelum port penuh. |
| *(tidak ada di rencana)* `|Δluma| ` (G6b/G9) | **TAMBAH.** Ambang G6b 12 vs frame legit 12,82 (margin 0,82). | **Tetapkan `|Δluma| ≤ 0,1` per frame** (luma 601 hand-roll yang benar harus memberi drift ~0; 0,1 = headroom 8× terhadap margin). |

---

## §7 — Paling murah vs paling mahal di-port

### Paling murah (waktu run kecil + kompleksitas numerik ~nol)

| Gerbang | Waktu run | Kompleksitas numerik | Keterangan |
|---|---|---|---|
| **G6** | 3,1–5,3 dtk | **Nol** — ffmpeg + parse | Port = wrapper subprocess. |
| **G3** | 7,0–12,5 dtk | **Nol** — ffmpeg + parse | Port = wrapper subprocess. Runtime tetap sama. |
| **G10** | 5,2–18,4 dtk | Trivial — hitung fraksi piksel biru, ambang biner | 5 frame; nilai 0/1. |
| **G8** | 6,4–12,8 dtk | Trivial — threshold RGB + selisih mean luma | Margin 3–25×. |
| **G6b** | 0–67,5 dtk | Trivial — mean luma + ambang | Waktu besar = ffmpeg, bukan Python. |
| **G9** | 9,4–21,6 dtk | Trivial — mean luma + montage | Contact sheet bukan angka parity. |

Catatan jujur: "murah" di sini = murah **kodenya**, bukan murah **waktunya**.
Keenam gerbang di atas menghabiskan ~90% waktu run lewat ffmpeg — dan
waktu itu TIDAK BERKURANG setelah di-port ke Rust selama ekstraksi tetap
ffmpeg subprocess. Port mereka hanya membeli keseragaman bahasa, bukan
kecepatan.

### Paling mahal (kompleksitas numerik + kerapuhan margin)

| Gerbang | Waktu run | Kompleksitas numerik | Kerapuhan |
|---|---|---|---|
| **G4** | 0,1 dtk | Sedang — butter lowpass + FFT xcorr + onset argmax + corr gabungan | **Tertinggi.** Onset ±0 frame wajib (delta persis di tol); corr0 Nenek margin 0,003. |
| **G1** | 2,5–3,5 dtk | Tinggi — SOS bandpass ×(11 SFX + diff) + lag-search Pearson + dekomposisi least-squares + envelope max/median | **Tertinggi ke-2.** Rasio Faaah #3 margin 0,01–0,02, tanpa fallback; sensitif ke penempatan jendela (±3f → ±0,01). |
| **G7** | 17–34 dtk | Sedang-tinggi — luma 601 + Lanczos resize + mean\|diff\| + Pearson + arbiter | Angka paling rapuh (margin 0,02 = 0,17%; drift Lanczos tak terukur), TAPI verdict dilindungi arbiter. |
| **G2** | 0,5–0,8 dtk | Sedang — SOS bandpass + envelope + gain least-squares per jendela | Rendah kerapuhan (margin 59%+); nilainya sebagai validasi mesin SOS sebelum G1. |
| **G5** | 0,0 dtk | Rendah — onset yang sama dengan G4 | Sedang (margin 3 kata Nyolong). |

### Rangkuman biaya

- **Termurah di-port:** G6 + G3 (nol numerik) → G10 + G8 (threshold piksel).
- **Termahal di-port:** G4 (onset + corr0) → G1 (SOS + rasio tanpa fallback)
  → G7 (Lanczos + margin angka 0,17%).
- **Paling mahal WAKTU RUN tapi termurah KODE:** G6b (38% waktu run,
  kode trivial) — jangan tertukar: mem-port G6b tidak menghemat 38% waktu
  run; yang menghemat waktu adalah restrukturisasi ekstraksi frame
  (1 invokasi gabungan), bukan bahasa pemrograman.

---

## Lampiran — bukti & path

- Rencana: `~/workspace/motion-klip/super-engine-rust/RENCANA-FASE5-FULL-RUST.md` §3, §9.
- Laporan Fase 2: `~/workspace/motion-klip/super-engine-rust/fase2-gates/LAPORAN_FASE2.md` §0/§3/§6.
- Kode: `fase2-gates/run_gates.py`, `fase2-gates/gates/common.py` (259 baris),
  `audio_gates.py`, `video_gates.py`, `loudnorm_gate.py`, `eye_gate.py`,
  `blackhole_gate.py`; `run_gates.sh` (11 baris).
- Spec: `fase2-gates/specs/nyolong_f1.json` (Faaah start 641/666/691/716/741 —
  koreksi Fase 3, BUKAN 644/… seperti run LAPORAN_FASE2),
  `fase2-gates/specs/nenek_v2.json` (`dominance: []`, `dissolve.boundaries: []`).
- Hasil JSON (angka dikutip): `fase2-gates/results/nyolong_f1-verify/gates_report.json`,
  `results/sye-verify/gates_report.json`,
  `results/nyolong_f1-20261204-141801/gates_report.json`,
  `results/nyolong_template-fase4reverify2/gates_report.json`,
  `results/nenek_v2-20261204-155207/gates_report.json`,
  `results/nenek-fase4pilot{,2}/gates_report.json`,
  `results/blackhole-fixture/gates_report.json`.
- **Run baru tugas ini:** `fase2-gates/results/re-c-gates-nyolong-f1/gates_report.json`
  (11/11 PASS, 177,0 dtk, render md5 `3e7bd4c878bb3b05fd211717dae9be68`).
  Log invokasi ffmpeg: `/tmp/ffmpeg-count/calls.log` (27 invokasi: 17 decode
  audio + 7 ekstraksi frame + 1 ebur128 + 1 loudnorm + 1 blackdetect).
- Versi tool saat run: numpy 1.26.4, scipy 1.11.4, Pillow 10.2.0,
  ffmpeg 8.1.2 (terverifikasi `python3 -c` + `ffmpeg -version` 5 Des 2026).
- Yang TIDAK dilakukan: tidak ada kode diubah, tidak ada push, tidak ada
  kontak Boss. Re-run hanya SATU kali (Nyolong) sesuai tugas; angka lain
  dibaca dari JSON hasil run yang sudah ada.

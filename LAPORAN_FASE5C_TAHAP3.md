# LAPORAN FASE 5c TAHAP 3 — Compositing non-AI + `thumbnail.json` generik

**Status: ✅ TAHAP 3 SELESAI — verdict GO.** Rebuild Kartu v4 9:16 + 3:4 dari Rust **BIT-IDENTIK** dengan builder Python — bukan sekadar lolos gate, melainkan margin maksimum (SSIM 1,000000, PSNR inf, 0 piksel beda, audit aturan 22/22 PASS kedua format).
**Tanggal:** 5 Des 2026. **Workdir:** `fase5c-thumbnail/`. **Koordinator:** verifikasi first-hand atas semua klaim (pixel-diff + harness + audit + `cargo test` saya jalankan sendiri dari disk, bukan hanya dari laporan anak).
**Rencana:** `../RENCANA-FASE5-FULL-RUST.md` §6 Fase 5c + §4.3. **Keputusan Boss yang mengikat:** Q3 GFPGAN tetap dipakai; Q4 ONNX komunitas BOLEH (SHA-256 tercatat); Q5 `ort` 1.16.3 stabil.
Tidak ada kontak Boss, push GitHub, simpan Drive, atau upload YouTube.

---

## 1. Ringkasan eksekutif

| Item Tahap 3 | Verdict | Bukti |
|---|---|---|
| Spec compositing dari builder v4 asli | ✅ | `SPEC_TAHAP3.md` 1.132 baris, md5 `853b2bcf…` |
| Harness ukur (SSIM/PSNR + audit aturan) | ✅ | Tervalidasi: self SSIM 1,0/PSNR inf; corrupt PSNR ~15 dB/SSIM ~0,64 |
| `thumbnail.json` generik (Kartu v4) | ✅ | `thumbnail_kartu_v4.json` 4.473 B, field dari kode builder |
| Rebuild 9:16 Rust vs Python v4 | ✅ GO | **SSIM 1,000000, PSNR inf, 0 px beda** (gate: ≥ 0,98 / ≥ 35 dB) |
| Rebuild 3:4 Rust vs Python v4 | ✅ GO | **SSIM 1,000000, PSNR inf, 0 px beda** (gate: ≥ 0,98 / ≥ 35 dB) |
| Audit aturan 1–48 (terukur) | ✅ | **22/22 PASS** kedua format (23/23 termasuk cek aset #2) |
| `cargo test --release` | ✅ | **61/61 hijau** (rerun koordinator sendiri) |

---

## 2. Tugas A — Spec compositing (agen 0261a89c, selesai ~18:04 WIB)

**Deliverable:** `SPEC_TAHAP3.md` (1.132 baris, ~80 KB, md5 `853b2bcfab50f462856968a88f86ebe7` — saya cek sendiri).

Dibaca penuh dari file asli: kedua builder v4 (21.456 + 22.522 B), `lucia_v2_facecam.py`, `BUILD_v4.md` + `BUILD_v4_3x4.md`, `AUDIT_MANDOR_v4.md` + `_3x4`, `ATURAN_THUMBNAIL.md`, `LAPORAN_FASE5A.md`, `LAPORAN_FASE5C_TAHAP1.md` + `TAHAP2.md`. md5 + dimensi semua aset dan PNG referensi diverifikasi ulang (9:16 `2e7ad1e5…` / 3:4 `d4d30bdb…` cocok).

### 2.1 Tiga koreksi terhadap premis tugas (dibuktikan dari disk)

1. **`BUILD_v4.md` tidak ada di `kartu-rahasia/`** — adanya di `kartu-rahasia/out/` (bersama PNG + `thumb_work/`).
2. **Tidak ada rantai import v18/v22.** Builder v4 hanya import 4 fungsi dari `lucia_v2_facecam` (`cover_crop`, `smootherstep`, `_smooth_shift_curve`, `_shift_rows`); `build_facecam_cut_arc`/`apply_arc_torn` **disalin** dari Logo Love v5. Fungsi lama modul itu (`build_facecam`, `apply_arc_fade` fade 40px) **tidak dipakai** v4.
3. **`FACE_T` memang tidak ada** — 0 kemunculan di kedua builder + modul (konsisten 5a: 0/451 builder).

### 2.2 Isi spec (6 bagian + 3 lampiran)

- **§1 Pipeline langkah-demi-langkah** per format, geometri eksak: combo 1172×938, SCALE 1,95, PUPIL_HD (347,5; 179,0), LEFT −124 / TOP −69, ARC_BASE 710, SHIFT +54 (dihitung runtime dari grid y350/y422 — bukan literal), arc `edge = 710 − 60·((x−594)/586)² + torn(seed 11, ±5)`, kertas MaxFilter(37) → border terukur 16 px, shadow (6,10)/blur 14/×0,35, cross-fade 9:16 y860–1060 vs 3:4 y660–780, kartu 700×460 di (190,760)/(190,751), highlight [257,774,822,958]/[257,765,822,949], teks Anton 62 (baris 429,6/528,6 px), label Noto Bold 36 (x0 30/261/461/636/892), strip y1560–1660 vs y1229–1304, bar y1690 vs y1326. Semua warna hex/RGB.
- **§2 Inventaris aset** — semua dicek keberadaan + md5 (A1 trim440 `34e02d6d…`, gameplay `29832e26…`, sunset, Rockstar, watermark, logo GTA VI, kertas, Anton, Noto Bold/Regular).
- **§3 `thumbnail.json` generik** — schema field-per-field dari nama yang hidup di kode + 1 contoh JSON lengkap Kartu v4 (9:16 + 3:4, overrides dipertahankan). Field baru: `font_bold`/`font_regular`, `gameplay.asset_md5`, pin `font_size_final` (62/36) + `max_w_measured` 528,56.
- **§4 Aturan 1–48: 22 terukur otomatis** (cara ukur + ambang) vs **26 hanya mata manusia**, + catatan definisi pink/emas harus dikunci dulu di harness.
- **§5 GO gate** (SSIM ≥ 0,98 + PSNR ≥ 35 dB per format + aturan terukur lolos) + 5 risiko, tertinggi: **teks ab_glyph vs PIL** — auto-fit label berisiko flip 36→38 karena margin hanya ~1 px; rekomendasi `freetype-rs` + pin ukuran font + uji glyph dulu. **Kanit Black: tidak dipakai builder v4 sama sekali** — inventaris: Black tegak hanya di `remotion/public/fonts/Kanit-Black.ttf` (176.856 B, md5 `4051e01b…`, salinan identik di 3 proyek); `~/.fonts` hanya punya BlackItalic; `/usr/share/fonts` tidak ada Kanit. Rekomendasi spec: jangan pakai di Tahap 3.
- **§6 14 perbedaan 9:16 vs 3:4** yang harus dicabang terpisah (bukan resize/crop) — termasuk jebakan: strip 3:4 di y1229 (bukan y1170 referensi) dan crop gameplay tetap 1080×1060 (bukan 1080×780).
- **Lampiran A: 12 item BELUM DIKETAHUI** (lokasi yang sudah dicari dicantumkan), termasuk ambang definisi pink/emas, perilaku tepi `rounded_rectangle`/`ellipse` PIL, dan kesesuaian stream PCG64 Rust vs `numpy.default_rng`.

### 2.3 Temuan baru spec (diukur sendiri, bukan dari dokumen)

- **Trim HD→trim440 terpecahkan:** `trim440 == hd[0:440]` persis (mean|diff| 0,0) — potong 80 baris bawah, tanpa geser.
- **Grid PIL terukur dari PNG:** garis horizontal lebar-2 menempati `[coord−1, coord]` (y1279–1280 / y959–960; nilai 139 di atas latar 76 cocok alpha 90) — **KOREKSI: pernyataan ini SALAH 1 px, lihat §3.1.**
- **Trim440 == hd[0:440]** persis — lihat di atas.

---

## 3. Tugas B — Harness pengukuran (agen 8b26e43d, selesai ~18:19 WIB)

**Deliverable:** `scripts/measure_thumbnail.py` (221 baris) + `scripts/audit_rules.py` (828 baris) + `work/tahap3/VALIDASI_HARNESS.md` (385 baris). Saya baca dokumen validasinya + jalankan sendiri kedua script pada PNG hasil (§5).

- `measure_thumbnail.py` — `--ref/--cand`: PSNR + SSIM global + per zona (facecam/kartu/teks/strip/gameplay/bar + atas/bawah) + mean/max|diff| + % piksel berubah + 20 piksel selisih terbesar. Exit 0 bila PSNR ≥ 35 dB DAN SSIM ≥ 0,98. SSIM utama = **scikit-image 0.26.0** (sudah terpasang di `upscaler-venv`) + fallback numpy/scipy sendiri (jendela seragam 7×7 seperti default skimage).
- `audit_rules.py` — `--png/--format 9x16|3x4`: tiap aturan = PASS/FAIL + nilai terukur + ambang. **Definisi dikunci: pink = Euclidean ≤ 60 ke (220,46,124)** dan **emas = Euclidean ≤ 60 ke (243,200,104)**.
- Perintah persis (dari workdir `fase5c-thumbnail/`, Python = `~/workspace/motion-klip/upscaler-venv/bin/python`):
  `scripts/measure_thumbnail.py --ref <v4.png> --cand <rust.png>` dan
  `scripts/audit_rules.py --png <rust.png> --format 9x16|3x4`.

### 3.1 Validasi harness (angka dari run asli agen harness)

| Uji | Hasil |
|---|---|
| (a) Self (referensi vs dirinya) | Kedua format SSIM 1,000000 + PSNR inf, exit 0 |
| (b) Korupsi (geser 5 px + pink TCG → hijau) | 9:16 PSNR 15,37 dB / SSIM 0,642; 3:4 PSNR 14,51 dB / SSIM 0,634 — jatuh jauh di bawah gate, exit 1. Audit corrupt: 13/22 (9:16) dan 12/22 (3:4) PASS; FAIL di #6, #11–#15, #20, #22 (3:4), #30, #44. Aturan bentuk (#5/#7/#18/#19/#21/#47) tetap PASS dengan benar |
| (c) Audit referensi v4 | **22/22 PASS** pada 9:16 DAN 3:4, exit 0 (23/23 termasuk cek aset #2 md5 HD) |
| Fallback SSIM vs skimage | Δ global ≤ 0,0008; hitam-vs-putih = 0,0001 keduanya. System python3 (tanpa skimage) juga jalan via fallback (audit ref 22/22) |

Tiga bug harness ditemukan saat validasi dan diperbaiki (bukan ambang yang dilonggarkan): #14 zona-5 emas, #18/#47 3:4 (gameplay gelap di bawah kertas), #30 3:4 (pinggir blur bayangan kartu di jendela probe).

### 3.2 Koreksi SPEC oleh harness — garis grid SALAH 1 px

**SPEC §1.1.2/§5.4 salah: garis grid menempati `[coord, coord+1]`, bukan `[coord−1, coord]`** — terbukti dari median minRGB (baris 1279 = latar 68, baris 1280/1281 = garis 135/136) dan latar rekonstruksi bit-eksak. Koreksi ini saya teruskan ke agen implementasi saat masih berjalan (subagent.send 18:19 WIB); implementasi menerapkannya (lihat §4.4).

### 3.3 Catatan harness lain

- **§4.1 berisi 30 baris, bukan 22.** Yang 22 = yang bisa diputuskan dari 1 PNG; 8 lainnya dilaporkan sebagai SKIP/INFO (pupil #8/#32 — CC menemukan massa rambut, bukan pupil; OCR #41 — tesseract tidak terpasang; #17/#27/#34 tanpa ambang; #33 agregat; #2 cek aset).
- **Margin tipis (ambang TIDAK dilonggarkan):** #21 std 1,95 vs ambang 2,0 (SPEC klaim 1,63 — tak terreproduksi metode harness); #22 gap 3:4 = 25 px vs ≥24; #13 cx baris 538,5 vs 540±2; #7 rata-rata 30,8% vs lantai 30%.
- **SPEC A11 terjawab:** kuning jersey 9:16 = 16.497 px. Rekonstruksi latar sunset/gameplay bit-eksak (mean|d| = 0,00) — dasar #20/#30.

---

## 4. Tugas C — Implementasi compositing → Rust (agen 96bc7a2a, selesai ~19:01 WIB)

**Deliverable:** `thumbnail_kartu_v4.json` + `src/composite.rs` + `src/thumbnail_json.rs` + `src/text.rs` + `src/pil.rs` + `src/pil_draw.rs` + `src/numpy_rng.rs` + `src/ziggurat.rs` + `src/bin/thumbnail.rs` + `tests/parity_pil.rs` + catatan `work/tahap3/CATATAN_IMPLEMENTASI.md` (166 baris — saya baca penuh). Tidak diubah: kode Tahap 1/2, fase5a/5b, template. Tidak `cargo clean`.

| File | Baris | Isi |
|---|---|---|
| `src/composite.rs` | 1.146 | `low_freq_curve`, `apply_arc_torn`, `build_facecam`, `render` per format |
| `src/pil.rs` | 919 | GaussianBlur (BoxBlur 3-pass), MaxFilter, UnsharpMask, Blend/Enhance, grayscale L24, alpha_composite, paste/resize/cover_crop, `resize_rgba_pil` |
| `src/pil_draw.rs` | 1.690 | Port Draw.c Pillow: hline/point/Bresenham, Edge/polygon, WideLine, rectangle, ellipse/arc/pieslice/rounded_rectangle |
| `src/text.rs` | 542 | Layout HarfBuzz via rustybuzz + render freetype-rs + `draw_text`/`fill_mask_L` |
| `src/thumbnail_json.rs` | 487 | serde struct schema §3.3 + `validate_static` (aset + md5, pin font 62/36, pin SHIFT 54) |
| `src/numpy_rng.rs` | 320 | RNG numpy `default_rng` (SeedSequence + PCG64 + ziggurat) |
| `src/ziggurat.rs` | 341 | SeedSequence + PCG64 + ziggurat normal |
| `src/bin/thumbnail.rs` | 127 | CLI `--spec/--format/--out`, 14 cek validasi + SHIFT/LEFT + md5/dimensi output |
| `tests/parity_pil.rs` + `tests/data/parity/` | 9 test | 23 fixture PNG dari PIL (termasuk 2 fixture resize RGBA baru) |
| `thumbnail_kartu_v4.json` | 4.473 B | Spec lengkap dari SPEC §3.3 verbatim; pin `font_size_final` 62/36, `max_w_measured` 528,56; SHIFT pin 54 |

Dependensi baru: `freetype-rs =0.38.0`, `serde =1.0.219`, `serde_json =1.0.140`, `rustybuzz =0.20.0`, `md5 =0.7.0` (Cargo.lock ter-update).

### 4.1 Teks: 0 selisih (risiko tertinggi SPEC §5.2 TERJAWAB)

| String | Font | getlength PIL | Rust | Selisih |
|---|---|---|---|---|
| `KARTU TCG GTA 6?!` | Anton 62 | 429,609375 | 429,609375 | 0 |
| `GUA ORANG PERTAMA?!` | Anton 62 | 528,5625 | 528,5625 | 0 |
| `BASUDARA` / `MOTION` / `KLIP` / `WINDAH` / `GTA VI` | NotoSans-Bold 36 | 195,46875 / 154,296875 / 80,859375 / 156,390625 / 116,0 | sama persis | 0 |
| `GTA VI` (row kartu) | NotoSans-Regular 38 | 115,96875 | 115,96875 | 0 |

**0 unit 26.6 selisih di semua 8 string** (per-glyph bit-identik vs HarfBuzz 8.3.0 + PIL). Mask render (`getmask2`) 0 px beda (4 mask) + `draw_text_rgba` 0 px beda vs PIL. Kunci: Pillow VM memakai **raqm** (HarfBuzz); Anton/Noto punya tabel GPOS tapi **tanpa tabel `kern`** — layout fallback `FT_Get_Kerning` kehilangan semua kerning (selisih 3,39 px pada baris kartu 1). Solusi: shaping via **`rustybuzz =0.20.0`**, rumus skala `mult = round((size·64 ≪ 16)/upem)`, `scaled = (v·mult + 0x8000) >> 16` per glyph. TANPA `set_pixels_per_em`. Ukuran font di-PIN dari spec (62/36) + `validate_font_pins` assert auto-fit tetap 62/36 — tidak ada auto-fit ulang; risiko flip 36→38 dari SPEC §5.2 tidak terjadi.

### 4.2 PCG64: bit-identik numpy 1.26.4

Port penuh SeedSequence + PCG64 + ziggurat normal. **4 unit test parity lulus bit-identik**, termasuk seluruh 1172 nilai `default_rng(11).normal(0,1,1172)` dan `default_rng(7).random` / `default_rng(7).normal(0,1,938)`. Ground truth dari numpy 1.26.4: `SeedSequence(11).generate_state(4)` = [3926704849073358691, 2926583794887213564, 215141457385765089, 15564452721439488421].

### 4.3 Masalah terbesar — resize RGBA PIL (ditemukan + diperbaiki)

**Gejala awal:** semua zona kecuali facecam bit-identik; facecam SSIM 0,9996 / PSNR 53,95 dB, 8,73% px beda (kebanyakan ±1). Biseksi per tahap: shadow bit-identik; edge/paper_mask hampir identik; **cut2 (resize RGBA facecam 560×440 → 1092×858) mean|diff| 0,2507, 19,73% px beda** — selisih bermula di resize. Kanal alpha cut2 bit-identik; hanya RGB yang beda.

**Akar (sumber Pillow 10.2.0):** `Image.resize` (`Image.py` 2175–2179) — untuk mode RGBA/LA dengan filter ≠ NEAREST, Pillow **convert ke mode `"RGBa"` (premultiplied alpha) → resize per-band → convert balik ke `"RGBA"`**. `Resample.c` sendiri tidak punya jalur alpha; kopling ada di `Image.py` + `Convert.c`: premultiply `rgbA2rgba` = `MULDIV255(rgb, alpha)`; un-premultiply `rgba2rgbA` = `CLIP8((255·in)/alpha)` (pembagian integer, trunc). Verifikasi rantai ini di Python: **0 px beda** vs `a1.resize((1092,858), LANCZOS)` maupun watermark `(68,68)` — sebelum port ke Rust.

**Perbaikan:** `resize_rgba_pil` (`src/pil.rs`) mereplikasi rantai itu persis. Test baru `rgba_resize_premultiplied_matches_pil`: **0 px beda** untuk facecam 1092×858 dan watermark 68×68. Setelah perbaikan, kedua PNG final **bit-identik** (§5). `resize_rgba_pil` hanya dipakai composite (facecam + watermark); resize RGB/L tidak terpengaruh.

### 4.4 Koreksi SPEC yang diterapkan implementasi

1. **Garis grid [coord, coord+1]** (koreksi harness + probe sendiri).
2. **Builder v4 TIDAK pakai Kanit Black** — teks = Anton 62 + Noto Bold 36.
3. **§4.1 berisi 30 baris, bukan 22** — 22 bisa diputuskan dari 1 PNG; 8 lainnya SKIP/INFO.
4. Nilai eksak vs pembulatan SPEC: PUPIL_COMBO persis (717,625; 389,05); LEFT0 −178; TOP −69; EDGE_BASE 779; SHIFT +54 (dihitung ulang Rust + assert sama dengan pin JSON — lolos).
5. Shadow arc = EDGE_BASE+18 (literal builder, 797), BUKAN +arc_coeff (60,0 = koefisien parabola rumus edge).
6. Semua cast array→u8 builder = truncasi; `round()` Python = half-even (dipakai SHIFT + `_shift_rows` + `cover_crop`).

### 4.5 Yang TIDAK di-port (apa adanya)

- **Upscale Real-ESRGAN + GFPGAN TIDAK dilakukan di Tahap 3** — sesuai SPEC §2.3, aset A1 (facecam HD trim440, sudah di-upscale) dipakai sebagai input langsung (pinned). Upscale Rust Tahap 2 dipakai untuk verifikasi parity terpisah, bukan di pipeline thumbnail ini.
- **Tidak ada operasi PIL yang dipakai builder v4 tapi gagal di-port.** Semua operasi v4 ter-port dan terbukti 0 px beda pada fixture parity dan/atau PNG final.

---

## 5. Pengukuran resmi — koordinator, first-hand (5 Des ~19:01 WIB)

### 5.1 PNG hasil (saya ukur sendiri)

| Format | Path | Dimensi | md5 |
|---|---|---|---|
| 9:16 | `work/tahap3/thumbnail_9x16_rust.png` | 1080×1920 RGB | `a155de5112bc4d74e45b24ca2dc7686a` |
| 3:4 | `work/tahap3/thumbnail_3x4_rust.png` | 1080×1440 RGB | `cc9cd2fdf92fb5928f5092f4761989af` |

Referensi PIL v4: 9:16 `2e7ad1e53ad06bc0d16d8cc5c945e704` (1.497.312 B), 3:4 `d4d30bdbf78d8c9d7d55ca9f5ae4c882` (1.085.362 B). **md5 file berbeda karena encoder PNG berbeda** (crate `image` vs PIL) — piksel hasil decode identik 100%. Determinisme: render ulang kedua format menghasilkan md5 yang sama persis (2 run identik).

Pixel-diff langsung (saya, numpy): **9:16 max|diff| 0, 0 px berubah dari 2.073.600; 3:4 max|diff| 0, 0 px berubah dari 1.555.200.**

### 5.2 Harness resmi (saya jalankan sendiri)

`measure_thumbnail.py` (scikit-image 0.26.0), kedua format:

| Format | PSNR global | SSIM global | mean\|diff\| | px berubah | Per zona | Exit |
|---|---|---|---|---|---|---|
| 9:16 | **inf dB** | **1,000000** | 0,0000 | 0,0000% | semua 8 zona 1,000000 / inf | 0 |
| 3:4 | **inf dB** | **1,000000** | 0,0000 | 0,0000% | semua 8 zona 1,000000 / inf | 0 |

**VERDICT: PASS kedua format** (gate PSNR ≥ 35 dB DAN SSIM ≥ 0,98).

### 5.3 Audit aturan (saya jalankan sendiri)

`audit_rules.py`, kedua format: **22/22 PASS | semua yang bisa diputuskan: 23/23**, exit 0. Termasuk margin tipis yang sama persis dengan v4 (piksel identik ⇒ margin = margin v4 sendiri): #21 std 1,95 vs ambang 2,0; #22 gap 3:4 = 25 px vs ≥24; #13 cx 538,5 vs 540±2; #7 30,8% vs lantai 30%.

### 5.4 `cargo test --release` (saya rerun sendiri)

**61 test, 0 gagal:** 50 lib + 1 e2e cutout (Tahap 1) + 1 e2e upscale (Tahap 2) + 9 parity (8 lama + 1 baru `rgba_resize_premultiplied_matches_pil`). Dengan `ORT_DYLIB_PATH` ter-set. Tanpa env var itu, 1 test Tahap 2 gagal karena `libonnxruntime.so` tidak ditemukan — masalah lingkungan yang sudah ada, bukan regresi.

---

## 6. Catatan jujur + batasan Tahap 3

1. **16:9 v4 Kartu tidak ada** — gerbang GO 5c per format 16:9 belum punya referensi; Tahap 3 hanya menguji 9:16 + 3:4 (sesuai perintah).
2. **md5 file PNG ≠ referensi PIL** — hanya karena encoder PNG berbeda; piksel decode identik 100%. Gate ini **bukan md5** (sudah diperingatkan spec: PNG Rust tidak akan md5-identik dengan PNG PIL meski piksel sama).
3. **Sisa 1 px arc di dump intermediate lama** — di dump intermediate ada 1 piksel batas arc (368,785) alpha 1 vs 0 (kemungkinan ambang 1-ulp di kurva sobek/shift); **tidak muncul di PNG final** (0 px beda terukur), tidak berdampak pada deliverable.
4. **Margin aturan tipis adalah margin v4 sendiri** — karena piksel identik, #21/#22/#13/#7 lolos dengan margin yang sama persis seperti referensi yang sudah LOLOS Mandor. Bukan kelemahan Rust; itu karakter desain v4.
5. **A1 facecam HD masih pinned artifact** — upscale Rust Tahap 2 belum dipakai di pipeline thumbnail; itu pekerjaan integrasi (Tahap 4+).
6. **Teks bergantung pada rustybuzz + freetype-rs** — bila font/versi berubah, pin 62/36 + `validate_font_pins` akan menangkapnya (assert gagal sebelum render).
7. **Toolchain apt tidak hilang kali ini** (dicek di awal; nasm/yasm/clang ada, cargo 1.100.1). 5 exec gagal tercatat di handoff implementasi (exit 1) — kegagalan iterasi selama pengembangan (cargo test / pengukuran perantara), bukan keadaan akhir: keadaan akhir terverifikasi hijau penuh di §5.4.
8. **SPEC §1.1.2/§5.4 salah 1 px** (grid `[coord−1, coord]`) — sudah dikoreksi di implementasi + harness; perbaiki di SPEC bila direvisi nanti.

---

## 7. Langkah berikut (Tahap 4 — di luar laporan ini)

1. **GFPGAN terakhir** — export ONNX GFPGAN + RetinaFace + ParseNet dari `.pth` resmi; pipeline deteksi+align+paste-back (mask ParseNet, bukan kotak); parity WAJIB fixed-noise (baseline §3 Tahap 1 sudah terbukti); `enhance()` tidak mengekspos flag noise — harness harus patch forward / panggil forward langsung.
2. **Integrasi cutout + upscale + compositing ke `clip thumbnail`** — mask Rust = alpha L 0–255; upscale Rust Tahap 2 sebagai pengganti A1 pinned; render end-to-end dari `thumbnail.json` via `clip thumbnail` (wrapper 5a).
3. **Uji buta Boss** (gerbang GO 5c §4.3) — setelah integrasi: set Rust vs set Python, Boss menyatakan setara.
4. **Keputusan terbuka untuk Boss (bukan Tahap 3):** provenance ONNX komunitas vs export-sendiri (Tahap 2 memakai export-sendiri); nasib `ort` 1.16.3 yanked bila vendor bermasalah.

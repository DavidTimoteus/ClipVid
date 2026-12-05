# SPESIFIKASI COMPOSITING — Kartu Rahasia / Kartu TCG v4 (Fase 5c Tahap 3)

**Status:** SPEC SAJA — riset + tulis. TIDAK ada kode diubah, TIDAK ada build/render.
**Tanggal:** 5 Des 2026. **Workdir:** `~/workspace/motion-klip/super-engine-rust/fase5c-thumbnail/`
**Referensi GO:** `kartu-rahasia/out/thumbnail_9x16_v4.png` (md5 `2e7ad1e53ad06bc0d16d8cc5c945e704`, 1.497.312 B, 1080×1920)
+ `thumbnail_3x4_v4.png` (md5 `d4d30bdbf78d8c9d7d55ca9f5ae4c882`, 1.085.362 B, 1080×1440).
Keduanya terverifikasi ulang dari disk 5 Des 2026 (md5 + dimensi cocok dengan LAPORAN_FASE5A §4).
**Builder sumber kebenaran:** `kartu-rahasia/out/thumb_work/build_thumbnails_v4_9x16.py` (21.456 B)
+ `build_thumbnails_v4_3x4.py` (22.522 B) — dibaca SAMPAI HABIS, baris-per-baris.
**Dokumen pendukung:** `kartu-rahasia/out/BUILD_v4.md`, `BUILD_v4_3x4.md`, `AUDIT_MANDOR_v4.md`,
`AUDIT_MANDOR_v4_3x4.md`, `~/workspace/motion-klip/ATURAN_THUMBNAIL.md` (aturan 1–48),
`fase5a-wrapper/LAPORAN_FASE5A.md`, `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP1.md` + `..._TAHAP2.md`.

## Konvensi baca

- **FAKTA** = angka/teks disalin dari file sumber yang dibaca (nama file + lokasi dicantumkan).
- **INFERENSI (confidence)** = angka yang dihitung dari fakta (aritmetika deterministik dari
  konstanta builder) atau diukur dari piksel PNG referensi — confidence ditulis eksplisit.
- **BELUM DIKETAHUI** = dicari di lokasi yang disebutkan, tidak ketemu — JANGAN ditebak.
- Semua koordinat (x, y) dalam piksel kanvas, origin pojok kiri-atas, kecuali dinyatakan
  "koordinat combo" (ruang facecam sebelum paste).
- Semua warna ditulis `(R, G, B)` + hex. Semua ukuran font dalam pt PIL (= px pada 72 dpi).

## KOREKSI terhadap premis tugas (penting — dibuktikan dari disk)

1. **Lokasi BUILD_v4.md:** file `BUILD_v4.md` / `BUILD_v4_3x4.md` TIDAK ada di
   `kartu-rahasia/` — keduanya ada di **`kartu-rahasia/out/`** (bersama PNG + `thumb_work/`).
   `kartu-rahasia/` sendiri hanya berisi `AUDIT_MANDOR_v1.md`, `AUDIT_MANDOR_v2.md`,
   `BUILD_v2.md`, dan `out/`.
2. **Rantai import builder v4 — TIDAK ada import builder v18/v22.** Kedua builder v4 hanya
   meng-import SATU modul bersama:
   `sys.path.insert(0, '.../lucia-puji-baju/out/thumb_work/v2work')` lalu
   `from lucia_v2_facecam import cover_crop, smootherstep, _smooth_shift_curve, _shift_rows`.
   Fungsi `build_facecam_cut_arc` / `apply_arc_torn` / `_torn_curve_x` **DISALIN** (copy-paste)
   dari Logo Love v5 ke dalam tiap builder v4 — bukan import. Modul `lucia_v2_facecam`
   (219 baris, `lucia_v2_facecam.py`) JUGA berisi `build_facecam` / `assemble_facecam` /
   `apply_arc_fade` / `apply_cut_x` (metode v22 lama, fade 40px) — **TIDAK DIPAKAI** oleh v4.
   Yang dipakai v4 dari modul itu hanya 4 fungsi di atas. Tidak ada file builder v18 di rantai ini.
3. **`FACE_T` memang TIDAK ADA** — dikonfirmasi: tidak ada kemunculan `FACE_T` di kedua builder
   v4 maupun di `lucia_v2_facecam.py` (konsisten dengan LAPORAN_FASE5A: 0 kemunculan dari
   451 builder yang dipetakan). Jangan pakai nama itu di `thumbnail.json`.
4. **16:9 v4 TIDAK ADA** — hanya v1/v2 16:9 di `out/` (dari 28–29 Nov). Spec ini hanya 9:16 + 3:4.
5. **SHIFT bukan konstanta literal** — builder MENGHITUNG `SHIFT` tiap run dari masker combo
   (`measure_grid`, y350/y422) dan hasilnya +54. Lihat §1.0.5. Port Rust harus mereplikasi
   perhitungan ini ATAU mem-pin SHIFT=+54 sebagai field + assert.

---

# §1. PIPELINE COMPOSITING v4 LANGKAH DEMI LANGKAH

## §1.0 Blok bersama — combo facecam (IDENTIK untuk 9:16 dan 3:4)

Combo dibangun SEKALI dari aset HD, independen dari posisi paste (LEFT/TOP).
Semua langkah di bawah ada di `build_facecam_cut_arc()` (kedua builder, kode identik
kata-per-kata kecuali docstring) + `apply_arc_torn()` + `_torn_curve_x()`.

### §1.0.0 Geometri dasar (FAKTA — literal di kepala kedua builder)

| Konstanta | Nilai | Sumber |
|---|---|---|
| `SCALE` | **1,95** | literal |
| `PUPIL_HD` | **(347,5; 179,0)** | literal — titik tengah mata di aset HD (dari `measure_pupils.py`, ukur komponen terhubung) |
| `PAD` | **40** | literal — padding di keempat sisi combo (border kiri = `pad_left` = 40 juga) |
| `PUPIL_COMBO` | **(717,6; 389,1)** | hitung: `PUPIL_HD * SCALE + PAD` = (347,5×1,95+40; 179,0×1,95+40) |
| `LEFT0` | **−178** | hitung: `round(540 − 717,6)` = round(−177,6) |
| `TOP` | **−69** | hitung: `round(320 − 389,1)` = round(−69,1) |
| `ARC_BASE` (kanvas) | **710** | literal — "dagu kanvas ~660 + 50 (bahu tampil)" |
| `EDGE_BASE` (combo) | **779** | hitung: `ARC_BASE − TOP` = 710 − (−69) |
| `CX_COMBO` | **717,6** | = `PUPIL_COMBO[0]` |
| Ukuran aset HD | **560×440** | `windah_kartu_390_hd_trim440.png` |
| Ukuran combo (INFERENSI, confidence TINGGI) | **1172×938** | hitung: round(560×1,95)=1092 +80 pad; round(440×1,95)=858 +80 pad |

### §1.0.1 Langkah 1 — Resize + pad

1. Buka `windah_kartu_390_hd_trim440.png`, convert RGBA.
2. Resize ke (1092, 858) dengan **`Image.LANCZOS`** (PIL).
3. `ImageOps.expand(border=(40, 40, 40, 40), fill=(0,0,0,0))` → 1172×938.
4. Alpha hasil = `cut2.split()[3].filter(GaussianBlur(1))` — disimpan sebagai alpha
   orang (`lit_img.putalpha(alpha)` di langkah 3).

⚠️ **RISIKO PORT:** resize LANCZOS PIL ≠ Lanczos3 crate `image` (pelajaran Tahap 1:
mean|diff| 0,064, max 12). WAJIB pakai port `src/pil_resize.rs` (0 piksel beda),
bukan `image::imageops::resize`. Berlaku untuk SEMUA resize di pipeline ini
(facecam, tekstur kertas, sunset/gameplay/logo/watermark — lihat §1.0.6, §1.1.1, §1.1.4).

### §1.0.2 Langkah 2 — B&W v22 + soft knee (aturan 25)

1. `gray = ImageOps.grayscale(cut2.convert('RGB'))` → float32.
2. Kontras: `gray = (gray − 128,0) × 1,15 + 128,0`.
3. Soft knee: `gray = where(gray > 230; 230 + (gray − 230) × 0,2; gray)` — 255 → 230+5 = 235.
4. Clip 0–255, cast **u8 (truncasi)**, convert RGB.
   - FAKTA terukur: F1 (putih murni di wajah) = **0 px** (audit v4 + v4_3x4).

### §1.0.3 Langkah 3 — Cahaya GTA VI (aturan 26)

Screen-blend 0,35, gradien horizontal atas lebar combo `cw` = 1172:

- `xx = linspace(0, 1, cw)` (satu baris, broadcast ke semua baris).
- Bobot pink kiri: `lp = clip(1 − xx×2,2; 0; 1)`; bobot cyan kanan: `lc = clip(xx×2,2 − 1,2; 0; 1)`.
- Warna neon: pink **(255, 45, 149)**, cyan **(0, 200, 255)**; `neon = lp×pink + lc×cyan`.
- `lit = clip(255 − (255 − rgb) × (255 − 0,35×neon) / 255; 0; 255)`, cast **u8 (truncasi)**.
- `lit_img` = RGB hasil → RGBA + alpha dari §1.0.1 langkah 4.
- FAKTA terukur: F2 kiri **R−G = 0,0** (target +18 — TIDAK tercapai, minor, audit LOLOS),
  F2 kanan **−15,7** (3:4; target −14). Audit 9:16 zona kasar: kiri +3,7 / kanan −4,2
  (terdilusi kertas); ukur spesifik rambut kiri −19,9 (sic — audit v4 §7, angka ini
  bertentangan arah dengan target +18; dicatat apa adanya, jangan dipakai sebagai target).

### §1.0.4 Langkah 4 — Potong ORANG dulu di arc, tepi SOBEK TEGAS (aturan 47)

`apply_arc_torn(lit_img, arc_base=779, cx=717,6, w_norm=1172, seed=11)`:

- Kurva sobek `_torn_curve_x(n=1172, seed=11, clip=5,0)`:
  `raw = default_rng(11).normal(0,1,n)` → konvolusi kernel Gaussian σ=10, ±30 tap
  (61 tap, dinormalisasi) → `lp = lp / (std+1e-9) × 1,5` →
  `sine = 2,0×sin(2πx/97 + 0,7) + 1,5×sin(2πx/61 + 2,1)` →
  `clip(sine + lp, −5, +5)`.
- `edge(x) = 779 − 60×((x − 717,6)/(1172/2))² + torn(x)` (koordinat combo).
- `t = clip((edge + 0,5 − y)/1,0; 0; 1,0)` — transisi anti-alias **1 px saja**,
  BUKAN feather. `alpha = alpha × t`.
- Dagu (arc_base − 20 = 759 combo = kanvas 690) jauh di atas edge — tidak terpengaruh.
- Dalam koordinat KANVAS (tambah TOP=−69, LEFT=−124): edge tengah di y=710,
  pusat parabola di x = −124+717,6 = **593,6 ≈ 594**.

⚠️ **RISIKO PORT:** `numpy.random.default_rng(11)` = PCG64 + SeedSequence. Rust harus
mereproduksi stream yang SAMA bit-per-bit, atau kurva sobek (dan noise kertas §1.0.5)
berbeda → tepi bawah kertas bergeser ±5 px → SSIM/PSNR lokal jatuh. Opsi: (a) port
SeedSequence+PCG64 numpy secara setia + uji parity stream; (b) pin kurva hasil sebagai
fixture per ukuran combo (hanya valid bila combo 1172×938 — pecah bila facecam lain
dipakai). Rekomendasi: (a) + uji parity di harness.

### §1.0.5 Langkah 5 — Kertas dari alpha orang YANG SUDAH DIPOTONG (aturan 17–19, 21, 47)

Urutan ini KRITIS (jangan dibalik — aturan 38/39: kertas dibangun dari alpha yang sudah
dipotong, bukan sebaliknya):

1. `a = alpha(lit_img sudah dipotong).filter(GaussianBlur(2))`.
2. `blob = a.filter(MaxFilter(37))` — dilasi **18 px** (aturan 18: MaxFilter 37 = 18 px
   tiap sisi). Nominal border bawah = 18 px; TERUKUR 16 px (lihat §1.0.7).
3. Tepi sobek modul (resep v22, dari `lucia_v2_facecam.build_facecam`):
   - `noise = default_rng(7).random((ch, cw))` → `(noise×255).astype(u8)` → `GaussianBlur(18)`
     → `/255,0`.
   - `torn = clip(bn + (noise − 0,5)×70; 0; 255)` → threshold `>128` → biner 0/255 (float32)
     → `GaussianBlur(1)` → `_shift_rows` dengan `_smooth_shift_curve(n_rows=938, seed=7, clip=5,0)`
     (sine+noise yang sama resepnya dengan §1.0.4, sepanjang sumbu-y) → `GaussianBlur(2,5)`
     → mask `edge` ('L').
   - `_shift_rows`: geser tiap baris horizontal sebesar `round(shift)` px, isi 0 di sisi
     masuk — **TIDAK pakai `np.roll`** (aturan 19).
4. Isi kertas: tekstur `image-0a4e90f0.png` → convert 'L' → resize (1172, 938) LANCZOS →
   `Brightness 1,03` → `Contrast 0,95` (aturan 17).
5. `paper` RGBA: RGB = 255 × (0,85 + 0,15 × tex/255) — multiply halus, tex sebagai float;
   alpha = mask `edge`. Cast u8 (truncasi).
6. `combo = alpha_composite(paper, lit_img)` — kertas di bawah, orang di atas.
7. `paper_mask` yang dikembalikan = mask `edge` (dipakai shadow §1.0.6).

⚠️ **RISIKO PORT (4 sub-risiko, semua harus diuji parity terpisah):**
(a) `GaussianBlur(1/2/2,5/14/18)` PIL = aproksimasi 3-pass box-blur di C Pillow, BUKAN
gaussian sejati — `image::imageops::blur` (gaussian) TIDAK sama. Port algoritma PIL
atau buktikan selisih < ambang.
(b) `MaxFilter(37)`: crate `image` TIDAK punya max-filter morfologi; implementasi
naif O(37²) per piksel atas 1172×938 ≈ 1,5 G operasi — butuh algoritma separable /
van Herk, atau replikasi perilaku PIL (PIL memakai implementasi teroptimasi).
(c) `ImageEnhance.Brightness/Contrast`: rumus sederhana (brightness: ×faktor;
contrast: `(x−mean)×faktor+mean`, mean = rata-rata histogram gambar) + LUT u8
dengan pembulatan PIL — replikasi eksak, jangan kira-kira.
(d) RNG `default_rng(7)` — sama seperti §1.0.4.

### §1.0.6 Langkah 6 — Shadow (aturan 20)

1. `shm` ('L', 1172×938, 0) ← paste `paper_mask` di **(6, 10)**.
2. `shm.filter(GaussianBlur(14))`, lalu `sha = shm × 0,35` (opacity 35%).
3. `sh` RGBA hitam (0,0,0) + alpha `sha` (clip, u8).
4. `sh = apply_arc_torn(sh, arc_base=797, cx=717,6, w_norm=1172, seed=11)` —
   dipotong di tepi LUAR kertas bawah (EDGE_BASE+18 = 797 combo = kanvas y728),
   seed 11 yang sama, supaya tidak ada garis gelap di bawah tepi kertas.
5. Paste: shadow DULU di (LEFT, TOP), baru combo — keduanya `alpha_composite`.

### §1.0.7 Geometri facecam hasil (FAKTA terukur dari BUILD/AUDIT — pakai ini sebagai golden)

| Item | 9:16 v4 | 3:4 v4 | Keterangan |
|---|---|---|---|
| Combo | 1172×938 | 1172×938 (IDENTIK) | §1.0.0 |
| `SHIFT` | **+54** | **+54** (dihitung ulang, hasil sama) | dari y350/y422, rumus `((360−lk)−(rk−720))/2` dirata-rata lalu `round` |
| `LEFT` / `TOP` | **−124 / −69** | −124 / −69 | LEFT = LEFT0+SHIFT = −178+54 |
| Pupil kanvas (jangkar) | (540, 320) | (540, 320) | anchor, BUKAN posisi pupil terukur |
| Pupil kanvas terukur (INFERENSI dari LEFT+PUPIL_COMBO) | **(593,6; 320,1) → (594, 320)** | (594, 320) | cocok `thumbnail.json` 5a: `pupil_canvas_after_shift [594,320]` |
| Mata terukur CC (FAKTA audit) | kiri (546,5; 298,0), kanan (652,0; 346,5) → tengah **(599, 322)** | kiri (541,1; 297,5), kanan (650,6; 344,6) → tengah **(595,9; 321,0)** | +52–59 px kanan dari jangkar — konsekuensi SHIFT +54 (warisan, aturan 45) |
| Kepala | **30,5%** (169 px HD × 1,95 = 330 px) | 30,4–30,5% (168 px × 1,95 = 328 px) | audit 9:16 per baris: y167: 170→332 = 30,7%; y179: 168→328 = 30,3%; y191: 162→316 = 29,2%. Target 32–34% TIDAK tercapai (bahu aset 392 px vs kepala 169 px; SCALE 2,04 akan potong bahu kiri — aturan 40 didahulukan) |
| Rambut atas / dagu | y~62 / y~660 | y~62 / y~660 | utuh, aturan 40 LOLOS |
| Tepi bawah badan → kertas (border) | x300: 695→711; x400: 702→718; x540: 709→725; x700: 707→723 — **16 px konsisten** | x300: 695→710 (**15 px**); x400: 702→718; x540: 709→725; x700: 707→723 — **15–16 px** | 3:4 x300 15 px = artefak ambang minRGB>235 di 1 px, bukan beda geometri (combo+seed SAMA) |
| Gap kertas→kartu | 35–49 px (≥24 ✓) | 25–40 px (≥24 ✓) | 9:16: kartu y760; 3:4: kartu y751 |
| Profil minRGB x540 (FAKTA) | kemeja ~60–64 s.d. y709 → lompat 168 (y709) → putih 251 s.d. y725 → transisi ~5 px ke sunset (249→225) | kemeja ~60–64 s.d. y705 → putih 251 s.d. y725 → transisi ~5 px | tepi TAJAM, bukan fade 40 px |
| Grid aturan 44, SHIFT=+54 (FAKTA, selisih kiri−kanan, pp) | y150 −21,4; y250 −12,2; **y350 −2,5; y422 +1,9**; y500 +38,6; y550 +45,3 | IDENTIK 9:16 | level wajah imbang (±2,5 pp); atas berat kanan, bawah berat kiri — struktural (kepala miring ~24°) |

---

## §1.1 Perakitan kanvas 9:16 (1080×1920) — `build_thumbnails_v4_9x16.py`

Urutan layer (FAKTA — urutan kode; aturan 30: background → grid → paper/facecam → kartu → badge/teks):

### Langkah 1 — Sunset (atas) + gameplay (bawah), cross-fade y860–1060

1. Kanvas dasar `Image.new('RGB', (1080,1920), (12,12,12))`.
2. Sunset: `cover_crop(sun, 1080, 1060, x_bias=0)` → paste (0, 0).
   `cover_crop` (dari `lucia_v2_facecam`): `s = max(tw/w, th/h)`; resize LANCZOS ke
   `(round(w×s), round(h×s))`; `x0 = int((nw−tw) × (0,5 + x_bias×0,5))`,
   `y0 = int((nh−th) × (0,5 + y_bias×0,5))`; crop `(x0, y0, x0+tw, y0+th)`.
   INFERENSI (confidence TINGGI — aritmetika eksak dari ukuran aset §2):
   sunset 1920×1080 → s = max(1080/1920; 1060/1080) = 0,981481 → 1884×1060 →
   **crop x402–1482, y0–1060** (x0=402, y0=0).
3. `sun_ext = Brightness 0,92`.
4. Gameplay: `cover_crop(gp_full, 1080, 1060, x_bias=0,7)` → `Brightness 0,85` →
   `Contrast 1,2` → `UnsharpMask(radius=2, percent=20, threshold=2)` (aturan 28).
   INFERENSI: gameplay 1050×720 → s = max(1080/1050; 1060/720) = 1,472222 →
   1546×1060 → **crop x396–1476, y0–1060** (x0 = int(466×0,85) = 396).
5. `game_ext` dipaste di (0, 860) pada layer RGBA dengan alpha blend:
   `alpha(y) = smootherstep((y−860)/200)×255` untuk y 860–1060; 255 untuk y ≥ 1061; 0 di atas.
   `smootherstep(x) = x³(x(6x−15)+10)`.
   Lalu `alpha_composite` ke kanvas. Hasil: sunset murni y0–859, transisi y860–1060,
   gameplay murni y1061–1919 (gameplay menutupi y860–1920 penuh: 860+1060=1920 ✓).
6. FAKTA isi: frame 390 — kartu "PANIC 54", counter "1/24", jersey kuning;
   TANPA subtitle (aturan 41).

⚠️ **RISIKO PORT:** `UnsharpMask(2,20,2)` PIL (blur + percent/threshold, rumus
`out = in + (in−blur)×percent/100` bila |in−blur|>threshold) vs `image::imageops::unsharpen`
(parameterisasi sigma/threshold berbeda) — verifikasi parity per piksel, jangan asumsi
sama. `ImageEnhance.Contrast` memakai mean histogram gambar — replikasi eksak.

### Langkah 2 — Grid kamera-HP (aturan 30, HANYA di background)

- Layer RGBA kosong 1080×1920; garis putih **(255,255,255,90)**, lebar **2 px**:
  vertikal x=360 dan x=720 (y 0–1920); horizontal y=640 dan y=1280 (x 0–1080).
- `alpha_composite` SETELAH sunset/gameplay, SEBELUM facecam.
- FAKTA terukur dari PNG (5 Des 2026, ukur langsung): garis horizontal y1280 menempati
  **baris y1279–1280** (minRGB 139 vs latar gameplay 76 — cocok alpha 90 di atas 76:
  76 + (90/255)×(255−76) = 139,2 ✓). Jadi garis lebar-2 PIL menempati `[coord−1, coord]`.
- INFERENSI (confidence SEDANG): garis vertikal menempati `[coord−1, coord]` juga
  (x359–360, x719–720) — probe piksel di x720 tidak konklusif (gameplay terang di
  sekitarnya, minRGB 202–234 di x718–722). Verifikasi ulang di harness parity bila perlu.

### Langkah 3 — Facecam + shadow (aturan 47)

- `alpha_composite(sh, (LEFT, TOP))` lalu `alpha_composite(combo, (LEFT, TOP))`,
  LEFT=−124, TOP=−69. Combo terlihat di kanvas x0–1048, y0–869 (bagian negatif terpotong).

### Langkah 4 — Watermark Kacauunk (aturan 15–16)

- `Kacauunk_Watermark_Subscribe_150x150.png` → resize (68, 68) LANCZOS →
  `alpha_composite` di **(46, 58)**. WM_AT = (46, 58); ukuran badge **68 px**.
- FAKTA audit: K-top **y61** (3 px di dalam gambar watermark — properti aset, bukan geometri).

### Langkah 5 — Logo Rockstar (crop v22)

- Sumber `image-9e4ce376.png` (447×447) → crop **(128, 102, 349, 349)** = 221×247 →
  resize (48, 54) LANCZOS → mask 'L' `rounded_rectangle([0,0,47,53], radius=10, fill=255)`
  → RGBA. Dipakai di Langkah 8 (baris "GTA VI" di kartu), BUKAN di-paste sendiri di sini.

### Langkah 6 — Logo GTA VI lingkaran

- Sumber `image-fb76d81b.png` (720×1280) → crop **(2, 411, 619, 886)** = 617×475 →
  kanvas persegi 617×617 hitam (0,0,0), paste di ((617−617)//2, (617−475)//2) = **(0, 71)**
  → resize (150, 150) LANCZOS → mask lingkaran `ellipse([0,0,149,149], fill=255)`.
- `LOGO_D = 150`. Posisi paste: **(465, 976)** — `prof_x0 = (1080−150)//2 = 465`,
  `prof_y0 = hl_y1 + 18` (lihat Langkah 7).
- Ring: ellipse outline **(200, 200, 200, 255)**, width **3**, bbox
  **(463, 974, 617, 1128)** = (prof_x0−2, prof_y0−2, prof_x0+150+2, prof_y0+150+2).

### Langkah 7 — Kartu putih 700×460 di (190, 760)

- Bayangan kartu: layer RGBA → `rounded_rectangle([196, 770, 896, 1230], radius=28,
  fill=(0,0,0,130))` → `GaussianBlur(14)` → composite. (Offset (+6,+10) dari kartu.)
- Kartu: `rounded_rectangle([190, 760, 890, 1220], radius=28, fill=(255,255,255,255))`.
- `CARD_X0 = (1080−700)//2 = 190`; `CARD_Y0 = 760`; `CARD_X1 = 890`; `CARD_Y1 = 1220`.

### Langkah 8 — Teks kartu dua baris (aturan 5, 11, 12)

- Font **Anton** (`Anton-Regular.ttf`), auto-fit: mulai **62**, turun 2 tiap iterasi
  selama `max_w > 664`, lantai 40. FAKTA terukur (PIL, 5 Des 2026): pada 62,
  `max_w = 528,56` ≤ 664 → **ukuran final 62** (loop langsung berhenti).
- `LINES = [[("KARTU ", BLACK), ("TCG", PINK), (" GTA 6?!", BLACK)],
  [("GUA ORANG PERTAMA?!", BLACK)]]` — pink = "TCG" SAJA (perintah Boss 17:08 WIB).
- Warna: `PINK = (220,46,124)` #DC2E7C; `BLACK = (10,10,10)` #0A0A0A;
  `HL_BLUE = (208,231,243)` #D0E7F3.
- Geometri blok: `HL_PAD_X=18, HL_PAD_Y=14, LINE_H=74, GAP=8, block_h=156,
  block_y0 = CARD_Y0+28 = 788`.
- Highlight biru muda: rectangle **[257, 774, 822, 958]** (FAKTA terukur PIL:
  `hl_x0 = int((1080−528,56)/2)−18 = 257`; `hl_x1 = int((1080+528,56)/2)+18 = 822`;
  `hl_y0 = 788−14 = 774`; `hl_y1 = 788+156+14 = 958`).
- Baris teks (FAKTA terukur PIL — `textlength`/`textbbox` Anton 62):
  - Baris 1 "KARTU TCG GTA 6?!": lebar **429,6** px, x0 = **325**; text y = **774**;
    bbox glyph y **794–847** (bbox (0,20,430,73)).
  - Baris 2 "GUA ORANG PERTAMA?!": lebar **528,6** px, x0 = **275**; text y = **856**;
    bbox glyph y **876–929** (bbox (0,20,529,73)).
  - Rumus y per baris: `_ty = block_y0 + i×(LINE_H+GAP) + (LINE_H−f_size)//2 − tb[1]`
    = 788 + i×82 + 6 − 20.
  - Tiap segmen warna digambar berurutan dari x awal baris, maju sebesar
    `textlength(segmen)` (float, tidak dibulatkan per segmen; x awal `int((W−tw)/2)`).
- FAKTA terukur dari render: pink "TCG" **2.668 px** (x483–563, y794–846 — cocok
  dengan bbox baris 1); baris 2 **0 px pink**; total pink 3.149 px (sisanya logo GTA VI).
  Audit (definisi pink berbeda): TCG 2.636–2.675 px; total 2.657–3.286 px.

### Langkah 9 — Logo + divider + baris "GTA VI" di dalam kartu

- Logo GTA VI (Langkah 6) di (465, 976); ring di (463, 974, 617, 1128).
- Divider: garis horizontal y = **1142** (`div_y = prof_y0+150+16`), x 200–870
  (`CARD_X0+10` s.d. `CARD_X1−10`), fill **(180,180,180,255)**, width 2.
- Baris "GTA VI": `ay_y = div_y+14 = 1156`. Ikon Rockstar (48×54) di
  **(451, 1156)**; teks "GTA VI" font **NotoSans-Regular 38**, fill **(90,90,90,255)**,
  di (513, 1162) (x = start_x+48+14; y = ay_y+6).
  FAKTA terukur PIL: `w_ay = 116,0`; `total_w = 48+14+116 = 178,0`;
  `start_x = int((1080−178)/2) = 451`.
- Kanvas di-convert ke RGB di akhir langkah ini (sebelum strip).

### Langkah 10 — Label strip (aturan 14)

- Strip: rectangle **[0, 1560, 1080, 1660]** fill **(0,0,0,90)**.
- Label: `[("MOTION", WHITE), ("KLIP", WHITE), ("WINDAH", WHITE),
  ("BASUDARA", WHITE), ("GTA VI", GOLD)]`, centers **[0,10; 0,28; 0,50; 0,68; 0,88]**,
  font **NotoSans-Bold**, auto-fit: mulai **40**, turun 2 selama ada gap antar-label
  < 10 px, lantai 28.
- FAKTA terukur PIL (5 Des 2026): ukuran final **36**. Lebar teks:
  MOTION 154,3; KLIP 80,9; WINDAH 156,4; BASUDARA 195,5; GTA VI 116,0.
  x0: **30, 261, 461, 636, 892**. Gap: 76,7 / 119,1 / 18,6 / 60,5 px.
  (Pada ukuran 40 gap WINDAH→BASUDARA ≈ −2 px; pada 38 ≈ +9 px < 10 — loop
  baru berhenti di 36. Lihat risiko flip di §5.)
- Emas: `GOLD = (243,200,104)` #F3C868, TERAKHIR; cx emas = 0,88×1080 = **950,4**
  (teoretis); FAKTA terukur audit: **cx 949,4–949,6**, x894–1006, target 950.
- Teks label di y = **1585** (strip_y0 + 25; literal `1585` di kode 9:16).

### Langkah 11 — Bar kontrol kamera paling bawah

- Gradien: array RGBA; untuk y 1690–1919: alpha = `int(200×(y−1690)/230)` (0→199),
  RGB = 0. (Di y1919 alpha 199, bukan 200 — pembulatan `int()`.)
- Mini thumb: `cover_crop(gp_full, 90, 90)` → 90×90 → mask rounded r12 →
  paste **(60, 1760)**. INFERENSI: crop dari 1050×720: s=0,125 → 131×90 →
  **crop x20–110, y0–90** (x0 = int(41×0,5) = 20).
- Shutter: outline ellipse bbox **[485, 1755, 595, 1865]** (pusat (540,1810), r 55),
  outline putih width 6; isi ellipse bbox **[498, 1768, 582, 1852]** (r 42) putih solid.
- Flip icon: pusat **(998, 1803)**, r 35; dua arc (200°–340° dan 20°–160°) putih
  width 5; garis vertikal (1018,1783)–(1018,1823) width 5; dua garis miring
  (1018,1783)–(1006,1791) dan (1018,1823)–(1006,1815) width 5.
- Simpan: `thumbnail_9x16_v4.png` (RGB). md5 `2e7ad1e5…` (FAKTA, 3 run identik di 5a).

---

## §1.2 Perakitan kanvas 3:4 (1080×1440) — `build_thumbnails_v4_3x4.py`

Facecam combo IDENTIK (§1.0 — fungsi + seed + konstanta disalin kata-per-kata).
Yang berbeda HANYA layout kanvas (aturan 46: kriteria sama, posisi/scale menyesuaikan
tinggi kanvas). `SEAM = 720`.

### Langkah 1 — Sunset + gameplay, cross-fade y660–780

- Sunset: `cover_crop(sun, 1080, SEAM+60=780, x_bias=0)` → paste (0,0);
  `Brightness 0,92`. INFERENSI: 1920×1080 → s=0,722222 → 1387×780 →
  **crop x153–1233, y0–780** (x0 = int(307×0,5) = 153).
- Gameplay: `cover_crop(gp_full, 1080, 1060, x_bias=0,7)` — crop SAMA seperti 9:16
  (x396–1476, 1546×1060) → `Brightness 0,85` → `Contrast 1,2` → `UnsharpMask(2,20,2)` →
  paste **(0, 660)** (SEAM−60). Bagian bawah crop (y1440–1720) terpotong kanvas.
- Blend: `alpha(y) = smootherstep((y−660)/120)×255` untuk y 660–780; 255 untuk y ≥ 781.
- FAKTA (BUILD_v4_3x4): jersey kuning "PANIC 54" terlihat 3.590 px kuning di y1211–1440
  (bbox x105–1006, y1261–1404) — sebagian di balik kartu, sebagian di celah kartu–strip
  (y1211–1229), menembus strip (alpha 90) dan area bar. Sisi kartu (y751–1211,
  x0–190 + x890–1080): 0 px kuning. Kompromi 3:4 yang dilaporkan jujur (bukan cacat build).

### Langkah 2 — Grid

- Vertikal x=360, x=720 (sama). Horizontal **y=480 dan y=960** (bukan 640/1280).
  Putih (255,255,255,90), lebar 2 px.
- FAKTA terukur dari PNG: garis horizontal y960 menempati **baris y959–960**
  (minRGB 135 vs latar 70) — konsisten `[coord−1, coord]` seperti 9:16.

### Langkah 3 — Facecam + shadow

- IDENTIK 9:16: `sh` lalu `combo` di (LEFT, TOP) = (−124, −69).

### Langkah 4 — Watermark

- IDENTIK: 68×68 di (46, 58). K-top y61.

### Langkah 5–6 — Logo Rockstar + logo GTA VI

- IDENTIK (crop/resize/mask sama). Posisi paste logo berubah karena `prof_y0`
  mengikuti kartu (lihat Langkah 7–8): logo di **(465, 967)**; ring bbox
  **(463, 965, 617, 1119)**.

### Langkah 7 — Kartu putih 700×460 di (190, 751)

- `CARD_Y0 = 751` (bukan 760). Bayangan: rounded rect [196, 761, 896, 1221], r28,
  hitam a130, blur 14. Kartu: [190, 751, 890, 1211], r28, putih.
- Alasan (FAKTA, BUILD_v4_3x4): gap 24 px dari kertas terendah (~727, di tengah);
  kartu bawah y1211. Strip TIDAK di y1170 (referensi Cilukba/Lucia) karena
  727+24+460 = 1211 > 1170 — kartu tidak muat.

### Langkah 8 — Teks kartu dua baris

- IDENTIK: Anton auto-fit → **62** (max_w 528,56 ≤ 664); LINES, warna, HL_BLUE sama.
- Geometri (FAKTA terukur PIL): `block_y0 = 751+28 = 779`; highlight
  **[257, 765, 822, 949]**; baris 1 text y **765** (bbox glyph 785–838);
  baris 2 text y **847** (bbox glyph 867–920). x0 baris: 325 / 275 (sama).

### Langkah 9 — Logo + divider + baris "GTA VI"

- Logo di (465, 967); ring (463, 965, 617, 1119).
- Divider y = **1133** (967+150+16), x 200–870, (180,180,180), width 2.
- Baris "GTA VI": `ay_y = 1147`; ikon Rockstar (451, 1147); teks (513, 1153),
  NotoSans-Regular 38, (90,90,90).

### Langkah 10 — Label strip

- Strip: **[0, 1229, 1080, 1304]** fill (0,0,0,90). Jeda 18 px dari kartu bawah
  (1211 → 1229), pola Cilukba 3:4.
- Label: IDENTIK (urutan, centers, GOLD cx 0,88, auto-fit → **36**,
  lebar/x0/gap sama — lebar kanvas sama 1080).
- Teks label di y = **1248** (`STRIP_Y0 + 19` — literal di kode 3:4; BUKAN 1585).
  FAKTA audit: emas cx **949,3–949,5**, x894–1006.

### Langkah 11 — Bar kontrol kamera

- Gradien dari **y1326** (22 px di bawah strip): alpha = `int(200×(y−1326)/114)`
  untuk y 1326–1439 (0→198), RGB 0.
- Mini thumb 90×90 (crop sama) di **(60, 1330)**.
- Shutter: pusat **(540, 1380)** — outline bbox [485, 1325, 595, 1435] w6;
  isi [498, 1338, 582, 1422].
- Flip icon: pusat **(998, 1375)**, r 35, pola arc/garis SAMA seperti 9:16.
- Simpan: `thumbnail_3x4_v4.png` (RGB). md5 `d4d30bdb…` (FAKTA).

---

# §2. ASET INPUT + PATH DI DISK (semua dicek keberadaan + md5, 5 Des 2026)

Workdir builder: `~/workspace/motion-klip/kartu-rahasia/out/thumb_work/` (= `WORK`).
Semua path absolut di bawah ini FAKTA dari kode builder + `ls`/`md5sum` 5 Des 2026.

## §2.1 Aset per klip (Kartu Rahasia, frame 390)

| # | Aset | Path | Ukuran | md5 (terukur) | Dipakai di |
|---|---|---|---|---|---|
| A1 | Facecam HD trim440 | `.../kartu-rahasia/out/thumb_work/windah_kartu_390_hd_trim440.png` | 560×440 RGBA, 177.546 B | `34e02d6d7ed7d93a40c947c8bd030b49` ✅ cocok thumbnail.json 5a | §1.0 (SATU-SATUNYA input facecam builder) |
| A2 | Gameplay no-face | `.../kartu-rahasia/out/thumb_work/gameplay_390_noface.png` | 1050×720 RGB, 470.515 B | `29832e26a60be7f82735d351ae77dc01` | §1.1.1 / §1.2.1 (cover_crop + mini thumb) |
| A3 | Frame 390 mentah | `.../kartu-rahasia/out/thumb_work/frame_390.png` | 1280×720 RGB, 625.087 B | `0e4407fe0fb2554484803ddc43e46d01` | TIDAK dipakai builder v4 (referensi/audit; `frame390_720p.png` file yang sama isinya) |

## §2.2 Aset bersama (media_library + font)

| # | Aset | Path | Ukuran | md5 (terukur) | Dipakai di |
|---|---|---|---|---|---|
| B1 | Sunset | `~/workspace/user/media_library/image/image-1036c599.png` | 1920×1080 RGB, 1.772.866 B | `932b7dc118ee58772e98eae3f1515a7a` | §1.1.1 / §1.2.1 |
| B2 | Rockstar | `~/workspace/user/media_library/image/image-9e4ce376.png` | 447×447 RGB, 160.144 B | `931ac359c600c048fac11164d3cd607a` | §1.1 Langkah 5 |
| B3 | Watermark Kacauunk | `~/workspace/user/media_library/image/Kacauunk_Watermark_Subscribe_150x150.png` | 150×150 RGBA, 15.174 B | `fe57e9e9e9527b695c164c7873b00133` | §1.1.4 / §1.2.4 |
| B4 | Logo GTA VI | `~/workspace/user/media_library/image/image-fb76d81b.png` | 720×1280 RGB, 294.885 B | `bf3869a8b23f46eab3b3456c834bbd22` | §1.1.6 |
| B5 | Kertas kusut (PAPER_TEX) | `~/workspace/user/media_library/image/image-0a4e90f0.png` | 402×287 RGBA, 85.335 B | `ba84dbd6a233735aa1ec087dd838dd01` | §1.0.5 |
| B6 | Font Anton | `~/workspace/motion-klip/lucia-puji-baju/out/thumb_work/v2work/Anton-Regular.ttf` | 170.812 B | `da0af4e9427ac8ddcac1a4eb0fb06f69` | teks kartu (Anton 62) |
| B7 | Font NotoSans-Bold | `/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf` | 515.752 B | `859f42498d3fcae33f5ae809c4f8c885` | label strip (Bold 36) |
| B8 | Font NotoSans-Regular | `/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf` | 512.672 B | `d36dcb78f876e306e0dd9e7b4c2f7628` | baris "GTA VI" (Regular 38) |

## §2.3 Rantai asal aset HD (konteks — BUKAN input builder v4)

- `face_crop_raw.png` (280×260, 74.185 B) → cutout rembg (`make_cutout.py`,
  `face_kartu_cutout.png`, 47.069 B) → upscale (`upscale_kartu_390.py`,
  Real-ESRGAN x2plus + GFPGAN, venv `upscaler-venv`) → `windah_kartu_390_hd.png`
  (560×520 RGBA, 225.318 B, md5 `31772ec1f8f18c77ccc2eae499d7391e`) → **trim** →
  `windah_kartu_390_hd_trim440.png` (560×440).
- **FAKTA baru (diukur 5 Des 2026, bukan dari dokumen): trim = potong 80 baris BAWAH
  dari HD, tanpa geser:** `trim440 == hd[0:440]` persis (mean|diff| = 0,0 pada offset
  y0=0; offset 1 sudah 1,221). Jadi trim440 = baris 0–439 dari `windah_kartu_390_hd.png`.
  Skrip trim TIDAK ADA di disk (konsisten LAPORAN_FASE5A §5 butir 2) — tapi geometrinya
  kini TERBUKTI dari piksel, bukan tebakan.
- Konsekuensi untuk Tahap 3: modul compositing menerima A1 (trim440) sebagai input
  langsung (pinned artifact, mode seperti 5a). Re-cut/re-upscale BUKAN bagian Tahap 3.
  Modul cutout (Tahap 1) + upscale (Tahap 2) sudah ada terpisah; integrasi diputuskan
  di luar spec ini.

## §2.4 Yang TIDAK ada / TIDAK dipakai

- Builder v4 16:9 — TIDAK ADA (hanya v1/v2 16:9, 28–29 Nov).
- `facecam` dari klip publish — DILARANG aturan 42; v4 memakai VOD asli (frame 390).
- Font **Kanit Black — TIDAK DIPAKAI builder v4 sama sekali** (lihat §5.3 untuk
  inventaris lengkapnya — hanya relevan bila Tahap 3 berencana memakainya, yang
  TIDAK direkomendasikan untuk reproduksi v4).

---

# §3. DESAIN `thumbnail.json` GENERIK

## §3.1 Prinsip

1. **Nama field = nama yang HIDUP di kode builder v4** (literal variabel/konstanta).
   `thumbnail.json` 5a (`fase5a-wrapper/examples/kartu-v4/thumbnail.json`) sudah memakai
   prinsip ini dan TERVERIFIKASI parse + semua file pin-nya ada (LAPORAN_FASE5A §4, §7).
   Spec ini MEMPERLUAS schema itu (field yang tadinya implisit di kode kini eksplisit),
   TANPA mengganti nama field yang sudah ada.
2. **Tidak ada field karangan.** Setiap field di §3.2 memetakan ke literal / variabel /
   nilai terukur di builder v4. Field yang nilainya dihitung runtime (mis. `shift`)
   diberi `computed_from` + rumus, bukan angka mati.
3. **Satu JSON per klip, dua format di dalamnya** (`formats."9x16"` + `formats."3x4"`),
   karena facecam combo + kartu + label IDENTIK — yang berbeda hanya layout kanvas.
   `overrides."3x4"` HANYA berisi yang benar-benar berbeda (pola 5a dipertahankan).
4. **Pinned artifact:** `upscale.mode = "pinned"` (warisan 5a §5) — Tahap 3 TIDAK
   me-re-run upscale; `asset_hd` + `asset_hd_md5` diverifikasi, gagal → fail-fast.
5. **Ukuran font final DIPIN sebagai field eksplisit** (`card.size_final`,
   `label_strip.size_final`) — lihat risiko flip auto-fit di §5.2. Auto-fit tetap
   diimplementasikan + di-assert sama dengan nilai pin (bukan dihilangkan).

## §3.2 Schema field-per-field

| Field | Tipe | Asal di builder v4 | Keterangan |
|---|---|---|---|
| `_meta.clip` | string | — (dokumen) | Nama klip, bebas |
| `_meta.note` | string | — (dokumen) | Catatan provenance; WAJIB sebut builder + larangan FACE_T |
| `_meta.source_of_truth` | string | — (dokumen) | Path builder .py |
| `version` | string | — (dokumen) | `"v4"` untuk Kartu; naik per revisi builder |
| `clip` | string | — (dokumen) | Nama klip |
| `out_dir` | path | `OUT_DIR` | Direktori output PNG |
| `work_dir` | path | `WORK` | Direktori aset kerja (thumb_work) |
| `python` | string | — (5a) | `"python3"` (jejak wrapper; tidak dipakai native) |
| `assets.font_anton` | path | `FONT_ANTON` | B6 |
| `assets.font_bold` | path | `FONT_B` | B7 — NAMA BARU (di 5a belum ada field ini; di kode namanya `FONT_B`) |
| `assets.font_regular` | path | `FONT_R` | B8 — NAMA BARU (di kode `FONT_R`) |
| `assets.gtavi_logo` | path | `GTAVI_LOGO` | B4 |
| `assets.paper_tex` | path | `PAPER_TEX` | B5 |
| `assets.rockstar` | path | `ROCKSTAR` | B2 |
| `assets.sunset` | path | `SUNSET` | B1 |
| `assets.watermark` | path | `WM` | B3 |
| `facecam.asset_hd` | filename | `FACE_HD` (basename) | A1 |
| `facecam.asset_hd_md5` | string | — (diukur) | `34e02d6d…` untuk Kartu; fail-fast bila beda |
| `facecam.asset_hd_size` | [w, h] | — (diukur) | [560, 440] |
| `facecam.frame` | int | komentar builder | 390 |
| `facecam.frame_note` | string | komentar builder | Deskripsi momen VOD |
| `facecam.pupil_hd` | [x, y] float | `PUPIL_HD` | (347,5; 179,0) |
| `facecam.scale` | float | `SCALE` | 1,95 |
| `facecam.pad` | int | `PAD` | 40 |
| `facecam.pupil_canvas` | [x, y] int | — (jangkar) | [540, 320] — anchor, BUKAN pupil terukur |
| `facecam.arc_base` | int | `ARC_BASE` | 710 (kanvas) |
| `facecam.arc_coeff` | float | literal `60.0` di `apply_arc_torn` | 60 — koefisien parabola |
| `facecam.torn_seed_bottom` | int | `seed=11` di `apply_arc_torn` | 11 |
| `facecam.torn_seed_paper` | int | `default_rng(7)` di `build_facecam_cut_arc` | 7 |
| `facecam.torn_clip` | float | `clip=5.0` | 5,0 |
| `facecam.bw_contrast` | float | literal `1.15` | 1,15 (aturan 25) |
| `facecam.soft_knee` | {threshold, factor} | literal `230`, `0.2` | lum>230 dikompres ×0,2 |
| `facecam.neon_strength` | float | literal `0.35` | 0,35 (aturan 26) |
| `facecam.neon_pink` | [r,g,b] | literal `(255,45,149)` | pink kiri |
| `facecam.neon_cyan` | [r,g,b] | literal `(0,200,255)` | cyan kanan |
| `facecam.paper_dilate` | int | `MaxFilter(37)` | 37 → 18 px |
| `facecam.paper_noise_amp` | float | literal `70` | amplitudo `(noise−0,5)×70` |
| `facecam.paper_threshold` | int | literal `128` | threshold biner |
| `facecam.shadow_offset` | [dx, dy] | literal `(6,10)` | (6, 10) |
| `facecam.shadow_blur` | float | literal `14` | GaussianBlur(14) |
| `facecam.shadow_opacity` | float | literal `0.35` | 0,35 |
| `facecam.shift` | int | `SHIFT` (DIHITUNG runtime) | +54 untuk Kartu — `computed_from: "measure_grid y350/y422"` |
| `facecam.facecam_left` | int | `LEFT` (DIHITUNG: LEFT0+SHIFT) | −124 |
| `facecam.facecam_top` | int | `TOP` | −69 |
| `gameplay.asset` | filename | `GP_FULL` (basename) | A2 |
| `gameplay.asset_md5` | string | — (diukur, BARU — 5a belum punya) | `29832e26…` |
| `gameplay.frame` | int | komentar builder | 390 |
| `gameplay.crop` | [w, h] | literal `cover_crop(..., 1080, 1060)` | [1080, 1060] |
| `gameplay.x_bias` | float | literal `0.7` | 0,7 |
| `gameplay.brightness` | float | literal `0.85` | 0,85 |
| `gameplay.contrast` | float | literal `1.2` | 1,2 |
| `gameplay.unsharp` | {radius, percent, threshold} | literal `(2,20,2)` | UnsharpMask(2,20,2) |
| `gameplay.sunset_brightness` | float | literal `0.92` | 0,92 |
| `card.lines` | [[[text, color]...]...] | `LINES` | segmen warna per baris; color ∈ `black/pink` (+ `gold` bila perlu) |
| `card.size` | [w, h] | `CARD_W, CARD_H` | [700, 460] |
| `card.y0` | int | `CARD_Y0` (9:16) | 760 |
| `card.radius` | int | literal `28` | 28 |
| `card.shadow` | {dx, dy, alpha, blur} | literal `(6,10,130,14)` | offset (6,10), hitam a130, blur 14 |
| `card.font_size_start` | int | literal `_f_size = 62` | 62 |
| `card.font_size_min` | int | literal `>= 40` | 40 |
| `card.font_size_final` | int | TERUKUR PIL (BARU — pin) | **62** |
| `card.max_w` | int | literal `664` | 664 |
| `card.max_w_measured` | float | TERUKUR PIL (BARU — pin) | **528,56** |
| `card.line_h` | int | `LINE_H` | 74 |
| `card.line_gap` | int | `GAP` | 8 |
| `card.hl_pad` | [x, y] | `HL_PAD_X, HL_PAD_Y` | [18, 14] |
| `card.logo_d` | int | `LOGO_D` | 150 |
| `card.logo_gap_after_hl` | int | literal `18` | hl_y1+18 = prof_y0 |
| `card.divider_gap` | int | literal `16` | prof_y0+150+16 = div_y |
| `card.row_gap` | int | literal `14` | div_y+14 = ay_y |
| `card.row_font_size` | int | literal `38` | NotoSans-Regular 38 |
| `card.row_icon_gap` | int | literal `14` | ikon→teks 14 px |
| `label_strip.labels` | [string] | `labels` | ["MOTION","KLIP","WINDAH","BASUDARA","GTA VI"] |
| `label_strip.centers` | [float] | `centers` | [0,10; 0,28; 0,50; 0,68; 0,88] |
| `label_strip.gold_last` | bool | `('GTA VI', GOLD)` terakhir | true |
| `label_strip.gold_cx` | float | `centers[4]` | 0,88 |
| `label_strip.font_size_start` | int | literal `_lab_size = 40` | 40 |
| `label_strip.font_size_min` | int | literal `>= 28` | 28 |
| `label_strip.font_size_final` | int | TERUKUR PIL (BARU — pin) | **36** |
| `label_strip.min_gap` | int | literal `>= 10` | 10 px |
| `label_strip.strip_alpha` | int | literal `90` | hitam a90 |
| `label_strip.text_dy_9x16` | int | literal `1585` | y teks 9:16 (absolut; lihat §3.3) |
| `colors.pink/black/hl_blue/gold/white` | [r,g,b] | literal `PINK/BLACK/HL_BLUE/GOLD/WHITE` | (220,46,124)/(10,10,10)/(208,231,243)/(243,200,104)/(255,255,255) |
| `colors.divider` | [r,g,b] | literal `(180,180,180)` | (180,180,180) |
| `colors.row_text` | [r,g,b] | literal `(90,90,90)` | (90,90,90) |
| `colors.ring` | [r,g,b] | literal `(200,200,200)` | (200,200,200) |
| `colors.base` | [r,g,b] | literal `(12,12,12)` | (12,12,12) |
| `grid.verticals` | [x, x] | literal `(360,720)` | [360, 720] |
| `grid.alpha` | int | literal `90` | 90 |
| `grid.width` | int | literal `width=2` | 2 |
| `watermark.size` | int | literal `68` | 68 |
| `watermark.at` | [x, y] | literal `(46,58)` | [46, 58] |
| `formats."9x16".builder` | string | — (dokumen) | `build_thumbnails_v4_9x16.py` |
| `formats."9x16".size` | [w, h] | `W, H` | [1080, 1920] |
| `formats."9x16".output` | string | — (dokumen) | `thumbnail_9x16_v4.png` |
| `formats."9x16".expected_md5` | string | — (diukur) | `2e7ad1e5…` |
| `formats."9x16".crossfade` | {y0, y1} | literal `860, 1061` | fade y860–1060, gameplay penuh ≥1061 |
| `formats."9x16".grid_horizontals` | [y, y] | literal `(640,1280)` | [640, 1280] |
| `formats."9x16".strip` | {y0, y1} | literal `1560, 1660` | [1560, 1660] |
| `formats."9x16".bar_y0` | int | literal `1690` | 1690 |
| `formats."9x16".mini_thumb_at` | [x, y] | literal `(60,1760)` | [60, 1760] |
| `formats."9x16".shutter_cy` | int | literal `1755..1865` | 1810 (pusat) |
| `formats."9x16".flip_c` | [x, y] | literal `(998,1803)` | [998, 1803] |
| `formats."3x4".builder/size/output/expected_md5` | — | sama, 3:4 | `build_thumbnails_v4_3x4.py` / [1080,1440] / `thumbnail_3x4_v4.png` / `d4d30bdb…` |
| `formats."3x4".seam` | int | `SEAM` | 720 |
| `formats."3x4".crossfade` | {y0, y1} | literal `SEAM−60, SEAM+61` | fade y660–780, gameplay penuh ≥781 |
| `formats."3x4".grid_horizontals` | [y, y] | literal `(480,960)` | [480, 960] |
| `formats."3x4".strip` | {y0, y1} | `STRIP_Y0, STRIP_Y1` | [1229, 1304] |
| `formats."3x4".bar_y0` | int | `BAR_Y0` | 1326 |
| `formats."3x4".mini_thumb_at` | [x, y] | literal `(60,1330)` | [60, 1330] |
| `formats."3x4".shutter_cy` | int | literal `1380` | 1380 |
| `formats."3x4".flip_c` | [x, y] | literal `(998,1375)` | [998, 1375] |
| `formats."3x4".overrides` | {card_y0, facecam_left, pupil_canvas_after_shift} | — (5a; dihitung) | `card_y0` 751, `facecam_left` −124, `pupil_canvas_after_shift` [594, 320] |
| `upscale.mode` | string | — (5a) | `"pinned"` |
| `upscale.models/script/source/output/venv_python` | — | — (5a, dari `upscale_kartu_390.py`) | lihat contoh §3.3 |

CATATAN SKEMA:
- `facecam.shift`, `facecam.facecam_left`, `card.font_size_final`,
  `card.max_w_measured`, `label_strip.font_size_final` adalah nilai HASIL (computed /
  measured) — di JSON mereka berfungsi sebagai PIN + ASSERT, bukan input bebas.
  Implementasi Rust WAJIB menghitung ulang (measure_grid / auto-fit) dan membandingkan
  dengan pin; bila beda → FAIL (jangan diam-diam pakai pin sebagai pengganti hitungan).
- `label_strip.text_dy_9x16` dicatat sebagai nilai absolut 1585 (kode 9:16 memakai
  literal `1585`, bukan rumus). Untuk 3:4 kode memakai `STRIP_Y0 + 19` (= 1248).
  Beda gaya ini ASLI dari builder — jangan "dirapikan" jadi satu rumus tanpa mencatatnya.
- Field `formats."3x4".overrides` dipertahankan dari 5a untuk kompatibilitas; isi
  `card_y0`/`facecam_left`/`pupil_canvas_after_shift` SAMA dengan field kanonik
  (`card.y0` 3:4 / `facecam.facecam_left` / pupil terukur) — duplikasi ini warisan 5a,
  dan bila keduanya bertentangan, field kanonik (§3.2 atas) yang menang.

## §3.3 Contoh JSON lengkap — Kartu v4 (9:16 + 3:4)

```json
{
  "_meta": {
    "clip": "Kartu Rahasia / Kartu TCG — thumbnail v4 (Boss valid 30 Nov 17:39 WIB; audit Mandor LOLOS)",
    "note": "Semua nama field memakai nama YANG HIDUP DI KODE builder v4 (build_thumbnails_v4_9x16.py / build_thumbnails_v4_3x4.py). FACE_T TIDAK ADA di builder mana pun — jangan pakai nama itu. Nilai DIVERIFIKASI dari source builder + ukur PIL 5 Des 2026, bukan dari ringkasan.",
    "source_of_truth": "kartu-rahasia/out/thumb_work/build_thumbnails_v4_9x16.py + build_thumbnails_v4_3x4.py + AUDIT_MANDOR_v4.md + SPEC_TAHAP3.md §1"
  },
  "version": "v4",
  "clip": "Kartu Rahasia",
  "out_dir": "/home/hatch/workspace/motion-klip/kartu-rahasia/out",
  "work_dir": "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumb_work",
  "python": "python3",
  "assets": {
    "font_anton": "/home/hatch/workspace/motion-klip/lucia-puji-baju/out/thumb_work/v2work/Anton-Regular.ttf",
    "font_bold": "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
    "font_regular": "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "gtavi_logo": "/home/hatch/workspace/user/media_library/image/image-fb76d81b.png",
    "paper_tex": "/home/hatch/workspace/user/media_library/image/image-0a4e90f0.png",
    "rockstar": "/home/hatch/workspace/user/media_library/image/image-9e4ce376.png",
    "sunset": "/home/hatch/workspace/user/media_library/image/image-1036c599.png",
    "watermark": "/home/hatch/workspace/user/media_library/image/Kacauunk_Watermark_Subscribe_150x150.png"
  },
  "colors": {
    "pink": [220, 46, 124], "black": [10, 10, 10], "hl_blue": [208, 231, 243],
    "gold": [243, 200, 104], "white": [255, 255, 255],
    "divider": [180, 180, 180], "row_text": [90, 90, 90], "ring": [200, 200, 200],
    "base": [12, 12, 12]
  },
  "facecam": {
    "asset_hd": "windah_kartu_390_hd_trim440.png",
    "asset_hd_md5": "34e02d6d7ed7d93a40c947c8bd030b49",
    "asset_hd_size": [560, 440],
    "frame": 390,
    "frame_note": "VOD #1 03:17:06.50 — 'guys. Gua dapat TCG.' Windah mulut terbuka 'wow', mata terbuka menatap kamera; gameplay kartu PANIC 54",
    "pupil_hd": [347.5, 179.0],
    "scale": 1.95,
    "pad": 40,
    "pupil_canvas": [540, 320],
    "arc_base": 710,
    "arc_coeff": 60.0,
    "torn_seed_bottom": 11,
    "torn_seed_paper": 7,
    "torn_clip": 5.0,
    "bw_contrast": 1.15,
    "soft_knee": {"threshold": 230, "factor": 0.2},
    "neon_strength": 0.35,
    "neon_pink": [255, 45, 149],
    "neon_cyan": [0, 200, 255],
    "paper_dilate": 37,
    "paper_noise_amp": 70.0,
    "paper_threshold": 128,
    "shadow_offset": [6, 10],
    "shadow_blur": 14,
    "shadow_opacity": 0.35,
    "shift": 54,
    "shift_computed_from": "measure_grid y350/y422: ((360-lk)-(rk-720))/2 dirata-rata, round",
    "facecam_left": -124,
    "facecam_top": -69
  },
  "gameplay": {
    "asset": "gameplay_390_noface.png",
    "asset_md5": "29832e26a60be7f82735d351ae77dc01",
    "frame": 390,
    "crop": [1080, 1060],
    "x_bias": 0.7,
    "brightness": 0.85,
    "contrast": 1.2,
    "unsharp": {"radius": 2, "percent": 20, "threshold": 2},
    "sunset_brightness": 0.92
  },
  "card": {
    "lines": [
      [["KARTU ", "black"], ["TCG", "pink"], [" GTA 6?!", "black"]],
      [["GUA ORANG PERTAMA?!", "black"]]
    ],
    "size": [700, 460],
    "y0": 760,
    "radius": 28,
    "shadow": {"dx": 6, "dy": 10, "alpha": 130, "blur": 14},
    "font_size_start": 62,
    "font_size_min": 40,
    "font_size_final": 62,
    "max_w": 664,
    "max_w_measured": 528.56,
    "line_h": 74,
    "line_gap": 8,
    "hl_pad": [18, 14],
    "logo_d": 150,
    "logo_gap_after_hl": 18,
    "divider_gap": 16,
    "row_gap": 14,
    "row_font_size": 38,
    "row_icon_gap": 14
  },
  "label_strip": {
    "labels": ["MOTION", "KLIP", "WINDAH", "BASUDARA", "GTA VI"],
    "centers": [0.10, 0.28, 0.50, 0.68, 0.88],
    "gold_last": true,
    "gold_cx": 0.88,
    "font_size_start": 40,
    "font_size_min": 28,
    "font_size_final": 36,
    "min_gap": 10,
    "strip_alpha": 90,
    "text_dy_9x16": 1585
  },
  "grid": {"verticals": [360, 720], "alpha": 90, "width": 2},
  "watermark": {"size": 68, "at": [46, 58]},
  "formats": {
    "9x16": {
      "builder": "build_thumbnails_v4_9x16.py",
      "size": [1080, 1920],
      "output": "thumbnail_9x16_v4.png",
      "expected_md5": "2e7ad1e53ad06bc0d16d8cc5c945e704",
      "crossfade": {"y0": 860, "y1": 1061},
      "grid_horizontals": [640, 1280],
      "strip": {"y0": 1560, "y1": 1660},
      "bar_y0": 1690,
      "mini_thumb_at": [60, 1760],
      "shutter_cy": 1810,
      "flip_c": [998, 1803]
    },
    "3x4": {
      "builder": "build_thumbnails_v4_3x4.py",
      "size": [1080, 1440],
      "output": "thumbnail_3x4_v4.png",
      "expected_md5": "d4d30bdbf78d8c9d7d55ca9f5ae4c882",
      "seam": 720,
      "crossfade": {"y0": 660, "y1": 781},
      "grid_horizontals": [480, 960],
      "strip": {"y0": 1229, "y1": 1304},
      "bar_y0": 1326,
      "mini_thumb_at": [60, 1330],
      "shutter_cy": 1380,
      "flip_c": [998, 1375],
      "overrides": {"card_y0": 751, "facecam_left": -124, "pupil_canvas_after_shift": [594, 320]}
    }
  },
  "upscale": {
    "mode": "pinned",
    "models": ["RealESRGAN_x2plus.pth", "GFPGANv1.4.pth"],
    "output": "windah_kartu_390_hd.png",
    "script": "upscale_kartu_390.py",
    "source": "face_kartu_cutout.png",
    "venv_python": "/home/hatch/workspace/motion-klip/upscaler-venv/bin/python"
  }
}
```

Validasi contoh ini: semua angka di atas cocok dengan §1/§2 (builder + ukur PIL + md5).
Satu-satunya nilai yang BUKAN dari builder langsung: `gameplay.asset_md5` (diukur 5 Des 2026),
`card.max_w_measured` / `font_size_final` / `label_strip.font_size_final` (diukur PIL
5 Des 2026), `facecam.shift` (dihitung builder tiap run — nilai +54 adalah hasil
perhitungannya untuk combo ini, dicatat sebagai pin+assert).

---

# §4. ATURAN 1–48: YANG BISA DIUKUR OTOMATIS DARI PNG vs YANG HANYA MATA MANUSIA

Sumber aturan: `~/workspace/motion-klip/ATURAN_THUMBNAIL.md` (standar v22 + aturan 40–48).
"Terukur" = ada prosedur piksel deterministik + ambang angka dari aturan/BUILD/AUDIT.
" Mata" = butuh penilaian visual/semantik. Ambang di bawah ini FAKTA dari aturan atau
BUILD/AUDIT v4; bila ambang TIDAK ada di sumber, ditulis BELUM DIKETAHUI (jangan karang).

## §4.1 Terukur otomatis (22 aturan)

| # | Aturan | Cara ukur dari PNG | Ambang |
|---|---|---|---|
| 1 | 3 format, 9:16 dulu jadi patokan | cek file ada + dimensi: 1080×1920 / 1280×720 / 1080×1440 | dimensi eksak |
| 2 | HD = upscale Real-ESRGAN+GFPGAN | TIDAK dari PNG hasil — cek md5 aset HD vs `thumbnail.json` + jejak upscale (5a pinned) | md5 cocok |
| 3 | Facecam B&W + cahaya GTA VI | F2: R−G rata-rata zona rambut kiri vs kanan (masker wajah) — lihat #25–26 | kiri +18 / kanan −14 (TARGET; v4: 0,0 / −15,7 — lolos audit sebagai minor) |
| 5 | Teks kartu = judul final; font Anton | OCR/segmentasi teks kartu + cek font dari metrik glyph (lebar baris) — lihat §5.2 | teks cocok judul; lebar baris 1 = 429,6 ± toleransi; baris 2 = 528,6 |
| 6 | Emas HANYA "GTA VI" di label bawah | segmentasi warna emas (243,200,104 ± toleransi) di strip: piksel emas hanya di label ke-5 | 0 px emas di luar label GTA VI |
| 7 | Kepala 32–34% lebar kanvas | lebar alpha facecam di baris mata (y179 HD) × SCALE / 1080 | ≥30% lantai; target 32–34%. v4: 30,5% (LOLOS lantai, GAGAL target — catat, jangan gagalkan diam-diam) |
| 8 | Mata terpusat x540 (9:16/3:4) | deteksi pupil 2 metode (komponen terhubung + argmin, aturan 32) → tengah mata | jangkar (540,320); v4 terukur (599,322)/(596,321) — +52–59 px (warisan SHIFT; laporkan, bukan ambang gagal) |
| 9 | FACE_CX/FACE_CY dari cutout HD; FACE_T = target di kanvas | cek konsistensi: LEFT+717,6 = 594; TOP+389,1 = 320 | cocok ±1 px |
| 11 | Kartu putih + HL biru muda | sampling piksel: kartu putih (255,255,255) di sudut kartu; HL rect = (208,231,243) di [257,774,822,958] | putih ≥250; HL = (208,231,243) ±3 |
| 12 | Aksen pink = kata kunci; tanda baca hitam | hitung piksel pink (220,46,124 ± toleransi) per baris teks; cek segmen "TCG" pink, " GTA 6?!" hitam | TCG 2.668 px (audit: 2.636–2.675); baris 2 = 0 px pink |
| 13 | Logo GTA VI + label "GTA VI" terpusat ke kartu | pusat logo lingkaran (465+75, 976+75) = (540, 1051) vs pusat kartu (540, 990) — INFERENSI: yang dipusatkan = sumbu-x (x540) | cx logo = 540 ±2; cx teks "GTA VI" row = 540 ±2 |
| 14 | Urutan label + emas TERAKHIR, cx 950 | OCR/segmentasi 5 label di strip + centroid emas | urutan MOTION/KLIP/WINDAH/BASUDARA/GTA VI; emas cx 949,4–949,6 (target 950, toleransi ±2) |
| 15 | Badge 68 px, WM_AT (46,58) | deteksi badge (template/alpha) di pojok kiri atas | posisi (46,58) ±2; ukuran 68×68 |
| 17 | Kertas tekstur kusut asli, brightness 1,03 / contrast 0,95 | bandingkan tekstur kertas hasil vs tekstur sumber (korelasi / SSIM zona kertas) — TIDAK bisa dari PNG saja tanpa referensi tekstur | korelasi tinggi (ambang BELUM DIKETAHUI — tetapkan di harness) |
| 18 | Kertas = siluet + border 18 px (MaxFilter 37) | ukur jarak tepi kertas vs tepi badan di 4 kolom (x300/400/540/700) | nominal 18; TERUKUR v4: 16 px (15–16 di 3:4) — ambang lolos 15–20 px (preseden Logo Love v5) |
| 19 | Tepi sobek rapi, amplitudo 3–5 px | ukur profil tepi kertas bawah: deviasi dari parabola arc; hitung pembalikan arah per 100 baris | deviasi ≤5 px; metrik spike >15 px TERBUKTI tidak cukup (pelajaran Bigfoot v5→v6) |
| 20 | Shadow offset (6,10), blur 14, opacity 35% | sampling alpha gelap di kanan-bawah kertas (di luar kertas, di atas background) | bayangan terdeteksi di offset (6,10) ±2; intensitas ≈35% |
| 21 | Arc bawah: base = dagu+20; kertas berhenti di dada; border putih | ukur tepi bawah badan vs kertas di 4 kolom; fit parabola arc (std residu) | border 15–20 px; fit arc std residu ≤2 px (v4: 1,63 px) |
| 22 | Kertas berhenti ≥24 px di atas kartu | gap = y_kartu − y_kertas_terendah | 9:16 ≥24 (v4: 35–49); 3:4: 25–40 (v4) — aturan 22 membolehkan 7–9 px di 3:4, tapi v4 nyata 25–40 |
| 25 | B&W kontras 1,15 + soft knee; F1 = 0% | hitung piksel (255,255,255) di kotak wajah (x520–680, y180–420 dan x560–660, y200–300) | **0 px** (FAKTA audit v4 + v4_3x4) |
| 26 | Cahaya 0,35; tint rambut kiri +18 / kanan −14 | R−G rata-rata zona rambut kiri vs kanan | target +18/−14; v4: 0,0/−15,7 (kiri GAGAL target — minor, audit LOLOS) |
| 27 | Cutout opaque penuh di wajah/bahu | alpha facecam (rekonstruksi dari PNG? TIDAK langsung) — ukur TIDAK bocornya background: sampling warna kulit vs warna sunset di zona wajah | BELUM DIKETAHUI ambang pastinya — butuh masker referensi; dari PNG final hanya bisa cek tidak ada sunset menembus wajah (visual + sampling) |
| 28 | Gameplay kontras +20% + UnsharpMask(2,20,2); subjek utuh | bandingkan statistik gameplay hasil vs frame sumber (kontras/ketajaman); cek subjek tidak tertutup kartu (piksel kuning jersey di luar kartu) | jersey kuning terlihat: 3.590 px di y1211–1440 (3:4); 9:16: jendela y1220–1560 (angka BELUM DIKETAHUI — ukur di harness) |
| 30 | Grid 3×3 di background, garis putih a90 w2 | sampling garis di luar facecam/kartu: nilai piksel = background + 90/255×(255−background) | cocok rumus alpha ±3 (v4 terukur: 139 di atas 76; 135 di atas 70) |
| 32 | Pupil 2 metode, selisih ≤5 px | jalankan CC + argmin, bandingkan | selisih ≤5 px (v4: ±3–4 px; 9:16 CC vs v3 ±3–7 px karena beda metode — laporkan keduanya) |
| 33 | Audit checklist v22 | gabungan #7, #22, #25, #26, #24, #17, #28, #5-spasi | lihat baris masing-masing |
| 34 | Kertas di 4 titik (kepala/wajah/bahu/dada) | ukur lebar kertas di y150/250/350/422/500/550 vs lebar badan | mengikuti lebar badan + margin kecil (angka BELUM DIKETAHUI per titik — pakai tabel grid aturan 44 sebagai referensi) |
| 41 | Tanpa subtitle di thumbnail | OCR zona gameplay (di luar kartu/strip) | 0 kata subtitle terdeteksi |
| 44 | Metode grid: % keluar batas x360/x720 di 6 tinggi | ukur tepi kertas (alpha>128) di y150/250/350/422/500/550; hitung (360−lk)/360 dan (rk−720)/360 | level wajah (y350/422) imbang ±2,5 pp (v4: −2,5/+1,9); level lain laporkan apa adanya |
| 47 | Torn cut + border putih 16–18 px, BUKAN fade | profil minRGB vertikal di 4 kolom: lompat kemeja→putih 251 dalam ~5 px | transisi ≤~5 px; border 15–20 px; fade 40 px = GAGAL |

## §4.2 Hanya bisa dicek mata manusia (26 aturan)

| # | Aturan | Kenapa tidak otomatis |
|---|---|---|
| 4 | Kertas scrapbook; rambut tidak terpotong; dagu utuh; dagu di atas kartu | "Rambut utuh / dagu utuh" butuh segmentasi semantik rambut/dagu vs tepi kanvas — tidak ada ambang piksel kanonik; mata manusia yang menilai |
| 10 | Kalau menengahkan mendorong rambut keluar kanvas, kecilkan SCALE + laporkan | Keputusan trade-off visual (rambut vs ukuran kepala) |
| 16 | WM_AT otoritatif, BUKAN K turunan | Aturan proses, bukan properti piksel |
| 23 | Metode lama DIBATALKAN (blob, TAPER, dsb.) | Aturan proses/negatif — dari PNG hanya bisa dilihat gejalanya, bukan metodenya |
| 24 | TIDAK ADA CLIP_X; bahu utuh, tidak terpotong vertikal | "Bahu kelihatan utuh" = penilaian bentuk; tepi potong vertikal bisa dideteksi sebagian (garis lurus vertikal di alpha bahu) tapi ambangnya BELUM DIKETAHUI |
| 29 | Watermark "@kacaunk" samar bawaan sumber — laporkan, jangan klaim hilang | Butuh membedakan watermark sumber vs artefak; penilaian visual |
| 31 | Ukur mata dari PUPIL/iris, bukan landmark geometri | Aturan metode pengukuran, bukan properti PNG |
| 35 | Swap Short HARUS pakai file 9:16 | Aturan proses (upload/swap) |
| 36 | Verifikasi live: maxres lag ~2 mnt, grid ~10+ mnt | Aturan proses (waktu tunggu) |
| 37 | Mode otonom: audit Mandor = gerbang; langsung swap bila lolos | Aturan proses |
| 38 | Perbaikan: rebuild DI BUILDER → audit → swap; post-processing flatten DILARANG | Aturan proses |
| 39 | Perbaiki AKAR masalah di builder, jangan tambal | Aturan proses |
| 40 | Facecam DILARANG kepotong (rambut/dagu/bahu utuh + margin) | Sama seperti #4 — penilaian visual bentuk; sebagian bisa dibantu (cek alpha menyentuh tepi kanvas) tapi "utuh" tetap mata |
| 42 | Facecam HARUS dari VOD asli, bukan klip publish | Provenance — tidak terlihat dari piksel (cek md5 aset vs sumber, bukan dari PNG) |
| 43 | Bahu juga acuan tengah (tengah bahu, kemiringan garis bahu, margin tepi kanan kertas y400–500) | Kemiringan garis bahu + "tengah bahu" butuh estimasi pose; sebagian terukur via grid (#44) tapi penilaian akhirnya mata |
| 45 | Samakan dengan GESER, bukan dipotong | Aturan proses (cara memperbaiki) |
| 46 | 9:16 = 3:4; 16:9 menyusul | Aturan cakupan |
| 48 | Layout 16:9 (facecam (213,360), kartu (640,360), dst.) | TIDAK relevan untuk Kartu v4 (tidak ada 16:9 v4); berlaku bila 16:9 dibangun nanti |
| 8 (sebagian) | "Kepala-sampai-bahu, bukan crop wajah ketat" | Penilaian framing |
| 28 (sebagian) | "Subjek gameplay HARUS terlihat utuh" | "Utuh" = penilaian semantik objek |
| 17 (sebagian) | "Kertas HARUS kelihatan berlipat/kusut seperti gambar itu" | Penilaian tekstur visual |
| 19 (sebagian) | "Tepi RAPI (low-pass, bukan gerigi acak)" | Sebagian terukur (deviasi), sebagian penilaian visual kerapian |
| 33 (sebagian) | "Teks 'WINDAH BASUDARA' spasi tunggal" | Butuh OCR + penilaian spasi (sebagian otomatis via OCR bila andal) |
| 3 (sebagian) | "Cahaya GTA VI (pink kiri, cyan kanan)" terlihat natural | Warna kulit natural di kedua sisi = penilaian visual |
| 27 (sebagian) | "Verifikasi warna kulit natural di kedua sisi" | Penilaian visual |

## §4.3 Catatan ukur

- **Definisi pink/emas harus dikunci di harness** sebelum gate dipakai: audit v4
  memakai 2 definisi pink (ketat/longgar) dan hasilnya 2.636–2.675 px untuk TCG yang
  sama. Tanpa definisi tunggal, gate "TCG = 2.668 px" tidak dapat diputuskan.
  Rekomendasi: definisi ketat = piksel dengan R>180, G<100, B 80–160 (atau jarak
  Euclidean ke (220,46,124) ≤ 40) — TETAPKAN + uji terhadap angka audit sebelum mengunci.
- **Semua ambang "v4 terukur" di §4.1 adalah GOLDEN untuk parity, bukan ambang lolos
  universal.** Contoh: kepala 30,5% GAGAL target 32–34% tapi LOLOS audit (lantai 30%).
  Gate Tahap 3 (§5) mengukur KESESUAIAN DENGAN v4, bukan dengan target ideal —
  jangan gagalkan rebuild yang mereproduksi cacat v4 dengan setia.

---

# §5. GO GATE + RISIKO

## §5.1 GO gate Tahap 3 (ditetapkan — JANGAN dilonggarkan)

| Gate | Ambang | Cara ukur |
|---|---|---|
| Rebuild 9:16 vs PNG v4 Python | **SSIM ≥ 0,98 DAN PSNR ≥ 35 dB** | bandingkan piksel-per-piksel vs `thumbnail_9x16_v4.png` (md5 `2e7ad1e5…`); hitung global + per zona (§5.1.1) |
| Rebuild 3:4 vs PNG v4 Python | **SSIM ≥ 0,98 DAN PSNR ≥ 35 dB** | sama, vs `thumbnail_3x4_v4.png` (md5 `d4d30bdb…`) |
| Aturan terukur lolos | semua baris §4.1 yang punya ambang, diukur dari PNG HASIL RUST (bukan dari PNG Python) | harness ukur §4.1; golden = kolom "v4 terukur" §1.0.7/§4.1 |
| Determinisme | 2 run Rust → piksel identik (PSNR inf / md5 PNG sama) | rerun |

### §5.1.1 Klarifikasi penting soal metrik (FAKTA — jangan salah baca gate)

- **PSNR ≥ 35 dB itu LONGGAR** dibanding gate modul Tahap 1/2 (≥ 60 dB). PSNR 35 dB ≈
  mean squared error ~20,6 per kanal — setara selisih rata-rata ~4,5 level per piksel.
  SSIM ≥ 0,98 adalah gate yang MENGIKAT (struktur/tekstur kertas + teks).
- **Ukur JUGA per zona** (jangan hanya global — global bisa lolos sementara satu zona
  hancur): (a) facecam/kertas y0–730; (b) kartu y751–1220; (c) teks kartu (bbox baris
  1–2); (d) label strip; (e) gameplay bawah; (f) bar bawah. Tetapkan ambang per zona
  di harness SEBELUM run pertama (rekomendasi: zona teks/strip SSIM ≥ 0,99 karena
  teks paling sensitif terhadap rasterizer — lihat §5.2).
- **Gate ini BUKAN md5.** PNG Rust TIDAK AKAN md5-identik dengan PNG Python meski
  pikselnya identik — encoder PNG berbeda (PIL vs crate `image`/png). 5a memakai
  md5 karena 5a menjalankan Python yang SAMA (by construction). Untuk native Rust,
  md5-identik adalah target yang SALAH; yang benar SSIM/PSNR piksel. Jangan klaim
  "gagal" hanya karena md5 beda, dan jangan klaim "identik" hanya karena SSIM tinggi.
- **SSIM/PSNR dihitung pada RGB final** (PNG hasil save, bukan buffer float internal),
  karena pembulatan u8 di akhir pipeline ikut memengaruhi angka.

## §5.2 Risiko #1 — Metrik teks: PIL/FreeType vs `ab_glyph` (RISIKO TERTINGGI)

Fakta yang sudah pasti:

- Builder memakai **PIL `ImageFont.truetype` + `ImageDraw.text`** — rasterizer-nya
  **FreeType** (dengan hinting), dan metriknya `textlength`/`textbbox` FreeType.
- Crate `image` TIDAK punya penulisan teks. Kandidat Rust: `ab_glyph` (tanpa hinting,
  metrik dan rasterisasi murni dari outline) atau `freetype-rs` (binding FreeType yang sama).
- `ab_glyph` vs PIL **dijamin berbeda** pada: (a) lebar advance per glyph (pembulatan
  sub-piksel berbeda — ab_glyph memakai advance fraction, PIL membulatkan ke integer
  per glyph? — BELUM DIUKUR, wajib diuji); (b) bentuk raster (hinting FreeType
  mengunci stem ke grid piksel; ab_glyph tidak); (c) `textbbox` (ascent/descent/offset
  — dipakai rumus `_ty`, lihat §1.1 Langkah 8).

Dampak konkret pada Kartu v4:

- **Auto-fit kartu AMAN dari flip:** max_w terukur 528,56 vs batas 664 — margin 135 px.
  Sekalipun metrik Rust meleset ±5 px, ukuran tetap 62. TIDAK perlu dikhawatirkan.
- **Auto-fit label BERISIKO FLIP:** pada ukuran 40 gap WINDAH→BASUDARA ≈ −2 px;
  pada 38 ≈ +9 px (di bawah ambang ≥10); baru pada 36 gap +18,6 px. Margin flip
  hanya **~1 px**. Bila metrik Rust mengukur teks ~1 px LEBIH SEMPIT per label,
  loop berhenti di **38, bukan 36** → seluruh strip salah ukuran → SSIM zona strip
  jatuh + gate label gagal. Ini BUKAN teori — angkanya ada di §1.1 Langkah 10.
- **Posisi glyph:** `_ty` memakai `tb[1]` (20 px untuk Anton 62). Bila `textbbox`
  Rust berbeda 1 px, seluruh baris teks bergeser 1 px vertikal → PSNR zona teks
  turun tajam (teks kontras tinggi, 1 px geser = banyak piksel berubah total).
- **Mitigasi yang direkomendasikan (urut):**
  1. **Pakai `freetype-rs`** (FreeType yang sama dengan PIL) untuk teks, bukan
     `ab_glyph` — kemungkinan besar menghilangkan hampir semua selisih metrik+raster.
     Verifikasi dengan harness: `textlength`/`textbbox` Rust vs PIL untuk ketiga font
     pada semua string Kartu v4 (harus cocok ±0,5 px; raster glyph cocok ≥99% piksel).
  2. **Pin ukuran final sebagai field** (`card.font_size_final` 62,
     `label_strip.font_size_final` 36 — sudah di §3.2) + assert hasil auto-fit Rust
     sama dengan pin. Bila auto-fit Rust memberi 38 → FAIL LOUD, jangan diam-diam
     pakai 38.
  3. **Uji teks dulu, sebelum compositing penuh:** parity glyph Anton 62 "TCG" dan
     Noto Bold 36 "BASUDARA" sebagai unit test (render 1 kata → bandingkan piksel
     vs PIL). Bila gagal, JANGAN lanjut ke compositing — selesaikan teks dulu.
  4. Bila `freetype-rs` tidak bisa dipakai (alasan apa pun), fallback = rasterisasi
     teks via FreeType C API langsung atau pin bitmap glyph dari PIL sebagai fixture
     (hanya untuk string yang sudah diketahui — merusak sifat generik `thumbnail.json`).

## §5.3 Risiko #2 — Font Kanit Black (inventaris + penilaian)

**FAKTA — Kanit Black TIDAK dipakai builder v4.** Builder hanya memakai Anton (kartu),
NotoSans-Bold (label), NotoSans-Regular (baris "GTA VI"). Kanit tidak muncul di builder,
tidak muncul di `thumbnail.json` 5a, dan tidak muncul di ATURAN_THUMBNAIL.md.

Inventaris Kanit Black di disk (dicek 5 Des 2026):

| File | Ukuran | md5 | Keterangan |
|---|---|---|---|
| `~/workspace/motion-klip/mancing-01/remotion/public/fonts/Kanit-Black.ttf` | **176.856 B** | `4051e01b837f411a24392ae5b702c93a` | salinan kanonik Remotion; md5 SAMA di `mobil-dewa/remotion/public/fonts/Kanit-Black.ttf` dan `rudal-01/remotion/public/fonts/Kanit-Black.ttf` |
| `~/.fonts/Kanit-BlackItalic.ttf` | **185.464 B** | `b690039679265832c1681d0546072fda` | ITALIC, bukan Black tegak; md5 sama di `mancing-01/out/thumb_work/v64work/Kanit-BlackItalic.ttf` |
| `~/.fonts/Kanit-Black.ttf` | — | — | **TIDAK ADA** (hanya BlackItalic di `~/.fonts`) |
| `/usr/share/fonts/` | — | — | TIDAK ADA Kanit (hanya dejavu, liberation, libreoffice, lyx, noto) |
| `fc-list \| grep -i kanit` | — | — | hanya `Kanit,Kanit Black:style=Black Italic` (BlackItalic) |

Penilaian: **jangan pakai Kanit Black di Tahap 3.** Alasannya: (a) bukan bagian dari
v4 — memakainya mengubah tampilan; (b) satu-satunya salinan Black tegak hidup di
folder `remotion/public/fonts` (aset caption Remotion, bukan aset thumbnail) —
dependensi lintas-proyek yang rapuh; (c) `~/.fonts` tidak punya Black tegak, jadi
mesin tanpa folder Remotion akan gagal resolve font. Bila suatu klip di masa depan
memang butuh Kanit (mis. kartu memakai font caption), pin file 176.856 B
(md5 `4051e01b…`) sebagai aset `thumbnail.json` + salin ke workdir klip — jangan
mengandalkan `~/.fonts` atau fontconfig.

## §5.4 Risiko #3 — Operasi piksel PIL yang TIDAK ADA padanannya di crate `image`

| Operasi PIL | Dipakai di | Status di Rust (FAKTA — `Cargo.toml`/`Cargo.lock` fase5c-thumbnail, 5 Des 2026) | Tindakan |
|---|---|---|---|
| `Image.LANCZOS` resize | §1.0.1, §1.0.5, cover_crop, logo, watermark | crate `image` Lanczos3 ≠ PIL (Tahap 1: GAGAL parity). Port `src/pil_resize.rs` ADA (0 px beda) | WAJIB pakai `pil_resize` untuk SEMUA resize; JANGAN `image::imageops::resize`. Catatan: `pil_resize` saat ini untuk u8 2-pass — verifikasi untuk RGBA + ukuran besar (1884×1060, 1546×1060) |
| `GaussianBlur(r)` r=1/2/2,5/14/18 | alpha, kertas, shadow, noise | BELUM ADA port; `image::imageops::blur` = gaussian sejati ≠ aproksimasi 3-pass box-blur Pillow | Port algoritma Pillow (`GaussianBlur.c`) atau buktikan selisih < ambang per radius. Uji parity per radius SEBELUM compositing |
| `MaxFilter(37)` | kertas (§1.0.5) | TIDAK ADA di crate `image` | Implementasi morfologi max (separable/van Herk). Uji parity + kinerja (1172×938) |
| `UnsharpMask(2,20,2)` | gameplay (§1.1.1) | `image::imageops::unsharpen` ada tapi parameterisasi berbeda | Verifikasi parity piksel vs PIL; bila beda, port rumus PIL |
| `ImageEnhance.Brightness/Contrast` | sunset/gameplay/kertas | TIDAK ADA padanan | Port rumus + LUT u8 PIL (termasuk mean histogram untuk Contrast) |
| `ImageDraw.line` width=2 | grid, divider | TIDAK ADA padanan langsung; `imageproc` TIDAK ada di deps | Implementasi garis lebar-2 sendiri; golden: horizontal menempati `[coord−1, coord]` (terukur §1.1.2) |
| `ImageDraw.rounded_rectangle` r=28/10/12 | kartu, bayangan kartu, logo Rockstar, mini thumb | TIDAK ADA padanan | Implementasi sendiri (sudut radius + antialiasing PIL — BELUM DIUKUR perilaku tepi PIL; uji parity) |
| `ImageDraw.ellipse` + `arc` | logo ring, shutter, flip icon | TIDAK ADA padanan | Implementasi sendiri; perhatikan PIL menggambar arc/ellipse dengan inklusivitas tepi tertentu — uji parity |
| `ImageDraw.text` + `textlength`/`textbbox` | semua teks | TIDAK ADA (lihat §5.2) | `freetype-rs` direkomendasikan |
| `alpha_composite` | SEMUA layer | `image::imageops::overlay` memakai matematika berbeda (straight-alpha u8, bukan premultiplied float PIL) | Implementasi composite ala PIL + uji parity per layer (terutama grid a90 di atas gameplay: golden 139 di atas 76) |
| `ImageOps.grayscale` | B&W facecam | rumus luma PIL = ITU-R 601-2: `L = R×299/1000 + G×587/1000 + B×114/1000` (pembulatan integer PIL) | Replikasi rumus + pembulatan PIL, jangan pakai rumus lain |
| `ImageOps.expand` | pad combo | trivial | — |
| `cover_crop` | sunset/gameplay/mini thumb | logika di `lucia_v2_facecam` (aritmetika integer) — port langsung | Perhatian: Python `round()` = round-half-even; Rust `f64::round` = half-away. Sudah ada `round_half_even` di `src/upscale.rs` — PAKAI ITU. `int()` Python = truncasi ke nol |
| `numpy.random.default_rng(7/11)` | torn curve + noise kertas | TIDAK ADA padanan | Port SeedSequence+PCG64 numpy ATAU pin fixture (§1.0.4) |
| `np.convolve` (kernel Gaussian σ10) | torn curve | trivial (konvolusi 1D) | Perhatian: `np.pad(mode='edge')` di ujung + normalisasi kernel — replikasi eksak |
| `_shift_rows` | tepi sobek kertas | logika sudah ada di Python (loop per baris, isi 0) — port langsung | — |
| `smootherstep` | cross-fade | rumus polinomial — port langsung | — |

## §5.5 Risiko #4 — Urutan operasi + pembulatan

- **Truncasi vs round:** builder memakai cast u8 numpy (`astype(np.uint8)` = truncasi)
  di B&W, neon, paper, dan `round()` numpy (half-even) di postprocess upscale Tahap 2.
  Di compositing v4, SEMUA cast array→u8 adalah truncasi. Jangan pakai `round()` di
  tempat builder memakai truncasi — selisih ±1 level di jutaan piksel menggerogoti
  PSNR (lantai PSNR Tahap 1/2: selisih ±1 level pada ≤1,6% piksel masih lolos
  gate 60 dB; di gate 35 dB longgar, tapi jangan boros anggaran error).
- **Urutan float:** `lit = 255 − (255−rgb)×(255−0,35×neon)/255` dihitung float32 di
  numpy. Rust f32 vs f64 bisa memberi selisih ±1 level di batas — uji parity
  per tahap (dump intermediate PNG per langkah vs Python, seperti pola Tahap 1/2).
- **Komposisi berlapis:** 11+ `alpha_composite` berurutan (sunset→gameplay→grid→
  shadow→combo→watermark→bayangan kartu→kartu→HL→teks→logo→ring→divider→row→
  strip→label→bar→mini thumb→shutter→flip). Error ±1 level per composite
  terakumulasi. Strategi: parity per TAHAP (bandingkan intermediate setelah tiap
  langkah vs Python), bukan hanya final — pola yang TERBUKTI di Tahap 1/2.

## §5.6 Risiko #5 — Determinisme + lingkungan

- **RNG numpy adalah SATU-SATUNYA sumber non-determinisme di compositing** (seed 7 dan
  11, keduanya fixed). Selain itu pipeline deterministik. Bila RNG di-port benar,
  2 run Rust harus byte-identik.
- **Tidak ada dependensi waktu / thread / GPU** di builder v4 (semua single-thread
  numpy/PIL). Paralelisasi Rust (rayon/dll.) BOLEH, asal tiap operasi tetap
  deterministik (hati-hati pada reduksi float paralel — urutan penjumlahan berubah
  → hasil berubah; pakai chunk deterministik atau tetap sekuensial di operasi float).
- **Toolchain:** `ort` 1.16.3 yanked (vendored, lihat LAPORAN_FASE5C_TAHAP1 §4.3) —
  TIDAK relevan untuk compositing (tidak ada ONNX di Tahap 3), tapi `cargo build`
  tetap butuh vendor itu ada. Cek toolchain (nasm/yasm/clang/libx264) di awal sesi —
  sudah 3× hilang (LAPORAN_FASE5A §9.5).
- **Dependensi baru yang mungkin diperlukan:** `freetype-rs` (teks), `rand_pcg` ATAU
  port PCG64 manual (RNG), `imageproc` (opsional — garis/ellipse; atau implementasi
  sendiri). Keputusan dependensi = wewenang koordinator Tahap 3, bukan spec ini.

## §5.7 Yang TIDAK menjadi risiko (fakta penenang)

- **Upscale/GFPGAN non-determinisme TIDAK memengaruhi Tahap 3** — aset HD di-pin
  (mode `pinned`, §3.2). Jangan re-run upscale di Tahap 3.
- **Cutout u2net + upscale Real-ESRGAN sudah GO** (Tahap 1: IoU 1,000000;
  Tahap 2: PSNR 92,23 dB Rust-vs-torch). Tahap 3 hanya memakai HASILNYA (A1),
  bukan mengulang modulnya.
- **PIL resize sudah terpecahkan** (`pil_resize.rs`, 0 px beda) — tinggal pakai ulang.
- **Referensi GO lengkap di lokal** (Kartu v4 9:16+3:4) — tidak perlu unduh Drive
  (berbeda dengan Bayi Alien v22 yang tidak ada di disk).

---

# §6. PERBEDAAN 9:16 vs 3:4 YANG HARUS DITANGANI TERPISAH

Aturan 46: "9:16 = 3:4 — kriteria + cara ukur identik, posisi/scale menyesuaikan
tinggi kanvas". Itu BENAR untuk kriteria, tapi SALAH bila dibaca "3:4 = crop/resize
9:16". Perbedaan berikut HARUS diimplementasikan sebagai cabang layout terpisah
(bukan sekadar resize kanvas 1920→1440):

| # | Aspek | 9:16 (1080×1920) | 3:4 (1080×1440) | Catatan implementasi |
|---|---|---|---|---|
| 1 | Tinggi kanvas | 1920 | 1440 (480 px lebih pendek) | `H` adalah parameter format, bukan konstanta |
| 2 | Cross-fade sunset↔gameplay | y860–1060 (lebar 200 px); sunset cover 1080×1060; gameplay paste y860 | y660–780 (lebar 120 px); sunset cover 1080×780; gameplay paste y660 | `SEAM=720` hanya ada di 3:4; rumus fade `(y−660)/120` vs `(y−860)/200`. JANGAN pakai rumus 9:16 untuk 3:4 |
| 3 | Grid horizontal | y640, y1280 | y480, y960 | vertikal SAMA (x360, x720) |
| 4 | Kartu y0 | 760 (bawah 1220) | **751** (bawah 1211) | BUKAN 760 − 9 (bukan selisih kanvas); 751 dipilih supaya gap kertas→kartu 24 px dari kertas terendah ~727. Override eksplisit |
| 5 | Strip label | y1560–1660; teks y1585 (literal) | **y1229–1304**; teks y1248 (`STRIP_Y0+19`) | Strip 3:4 BUKAN di y1170 (referensi Cilukba/Lucia) — 727+24+460=1211 > 1170, kartu tidak muat. Jeda 18 px dari kartu bawah. Rumus posisi teks BERBEDA gaya (literal vs +19) — pertahankan apa adanya |
| 6 | Bar bawah | gradien y1690–1920; mini thumb (60,1760); shutter cy 1810; flip cy 1803 | gradien **y1326–1440**; mini thumb (60,1330); shutter cy **1380**; flip cy **1375** | Semua y absolut berbeda; JANGAN hitung dari bawah kanvas dengan offset 9:16 (cek: 1920−1690=230 vs 1440−1326=114 — TIDAK sama) |
| 7 | Posisi logo/divider/row di kartu | logo (465,976); divider y1142; row y1156/1162 | logo (465,967); divider y1133; row y1147/1153 | Mengikuti `CARD_Y0` (751 vs 760) — selisih 9 px KONSISTEN di semua elemen kartu (turunan dari y0, bukan konstanta terpisah). Implementasi: hitung dari `card.y0`, jangan hardcode per format |
| 8 | Highlight + teks kartu | hl [257,774,822,958]; baris y774/856 | hl [257,765,822,949]; baris y765/847 | Sama — turunan dari `card.y0` (−9 px). Lebar/ukuran font IDENTIK |
| 9 | Jendela gameplay terlihat | y1220–1560 penuh (jersey "PANIC 54" terlihat penuh) + y1560–1920 (strip/bar) | jersey HANYA 3.590 px di y1211–1440; sisi kartu 0 px kuning | Crop gameplay SAMA (1080×1060, x_bias 0,7) — framing identik, jendela kanvas yang memotong. JANGAN ganti crop jadi 1080×780 (referensi Cilukba) — itu akan menyembunyikan jersey sepenuhnya (BUILD_v4_3x4 §"Penyesuaian vs referensi") |
| 10 | Gap kertas→kartu | 35–49 px | 25–40 px | Keduanya ≥24 px (aturan 22); 3:4 TIDAK ketat 7–9 px seperti perkiraan awal — FAKTA terukur |
| 11 | Facecam combo | IDENTIK (SCALE 1,95, LEFT −124, TOP −69, ARC_BASE 710, SHIFT +54) | IDENTIK | Satu-satunya yang BENAR-BENAR sama persis. Bangun combo SEKALI, pakai untuk kedua format (builder melakukannya — dua builder terpisah tapi fungsi + konstanta disalin identik). BUKTI: masker kertas y0–700 beda 326 px dari 66.668 (0,5% — latar sunset menembus tepi sobek semi-transparan, bukan beda geometri); tabel grid IDENTIK di 6 tinggi |
| 12 | Border bawah | 16 px (4 kolom) | 15–16 px (x300: 15 px = artefak ambang, bukan beda geometri) | Sama — jangan "perbaiki" 15 px jadi 16 px di Rust; reproduksi apa adanya |
| 13 | Mata terukur | (599, 322) | (595,9; 321,0) | Beda ±3–4 px = beda metode/ambang ukur, bukan beda geometri (paste & SCALE sama) |
| 14 | Emas cx | 949,4–949,6 | 949,3–949,5 | Sama dalam toleransi ukur |

**Aturan implementasi yang mengikuti dari tabel ini:**
- Parameterisasi format = SATU struct dengan field: `H`, `crossfade{y0,y1}`,
  `grid_horizontals`, `card_y0`, `strip{y0,y1}`, `strip_text_y`, `bar_y0`,
  `mini_thumb_at`, `shutter_cy`, `flip_c`, `sunset_h` — SEMUA dari §3.3.
  Facecam + kartu-dalam (teks/logo/divider/row) + label + watermark + grid vertikal
  = kode BERSAMA (parameter `card_y0` saja yang menggeser isi kartu).
- **JANGAN** implementasikan 3:4 sebagai "render 9:16 lalu crop tengah 1440 px" —
  hasilnya SALAH di: cross-fade (y660–780 vs y860–1060), strip (y1229 vs y1560),
  bar (y1326 vs y1690), kartu (y751 vs y760). Crop 9:16→3:4 akan memotong strip+bar
  dan memindahkan kartu ke posisi yang salah.
- **JANGAN** implementasikan 3:4 sebagai "resize 9:16" — skala vertikal 1440/1920 =
  0,75 akan mengecilkan kepala jadi 22,9% (gagal aturan 7) dan mengubah semua
  ketebalan garis.

---

# LAMPIRAN A. DAFTAR BELUM DIKETAHUI (yang sudah dicari, tidak ketemu)

| # | Yang dicari | Lokasi yang sudah dicari | Status |
|---|---|---|---|
| A1 | Skrip trim HD 560×520 → trim440 | seluruh `kartu-rahasia/out/thumb_work/` + LAPORAN_FASE5A §5 | TIDAK ADA skrip. Geometri TERBUKTI dari piksel (§2.3): potong 80 baris bawah. Skripnya tetap tidak ada — jangan klaim menemukannya |
| A2 | Builder v4 16:9 | `kartu-rahasia/out/` (hanya v1/v2 16:9) + LAPORAN_FASE5A §9.7 | TIDAK ADA — 16:9 v4 tidak pernah dibuat |
| A3 | `FACE_T` di builder mana pun | kedua builder v4 + `lucia_v2_facecam.py` + LAPORAN_FASE5A (0/451 builder) | TIDAK ADA — jangan pakai |
| A4 | Ambang definisi pink/emas tunggal untuk gate otomatis | ATURAN_THUMBNAIL.md + AUDIT_MANDOR_v4.md (audit memakai 2 definisi) | BELUM DIKETAHUI — tetapkan di harness (§4.3) |
| A5 | Ambang korelasi tekstur kertas (aturan 17) | ATURAN_THUMBNAIL.md + BUILD/AUDIT v4 | BELUM DIKETAHUI — tetapkan di harness |
| A6 | Ambang lebar kertas per titik (aturan 34) | ATURAN_THUMBNAIL.md + BUILD/AUDIT v4 | BELUM DIKETAHUI per titik — pakai tabel grid aturan 44 sebagai referensi |
| A7 | Ambang "bahu utuh" / garis potong vertikal (aturan 24) | ATURAN_THUMBNAIL.md + BUILD/AUDIT v4 | BELUM DIKETAHUI — mata manusia |
| A8 | Perilaku tepi `rounded_rectangle`/`ellipse`/`arc` PIL (inklusivitas piksel tepi + antialiasing) | kode builder (hanya parameter) | BELUM DIUKUR — uji parity di harness |
| A9 | Selisih metrik `textlength`/`textbbox` ab_glyph vs PIL | belum ada eksperimen di workdir ini | BELUM DIUKUR — uji dulu (§5.2 mitigasi 1–3) |
| A10 | Kesesuaian stream PCG64 Rust (`rand_pcg`) vs `numpy.random.default_rng` | belum ada eksperimen di workdir ini | BELUM DIUKUR — uji parity stream (§1.0.4) |
| A11 | Angka kuning jersey 9:16 (jendela y1220–1560) | BUILD_v4.md (hanya menyebut "terlihat penuh") | BELUM DIUKUR — ukur di harness |
| A12 | Font Kanit Black tegak di `~/.fonts` atau `/usr/share/fonts` | `find` + `fc-list` 5 Des 2026 | TIDAK ADA — hanya BlackItalic (§5.3) |

# LAMPIRAN B. Modul Rust yang sudah ada (untuk dipakai Tahap 3)

Workdir `fase5c-thumbnail/` (FAKTA — LAPORAN_FASE5C_TAHAP1 §4.4 + TAHAP2 §4 + `src/`):

| Modul | Path | API publik (ringkas) | Relevansi Tahap 3 |
|---|---|---|---|
| Cutout u2net | `src/lib.rs` | `CutoutSession::new(model_path, threads)`, `mask(&DynamicImage) -> MaskResult`, `resize_320`, `normalize_320`, `postprocess_mask`, `resize_mask_back` | Input A1 (sudah jadi artifact; integrasi diputuskan di luar spec) |
| PIL resize | `src/pil_resize.rs` | port setia Pillow 13 `Resample.c` (koefisien double, fixed-point 22-bit) — 0 px beda vs PIL | **WAJIB dipakai semua resize (§5.4)** |
| Upscale Real-ESRGAN | `src/upscale.rs` | `UpscaleSession::new(...)`, `upscale(&RgbImage)`, `preprocess`, `postprocess` (round-half-even), `tile_grid`, `mod_pad`, `reflect_pad_right_bottom`, `paste_tile`, `round_half_even`, `crop_chw` | `round_half_even` dipakai ulang untuk `cover_crop` (§5.4); modul upscale sendiri TIDAK dipakai Tahap 3 (pinned) |
| CLI | `src/bin/cutout.rs`, `src/bin/upscale.rs` | `cutout`, `upscale` | pola CLI untuk `clip thumbnail` native nanti |
| Model ONNX | `models/RealESRGAN_x2plus.onnx` (SHA-256 `7be9134a…`) | — | tidak dipakai Tahap 3 |
| Deps | `Cargo.toml` | `ort` 1.16.3 (vendored, `vendor/ort-1.16.3/`), `ndarray =0.15.6`, `image =0.25.10` (default-features=false, png+jpeg) | **BELUM ADA:** crate teks (ab_glyph/freetype-rs), RNG (rand_pcg), imageproc — penambahan wewenang koordinator |

# LAMPIRAN C. Verifikasi yang dilakukan penulis spec (5 Des 2026, read-only)

1. Baca penuh: `build_thumbnails_v4_9x16.py`, `build_thumbnails_v4_3x4.py`,
   `lucia_v2_facecam.py` (219 baris), `BUILD_v4.md`, `BUILD_v4_3x4.md`,
   `ATURAN_THUMBNAIL.md` (97 baris, aturan 1–48), `LAPORAN_FASE5A.md` (281 baris),
   `LAPORAN_FASE5C_TAHAP1.md`, `LAPORAN_FASE5C_TAHAP2.md`.
2. md5 + dimensi terverifikasi ulang: PNG v4 9:16/3:4, A1/A2/A3, B1–B8, Anton, Noto,
   Kanit-Black (176.856 B) / Kanit-BlackItalic (185.464 B).
3. Ukur PIL (tanpa render thumbnail): font Anton 62 → max_w 528,56; baris 429,6/528,6;
   label Noto Bold → 36 (lebar/x0/gap); geometri kartu/logo/divider/row (§1.1–1.2);
   grid horizontal y1279–1280 / y959–960 (terukur dari PNG).
4. Buktikan trim: `trim440 == hd[0:440]` (mean|diff| 0,0).
5. TIDAK dilakukan: ubah kode, build/render, hubungi Boss, push GitHub, simpan Drive,
   upload YouTube — sesuai perintah tugas.

— Akhir spec —

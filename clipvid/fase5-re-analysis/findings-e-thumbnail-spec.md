# Temuan RE (e) — Pemetaan Hardcoded Thumbnail Builder → Syarat `thumbnail.json`

- **Tanggal:** 5 Des 2026
- **Tugas:** riset saja (RENCANA-FASE5-FULL-RUST.md §4 + §6 Fase 5a poin 2). Tidak ada kode diubah, tidak ada push GitHub, tidak ada kontak Boss.
- **Authorization gate (skill REA):** lolos — artefak adalah skrip Python milik proyek Boss sendiri (Motion Klip, ditulis Sye/Moni untuk Boss), bukan produk pihak ketiga. Analisis statis saja (baca kode + grep); tidak ada eksekusi builder, tidak ada tool RE biner yang dipakai (tidak relevan — artefaknya skrip, bukan biner).
- **Metode:** `find` + `grep` atas daftar 454 file `*thumb*.py`, lalu baca penuh 5 builder kanonik + 1 modul bersama + rantai import v18→v24 + 2 file JSON manifest. Semua nilai di bawah adalah FACT (dikutip dengan `file:baris`); klasifikasi KONSTAN/PER-KLIP/TURUNAN adalah INFERENCE dengan bukti perbandingan antar-builder.

## 0. Temuan paling penting (ringkasan)

1. **451 builder nyata** (454 file `*thumb*.py` − 3 file venv noise) di ~36 folder klip. Tidak ada satu builder generik pun — tiap klip punya salinan builder sendiri per format per versi.
2. **Dua keluarga builder:** (a) era pra-v22 (Kanit-BlackItalic teks 3D, contoh: Mancing v18–v22) dan (b) era standar v22 (kartu putih + Anton + kertas kusut + torn cut, contoh: Kartu v4, Mancing v87–v90, Logo Love v5, Juara v4 16:9). Hanya keluarga (b) yang relevan untuk `thumbnail.json`.
3. **Satu-satunya modul bersama yang nyata:** `lucia-puji-baju/out/thumb_work/v2work/lucia_v2_facecam.py` (219 baris) — di-import 78 builder. Sisanya adalah **copy-paste**: fungsi `build_facecam_cut_arc` (metode torn-cut Mancing v90) didefinisikan ulang di 59 builder; `measure_grid` di ≥11 builder; `_torn_curve_x`/`apply_arc_torn` disalin verbatim ke tiap builder baru.
4. **Rantai import v18→v22 (Mancing) itu nyata tapi mancing-internal:** v19 import v18; v20 import v18+v19; v21 import v18+v19+v20; v22 import v18–v21; v23 import v18; v24 import v23+v18. Total 6 file. Tidak ada klip lain yang import rantai ini. Rantai ini milik era pra-v22 (Kanit 3D) — BUKAN rantai standar v22.
5. **`FACE_T` (nama field yang diusulkan rencana §4) TIDAK ADA di builder mana pun (0 kemunculan).** Builder memakai `PUPIL`/`PUPIL_HD` + `LEFT`/`TOP` + `SCALE`. Spec harus memakai nama yang sudah hidup di kode, atau memetakan eksplisit `face_target ↔ PUPIL/LEFT/TOP`.
6. **Tidak ada builder yang membaca JSON** (`json.load` = 0 builder; satu-satunya `json.load` di `street_race_thumb_v3_save.py` adalah parsing output CLI Drive, dan file itu skrip save-ke-Drive, bukan builder). Jadi `thumbnail.json` benar-benar baru — tidak ada cikal bakal format spec di kode.
7. **`local_thumbs_*.json` BUKAN cikal bakal spec** — hanya manifest `{path: {size, md5}}` (243 entri 9:16 + 114 entri 3:4), tanpa satu pun field parameter build.
8. **Builder + PNG referensi Bayi Alien v22 TIDAK ADA di disk lokal.** `rebuild-bayi-alien/thumbnail/build_bayialien_thumbnail_v22.py` dan `bayialien-v22-9x16.png` (md5 `98a499a7…`) hanya dikutip di `ATURAN_THUMBNAIL.md:5`; di disk lokal Bayi Alien hanya punya builder v1/v2 dan PNG v1/v2. `drive_audit_2026-12-01.md:34` mengonfirmasi PNG v22 hanya ada di Drive ("lokal hanya v2"). **Implikasi untuk gerbang GO Fase 5 (§4.3): referensi Bayi Alien v22 tidak bisa di-build ulang / diverifikasi dari file lokal — harus diunduh dulu dari Drive, atau gerbang memakai referensi lokal pengganti (Kartu v4 / Mancing v90, md5 lokal tersedia, lihat §6).**
9. **Frame VOD tidak pernah disimpan sebagai parameter di builder v22** — frame hanya hidup sebagai (a) nama file aset HD (`windah_kartu_390_hd_trim440.png`, `windah_juara_f680_hd.png`, `canva_windah_laugh_fist_hd.png`), (b) komentar docstring, (c) nama file di `upscaler-venv/work/` (`kartu390_…`, `juara_f680_…`, `bugatti165_…`, `cukur_47_…`). Jadi `frame VOD` di spec harus diisi dari nama file/docstring, bukan dari satu variabel kanonik.
10. **Per-klip yang benar-benar berubah antar klip hanya ~15 parameter** (lihat §3); sisanya konstanta global yang diulang verbatim di puluhan file — inilah yang membenarkan `thumbnail.json` + konstanta Rust.

## 1. Inventarisasi builder

### 1.1 Hitungan

| Kelompok | Jumlah |
|---|---|
| File `*thumb*.py` ditemukan (di luar `node_modules`) | 454 |
| Noise venv (`PIL/XVThumbImagePlugin.py` ×2, `yt_dlp/.../embedthumbnail.py`) | 3 |
| **Builder thumbnail nyata** | **451** |
| Folder klip yang punya builder | ~36 |
| Builder yang memakai font Anton (era v22) | 109 |
| Builder yang import modul bersama `lucia_v2_facecam` | 78 |
| Builder yang mendefinisikan ulang `build_facecam_cut_arc` (copy-paste metode v90) | 59 |
| Builder yang import rantai `build_thumbnails_v18…v24` | 6 (semua Mancing) |
| Builder yang membaca JSON (`json.load`) | 0 |

### 1.2 Per klip (Top 10 dari 451)

| Klip | Builder | Catatan |
|---|---|---|
| mancing-01 | 93 | v1–v90; laboratorium utama (v18→v24 import chain; v87–v90 = standar v22 final) |
| mobil-dewa | 40 | v1–v30 |
| cilukba-brankas | 29 | v1–v16 |
| misteri-bersih-buaya | 25 | v1–v10 |
| bigfoot-mencari | 21 | v1–v8 |
| bocil-hihuu-ceramah | 18 | v1–v6 |
| street-race-vice-city | 13 | v1–v5 (+ `street_race_thumb_v3_save.py` = skrip save Drive, bukan builder) |
| lucia-puji-baju | 12 | v1–v5 + modul bersama `v2work/lucia_v2_facecam.py` |
| bocil-logo-love | 12 | v1–v5 (v5 = salah satu origin metode torn-cut) |
| rudal-01 | 11 | v1–v4 |

Sisanya: 7–10 builder per klip (kartu-rahasia 9, juara-satu 6, prinsip-lelaki 5 — hanya v1/v2 di disk, **tidak ada file v5** meski ATURAN_THUMBNAIL.md merujuk "Prinsip Lelaki v5"; shift grid +54 dst. hanya hidup di Kartu v4/Logo Love v5 sebagai warisan), dst.

### 1.3 Builder kanonik yang dibaca penuh (bukti utama laporan ini)

| Builder | Baris | Peran |
|---|---|---|
| `mancing-01/out/thumb_work/build_thumbnails_v18.py` | 420 | Akar rantai import; teks 3D Kanit, border krem v18 |
| `mancing-01/out/thumb_work/build_thumbnails_v19.py` | 319 | Import v18; gaya kliping |
| `mancing-01/out/thumb_work/build_thumbnails_v20.py` | 280 | Import v18+v19; border putih base 22 |
| `mancing-01/out/thumb_work/build_thumbnails_v21.py` | 386 | Import v18+v19+v20; `torn_shape`, `paper_fill_shape`, `piece_from_mask` |
| `mancing-01/out/thumb_work/build_thumbnails_v22.py` | 240 | Import v18–v21; `BORDER_BASE 22.0`, `extend_layer_down` |
| `mancing-01/out/thumb_work/build_thumbnails_v90_9x16.py` | 429 | **Standar v22 final 9:16** — origin metode torn-cut + border 18px (aturan 47) |
| `mancing-01/out/thumb_work/build_thumbnails_v90_3x4.py` | 450 | Varian 3:4 dari v90 (delta §5.3) |
| `kartu-rahasia/out/thumb_work/build_thumbnails_v4_9x16.py` | 476 | **Standar v22 final 9:16, contoh spec §6** — lengkap + `measure_grid` + SHIFT |
| `kartu-rahasia/out/thumb_work/build_thumbnails_v4_3x4.py` | 490 | Varian 3:4 dari Kartu v4 |
| `bocil-logo-love/out/thumb_work/build_thumbnails_v5_9x16.py` | 447 | Standar v22 final 9:16 (origin kedua metode torn-cut) |
| `juara-satu/out/thumb_work/build_thumbnails_v4_16x9.py` | 332 | **Standar 16:9 (aturan 48)** — satu-satunya builder 16:9 era v22 yang dibaca penuh |
| `lucia-puji-baju/out/thumb_work/v2work/lucia_v2_facecam.py` | 219 | **Satu-satunya modul bersama** — resep v22 kanonik |

### 1.4 Rantai import (FACT, dari `grep ^import` / `sys.path.insert`)

```
build_thumbnails_v19.py:53-54  sys.path.insert(0, WORK); import build_thumbnails_v18 as v18
build_thumbnails_v20.py:76-78  import build_thumbnails_v18 as v18; import build_thumbnails_v19 as v19
build_thumbnails_v21.py:73-76  import v18, v19, v20
build_thumbnails_v22.py:60-64  import v18, v19, v20, v21
build_thumbnails_v23.py:73     import build_thumbnails_v18 as v18
build_thumbnails_v24.py:69-70  import build_thumbnails_v23 as v23; import build_thumbnails_v18 as v18
```

Yang diwariskan lewat rantai (v22 memakai dari v18/v19/v20/v21): `background_fullbleed`, `top_scrim`, `rembg_cutout_layer`, `drop_shadow_alpha`, `torn_border`/`torn_border_v20`, `paste_straight_centered`, teks 3D (`make_line_sprite`, `fit_size`, `PALETTES`), `torn_shape`, `paper_fill_shape`, `piece_from_mask`, `load_jason_mask`, `text_sprites`, `line_placement`, `glyph_mask`, `drop_shadow_rgba`.

**Catatan:** rantai ini TIDAK dipakai builder era v22. Builder v22 (Kartu v4, Mancing v90, Juara v4) hanya import `lucia_v2_facecam` (`cover_crop`, `smootherstep`, `_smooth_shift_curve`, `_shift_rows`) lalu **menyalin** `build_facecam_cut_arc`/`apply_arc_torn`/`_torn_curve_x` verbatim ke dalam file sendiri ("modul bersama TIDAK disentuh" — komentar eksplisit di Kartu v4:14–15 dan Mancing v90:12–14). Artinya: dependensi nyata era v22 = 1 modul kecil + copy-paste ~150 baris per builder.

### 1.5 File pendukung (bukan builder, tapi bagian dari pipeline)

- `upscaler-venv/work/` — 83 file: PNG hasil Real-ESRGAN 2x + GFPGAN (`*_realesrgan2x.png`, subfolder `gfpgan/`) + 3 log (`upscale_laugh_fist.log`, `_v2.log`, `_v3.log`). Nama file mengkode frame: `kartu390`, `juara_f680`, `bugatti165`, `cukur_47`, `bayialien`, `laugh_fist`, `greedy_116`, `greedy_6850`, `maling_94`, `maling_102`, `maling188`, `misiepic_48`, `mobildewa`, `misteri_162`, `landing71`, `diprank125`, `ganggu`, `mandi`, `bigfoot50`, `bocil1950`, `basket26`, `bugatti_132`, `curijet_180`, `13tahun`, `alienjahat`. Log berisi `input (783, 920, 4)`, `BASELINE sharpness: LoG-var=27.6`, `Real-ESRGAN 2x running...` — bukan parameter build, hanya jejak upscale.
- `bayi-alien/work/upscale_bayialien.py` — skrip upscale per klip; `bayi-alien/work/windah_bayialien_hd.png` (cutout HD), `webcam_f28_5.png`, `gameplay_f28_5_crop.png` (frame 28.5 — angka frame hidup di nama file).
- `local_thumbs_2026-12-01.json` / `local_thumbs_3x4_2026-12-01.json` — lihat §4.
- Skrip verify/audit: `mancing-01/out/thumb_work/v90_3x4work/verify_v90_3x4.py`, `verify2.py`, `verify3.py`, `v29work/verify_v29.py`, `curi-jet-rudal/out/thumb_work/v4_work/verify_9x16.py`, `verify_3x4.py`, `mandi-jason/out/thumb_work/verify_v4v2v2.py`, `prinsip-lelaki/out/thumb_work/verify_v1.py`, `verify_v2.py`, `audit_v2.py` + banyak `AUDIT_MANDOR_*.md` (laporan, bukan kode). Audit Mandor yang menjadi gerbang kualitas adalah proses manual + skrip verify per klip — bukan satu harness generik.

## 2. Tabel nilai hardcode (era standar v22)

Sumber utama: Kartu v4 9:16 (K4), Mancing v90 9:16 (M90), Logo Love v5 9:16 (L5), Juara v4 16:9 (J4), modul `lucia_v2_facecam.py` (LM). Nomor baris dari file yang dibaca penuh.

### 2.1 Kanvas, warna, font, aset (global)

| Nilai | Angka | Lokasi |
|---|---|---|
| Kanvas 9:16 | 1080×1920 | K4:29, M90:22 |
| Kanvas 3:4 | 1080×1440 | Kartu v4 3x4:48, M90 3x4:57 |
| Kanvas 16:9 | 1280×720 | J4:22 |
| PINK (magenta aksen) | (220, 46, 124) | K4:39, M90:38, J4:32 |
| BLACK (teks kartu) | (10, 10, 10) | K4:40, M90:39, J4:33 |
| HL_BLUE (highlight kartu) | (208, 231, 243) | K4:41, M90:40 |
| GOLD (label emas) | (243, 200, 104) | K4:42, M90:41, J4:34 |
| WHITE | (255, 255, 255) | K4:43, M90:42, J4:35 |
| DARK (dasar kanvas Mancing) | (8, 8, 14) | M90:24 |
| Font kartu | Anton-Regular.ttf (auto-fit, lihat §2.5) | K4:36, M90:25, J4:28 |
| Font label | NotoSans-Bold.ttf | K4:37, M90:26, J4:29 |
| Font "GTA VI" | NotoSans-Regular.ttf | K4:38, M90:27, J4:30 |
| Sunset (background atas) | `~/workspace/user/media_library/image/image-1036c599.png` | K4:31, M90:29, J4:24 |
| Rockstar logo (sumber) | `.../image-9e4ce376.png`, crop (128,102,349,349) | K4:32, M90:30, J4:25 |
| Watermark SUBSCRIBE | `.../Kacauunk_Watermark_Subscribe_150x150.png` | K4:33, M90:31, J4:26 |
| Logo GTA VI (sumber) | `.../image-fb76d81b.png` | K4:34, M90:—(tidak dipakai), J4:27 |
| **Kertas kusut (PAPER_TEX)** | `.../image-0a4e90f0.png` | K4:35, M90 (di fungsi):~145, J4:28, LM:15 |
| Foto profil (Mancing) | `.../image-228661e2.png` | M90:28 |

Catatan: path font Anton TIDAK konsisten — K4/J4 memakai `lucia-puji-baju/.../v2work/Anton-Regular.ttf`, M90 memakai `mancing-01/remotion/public/fonts/Anton-Regular.ttf`. Spec harus menormalisasi ke satu path aset.

### 2.2 Facecam — resep v22 (global, dari LM + salinan di K4/M90/J4)

| Parameter | Nilai | Lokasi |
|---|---|---|
| B&W kontras | 1.15, pivot 128: `(g−128)·1.15+128` | LM:52–53, K4:117–118, M90:~105 |
| Soft knee | lum >230 → `230+(g−230)·0.2` | LM:54, K4:119, M90:~106 |
| Cahaya GTA VI screen-blend | 0.35 | LM:62–66, K4:128–132, M90:~112 |
| Warna neon | pink (255,45,149), cyan (0,200,255) | LM:63–64, K4:129–130 |
| Ramp neon | `lp=clip(1−x·2.2,0,1)`, `lc=clip(x·2.2−1.2,0,1)`, x = posisi relatif 0–1 | LM:60–61, K4:126–127 |
| Alpha blur awal | GaussianBlur(1) pada alpha cutout | LM:49, K4:114, M90:~101 |
| Kertas: blur → dilasi | GaussianBlur(2) → MaxFilter(37) = dilasi 18px | LM:69–70, K4:150–151, M90:~133 |
| Kertas: torn noise | seed 7, `rng.random`, GaussianBlur(18), `(noise−0.5)·70`, threshold 128 | LM:71–76, K4:154–159 |
| Kertas: torn blur/shift | blur(1) → `_smooth_shift_curve` clip ±5 → blur(2.5) | LM:77–80, K4:160–164 |
| Shift curve | sine `2.0·sin(2πn/97+0.7)+1.5·sin(2πn/61+2.1)` + noise kernel 61px (σ10), ×1.5, seed 7, clip ±5 | LM:31–41 |
| Kertas: tekstur | brightness 1.03, contrast 0.95, multiply `0.85+0.15·tex` | LM:82–84, K4:166–175 |
| Arc bawah | `edge = arc_base − 60·((x−cx)/(w/2))²` | K4:89 (`apply_arc_torn`), M90:~75, J4:~60 |
| Arc: torn bawah | `_torn_curve_x` seed 11, clip ±5 (sine + noise kernel 61px, sama seperti shift curve tapi sepanjang x) | K4:74–87, M90:~60–73 |
| Arc: transisi | anti-alias 1px saja (`clip((edge+0.5−y)/1.0,0,1)`) — BUKAN feather | K4:92–95 |
| Shadow kertas | offset (6,10), GaussianBlur(14), opacity 0.35 | LM:96–99, K4:197–203, M90:~175 |
| Shadow dipotong | di `arc+18` (tepi luar kertas), seed 11 yang sama | K4:204, M90:~181, J4:~150 |
| PAD (expand cutout) | 40px semua sisi (`ImageOps.expand(cut2, border=(pad_left,pad,pad,pad))`) | LM:44–45, K4:108–110 |
| Urutan potong (aturan 47) | (1) potong ORANG di arc → (2) kertas dari alpha orang yang sudah dipotong | K4:144–152, M90:~128–135 |

### 2.3 Geometri facecam per klip (PER-KLIP — inti spec)

| Parameter | Kartu v4 9:16 | Mancing v90 9:16 | Logo Love v5 9:16 | Juara v4 16:9 |
|---|---|---|---|---|
| SCALE | 1.95 (K4:59) | 0.775 (M90:229) | 1.62 (L5:61) | 0.62 (J4:172) |
| PUPIL_HD (pupil di aset HD) | (347.5, 179.0) (K4:60) | — (lihat TOP literal) | (321.0, 300.6) (L5:67–68, dari literal) | (1083, 390) efektif HD (J4 docstring) |
| PUPIL kanvas (target) | (592–596, 321) terukur; EYE_X = 540+SHIFT (K4:218) | (392, 320) (M90:233) | (540+SHIFT, 320) (L5:69) | (213, 360) (J4:174) |
| LEFT | −178 + SHIFT; SHIFT=+54 (K4:62–64, 217) | −395 (M90:230) | −20 + SHIFT (L5:67) | −495 (J4:173) |
| TOP | −69 (K4:63) | −196 (M90:231) | −207 (L5:68) | +78 (J4:174) |
| ARC_BASE | 710 (K4:64) | 692 (M90:234) | 648 (L5:70) | 510 (J4:175) |
| FACE_HD (aset) | `windah_kartu_390_hd_trim440.png` 560×440 (K4:47) | `canva/upload/canva_windah_laugh_fist_hd.png` (M90:33) | `windah_logolove_27_hd.png` (L5:52) | `windah_juara_f680_hd.png` 1600×850 (J4 docstring) |
| Frame VOD facecam | 390 (dari nama file + docstring K4:19) | "laugh_fist" (nama file; frame tidak tercatat di builder) | 1620 (L5 docstring:19 "gameplay frame 1620") | f680, VOD `u_Lb6sh9N0M` (J4 docstring) |
| Kepala (% lebar kanvas) | 30.5% (K4 docstring) | 32.9% (M90 docstring) | — (tidak dicatat) | 213px = 16.6% (J4 docstring) |
| Dagu kanvas | ~660 (K4:64) | ~534 (M90:234) | ~513 (L5:70) | ~478 (J4:175) |

Rumus turunan (verbatim dari kode):
- `PUPIL_COMBO = (PUPIL_HD[0]·SCALE + PAD, PUPIL_HD[1]·SCALE + PAD)` (K4:61) — PAD=40.
- `LEFT0 = round(540 − PUPIL_COMBO[0])`; `TOP = round(320 − PUPIL_COMBO[1])` (K4:62–63). (Target pupil kanvas 9:16 = (540,320); 16:9 = (213,360), J4:173–174.)
- `EDGE_BASE = ARC_BASE − TOP` (K4:65); `CX_COMBO = PUPIL_COMBO[0]` (K4:66) atau `PUPIL[0] − LEFT` (M90:235–236, J4:177).
- `SHIFT = mean over y∈{350,422} of ((360−lk) − (rk−720))/2`, dari `measure_grid` (K4:191–218); `LEFT = LEFT0 + SHIFT`; `EYE_X = 540 + SHIFT`. `measure_grid` mengukur tepi kertas (alpha combo >128) di y ∈ {150,250,350,422,500,550}, persen keluar grid kiri `(360−lk)/360`, kanan `(rk−720)/360` (K4:191–208).
- Mancing v87→v88 menunjukkan SHIFT bisa berupa geser manual −148px (LEFT −247 → −395, pupil 540 → 392) dengan catatan jujur di docstring — SHIFT bukan selalu hasil `measure_grid`.

### 2.4 Background / gameplay / grid (global + per-klip)

| Parameter | Nilai | Lokasi |
|---|---|---|
| Sunset brightness | 0.92 | K4:264, M90:~52, J4:36 |
| Gameplay brightness / kontras | 0.85 / 1.2 + UnsharpMask(2,20,2) | K4:266–268, M90:~56–58, J4:42–44 |
| Cross-fade sunset↔gameplay (9:16) | zona y860–1060, smootherstep; gameplay dipaste di y860 | K4:262–276, M90:~50–66 |
| `cover_crop` | scale `max(tw/w, th/h)`, crop berpusat + `x_bias`/`y_bias` | LM:24–33 |
| Grid 9:16/3:4 | garis x=360,720; y=640,1280; putih alpha 90, lebar 2 | K4:279–285, M90:~68–74 |
| Grid 16:9 | garis x=427,853; y=240,480; putih alpha 90, lebar 2 | J4:52–57 |
| Urutan layer | background → grid → facecam+shadow → kartu → badge/teks | K4 §1–9, M90, J4 |
| Gameplay crop (per-klip) | Kartu: `gameplay_390_noface.png`, cover_crop x_bias 0.7 (K4:265); Mancing: `gameplay_dock.png` crop (135,20,795,640) (M90:35); Juara: `gameplay_full_f664.png`, cover_crop 740×720 x_bias 0.0, jendela sumber x270–1010 (J4:40–41) | — |
| Gameplay fade 16:9 | band x590–690, smootherstep (relatif ke game_ext x540) | J4:46–51 |
| 16:9 potong facecam | x434 + feather 20 (414–434) — `apply_cut_x434` | J4:155–165 |

### 2.5 Kartu, teks, logo, label, bottom bar

| Parameter | 9:16 / 3:4 (global) | 16:9 (global) |
|---|---|---|
| Ukuran kartu | 700×460, X0=(1080−700)//2=190, radius 28 (K4:296–302, M90:~205) | 360×200 @ (460,260), radius 14 (J4:181–189) |
| Bayangan kartu | offset (6,10), blur 14, fill (0,0,0,130) | sama, radius 14 (J4:184–187) |
| Font kartu | Anton auto-fit mulai 62px, −2 tiap langkah, min 40, lebar maks 664 | Anton auto-fit mulai 32px, min 10, lebar maks 330 (J4:196–202) |
| LINE_H / GAP baris | 74 / 8; block_h = 156; block_y0 = CARD_Y0+28 (K4:313–317) | 38 / 3; HL_H = 79; BLOCK_Y0 = CARD_Y0+8 (J4:192–194) |
| Highlight biru | pad X 18, Y 14; lebar = max_w + 36 (K4:311, 318–325) | pad X 8, Y 5; lebar = max_w + 16 (J4:203–207) |
| Logo GTA VI bulat | 150px, ring outline (200,200,200) lebar 3 (K4:326–341) | 50px + ring putih 56px (J4:210–224) |
| Foto profil (Mancing) | 140×140 lingkaran, ring (200,200,200) w3 (M90:~250–258) | — |
| Divider | y = prof_y0+LOGO_D+16; garis CARD_X0+10 → CARD_X1−10, (180,180,180) w2 (K4:343–348) | y = logo_y+50+6; sama (J4:225–227) |
| Baris "GTA VI" | Noto Regular 38px, warna (90,90,90), gap ikon 14, Rockstar 48×54 radius 10 (K4:351–367) | Noto Regular 16px, Rockstar 24×28 radius 5, gap 7 (J4:228–240) |
| Label strip | y1560–1660 fill (0,0,0,90); teks y1585; Noto Bold auto-fit mulai 40 min 28; centers [0.10,0.28,0.50,0.68,0.88]; gap antar label ≥10px; urutan MOTION/KLIP/WINDAH/BASUDARA/GTA VI (emas terakhir) (K4:369–395) | y545–595; teks 28px y560; centers sama (J4:242–252) |
| Emas cx | ~950 (9:16; K4 docstring "emas cx 948,3"; M90 docstring "cx 950") | ~1126 (J4 docstring) |
| Badge SUBSCRIBE | 68px @ WM_AT (46,58) (K4:288–291, M90:~190) | 90px @ (1158,40) (J4:167–170) — ATURAN §D15 menulis (1159,40): selisih 1px kode-vs-dokumen |
| Bottom bar | gradien y1690–1920 alpha 0→200; mini gameplay 90×90 radius 12 @ (60,1760); shutter (540,1810) r55 w6 + isi r42; flip (998,1803) r35 w5 (K4:397–424, M90:~330–380) | gradien y620–720 alpha 0→200; mini 70×70 @ (40,640); shutter (640,675) r38 w5 + isi r28; flip (1220,675) r28 w4 (J4:254–270) |
| Teks kartu (per-klip) | Kartu: `[("KARTU ",hitam),("TCG",pink),(" GTA 6?!",hitam)] / [("GUA ORANG PERTAMA?!",hitam)]` (K4:305–306); Mancing: `[("ORANG PERTAMA",hitam)] / [("YANG ",hitam),("MANCING",pink)]` (M90:~215); Juara: `[("ORANG PERTAMA",hitam)] / [("JUARA",pink),(" SATU!",hitam)]` (J4:194–195) | — |

### 2.6 Era pra-v22 (Mancing v18–v22 — untuk konteks, BUKAN target port)

| Parameter | Nilai | Lokasi |
|---|---|---|
| Font teks | Kanit-BlackItalic.ttf (bukan Anton) | v18:53 |
| Palet teks 3D | hero_gold grad ((255,255,255),(255,229,0),(255,98,0)), bloom (255,175,0), core (255,240,110), stroke 7, depth 6; hero_miami grad ((255,234,120),(255,77,151),(142,45,226)), bloom (255,46,139), core (255,110,190), stroke 8, depth 7 | v18:63–66 |
| PAD teks | 30; GAP antar baris 16; INK_TOP1 100 | v18:54, v18 build_canvas |
| Torn border v18 | base 10, amp 5/2/1.5, seed 11, warna krem (253,249,238), blur 0.5 | v18 `torn_border` |
| Torn border v20 | base 22, putih (255,255,255), gelombang sigma 8 amp 6 + gigi sigma 1.2 amp 5 + serat sigma 0.5 amp 2, lebar ~9–35px median ~22 | v20 docstring |
| Drop shadow v18 | offset (10,14), blur 12, opacity 0.35 | v18 `drop_shadow_alpha` |
| Top scrim | y0–620, peak 0.50, blur 12, warna (5,8,18) | v18 `top_scrim` |
| Background v18 | frame t=97.5, slice x245–650 (405px), Color 1.28, Contrast 1.22, UnsharpMask(2,60,2) | v18 `background_fullbleed` |
| Cutout v18 | rembg u2net `v16work/face_win.png`; harmonize + dodge_burn (9 titik dodge + 5 burn, koordinat literal) + Contrast 1.06 + Sharpness 1.15 + UnsharpMask(2,45,2) | v18 `rembg_cutout_layer`, `dodge_burn`, `harmonize_portrait` |
| `BORDER_BASE` v22 | 22.0 untuk SEMUA potongan | v22:26 |
| `extend_layer_down` v22 | regang strip 60 baris bawah (bukan ulang 1 baris) | v22:29–44 |

### 2.7 Threshold / ambang audit yang hidup di kode

| Ambang | Nilai | Lokasi |
|---|---|---|
| Alpha kertas (ukur tepi) | >128 | K4 `measure_grid`:196 |
| Iris (komponen terhubung, ATURAN §I32) | area 53–122; threshold 80 + 100 | LM docstring (pupil Lucia); ATURAN §I32 |
| Kepala % (target) | 32–34% (9:16/3:4); 16:9 ~16.6% (213px) | ATURAN §B7, §M48; M90/K4 docstring |
| Gap kertas→kartu | ≥24px (9:16); 3:4 longgar ~7–9px (dilaporkan) | ATURAN §E22; M90 3x4:235 "gap ~26px" |
| F1 putih murni | 0% (konsekuensi soft knee) | ATURAN §F25 |
| F2 tint rambut | kiri R−G ≈ +18, kanan ≈ −14 | ATURAN §F26 |
| Border bawah | 16–18px | ATURAN §E21/§M47; M90 docstring |
| Pupil | x540 ±5px (9:16); (213,360) 16:9 | ATURAN §B8/§M48; rencana §4.3 |
| Grid balance | selisih kiri-kanan diukur per y; SHIFT dari y350+y422 | K4:210–218 |

## 3. Klasifikasi: KONSTAN global vs PER-KLIP vs TURUNAN

### 3.1 KONSTAN global (kandidat konstanta Rust — sama di semua builder v22 yang dibaca)

Semua warna (§2.1); seluruh resep facecam §2.2 (B&W 1.15 + knee 230×0.2, light 0.35 + warna neon + ramp, MaxFilter 37, torn seed 7/11, tekstur 1.03/0.95 + 0.85+0.15·tex, arc −60·(…)², shadow (6,10)/blur 14/0.35, PAD 40); background/gameplay §2.4 (brightness 0.92/0.85, kontras 1.2, UnsharpMask(2,20,2), cross-fade y860–1060, grid alpha 90 lebar 2 + posisi garis); seluruh kartu/label/bottom-bar §2.5 kecuali teks dan posisi Y kartu; ukuran kanvas per format; urutan layer; urutan label + emas terakhir; ukuran badge per format.

**Pengecualian yang perlu dicatat:** badge 16:9 di kode (1158,40) vs dokumen (1159,40) — selisih 1px, perlu diputuskan satu nilai di konstanta Rust. Path font Anton berbeda antar builder (dua lokasi) — normalisasi ke satu aset. `HL_BLUE` tidak dipakai di Juara 16:9? — dipakai: `_draw.rectangle(..., fill=(208,231,243,255))` (J4:207). Logo GTA VI bulat 150px (Kartu) vs foto profil 140px (Mancing) — ini PER-KLIP (pilihan identitas kartu), bukan konstanta.

### 3.2 PER-KLIP (WAJIB jadi field `thumbnail.json`)

| # | Field (nama usulan) | Bukti variasi |
|---|---|---|
| 1 | `clip` / `slug` | folder klip (36 folder) |
| 2 | `facecam.asset_hd` (path PNG HD) | berbeda tiap klip (§2.3) |
| 3 | `facecam.vod_id` + `facecam.frame` | f680 + `u_Lb6sh9N0M` (Juara) vs 390 (Kartu) vs 1620 (Logo Love); frame hanya dari nama file/docstring |
| 4 | `facecam.pupil_hd` [x, y] | (347.5,179.0) vs (321.0,300.6) vs (1083,390) |
| 5 | `facecam.scale` | 1.95 / 0.775 / 1.62 / 0.62 |
| 6 | `facecam.pupil_canvas` [x, y] | (540,320) vs (392,320) vs (213,360) |
| 7 | `facecam.left`, `facecam.top` | −178/−69 vs −395/−196 vs −20/−207 vs −495/+78 |
| 8 | `facecam.shift` (grid, aturan 45) | +54 (Kartu) vs −148 manual (Mancing v88) vs 0 |
| 9 | `facecam.arc_base` | 710 / 692 / 648 / 510 |
| 10 | `gameplay.asset` (path PNG gameplay) | `gameplay_390_noface.png` vs `gameplay_dock.png` vs `gameplay_full_f664.png` |
| 11 | `gameplay.crop` [x0,y0,x1,y1] + `gameplay.x_bias` | (135,20,795,640) Mancing; x_bias 0.7 Kartu; 0.0 Juara |
| 12 | `gameplay.frame` + catatan subjek | f664 "rider x850-950" (Juara); 390 "kartu PANIC 54" (Kartu); 1620 (Logo Love) |
| 13 | `card.lines` + `card.pink_words` | "TCG" vs "MANCING" vs "JUARA" (§2.5) |
| 14 | `card.y0` (posisi kartu) | 760 / 740 / 751 (3:4 Kartu) / 692 (3:4 Mancing) / 260 (16:9) |
| 15 | `card.profile` (`gta_logo` 150px vs `photo` 140px + path foto) | Kartu vs Mancing |
| 16 | `formats` yang di-build + override per format | 3:4 memakai SCALE/LEFT/TOP sama tapi ARC_BASE + CARD_Y0 berbeda (§5.3) |
| 17 | `notes` / alasan pemilihan frame (mengapa frame ini: subjek utuh, tanpa subtitle, dsb.) | hanya ada di docstring, tidak terstruktur |

### 3.3 TURUNAN (dihitung dari nilai lain — JANGAN jadi field input, tapi jadi field output/validasi)

| Turunan | Rumus (dari kode) |
|---|---|
| `pupil_combo` | `pupil_hd · scale + PAD` (K4:61) |
| `left0`, `top` | `round(540 − pupil_combo.x)`, `round(320 − pupil_combo.y)` (K4:62–63); 16:9: target (213,360) |
| `edge_base` | `arc_base − top` (K4:65) |
| `cx_combo` | `pupil_combo.x` atau `pupil_canvas.x − left` (K4:66, M90:236) |
| `left`, `eye_x` | `left0 + shift`, `540 + shift` (K4:217–218) |
| `shift` | `mean over y∈{350,422} ((360−lk) − (rk−720))/2` dari `measure_grid` (K4:210–216) |
| `head_width_px` | `≈195 · (cut_w/246)` (v22 Mancing) atau diukur dari alpha bbox; `% = head/1080` |
| `card_x0`, `card_x1` | `(W−700)//2`, `x0+700` (9:16); `(W−360)//2` dst. (16:9) |
| `paper_bottom_y` | `arc_base + 18` (tengah) |
| `gap_paper_card` | `card_y0 − paper_bottom_y` (harus ≥24) |
| `label.xs` | dari `centers` × W − lebar/2, auto-fit font 40→28 |
| `font_size_card` | auto-fit 62→40 (lebar maks 664) / 32→10 (maks 330) |
| `combo_w/h` | `round(hd_w·scale)+pad_left+pad`, dst. |

### 3.4 Yang TIDAK ditemukan di kode (gap untuk spec)

- Tidak ada field `FACE_T` — rencana §4 memakai nama yang tidak ada di kode (0 kemunculan). Rekomendasi: spec memakai `facecam.pupil_hd` + `facecam.pupil_canvas` + `facecam.scale` (yang sudah hidup), dan `facecam.left/top` sebagai override eksplisit bila `shift` manual.
- Tidak ada parameter "judul final video" yang terstruktur — teks kartu ditulis literal sebagai list tuple di tiap builder; judul video YouTube tidak pernah dirujuk dari builder.
- Tidak ada parameter "VOD timecode" — hanya nomor frame (dan itu pun implisit).
- Tidak ada parameter "alasan pilih frame" yang terstruktur — hanya komentar docstring.
- Tidak ada versioning spec di kode (tidak ada `version` field di mana pun).

## 4. `local_thumbs_*.json` — bukan cikal bakal spec

| File | Entri | Field per entri |
|---|---|---|
| `local_thumbs_2026-12-01.json` | 243 | `size`, `md5` saja |
| `local_thumbs_3x4_2026-12-01.json` | 114 | `size`, `md5` saja |

Contoh: `"kartu-rahasia/out/thumbnail_9x16_v4.png": {"size": 1497312, "md5": "2e7ad1e53ad06bc0d16d8cc5c945e704"}`. Tidak ada satu pun field parameter build (tidak ada SCALE, tidak ada teks, tidak ada frame). Fungsinya manifest verifikasi lokal (dipakai `drive_audit_*.md` untuk membandingkan md5 lokal vs Drive). **Kesimpulan: bukan cikal bakal `thumbnail.json`; `thumbnail.json` harus dirancang dari nol dari §2–§3 di atas.** Satu-satunya md5 referensi yang berguna dari file ini: Kartu v4 9:16 `2e7ad1e5…`, Mancing v90 9:16 `00835c96…`, Logo Love v5 9:16 `1261b925…`, Kartu v4 3:4 `d4d30bdb…`, Mancing v90 3:4 `8c9bd803…`. Juara v4 16:9 TIDAK ada di manifest (file dibuat setelah 1 Des). Bayi Alien v22 md5 `98a499a7…` TIDAK ada di manifest mana pun (hanya di Drive).

## 5. Perbandingan antar-format (delta 9:16 → 3:4 → 16:9)

### 5.1 Yang SAMA di 9:16 dan 3:4 (aturan 46 — terbukti di kode)

SCALE, LEFT, TOP, PUPIL, FACE_HD, teks kartu, font auto-fit, ukuran kartu 700×460, badge 68px @ (46,58), label strip (posisi Y strip 3:4 tidak diverifikasi di sini — perlu cek saat implementasi; Kartu v4 3x4 memakai strip yang sama di y1560? File 3x4 belum dibaca penuh, hanya konstanta kunci).

### 5.2 Yang BERBEDA di 3:4 (dari grep konstanta Kartu v4 3x4 + Mancing v90 3x4)

| Parameter | 9:16 | 3:4 |
|---|---|---|
| Kanvas | 1080×1920 | 1080×1440 |
| ARC_BASE (Mancing) | 692 | 648 |
| CARD_Y0 (Mancing) | 740 | 692 |
| CARD_Y0 (Kartu) | 760 | 751 |
| Gap kertas→kartu (Mancing) | ~30px | ~26px |

### 5.3 Yang BERBEDA TOTAL di 16:9 (Juara v4 — aturan 48)

Kanvas 1280×720; layout sel (pupil (213,360), kartu center (640,360)); kartu 360×200; font kartu mulai 32px; LINE_H 38/GAP 3; logo 50px; label strip y545–595 font 28px; badge 90px @ (1158,40); bottom bar y620–720; gameplay di kanan kolom 3 + fade band x590–690; potong facecam x434 + feather 20; kepala ~213px (16.6%, bukan 32–34%). **16:9 bukan sekadar "9:16 yang di-resize" — ini layout berbeda yang butuh blok `formats["16x9"]` sendiri di spec.**

## 6. Draf skema `thumbnail.json` (lengkap)

Contoh nilai dari klip nyata: **Kartu Rahasia v4** (builder lengkap di disk + md5 lokal terverifikasi). Bayi Alien v22 TIDAK dipakai sebagai contoh karena builder + PNG-nya tidak ada di disk lokal (§0 poin 8).

```json
{
  "schema_version": 1,
  "clip": "kartu-rahasia",
  "clip_title": "KARTU TCG GTA 6?! GUA ORANG PERTAMA?!",
  "vod": { "id": null, "note": "VOD id tidak tercatat di builder Kartu v4 — GAP, wajib diisi saat migrasi" },
  "formats": ["9x16", "3x4", "16x9"],

  "assets": {
    "sunset": "user/media_library/image/image-1036c599.png",
    "rockstar": "user/media_library/image/image-9e4ce376.png",
    "watermark": "user/media_library/image/Kacauunk_Watermark_Subscribe_150x150.png",
    "gta_vi_logo": "user/media_library/image/image-fb76d81b.png",
    "paper_texture": "user/media_library/image/image-0a4e90f0.png",
    "font_anton": "lucia-puji-baju/out/thumb_work/v2work/Anton-Regular.ttf",
    "font_bold": "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
    "font_regular": "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"
  },

  "facecam": {
    "asset_hd": "kartu-rahasia/out/thumb_work/windah_kartu_390_hd_trim440.png",
    "asset_hd_md5": "34e02d6d...",
    "asset_hd_size": [560, 440],
    "frame": 390,
    "frame_note": "kartu PANIC 54",
    "pupil_hd": [347.5, 179.0],
    "scale": 1.95,
    "pupil_canvas": [540, 320],
    "left": -178,
    "top": -69,
    "shift": 54,
    "arc_base": 710,
    "head_width_pct": 30.5,
    "chin_canvas_y": 660
  },

  "gameplay": {
    "asset": "kartu-rahasia/out/thumb_work/gameplay_390_noface.png",
    "frame": 390,
    "frame_note": "kartu PANIC 54; tanpa subtitle/caption; subjek utuh",
    "crop": null,
    "x_bias": 0.7
  },

  "card": {
    "lines": [
      [{"text": "KARTU ", "color": "black"}, {"text": "TCG", "color": "pink"}, {"text": " GTA 6?!", "color": "black"}],
      [{"text": "GUA ORANG PERTAMA?!", "color": "black"}]
    ],
    "profile": {"kind": "gta_logo", "diameter": 150},
    "y0": 760
  },

  "label_strip": {
    "labels": ["MOTION", "KLIP", "WINDAH", "BASUDARA", "GTA VI"],
    "gold_last": true,
    "gold_cx": 950
  },

  "overrides": {
    "3x4": { "canvas": [1080, 1440], "arc_base": 710, "card_y0": 751 },
    "16x9": {
      "canvas": [1280, 720],
      "pupil_canvas": [213, 360],
      "card": {"size": [360, 200], "center": [640, 360]},
      "cut_x": 434,
      "arc_base": null,
      "badge": {"size": 90, "at": [1158, 40]}
    }
  },

  "expected": {
    "9x16": {"md5": "2e7ad1e53ad06bc0d16d8cc5c945e704", "size": 1497312},
    "3x4": {"md5": "d4d30bdbf78d8c9d7d55ca9f5ae4c882", "size": 1085362}
  }
}
```

**Field wajib (minimal untuk build 9:16):** `clip`, `facecam.asset_hd`, `facecam.pupil_hd`, `facecam.scale`, `facecam.pupil_canvas`, `facecam.arc_base`, `gameplay.asset`, `card.lines`, `card.y0`. **`left`/`top`/`shift` sebaiknya TURUNAN** (dihitung dari `pupil_hd` + `scale` + `pupil_canvas` + `measure_grid`), dengan `left`/`top` sebagai override opsional bila SHIFT manual (preseden Mancing v88: geser −148 manual). **Konstanta global (§2.1, §2.2, §2.4, §2.5) TIDAK masuk spec per klip** — mereka jadi konstanta di kode Rust / satu file `thumbnail-constants.json` bersama.

**Catatan skema:** `vod.id` kosong di Kartu v4 — migrasi massal 451 builder ke spec akan menemui GAP ini di banyak klip (VOD id hanya disebut di ~105 builder, dan frame hanya implisit). Rekomendasi: jadikan `vod.id` + `facecam.frame` field wajib-dengan-nilai-`null`-yang-jujur saat migrasi, lalu dilengkapi dari `upscaler-venv/work/` (nama file) / docstring / VTT.

## 7. Aturan 1–48: mana yang bisa jadi gate otomatis vs tetap butuh mata manusia

Klasifikasi dari ATURAN_THUMBNAIL.md + apa yang sudah terukur di kode (`measure_grid`, skrip `verify_*.py`, audit Mandor). "Otomatis" = bisa dihitung dari PNG final + `thumbnail.json` + aset sumber, tanpa penilaian rasa.

### 7.1 Bisa jadi gate otomatis PENUH (terukur dari piksel + spec)

| Aturan | Gate | Bukti sudah ada di kode |
|---|---|---|
| 1 — 3 format + ukuran kanvas | cek dimensi PNG 1080×1920 / 1280×720 / 1080×1440 | trivial |
| 7 — kepala 32–34% (9:16/3:4), 16:9 ~213px | ukur lebar kepala dari alpha bbox di baris mata | dihitung di builder (M90, v22); ATURAN §I33 |
| 8 — pupil x540 (9:16) / (213,360) 16:9; potong x434 | deteksi pupil (komponen terhubung, ATURAN §I32) + cek tepi kanan facecam ≤434 | `verify_*.py`, crosshair; J4:155–165 |
| 11 — HL_BLUE di belakang judul | sampling warna (208,231,243) di bbox highlight | trivial dari PNG |
| 12 — pink hanya kata kunci | dari spec: kata pink harus cocok dengan piksel pink di bbox teks; tanda baca sesudah kata pink harus hitam | perlu OCR/bbox teks — menengah, tapi deterministik dari spec |
| 13 — logo + "GTA VI" terpusat ke kartu | pusat logo vs pusat kartu (dari spec `card.y0` + ukuran) | trivial |
| 14 — urutan label + emas terakhir + emas cx | OCR 5 label di strip + sampling warna emas di cx | OCR ringan; posisi dari spec |
| 15/16 — badge 68px @ (46,58) / 90px @ (1158,40) | template-match / cek alpha di bbox | trivial |
| 17 — kertas tekstur kusut (bukan datar) | korelasi tekstur area kertas vs aset `image-0a4e90f0.png` (setelah brightness/contrast) vs variansi rendah kertas datar | belum ada di kode — perlu ditulis, tapi deterministik |
| 18 — border 18px mengikuti siluet | bandingkan mask kertas vs dilasi MaxFilter(37) dari mask orang | rumus sudah di kode (LM:69–70) |
| 19 — torn edge rapi (amplitudo 3–5px, low-pass) | ukur kekasaran frekuensi-tinggi (pembalikan arah per 100 baris) — metrik sudah disebut di ATURAN | perlu ditulis |
| 20 — shadow (6,10)/blur 14/35% | cek keberadaan bayangan gelap di offset tersebut (sulit dari PNG datar — parsial) | parsial |
| 21/47 — arc + border 16–18px di bawah badan | ukur profil kolom x300/400/540/700: kemeja → putih 251 dalam ~5px, border 16–18px (ATRAMAN §M47 menyebut metrik ini) | metrik sudah dirumuskan di ATURAN |
| 22 — gap kertas→kartu ≥24px | `card_y0 − (arc_base+18)` dari spec + verifikasi dari piksel | trivial dari spec |
| 24 — tidak ada CLIP_X / bahu tidak terpotong vertikal | cek kontinuitas tepi kertas di level bahu (tidak ada garis vertikal lurus) | perlu ditulis |
| 25 — F1 putih murni 0% | hitung % piksel wajah dengan nilai 255 (atau >250) | trivial dari PNG |
| 26 — F2 tint +18/−14 | ukur R−G rambut kiri vs kanan | trivial dari PNG |
| 28 — gameplay kontras +20% + UnsharpMask; subjek utuh | bandingkan statistik gameplay vs sumber; subjek utuh = cek subjek tidak tertutup kartu (bbox subjek vs bbox kartu) | perlu bbox subjek (dari spec `gameplay.frame_note` — belum terstruktur) |
| 30 — grid alpha 90 lebar 2, di background | sampling garis grid di area background (bukan di wajah) | trivial |
| 31/32 — pupil dari iris + crosshair, dua metode selisih ≤5px | implementasi sudah ada di skrip verify (komponen terhubung + crosshair) | sudah ada |
| 33 — checklist v22 | komposit dari gate-gate di atas | — |
| 34 — kertas di 4 titik (kepala/wajah/bahu/dada) | `measure_grid` di 4–6 ketinggian | sudah ada di builder (K4:191) |
| 40 — facecam tidak kepotong (rambut/dagu/bahu utuh + margin) | cek alpha facecam menyentuh tepi kanvas (rambut y>0, dagu < arc, bahu dalam frame) | trivial dari mask |
| 41 — tanpa subtitle di thumbnail | OCR area gameplay — bila ada teks overlay → FAIL | perlu OCR (tesseract belum diverifikasi ada di VM — catat sebagai dependensi) |
| 43/44/45 — bahu acuan tengah + metode grid + geser | `measure_grid` + hitung SHIFT + verifikasi SHIFT yang dipakai = SHIFT terhitung (atau manual dengan catatan) | sudah ada di builder (K4:191–218) |
| 46 — 9:16 = 3:4 | bandingkan konstanta kunci 9:16 vs 3:4 dari dua spec | trivial |
| 48 — layout 16:9 (pupil (213,360), kartu center (640,360)) | cek dari piksel + spec | trivial |

### 7.2 Bisa otomatis SEBAGIAN (perlu kerja tambahan / dependensi baru)

| Aturan | Yang otomatis | Yang tetap manual |
|---|---|---|
| 2 — HD via Real-ESRGAN + GFPGAN | cek provenance aset HD (log upscale ada, md5 tercatat) — bukan kualitasnya | kualitas "HD terasa" tetap mata; uji buta Real-ESRGAN vs +GFPGAN (rencana §7) belum diputuskan Boss |
| 3 — B&W + cahaya GTA VI | F1/F2 terukur (§7.1) | "cahaya terlihat GTA VI" sebagai rasa |
| 4/10 — rambut tidak terpotong, dagu utuh | margin tepi terukur (§7.1 aturan 40) | rambut "utuh" vs "hampir utuh" di pose miring |
| 5 — teks kartu mengikuti judul final video | bandingkan `card.lines` vs judul video (dari `clip.json`/metadata) | judul final diputuskan Boss — kebenaran judulnya di luar kode |
| 6 — emas HANYA untuk "GTA VI" | cek piksel emas hanya di label terakhir + "GTA VI" | — (hampir penuh otomatis) |
| 9 — FACE_CX/CY dari cutout HD | definisi terukur (pupil HD) | — |
| 23 — metode lama DIBATALKAN (blob, TAPER, CLIP_X, kertas datar, fade 40px) | **lint kode/spec**: larang field/parameter metode lama di `thumbnail.json` + grep builder | — (ini gate statis, bukan gate piksel) |
| 27 — kulit natural kedua sisi | F1/F2 + cek alpha bocor (alpha>128→255 di area wajah) | "natural" sebagai rasa |
| 29 — watermark sumber | deteksi watermark "@kacaunk" samar (template-match) | keputusan "bawaan sumber, laporkan" — butuh manusia melapor |
| 42 — facecam dari VOD asli, bukan klip publish | cek provenance: `facecam.asset_hd` harus berasal dari VOD (jalur file + md5 upscale log), bukan dari `out/*.mp4` klip | — (bila provenance tercatat; saat ini TIDAK tercatat — GAP) |

### 7.3 Tetap butuh mata manusia / Boss (tidak bisa diotomasi penuh)

| Aturan | Alasan |
|---|---|
| 12 (pilihan kata pink) | **Memilih** kata hook mana yang pink adalah keputusan rasa/editorial ("analisis tiap judul") — gate hanya bisa memverifikasi konsistensi pilihan vs render, bukan ketepatan pilihan. |
| 28 (subjek gameplay "terlihat utuh") | Butuh pemahaman semantik "alien/bar/subjek" — bbox subjek belum terstruktur di spec. |
| 35/36 — swap + verifikasi live | Prosedural (maxresdefault lag, grid lag) + keputusan swap — bukan gate piksel. |
| 37/38/39 — alur kerja (audit Mandor, rebuild di builder, perbaiki akar) | Proses + disiplin, bukan pengukuran. |
| 41 (sebagian) | Membedakan subtitle Short vs teks game yang Windah baca (tetap di-subtitle di klip, tapi di thumbnail?) — OCR menemukan teks, manusia memutuskan apakah itu subtitle. |
| Penilaian akhir "100% sesuai standar Boss" | Verdict Boss adalah otoritas akhir (standar v22 lahir dari "lah ini baru 100% sesuai standarku"). Gate otomatis bisa menyatakan "semua ukuran lolos", tapi tidak bisa menggantikan mata Boss. |
| Estetika keseluruhan | Komposisi, "terasa kliping", keseimbangan pita kosong (preseden Mancing v22: pita tengah 423px vs 513px diputuskan dari preview sheet 2×2 yang dibaca mata). |

### 7.4 Ringkasan hitungan

- **~30 dari 48 aturan bisa jadi gate otomatis penuh** (mayoritas §B–§I yang terukur + §M 43–46, 48).
- **~9 aturan otomatis sebagian** (perlu OCR / korelasi tekstur / provenance / lint).
- **~9 aturan tetap manusia/proses** (pilihan editorial, verdict Boss, alur swap, estetika).

## 8. Risiko & catatan untuk Fase 5a/5b

1. **Referensi gerbang GO (§4.3 rencana) tidak lengkap di lokal.** Bayi Alien v22 (md5 `98a499a7…`) hanya ada di Drive. Sebelum 5a, unduh PNG + cari builder-nya di Drive (atau ganti referensi ke Kartu v4 `2e7ad1e5…` / Mancing v90 `00835c96…` yang lengkap di lokal).
2. **Duplikasi resep ~150 baris × 59 builder** berarti risiko drift: salinan `build_facecam_cut_arc` di tiap builder BISA berbeda diam-diam (contoh: Mancing v89 vs v90 — potong arc diterapkan ke kombo vs ke orang dulu; Kartu v4 menyalin dari Logo Love v5). Saat mem-port ke Rust, JANGAN ambil satu salinan saja sebagai kanonik — bandingkan minimal Kartu v4 vs Mancing v90 vs Juara v4 vs modul LM (sudah dilakukan di §2; keempatnya konsisten pada konstanta, berbeda hanya pada parameter per-klip).
3. **1px discrepancy:** badge 16:9 (1158 vs 1159). Putuskan satu nilai di konstanta Rust.
4. **Dua lokasi font Anton** — normalisasi path aset di spec/konstanta.
5. **Prinsip Lelaki v5 tidak ada di disk** (hanya v1/v2) — preseden SHIFT manual +148/-148 hanya hidup di docstring Mancing v88/v90. Bila spec butuh contoh SHIFT manual, pakai Mancing v88, bukan Prinsip v5.
6. **Frame VOD tidak terstruktur** — migrasi 451 builder → spec butuh pengisian manual `facecam.frame` + `vod.id` dari nama file/docstring/upscaler log. Estimasi: sebagian besar bisa diisi otomatis dari nama file aset HD (pola `*_FRAME_*`, `f680`, `kartu390`), sisanya manual.
7. **`measure_grid` + SHIFT sudah merupakan "audit di dalam builder"** — ini pola yang bisa langsung dipindah ke Rust sebagai gate (bukan sekadar konstanta): builder menghitung SHIFT sendiri dari masker kertas, lalu mencetak per-y. Di Rust, ini jadi fungsi `grid_balance(combo) -> Shift`.
8. **Tidak ada harness audit generik** — `AUDIT_MANDOR_*.md` adalah laporan per klip; skrip `verify_*.py` per klip. Port gate otomatis (§7.1) berarti JUGA membangun harness ini dari nol, bukan mem-port satu file.

## 9. Daftar file bukti (path lengkap)

- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v18.py` (420 baris)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v19.py` (319)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v20.py` (280)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v21.py` (386)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v22.py` (240)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v90_9x16.py` (429)
- `~/workspace/motion-klip/mancing-01/out/thumb_work/build_thumbnails_v90_3x4.py` (450)
- `~/workspace/motion-klip/kartu-rahasia/out/thumb_work/build_thumbnails_v4_9x16.py` (476)
- `~/workspace/motion-klip/kartu-rahasia/out/thumb_work/build_thumbnails_v4_3x4.py` (490)
- `~/workspace/motion-klip/bocil-logo-love/out/thumb_work/build_thumbnails_v5_9x16.py` (447)
- `~/workspace/motion-klip/juara-satu/out/thumb_work/build_thumbnails_v4_16x9.py` (332)
- `~/workspace/motion-klip/lucia-puji-baju/out/thumb_work/v2work/lucia_v2_facecam.py` (219)
- `~/workspace/motion-klip/street_race_thumb_v3_save.py` (126 — skrip save Drive, bukan builder)
- `~/workspace/motion-klip/local_thumbs_2026-12-01.json` (243 entri) + `~/workspace/motion-klip/local_thumbs_3x4_2026-12-01.json` (114 entri)
- `~/workspace/motion-klip/ATURAN_THUMBNAIL.md` (kanon aturan 1–48)
- `~/workspace/motion-klip/super-engine-rust/RENCANA-FASE5-FULL-RUST.md` (§4 + §6 Fase 5a poin 2)
- Daftar lengkap 454 file: `/tmp/thumb_py.txt` (ephemeral — dibuat ulang dengan `find . -path '*/node_modules' -prune -o -iname '*thumb*.py' -print`)

---
*Disusun dari pembacaan kode nyata (bukan teori). Tidak ada kode diubah, tidak ada push, tidak ada kontak Boss.*

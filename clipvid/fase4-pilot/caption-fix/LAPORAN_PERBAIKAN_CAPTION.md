# LAPORAN PERBAIKAN CAPTION — ClipVid gaya v5 (pilot "Nenek-Nenek Horor")

**Tanggal:** 4 Des 2026 ~22:20–22:55 WIB | **Perintah Boss 22:17 WIB:** preview pilot
"lumayan tapi hasilnya kurang terutama jenis subtitlenya" — verdik GO ClipVid DITAHAN
sampai preview perbaikan dilihat Boss. **Mode otonom tetap jalan.**

**Ringkasan satu baris:** caption ClipVid sekarang = gaya v5 (italic 12° + kata hero
80px UPPERCASE emas gradasi + gloss 3 lapis + stroke 6–7px + depth + pop kata +
crossfade 5,4f). Render penuh baru + gates 11/11 + preview 480p baru (lihat §6–§8).

---

## 1. Apa yang diubah (dan kenapa)

### 1.1 Masalah (terverifikasi dari frame, bukan dari angka)

| | Caption LAMA (Fase 3) | Gaya v5 (standar Motion Klip) |
|---|---|---|
| Kemiringan | TEGAK (`font-style: normal`) | **Italic** (browser mensintesis oblique) |
| Ukuran kata | Semua 72px | Biasa 72px, kata **HERO 80px** |
| Kata aktif | Kuning flat `#ffd166` | **Gradasi emas + gloss** |
| Outline | Hitam 3,0 (terlihat ~1,5px) | **Stroke terlihat 6px (hero 7px) + depth 5–6** |
| Kata settled | Putih flat | Putih gradasi `#FFFFFF→#F2F6FC→#DAE2F0` |
| Animasi kata | Muncul diam | **Pop** (damped oscillation) + crossfade 5,4f |

Bukti: frame pilot lama f251/f450 vs frame render v5 Bugatti #12
(`bugatti-12/out/bugatti12_full.mp4`, f20/f40/f170) — dilihat langsung, §7.

### 1.2 Angka-angka v5 diukur dari render v5, bukan ditebak

- **Sudut italic = 12°.** Shear-maximization atas mask piksel emas/putih frame v5:
  "BUGATINYA" 12,0°, "Bang," 11,5°, frame f170 11,5° → **skewX(-12°)**.
  Preseden independen: `sticker_style.skew_deg = -12` (Fase 1).
- **Baseline baris 1 = 817** (rect.y 745 + 72); **pitch antar-baris ≈ 82,8–85px**
  (= 72 × line-height 1,15; terukur dari komponen "Guys?" di frame v5 f40).
- **Gap antar-kata 30px** (`margin-right: 30px` di `hf/index.html`).
- **Gradasi / bloom / depth / stroke**: disalin persis dari `GlossWord` di
  `Bugatti12.tsx` (baris ~345–425) + `glossHTML` di `hf/index.html` (~162–207):
  aktif `#FFF8BE→#FFE100→#FF8E00`, hero `#FFFFFF→#FFE500→#FF6200`,
  settled `#FFFFFF→#F2F6FC→#DAE2F0`; gloss putih 24% → transparan di 28%;
  bloom aktif `#FFC300` blur 18 op 0,6 + `#FFEB50` blur 6 op 0,78
  (hero `#FFAF00`/`#FFF06E`); settled 1 lapis hitam blur 9 op 0,62 offset (5,8);
  depth `#0A0A0E` + stroke, geser (depth×0,55, depth), depth 5 (hero 6);
  stroke terlihat 6px (hero 7px) → `stroke-width` SVG 12/14.
- **Pop kata** = `wordPop` v5 persis (scale `max(0,75; 1,07−0,58·e^(−18dt)·cos 24dt)`,
  dy `10·e^(−18dt)·cos 16dt`, rot ±3,8°·e^(−14dt)); kata aktif istirahat di skala
  ~1,07 — itu memang perilaku v5, bukan bug.
- **Crossfade aktif→settled 5,4 frame** setelah kata berakhir (v5 `settling`).

### 1.3 Temuan tambahan: v5 menampilkan SATU CHUNK PENUH (mode Highlight)

Frame v5 f20 membuktikan: "Bugatinya/mana,/Guys?" sudah terlihat PUTIH padahal baru
aktif f23/f59/f80; f170: "mau/pakai" putih padahal upcoming. Jadi v5 = **Highlight**
(seluruh chunk terlihat sejak kata pertama; kata upcoming = putih settled, kata hero
upcoming = 80px teks asli). Renderer baru MENDUKUNG kedua mode
(`spec.captions.mode`): `Highlight` → upcoming tampil putih; `Reveal` → upcoming
disembunyikan. **Pilot Nenek TETAP `Reveal`** — keputusan sadar, bukan kelupaan:
cue Nenek panjang (cue8 "nenek-nenek horor. Damn." — "Damn." baru diucapkan 2,9 dtk
setelah cue mulai; Highlight akan menampilkannya selama jeda hening 1,5 dtk;
chunking v5 memecah kalimat itu jadi 2 chunk). Klip dengan chunk pendek bisa opt-in
`Highlight` lewat 1 field spec, tanpa ubah audio (ducking tetap per-cue).
**Diverifikasi:** frame Highlight sementara f251 menampilkan "Anjir, SERAM bet itu."
penuh (lihat `work/hl_f251_cap.png`).

### 1.4 Kata hero pilot Nenek (cocok teks persis, seperti `HERO` v5)

`hero_words` di `pilot/clip.json`: `Anjir.`, `seram`, `Apaan`, `nenek-nenek`,
`Misteri`, `horor.`, `Seram.`, `banget`, `nenek,`, `binatang.`
(1 kata punch per cue; "Seram." ×9 semua hero seperti "bug." ×5 di v5).
Bukan hero: `Anjir,` (koma — beda teks dari `Anjir.`), `Damn.`, `Guys.`, `Lihat`,
`bet`, `itu.`, `di`, `belakang.`, `Ih,`, `Enggak,`, `ya?`, `Eh,`, `gua`, `kira`.

## 2. Perubahan kode

### 2.1 Template (`fase3-skill/template/`)

- **`src/spec.rs` — `CaptionsSpec` + 4 field baru (semua opsional, default = gaya
  lama; spec lama tetap me-render sama):**
  `hero_words: Vec<String>` (default `[]`), `hero_size: Option<usize>`
  (default = `size`), `italic_skew_deg: f64` (default 0), `word_gap: f64`
  (default 30). Validasi baru (hero_size 10–200, skew 0–30°, gap 0–100).
  `active`/`spoken`/`outline` tetap di-parse (kompatibilitas) tapi tidak lagi
  dipakai menggambar bila gaya v5 aktif — didokumentasikan di field.
- **`src/components.rs` — `render_captions_v5()` (baru, ~270 baris) + `GlossKind`,
  `gloss_word_svg()`, `word_pop()`, `measure_word()`.**
  Layout + gambar kata dilakukan sendiri (BUKAN preset `Captions::render`):
  preset fframes mengukur semua kata pada 1 ukuran font + teks asli — kata hero
  (80px UPPERCASE) butuh lebar ukur sendiri, kalau tidak ia menabrak kata
  sebelah (terukur: "NENEK-NENEK" 80px uppercase ≈ 630px vs 440px pada 72px
  huruf kecil). State kata (Active/Spoken/Upcoming) + posisi cue tetap dari
  `Captions::words_at`. Timing kata TIDAK diubah; audio/facecam/VFX tidak disentuh.
  - Layout per cue: ukur tiap kata pada teks + ukuran TAMPILNYA (hero aktif =
    UPPERCASE 80px; hero settled = teks asli 80px), greedy wrap dalam rect
    1000px, tiap baris di-tengah, baseline baris 1 = rect.y + size, pitch =
    size × line_height. Lebar diukur dari font asli (`Frame::text_width`,
    di-cache per kata unik — lihat catatan teknis di bawah).
  - Gambar per kata (koordinat lokal, baseline y=size): bloom → depth →
    stroke → face (gradasi) → gloss. Transform: posisi → pop (skala/rotasi di
    sekitar tengah-bawah) → skew italic (di sekitar tengah visual kata).
  - Settling: crossfade 2 lapis (emas teks tampil + putih teks asli) 5,4f.
  - Catatan teknis: `Frame::text_width` butuh `&str` yang hidup selama `ctx`
    (invarian) — teks tampil adalah String lokal, jadi hasil ukur di-cache di
    `WORD_WIDTH_CACHE` (static) dan String-nya di-leak SEKALI per kata unik
    (terbatas: ≤ jumlah kata unik klip; proses CLI mati sesudah render).
- **`src/lib.rs`** — defs gradasi + filter blur SEKALI di `<defs>`:
  `cap-grad-active/hero/settled`, `cap-gloss`, `cap-blur6/9/18`
  (`feGaussianBlur`, region diperbesar supaya blur 18px tidak terpotong);
  `render_frame` memanggil `render_captions_v5` menggantikan
  `self.captions.render` (komponen `Captions` tetap dipakai untuk state kata).
- **Test baru** `pilot_nenek_spec_with_v5_caption_fields_passes` (spec pilot
  ter-parse + validasi lolos + field hero benar; spec Nyolong tanpa field baru =
  gaya lama). `cargo test --release`: **12/12 lolos**.

### 2.2 Spec pilot (`fase4-pilot/pilot/clip.json`, hanya blok `captions`)

Ditambah: `hero_words` (10 kata, §1.4), `hero_size: 80`, `italic_skew_deg: 12.0`,
`word_gap: 30`. TIDAK ADA field lain yang berubah (segmen, audio, VFX, timing
kata, master gain — semua sama; `git diff`-equivalent: hanya blok captions).

### 2.3 Dokumen diperbarui

- `fase3-skill/SKILL.md` (§2 captions + §3 WordCaptions)
- `fase3-skill/references/components.md` (§WordCaptions — ditulis ulang penuh)
- `fase3-skill/references/spec-format.md` (blok captions + field baru)

## 3. Verifikasi smoke (sebelum render penuh)

- `clip ... timeline` + `inspect`: **"checked 101 frames: no problems found"**.
- Frame tunggal baru (dilihat langsung, §7): f251, f340, f365, f437, f450, f500,
  f620, f950, f1000 — semua benar (hero emas UPPERCASE saat aktif, putih 80px
  teks asli saat settled, italic, outline tebal, gradasi + gloss terlihat,
  wrap 2 baris hanya di cue8 saat "Damn." aktif — sama seperti wrap "Guys?" di
  v5 f40).
- Frame Highlight sementara f251: mode Highlight bekerja ("itu." putih tampil).
- Lebar cue diukur dengan PIL (font asli): 14/16 cue muat 1 baris pada gaya baru;
  cue6/cue8 melewati 1000px HANYA bila semua kata tampil sekaligus (Highlight) —
  pada mode Reveal tidak ada reflow 2→1 baris (maks. terlihat 991px, cue6 f365).
- Kecepatan: render penuh 376,7 dtk (0,258 dtk/f vs 0,246 dtk/f preset — hanya
  ~1,05×; biaya blur + 7 lapis/kata ternyata kecil; estimasi awal 1,46× dari
  smoke range 60f ternyata keliru karena overhead seek VOD di range render).

## 4. Render penuh baru

- Perintah: `clip --spec pilot/clip.json render -o pilot/out/nenek_horor_v2.mp4`
  (render lama `nenek_horor.mp4` TIDAK ditimpa — jadi pembanding side-by-side).
- **Insiden runtime:** render pertama (22:2x WIB) terputus oleh restart runtime
  setelah ~1,5 menit — TIDAK ADA file output (terverifikasi: `ls` + `ps` +
  log kosong), jadi render diulang dari nol tanpa efek samping. Render kedua
  (ini) yang dipakai.
- **Hasil render kedua: SELESAI, exit 0 — 376,7 dtk (1458f, 0,258 dtk/f),
  `pilot/out/nenek_horor_v2.mp4`, 27.999.574 B,
  md5 `1907cb1f633f164b073c8ea5edd79160`.**
  (Render lama: 358,9 dtk, md5 `4982f2783db77afb6116c096f133a275` — hanya +5%
  waktu untuk caption 7 lapis + blur.)

## 5. Gates Fase 2 atas render baru

- Spec: `fase2-gates/specs/nenek_v2.json` (salinan `nenek.json`, hanya `render` +
  `render_md5` + label yang diubah; semua ambang + jendela pengukuran SAMA).
- `check_spec_consistency.py`: **COCOK** — clip.json dan gates spec selaras
  (48 kata identik teks + timing frame vs words.js).
- `run_gates.py --spec specs/nenek_v2.json`: **VERDIK PASS — 11/11 PASS (46,8 dtk).**
  G1 SFX sync 1/1 · G2 ducking dinamis **3,20×** · G3 ebur128 **−14,0 LUFS**,
  TP −3,31 dBTP · G4 1/1 · G5 word audit **30/48** kata dalam ±3f (band v5: 23/48) ·
  G6 CUT COUNT 0 · G6b tidak ada frame hitam · G7 3/3 probe (max mean|diff| 12) ·
  G8 VFX 1/1 · G9 12/12 probe angka (mata manusia tetap wajib — lihat §7) ·
  G10 outro 5/5. **Semua angka IDENTIK dengan pilot Fase 4** — perubahan caption
  tidak menggeser satu pun gerbang (audio/facecam/VFX/timing tidak disentuh).
- Laporan gates:
  `fase2-gates/results/nenek_v2-20261204-155207/gates_report.md` (+ `.json`).

## 6. Preview 480p baru + md5

- `pilot/out/preview_480p_nenek_v2.mp4` — 540×960, 24,31 dtk, h264 + aac
  (`ffmpeg -vf scale=540:960 -c:v libx264 -crf 20 -c:a aac -b:a 128k`),
  md5 `766c211d0442109680fcde82c0a6c4fe`.
  (Preview lama: `preview_480p_nenek.mp4`, md5 `f57339796afa37bc769f8d1434934cb9` —
  tetap ada sebagai pembanding.)

## 7. Bukti visual (dilihat langsung oleh agen — bukan dari angka)

- `work/sbs_f251.png`, `work/sbs_f450.png` — side-by-side LAMA vs BARU (frame sama).
- `work/contact_sheet_v2.png` — contact sheet render baru (12 frame eye-check).
- `work/new_f*.png` — crop zona caption frame baru (f251/f340/f365/f437/f450/f500/
  f620/f950/f1000). `work/hl_f251_cap.png` — mode Highlight (verifikasi jalur itu).
- `work/v5_f*_cap.png` — crop zona caption render v5 Bugatti #12 (referensi).
- Penilaian mata (jujur — agen melihat sendiri semua frame di bawah):
  - **Side-by-side f251/f450: perbedaan persis seperti yang Boss minta.**
    LAMA datar/tegak/polos; BARU italic, hero emas gradasi UPPERCASE 80px,
    outline tebal, gloss terlihat di puncak huruf. Pada f251, "SERAM" (settling,
    u=0) masih emas UPPERCASE — benar per v5 (crossfade baru mulai); "bet" emas
    72px italic. Pada f450, "NENEK-NENEK" emas hero penuh.
  - **Contact sheet 12 frame (v2): LULUS mata.** f30 "dikirim" emas aktif;
    f260 "bet" settling emas; f437 "Misteri" putih (cue linger — benar sesuai
    timing Fase 4); f500 "nenek-nenek HOROR."; f600 jeda hening (kata settled
    putih, "Damn." belum muncul — Reveal); f700 wrap 2 baris "Damn." emas di
    baris 2 (seperti wrap "Guys?" v5 f40); f950 "SERAM."; f1000 "Seram. Seram.
    SERAM."; f1150 "Eh," pop kecil (skala 0,75 di awal kata — perilaku v5);
    f1210 "Eh, gua kira BINATANG."; f1300 outro bersih tanpa caption.
    Facecam benar di semua frame; nenek di cermin (f251–f700); sticker "SERAM!"
    tampil f260+; banner + watermark benar; **tidak ada frame hitam, strip
    hitam, tabrakan kata, atau glitch.**
  - **Perbandingan vs v5 (jujur, bukan klaim "sudah sama"):** tampilan kata
    sekarang satu keluarga dengan v5 — italic 12° terukur sama, hero 80px
    UPPERCASE emas, gradasi + gloss + stroke + depth + pop + crossfade semua
    dari resep yang sama. Perbedaan yang TERSISA (bukan cacat, tapi batas
    implementasi): (1) mode Reveal vs chunk-penuh v5 — kata upcoming
    disembunyikan (§1.3; Highlight tersedia 1 field); (2) gradasi SVG dihitung
    per bounding-box glyph (v5: per kotak span) — distribusi warna vertikal
    praktis identik di mata; (3) settling kata TERAKHIR tiap cue tidak
    ter-render (chunk hilang di cue-end — sama seperti v5, §8). **Keputusan
    akhir tetap Boss setelah menonton preview 480p baru.**

## 8. Yang TIDAK berubah / batasan yang diketahui

- Audio (ducking per-cue, BGM, SFX, master gain −7,8), facecam, gameplay, VFX,
  timing kata, total frame (1458f) — SEMUA sama dengan pilot Fase 4.
- Mode tetap Reveal (§1.3 — Highlight tersedia sebagai opt-in 1 field).
- Settling crossfade kata TERAKHIR tiap cue tidak ter-render (cue keluar dari
  `active_cues` tepat di cue-end — SAMA seperti v5: chunk v5 juga hilang di
  chunk-end; crossfade hanya terlihat pada kata non-terakhir dalam cue).
- Kata aktif istirahat di skala ~1,07 (bukan 1,0) — itu `wordPop` v5, bukan bug.
- Render ~1,46× lebih lambat dari preset (blur + 7 lapis/kata).

## 9. File deliverable

- Laporan ini: `fase4-pilot/caption-fix/LAPORAN_PERBAIKAN_CAPTION.md`
- Render baru: `fase4-pilot/pilot/out/nenek_horor_v2.mp4` (md5:
  `1907cb1f633f164b073c8ea5edd79160`, 27.999.574 B, 376,7 dtk)
- Preview baru: `fase4-pilot/pilot/out/preview_480p_nenek_v2.mp4` (md5:
  `766c211d0442109680fcde82c0a6c4fe`, 540×960, 24,31 dtk)
- Gates spec: `fase2-gates/specs/nenek_v2.json` (+ hasil di `results/`)
- Bukti visual: `fase4-pilot/caption-fix/work/sbs_*.png`,
  `work/contact_sheet_v2.png`
- Template yang diubah: `fase3-skill/template/src/{spec,components,lib}.rs` +
  `fase3-skill/{SKILL.md,references/components.md,references/spec-format.md}`
- Spec pilot: `fase4-pilot/pilot/clip.json` (hanya blok `captions`)

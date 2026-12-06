# Komponen ClipVid — Facecam / WordCaptions / HitVfx / AudioSpec / Cards / Outro

Port 1:1 dari prototype Fase 1 (`fase1-prototype/src/bin/nyolong_clip.rs`,
784 baris). Logika TIDAK diubah — hanya sumber angkanya pindah ke
`clip.json`. File ini menjelaskan perilaku tiap komponen + pola audio yang
mengikat. Bila perilaku di sini diubah, LAPORAN_FASE1 §6 menjelaskan
kenapa perilaku lama yang benar.

## Facecam (PRD FR-03)

- `Clip` VOD yang sama dengan gameplay (dua decode independen dari file
  yang sama — keduanya jalan), crop dari VOD asli, tampil di box atas
  kanvas.
- Border = **torn-cut putih ~16–18px** (poligon jagged, titik-titik eksak
  di `torn_cut.points`) — BUKAN fade (Rule 47). Hanya di segmen
  (`until_frame` = outro_start).
- Pusat wajah di grid tengah (mata x540 portrait; batas 16:9 x≈434).
- **Aturan keras:** bila jendela facecam menyentuh tepi frame sumber,
  SEJAJARKAN TEPI JENDELA (bukan pusat wajah) — pelajaran strip hitam
  Misi Epic v4 (54px strip hitam di semua frame, tidak ketemu audit
  piksel karena frame-match mengecualikan strip dari MSE).
- Geometri otoritatif = `hf/index.html` klip itu (piksel VOD). JANGAN dari
  ringkasan/catatan (jebakan Fase 0: (996,404) ternyata koordinat ruang
  kerja 1280-lebar, bukan piksel VOD).

## WordCaptions (PRD FR-04)

- `Captions` fframes, mode **Reveal** (default pilot) atau **Highlight**,
  clock **Global** (satu transkrip satu video), dari file word-track JSON
  (VTT Whisper asli → JSON).
- **Dilarang memfabrikasi word timing** — bila tidak ada timing kata,
  tampilkan frasa utuh. Kata di luar cue / cue tumpang tindih = spec
  DITOLAK validator.
- Hanya suara Windah yang di-subtitle (teks game yang dibacakan Windah
  ikut; NPC/radio tidak).
- **Gaya v5 (standar Motion Klip — perbaikan caption Fase 4, 4 Des 2026).**
  Gambar kata dilakukan `components::render_captions_v5`, BUKAN preset
  fframes (preset mengukur semua kata pada 1 ukuran font + teks asli —
  kata hero 80px UPPERCASE butuh lebar ukur sendiri, kalau tidak ia
  menabrak kata sebelah). State kata tetap dari `Captions::words_at`
  (Active/Spoken/Upcoming); timing kata TIDAK diubah. Resepnya, semua
  diukur dari `Bugatti12.tsx` + `hf/index.html` + frame render v5:
  - Italic sintetis: skewX **-12°** (shear-maximization atas "BUGATINYA" +
    "Bang," + frame f170: 11,5–12°; preseden `sticker_style.skew_deg = -12`).
    Kanit Black tidak punya italic asli — browser mensintesis oblique.
  - Hero: kata di `captions.hero_words` (cocok teks PERSIS termasuk tanda
    baca, seperti `HERO` di `Bugatti12.tsx`) — **80px** (biasa 72px),
    **UPPERCASE saat aktif** (settled: teks asli, tetap 80px).
  - Gradasi + gloss (tumpuk `GlossWord` v5): aktif emas
    `#FFF8BE → #FFE100 → #FF8E00`; hero `#FFFFFF → #FFE500 → #FF6200`;
    settled putih `#FFFFFF → #F2F6FC → #DAE2F0`; gloss putih 24% →
    transparan di 28% (lapis paling atas). Bloom: 2 lapis blur
    (18px op 0,6 + 6px op 0,78) di kata aktif/hero; settled 1 lapis hitam
    blur 9 op 0,62 offset (5,8). Depth: salinan `#0A0A0E` + stroke, geser
    (depth*0,55, depth), depth 5 (hero 6). Stroke hitam terlihat 6px
    (hero 7px) → `stroke-width` SVG 12/14.
  - Pop kata saat aktif (`wordPop` v5: damped oscillation, scale ≈1,07
    saat aktif) + crossfade aktif→settled 5,4 frame setelah kata berakhir.
  - Layout: tiap cue = 1 chunk; kata inline-block, gap 30px (`word_gap`),
    baris di-wrap bila melebihi rect (1000px), tiap baris di-tengah,
    baseline baris 1 = rect.y + size, pitch antar-baris = size*line_height.
  - **Reveal vs Highlight.** v5 menampilkan SATU CHUNK PENUH sejak kata
    pertama (dibuktikan frame v5 f20/f170: kata upcoming putih). `mode:
    Highlight` = perilaku itu; `Reveal` = kata muncul saat diucapkan.
    Pilot Nenek tetap Reveal: cue-nya panjang (cue8 "nenek-nenek horor.
    Damn." — "Damn." baru diucapkan 2,9 dtk setelah cue mulai; Highlight
    akan menampilkannya selama jeda hening; chunking v5 memecah kalimat
    itu jadi 2 chunk). Klip dengan chunk pendek bisa opt-in Highlight
    lewat `spec.mode` (satu field, tanpa ubah audio — ducking tetap
    per-cue dari word-track).
  - Field spec baru (semua opsional, default = gaya lama — spec lama tetap
    me-render sama): `hero_words[]`, `hero_size` (80), `italic_skew_deg`
    (12,0), `word_gap` (30). `active`/`spoken`/`outline` tetap di-parse
    (kompatibilitas) tapi tidak lagi dipakai menggambar bila gaya v5 aktif.
  - Biaya render: terukur pilot Nenek 376,7 dtk (0,258 dtk/f vs 0,246 dtk/f
    preset — hanya ~1,05×; biaya blur + 7 lapis/kata ternyata kecil).
- Voice chunks untuk ducking DINAMIS diturunkan dari cue file ini (lihat
  AudioSpec) — satu sumber untuk caption + ducking.

## HitVfx (PRD FR-06) — STATUS: belum ada sprite per-hit

- **Yang ADA di builder (gaya Nyolong):** sticker, badge, cash-pop,
  gold flash — semuanya SVG polos, data-driven (posisi/frame/teks dari
  spec), animasi tetap (pop back.out, settle, fade-out — lihat
  `components.rs`).
- **Yang BELUM ADA:** VFX sprite per-hit ala Tawuran v2d (flash putih ~7f
  + ring tipis mengembang + speed lines per pukulan, tanpa teks "POW!").
  Alasan: Nyolong tidak punya hit — tidak ada pembuktian. Pola VFX
  Nyolong sudah terbukti, tapi sprite per-hit butuh pembuktian sendiri
  (Fase 4, bila pilot butuh hit).
- Kenapa SVG polos, bukan shader: shader fframes hanya jalan di backend
  Skia (GPU); VM tanpa GPU → shader = VFX hilang diam-diam.
- **Satu sumber dengan SFX:** daftar hit yang sama dipakai VFX dan audio
  — SFX dan VFX tidak boleh beda daftar. (Di spec v1: `sfx[]` + VFX
  per-item; sinkronisasi keduanya dicek `check_spec_consistency.py`
  terhadap gates spec.)

## AudioSpec (PRD FR-05) — pola yang mengikat

### Voice: satu track per cue VTT + gap-filler

Ducking fframes **RANGE-based**, bukan level-based (struct `Ducking` hanya
punya depth/attack/hold/release/merge_gap — tanpa threshold):

- Satu voice track per SEGMEN = ducking KONSTAN sepanjang segmen (flat
  1.01x — cacat render #1 Fase 1).
- Pola yang benar: **satu `AudioTrack` per cue VTT** (dari captions file;
  cue yang melewati batas segmen dipecah di batas itu oleh builder) +
  **gap-filler** (audio VOD di gap antar-cue dalam voice window, TANPA
  flag `.voice()` — supaya tidak mengaktifkan lagi ducking).
- Hasil Nyolong: ducking dinamis 1.83x (v5: 1.32x), LRA 8.50 = v5.
- Fade: 0.05s masuk / 0.0833s keluar di chunk terluar segmen; 5ms
  micro-fade di splice dalam (tidak terdengar, cegah klik).

### BGM

- Per bagian (hook/setup/tarung) + crossfade; `duck_under_voice()`
  (-12 dB default) atau `duck {depth_db}` (-6 dB Nyolong).
- BGM-band untuk gerbang G2: 200–4000 Hz.

### SFX

- `AudioTrack::new(file, Second(frame/60)..Eof).gain_db(db)` — timestamp
  akurat sampai sampel, bukan dibulatkan ke frame.
- Onset **1–2 frame LEBIH AWAL** dari kontak visual (Tawuran v2b/v2c:
  timing "tepat" tetap terdengar telat; onset burst = kontak; peak-burst
  RMS lag ~6–8f dari kontak visual, jadi onset yang diukur dari waveform
  harus dikoreksi).
- Gain dari vol v5: vol 1.0 → 0.0 dB; 0.9 → -0.92; 1.1 → +0.83; 0.8 → -1.94.

### Loudness

- **DILARANG** `normalize_lufs` per-track di mix multi-track (merusak
  balance). Yang benar: ukur LUFS terintegrasi via `audio analyze` +
  trim `master_gain_db` (non-linear karena limiter -1 dBFS memangkas
  ~1.9 dB di gain 0 — iterasi 2–3x) + verifikasi ebur128 independen.
- Target: -14 LUFS ±0.5, TP ≤ -1 dBTP, LRA ≈ v5.
- **Audio render fframes = 48 kHz** sejak Fase 5e (L2, GO Boss 5 Des
  11:22 WIB) — `audio_encoder_options.sample_rate = 48000` di template
  `src/lib.rs`. Yang lama 44.1 kHz itu default fframes, bukan batasan
  pipeline — jangan lagi menulis 44.1 kHz di spec/gates baru.

### Dissolve (FR-02)

- Cross-dissolve 0.5 dtk **SEBELUM cut (pre-roll)** — audio tetap hard-cut
  di batas (seperti v5). `Overlap::Previous(0.5)`.
- `Overlap::Previous` MEMPERPANJANG scene 30f — durasi fade HARUS memakai
  panjang scene SEBENARNYA (nominal + 30f bila fade_in). Pelanggaran =
  lubang hitam 30f (Fase 1 §6.3). Jendela dissolve untuk gerbang G6b:
  [B-30, B+30] di tiap boundary.
- Pengecualian: splice potongan kata di tengah kalimat = HARD CUT di
  batas kata (bukan dissolve) — kalau tidak, audio kata masuk 30f sebelum
  subtitlenya.

## Cards / Badges / Outro

- Kartu/badge = elemen SVG statis (markup tanpa `{}` → di-cache renderer
  sebagai static subtree). Jangan digambar ulang per frame.
- Outro 4 dtk = file outro sebagai scene terakhir (bukan di-render ulang).
  Watermark + banner + torn-cut HANYA di segmen (outro bersih — v5 f800
  bersih; Fase 1 §6.4 no. 5).

## Pipeline warna (Fase 0/1 — jangan diulang kesalahannya)

- `feColorMatrix` WAJIB `color-interpolation-filters="sRGB"` — default
  SVG linearRGB membuat tiny-skia menerapkan matriks sRGB ke nilai linear
  (darks hancur, F1/RAW 0.62–0.68).
- `%` radial-gradient ellipse = LEBAR/TINGGI PENUH (rx=0.78×1080,
  ry=0.72×1380), bukan setengah.
- Semua koordinat image = koordinat kanvas ABSOLUT (tidak ada
  wrapper-local kecuali ada grup translate).
- Selisih luma fframes vs HyperFrames ~6.5% (fframes lebih terang) —
  belum dikalibrasi penuh; probe vs v5 tetap lolos (<12).

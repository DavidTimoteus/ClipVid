# LAPORAN FASE 4 — Pilot ClipVid: Template Terbukti di Klip Baru

**Tanggal:** 4 Des 2026 (sesi otonom semalaman, perintah Boss 12:45 WIB + "silahkan dilanjut" 20:13 WIB)
**Perintah:** Buktikan template Fase 3 di SATU klip baru (bukan Nyolong, bukan Tawuran), end-to-end pakai skill + template, gates 11/11, preview 480p.
**Larangan yang dipatuhi:** TIDAK ada push GitHub, simpan Drive, upload YouTube, atau kontak Boss. TIDAK ada download footage terpisah (sumber = VOD lokal, cara Moni). TIDAK ada render/benchmark bersamaan. Pilot TIDAK di-upload ke mana pun — ini pembuktian, bukan rilis.
**Kerja di:** `~/workspace/motion-klip/super-engine-rust/fase4-pilot/`

---

## §0 — Verdik: GO ✅ (keputusan akhir tetap Boss setelah melihat pilot)

**Template ClipVid TERBUKTI di klip baru.** Pilot "Nenek-Nenek Horor" (VOD-GAMEPLAY #2, 20,3 dtk konten, 1458 frame) di-build penuh dari `clip.json` template → render 358,9 dtk → **gates 11/11 PASS** → preview 480p → eye-check manusia PASS. Langkah 1 (syarat GO Fase 3) juga lolos 11/11 dengan angka IDENTIK audit Fase 1.

| | Langkah 1 (Nyolong, template) | Langkah 2 (Pilot Nenek, baru) |
|---|---|---|
| Render | 280,1 dtk / 1014f (0,276 dtk/f) | 358,9 dtk / 1458f (0,246 dtk/f) |
| vs HyperFrames | 695,4 dtk → **2,48×** | ~0,686 dtk/f (HF Nyolong) → **~2,8×** |
| Gates | **11/11 PASS** (87,8 dtk) | **11/11 PASS** (46,0 dtk) |
| Loudness | −14,3 LUFS | **−14,0 LUFS** (tepat target) |
| Eye-check manusia | PASS | PASS (12 frame + 8 full-res) |

**Yang belum terbukti (bukan blocker, dicatat untuk iterasi berikut):** VFX sprite per-hit ala Tawuran (belum ada di template — pilot sengaja dipilih yang tidak butuh itu); klip baru multi-segmen dengan dissolve (pilot 1 segmen — jalur dissolve terbukti di render template Nyolong, bukan di klip baru); setup per-klip masih manual (pengukuran kata/BGM/probe); margin G4 tipis (corr 0,903 vs ambang 0,9 — lihat §5.4).

**Tindak lanjut yang direkomendasikan (bukan bagian deliverable ini):** perbarui PRD.md + design.md dari hasil Fase 4 (status masih DRAFT per keputusan Fase 2); kabari Moni soal 4 generalisasi gerbang (§4) supaya suite-nya tersinkronisasi.

---

## §1 — Langkah 1: Render PENUH Nyolong dari template ✅ 11/11

Syarat GO Fase 3: render penuh Nyolong dari `clip.json` template (bukan kode prototype Fase 1) + suite Fase 2 harus 11/11.

### 1.1 Render

- Perintah: `clip --spec examples/nyolong/clip.json --media-dir examples/nyolong/media render`
- Waktu: **280,1 dtk** (vs Fase 1 prototype 254,5 dtk — ~10% lebih lambat, kemungkinan varians VM + ekstraksi probe bersamaan 13 dtk; vs HyperFrames 695,4 dtk = **2,48×**).
- File: `fase4-pilot/step1-nyolong-template/out/nyolong_template.mp4`, md5 `67147fd5eaf43c6ecbad4e8d25a287b9`, 20.366.196 B, 1080×1920 60fps, 16,90 dtk, AAC 44,1 kHz.
- Preview 480p: `out/preview_480p_template.mp4`, md5 `be80b1c7d32f1373b9bbc1e74693a82a`.
- `inspect`: "checked 75 frames: no problems found".
- Lingkungan: CPU sepi (load 0,40), disk 57 GB kosong, cargo 1.100.1, symlink libx264 ada di kedua unit ffmpeg-sys. Binary `clip` sudah built (40 MB); build inkremental 2,8 dtk.

### 1.2 Gates (spec `fase2-gates/specs/nyolong_template.json`)

Suite **PASS 11/11 (87,8 dtk)**, hasil di `fase2-gates/results/nyolong_template-fase4step1/`. Angka IDENTIK dengan audit Fase 1:

| Gerbang | Hasil |
|---|---|
| G1 SFX sync | 11/11 SFX (template r ka-ching 0,512; decomp peak/baseline s.d. 17,83×) |
| G2 BGM + ducking | dinamis **1,83×**; diff gap/voice 2,17× |
| G3 Loudnorm | ebur128 **−14,3 LUFS**, TP −4,52 dBTP |
| G4 Dominance + A/V | 3/3; corr broadband dialog @ lag 0 = 0,954 |
| G5 Word audit | **18/31** kata dalam ±3f (band 15) |
| G6 CUT COUNT | 0 segmen hitam |
| G6b Lubang-hitam | lolos |
| G7 Frame identity | 3/3 (clip 500 vs VOD 4,79, r=0,957) |
| G8 VFX | 8/8 |
| G9 Eye-check | 12/12 probe angka + **mata manusia PASS** (contact sheet dilihat: facecam benar, caption benar, tidak ada frame hitam/strip, outro GTA VI benar) |
| G10 Outro | 5/5 |

`check_spec_consistency.py`: **11/11 COCOK** (clip.json template vs gates spec).

---

## §2 — Langkah 2: Pilot "Nenek-Nenek Horor"

### 2.1 Momen terpilih + alasan

**"Nenek-Nenek Horor" — VOD-GAMEPLAY #2 (`QSPPyA1736U`), VOD 1982,5–2002,8 (jendela awal 20,4 dtk = 1224f; akhir akustik "binatang." 2002,72 → dipangkas ke 2002,8 = 20,3 dtk konten = 1218f; + outro 240f = 1458f, 24,3 dtk total). Satu segmen kontinu, TANPA dissolve.**

- **Hook cepat:** "Anjir, seram bet itu" masuk ~2,6 dtk setelah klip mulai (frame ~236).
- **Payoff kuat:** chant "Seram. Seram..." ×9 + "itu seram banget itu nenek, Guys." + punchline "Eh, gua kira binatang."
- **Dialog HANYA suara Windah** (satu scene kontinu di toko perhiasan); subtitle game "No trouble at all, you have a nice day now." adalah teks game yang terbakar di footage (bukan subtitle kita — tidak ditambah, tidak dihitung sebagai suara Windah).
- **TIDAK butuh VFX sprite per-hit** (belum ada di template) — hanya 1 sticker + 1 SFX sting.
- **Sumber VOD lokal sudah ada** (cara Moni, 1 file utuh — tanpa download baru, tanpa `-ss`, tanpa stream terpisah).
- **Jeda dialog 5,4 dtk** (1993,4–1998,1) menguji gap-filler + ducking — dan secara visual bukan jeda mati: kamera menahan refleksi nenek di cermin sementara Windah menatap (tension beat).

**Kandidat yang ditolak:** Biliar/ditembak 01:21:41–01:22:40 (dialog terfragmentasi, di bar yang sama dengan Tawuran — terlalu dekat Tawuran 4992s); Burung tabrak 01:38:30–01:39:20 (multi-beat berantakan, berujung tembak-tembakan); HP sambil nyetir 00:34:40–00:35:37 (visual cuma nyetir, payoff lemah). Kandidat top `kandidat_momen_baru.md` (Hiu 9,5; Ngerampok Taksi 9,0) semuanya VOD #1 — TIDAK lokal, jadi tidak dipakai (tugas: utamakan VOD lokal).

**Kepemilikan TERVERIFIKASI sebelum klaim:** Todoist search "nenek" = 0, "horor" = 0, "misteri" = 6 hasil (tidak ada yang cocok — Burung Kakak Tua #2, Penilangan #7, Jembatan #10, dll.); grep semua `*/RENCANA.md` untuk jendela 00:33/1983–2005 = tidak ada klip di sana. **Momen BELUM diklaim siapa pun.**

**Visual TERVERIFIKASI dari frame VOD lokal (dilihat langsung sebelum build):** probe_1984 (cermin + tangan nenek di meja + facecam Windah), probe_1992 (refleksi nenek — gaun biru + topi lebar — di cermin), probe_1995 (gap: Windah menatap cermin), probe_2000 (wide shot: Jason + nenek duduk di kursi dekat pintu, kepala tertunduk). **Nenek BENAR-BENAR terlihat di frame** (cermin + wide shot). Facecam crop (1560,820) 360×180 terverifikasi dari probe_2000.

### 2.2 Pengukuran kata (sumber: VTT asli + akustik — BUKAN faster-whisper, BUKAN fabrikasi)

VTT `vodQSPPyA1736U.id.vtt` punya timestamp kata inline `<HH:MM:SS.mmm><c> kata</c>` (sumber yang sama dengan Nyolong). Artefak "full-line repeat" dari rolling-caption difilter (hanya kata inline-tagged + kata tunggal awal cue yang asli). Kata tanpa tag diukur onset-nya dengan burst-RMS (metode `onset_probe.py` Nyolong) dari `pilot/work/probe_nenek/nenek_window_16k.wav` (mono 16 kHz, t=0 → VOD 1982,0):

| Kata | Metode | Hasil |
|---|---|---|
| "Damn." | burst-RMS | onset VOD 1992,650 (**−1,7f vs VTT** 1992,679 — cocok) |
| Chant "Seram." ×9 | burst-RMS | 10 burst di 1998,1–1999,4; burst #1 1998,167 cocok cue-start 1998,149 (+1,1f); burst #2 1998,367 cocok tag "Seram." 1998,360 (+0,4f); burst #10 (1999,300) = onset "Ih," (tag 1999,320) → **9× "Seram."** dipakai |
| "horor." / "Anjir." / "Misteri" / "Damn." (akhir kata) | RMS decay (di bawah 25% peak, 2 frame bertahan) | 1991,15 / 1985,567 / 1989,25 / 1993,367 |
| "binatang." (akhir kata) | RMS decay | 2002,72 (RMS <0,05 bertahan dari 2002,733) → **akhir klip 2002,8** (tepat sebelum "Oke," berikutnya ~2002,83) |
| "Oke," / "nenek-nenek" ×2 / "Enggak," | — | onset RMS tidak bersih (tidak ada jeda hening sebelum kata — ambang tidak bermakna) → **dipakai cue-start VTT** (1982,519 / 1988,039 / 1989,789 / 2000,950), dicatat sebagai ambiguitas yang tidak bisa diukur, bukan ditebak |
| "itu" (setelah "Ih,") | — | onset tidak terpisah di RMS (menempel "Ih," tanpa jeda) → **digabung jadi satu entri frasa "Ih, itu"** (16,820–17,380) — frasa utuh, bukan timing fabrikasi |

Hasil: **48 kata, 16 cue** (`pilot/media/nenek_words.captions.json` + `pilot/work/nenek_words.js` — format words.js, start/end frame; `check_spec_consistency.py` memastikan 48 kata identik teks + timing frame vs captions JSON).

### 2.3 Spesifikasi klip (`pilot/clip.json`)

- **Segmen:** 1 segmen "S1" 1218f, clip_window [1982,5, 2002,8], voice_window [0,0, 20,3], vod_window_start 1982,5, fade_in=false, fade_out=false, grade sat 1,05 / con 1,03 / bri 1,0 (dari Nyolong S1).
- **Facecam:** SAMA dengan Nyolong (VOD #2 sama): crop [1560, 820, 360, 180], display [−4680, −2460, 5760, 3240], clip_rect [0, 0, 1080, 540]; torn-cut points sama, until_frame 1218.
- **Gameplay: CENTER cover-fit** — crop [537, 0, 846, 1080], display [−686, 540, 2454, 1380], clip_rect [0, 540, 1080, 1380] (BUKAN crop kiri Nyolong [350,0,845,1080] — itu akan memotong nenek di x1130–1250). Jendela tampak VOD x537–1383: cermin (x560–1020) + Jason (x780–1000) + nenek duduk (x1130–1250) semua tampak. **Trade-off tercatat:** nenek BERDIRI di counter (x1400+, close-up pembuka) terpotong — crop digeser kanan akan memotong tepi kiri cermin (visual scare utama). Keputusan: cermin menang.
- **BGM:** 1 track `bgm_detective.wav` (dari `sfx-library/bgm/`, dikonversi mp3→wav 48 kHz — format, bukan potongan), 0–20,3 dtk, duck `under_voice`, fade in/out 0,5 dtk. File: 26,75 dtk, integrated −13,3 LUFS, **99% energi di 20–200 Hz** (sub-bass drone — lihat §4.2 kenapa ini penting).
- **SFX:** 1 sting `dun_dun.wav` (dari `sfx-library/dramatis/`, 1,31 dtk, peak 1,0, pita 30–1000 Hz), frame **243**, gain −6,0 dB. Thump pertama file ada di +0,13 dtk (≈+8f) → thump mendarat di frame 251 = onset kata "seram" (bukan frame file-nya — lihat §5.5).
- **VFX:** 1 sticker "SERAM!" (gaya Nyolong: merah #E60026 di kartu putih, font 52), pop_frame 251, rot −8°, di (700, 1500), until_frame 1218. badge/cash_pop/gold_flash: null (tidak ada di klip ini).
- **Lainnya:** banner + watermark frames [48, 1218]; grain 0,05; vignette + outro sama dengan Nyolong (outro_1080p60.mp4, 240f). Master gain awal −8,6 → dikalibrasi ke **−7,8** (lihat §2.4).

### 2.4 Validasi sebelum render penuh

- `cargo test --release` (template): **11/11**.
- `clip ... timeline`: 1080×1920 @ 60fps, 1458f (24,30 dtk); SegmentScene 0..1218, OutroScene 1218..1458; BGM 0–20,3 dtk ducked; dun_dun 4,05–5,356 dtk −6,0 dB; **16 voice track** (satu per cue) + gap-filler 11,867–15,667 dtk dari VOD 1994,37 dtk; outro 20,3–24,3 dtk.
- `clip ... inspect`: **2 temuan, keduanya diperbaiki sebelum render** (lihat §5.1–5.2):
  1. `cues[0].layout: wrapped phrase exceeds caption height` — cue "Oke, tolong dikirim ya, tolong dikirim." (39 karakter, 1360px) meluber dari rect 90px → cue dipecah jadi 2 (A1 "Oke, tolong dikirim ya," + A2 "tolong dikirim.").
  2. Setelah itu `cues[2]` (cue B) juga meluber — ternyata inspect hanya melaporkan SATU kegagalan pertama per urutan frame. Semua lebar cue diukur dengan PIL (Kanit Black 72px): B 1040px, C 1270px, D 1167px, F(9×) 2194px, G 1248px, H 1170px — SEMUA di atas 1000px. **Semua cue panjang dipecah di batas frasa alami** → 16 cue (A1/A2, B1/B2, C1/C2, D1/D2, E, F1/F2/F3 @ 3×"Seram.", G1/G2, H1/H2), lebar maks ~800px. Inspect ulang: **"checked 101 frames: no problems found"**.
  3. `audio analyze` (gain −8,6): integrated **−14,8 LUFS** (di luar −14 ±0,5 — jeda 5,4 dtk tanpa suara + BGM under_voice membuat klip 0,8 LUFS lebih pelan dari Nyolong di gain sama) → master gain **−7,8** → analyze ulang: **−14,0 LUFS**, SegmentScene −13,9, peak −3,2 dBTP, 0 clipped. (Hening 21,30–22,60 + 22,90–24,30 dtk adalah ekor outro — aset yang sama dengan Nyolong, bukan cacat pilot.)
- **Smoke frame** (`clip ... frame`, 8 frame): 30, 251, 260, 700, 950, 1150, 1210, 1300 — **dilihat langsung, semua benar**: facecam + torn-cut benar; caption Reveal benar (kata aktif kuning #ffd166, sisanya putih); cermin + nenek terlihat jelas (f251/260: refleksi nenek gaun biru di cermin; f1150: wide shot nenek duduk bertopi lebar); sticker "SERAM!" pop di f260 (f251 masih mid-pop, 6 frame animasi) di posisi (700,1500) — tidak menutupi cermin/caption; banner + watermark muncul dari f48; outro GTA VI benar (f1300). Caption menutupi sebagian atas refleksi di cermin (y745–835 vs refleksi y706–1115) — layout standar, 2/3 bawah refleksi tetap terlihat.

### 2.5 Render penuh

- Perintah: `clip --spec pilot/clip.json --media-dir pilot/media render -o out/nenek_horor.mp4`
- Waktu: **358,9 dtk** (1458f → 0,246 dtk/frame; lebih cepat per-frame dari template Nyolong 0,276 — varians VM).
- File: `pilot/out/nenek_horor.mp4`, md5 **`4982f2783db77afb6116c096f133a275`**, 26.387.285 B, 1080×1920 60fps, 24,30 dtk, H.264 + AAC 44,1 kHz.
- Preview 480p: `pilot/out/preview_480p_nenek.mp4`, md5 `f57339796afa37bc769f8d1434934cb9`, 3.571.284 B, 540×960, 24,31 dtk.

### 2.6 Gates pilot (`fase2-gates/specs/nenek.json`) — 11/11 PASS ✅

Spec ditulis dari pengukuran (§2.2–2.3 + §4): SFX dun_dun (band [30,1000], dur 78f), BGM detective (band [30,200] — lihat §4.2), ducking gap [712,940]f / [11,867, 15,667] dtk (jeda 5,4 dtk), voice [0,120]f, decomp + dominance_corr windows [[0,120],[400,600]] (dialog-padat, BEBAS SFX), dominance [] (tidak ada boundary), dissolve boundaries [] (tidak ada dissolve), probes crop_final [1179,1562,81,592] / crop_src [500,800,600,1000] / resize [511,383] / points [251,700,1150] (hindari caption/sticker/banner/facecam), eye_check 12 frame, outro frames [1150,1210,1260,1350,1440], word_audit min_count 23/48 (48% — proporsi yang sama dengan Nyolong 15/31), v5_final: null (tidak ada referensi HF — lihat §4.3), v5_raw_dialog = audio sumber VOD [1982,5, 2002,8] + 4 dtk hening (alignment terverifikasi lag 0,0 ms, r=0,933), src_frame_cache = 3 frame VOD (119201/119650/120100) yang diekstrak sekali + dipakai ulang.

Hasil (run `results/nenek-fase4pilot2/`, 46,0 dtk):

| Gerbang | Hasil |
|---|---|
| G1 SFX sync | **1/1** — dun_dun template_r_f1 **0,342** (>0,3 ✓ via template) + decomp_env_r 0,961, peak/baseline **5,07×** (≥1,25 ✓ via decomp). Dua metode mengonfirmasi. (template_r_v5: null — tidak ada referensi, dicatat.) |
| G2 BGM + ducking | **ducking dinamis 3,20×** (gap gain 0,322 vs voice 0,101; target >1,15) + **diff 3,08×** (>1,0) di pita BGM [30,200]. Presence r 0,536 (informatif). |
| G3 Loudnorm | ebur128 **−14,0 LUFS** (tepat target), TP **−3,31 dBTP** (≤−1,0); loudnorm cross-check input_i −14,03 (selisih 0,03 LU — bukan outlier). |
| G4 Dominance + A/V | **1/1** — corr broadband dialog @ lag 0 (F1-vs-RAW) **r=0,903** (min 0,9 — margin tipis, lihat §5.4). Tidak ada boundary (klip 1 segmen). |
| G5 Word audit | **30/48** kata dalam ±3f (band 23/48). 18 flag = artefak metode (kata tengah kalimat, serangan lembut, chant cepat 4–12f antar kata) — pola yang sama dengan Nyolong. |
| G6 CUT COUNT | **0** segmen hitam (blackdetect default). |
| G6b Lubang-hitam | PASS — tidak ada boundary dissolve (PASS trivial by design; jaring pengaman = G6 + G9). |
| G7 Frame identity | **3/3** — vs VOD mean\|diff\| **1,93 / 1,88 / 2,10** (maks 12), r 0,996–0,997. (Cache frame VOD terbukti benar oleh gate ini sendiri.) |
| G8 VFX | **1/1** — sticker red_frac **0,163** (min 0,05 — margin 3,3×). |
| G9 Eye-check | **12/12** probe angka (full luma 80,0–124,4; game luma 57,5–140,5 — jauh di atas ambang 8) + **mata manusia PASS** (contact sheet 12 frame dilihat — §2.7). |
| G10 Outro | **5/5** — pre-outro blue 0,000 (f1150, f1210); outro blue 1,000 (f1260, f1350, f1440). |

`check_spec_consistency.py` (clip.json vs gates spec): **COCOK** — 8/8 (total_frames, segmen, SFX, BGM, sticker, dissolve [], outro_start, 48 kata identik vs words.js).

### 2.7 G9 eye-check manusia — PASS

Contact sheet 12 frame (`results/nenek-fase4pilot2/frames/eye_contact_sheet.jpg`) DILIHAT + 8 frame full-res (§2.4): facecam benar di semua frame; caption benar (kata aktif kuning, satu baris, tidak meluber); nenek terlihat di cermin (f251–f700) dan di wide shot (f1150); sticker "SERAM!" terlihat dari f260 sampai akhir konten; banner + watermark benar; outro benar; **tidak ada frame hitam, strip hitam, atau glitch**. Satu catatan: di f437 caption "Misteri" masih tampil (cue D2 linger sampai 7,289 dtk) — benar sesuai timing.

---

## §3 — Perbandingan: ClipVid vs HyperFrames (angka yang ada)

| | HyperFrames (Nyolong v5) | ClipVid template (Nyolong) | ClipVid pilot (Nenek) |
|---|---|---|---|
| Render | 695,4 dtk / 1014f (0,686 dtk/f) | 280,1 dtk / 1014f (0,276 dtk/f) | 358,9 dtk / 1458f (0,246 dtk/f) |
| Speedup | 1,00× | **2,48×** | **~2,8×** (per-frame vs HF) |
| Gates | audit manual Fase 1 | 11/11 (angka identik) | 11/11 |
| Loudness | −14,3 LUFS (v5) | −14,3 LUFS | −14,0 LUFS |

Catatan: perbandingan kecepatan memakai Nyolong HF sebagai acuan (satu-satunya render HF yang angkanya ada). Pilot tidak punya padanan HF (klip baru) — angka per-frame dipakai sebagai proksi.

---

## §4 — Generalisasi gerbang: 4 perbaikan kode (bukan pelemahan)

Suite Fase 2 ditulis untuk Nyolong — tiga asumsi Nyolong ter-hardcode di kode + satu ketergantungan pada referensi HF. Pilot mengekspos keempatnya. Masing-masing diperbaiki dengan **cara yang tidak mengubah hasil Nyolong sama sekali** (dibuktikan §4.5), dan **tidak ada ambang PASS yang dilonggarkan** (semua ambang — 0,3 / 1,25 / 1,15 / 1,0 / −14 ±0,5 / 0,9 / 12 / 0,05 — tetap sama).

### 4.1 G2: jumlah jendela ducking dinamis (hardcode 16 → dari spec)

- Masalah: `gate_bgm` me-loop `range(16)` (16 jendela × 0,5 dtk = 0–8 dtk) — benar hanya bila BGM 0–8 dtk (Nyolong: Scheming). Pilot: gap dialog di 11,867–15,667 dtk (di luar 0–8 dtk) → `gg` kosong → rasio `nan` → G2 FAIL.
- Perbaikan (`gates/audio_gates.py`): `n_win = spec["bgm"][0]["dur"] // 30` (dur dalam frame; 1 jendela = 30 frame). Nyolong: 480//30 = 16 (identik). Pilot: 1218//30 = 40 jendela (0–20,0 dtk; gap di dalamnya).
- Catatan: percobaan pertama memakai `bgm[0]["end"]` — GAGAL (KeyError 'end': entri bgm spec memakai `dur`, bukan `end`). Diperbaiki ke `dur` — dan Nyolong re-verifikasi membuktikan netral.

### 4.2 G2: pita ducking (hardcode 200–4000 Hz → dari spec `bgm[0].band`)

- Masalah: rasio diff + rasio langsung memakai pita hardcode 200–4000 Hz. BGM pilot (`bgm_detective`) **99% energinya di 20–200 Hz** (sub-bass drone; 1% di 200–1000, 0% di 1000–4000) — diukur dari file aslinya. Di pita 200–4000, BGM praktis tidak terlihat → rasio diff 0,48× (FAIL) padahal ducking aslinya kuat.
- Bukti ducking BENAR-BENAR bekerja (diukur sebelum perbaikan, dari render + raw yang sama): rasio diff di pita BGM sendiri [30,200] = **3,08×**; di [30,1000] = 2,23×; dinamis (gain template per 0,5 dtk, tanpa pita) = **3,20×**. Ketiganya konsisten — ducking nyata, bukan artefak.
- Perbaikan: kedua env memakai `blo, bhi = spec["bgm"][0]["band"]`; band spec pilot diisi **[30, 200]** (diukur dari file). Nyolong: band spec [200,4000] → angka identik (2,17×).
- Pelajaran: **pita BGM wajib diukur dari file aslinya** (seperti kata skill gates.md: "band dari template") — jangan copy-paste 200–4000.

### 4.3 Referensi HyperFrames opsional (`v5_final: null`)

- Masalah: `build_ctx` + `_decode_all` men-decode `v5_final` tanpa syarat; G1/G4/G7 memakainya. Klip baru TIDAK PUNYA render HF — tidak ada yang bisa diisi tanpa memalsukan referensi (mengisi render itu sendiri = arbiter palsu yang selalu lolos; mengisi VOD = angka vs_ref yang menyesatkan).
- Perbaikan: `v5_final` boleh `null` di spec; `build_ctx`, `_decode_all`, G1 (template_r_v5 → null bila tak ada referensi), G4 (xcorr dilewati bila tak ada v5), G7 (penengah referensi dinonaktifkan; yang menentukan hanya probe langsung vs VOD) menanganinya. Referensi yang WAJIB tetap: `vod` + `v5_raw_dialog`.
- `v5_raw_dialog` pilot = **audio sumber VOD [1982,5, 2002,8] + 4 dtk hening** (48 kHz mono wav; diekstrak dari VOD lokal dengan accurate-seek `-ss` setelah `-i`, lalu `apad` dua langkah — percobaan satu langkah `atrim+apad` menghasilkan file kosong). Ini ekuivalen metodologis dengan raw HF Nyolong (dialog-only, sumber yang sama dengan voice template). Alignment terverifikasi: xcorr lag **0,0 ms**, r=0,933 (2 dtk pertama, dengan BGM).

### 4.4 G8: hanya VFX yang dideklarasikan yang dicek

- Masalah: `gate_vfx` mengakses `cash_pop`/`badge`/`flash` tanpa syarat → KeyError bila klip tidak punya ketiganya. Pilot hanya punya sticker.
- Perbaikan: `need` + checks dibangun hanya dari key VFX yang ada di spec. Nyolong (keempatnya ada) → 8/8 identik. Pilot → 1/1 (sticker).

### 4.5 Bukti tidak ada regresi: Nyolong di-verifikasi ulang 3×

Setelah SEMUA perbaikan di atas, gates Nyolong (`specs/nyolong_template.json`) dijalankan ulang:

| Run | Hasil | Perbandingan vs Langkah 1 |
|---|---|---|
| reverify (setelah fix 4.1/4.3/4.4, sebelum fix 4.2) | 10/11 — G2 ERROR KeyError 'end' | Menangkap bug fix 4.1 percobaan pertama (dipakai `end`, harusnya `dur`). |
| reverify2 (setelah fix `dur`) | **11/11 PASS** | **Semua 11 ringkasan IDENTIK** dengan Langkah 1 (termasuk G2 1,83×). |
| reverify3 G1+G2 (setelah fix 4.2) | **2/2 PASS** | G1 + G2 **SAMA** dengan Langkah 1. |

Kesimpulan: keempat perbaikan **netral untuk Nyolong** (hasilnya byte-identik di level ringkasan) dan **memungkinkan klip baru** — generalisasi, bukan pelemahan.

---

## §5 — Temuan, pelajaran & catatan jujur

### 5.1 Caption 1 baris: cue VTT terlalu panjang untuk rect 1000px

Cue VTT alami (30–39 karakter) meluber dari rect caption [40,745,1000,90] pada font Kanit Black 72px. Solusi: pecah jadi display cue di batas frasa alami (lebar maks ~800px, diukur dengan PIL dari font aslinya). **Inspect hanya melaporkan SATU kegagalan pertama per urutan frame** — jangan iterasi satu-per-satu; ukur SEMUA lebar cue di awal (seperti yang akhirnya dilakukan). Ini pelajaran proses untuk klip berikut (dan kandidat perbaikan `inspect`: laporkan semua cue yang meluber sekaligus).

### 5.2 Kalibrasi loudness per-klip (bukan copy gain Nyolong)

Master gain −8,6 (Nyolong) menghasilkan −14,8 LUFS di pilot (0,8 LUFS terlalu pelan — jeda 5,4 dtk tanpa suara + ducking under_voice). Kalibrasi via `audio analyze` (tanpa render video) → −7,8 → **−14,0 LUFS tepat**. Aturan: JANGAN copy master gain antar klip; selalu `audio analyze` dulu.

### 5.3 Durasi SFX ≤ frame envelope template-nya

`dun_dun.wav` 1,306 dtk = 78 frame envelope (62694 sampel / 800), tapi spec awal menulis `dur: 79` (pembulatan ke atas 78,6) → G1 ERROR (corrcoef 78 vs 79). Perbaiki ke 78. Aturan: `dur` = floor(durasi_dtk × 60), bukan round.

### 5.4 G4 corr0 margin tipis (0,903 vs ambang 0,9)

Korelasi broadband dialog @ lag 0 pilot = 0,903 — lolos, tapi margin hanya 0,003 (Nyolong: 0,954). Penyebab yang mungkin: BGM detective yang keras di sub-bass ikut terhitung di korelasi broadband (Nyolong: Scheming lebih pelan). Sinkron TIDAK diragukan (lag 0,0 ms vs raw; G5 30/48; G1 template lag 0,0 ms) — tapi **awasi di klip berikut**: bila BGM-nya makin keras/bass-heavy, corr0 bisa jatuh di bawah 0,9 padahal sinkron benar. Kandidat perbaikan: hitung corr0 di pita dialog (mis. 300–3400 Hz) alih-alih broadband — dicatat, tidak diubah di pilot ini (mengubah metode di tengah audit = tidak jujur).

### 5.5 SFX sting: thump ≠ awal file

`dun_dun.wav` punya DUA thump: pertama di +0,13 dtk, kedua (peak) di +0,72 dtk. Frame SFX di spec = saat FILE mulai diputar — jadi untuk thump pertama mendarat di frame scare (251, onset "seram"), file harus mulai di frame **243** (251 − 8f). Jangan samakan "frame SFX" dengan "frame bunyi terdengar" tanpa mengukur envelope file-nya.

### 5.6 Residual dekomposisi ~43–45% adalah normal di pipeline ini

Decomp gain pilot 0,522 (vs master gain 0,407); residual dialog 0,0921 vs f1 0,2142 (43%). Nyolong: gain 0,424 (vs −8,6 dB = 0,372); residual 0,0641 vs 0,1436 (45%). Jadi voice render TIDAK pernah persis = raw × skalar (resampling 48k→44,1k→48k, fades, limiter, penanganan stereo) — residual ~45% adalah sifat pipeline, bukan cacat raw. Konsekuensinya: cek rasio-diff HANYA bermakna di pita BGM yang benar (§4.2), karena residual dialog (yang hidup di 200–4000 Hz) akan menenggelamkan BGM yang lemah di pita itu.

### 5.7 Yang TIDAK diubah / TIDAK dilakukan

- TIDAK ada ambang PASS yang dilonggarkan (semua ambang sama dengan Fase 2).
- TIDAK ada angka gates spec yang ditebak — semua dari pengukuran (VTT, burst-RMS, spektrum file, frame render).
- TIDAK ada push GitHub / simpan Drive / upload YouTube / kontak Boss (sesuai larangan tugas).
- TIDAK ada download footage terpisah; TIDAK ada sloppy-seek pada sumber (ekstraksi referensi memakai accurate-seek; VOD klip dipakai langsung oleh template).
- PRD.md + design.md TIDAK diperbarui di sesi ini (masih DRAFT — tindak lanjut §0).

---

## §6 — File & path (semua di `~/workspace/motion-klip/super-engine-rust/`)

**Langkah 1:**
- `fase4-pilot/step1-nyolong-template/out/nyolong_template.mp4` (md5 `67147fd5…`, 20.366.196 B)
- `fase4-pilot/step1-nyolong-template/out/preview_480p_template.mp4` (md5 `be80b1c7…`)
- `fase2-gates/specs/nyolong_template.json` + `fase2-gates/results/nyolong_template-fase4step1/` (gates_report.json + .md)
- Re-verifikasi: `fase2-gates/results/nyolong_template-fase4reverify/`, `...-reverify2/`, `...-reverify3/`

**Langkah 2 (pilot):**
- `fase4-pilot/pilot/clip.json` (spec render) + `fase4-pilot/pilot/media/` (VOD + Kanit + outro + watermark ×2 + grain via symlink; `bgm_detective.wav` + `dun_dun.wav` hasil konversi; `nenek_words.captions.json`)
- `fase4-pilot/pilot/work/` — `probe_nenek/` (nenek_window_16k.wav + 6 frame probe VOD + facecam_crop_check.png), `smoke_frames/` (8 frame: 30/251/260/700/950/1150/1210/1300), `nenek_words.js` (48 kata, format words.js), `nenek_raw_dialog.wav` (24,3 dtk, dialog-only + hening outro), `gate_video/` (src_01/02/03.png — cache frame VOD untuk G7)
- `fase4-pilot/pilot/out/nenek_horor.mp4` (md5 `4982f2783db77afb6116c096f133a275`, 26.387.285 B) + `out/preview_480p_nenek.mp4` (md5 `f57339796afa37bc769f8d1434934cb9`, 3.571.284 B)
- `fase2-gates/specs/nenek.json` + `fase2-gates/results/nenek-fase4pilot2/` (gates_report.json + .md + frames/eye_contact_sheet.jpg)

**Perubahan kode gerbang (terdokumentasi di komentar kode):**
- `fase2-gates/gates/audio_gates.py` — G2 `n_win` dari spec (§4.1); G2 pita dari spec (§4.2); `_decode_all` + G1 + G4 guard v5 null (§4.3)
- `fase2-gates/gates/video_gates.py` — G7 referensi opsional (§4.3); G8 VFX opsional (§4.4)
- `fase2-gates/run_gates.py` — `build_ctx` + cek referensi: v5_final opsional (§4.3)

**Laporan ini:** `fase4-pilot/LAPORAN_FASE4.md`

---

## §7 — Verdik akhir

**GO untuk lanjut ClipVid.** Template Fase 3 terbukti membangun klip BARU (bukan Nyolong) sampai tuntas — render, gates 11/11, preview, eye-check — dengan kecepatan ~2,5–2,8× HyperFrames dan kualitas yang lolos semua gerbang + mata. Suite gates kini generik untuk klip baru (4 perbaikan, semuanya terverifikasi netral atas Nyolong).

Keputusan akhir tetap Boss setelah melihat preview 480p (`pilot/out/preview_480p_nenek.mp4`). Bila Boss GO: langkah berikut yang masuk akal adalah (a) perbarui PRD.md + design.md dari hasil Fase 4 (keluar dari DRAFT), (b) klip baru berikutnya pakai template langsung (dengan checklist §5: ukur lebar cue, ukur pita BGM, kalibrasi gain via `audio analyze`), (c) bila ada klip yang butuh VFX sprite per-hit atau multi-segmen dissolve, tambah komponennya dulu baru pakai dari JSON (sesuai perintah tugas).

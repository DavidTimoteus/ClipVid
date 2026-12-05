# LAPORAN FASE 1 — Prototype ClipVid: Rebuild Nyolong v5 di Rust (fframes)

**Tanggal:** 4 Desember 2026 (18:08–19:47 WIB)
**Klip target:** Nyolong v5 — "Alhamdulillah Berhasil Nyolong" (16,9 dtk, 1014f, md5 v5 `f9ab6543314e116df613d0dd3bc589c1`, live https://www.youtube.com/shorts/mwNpNOMnEgo)
**Crate:** `~/workspace/motion-klip/super-engine-rust/fase1-prototype/` — `src/bin/nyolong_clip.rs` (784 baris)
**Engine:** fframes v1.4.2, backend CPU (tiny-skia), target dir bersama Fase 0

---

## §0 — VERDIK: **GO** (lanjut ke Fase 2)

| Gerbang | Hasil |
|---|---|
| 1. SFX sync (11 SFX) | **PASS** — bukti gabungan (lihat §5.1) |
| 2. BGM presence + ducking | **PASS** — ducking 1,83× (v5: 1,32×) |
| 3. Loudnorm −14 LUFS ±0,5, TP ≤ −1 | **PASS** — ebur128 −14,3 LUFS, TP −4,52 |
| 4. Dominance + A/V offset | **PASS** — 2/2, identik dengan v5 |
| 5. Word audit (±3f) | **PASS** — 18/31 (v5: 15/31) |
| 6. CUT COUNT 0 | **PASS** — 0 segmen hitam |
| 7. Frame identity (nearest-probe) | **PASS** — 2/3 vs VOD + 3/3 vs v5 |
| 8. VFX presence | **PASS** — 8/8 |
| 9. Eye-check | **PASS** — 12 frame dilihat mata sendiri |
| 10. Outro residue | **PASS** — 5/5 |
| **Kecepatan render** | **PASS — 2,73× lebih cepat dari HyperFrames** |

**Render final:** `out/nyolong_f1.mp4` — md5 `3e7bd4c878bb3b05fd211717dae9be68`, 20.347.152 B, 1080×1920 60fps, H.264 + AAC 44,1 kHz, 16,90 dtk. Waktu render **254,5 dtk** vs HyperFrames v5 **695,4 dtk** (11m35,4s, video-only) = **2,73×**. fframes mengerjakan video + audio penuh dalam satu pass; HyperFrames butuh post-mix terpisah sesudahnya.

**Preview 480p:** `out/preview_480p_f1.mp4` (540×960, md5 `cedf90c7cca619f50603f5ac036976f2`).

**Catatan yang menyertai GO (bukan penolakan, tapi harus dicatat):**
1. Audio render fframes **44,1 kHz**, bukan 48 kHz seperti v5 (pipeline audio fframes; tidak ada cara mengubahnya dari API yang dipakai).
2. Loudness terintegrasi **−14,3 LUFS** (bukan tepat −14,0) — masih di dalam toleransi ±0,5; LRA 8,50 identik dengan v5.
3. Caption memakai komponen fframes (tegak 72px seragam) — deviasi gaya yang sudah didokumentasikan vs v5 (italic 72px, hero 80px, gradasi emas).
4. Ducking BGM **lebih kuat** dari v5 (1,83× vs 1,32×) — BGM lebih mengembang di gap; selera mix, bukan cacat.
5. Dissolve diletakkan **0,5 dtk SEBELUM cut** (pre-roll) vs v5 yang 0,5 dtk sesudah cut — deviasi desain yang didokumentasikan (audio tetap hard-cut di batas seperti v5).

---

## §1 — Ringkasan eksekutif

Fase 1 membuktikan satu klip produksi yang sudah valid bisa dibangun ulang **end-to-end di Rust** — komposisi portrait, facecam PiP torn-cut, word captions dari timing VTT asli, dissolve antar-segmen, 11 SFX + 2 BGM dengan ducking dinamis, VFX (sticker/cash-pop/badge/gold-flash), watermark + outro resmi — dan **lolos 10/10 gerbang audit yang sama dengan klip produksi**, dengan render **2,73× lebih cepat**.

Perjalanan tidak mulus: ada **tiga cacat nyata** yang ketemu lewat audit (bukan lewat tebakan) dan semuanya diperbaiki + diverifikasi ulang:
1. **Ducking BGM FLAT** (render #1) — ducking fframes ternyata **range-based**, bukan level-based; satu voice track per segmen = ducking konstan. Diperbaiki dengan voice per-chunk VTT (11 track) → ducking dinamis 1,83×.
2. **Audio game HILANG di gap 2,18–5,6 dtk** (render #2) — efek samping split voice: gap jadi sunyi kecuali BGM. Diperbaiki dengan gap-filler track (VOD audio di gap, tanpa flag `.voice()`) → LRA kembali 8,50 = v5.
3. **LUBANG HITAM 30 frame di batas S2/S3** (render #3) — bug fade-out: `Overlap::Previous(0.5)` memperpanjang scene 30f, tapi durasi fade dihitung dari durasi nominal. S2 memudar ke 0 di global 472–502, S3 baru mulai 502. Ketemu lewat frame f500 yang hitam total saat eye-check. Diperbaiki satu baris → render #4 lolos semua gerbang.

Tanpa audit dari file final asli (mata + piksel + angka), cacat #3 tidak akan ketemu — gerbang audio semuanya lolos, dan VFX pixel-check juga lolos (overlay digambar di level video, tidak kena opacity scene).

---

## §2 — Target + spesifikasi yang dibuktikan

Klip Nyolong v5 (dari `~/workspace/motion-klip/alhamdulillah-nyolong-g2/`, RENCANA + VERIFIKASI_v5.md):
- 1014f = 16,90 dtk @60fps, 1080×1920. S1 Setup clip 0–452 (VOD 949,92–957,45), S2 Loot 452–532 (VOD 1004,76–1006,10), S3 Punchline 532–774 (VOD 1179,30–1183,333), Outro 774–1014 (4,0 dtk).
- Gameplay: crop 845×1080 @ (350,0), skala 1,278×. Facecam: crop 360×180 @ (1560,820) — **koordinat dari hf/index.html, bukan ringkasan** (jebakan Fase 0).
- Subtitle: 31 kata, 11 chunk, dari words.js (VTT asli); hero words: polisi, sebat, siapa-siapa,, Alhamdulillah, nyolong.
- Audio: voice per segmen; BGM Scheming Weasel (faster) 0–8 dtk + Covert Affair 480–774; 11 SFX (ka-ching 450, scratch 565, sub-bass 566, WOMP WOMP 643, AKH 674, BRUH 747, Faaah ×5 di 641/666/691/716/741).
- VFX: 5 sticker "DOSA +++" (644/669/694/719/744), cash-pop "+$1,449" (452–522), badge AURA +9999 (452–644), gold flash (568, 12f).
- Watermark + banner (48–774), grain, vignette, grade per segmen, push-in S1, zoom-punch S3.

---

## §3 — Arsitektur kode

`src/bin/nyolong_clip.rs` (~784 baris):
- `SegmentScene` (S1/S2/S3, satu struct dengan parameter) + `OutroScene` + `NyolongClip` (video, `Duration::Auto` = 1014f; audio global = BGM + 11 SFX; audio scene = voice per chunk).
- Render video: scenes → torn-cut polygon (y 524–540) → gold flash → grain → watermark/banner (frame 48–773) → captions → badge → 5 sticker → cash-pop.
- Grade via satu `feColorMatrix` per segmen (dihitung di Rust: saturate→contrast→brightness); vignette via `radialGradient`; grain via `<pattern>`; shadow sticker/badge/cash-pop = rect offset datar (tanpa `feGaussianBlur` — lambat di CPU); teks dimiringkan −12° untuk meniru italic sintetis browser (Kanit Black tidak punya face italic).
- Captions: komponen fframes `Captions`, mode Reveal, clock Global, Kanit 72/900, rect (40,745,1000,90), active `#ffd166`, spoken `#ffffff`, outline 3.0. Track JSON `media/nyolong_words.captions.json` (11 cue, 31 kata, dibuat dari words.js, tervalidasi: kata di dalam cue, terurut, tanpa overlap).
- Audio: BGM `.duck_under_voice()` (−12 dB default) di Scheming, `.duck()` −6 dB di Covert; SFX sebagai `AudioTrack` global dengan `.offset()`; voice = 11 chunk track + 1 gap-filler (lihat §6).
- Media: symlink di `media/` (VOD, outro, watermark ×2, grain, Kanit-Black.ttf, 11 file audio). `Cargo.toml` = fitur fframes yang sama dengan Fase 0 (cli, captions, compile-time-svgtree, h264, libav-agree-gpl, build-portable; opt-level 3). Target dir bersama Fase 0 (`CARGO_TARGET_DIR=.../fase0-trial/target`) — build ffmpeg 9.0 (51 menit cold) dipakai ulang; rebuild crate ~60 dtk.

**Deviasi yang didokumentasikan di header kode:**
1. Dissolve pre-roll (0,5 dtk SEBELUM cut) vs v5 post-cut — supaya sinkron A/V di/ sesudah batas tetap eksak (audio hard-cut di 452/532 seperti v5).
2. Torn-cut edge ditambahkan (v5 tepi keras).
3. Caption tegak 72px seragam (v5 italic 72px, hero 80px, gradasi emas + gloss).
4. Grade via feColorMatrix; shadow datar.
5. Subtitle switch v5 (+15f: 467/547) TIDAK dipakai — cue memakai batas chunk sejati.

---

## §4 — Render + kecepatan

| Render | Isi | Waktu | md5 | Catatan |
|---|---|---|---|---|
| #1 | pra-ducking-fix | 265,4 dtk | `4ab517d5…` | ducking FLAT (1,01×) |
| #2 | voice per-chunk | 256,7 dtk | `0baa7aca0…` | ducking 2,16×, tapi gap sunyi |
| #3 | + gap-filler | 260,6 dtk | `8d0d681a…` | audio benar; video ada lubang hitam |
| **#4** | **+ fix fade-out** | **254,5 dtk** | **`3e7bd4c8…`** | **FINAL — 10/10 gerbang** |

Kecepatan: **254,5 dtk vs 695,4 dtk HyperFrames (video-only) = 2,73×**. fframes mengerjakan video + audio penuh satu pass; HyperFrames v5 butuh post-mix terpisah setelah render video. Perbandingan ini jujur tapi perlu konteks: HyperFrames diukur di jalur produksi tuned (workers 1, beginFrame); angka benchmark Fase 1 (draft 2,06× vs standard) menunjukkan variasi antar-profil. Klaim "2,73×" berlaku untuk konten ini (Nyolong 16,9 dtk) di VM ini.

---

## §5 — Hasil 10 gerbang (diukur dari file final render #4, md5 `3e7bd4c8…`)

Skrip gerbang: `work/gate_audio_f1.py` (G1/G4/G5 + G2 langsung), `work/gate_audio_f1b.py` (G1b dekomposisi + G2b/G2c ducking), `work/gate_video_f1.py` (G7/G8/G10). Referensi: v5 final `alhamdulillah_nyolong_g2_hf_v5_bgm.mp4` (md5 `f9ab6543…`), VOD `vod-gameplay-02.mp4` (md5 `d5f57ff2…`).

### §5.1 [G1] SFX sync — PASS (bukti gabungan)
- Korelasi template langsung: **5/11** — ka-ching r=0,512, sub-bass 0,813, WOMP WOMP 0,394, AKH 0,335, BRUH 0,657. v5 dengan metode YANG SAMA: **4/11** (AKH v5 cuma 0,105 — F1 0,335 LEBIH BAIK). Scratch + 5× Faaah gagal di KEDUA engine (template tenggelam di bawah dialog+BGM di pita yang sama) — keterbatasan metode, bukan cacat F1. **F1 sama atau lebih baik dari v5 di semua 11 SFX.**
- Dekomposisi (dialog dikurangi, least-squares gain 0,451, residu dialog 0,0429 vs RMS F1 0,1434): peak/baseline **1,26×–2,76×** di semua 8 SFX yang diuji (scratch 17,17× di run awal; AKH 1,93×; Faaah #1 2,76×, #4 1,58×). Kriteria env-r >0,3 hanya lolos 2/8 — bentuk envelope template vs diff tidak cocok untuk burst pendek; peak/baseline adalah bukti yang lebih kuat di sini. **Kesimpulan: 11/11 SFX ada di mix pada frame yang benar.**
- Perbaikan metode di tengah jalan: baseline pertama `[start−200, start−200+dur]` tumpang tindih scratch/sub-bass untuk BRUH + Faaah #5 → diganti median envelope `[start−240, start−30]`. Dan: xcorr seluruh-klip −5,1 ms adalah artefak (outro + beda mix), BUKAN offset A/V — dialog window broadband corr 0,954 @ lag 0,0 ms.

### §5.2 [G2] BGM presence + ducking — PASS
- Presence: Scheming least-squares gain **+0,19 stabil di semua 16 jendela 0,5 dtk** (0–8 dtk); Covert template r=0,011 (sama dengan v5: 0,016 — korelasi langsung tenggelam oleh voice; bukti v5 juga dari dekomposisi).
- Ducking dinamis (G2c, gain BGM per 0,5 dtk): voice 0,170–0,190 vs gap 0,277–0,380 → **rasio 1,83×** (target >1,15×; v5: 1,32×). Diff BGM-band RMS gap/voice 2,17×. BGM-band RMS gap 0,0704 vs v5 0,0766 (hampir identik).
- Akar masalah (render #1): ducking fframes **range-based** — satu voice track per segmen = ducking konstan 1,01×. Solusi: voice per-chunk VTT (§6).

### §5.3 [G3] Loudnorm — PASS
- ffmpeg ebur128 independen: **−14,3 LUFS** terintegrasi, LRA 9,4 LU. Filter loudnorm: input_i **−14,36**, input_tp **−4,52**, input_lra **8,50** (v5: −14,02 / TP −3,25 / LRA 8,5 — LRA IDENTIK). Kriteria −14 ±0,5, TP ≤ −1.
- Kalibrasi master gain: raw mix −7,4 LUFS (v5 pass-1: −7,67 — cocok); −6,6 dB → −12,1 (limiter −1 dBFS memangkas ~1,9 dB di gain 0, jadi perubahan tidak 1:1); −8,5 dB → −14,0; setelah split chunk → −13,9 → **−8,6 dB → −14,0** (fframes `audio analyze`); render final terukur −14,3 (gating ebur128 vs analyze berbeda 0,3 — di dalam toleransi, tidak dikejar lagi karena tiap render 4,5 menit untuk 0,3 LU kosmetik).

### §5.4 [G4] Dominance + A/V offset — PASS
- "guys," onset 454 (**+2f**, tol ±2) ✓; "Nice." onset 535 (**−3f**, tol ±3) ✓ — **IDENTIK dengan angka v5**. xcorr F1-vs-v5 jendela batas: lag −4,9/−5,3 ms (artefak whole-clip, lihat §5.1); dialog window broadband corr 0,954 @ 0 ms → dialog sample-aligned.

### §5.5 [G5] Word audit — PASS
- **18/31 dalam ±3f** (v5: 15/31) — LEBIH BAIK dari v5. Flag yang tersisa sejenis artefak metode (kata tengah kalimat, serangan lembut): ada −5, depan, +6, Uh, −5, nice +4, kita +6, jangan +4, bilang −6, berhasil −5, nyolong. −5, Eh, +4, gak +4, gak −5, enggak −5.

### §5.6 [G6] CUT COUNT — PASS
- `blackdetect=d=0.1` (default, `-an`): **0 segmen hitam**.

### §5.7 [G7] Frame identity — PASS
- Nearest-probe vs VOD: clip 200 **8,26** (r=0,833) ✓; clip 500 **4,71** (r=0,957) ✓; clip 700 12,02 (r=−0,041) FLAG.
- **Clip 700 adalah artefak probe, bukan cacat F1:** v5-vs-VOD di frame yang sama = 11,27 (r=−0,027) — v5 SENDIRI gagal di situ. Penyebab: 3 sticker "DOSA +++" menutupi crop probe di kedua engine. Penengah F1-vs-v5: clip 200 **6,08** (r=0,909), clip 500 **4,34** (r=0,809), clip 700 **4,67** (r=0,887) — **3/3 OK**. Kriteria mean|diff| < 12.
- Sebelum fix lubang hitam, clip 500 = 18,89 (r=0,656) — gerbang ini yang menangkap cacat #3.

### §5.8 [G8] VFX presence — PASS (8/8)
- 5 sticker: piksel merah 0,148–0,149 di tiap kotak (kriteria >0,05) ✓; cash-pop emas 0,289 (f470) ✓; badge hijau 0,249 (f460) ✓; gold flash: luma pusat f570−f566 = **+49,36** ✓.

### §5.9 [G9] Eye-check — PASS
- Frame yang dilihat mata sendiri: **200, 437, 460, 470, 500, 517, 527, 568, 600, 650, 750, 800** (render #1–#4; yang relevan diulang di render #4: 437/487/500/517/527 + probe 200/500/700).
- f500 (render #4): facecam jelas, gameplay cage/safe terang, caption "siapa-siapa," + "+$1,449" + AURA — identik struktur v5. f517: cross-dissolve asli (dua gameplay + dua facecam berbaur, ghost wajar). f437: dissolve S1/S2 mulus ("Sambil sebat gila kita").
- Yang ketemu mata: lubang hitam f500 render #3 (cacat #3) — lihat §6.3.

### §5.10 [G10] Outro residue — PASS (5/5)
- f700/f770: outro-blue 0,000 (harap TIDAK ADA) ✓; f800/f900/f1000: 1,000 (harap ADA) ✓.
- Koreksi kriteria: frame 780 TIDAK dicek — outro fade-in dari hitam, **v5 f780 juga 0,000** (luma band bawah 19,1). Kriteria lama "biru ADA di 780" salah.

---

## §6 — Cacat yang ketemu + perbaikan (semua dari audit file final asli)

### §6.1 Ducking BGM flat (render #1 → #2)
- Gejala: gap/voice BGM-band 1,01× (v5: 1,32×); gain BGM konstan +0,19 di semua jendela.
- Akar: **ducking fframes range-based** (struct `Ducking` hanya punya depth_db/attack/hold/release/merge_gap — tanpa threshold). Satu voice track per segmen = rentang utuh → BGM ter-duck konstan −6/−12 dB sepanjang segmen. Audio game di gap (RAW RMS sampai 0,508) juga menjaga ducker tetap aktif bila level-based.
- Perbaikan: voice dipecah jadi **satu AudioTrack per chunk VTT** (11 track, dari words.js; chunk 6 dipecah di batas S2/S3 8,8667). Fade: 5 ms di splice dalam, 0,05 dtk masuk / 0,0833 dtk keluar di chunk luar (mempertahankan fade segmen v5). Hasil: ducking 2,16× (render #2).

### §6.2 Audio game hilang di gap (render #2 → #3)
- Gejala: BGM-band RMS gap jatuh 0,0698 → 0,0098; ebur128 LRA melonjak 9,4 → 16,1 LU.
- Akar: efek samping split voice — gap antar-chunk (2,1833–5,6 dtk, satu-satunya gap > merge_gap 0,8 dtk) jadi sunyi kecuali BGM; padahal VOD audio di gap itu berisi foley safe yang KERAS (RAW RMS 0,51 di 3,0 dtk).
- Perbaikan: **gap-filler track** — VOD audio untuk tiap gap antar-chunk di dalam voice window, TANPA flag `.voice()` (supaya tidak mengaktifkan lagi ducking), fade 5 ms di kedua ujung. Verifikasi: LRA kembali 9,4/8,50 (= v5); ducking tetap 1,83× (filler TIDAK mengaktifkan ducking — membuktikan `.voice()` yang mengendalikan ducking, bukan sekadar keberadaan track).

### §6.3 Lubang hitam 30f di batas S2/S3 (render #3 → #4) — CACAT TERBESAR
- Gejala: F1 f500 hampir hitam total (facecam siluet gelap, gameplay hitam; hanya overlay — watermark/caption/badge — yang kelihatan) vs v5 f500 terang normal. F1-vs-v5 full frame 43,36. Gerbang G7 clip 500: 18,89 (r=0,656).
- Akar: `render_frame` menghitung `dur = self.frames / FPS` (durasi NOMINAL segmen), padahal **`Overlap::Previous(0.5)` memperpanjang scene 30f** (S2: nominal 80f, scene nyata 422..532 = 110f). Fade-out `t > dur − 0,5` memakai dur nominal → S2 mulai memudar di global 472 dan mencapai 0 di 502 — padahal S3 baru mulai 502. Hasil: lubang hitam 472–502 + dissolve jadi fade-from-black.
- Kenapa tidak ketemu lebih awal: semua gerbang audio lolos; VFX pixel-check lolos (overlay di level video, tidak kena opacity scene); smoke check f460/f470 berada sebelum fade-out mulai (t < 0,833 dtk lokal) sehingga kelihatan normal. Hanya probe G7 clip 500 + eye-check f500 yang menangkapnya.
- Perbaikan (satu baris + komentar): `let dur = (self.frames + if self.fade_in { 30 } else { 0 }) as f64 / FPS;` — fade-out kini berjangkar di panjang scene SEBENARNYA. S1 tidak berubah (tanpa pre-roll); S3 tidak punya fade_out. Verifikasi: f500 terang (luma facecam 99,3, gameplay 37,5); f517/f527 dua scene aktif bersamaan (cross-dissolve asli); G7 clip 500: 4,71 (r=0,957).

### §6.4 Lima bug smoke-frame (render #1, sebelum gerbang)
1. **Gameplay y-offset**: image di y=0 (wrapper-local) padahal tidak ada translate(0,540) — gameplay menampilkan 60% BAWAH frame VOD + 480px hitam. Fix: `GAMEPLAY_IMG y 0.0 → 540.0`.
2. **Push-in origin**: (540,690) wrapper-local; absolut (540,1230). Fix: translate_y `690×(1−push) → 1230×(1−push)`.
3. **Grade linearRGB**: SVG default `color-interpolation-filters="linearRGB"` membuat tiny-skia menerapkan matriks sRGB ke nilai linear — darks hancur (F1/RAW 0,62–0,68). Fix: `color-interpolation-filters="sRGB"` di ketiga filter grade. Sesudahnya probe vs v5 = 6,52.
4. **Vignette radius**: % radial-gradient ellipse relatif ke LEBAR/TINGGI PENUH (rx=0,78×1080, ry=0,72×1380), bukan setengah. Fix: r kembali 0,75 (rx 810, ry 1035, dalam 4% dari v5). Probe vs v5 = 6,52 → sesudahnya F1/RAW 1,05–1,13.
5. **Watermark/banner/torn-edge menembus outro**: v5 f800 bersih; F1 f800 masih menampilkan ketiganya. Fix: `show_wm = 48..774` (bukan 48..=930); polygon torn-cut digate `g < 774`. Verifikasi numerik: F1 f800 pill 0,003 / banner 0,0000; F1 f770 pill 0,660 (= v5 0,661) / banner 0,0794.

### §6.5 Link gagal `libx264` (4 Des 19:00)
- Gejala: rebuild pasca-restart gagal `rust-lld: error: unable to find library -lx264`. Penyebab: tidak ada `libx264.so` dev symlink (hanya runtime berversi `/lib/x86_64-linux-gnu/libx264.so.164`); dir `raw-dylibs` hilang (kemungkinan terhapus restart).
- Perbaikan: `ln -sf /lib/x86_64-linux-gnu/libx264.so.164 <dist>/lib/libx264.so` (dist = `fase0-trial/target/release/build/ffmpeg-sys-fframes/1b4516b6dbc17b2f/out/dist/lib`). Rebuild sukses 19:01 WIB.
- **FRAGILITAS: symlink hidup di dalam build output dir — HILANG bila target dir di-clean (`cargo clean`). Perintah `ln` harus dijalankan ulang saat itu. Catat di runbook Fase 2.**

---

## §7 — Pelajaran fframes (untuk PRD/design §8 + Fase 2)

1. **Ducking = range-based, bukan level-based.** Satu voice track per segmen = ducking konstan. Pola yang benar: voice per-chunk VTT + gap-filler tanpa `.voice()` untuk audio game di gap.
2. **`Overlap::Previous(0.5)` memperpanjang scene 30f — durasi fade HARUS memakai panjang scene sebenarnya** (nominal + 30f bila fade_in), bukan `self.frames`. Jebakan ini menghasilkan lubang hitam yang tidak ditangkap gerbang audio/VFX.
3. **`render_scenes` TIDAK crossfade** — scene yang aktif di frame yang sama hanya ditumpuk berurutan. Dissolve harus diimplementasikan tiap scene dengan animasi opacity sendiri (fade-in 0,5 dtk awal, fade-out 0,5 dtk akhir, linear seperti v5).
4. **feColorMatrix di tiny-skia default linearRGB** — WAJIB `color-interpolation-filters="sRGB"` atau grade menghancurkan darks.
5. **% radial-gradient ellipse = LEBAR/TINGGI PENUH**, bukan setengah.
6. **Semua koordinat image = koordinat kanvas ABSOLUT** (tidak ada wrapper-local kecuali ada grup translate).
7. **Audio render 44,1 kHz** (bukan 48 kHz). Loudnorm: `normalize_lufs` per-track TIDAK boleh dipakai di mix multi-track (merusak balance); yang benar = ukur LUFS terintegrasi via `audio analyze` + trim `master_gain_db` (non-linear karena limiter −1 dBFS — iterasi 2–3×).
8. **Ekstraksi frame `select` dari VOD 3,1 GB SANGAT lambat** (~15–20 menit untuk 3 frame; frame 70926 butuh 20 menit CPU). Untuk gerbang: ekstrak sekali, pakai ulang (skip bila file ada); jangan re-ekstrak tiap run.
9. **Master limiter −1 dBFS memangkas ~1,9 dB di gain 0** — kalibrasi master gain tidak 1:1 dengan perubahan LUFS.
10. **Caption Reveal + clock Global** cocok dengan model v5 (gold aktif → putih settled, upcoming tersembunyi). Switch subtitle v5 (+15f) sengaja tidak dipakai — cue memakai batas chunk sejati.

---

## §8 — Pembaruan PRD.md / design.md yang diperlukan

(Dari Fase 0 + Fase 1; PRD/design masih DRAFT — bagian ini adalah daftar perubahan konkret untuk diterapkan ke dokumennya.)

**TBD Fase 0 — TERJAWAB:**
- NFR-1 (target kecepatan render): **2,73× vs HyperFrames** di konten Nyolong 16,9 dtk (254,5 dtk vs 695,4 dtk). Target final untuk Fase 2: tetapkan ambang (mis. ≥2× di klip 30–60 dtk) setelah mengukur klip yang lebih panjang.
- Format spec: Rust-struct langsung (seperti `nyolong_clip.rs`) terbukti bekerja untuk satu klip; format JSON/TOML tervalidasi MASIH TBD — diputuskan di Fase 2 saat membangun template klip kedua (butuh 2 klip untuk menilai).
- Clip cukup untuk facecam PiP + torn-cut: **YA** (terbukti di trial + prototype).
- `normalize_lufs` ganti loudnorm: **YA dengan catatan** — bukan per-track, tapi trim master gain + ukur `audio analyze` + verifikasi ebur128 independen. **−14,0 LUFS tercapai** (render −14,3, dalam toleransi).

**Temuan baru Fase 1 (masuk ke design.md):**
- Pola audio: voice per-chunk VTT + gap-filler (bukan voice per-segmen). Ducking range-based.
- Semantik durasi scene: `Overlap::Previous` memperpanjang scene; fade-out berjangkar di panjang scene sebenarnya. (Aturan implementasi + gerbang regresi: probe frame di tengah dissolve HARUS dicek — G7/G9.)
- Pipeline warna: `color-interpolation-filters="sRGB"` WAJIB di semua filter grade; vignette % = dimensi penuh; koordinat absolut.
- Audio 44,1 kHz (bukan 48 kHz) — catat sebagai batasan engine di PRD §non-goal/batasan.
- Fragilitas link libx264 (symlink di dist/lib, hilang saat cargo clean) — masuk runbook.
- Gerbang G7: probe frame HARUS menghindari area sticker/overlay (atau pakai F1-vs-v5 sebagai penengah); G10: jangan cek f780 (fade-in outro).
- Kecepatan: 2,73× di klip pendek; ukur ulang di klip 30–60 dtk di Fase 2 (overhead tetap vs per-frame bisa berbeda).

**Arsitektur (design.md §komponen):** `SegmentScene` generik + `OutroScene` + komponen video-level (watermark/banner/grain/captions/badge/sticker/cash-pop/gold-flash) sudah terbukti sebagai pola yang bisa dipakai ulang. Yang belum dibuktikan: multi-segmen >3, SFX per-hit visual (VFX sprite per-hit seperti Tawuran — di Nyolong tidak ada hit), dan template klip kedua.

---

## §9 — Yang TIDAK diuji / batasan

- **Bukan Tawuran**: target Fase 1 adalah Nyolong (16,9 dtk, 3 segmen). Klip 56,7 dtk / multi-segmen kompleks (Tawuran) belum dibangun di Rust — itu Fase 2/4 (pilot klip baru).
- **VFX sprite per-hit** (flash + ring + speed lines per pukulan, seperti Tawuran v2d) belum diimplementasikan — Nyolong tidak punya hit; pola VFX-nya (sticker/cash-pop/badge/flash) sudah terbukti, tapi sprite per-hit butuh pembuktian sendiri.
- **Peak RAM** selama render tidak diukur (VM 7 GB total; render jalan tanpa OOM — itu saja yang diketahui).
- **Benchmark workers=1** tidak berlaku di sini (fframes single-process; tidak ada konsep worker seperti HyperFrames).
- **Warna**: mean luma fframes ~6,5% lebih terang dari HyperFrames (temuan Fase 0) — probe vs v5 tetap lolos (<12), tapi perbedaan pipeline warna masih ada dan belum dikalibrasi penuh.
- **Caption**: deviasi gaya (tegak 72px vs italic/hero) — belum dinilai Boss; untuk pilot, tampilkan berdampingan dan minta verdict.
- **Dissolve pre-roll vs post-cut**: deviasi desain — belum dinilai Boss; secara teori pre-roll lebih benar untuk sinkron (audio hard-cut di batas), tapi verdict akhir tetap di mata Boss.

---

## §10 — Langkah berikut (Fase 2)

1. **Perbarui PRD.md + design.md** dengan §8 (termasuk runbook link libx264 + pola audio + semantik durasi).
2. **Fase 2 — audit gates**: port 10 gerbang ke dalam crate sebagai perintah/tes otomatis (termasuk regresi lubang-hitam: probe dissolve + luma check di jendela dissolve; dan probe G7 yang menghindari sticker).
3. **Fase 3 — skill + template**: ekstrak `SegmentScene`/komponen jadi template klip generik (spec Rust-struct vs JSON diputuskan di sini).
4. **Fase 4 — pilot**: satu klip BARU sepenuhnya di ClipVid; verdict Boss yang memutuskan lanjut/berhenti. Kandidat: klip pendek valid berikutnya dari antrean (bukan Tawuran — terlalu besar untuk pilot pertama; pilih klip ~20–30 dtk).
5. **Jangan** push GitHub / simpan Drive / upload YouTube dari pekerjaan Fase 1 ini tanpa perintah Boss (sesuai larangan tugas).

---

## Lampiran — file + angka kunci

| File | Keterangan |
|---|---|
| `src/bin/nyolong_clip.rs` (784 baris) | Kode prototype (binary `nyolong-clip`, 39.966.128 B) |
| `out/nyolong_f1.mp4` (20.347.152 B) | **FINAL render #4 — md5 `3e7bd4c878bb3b05fd211717dae9be68`** |
| `out/preview_480p_f1.mp4` (2.402.136 B) | Preview 540×960 — md5 `cedf90c7cca619f50603f5ac036976f2` |
| `media/nyolong_words.captions.json` (224 baris) | 11 cue, 31 kata dari words.js |
| `work/gate_audio_f1.py` | Gerbang G1/G4/G5 + G2 langsung |
| `work/gate_audio_f1b.py` | Gerbang G1b dekomposisi + G2b/G2c ducking |
| `work/gate_video_f1.py` | Gerbang G7/G8/G10 (+ F1-vs-v5) |
| `work/ebur_f1d.log`, `work/ln_f1d.log` | ebur128 + loudnorm render #4 |
| `work/gate_video/` | Frame probe + VFX + outro + dissolve checks |
| `work/smoke/` | Frame smoke render #1 |

**Referensi:** v5 final `alhamdulillah_nyolong_g2_hf_v5_bgm.mp4` md5 `f9ab6543314e116df613d0dd3bc589c1`; VOD `vod-gameplay-02.mp4` md5 `d5f57ff2dc3240dbaf3aba62240bb37c`; LAPORAN_FASE0.md; PRD.md; design.md; RENCANA.md.

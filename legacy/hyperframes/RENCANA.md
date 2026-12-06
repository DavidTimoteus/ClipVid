# RENCANA — UJI COBA HYPERFRAMES: Bugatti #12 REBUILD (ganti Remotion)

**Trial head-to-head: buktikan apakah HyperFrames bisa menggantikan Remotion untuk klip Motion Klip. Metrik utama = WAKTU RENDER (Remotion v1: render 25 mnt, total 69 mnt) + 10 gerbang yang sama.**

## §0 — Perintah Boss + perubahan momen

- **Boss 3 Des 09:46 WIB (chat Remotion): "Klip baru pakai HyperFrames"** — ganti Remotion. Momen awal: Hiu VOD-GAMEPLAY #1 (45r3OyaxvFE) 03:28:07–03:29:03.
- **Boss 3 Des 09:57 WIB: "BERHENTI DOWNLOAD, PAKAI VOD LOKAL."** Download VOD #1 format 302 SUDAH dimatikan (pid 122094 di-kill 10:00 WIB, terverifikasi mati; file partial 539.728.889 B DIBIARKAN, tidak di-resume). JANGAN download VOD apa pun lagi — ini cuma test preview.
- **Keputusan sumber (diukur, bukan ditebak):**
  1. `seg_hiu/source.webm` (VOD-GAMEPLAY #11, 12600–12690) **DITOLAK** — BUKAN momen hiu. 3 frame dicek mata sendiri (hiu_3/43/75: nyetir mobil di kota + layar map, tidak ada hiu di game); 57 cue VTT di jendela itu = Windah ranting soal "Bocil hiu" (troll chat: "Bocil hiu kering", "hiu hiu hiu") sambil nyetir. Tidak ada momen hiu yang bisa jadi klip test.
  2. Momen Hiu VOD-GAMEPLAY #1 (12454–12543) **TIDAK ADA lokal** — cuma audio251.webm + video partial. Tidak bisa dipakai tanpa download (dilarang Boss).
  3. **DIPAKAI: Bugatti #12, VOD-GAMEPLAY #12 (WnVFoAGVftc, "PERSIAPAN MERAMPOK BANK TERBESAR"), VOD 161.74–207.0 + outro = 2956f** — klip yang SAMA PERSIS dengan build Remotion v1 (gates 10/10, Boss nilai TIDAK DELAY 09:02 WIB). Ini head-to-head MURNI: momen sama, sumber sama, layout sama, subtitle sama — satu-satunya variabel = mesin render.
- **Todoist diperbarui 10:05 WIB:** task 6j6m9wp4hrX4p5jg → "Bugatti #12 REBUILD HyperFrames trial (Sye) — ganti Remotion" (Sye, uid 61622971, proyek Motion Klip 6j5J95crm528cPQ8).
- **Penamaan baru (Boss 3 Des 10:01 WIB):** VOD #N → **VOD-GAMEPLAY #N** di semua RENCANA/laporan/nama file.
- **Versi yang dibangun = v1 (TANPA SFX Patrick).** v2 Remotion menambah SFX via audio-only mix pasca-render; perbandingan render yang adil = v1 vs v1. SFX BUKAN bagian trial ini.

## §1 — Sumber 1-file (audit LOLOS, 10:07 WIB)

- `work/master.webm` = salinan `bugatti-12/work/master_dl/master.webm` (64.353.048 B, ukuran EXACT sama).
- ffprobe salinan: VP9 1280×720 60fps + Opus 48kHz, durasi 280,021 dtk, **video start_time 0.000000, audio start_time 0.000000**.
- **Audio BIT-IDENTIK** dengan opus asli (audio_251_170952.opus): max|diff| = 0,0 selama 280,014 dtk overlap penuh.
- **FFT xcorr (jendela 30 dtk, lag ±1 dtk): peak lag 0 sampel = 0,00 ms, r=1,0000** (r di lag 0 = 1,0000).
- Lip-aperture: diwarisi audit Fase 1 file yang SAMA (8/8 LOLOS, mean +1,5f) — file identik byte (ukuran sama, audio bit-identik).
- Pemetaan waktu: file frame = VOD × 60 (master mulai VOD 0). Klip mulai VOD 161.74 → file frame 9704; berakhir VOD 207.0 → 12420 (vidEnd 12421 = guard +1).

## §2 — Spesifikasi klip (SAMA PERSIS dengan Remotion v1)

- **SATU part kontinu P1, VOD 161.74–207.0 (2716f) + outro 240f = TOTAL 2956f (49,27 dtk).** Tanpa dissolve (satu jendela kontinu).
- Komposisi 1080×1920 60fps; target −14 LUFS / TP ≤ −1,0; tepat 5 hashtag di deskripsi (bukan di video): `#windahbasudara #GTAVI #windahGTAVI #motionklip #ezklip`.
- **Kata: 142 kata, 24 baris** (`work/words_12.json`, VTT `<c>` + 3 koreksi tampilan: "loat"→"load", "ggak"→"enggak", "sengajat."→"sengaja."). clipStart = round((VOD − 161.74) × 60); kata pertama "Bang," clip 6.
- **Cacat sumber (fakta, BUKAN cacat render):** white flash mulai frame 12499 (t=208.317) → klip berakhir 207.0; black blink 5f f10677–10681 (t=177.95–178.03, cut kamera game) — DIBIARKAN apa adanya.
- **Sumber longgar (mekanisme 3):** lip-vs-burst ±6–10f per kata, mean +1,5f — bawaan VOD; Boss sudah nilai TIDAK DELAY — DITERIMA.

## §3 — Layout (diukur dari file ASLI; spot-check ulang t165/t205 LOLOS)

- **Facecam:** crop 400×200@(880,346), skala 2.7, pusat (780,270). Video full-frame 1280×720 diskala 2.7 → 3456×1944, posisi left −2368 (= 8 − 880×2.7), top −934 (= 0 − 346×2.7). Spot-check: crop t165 wajah dead-center in-crop ~(290,105), mata terbuka; crop t205 wajah center ~(280,115), mulut terbuka, dagu utuh. Zona 1080×540, overflow hidden.
- **Gameplay:** jendela tampil sumber x400–963 (563×720), skala 1.9167 → 2453×1380, posisi left −767 (= −400×1.9167), top 0, zona 1080×1380 di top 540, overflow hidden. Spot-check: game t165 mobil pink tengah, tanpa hantu facecam/minimap/prompt; game t205 SUV biru tengah + mobil pink kanan, tanpa prompt "SKIP JOURNEY". Rentang aman gameplayLeft 200–487; 400 = tengah.
- **Zoom facecam 1.12× klimaks** "Mending gua enggak pakai Bugatti…" (clip 2422–2481): ramp-in 12f (2410–2422), hold, ramp-out 12f (2481–2493). Transform-origin = pusat wajah (780,270). 1.2× DITOLAK terukur (potong dagu 38px + tepi kanan 37px).
- **Push-in gameplay 1.04→1.08** hook (puncak clip 23, kembali 1.04 di clip 60), origin tengah gameplay (540,690).
- **Banner campaign** seam Y540–728 (watermark_resmi.png 1080×188), frame 48–2715. **Watermark personal** @kacaunk full-frame, frame 48–2715. Outro bebas keduanya.
- **Subtitle:** top 745, Kanit Black Italic 72 (hero 80), gloss 3-lapis, chunk ≤4 kata / akhir kalimat (≥2 kata), LINGER 60f. HERO (emas, UPPERCASE saat aktif): "Bugatinya", "Bugatti?", "Bugatti", "bug.", "bug?", "exploit.", "Mending".
- **Vignette tipis** (hanya gameplay, radial-gradient). **Grain tipis** opacity 0.05 (statis — lihat §4 deviasi).
- **Audio:** gameplay video volume 1 (ramp 3f anti-klik di frame 0, fade-out 5f di akhir part); facecam video volume 0. TANPA BGM, TANPA SFX (v1).
- **Outro:** outro_1080p60.mp4, frame 2716–2955, full-frame, audio outro utuh.

## §4 — Komposisi HyperFrames (HTML + GSAP) — keputusan implementasi

- Root: `data-composition-id="main"`, `data-duration="49.2667"`, `data-width="1080"`, `data-height="1920"`. GSAP LOKAL (`gsap.min.js`, bukan CDN — tanpa network fetch). Font `@font-face` Kanit-Black.ttf lokal, weight 900, italic disintesis (sama seperti Remotion).
- **Video window:** `data-media-start="161.733333"` (9704/60) di KEDUA video (gameplay + facecam) — jendela sumber yang SAMA, tanpa trim file.
- **Audio — KONTRAK CLI 0.10.10 (bukan skill lama):** gameplay `<video data-has-audio="true" data-volume="1" data-fade-in="0.05" data-fade-out="0.0833">`; facecam `<video muted playsinline>`. Skill lama (0329) bilang "video selalu muted + audio terpisah" — itu KONTRAK LAMA; CLI terinstal (0.10.10) + AGENTS.md scaffold mendokumentasikan `data-has-audio="true"` sebagai kontrak resmi. Dipakai kontrak CLI. (Brief awal tugas ini mengikuti skill lama; deviasi ini dicatat di sini + laporan akhir.)
- **Subtitle:** chunk = `<div>` dengan `data-start` = clipStart kata pertama/60, `data-duration` = (clipEnd kata terakhir + 60)/60 − start (LINGER otomatis via visibility runtime). Tiap kata = 2 lapis gloss bertumpuk (aktif-emas + settled-putih); GSAP: pop saat clipStart, crossfade aktif→settled 5.4f (0.09 dtk) setelah clipEnd. Kurva pop didekati keyframe GSAP (bukan rumus damped-cosine eksak Remotion — kosmetik, bukan gerbang; TIMING kata eksak).
- **Zoom/push-in:** GSAP scale pada WRAPPER (bukan dimensi video — aturan skill); transform-origin pusat wajah / tengah gameplay.
- **Deviasi kosmetik yang disadari (bukan gerbang):** weave ±1.5px DILEWATI (tak terlihat di preview 480p); grain statis (tanpa geser per-frame — di opacity 0.05 tak terlihat); kurva pop subtitle didekati, bukan rumus eksak.
- Aset di `hf/`: `master.webm` (salinan 64 MB), `outro_1080p60.mp4`, `watermark_resmi.png`, `watermark_kacaunk.png`, `grain.png`, `Kanit-Black.ttf`, `gsap.min.js`, `words.js` (digenerate dari `work/words_12.json` — chunking + hero + display text, algoritma SAMA seperti `getChunk` Remotion).

## §5 — Alur kerja + pencatatan waktu (metrik trial)

1. `npm run check` (lint + runtime + layout + motion + contrast) — WAJIB lolos sebelum render.
2. `npx hyperframes snapshot --at <detik hook/klimaks/akhir>` — lihat frame sebelum render.
3. Render: `npx hyperframes render --fps 60 --quality high --frames-cache-dir <workspace>/work/hf-cache --output out/bugatti12_hf.mp4` — **CATAT WAKTU RENDER PERSIS** (start–finish, detik).
4. Loudnorm two-pass ke −14 LUFS + ukur offset → kompensasi remux bila |offset| > 0,5f (prosedur Janji v2, TANPA re-encode).
5. Gerbang §6 di file FINAL + preview 480p → `out/preview_480p_hf.mp4`.
6. **JANGAN upload, JANGAN simpan Drive** — preview dinilai Boss dulu.

Waktu yang sudah berjalan (WIB): perintah trial 09:46 → setup selesai ~09:58 (install CLI 23 dtk, browser ensure, doctor bersih, init ~2 mnt, GSAP+font) → perintah stop-download 09:57 → download mati + seg_hiu ditolak + keputusan Bugatti ~10:05 → audit sumber LOLOS ~10:07 → RENCANA ini ~10:10. Sisa: komposisi → check → snapshot → render → loudnorm → gerbang → preview.

## §6 — Gerbang (SAMA seperti Remotion, 10 gerbang)

| # | Gerbang | Target |
|---|---|---|
| 1 | Identitas | 2956f EXACT, 1080×1920 60fps, md5 tercatat; −14 LUFS / TP ≤ −1,0 |
| 2 | Word audit | 142/142 kata tampil di waktu yang benar (VTT `<c>` + koreksi §2) |
| 3 | Lip-aperture | ≥8 kata bilabial, metode B LOLOS semua; mean lag ≈ 0 (tidak ada offset sistematis baru vs sumber +1,5f) |
| 4 | Frame-match | ≥10 titik: frame render = frame sumber (MSE rendah) |
| 5 | Onset | kata pertama "Bang," ≤2f dari clipStart 6 (burst-RMS, 3 lapis) |
| 6 | Offset final | xcorr + burst di ≥2 titik; pasca-kompensasi ≤0,5f |
| 7 | CUT count | CUT 0 (edit) — blink hitam f10677–10681 dicatat sebagai blink SUMBER, bukan CUT |
| 8 | Tepi facecam | kecerahan keempat tepi zona facecam normal (tidak ada strip hitam) |
| 9 | Mata (preview) | subtitle lengkap di f6/f20 (hook), f2422–2481 (klimaks + zoom, rambut utuh), f2715 (akhir), outro bersih 2716–2955 |
| 10 | SFX/BGM | TIDAK ADA (sesuai §3 — diverifikasi tidak ada audio tambahan) |

## §7 — Risiko + apa yang TIDAK boleh diklaim

- **Risiko utama: sinkron dua `<video>` yang sama.** HyperFrames memainkan 2 elemen video dari file yang sama (gameplay ber-audio + facecam muted). Bila runtime-nya tidak menjaga keduanya seek-locked, facecam bisa drift dari gameplay/audio — gerbang 2/3/4 akan menangkapnya. Bila drift terjadi, itu TEMUAN trial (bukan kegagalan trial) — laporkan angkanya.
- **Risiko kedua: `data-media-start` + seek VP9.** Seek ke 161.733 dtk di file VP9 280 dtk per frame render bisa lambat (keyframe jarang) — ini bisa membuat render LEBIH LAMBAT dari Remotion. Waktu render yang dicatat adalah jawabannya.
- **TIDAK BOLEH diklaim:** "sudah pasti tidak delay" (hanya Boss yang menilai); "HyperFrames lebih cepat" sebelum angka render dicatat; "kata 100% VTT" (3 koreksi tampilan §2 — jujur dicatat).
- RAM ketat (~0,9 GB tersedia saat setup): render WAJIB `--frames-cache-dir` ke workspace (`work/hf-cache`), bukan /tmp (0,5 GB bebas).

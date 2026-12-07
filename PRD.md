# PRD — ClipVid: Super Engine Rust untuk Motion Klip

- **Status:** FINAL untuk Fase 0–5c — diperbarui 5 Des 2026 dari
  LAPORAN_FASE0 + LAPORAN_FASE1 + LAPORAN_FASE2 + LAPORAN_FASE3 +
  LAPORAN_FASE4 + LAPORAN_FASE5A + LAPORAN_FASE5B +
  LAPORAN_FASE5C_TAHAP1–5 + LAPORAN_FASE5E + LAPORAN_PROMOSI_5E.
  **⭐ GO CLIPVID SEBAGAI ENGINE UTAMA — DIPUTUSKAN Boss 5 Des 23:09 WIB
  ("Udah pas, GO ClipVid", atas preview v2 Nenek).** Caption Reveal +
  gaya v5 disetujui apa adanya; mode Highlight TIDAK dipilih.
  Bagian bertanda **FINAL (Fase 0–5c)** sudah terukur dan tidak boleh
  diubah tanpa pengukuran baru; bagian **TBD** yang tersisa belum diputuskan.
- **Pemilik:** Boss (keputusan akhir) — dikerjakan Sye (+ Moni bila relevan).
- **Repo:** `DavidTimoteus/ClipVid` (di-rename dari
  `DavidTimoteus/hyperframes-motion-klip`, 4 Des 2026).
- **Dokumen pendamping:** `docs/roadmap.md` (roadmap + status fase terkini), `design.md` (arsitektur). Rencana awal 4 Des 2026 sudah usang — arsipnya di `docs/history/2026-12-04-rencana-awal.md`.

## 1. Ringkasan

ClipVid adalah **satu engine render klip berbahasa Rust** yang menggabungkan tiga
hal yang sekarang terpisah:

- **Remotion** — model komposisi + ilmu klip (scene, word timing, geometri facecam,
  aturan subtitle, gerbang audit).
- **HyperFrames** — disiplin orkestrasi (profil render, run report, fail-fast,
  metodologi benchmark).
- **fframes** — inti renderer native Rust (tanpa browser, tanpa Chrome).

Satu klip didefinisikan sebagai **satu spesifikasi bertipe** (bukan kumpulan skrip
ffmpeg lepas), di-render native, dan di-audit oleh gerbang yang sama — dari
RENCANA sampai file final.

## 2. Masalah yang diselesaikan

1. **Render lambat + bergantung browser.** Remotion ~25 menit/klip, HyperFrames
   ~18,5 menit/klip (satu kali ukur, pixel-equivalent). Keduanya lewat Chrome.
   Target kerja cepat: klip selesai < 50 menit (target 47) — render adalah
   bagian terbesarnya.
2. **Logika tersebar.** Aturan facecam, subtitle, SFX, VFX, dan gerbang audit
   hidup di skrip shell, komponen JS, dan catatan — tidak ada satu sumber kebenaran.
   Akibatnya: perbaikan diulang di tiap klip (contoh: timing SFX yang meleset
   di Tawuran v2 → v2b → v2c).
3. **Tiga engine, tiga cara kerja.** Agen harus tahu kapan pakai yang mana;
   pelajaran dari satu engine tidak otomatis pindah ke yang lain.
4. **Verifikasi pasca-render.** Gerbang sekarang (frame-match, word audit,
   loudnorm, CUT COUNT) jalan sebagai skrip terpisah sesudah render — bukan
   bagian dari engine.

## 3. Tujuan (terukur)

| # | Tujuan | Target ukur |
|---|---|---|
| G1 | Render lebih cepat dari HyperFrames di workload klip beneran | **FINAL (Fase 0/1/4, terukur):** fframes 3,32× vs HyperFrames final pada jendela 10 dtk (102,9 vs 342,0 dtk, 600f portrait); **2,73×** pada klip penuh Nyolong 16,9 dtk (254,5 vs 695,4 dtk); **2,48×** Nyolong dari template Fase 4 (280,1 vs 695,4 dtk); pilot baru Nenek-Horor **~2,8×** per-frame vs HyperFrames. Ambang ≥2× pada klip 30–60 dtk TERPENUHI di pilot (24,3 dtk, 2,8×). |
| G2 | Satu spesifikasi = satu klip | RENCANA klip → spec bertipe → render, tanpa skrip ffmpeg lepas di tengah jalan |
| G3 | Gerbang audit jadi bagian engine | **FINAL (Fase 2 + 5b):** 10 gerbang + 1 regresi (G6b) jalan sebagai suite satu perintah — lolos 10/10 atas render Fase 1; **Fase 5b: semua 11 gerbang kini native Rust (`clip gates`), fallback Python 0, parity Nyolong 463 identik + 1 toleransi, Nenek 102/102 BIT-IDENTIK, waktu suite −33%/−38%.** |
| G4 | Deterministik | Render ulang dari spec yang sama = **frame checkpoint pixel-identik + gates report identik** — **TERBUKTI di parity workspace 6 Des 2026** (Nyolong 1014/1014 frame, Nenek 1458/1458 frame, gates 11/11 identik; `work/parity/FRAME_PARITY.md`). **DIPINDAH 7 Des 2026 (keputusan Boss): modul thumbnail keluar dari ClipVid ke ThumbClip — syarat md5 thumbnail PNG kini berlaku di ThumbClip. Riwayat: jalur `clip thumbnail` native terbukti deterministik 5 Des 2026 (re-run md5 identik 9:16 `c41a6a48…` / 3:4 `fd7f9671…`).** Md5 file MP4 penuh = bonus, bukan syarat (video stream sudah terbukti bit-identik via framemd5; container/audio bisa beda — lihat `work/parity/FRAME_PARITY.md`). |
| G5 | Jalan di VM tanpa GPU | CPU backend saja; tidak ada langkah yang butuh GPU |
| G6 | Klip tetap lolos standar Boss | Spec output: 1080×1920 60fps, −14 LUFS / TP < −1 dBTP, outro 4 dtk, watermark, 5 hashtag, subtitle hanya suara Windah |

## 4. Non-goals (yang TIDAK dikerjakan ClipVid)

- **Upload YouTube** — tetap `yt_manager.py` (cek duplikat + verifikasi oar2) di luar engine. **FINAL (Q6, keputusan Boss 5 Des 13:32): upload + Drive adalah kerjaan worker, BUKAN bagian ClipVid — Fase 5d DIBATALKAN.**
- **Simpan Drive** — tetap jalur Gdrive (HANYA simpan). **FINAL (Q6): sama seperti upload — di luar ClipVid.**
- **Thumbnail set HD** — **DIPINDAH ke ThumbClip 7 Des 2026 (keputusan Boss): pipeline thumbnail BUKAN lagi bagian ClipVid.** Riwayat: GO PENUH 5 Des 21:06 WIB sebagai bagian ClipVid — native Rust (`clip thumbnail`: cutout u2net_human_seg + Real-ESRGAN x2plus + GFPGAN + compositing, via `thumbnail.json`); rebuild Kartu v4 9:16 PSNR 55,51 dB / 3:4 54,16 dB, SSIM 0,999+, audit 22/22; uji buta Boss: SETARA dengan builder Python v4.
- **Download sumber** — tetap metode Moni (1 file video+audio, tanpa `-ss`); engine
  hanya menerima file tunggal yang sudah ada.
- **Editor GUI** — bukan prioritas; preview = `strip` + `frame` + (bila ada GPU)
  jendela preview native.
- **Menggantikan Remotion/HyperFrames seketika** — **FINAL (Fase 4 + caption-fix): pilot Nenek-Horor GO (gates 11/11, ~2,8×), caption gaya v5 sudah di-port ke template (italic 12°, hero 80px, gradasi emas) + preview v2 dikirim 4 Des 22:55 — verdict Boss DIPUTUSKAN 5 Des 23:09 WIB: "Udah pas, GO ClipVid".** ⭐ ClipVid RESMI jadi engine utama; Remotion/HyperFrames jadi jalur lama (legacy).

## 5. Pengguna

| Pengguna | Kebutuhan |
|---|---|
| **Sye** (agen utama) | Build klip dari spec, baca gerbang, perbaiki dari hasil audit — tanpa tulis Rust mentah tiap klip |
| **Moni** (agen partner) | Pakai template + skill yang sama; berbagi komponen/aturan (aturan berbagi Sye↔Moni tetap berlaku) |
| **Boss** | Nonton preview 480p, kasih verdict; tidak perlu tahu Rust. Satu-satunya penilai "delay" dan kualitas VFX |

## 6. Persyaratan fungsional

### FR-01 — Spesifikasi klip bertipe

- Satu klip = satu file spec (Rust struct dan/atau JSON yang divalidasi) berisi:
  scenes, jendela VOD per scene, geometri facecam, track subtitle (referensi file
  VTT/JSON), daftar hit + frame impact, track audio (BGM per bagian + SFX),
  daftar VFX, metadata (judul/deskripsi/tag).
- Spec TIDAK BOLEH berisi angka yang ditebak: frame impact, window VOD, dan word
  timing harus berasal dari pengukuran (VTT asli / frame render) — sesuai aturan
  "data = file asli, diukur".
- Spec yang tidak valid (timing tumpang tindih, file media hilang, angka di luar
  rentang) DITOLAK sebelum render, dengan pesan yang menyebut field-nya
  (ala `CaptionTrack::parse` yang gagal di load, bukan di render).

### FR-02 — Scene + transisi

- Scene dengan durasi masing-masing; `Overlap` cross-dissolve 0,5 dtk di batas
  segmen (kecuali hard cut di batas kata — aturan yang sudah ada).
- **FINAL (Fase 1): dissolve diletakkan 0,5 dtk SEBELUM cut (pre-roll)**,
  bukan sesudah cut seperti v5 — supaya sinkron A/V di/sesudah batas tetap
  eksak (audio hard-cut di batas). Deviasi desain vs v5, belum dinilai Boss.
- **FINAL (Fase 1): `Overlap::Previous(0.5)` MEMPERPANJANG scene 30f** —
  durasi fade HARUS memakai panjang scene sebenarnya (nominal + 30f bila
  fade_in), bukan durasi nominal. Pelanggaran aturan ini menghasilkan
  lubang hitam 30f (LAPORAN_FASE1 §6.3) — ditangkap gerbang regresi G6b.
- Waktu scene bisa dialamatkan di CLI (`Intro@1.5s`, `Intro@end`) untuk cek parsial.

### FR-03 — Footage VOD + facecam

- Footage dimainkan sebagai `Clip` per jendela detik (bukan potong file):
  `Clip::new("vod.mp4", 19.2..24.7)`, dengan `.speed()/.reverse()/.looping()`.
- Facecam: komponen khusus yang menegakkan aturan yang sudah tervalidasi —
  crop dari VOD asli, **torn-cut border putih ~16–18px (bukan fade)**,
  pusat wajah di grid tengah (mata x540 portrait), batas 16:9 x≈434.
- Facecam TIDAK BOLEH menyentuh tepi frame sumber tanpa disejajarkan tepinya
  (pelajaran strip hitam Misi Epic v4).

### FR-04 — Subtitle kata-per-kata

- Track dari VTT Whisper asli → JSON word-track (`words[]` dengan `start`/`end`).
  **Dilarang memfabrikasi word timing** (membagi rata frasa) — bila tidak ada
  timing kata, tampilkan frasa utuh.
- Hanya suara Windah yang di-subtitle (teks game yang dibacakan Windah ikut;
  NPC/radio tidak).
- Gaya: mode Highlight/Karaoke/Reveal/Word + metadata per kata (mis. underline
  untuk kata hero) — komponen `Captions` fframes.
- Kartu/badge (mis. "3 VS 1") adalah elemen terpisah, bukan subtitle.

### FR-05 — Audio: BGM + SFX + voice

- Voice VOD menempel pada clip-nya (pindah bersama scene bila durasi berubah).
- **FINAL (Fase 1): ducking fframes adalah RANGE-based, bukan level-based.**
  Satu voice track per segmen = ducking konstan (flat 1,01× di render #1).
  Pola yang benar: **voice dipecah satu AudioTrack per chunk VTT** (11 track
  di Nyolong) + **gap-filler track** (audio VOD di gap antar-chunk, TANPA
  flag `.voice()`) supaya audio game di gap tidak hilang. Ducking hasil:
  1,83× (v5: 1,32×).
- BGM per bagian (hook/setup/tarung) + crossfade; `duck_under_voice` saat dialog.
- SFX (punch/kick/KO/dll.) ditempatkan pada **frame impact yang diukur**,
  dengan onset 1–2 frame LEBIH AWAL dari kontak (pelajaran Tawuran v2b/v2c:
  timing "tepat" tetap terdengar telat; onset burst = kontak).
- Per-track: gain, fade, EQ, kompresor — tanpa pass ffmpeg terpisah sebelum mix.
  **`normalize_lufs` per-track TIDAK BOLEH dipakai di mix multi-track**
  (merusak balance); yang benar = ukur LUFS terintegrasi via
  `audio analyze` + trim `master_gain_db` (non-linear karena limiter
  −1 dBFS — iterasi 2–3×) + verifikasi ebur128 independen.
- Output mix: stereo, limiter −1 dBFS, target −14 LUFS integrated, TP < −1 dBTP.
- **FINAL (Fase 0/1, DIREVISI Fase 5e): audio render fframes = 44,1 kHz di Fase 0/1
  (default `EncoderOptions`); Fase 5e mengubahnya ke 48 kHz
  (`sample_rate = 48000`, 1 field) + matriks warna Bt709 — GO Boss 5 Des 11:22,
  dipromosikan ke template hari yang sama (render Nyolong template 252,2 dtk +
  gates 11/11, ffprobe bt709 + 48000 Hz). Batasan 44,1 kHz SUDAH TIDAK BERLAKU.**

### FR-06 — VFX per hit

- Per hit: flash putih singkat (~7f) + ring tipis mengembang + speed lines —
  **tanpa teks "POW!"**, kecil + singkat (maks ~10f/hit), tidak menutupi
  wajah/subtitle/badge/banner (keputusan Boss 4 Des 12:19 atas v2c).
- Implementasi **SVG polos** (bentuk + opacity + transform), BUKAN shader —
  karena shader fframes hanya jalan di backend Skia (GPU) dan VM tidak punya GPU.
- VFX didefinisikan dari daftar frame impact di spec (satu sumber dengan SFX).

### FR-07 — Gerbang audit (bagian dari engine, bukan skrip luar)

Port dari gerbang sekarang — semuanya harus lolos sebelum file disebut final.
**FINAL (Fase 2):** 10 gerbang + 1 regresi jalan sebagai suite satu perintah
(`fase2-gates/run_gates.py`, spec JSON per klip) dan lolos 10/10 atas
render Fase 1 (`nyolong_f1.mp4`, md5 `3e7bd4c8…`).
**FINAL (Fase 5b, 5 Des 2026): semua 11 gerbang kini native Rust**
(`fase5b-gates/`, binary `clip` md5 `e8c0469b…`) — fallback Python 0,
kerja Python 0,0 dtk; parity Nyolong 463 identik + 1 toleransi
(G1 `decomp_peak` di batas pembulatan 4 desimal, Δ mentah 4,7e-06),
Nenek 102/102 BIT-IDENTIK; waktu suite −33% (Nyolong 85,6→57,5 dtk) /
−38% (Nenek 44,1→27,2 dtk); `cargo test` 42/42; fixture blackhole tetap
FAIL 7/11 (pola sama dengan Python).
**FINAL (Fase 4): 4 generalisasi gerbang (bukan pelemahan — tidak ada ambang
PASS yang dilonggarkan; Nyolong re-verifikasi 11/11 dengan ringkasan
IDENTIK 3×):** (1) G2 `n_win` dari spec (`bgm[0].dur//30`, bukan hardcode 16);
(2) G2 pita ducking dari spec (`bgm[0].band` — BGM detective 99% energi di
20–200 Hz, pita hardcode 200–4000 Hz membuatnya tidak terlihat);
(3) `v5_final` opsional (null) — klip baru tidak punya referensi HyperFrames,
cek penentu memakai VOD + raw dialog (lag 0,0 ms); (4) G8 hanya mengecek VFX
yang dideklarasikan di spec.

| Gerbang | Isi |
|---|---|
| Sinkron SFX | SFX jatuh di frame impact (peak ≤ ~1f), dibuktikan dekomposisi energi/spektral di pita yang benar — BUKAN sekadar "ada" |
| Sinkron KO | KO SFX terdengar (level di atas dialog) + di frame badan kena tanah |
| Loudnorm | Integrated −14 LUFS, TP < −1 dBTP |
| A/V offset | Offset akhir terukur (kompensasi priming codec) |
| Word audit | Kata subtitle cocok dengan VTT pada waktunya (nearest-match untuk klip non-kronologis) |
| CUT COUNT | 0 lompat waktu tak disengaja |
| **Regresi lubang-hitam (G6b, BARU Fase 2)** | **Tidak ada frame (hampir) hitam di jendela dissolve [B−30, B+30] — luma crop gameplay ≥ 12. Menangkap cacat Fase 1 §6.3 yang lolos semua gerbang lain.** |
| Frame identity | Frame non-VFX identik dengan render bersih (re-encode tidak merusak) |
| VFX presence | VFX nongol di frame impact-nya |
| Eye-check | Frame kunci dicek mata (facecam, kartu, badge, tepi) — **semi-otomatis di Fase 2: probe angka + contact sheet otomatis, verdict akhir tetap mata manusia** |
| Outro residue | 0 sisa outro di luar tempatnya |

Catatan kalibrasi dari audit manual Fase 1 (jangan diubah tanpa pengukuran):
korelasi template langsung gagal untuk SFX yang tenggelam di bawah
dialog+BGM (scratch, Faaah) — bukti yang dipakai = dekomposisi
peak/baseline ≥ 1,25×; loudnorm single-pass hanya bukti silang (bisa
outlier); probe G7 harus menghindari area sticker/overlay (penengah
referensi bila perlu); frame 780 tidak dicek di G10 (fade-in outro).

### FR-08 — CLI + pemeriksaan tanpa nonton

- Perintah setara fframes `cli`: `render`, `frame`, `strip` (contact sheet),
  `onion`, `inspect --pops`, `timeline`, `audio analyze`, `audio at`, `preview`.
- `inspect` melaporkan: media/font hilang, teks keluar kanvas, VFX/SFX yang
  tidak jatuh di impact-nya, caption overflow — dengan waktu + scene-nya.
- Preview untuk Boss tetap 480p, dikirim segera setelah render selesai.

### FR-09 — Profil render + run report

- Profil `smoke / preview / review / final` (diadopsi dari HyperFrames Fase 1).
- Setiap render menulis run report JSON: spec hash, md5 output, durasi render,
  gerbang + hasilnya, dan profil yang dipakai.
- Fail-fast: media hilang / spec tidak valid / disk < ambang = gagal cepat
  dengan pesan jelas, bukan render setengah jalan.

### FR-10 — Template + skill

- Template crate klip baru (satu perintah scaffold) + skill agen ("super-engine",
  gaya `fframes-video` tapi berisi aturan Motion Klip) — supaya agen baru bisa
  build klip dari template tanpa bimbingan.
- Skill melarang jalan pintas: tidak ada skrip shell/ffmpeg yang memotong,
  me-retime, atau meng-grade media di luar engine.

## 7. Persyaratan non-fungsional

| # | Persyaratan |
|---|---|
| NFR-1 | **Kecepatan — FINAL (Fase 0/1/4):** ~3,3× vs HyperFrames final pada jendela 10 dtk portrait 600f (102,9 vs 342,0 dtk; rentang semua kombinasi 2,2–3,7×); **2,73×** pada klip penuh Nyolong 16,9 dtk (254,5 vs 695,4 dtk); **2,48×** Nyolong dari template Fase 4 (280,1 dtk); pilot baru Nenek-Horor **~2,8×** per-frame (358,9 dtk / 1458f). Ambang ≥2× pada klip 30–60 dtk TERPENUHI (pilot 24,3 dtk, 2,8×). Dilarang menulis target dari klaim "30×" fframes (itu stress test SVG, bukan workload klip). **Fase 5b:** suite gates native −33%/−38% vs Python (bukan karena bahasa — ~90% wall suite adalah ffmpeg; tuas kecepatan = restrukturisasi ekstraksi). |
| NFR-2 | Deterministik: render ulang spec sama → frame checkpoint pixel-identik + gates report identik; md5 MP4 penuh bonus (lihat G4) |
| NFR-3 | Tanpa GPU: semua langkah wajib jalan di CPU backend (tiny-skia) di VM ini |
| NFR-4 | First build: prebuilt Skia/ffmpeg di-download sekali; bila harus compile dari source (~20 menit) itu dicatat sebagai biaya satu kali, bukan tiap render |
| NFR-5 | Versi di-pin exact + lockfile (pelajaran Fase 1 HyperFrames: `hyperframes@0.10.10` exact + `package-lock.json`) |
| NFR-6 | `render_frame` tidak boleh panic / I/O / alokasi berat per frame (aturan fframes) — data disiapkan di constructor / `OnceLock` |
| NFR-7 | Semua teks diukur dari font (`text_width`/`text_fit`), tidak ditebak |

## 8. Metrik sukses (diukur, bukan dirasa)

1. **Waktu render** klip yang sama: ClipVid vs HyperFrames (Fase 1) — menang = lebih
   cepat dengan gerbang yang sama lolosnya. **Terukur: 2,73× (Nyolong 16,9 dtk),
   3,32× (jendela Tawuran 10 dtk), 2,48× (Nyolong dari template, Fase 4),
   ~2,8× (pilot baru Nenek-Horor, per-frame).**
2. **Gerbang lolos** di prototipe (Fase 1) dan pilot (Fase 4): 10/10 gerbang §6.7.
   **Fase 1: 10/10 manual. Fase 2: 10/10 otomatis + regresi G6b. Fase 4:
   11/11 (template Nyolong + pilot Nenek, angka identik audit Fase 1).
   Fase 5b: 11/11 native Rust.**
3. **Waktu kerja total klip**: dari RENCANA sampai preview 480p — target tetap
   < 50 menit (target 47).
4. **Agen baru** bisa build klip dari template + skill tanpa bimbingan (Fase 3).
5. **Verdict Boss** atas pilot: "tidak delay" + VFX dinilai bagus (telinga/mata
   Boss = otoritas, gerbang tidak meng-override). **Status 5 Des 2026:
   preview v2 (caption gaya v5) dikirim 4 Des 22:55 — verdict DIPUTUSKAN
   5 Des 23:09 WIB: "Udah pas, GO ClipVid" (Reveal + gaya v5 disetujui).
   Uji buta thumbnail 5c: Boss "Setara, GO 5c" (5 Des 21:06 WIB) — 5c GO PENUH.
   ⭐ ClipVid RESMI jadi engine utama Motion Klip.**

## 9. Milestone (gerbang go/no-go tiap fase)

| Fase | Isi | Gerbang |
|---|---|---|
| 0 — Trial | Scaffold portrait 60fps; render `captions` + satu `Clip` VOD; ukur vs HyperFrames | Menang jelas di workload klip ATAU berhenti — **SELESAI, GO (3,32×)** |
| 1 — Prototipe | Rebuild satu klip pendek yang sudah valid, end-to-end di Rust | 10/10 gerbang + render lebih cepat — **SELESAI, GO (10/10, 2,73×)** |
| 2 — Gerbang audit | Port gerbang ke crate verifikasi | Gerbang Rust menangkap cacat yang sama dengan gerbang sekarang — **SELESAI, GO (suite 1 perintah, 10/10 + regresi G6b)** |
| 3 — Skill + template | Skill ClipVid + template crate + contoh Nyolong | Agen baru bisa build klip dari template tanpa bimbingan — **SELESAI, GO (bersyarat — LAPORAN_FASE3.md)** |
| 4 — Pilot | Satu klip baru penuh dengan ClipVid | Verdict Boss: valid → lanjut; tidak → berhenti — **SELESAI, GO (pilot Nenek-Horor: render 358,9 dtk, gates 11/11, −14,0 LUFS, ~2,8×; LAPORAN_FASE4.md; verdict preview v2 Boss DIPUTUSKAN 5 Des 23:09 WIB: "Udah pas, GO ClipVid" — ClipVid RESMI engine utama)** |
| 5a — Wrapper | Satu binary `clip`: `clip gates` + `clip thumbnail` (subprocess Python) | Output md5-identik vs Python langsung — **SELESAI, GO (binary md5 `e79ddafc…`, gates 4/4 PASS, thumbnail Kartu v4 byte-identik, `cargo test` 20/20; LAPORAN_FASE5A.md)** |
| 5b — Gates native | Port 11 gerbang ke Rust native | Verdict identik + toleransi §3.1 RENCANA — **SELESAI, GO PENUH (11/11 native, parity 463 identik + 1 toleransi / 102/102 bit-identik, `cargo test` 42/42; LAPORAN_FASE5B.md)** |
| 5c — Thumbnail native | Cutout + Real-ESRGAN + GFPGAN + compositing native, terintegrasi | SSIM ≥ 0,98 + PSNR ≥ 35 dB + audit 22/22 + uji buta Boss setara — **SELESAI, GO PENUH (Tahap 1–5 GO; rebuild Kartu v4 9:16 PSNR 55,51 dB / 3:4 54,16 dB, SSIM 0,999+, audit 22/22, zero Python; uji buta Boss "Setara, GO 5c" 5 Des 21:06 WIB; LAPORAN_FASE5C_TAHAP1–5.md)** |
| 5d — Upload native | (DIBATALKAN — Q6, keputusan Boss 5 Des 13:32: upload + Drive di luar ClipVid, kerjaan worker) | — |
| 5e — Perbaikan engine | Bt709 + 48 kHz + higiene build | Gates 11/11 + Boss setuju warna baru — **SELESAI, GO Boss 5 Des 11:22 WIB; dipromosikan ke template (LAPORAN_FASE5E.md + LAPORAN_PROMOSI_5E.md)** |

Estimasi total: ~1–2 minggu kerja fokus bila tiap gerbang lolos. **Realisasi:
Fase 0–5c selesai dalam 2 hari (4–5 Des 2026) — jauh di bawah estimasi,
karena tiap fase dijalankan agen paralel + otonom semalaman.**

## 10. Risiko

- **VM tanpa GPU** — backend Skia cepat tidak jalan; speedup riil baru ketahuan Fase 0.
- **Kurva Rust** — tim cepat di JS; mitigasi: template + skill.
- **Godaan bangun engine, bukan klip** — tiap fase di luar pengiriman klip harus
  lolos gerbang ukur atau dipotong.
- **Ekosistem muda** — fframes v1.4.2, komunitas kecil; mitigasi: pin versi exact.
- **Aturan "tanpa jalan pintas ffmpeg"** — pipeline ffmpeg sekarang harus dipetakan
  ulang ke dalam engine (pekerjaan Fase 1/2).

## 11. Keputusan yang sudah dibuat vs menunggu

**Sudah diputuskan (Boss):**
- Nama: **ClipVid**; repo: rename `hyperframes-motion-klip` → `ClipVid`.
- Mulai SETELAH Tawuran valid + upload.
- VFX baru: flash putih + ring tipis + speed lines, tanpa teks (keputusan 4 Des 12:19).
- Tetap di luar engine: upload YT, Drive, thumbnail, download sumber.
- fframes = inti Rust; Remotion = model + ilmu klip; HyperFrames = disiplin orkestrasi.

**FINAL dari Fase 0 (terukur, 4 Des 2026):**
- Target kecepatan render (NFR-1): ~3,3× vs HyperFrames final (jendela 10 dtk);
  2,73× di klip penuh 16,9 dtk (Fase 1). Ambang ≥2× di klip 30–60 dtk
  ditetapkan di Fase 2, dikonfirmasi setelah diukur di klip panjang.
- `Clip` fframes CUKUP untuk facecam PiP + torn-cut border (terbukti render + mata).
- `normalize_lufs` + `audio analyze` cukup menggantikan loudnorm ffmpeg
  untuk gerbang kita — dengan catatan: BUKAN per-track, tapi trim master
  gain + verifikasi ebur128 independen. **−14,0 LUFS tercapai** (render
  −14,3, dalam toleransi ±0,5).
- Cold build ~51 mnt (ffmpeg 9.0 dari source 2×, biaya satu kali); font
  di-resolve by family name ("Kanit", bukan "Kanit Black"); koordinat
  facecam otoritatif = (1560,820) 360×180 dalam piksel VOD.

**FINAL dari Fase 1 (terukur, 4 Des 2026):**
- Pola audio: voice per-chunk VTT + gap-filler; ducking range-based (FR-05).
- Semantik durasi scene: `Overlap::Previous` memperpanjang scene 30f;
  fade-out berjangkar di panjang scene sebenarnya (FR-02) + gerbang
  regresi G6b (FR-07).
- Pipeline warna: `color-interpolation-filters="sRGB"` WAJIB di semua filter
  grade; vignette % = dimensi penuh; koordinat gambar absolut.
- Audio 44,1 kHz (bukan 48 kHz) — batasan engine (FR-05).
- Caption: komponen fframes tegak 72px seragam (v5: italic 72px, hero
  80px, gradasi emas) — deviasi gaya yang didokumentasikan, belum dinilai Boss.
- Dissolve pre-roll (0,5 dtk sebelum cut) vs post-cut v5 — deviasi desain,
  belum dinilai Boss.
- Warna: mean luma fframes ~6,5% lebih terang dari HyperFrames (temuan
  Fase 0) — probe vs v5 tetap lolos (<12), tapi perbedaan pipeline warna
  belum dikalibrasi penuh.

**FINAL dari Fase 2 (4 Des 2026):**
- 10 gerbang + regresi G6b sebagai suite satu perintah (Python + ffmpeg,
  `fase2-gates/`); port Rust-native (`cargo test`) ditunda ke Fase 3 (opsi).
- Fragilitas link libx264: symlink di `dist/lib` HILANG bila `cargo clean`;
  perbaikan tahan-lama = skrip idempotent `scripts/ensure-libx264.sh`
  (dijalankan sebelum build bila ragu) + cadangan `~/.local/lib/libx264.so`.
  **DILARANG** memakai `.cargo/config.toml` rustflags `-L` — terbukti
  menginvalidasi fingerprint semua crate → rebuild ffmpeg 9.0 dari source
  + configure gagal (Fase 2, 4 Des ~19:50 WIB).

**FINAL dari Fase 3 (4 Des 2026):**
- Format spec = JSON tervalidasi (`clip.json`) + `ClipSpec` bertipe (lihat TBD
  yang dicoret di bawah — diputuskan di Fase 3).
- Template crate + skill "super-engine" selesai; agen baru bisa build dari
  template (smoke render 420f pixel-identik dengan render Fase 1).
- 5 kesalahan data di spec gates Fase 2 ditemukan + diperbaiki (frame SFX
  Faaah = frame sticker − 3f); suite re-run 11/11 PASS.

**FINAL dari Fase 4 — Pilot (4 Des 2026, LAPORAN_FASE4.md):**
- Template terbukti di klip BARU "Nenek-Nenek Horor" (VOD #2, 20,3 dtk konten,
  1458f): render 358,9 dtk (~2,8× per-frame vs HyperFrames), gates **11/11
  PASS** (ducking dinamis 3,20×; −14,0 LUFS tepat; word 30/48; G4 corr 0,903
  — margin tipis 0,003, awasi di klip berikut); eye-check manusia PASS.
- Langkah 1 (syarat GO Fase 3): render Nyolong penuh dari template 280,1 dtk
  (**2,48×**), gates 11/11 angka IDENTIK audit Fase 1.
- **4 generalisasi gerbang** (bukan pelemahan — ambang PASS tidak dilonggarkan;
  Nyolong re-verifikasi 11/11 ringkasan IDENTIK 3×): G2 `n_win` dari spec;
  G2 pita ducking dari spec; `v5_final` opsional (null); G8 hanya VFX yang
  dideklarasikan. Disampaikan ke Moni 5 Des 21:11 WIB (bersama hasil 5c).
- Pelajaran proses: ukur SEMUA lebar cue di awal (inspect hanya lapor 1
  kegagalan pertama); jangan copy master gain antar klip (kalibrasi via
  `audio analyze`); `dur` SFX = floor(dtk × 60); frame SFX ≠ frame bunyi
  terdengar (ukur envelope file).

**FINAL dari Fase 5a — Wrapper (5 Des 2026, LAPORAN_FASE5A.md):**
- Satu binary `clip` (md5 `e79ddafc…`, 29.464.136 B) untuk render +
  `clip gates` + `clip thumbnail`; `clip upload`/`clip drive-save` TIDAK
  dibangun (Q6). Gates 4/4 PASS (langsung vs wrapper, satu-satunya beda =
  `elapsed_s` + path evidence G9); thumbnail Kartu v4 via wrapper
  byte-identik (md5 `2e7ad1e5…` / `d4d30bdb…`); `cargo test` 20/20.
- `thumbnail.json` diperkenalkan (nama field dari kode, bukan `FACE_T`).
- Upscale di-5a sengaja pinned artifact (GFPGAN non-deterministik) —
  jalur fixed-noise jadi kerja 5c.

**FINAL dari Fase 5b — Gates native (5 Des 2026, LAPORAN_FASE5B.md):**
- Semua 11 gerbang native Rust, fallback 0, kerja Python 0,0 dtk; binary
  md5 `e8c0469b…` (30.129.568 B). Parity: Nyolong 463 identik + 1 toleransi
  (G1 `decomp_peak` Δ mentah 4,7e-06, batas presisi f32/f64); Nenek 102/102
  BIT-IDENTIK; fixture blackhole FAIL 7/11 (pola sama); waktu −33%/−38%;
  `cargo test` 42/42. Satu-satunya angka tak bit-identik = batas pembulatan,
  verdict identik — tidak perlu perbaikan.
- Pelajaran: ~90% wall suite adalah ffmpeg, bukan Python — port ke Rust
  TIDAK mempercepat suite secara material; tuas kecepatan = restrukturisasi
  ekstraksi (27 invokasi → gabungan).

**FINAL dari Fase 5c — Thumbnail native (5 Des 2026,
LAPORAN_FASE5C_TAHAP1–5.md) — GO PENUH, uji buta Boss "Setara" 5 Des 21:06 WIB:**
- Tahap 1 (cutout): u2net → Rust, IoU 1,000000 3/3, mean|diff| ≤ 0,016;
  drift Lanczos = seluruh selisih (port setia Pillow `Resample.c` → resize
  0 piksel beda); GFPGAN fixed-noise TERBUKTI bit-identik (default PSNR
  56,31 dB antar-run); `ort` 1.16.3 di-YANK dari crates.io — di-vendor dari
  arsip resmi (SHA-256 `889dca4c…`).
- Tahap 2 (upscale): Real-ESRGAN x2plus → ONNX dari .pth resmi (SHA-256
  `7be9134a…`, opset 14); parity ONNX-vs-torch PSNR u8 98,00–∞ dB; port Rust
  PSNR 92,23 dB vs torch (gerbang ≥ 60 dB); ORT 1,4–3,3× lebih cepat, RAM ~½.
- Tahap 3 (compositing): rebuild Kartu v4 9:16 + 3:4 **BIT-IDENTIK** vs builder
  Python (SSIM 1,000000, PSNR inf, 0 piksel beda, audit 22/22); resize RGBA
  PIL = premultiplied; teks 0 selisih (8/8 string); PCG64 bit-identik numpy.
- Tahap 4 (GFPGAN): 3 model ONNX dari .pth resmi (SHA-256 `2caa3b37…` /
  `805e23f7…` / `ee0b3149…`); port Rust PSNR 71,93–73,83 dB di wajah aligned
  512 (gerbang ≥ 60 dB); mask IoU ≥ 0,999981; `weight=0.5` NO-OP terbukti;
  **gerbang PSNR WAJIB diukur di wajah aligned 512, bukan paste-back**
  (paste-back default-vs-default 64,81 dB lolos karena noise terencerkan).
- Tahap 5 (integrasi): satu perintah `clip thumbnail` pipeline Rust
  end-to-end, 0 proses Python (sabotase python=/bin/false → exit 0);
  rebuild Kartu v4 9:16 PSNR 55,51 dB / SSIM 0,999431 + 3:4 PSNR 54,16 dB /
  SSIM 0,999240, audit 22/22, determinisme md5 identik; `cargo test`
  73/73 + wrapper 20/20. **Koreksi penting: model cutout produksi =
  `u2net_human_seg`, BUKAN `u2net` (Tahap 1 mem-port model yang salah —
  IoU 0,88 vs 1,0); RGB cutout produksi premultiplied; bug laten Tahap 4
  di paste-back GFPGAN diperbaiki (E2E 38,95 → 71,57 dB).**
- Jujur: end-to-end TIDAK bit-identik (54–55 dB, dalam prediksi SPEC A4
  40–65 dB; selisih terkurung zona facecam, max|diff| 16/22); 16:9 belum
  diuji (v4 16:9 tidak ada); satu wajah saja (fail-fast bila
  `n_faces_detected != 1`).

**FINAL dari Fase 5e (5 Des 2026, LAPORAN_FASE5E.md + LAPORAN_PROMOSI_5E.md):**
- L1+L2: `color_matrix = Bt709` + `sample_rate = 48000`; gates 11/11 lolos;
  binary template 40.338.680 → 29.244.232 B (−27,5%, LTO tetap mati);
  GO Boss 5 Des 11:22 WIB ("Warna baru sama/lebih baik"); dipromosikan ke
  template. L4 GAGAL (di-revert), L5 tidak dikerjakan — keduanya ditutup.
- Catatan jujur: ekspektasi "G7 vs_vod membaik" TIDAK terbukti (Δ≤0,15) —
  yang berubah hanyalah tag warna; keputusan Boss dari frame SBS yang
  dilihatnya sendiri. `fase5e/Cargo.toml` masih memuat `lto="fat"` hidup —
  template TIDAK mengikuti (LTO tetap mati).

**Keputusan Boss atas pertanyaan Fase 5 §8 (RENCANA §8 — dijawab semua):**
- **Q1 — Bungkus (5a).** Wrapper dulu, bukan native penuh sekaligus.
- **Q2 — Usahakan sama persis.** Target bit-identik (untuk 5a terpenuhi by
  construction; untuk 5b toleransi §3.1 hanya lantai minimum).
- **Q3 — Tetap pakai GFPGAN**, kecuali ada alternatif yang JAUH lebih baik
  (butuh bukti uji buta). **Terjawab penuh oleh 5c: GFPGAN native + uji
  buta Boss setara.**
- **Q4 — Model ONNX komunitas BOLEH** (SHA-256 tercatat). **Praktik 5c:
  export-sendiri dari .pth resmi yang dipakai (RE/GFPGAN/RetinaFace/
  ParseNet tidak ada rilis ONNX resmi); izin komunitas tetap berlaku
  bila dibutuhkan.**
- **Q5 — `ort` yang stabil 1.16.3**, bukan RC. **Catatan: 1.16.3 ternyata
  di-YANK dari crates.io — dipertahankan via vendoring arsip resmi.**
- **Q6 — Upload + Drive DI LUAR ClipVid** (kerjaan worker). **Fase 5a =
  hanya `clip gates` + `clip thumbnail`; Fase 5d DIBATALKAN.**
- **Q7 — Bt709 disetujui** (GO 5e, 5 Des 11:22 WIB).

**Menunggu (TBD — jangan diputuskan sekarang):**
- ~~Bentuk akhir format spec (Rust struct murni vs JSON yang divalidasi)~~ —
  **FINAL (Fase 3, 4 Des 2026): JSON tervalidasi (`clip.json`)** — di-parse
  ke `ClipSpec` bertipe + validasi di load; Rust struct hanya untuk
  komponen kustom. Dibuktikan port Nyolong penuh (784 baris → data +
  builder generik); alasan + risiko di
  `fase3-skill/references/spec-format.md`. (Dulu: Rust-struct terbukti
  untuk satu klip; JSON diputuskan di Fase 3.)
- ~~Kalibrasi penuh pipeline warna fframes vs HyperFrames (selisih ~6,5% luma)~~ —
  **FINAL (Fase 5e): mekanisme Δ2,7 ditemukan (decode BT.709, encode default
  BT.601 + tag smpte170m) + diperbaiki (`color_matrix = Bt709`); GO Boss
  5 Des 11:22 WIB. Catatan jujur: "vs_vod membaik" TIDAK terbukti (Δ≤0,15).**
- ~~Verdict Boss atas deviasi gaya caption (tegak 72px) dan dissolve pre-roll~~ —
  **gaya caption v5 SUDAH di-port ke template** (italic 12°, hero 80px
  UPPERCASE, gradasi emas + gloss 3 lapis, stroke 6–7px; `render_captions_v5()`;
  pilot v2 re-render + gates 11/11; SBS f251/f450 dilihat) + preview v2
  dikirim 4 Des 22:55 — **verdict Boss DIPUTUSKAN 5 Des 23:09 WIB:
  "Udah pas, GO ClipVid" (caption Reveal + gaya v5 disetujui apa adanya).**
  Dissolve pre-roll tetap deviasi desain vs v5 (belum dinilai Boss secara terpisah).
- VFX sprite per-hit (flash + ring + speed lines per pukulan, seperti
  Tawuran v2d) — belum diimplementasikan di Rust (Nyolong tidak punya hit;
  pilot Nenek sengaja dipilih yang tidak butuh itu).
- **⭐ GO ClipVid sebagai engine utama — DIPUTUSKAN Boss 5 Des 23:09 WIB
  ("Udah pas, GO ClipVid"). ClipVid RESMI jadi engine utama Motion Klip
  untuk klip baru ke depan; Remotion/HyperFrames jadi jalur lama (legacy)
  — tetap tercatat di dokumen ini, tidak dihapus.** Semua fase teknis
  (0–5c + 5e) GO; uji buta thumbnail Boss "Setara" (5 Des 21:06 WIB).
- Mode caption Reveal vs Highlight untuk pilot (v5 = Highlight, pilot =
  Reveal) — **TERJAWAB 5 Des 23:09 WIB: tetap Reveal** (ganti ke Highlight
  TIDAK dipilih; ganti = 1 field spec + re-render, bila suatu saat diminta).
- Thumbnail native 16:9 belum diuji (v4 16:9 Kartu tidak ada); multi-wajah /
  tanpa wajah belum ditangani (fail-fast `n_faces_detected != 1`).
- Nasib `ort` 1.16.3 yang di-yank bila vendor bermasalah; provenance ONNX
  komunitas vs export-sendiri (5c memakai export-sendiri; izin komunitas
  Q4 tetap berlaku).

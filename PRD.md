# PRD — ClipVid: Super Engine Rust untuk Motion Klip

- **Status:** DRAFT — ditulis 4 Des 2026, finalisasi setelah Fase 0 (trial fframes).
  Bagian bertanda **TBD (Fase 0)** belum diputuskan dan TIDAK BOLEH dianggap final.
- **Pemilik:** Boss (keputusan akhir) — dikerjakan Sye (+ Moni bila relevan).
- **Repo:** `DavidTimoteus/ClipVid` (sekarang masih bernama
  `DavidTimoteus/hyperframes-motion-klip`, diganti nama saat kerja dimulai).
- **Dokumen pendamping:** `RENCANA.md` (roadmap + gerbang), `design.md` (arsitektur).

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
| G1 | Render lebih cepat dari HyperFrames di workload klip beneran | Waktu render klip yang sama < waktu HyperFrames (diukur Fase 0/1, bukan klaim) |
| G2 | Satu spesifikasi = satu klip | RENCANA klip → spec bertipe → render, tanpa skrip ffmpeg lepas di tengah jalan |
| G3 | Gerbang audit jadi bagian engine | Semua gerbang sekarang (lihat §6.7) lolos dari dalam engine, bukan skrip luar |
| G4 | Deterministik | Render ulang dari spec yang sama = byte-identik (md5 sama), seperti yang sudah berlaku untuk thumbnail PNG |
| G5 | Jalan di VM tanpa GPU | CPU backend saja; tidak ada langkah yang butuh GPU |
| G6 | Klip tetap lolos standar Boss | Spec output: 1080×1920 60fps, −14 LUFS / TP < −1 dBTP, outro 4 dtk, watermark, 5 hashtag, subtitle hanya suara Windah |

## 4. Non-goals (yang TIDAK dikerjakan ClipVid)

- **Upload YouTube** — tetap `yt_manager.py` (cek duplikat + verifikasi oar2) di luar engine.
- **Simpan Drive** — tetap jalur Gdrive (HANYA simpan).
- **Thumbnail set HD** — tetap pipeline Real-ESRGAN + GFPGAN di luar engine.
- **Download sumber** — tetap metode Moni (1 file video+audio, tanpa `-ss`); engine
  hanya menerima file tunggal yang sudah ada.
- **Editor GUI** — bukan prioritas; preview = `strip` + `frame` + (bila ada GPU)
  jendela preview native.
- **Menggantikan Remotion/HyperFrames seketika** — migrasi hanya bila pilot (Fase 4)
  divalidasi Boss. Sampai saat itu keduanya tetap jalan.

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
- BGM per bagian (hook/setup/tarung) + crossfade; `duck_under_voice` saat dialog.
- SFX (punch/kick/KO/dll.) ditempatkan pada **frame impact yang diukur**,
  dengan onset 1–2 frame LEBIH AWAL dari kontak (pelajaran Tawuran v2b/v2c:
  timing "tepat" tetap terdengar telat; onset burst = kontak).
- Per-track: gain, fade, EQ, kompresor, `normalize_lufs` — tanpa pass ffmpeg
  terpisah sebelum mix.
- Output mix: stereo, limiter −1 dBFS, target −14 LUFS integrated, TP < −1 dBTP.

### FR-06 — VFX per hit

- Per hit: flash putih singkat (~7f) + ring tipis mengembang + speed lines —
  **tanpa teks "POW!"**, kecil + singkat (maks ~10f/hit), tidak menutupi
  wajah/subtitle/badge/banner (keputusan Boss 4 Des 12:19 atas v2c).
- Implementasi **SVG polos** (bentuk + opacity + transform), BUKAN shader —
  karena shader fframes hanya jalan di backend Skia (GPU) dan VM tidak punya GPU.
- VFX didefinisikan dari daftar frame impact di spec (satu sumber dengan SFX).

### FR-07 — Gerbang audit (bagian dari engine, bukan skrip luar)

Port dari gerbang sekarang — semuanya harus lolos sebelum file disebut final:

| Gerbang | Isi |
|---|---|
| Sinkron SFX | SFX jatuh di frame impact (peak ≤ ~1f), dibuktikan dekomposisi energi/spektral di pita yang benar — BUKAN sekadar "ada" |
| Sinkron KO | KO SFX terdengar (level di atas dialog) + di frame badan kena tanah |
| Loudnorm | Integrated −14 LUFS, TP < −1 dBTP |
| A/V offset | Offset akhir terukur (kompensasi priming codec) |
| Word audit | Kata subtitle cocok dengan VTT pada waktunya (nearest-match untuk klip non-kronologis) |
| CUT COUNT | 0 lompat waktu tak disengaja |
| Frame identity | Frame non-VFX identik dengan render bersih (re-encode tidak merusak) |
| VFX presence | VFX nongol di frame impact-nya |
| Eye-check | Frame kunci dicek mata (facecam, kartu, badge, tepi) |
| Outro residue | 0 sisa outro di luar tempatnya |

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
| NFR-1 | **Kecepatan (TBD Fase 0):** angka target render ditetapkan SETELAH trial — dilarang menulis target dari klaim "30x" fframes (itu stress test SVG, bukan workload klip) |
| NFR-2 | Deterministik: render ulang spec sama → md5 sama (kecuali metadata waktu yang eksplisit) |
| NFR-3 | Tanpa GPU: semua langkah wajib jalan di CPU backend (tiny-skia) di VM ini |
| NFR-4 | First build: prebuilt Skia/ffmpeg di-download sekali; bila harus compile dari source (~20 menit) itu dicatat sebagai biaya satu kali, bukan tiap render |
| NFR-5 | Versi di-pin exact + lockfile (pelajaran Fase 1 HyperFrames: `hyperframes@0.10.10` exact + `package-lock.json`) |
| NFR-6 | `render_frame` tidak boleh panic / I/O / alokasi berat per frame (aturan fframes) — data disiapkan di constructor / `OnceLock` |
| NFR-7 | Semua teks diukur dari font (`text_width`/`text_fit`), tidak ditebak |

## 8. Metrik sukses (diukur, bukan dirasa)

1. **Waktu render** klip yang sama: ClipVid vs HyperFrames (Fase 1) — menang = lebih
   cepat dengan gerbang yang sama lolosnya.
2. **Gerbang lolos** di prototipe (Fase 1) dan pilot (Fase 4): 10/10 gerbang §6.7.
3. **Waktu kerja total klip**: dari RENCANA sampai preview 480p — target tetap
   < 50 menit (target 47).
4. **Agen baru** bisa build klip dari template + skill tanpa bimbingan (Fase 3).
5. **Verdict Boss** atas pilot: "tidak delay" + VFX dinilai bagus (telinga/mata
   Boss = otoritas, gerbang tidak meng-override).

## 9. Milestone (gerbang go/no-go tiap fase)

| Fase | Isi | Gerbang |
|---|---|---|
| 0 — Trial | Scaffold portrait 60fps; render `captions` + satu `Clip` VOD; ukur vs HyperFrames | Menang jelas di workload klip ATAU berhenti |
| 1 — Prototipe | Rebuild satu klip pendek yang sudah valid, end-to-end di Rust | 10/10 gerbang + render lebih cepat |
| 2 — Gerbang audit | Port gerbang ke crate verifikasi | Gerbang Rust menangkap cacat yang sama dengan gerbang sekarang |
| 3 — Skill + template | Skill "super-engine" + template crate + generator RENCANA→spec | Agen baru build tanpa bimbingan |
| 4 — Pilot | Satu klip baru penuh dengan ClipVid | Verdict Boss: valid → lanjut; tidak → berhenti |

Estimasi total: ~1–2 minggu kerja fokus bila tiap gerbang lolos.

## 10. Risiko

- **VM tanpa GPU** — backend Skia cepat tidak jalan; speedup riil baru ketahuan Fase 0.
- **Kurva Rust** — tim cepat di JS; mitigasi: template + skill.
- **Godaan bangun engine, bukan klip** — tiap fase di luar pengiriman klip harus
  lolos gerbang ukur atau dipotong.
- **Ekosistem muda** — fframes v1.4.2, komunitas kecil; mitigasi: pin versi exact.
- **Aturan "tanpa jalan pintas ffmpeg"** — pipeline ffmpeg sekarang harus dipetakan
  ulang ke dalam engine (pekerjaan Fase 1/2).

## 11. Keputusan yang sudah dibuat vs menunggu Fase 0

**Sudah diputuskan (Boss):**
- Nama: **ClipVid**; repo: rename `hyperframes-motion-klip` → `ClipVid`.
- Mulai SETELAH Tawuran valid + upload.
- VFX baru: flash putih + ring tipis + speed lines, tanpa teks (keputusan 4 Des 12:19).
- Tetap di luar engine: upload YT, Drive, thumbnail, download sumber.
- fframes = inti Rust; Remotion = model + ilmu klip; HyperFrames = disiplin orkestrasi.

**Menunggu Fase 0 (TBD — jangan diputuskan sekarang):**
- Target angka kecepatan render (NFR-1).
- Apakah `Clip` fframes cukup untuk facecam PiP + torn-cut border, atau perlu
  komponen gambar kustom.
- Apakah `normalize_lufs` + `audio analyze` cukup menggantikan loudnorm ffmpeg
  untuk gerbang kita, atau perlu pass tambahan.
- Bentuk akhir format spec (Rust struct murni vs JSON yang divalidasi).

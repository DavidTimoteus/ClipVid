# design.md — ClipVid: Arsitektur Super Engine Rust

- **Status:** DRAFT — ditulis 4 Des 2026, finalisasi setelah Fase 0.
  Bagian bertanda **TBD (Fase 0)** belum diputuskan.
- **Dokumen pendamping:** `PRD.md` (persyaratan), `RENCANA.md` (roadmap + gerbang).
- **Basis yang diverifikasi:** fframes v1.4.2 (`skills/fframes-video` +
  `references/api.md`, `audio.md`, `captions.md` di `~/workspace/fframes-analysis/`),
  audit HyperFrames Fase 1, dan aturan Motion Klip yang sudah tervalidasi.

## 1. Gambaran arsitektur

Satu klip mengalir lewat satu jalur — tidak ada skrip ffmpeg lepas di tengah:

```
RENCANA.md (bahasa manusia)
    │  generator (Fase 3) / tulis tangan (Fase 1)
    ▼
clip.spec (Rust struct / JSON tervalidasi) ──► media/ (VOD 1 file, VTT, SFX, BGM, font)
    │
    ▼
┌─────────────────────────────────────────────────────────────┐
│ ClipVid crate (di atas fframes)                             │
│                                                             │
│  Video impl: scenes → render_frame(frame) -> Svgr           │
│    ├─ Facecam      (Clip VOD + torn-cut border + grid)      │
│    ├─ WordCaptions (Captions + word-track JSON)              │
│    ├─ HitVfx       (flash + ring + speed lines, SVG polos)  │
│    ├─ Cards/Badges (teks + bentuk statis, di-cache)         │
│    └─ Outro        (4 dtk, file outro)                      │
│  audio(): AudioMap — voice VOD + BGM 3 bagian + SFX         │
│        di frame impact (onset 1–2f lebih awal)              │
└─────────────────────────────────────────────────────────────┘
    │  fframes core: tiny-skia (CPU) render → libav encode
    ▼
final.mp4 (1080×1920 60fps) + run report JSON
    │
    ▼
┌─────────────────────────────────────────────────────────────┐
│ Verifikasi (crate terpisah, bagian dari engine)             │
│  Previewer::render_inspected + audio analyze + diff PNG     │
│  → 10 gerbang PRD §6.7 (SFX sync, KO, loudnorm, offset,     │
│     word audit, CUT COUNT, frame identity, VFX, eye, outro)│
└─────────────────────────────────────────────────────────────┘
    │  lolos → preview 480p → Boss
    ▼
(luar engine) thumbnail set → Drive (HANYA simpan) → upload YT
```

Prinsip: **engine hanya menerima file tunggal + spec, dan mengeluarkan file final
+ laporan gerbang.** Semua yang di luar itu (download, thumbnail, Drive, upload)
tetap di luar — lihat PRD §4.

## 2. Layout repo (target akhir)

```
ClipVid/                          # rename dari hyperframes-motion-klip
├── PRD.md  design.md  RENCANA.md # dokumen ini (hidup di repo, bukan cuma lokal)
├── Cargo.toml                    # workspace
├── Cargo.lock
├── crates/
│   ├── clipvid/                  # Video impl + komponen klip (Facecam, Captions, HitVfx)
│   ├── clipvid-spec/             # definisi spec + validasi + parser (Rust/JSON)
│   ├── clipvid-verify/           # gerbang audit (Previewer + audio analyze + diff)
│   └── clipvid-cli/              # binary: render/frame/strip/inspect/audio/timeline
├── templates/
│   └── clip/                     # template crate klip baru (cargo-generate / scaffold)
├── skills/
│   └── clipvid-video/            # SKILL.md + references/ (aturan Motion Klip)
├── clips/
│   └── <nama-klip>/              # satu folder per klip: spec + media + out/ + VERIFIKASI.md
│       ├── clip.toml (atau .json)  # TBD Fase 0: format spec
│       ├── media/                   # VOD 1 file, VTT, SFX, BGM, font (bukan di git bila besar)
│       ├── src/                     # bila klip butuh komponen khusus
│       └── out/
├── render-bench/
│   └── vs-hyperframes/           # bench workload KLIP beneran (bukan stress test lingkaran)
└── scripts/
    └── render.sh                 # orkestrasi ala HyperFrames (profil, fail-fast, run report)
```

Catatan: media besar (VOD) TIDAK masuk git — seperti HyperFrames yang mengecualikan
`master.webm`/`out/`/`work/bench` dari repo. Yang masuk repo: spec, kode, dan file
kecil (VTT, font, SFX).

## 3. Komponen inti

### 3.1 `Facecam`

- **Input:** `Clip` VOD (jendela detik) + parameter crop + posisi + skala.
- **Tanggung jawab:** gambar facecam dari VOD asli; terapkan torn-cut border putih
  ~16–18px (bentuk SVG mengikuti badan, bukan fade — aturan Rule 47); jaga pusat
  wajah di grid tengah (mata x540 portrait; batas 16:9 x≈434).
- **Aturan keras di kode:** bila jendela facecam menyentuh tepi frame sumber,
  sejajarkan tepi jendela (bukan pusat wajah) — pelajaran strip hitam Misi Epic v4.
  Bila aturan dilanggar, `inspect` melapor (bukan diam).
- **Implementasi:** `Clip::image(&frame, ctx)` → `<image>` dengan transform/mask;
  border sebagai path SVG statis (di-cache — markup tanpa `{}`).

### 3.2 `WordCaptions`

- **Input:** track JSON (`cues[]` → `words[]` dengan `start`/`end` + `metadata`)
  yang dikonversi dari VTT Whisper asli. Konverter VTT→JSON adalah bagian dari
  `clipvid-spec` dan memvalidasi: kata berurutan, tidak tumpang tindih, di dalam
  cue-nya (aturan parser fframes — gagal di load, bukan di render).
- **Render:** `Captions` fframes (mode Highlight default; Karaoke/Reveal/Word
  bila diminta). Satu `Captions` per treatment, dibangun sekali di constructor.
- **Aturan:** hanya suara Windah; metadata per kata untuk efek (mis. underline
  kata hero); `highlight_with` untuk gambar kata kustom.
- **Jam:** `CaptionClock::Global` untuk transkrip satu video di dalam scenes, atau
  `render_at` bila clip dipotong/dipercepat (aturan `captions.md`).

### 3.3 `HitVfx`

- **Input:** daftar hit dari spec — `(frame_impact, posisi x/y, ukuran)`.
- **Render per hit:** flash putih ~7f + ring tipis mengembang + speed lines,
  sebagai bentuk SVG (rect/circle/path + opacity/transform dari `timeline!`).
  **Tanpa teks.** Maks ~10f/hit. Tidak menutupi wajah/subtitle/badge/banner
  (posisi + ukuran dihitung dari geometri scene, bukan asal tempel).
- **Kenapa SVG polos, bukan shader:** `Shader` fframes hanya dieksekusi backend
  Skia (GPU); CPU backend (tiny-skia) tidak menggambar apa pun di tempatnya.
  VM tanpa GPU → shader = VFX hilang diam-diam. SVG selalu digambar.
- **Satu sumber dengan SFX:** daftar hit yang sama dipakai `HitVfx` dan
  `AudioSpec` — SFX dan VFX tidak boleh beda daftar.

### 3.4 `AudioSpec` (bagian dari `audio()`)

- Voice VOD menempel pada scene-nya (`.offset()` ke file audio) supaya pindah
  bersama scene bila durasi berubah.
- BGM 3 bagian (hook/setup/tarung) + crossfade; `duck_under_voice()` saat dialog.
- SFX: `AudioTrack::new("punch.mp3", Second(t)..Eof)` dengan `t` dari
  `frame_impact` dikurangi 1–2 frame (onset lebih awal — pelajaran Tawuran v2c).
  Waktu SFX dan waktu animasi berasal dari **konstanta yang sama** (aturan
  `audio.md`: "Derive SFX times from the same constants that drive the animation").
- Per-track: gain, fade (`EqualPower`), EQ, kompresor, `normalize_lufs`,
  `pan`, `rate`, `width` — sesuai kebutuhan, tanpa pass ffmpeg terpisah.
- Master: limiter −1 dBFS; target −14 LUFS / TP < −1 dBTP (cek via
  `audio analyze`).

### 3.5 `Cards` / `Badges` / `Outro`

- Kartu/badge (mis. "3 VS 1") = elemen SVG statis (markup tanpa `{}` → di-cache
  renderer sebagai static subtree). Jangan digambar ulang per frame.
- Outro 4 dtk = file outro yang dimainkan sebagai clip di akhir (bukan
  di-render ulang).

### 3.6 `ClipSpec` (format spec) — **TBD Fase 0**

Dua kandidat, diputuskan setelah trial:

- **(a) Rust struct murni** — type-safe penuh, validasi di compile time; tapi
  tiap klip butuh edit Rust (walau hanya data).
- **(b) JSON/TOML tervalidasi** — RENCANA → spec oleh generator; validasi di load
  (ala `CaptionTrack::parse`); agen tidak perlu sentuh Rust untuk klip biasa.

Kecenderungan awal: **(b)**, karena agen klip seharusnya menulis data, bukan kode
(pelajaran dari skill fframes: "timed caption text and per-word enum metadata can
live in VTT/JSON"). Keputusan final di Fase 0/1.

## 4. Alur render (per frame)

1. `render_frame(frame)` dipanggil sekali per frame, di beberapa thread.
   **Tidak boleh** panic / I/O / alokasi berat di sini — semua data disiapkan di
   constructor (`OnceLock` untuk yang mahal).
2. Scene aktif di-resolve (`ctx.render_scenes`), waktu scene-local dipakai
   animasi; waktu global dipakai caption bila `CaptionClock::Global`.
3. Urutan gambar (bawah → atas): footage VOD → facecam (+ border) → kartu/badge
   → caption → VFX hit (di atas, tapi kecil + singkat) → outro (bila di
   jangkauannya).
4. Subtree statis (dekorasi, kartu) di-cache renderer via `static_hash` —
   animasi hanya pada `<g transform/opacity>` pembungkus.
5. Frame diserahkan ke encoder lewat jalur tercepat backend (CPU backend:
   konversi CPU; Skia bila ada GPU di masa depan).

## 5. Alur audio

```
voice VOD ──┐
BGM hook ───┤
BGM setup ──┤──► AudioMap (per-track gain/fade/EQ/comp/normalize)
BGM tarung ─┤         + duck_under_voice
SFX hit ────┘         + limiter -1 dBFS
              │
              ▼
     mix stereo 48 kHz ──► encode bersama video
              │
              ▼
     audio analyze → LUFS / TP / clipping / silent ranges
```

- Potong audio mengikuti `frame_range` bila render parsial (draft per scene).
- Cek tanpa mendengar: `audio at <t>` (apa bunyi di momen itu, di level berapa,
  ducked atau tidak) + `audio analyze --waveform` (cue ticks vs scene lines).

## 6. Strategi verifikasi (port gerbang)

`clipvid-verify` memakai `Previewer` fframes + tool CLI:

| Gerbang | Cara port |
|---|---|
| SFX sync | `audio at` di tiap frame impact + dekomposisi energi pita SFX vs lantai scene (pelajaran Pearson: jangan pakai korelasi mentah) |
| KO sync + level | `audio at` di frame KO + level vs dialog |
| Loudnorm | `audio analyze` (integrated LUFS + TP) |
| A/V offset | ukur offset akhir dari render (burn-frame-numbers + xcorr — tetap metodenya) |
| Word audit | bandingkan caption track vs VTT sumber per kata (nearest-match ±1 dtk untuk klip non-kronologis) |
| CUT COUNT | hitung batas clip/scene dari spec vs render |
| Frame identity | diff PNG frame non-VFX vs render bersih (bukan md5 — pelajaran noise kuantisasi x264) |
| VFX presence | diff zona burst di frame impact |
| Eye-check | `frame --crop` di frame kunci + `strip` (kontak + tepi) |
| Outro residue | cek frame setelah outro selesai |

`inspect --pops` fframes dipakai apa adanya (elemen pop in/out antar frame diam).

## 7. Keputusan desain + alternatif yang ditolak

| Keputusan | Alasan | Alternatif yang ditolak |
|---|---|---|
| fframes = inti renderer | Native Rust, tanpa browser; audio mixer + captions + CLI cek sudah ada dan terverifikasi dari dokumennya | Tulis renderer sendiri dari nol (ffmpeg + tiny-skia mentah) — buang waktu, ulangi yang sudah ada |
| VFX = SVG polos, bukan shader | Shader butuh GPU (Skia); VM tanpa GPU → VFX hilang diam-diam | Shader SkSL/Shadertoy — ditunda sampai ada GPU |
| Spec = data (JSON/TOML tervalidasi) | Agen klip menulis data, bukan kode; validasi gagal di load | Semua klip sebagai kode Rust — memperlambat agen + rawan salah |
| Gerbang = crate di dalam engine | Gerbang tidak lagi skrip luar yang bisa ketinggalan | Gerbang tetap skrip shell terpisah — masalah yang sama dengan sekarang |
| CPU backend (tiny-skia) di VM | Satu-satunya yang jalan tanpa GPU | Skia GPU — tidak jalan di VM ini |
| Pin versi exact + lockfile | Pelajaran Fase 1 HyperFrames | Versi mengambang — build tidak reproducible |
| Satu repo (ClipVid) | Semua komponen + skill + template + bench satu tempat; riwayat HyperFrames tetap ada di git history | Repo baru kosong — kehilangan konteks audit Fase 1 |

## 8. Keandalan operasional (diadopsi dari HyperFrames Fase 1)

- Profil `smoke / preview / review / final` (waktu + kualitas encode per profil).
- Run report JSON tiap render: spec hash, md5 output, durasi, gerbang + hasil.
- Fail-fast: spec tidak valid / media hilang / disk < 2 GB / RAM < 800 MB →
  gagal cepat dengan pesan jelas (exit code bermakna, ala `render.sh`).
- `chmod go-w $HOME` tetap bersyarat (pelajaran VM: `/home/hatch` bisa revert
  ke 2770 dan merusak cache).
- Jangan jalankan render bersamaan dengan Whisper (pelajaran lama).
- Benchmark `vs-hyperframes` dengan workload KLIP beneran (footage + audio +
  caption + VFX), metodologi sama dengan `vs-remotion` (warm-up, timing
  termasuk encode + mux, hasil mentah disimpan) — bukan stress test lingkaran.

## 9. Yang belum diputuskan (TBD Fase 0/1)

1. Format spec akhir: Rust struct vs JSON/TOML (§3.6).
2. Target angka kecepatan (NFR-1 di PRD) — ditetapkan dari hasil trial.
3. Apakah `Clip` fframes cukup untuk facecam PiP + torn-cut border, atau perlu
   pemrosesan gambar kustom (crop + mask di luar `Clip`).
4. Apakah `normalize_lufs` + `audio analyze` cukup menggantikan loudnorm ffmpeg
   untuk gerbang kita, atau perlu satu pass loudnorm setelah encode.
5. Cara upload template/skill ke agen Moni (berbagi di hari yang sama — aturan
   Sye↔Moni tetap berlaku).
6. Apakah `fframes` dipakai sebagai dependency crates.io (v1.4.2) atau di-pin
   ke commit git — diputuskan dari kestabilan API saat prototipe.

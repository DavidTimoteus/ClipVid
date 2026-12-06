# design.md — ClipVid: Arsitektur Super Engine Rust

- **Status:** FINAL untuk Fase 0–5c — ditulis 4 Des 2026, diperbarui
  5 Des 2026 dari LAPORAN_FASE0–5 + LAPORAN_FASE5A/B/C/E.
  **⭐ GO CLIPVID SEBAGAI ENGINE UTAMA — DIPUTUSKAN Boss 5 Des 23:09 WIB
  ("Udah pas, GO ClipVid", atas preview v2 Nenek).** Caption Reveal +
  gaya v5 disetujui apa adanya; mode Highlight TIDAK dipilih.
  Bagian bertanda **FINAL (Fase 0–5c)** sudah terukur; **TBD** yang tersisa
  belum diputuskan.
- **Dokumen pendamping:** `PRD.md` (persyaratan), `docs/roadmap.md` (roadmap + status fase terkini).
- **Basis yang diverifikasi:** fframes v1.4.2 (`skills/fframes-video` +
  `references/api.md`, `audio.md`, `captions.md` di `~/workspace/fframes-analysis/`),
  audit HyperFrames Fase 1, dan aturan Motion Klip yang sudah tervalidasi.

## 1. Gambaran arsitektur

Satu klip mengalir lewat satu jalur — tidak ada skrip ffmpeg lepas di tengah:

```
docs/roadmap.md (bahasa manusia)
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
┌─────────────────────────────────────────────────────────────┐
│ Thumbnail (DI DALAM engine, `clip thumbnail`)               │
│  u2net cutout → Real-ESRGAN x2 → GFPGAN → compositing       │
│  (FINAL Fase 5c, 5 Des 2026: PSNR 54–55 dB, SSIM 0,999+,     │
│   audit 22/22; uji buta Boss "Setara, GO 5c")               │
└─────────────────────────────────────────────────────────────┘
    │  thumbnail set terverifikasi
    ▼
(luar engine) Drive (HANYA simpan) → upload YT
```

Prinsip: **engine hanya menerima file tunggal + spec, dan mengeluarkan file final
+ laporan gerbang + thumbnail set.** Semua yang di luar itu (download, Drive,
upload) tetap di luar — thumbnail sudah DI DALAM engine sejak Fase 5c — lihat PRD §4.

## 2. Layout repo (target akhir — `crates/` ✅ sudah diterapkan 6 Des 2026, sisanya masih target)

```
ClipVid/                          # rename dari hyperframes-motion-klip
├── PRD.md  design.md  docs/roadmap.md # dokumen ini (hidup di repo, bukan cuma lokal)
├── Cargo.toml                    # workspace
├── Cargo.lock
├── fase0-trial/                  # trial fframes (SELESAI, GO 3,32x)
├── fase1-prototype/              # rebuild Nyolong v5 (SELESAI, GO 10/10, 2,73x)
├── fase2-gates/                  # suite audit otomatis, 1 perintah (SELESAI Fase 2)
├── fase3-skill/                  # SKILL.md + template crate + contoh Nyolong (SELESAI Fase 3, GO bersyarat)
├── fase4-pilot/                  # pilot Nenek-Horor (SELESAI, GO 11/11, ~2,8x)
├── fase5a-wrapper/               # binary `clip`: clip gates + clip thumbnail (SELESAI, GO)
├── fase5b-gates/                 # 11 gerbang native Rust (SELESAI, GO PENUH)
├── fase5c-thumbnail/             # thumbnail native: cutout + upscale + GFPGAN + compositing (SELESAI, GO PENUH)
├── fase5e/                       # Bt709 + 48 kHz + higiene build (SELESAI, GO Boss 11:22)
│   ├── run_gates.py / run_gates.sh
│   ├── gates/                    # G1-G10 + G6b (Python + ffmpeg)
│   ├── specs/                    # spec JSON per klip (nyolong_f1.json, ...)
│   └── fixtures/                 # fixture negatif (lubang-hitam sintetis)
├── scripts/
│   └── ensure-libx264.sh         # runbook: pulihkan symlink libx264
├── crates/                     # ✅ SUDAH DITERAPKAN 6 Des 2026 (workspace, commit 94232c48; parity LOLOS)
│   ├── clipvid/                  # Video impl + komponen klip (Facecam, Captions, HitVfx) — dari fase5e
│   ├── clipvid-spec/             # definisi spec + validasi + parser (Rust/JSON) — tanpa fframes, kunci CI gratis
│   ├── clipvid-gates/            # 11 gerbang audit native Rust — dari fase5b-gates
│   ├── clipvid-thumbnail/        # thumbnail native: cutout + upscale + GFPGAN + compositing — dari fase5c
│   └── clipvid-cli/              # binary `clip`: render + gates + thumbnail — gabungan fase5a + 5b
├── templates/                    # ⏳ MASIH TARGET (belum diterapkan)
│   └── clip/                     # template crate klip baru (cargo-generate / scaffold)
├── skills/                       # ⏳ MASIH TARGET (belum diterapkan)
│   └── clipvid-video/            # SKILL.md + references/ (aturan Motion Klip)
├── clips/                        # ⏳ MASIH TARGET (belum diterapkan)
│   └── <nama-klip>/              # satu folder per klip: spec + media + out/ + VERIFIKASI.md
│       ├── clip.json  # FINAL (Fase 3): format spec render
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
- **FINAL (caption-fix, 4 Des 2026): gaya v5 di-port ke template**
  (`render_captions_v5()`): italic **12°** (diukur dari render v5),
  kata hero 80px UPPERCASE, gradasi emas + gloss 3 lapis di kata aktif/hero,
  stroke 6–7px + depth 5–6, pop kata + crossfade 5,4f; 4 field spec opsional
  baru (`hero_words`, `hero_size`, `italic_skew_deg`, `word_gap`) — spec lama
  render tidak berubah; `cargo test --release` 12/12. Pilot v2 re-render +
  gates 11/11; SBS f251/f450 dilihat. **Mode Reveal vs Highlight TERJAWAB
  5 Des 23:09 WIB: tetap Reveal** (v5 = Highlight, pilot = Reveal;
  Highlight TIDAK dipilih — verdict Boss "Udah pas, GO ClipVid").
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
- **FINAL (Fase 1): ducking fframes RANGE-based, bukan level-based.**
  Satu voice track per segmen = ducking konstan (flat 1,01×). Pola yang
  benar: **voice per-chunk VTT** (satu `AudioTrack` per chunk, dari words.js;
  chunk yang melewati batas segmen dipecah di batas itu) + **gap-filler**
  (audio VOD untuk tiap gap antar-chunk di dalam voice window, TANPA flag
  `.voice()` — supaya tidak mengaktifkan lagi ducking). Fade: 5 ms di splice
  dalam, 0,05 dtk masuk / 0,0833 dtk keluar di chunk luar.
- BGM 3 bagian (hook/setup/tarung) + crossfade; `duck_under_voice()` saat dialog.
- SFX: `AudioTrack::new("punch.mp3", Second(t)..Eof)` dengan `t` dari
  `frame_impact` dikurangi 1–2 frame (onset lebih awal — pelajaran Tawuran v2c).
  Waktu SFX dan waktu animasi berasal dari **konstanta yang sama** (aturan
  `audio.md`: "Derive SFX times from the same constants that drive the animation").
- Per-track: gain, fade (`EqualPower`), EQ, kompresor, `pan`, `rate`, `width`
  — sesuai kebutuhan, tanpa pass ffmpeg terpisah.
- **FINAL (Fase 1): `normalize_lufs` per-track DILARANG di mix multi-track**
  (merusak balance). Yang benar: ukur LUFS terintegrasi via `audio analyze`
  + trim `master_gain_db` (non-linear karena limiter −1 dBFS — iterasi 2–3×)
  + verifikasi ebur128 independen (ffmpeg).
- Master: limiter −1 dBFS; target −14 LUFS / TP < −1 dBTP (cek via
  `audio analyze`).
- **FINAL (Fase 0/1, DIREVISI Fase 5e): output audio fframes = 44,1 kHz di
  Fase 0/1 (mix rate internal; sumber 48 kHz di-resample); Fase 5e mengubah
  ke 48 kHz (`sample_rate = 48000`) + Bt709 — GO Boss 5 Des 11:22,
  dipromosikan ke template (ffprobe bt709 + 48000 Hz, gates 11/11).**

### 3.5 `Cards` / `Badges` / `Outro`

- Kartu/badge (mis. "3 VS 1") = elemen SVG statis (markup tanpa `{}` → di-cache
  renderer sebagai static subtree). Jangan digambar ulang per frame.
- Outro 4 dtk = file outro yang dimainkan sebagai clip di akhir (bukan
  di-render ulang).

### 3.6 `ClipSpec` (format spec) — **FINAL (Fase 3, 4 Des 2026)**

**Diputuskan: (b) JSON tervalidasi (`clip.json`)** — di-parse ke Rust struct
bertipe (`ClipSpec`, serde) + validasi di load (`deny_unknown_fields`,
aturan validasi di `fase3-skill/references/spec-format.md`). Rust struct
murni HANYA untuk komponen kustom yang tidak bisa dinyatakan sebagai data.

Bukti: seluruh prototype Nyolong (784 baris, Fase 1) berhasil dinyatakan
sebagai data + builder generik (`fase3-skill/template/` — lib `clipvid`,
bin `clip`); contoh `examples/nyolong/clip.json` selaras 11/11 dengan
gates spec Fase 2; smoke render 420f pixel-identik dengan render Fase 1
(mean|diff| 0,00–2,38, ambang G7 < 12).

Dua kandidat, diputuskan setelah trial:

- **(a) Rust struct murni** — type-safe penuh, validasi di compile time; tapi
  tiap klip butuh edit Rust (walau hanya data). **Terbukti bekerja untuk satu
  klip** (`nyolong_clip.rs`, Fase 1).
- **(b) JSON/TOML tervalidasi** — RENCANA → spec oleh generator; validasi di load
  (ala `CaptionTrack::parse`); agen tidak perlu sentuh Rust untuk klip biasa.
  **DIPILIH di Fase 3.** Gates spec JSON Fase 2 (`fase2-gates/specs/*.json`)
  adalah format data AUDIT — format ini BUKAN format spec render, jangan
  dicampur; keduanya dijaga selaras oleh
  `fase3-skill/template/tools/check_spec_consistency.py`.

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

`clipvid-verify` memakai `Previewer` fframes + tool CLI. **FINAL (Fase 2):
gerbang sudah di-port sebagai suite Python + ffmpeg (`fase2-gates/`,
satu perintah `run_gates.py --spec specs/<klip>.json`) dan lolos 10/10
atas render Fase 1 + regresi G6b. Port Rust-native (`cargo test`) adalah
opsi Fase 3.**
**FINAL (Fase 5b, 5 Des 2026): semua 11 gerbang native Rust**
(`fase5b-gates/`, diorkestrasi `clip gates` dari wrapper 5a) — fallback
Python 0; parity Nyolong 463 identik + 1 toleransi, Nenek 102/102
BIT-IDENTIK; waktu −33%/−38%; `cargo test` 42/42. Decode audio / ebur128 /
loudnorm / blackdetect tetap ffmpeg CLI subprocess (keputusan sadar).
**FINAL (Fase 4): 4 generalisasi gerbang** — G2 `n_win` + pita ducking dari
spec (bukan hardcode); `v5_final` opsional (null); G8 hanya VFX yang
dideklarasikan. Tidak ada ambang PASS yang dilonggarkan; Nyolong
re-verifikasi 11/11 ringkasan IDENTIK 3×.
**FINAL (Fase 5c, 5 Des 2026): pipeline thumbnail native Rust**
(`fase5c-thumbnail/`, diorkestrasi `clip thumbnail` dari wrapper 5a) —
cutout `u2net_human_seg` (IoU 1,000000) → Real-ESRGAN x2plus ONNX
(PSNR Rust-vs-torch 92,23 dB) → GFPGAN 3-model ONNX (PSNR 71,93–73,83 dB
di wajah aligned 512) → compositing (bit-identik vs builder Python,
SSIM 1,0) → rebuild Kartu v4 end-to-end PSNR 55,51/54,16 dB, SSIM 0,999+,
audit 22/22, zero Python; uji buta Boss "Setara, GO 5c" (5 Des 21:06 WIB).
`thumbnail.json` = spec generik thumbnail (field dari kode, bukan `FACE_T`).
`ort` 1.16.3 di-vendor (di-yank dari crates.io, SHA-256 `889dca4c…`).

| Gerbang | Cara port |
|---|---|
| SFX sync | `audio at` di tiap frame impact + dekomposisi energi pita SFX vs lantai scene (pelajaran Pearson: jangan pakai korelasi mentah) |
| KO sync + level | `audio at` di frame KO + level vs dialog |
| Loudnorm | `audio analyze` (integrated LUFS + TP) |
| A/V offset | ukur offset akhir dari render (burn-frame-numbers + xcorr — tetap metodenya) |
| Word audit | bandingkan caption track vs VTT sumber per kata (nearest-match ±1 dtk untuk klip non-kronologis) |
| CUT COUNT | hitung batas clip/scene dari spec vs render |
| **Regresi lubang-hitam (G6b, BARU Fase 2)** | **probe luma tiap frame di jendela dissolve [B−30, B+30]; FAIL bila ada frame (hampir) hitam. Fixture negatif: render final + frame 472–502 dihitamkan (sintetis, mereproduksi signature render #3).** |
| Frame identity | diff PNG frame non-VFX vs render bersih (bukan md5 — pelajaran noise kuantisasi x264) |
| VFX presence | diff zona burst di frame impact |
| Eye-check | `frame --crop` di frame kunci + `strip` (kontak + tepi) — **Fase 2: probe angka + contact sheet otomatis; verdict akhir tetap mata manusia** |
| Outro residue | cek frame setelah outro selesai |

`inspect --pops` fframes dipakai apa adanya (elemen pop in/out antar frame diam).

**Pelajaran implementasi Fase 1 yang mengikat (jangan diulang kesalahannya):**
- `render_scenes` TIDAK crossfade — dissolve harus diimplementasikan tiap
  scene dengan animasi opacity sendiri (fade-in 0,5 dtk awal, fade-out
  0,5 dtk akhir, linear). **Durasi fade berjangkar di panjang scene
  SEBENARNYA** (nominal + 30f bila `Overlap::Previous(0.5)`), bukan durasi
  nominal — kalau tidak, lubang hitam (Fase 1 §6.3).
- `feColorMatrix` di tiny-skia default `linearRGB` — WAJIB
  `color-interpolation-filters="sRGB"` di semua filter grade atau darks hancur.
- `%` radial-gradient ellipse = LEBAR/TINGGI PENUH, bukan setengah.
- Semua koordinat image = koordinat kanvas ABSOLUT (tidak ada wrapper-local
  kecuali ada grup translate).
- Ekstraksi frame `select` dari VOD 3,1 GB SANGAT lambat (~15–20 menit
  untuk 3 frame) — ekstrak sekali, pakai ulang (skip bila file ada).
- Master limiter −1 dBFS memangkas ~1,9 dB di gain 0 — kalibrasi master
  gain tidak 1:1 dengan perubahan LUFS.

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
- **FINAL (Fase 2) — runbook link libx264:** bila build gagal
  `rust-lld: error: unable to find library -lx264`, jalankan
  `scripts/ensure-libx264.sh` (idempotent; memulihkan symlink
  `libx264.so -> libx264.so.164` di tiap `dist/lib` ffmpeg-sys + cadangan
  `~/.local/lib/libx264.so`). Akar: tidak ada dev symlink (hanya runtime
  berversi); symlink lama di `dist/lib` hilang bila `cargo clean`.
  **DILARANG** memperbaiki lewat `.cargo/config.toml` rustflags `-L` —
  perubahan rustflags menginvalidasi fingerprint SEMUA crate → rebuild
  ffmpeg 9.0 dari source + configure gagal bila symlink sedang hilang
  (terbukti Fase 2, 4 Des ~19:50 WIB; dipulihkan 65 dtk setelah symlink
  dikembalikan).
  **FINAL (Fase 5e, 5 Des): x264 API berubah 164 → 163** — `libx264-163`
  dari mantic.deb (file persisten `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb`);
  `scripts/ensure-libx264.sh` diperbarui ke .163 — **JANGAN revert ke .164**.
  Toolchain apt VM (nasm/yasm/clang + libx264) hilang **8× selama Fase 5**
  (reset image sistem) — pulihkan via apt + .deb persisten sebelum build
  yang butuh rebuild ffmpeg; build tidak butuh bila target dir bersama
  dipakai ulang. `cargo`/`rustc` TIDAK di PATH default — rustup di
  `~/.cargo/bin`; `CARGO_TARGET_DIR` kerja ClipVid =
  `fase0-trial/target` (bersama). **JANGAN `cargo clean` target bersama.**
- **FINAL (Fase 5c): `ort` 1.16.3 di-vendor** (di-yank dari crates.io) —
  sumber arsip resmi di `fase5c-thumbnail/vendor/ort-1.16.3`
  (SHA-256 `889dca4c…`); `cargo test` thumbnail butuh `ORT_DYLIB_PATH`
  di env shell (wrapper `clip thumbnail` menyetel default sendiri).

## 9. Yang belum diputuskan (TBD Fase 3/4)

1. Format spec akhir: Rust struct vs JSON/TOML (§3.6) — **FINAL (Fase 3):
   JSON tervalidasi (`clip.json`) + `ClipSpec` bertipe.**
2. Target angka kecepatan (NFR-1 di PRD) — **FINAL (Fase 4): 2,73× (Nyolong
   16,9 dtk) / 3,32× (jendela 10 dtk) / 2,48× (Nyolong dari template) /
   ~2,8× (pilot Nenek-Horor); ambang ≥2× di klip 30–60 dtk TERPENUHI.**
3. Apakah `Clip` fframes cukup untuk facecam PiP + torn-cut border, atau perlu
   pemrosesan gambar kustom (crop + mask di luar `Clip`). — **FINAL (Fase 0):
   YA, cukup (Clip + clipPath + poligon SVG).**
4. Apakah `normalize_lufs` + `audio analyze` cukup menggantikan loudnorm ffmpeg
   untuk gerbang kita, atau perlu satu pass loudnorm setelah encode. —
   **FINAL (Fase 0/1): YA, dengan catatan — bukan per-track, tapi trim
   master gain + verifikasi ebur128 independen; −14,0 LUFS tercapai.**
5. Cara upload template/skill ke agen Moni (berbagi di hari yang sama — aturan
   Sye↔Moni tetap berlaku). — **PRAKTIK FINAL: via email ke Moni di hari
   yang sama; 4 generalisasi gerbang Fase 4 + hasil 5c GO PENUH dikirim
   5 Des 21:0x WIB.**
6. Apakah `fframes` dipakai sebagai dependency crates.io (v1.4.2) atau di-pin
   ke commit git — diputuskan dari kestabilan API saat prototipe.
   **Praktik saat ini: crates.io v1.4.2 (binary terverifikasi rustc 1.100.1,
   tiny-skia 0.12.0); keputusan formal belum dicatat.**
7. Kalibrasi penuh pipeline warna (luma fframes ~6,5% lebih terang dari
   HyperFrames) + verdict Boss atas deviasi caption tegak 72px dan dissolve
   pre-roll. — **Warna FINAL (Fase 5e): Bt709, GO Boss 11:22 WIB.
   Caption gaya v5 SUDAH di-port (italic 12°, hero 80px, gradasi emas);
   verdict Boss atas preview v2 DIPUTUSKAN 5 Des 23:09 WIB: "Udah pas,
   GO ClipVid" (Reveal + gaya v5 disetujui).
   Dissolve pre-roll tetap deviasi desain vs v5.**
8. VFX sprite per-hit (Tawuran v2d) — belum diimplementasikan di Rust.
9. Port Rust-native gerbang audit (`cargo test`) — opsi Fase 3; suite
   Python + ffmpeg Fase 2 sudah memenuhi gerbang Fase 2. **FINAL (Fase 5b):
   SEMUA 11 gerbang native Rust, fallback Python 0, parity terverifikasi.**
10. Jebakan baru Fase 3: `Cargo.lock` template fresh me-resolve versi
    crate build-script berbeda → fingerprint ffmpeg-sys berubah →
    rebuild ffmpeg 9.0 dari source (gagal bila nasm hilang). **Template
    HARUS membawa Cargo.lock yang di-pin ke fase0-trial/Cargo.lock.**
11. Toolchain apt VM (nasm/yasm/clang) hilang pasca-reset VM (ketahuan
    Fase 3) — pulihkan via apt sebelum ada build yang butuh rebuild
    ffmpeg; tidak memblokir selama target dir bersama dipakai ulang.
    **FINAL (Fase 5): hilang 8× selama 5–5 Des; .deb libx264-163
    persisten di `~/workspace/tools/`; runbook `ensure-libx264.sh`
    diperbarui ke .163.**
12. **⭐ GO ClipVid sebagai engine utama — DIPUTUSKAN Boss 5 Des 23:09 WIB
    ("Udah pas, GO ClipVid", atas preview v2 Nenek). ClipVid RESMI jadi
    engine utama Motion Klip; Remotion/HyperFrames jadi jalur lama (legacy).
    Semua fase teknis GO (0–5c + 5e); uji buta thumbnail Boss "Setara"
    (5 Des 21:06 WIB).**
13. Thumbnail native 16:9 belum diuji; multi-wajah / tanpa wajah belum
    ditangani (fail-fast); `ort` 1.16.3 yanked — vendor dipertahankan,
    nasib jangka panjangnya terbuka.

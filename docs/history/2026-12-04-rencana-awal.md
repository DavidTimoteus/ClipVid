> **USANG — jangan pakai sebagai rencana kerja.** Dokumen ini rencana awal
> ClipVid 4 Des 2026 ("mulai setelah Tawuran", "thumbnail tetap di luar
> engine", estimasi 1–2 minggu). Keadaan sekarang: lihat `PRD.md`,
> `design.md`, dan `docs/roadmap.md`. Dipindah dari `clipvid/RENCANA.md`
> (identik dengan `RENCANA.md` root saat itu) ke sini 6 Des 2026 (audit §6).
> Isi asli di bawah TIDAK diubah.
>
> ---

# RENCANA — Super Engine Rust: gabungan Remotion + HyperFrames + fframes

Ditulis 4 Des 2026 ~12:45 WIB, atas perintah Boss ("cari cara dan skill untuk memadukan
ketiganya jadi 1 engine super dengan bahasa Rust"). **MULAI SETELAH Tawuran Bar valid +
upload** — bukan sekarang (CPU lagi penuh untuk v2d).

## Kejujuran dulu: "gabung ketiganya" itu maksudnya apa

Tidak bisa secara harfiah menggabungkan Remotion (React + Chrome) ke dalam Rust — itu
berarti menulis ulang browser. Yang realistis dan benar:

- **fframes = inti Rust-nya** (renderer native, tanpa browser).
- **Remotion = model komposisi + ilmu klipnya** (scene/sequence, word timing, geometri
  facecam, aturan subtitle, gerbang audit) — di-port sebagai komponen Rust.
- **HyperFrames = disiplin orkestrasinya** (profil render, run report, fail-fast,
  timeline ala GSAP, metodologi benchmark) — di-port sebagai tooling + pola.

Hasilnya: satu workspace Rust ("super engine") tempat satu klip didefinisikan sebagai
spesifikasi bertipe (bukan skrip ffmpeg lepas), di-render native, dan di-audit oleh
gerbang yang sama — tanpa Chrome di tengah jalan.

## Yang sudah terverifikasi dari fframes (bukan asumsi)

Dibaca langsung dari `skills/fframes-video` + `references/*.md` di clone lokal
(`~/workspace/fframes-analysis/`, commit 779928ac, v1.4.2):

| Kebutuhan klip | API fframes yang sudah ada |
|---|---|
| Scene + crossfade 0,5 dtk | `Scene` + `Overlap::Previous(0.4)` (ditambah ke duration) |
| Footage VOD per jendela | `Clip::new("file.mp4", 19.2..24.7).at(1.2).speed().reverse().looping()`, `image_at_width` buat PiP |
| Facecam crop | `Clip` yang sama + `<image>` dengan transform/crop/mask/shader |
| Subtitle kata-per-kata | `Captions` (mode Highlight/Karaoke/Reveal/Word) + track JSON berisi `words[]` dgn `start`/`end` + `metadata` per kata (typed enum, mis. underline/circle). VTT juga bisa (`ctx.get_subtitles("subs.vtt")`). Aturan skill-nya: **jangan fabrikasi word timing** — harus dari transkripsi beneran (cocok dgn aturan kita: VTT asli) |
| SFX di frame impact | `AudioTrack::new("punch.mp3", Second(t)..Eof)` — timestamp akurat sampai sampel, bukan dibulatkan ke frame |
| BGM 3 bagian + ducking | `AudioTrack` gain/fade/`duck_under_voice()` (-12 dB, attack 0,2 dtk) + EQ/kompresor/`normalize_lufs` per track |
| Target -14 LUFS / TP -1 | `audio analyze` (LUFS integrated, true peak, clipping, silent ranges, per scene) — target -14 LUFS disebut eksplisit |
| VFX per hit (flash/ring/speed lines) | `Shader` SkSL/Shadertoy — TAPI hanya jalan di backend Skia (GPU). Di CPU backend (tiny-skia) shader TIDAK digambar. Jadi VFX klip harus SVG polos (bentuk + opacity + transform), bukan shader, supaya jalan di VM tanpa GPU |
| Animasi (pengganti GSAP) | `timeline!` + `Easing::Spring` — keyframe + spring, di-cache per frame |
| Cek tanpa nonton | CLI: `strip` (contact sheet), `frame --crop` (zoom tajam), `onion`, `inspect --pops` (deteksi elemen pop in/out), `timeline`, `svg`, `audio at` |
| 1080×1920 60fps portrait | `FPS`/`WIDTH`/`HEIGHT` konstanta; template `--format portrait --fps 60` |
| Preview | `preview` window native GPU; di VM tanpa GPU, gantinya `strip` + `frame` (ini sudah cara kerja kita) |

## Yang TIDAK ada di fframes — harus dibangun sendiri (ini isi "super engine"-nya)

1. **Komponen `Facecam`** — crop + torn-cut border putih ~16–18px + aturan grid tengah
   (mata x540 portrait, batas 16:9 x≈434). Tidak ada di fframes; tulis sebagai komponen Rust.
2. **Komponen `HitVfx`** — flash putih ~7f + ring tipis + speed lines per hit, SVG polos
   (bukan shader), tanpa teks "POW!". Posisi dari daftar frame impact (konstanta terukur).
3. **Komponen `WordCaptions` ala Motion Klip** — hanya suara Windah, 5 hashtag, gaya kartu
   yang sudah tervalidasi; konverter VTT Whisper → JSON word-track (validasi timing, bukan
   fabrikasi).
4. **Gerbang audit port** — frame-match, word audit, CUT COUNT, eye-check, A/V offset,
   loudnorm — sebagai crate verifikasi memakai `Previewer::render_inspected` +
   `audio analyze` + diff PNG. (fframes cuma punya `inspect` generik: font hilang, teks
   keluar kanvas, pops.)
5. **Orkestrasi ala HyperFrames** — profil `smoke/preview/review/final`, run report JSON
   per render, fail-fast, `render.sh` setara (cargo + just), benchmark `vs-remotion` yang
   sama metodologinya tapi workload-nya KLIP beneran (footage + audio), bukan stress test
   lingkaran.
6. **Spesifikasi klip bertipe** — RENCANA.md menjadi struct Rust/JSON: scenes, clip windows,
   daftar hit + frame impact, track audio, VFX — satu sumber kebenaran, bukan tersebar di
   skrip shell.

## Yang TETAP di luar engine (jangan dipindah)

- Upload YouTube (`yt_manager.py`, cek duplikat + verifikasi oar2) — tetap di luar.
- Simpan Drive + thumbnail set HD (Real-ESRGAN + GFPGAN) — tetap di luar.
- Download sumber (metode Moni) — tetap di luar; engine hanya menerima file tunggal.

## Dokumen proyek

- `PRD.md` — persyaratan produk (tujuan terukur, FR-01..FR-10, NFR, metrik sukses,
  risiko). Ditulis 4 Des 2026, finalisasi setelah Fase 0.
- `design.md` — arsitektur (komponen Facecam/WordCaptions/HitVfx/AudioSpec, alur
  render + audio, layout repo, keputusan + alternatif yang ditolak, strategi
  verifikasi). Ditulis 4 Des 2026, finalisasi setelah Fase 0.
- Keduanya di-upload ke repo ClipVid bareng kerja dimulai (setelah Tawuran),
  sesuai perintah Boss 4 Des 12:46 WIB ("keduanya harus detail").

## Repo GitHub (keputusan Boss 4 Des 12:45 WIB)

Super engine tinggal di **repo yang tadi: `DavidTimoteus/hyperframes-motion-klip`,
DIGANTI NAMA jadi `ClipVid`** (`DavidTimoteus/ClipVid`). Semua hasil kerja (trial,
prototipe, skill, template) di-upload ke repo itu — bukan repo baru. Rename dilakukan
saat kerja dimulai (setelah Tawuran), via `gh repo rename` atau PATCH
`/repos/DavidTimoteus/hyperframes-motion-klip` (helper `github_pat.py` tidak punya
operasi rename). GitHub me-redirect URL lama otomatis, jadi link lama tetap jalan.
Catatan: PAT klasik `custom.github-pat` kedaluwarsa ~11 Des 2026 — sinkronisasi repo
harus selesai sebelum itu, atau Boss perbarui PAT-nya.

## Roadmap (tiap fase ada gerbang go/no-go, diukur — bukan keyakinan)

- **Fase 0 — Trial fframes (~1 hari, setelah Tawuran):** scaffold portrait 1080×1920
  60fps; render contoh `captions` + satu `Clip` footage VOD; ukur waktu render vs
  HyperFrames di konten yang sama. **Gerbang:** menang jelas di workload klip ATAU mati.
- **Fase 1 — Prototipe satu klip (~2–3 hari):** rebuild satu klip pendek yang sudah
  valid (bukan Tawuran — sudah di ujung) end-to-end di Rust: facecam + caption + BGM/SFX
  + outro; bandingkan gerbangnya dengan versi aslinya. **Gerbang:** semua gerbang lolos +
  render lebih cepat.
- **Fase 2 — Gerbang audit (~2 hari):** port gerbang audit ke crate verifikasi.
  **Gerbang:** gerbang Rust menangkap cacat yang sama dengan gerbang sekarang.
- **Fase 3 — Skill + template (~1–2 hari):** tulis skill "super-engine" (gaya
  `fframes-video`, tapi aturan Motion Klip) + template crate klip + generator
  RENCANA → spec. **Gerbang:** agen baru bisa build klip dari template tanpa bimbingan.
  **SELESAI 4 Des 2026 (LAPORAN_FASE3.md, verdict GO bersyarat):** format spec
  FINAL = JSON tervalidasi (`clip.json`); skill + template
  (`fase3-skill/`, lib `clipvid` + bin `clip`) jadi; `cargo test` 11/11;
  smoke 420f pixel-identik dengan render Fase 1 (mean|diff| 0,00–2,38);
  gates spec Faaah dikoreksi + suite 11/11 ulang. Syarat GO: langkah
  pertama Fase 4 = render penuh Nyolong dari template + gates 11/11.
- **Fase 4 — Pilot (~1 klip):** satu klip baru dibangun penuh dengan super engine;
  verdict Boss yang menentukan lanjut atau berhenti. **LANGKAH PERTAMA:
  render penuh Nyolong dari template + gates 11/11 (syarat GO Fase 3) —
  bila lolos, template terbukti penuh, baru bangun klip pilot baru.**

Total estimasi: **~1–2 minggu kerja fokus**, bila tiap gerbang lolos. Bila Fase 0 gagal,
berhenti di situ — tidak ada pembangunan engine demi engine.

## Risiko jujur

- **VM tanpa GPU**: backend Skia (yang 4 dtk di bench) tidak jalan di sini; yang jalan
  CPU backend. Speedup riil baru ketahuan di Fase 0.
- **Kurva Rust**: tim (Sye + Moni + agen) sekarang cepat di JS; Rust memperlambat awal.
  Mitigasi: template + skill menutup sebagian besar Rust mentah dari agen klip.
- **Godaan bangun engine, bukan klip**: tujuan Boss = klip live + paid ranking. Setiap
  fase di luar itu harus lolos gerbang ukur, atau dipotong.
- **Ekosistem muda**: fframes v1.4.2, komunitas kecil; bug edge-case lebih mungkin
  daripada Remotion. Mitigasi: pin versi exact + lockfile (pelajaran Fase 1 HyperFrames).
- **Aturan skill fframes**: "jangan jalan pintas ffmpeg" — semua potong/retime/grade di
  dalam crate. Pipeline ffmpeg kita sekarang (post-mix, loudnorm, gate) harus dipetakan
  ulang — dicatat sebagai pekerjaan Fase 1/2, bukan asumsi.

## File acuan

- Analisis fframes: `~/workspace/fframes-analysis/ANALISIS.md`
- Clone lokal (blobless + sparse): `~/workspace/fframes-analysis/` — skill ada di
  `skills/fframes-video/` (SKILL.md + references/api.md, audio.md, captions.md,
  design.md, 3d.md)
- Audit HyperFrames Fase 1 (pola yang di-port): repo
  https://github.com/DavidTimoteus/hyperframes-motion-klip

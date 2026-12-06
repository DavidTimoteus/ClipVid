---
name: clipvid-video
description: >-
  Build Motion Klip Shorts (Windah Basudara GTA VI, channel @kacaunk) with
  ClipVid — the Rust super engine (fframes core + Remotion clip knowledge +
  HyperFrames orchestration). Use whenever the user wants a clip built,
  rendered, audited or fixed with ClipVid, or asks about the ClipVid spec
  format, template, components, audit gates, or HD thumbnails. Covers one
  clip = one clip.json (validated JSON spec), the generic template crate,
  facecam PiP with torn-cut border, word captions from real VTT, per-hit
  SFX/VFX, BGM ducking, -14 LUFS loudness, the 11-gate native audit suite
  (`clip gates`), and native HD thumbnails (`clip thumbnail`, 22/22 audit).
  Does NOT cover YouTube upload, Drive save, or source download — those
  stay outside the engine (see §8).
---

# Making Motion Klip clips with ClipVid

ClipVid renders a clip from **one validated JSON spec** (`clip.json`) with a
generic Rust builder on top of fframes v1.4.2 (CPU backend, no GPU, no
browser). A new clip = copy the template, write the spec, render, audit.
You do **not** write Rust per clip — unless the clip needs a component the
builder does not have yet (then add the component first, see §6).

**Satu workspace, satu binary** (roadmap terpadu, 6 Des 2026): repo root
`~/workspace/motion-klip/super-engine-rust/` — workspace Cargo dengan
5 crate di `crates/`: `clipvid-spec`, `clipvid`, `clipvid-gates`,
`clipvid-thumbnail`, `clipvid-cli`. Binary produksi: `target/release/clip`.
Folder `fase*/` adalah RIWAYAT BEKU — jangan build dari sana, jangan
salin perbaikan ke sana. Skill lama `fase3-skill/SKILL.md` sudah USANG
(path template + gates Python sebagai jalur utama); skill ini yang berlaku.

Read `references/spec-format.md` for the full `clip.json` schema,
`references/components.md` for the components + audio patterns,
`references/gates.md` for the audit suite, and `references/pitfalls.md`
for the traps found in Fase 0/1/2 (each cost a broken render once).
(Tiga referensi pertama dibawa tanpa ubah dari skill fase3 yang dibekukan;
path `fase*` di dalamnya adalah konteks sejarah, bukan instruksi.)

Template: `crates/clipvid-spec/examples/nyolong/clip.json` (Nyolong v5,
ported 1:1 from the Fase 1 prototype — the reference implementation).
Example gates spec: `fase5e/nyolong_5e.json` (punya field `render` →
file mp4 yang diaudit).

## Three rules before anything else

### 1. No guessed numbers — data = the real file, measured

Frame impacts, VOD windows, word timings, facecam geometry, SFX gains:
all from measurement (VTT asli, `hf/index.html` of that clip, rendered
frames). Never from a summary or a log line. Facecam crop authoritative =
`(1560,820) 360x180` in VOD pixels — the Fase 0 trap was trusting a
summary's `(996,404)`, which was 1280-workspace coords, not VOD pixels.

### 2. No ffmpeg shortcuts

Do not write Python/shell/ffmpeg scripts that cut, join, retime or grade
media, or that change the file after render (remux, retag, replace audio).
Reading files to measure them (`ffprobe`, a sync offset, frame extraction
for gates) is fine. Everything that shapes the clip lives in the spec +
builder. Source footage stays ONE file (video+audio together, Moni method)
— never download split streams.

### 3. Gates before "final"

A render is not final until the native gates pass (`clip gates`, 11/11)
AND a human looked at the 12 eye-check frames. Gate numbers never
override Boss's ears/eyes — "delay" and VFX quality are judged by Boss,
not by a score. If a gate fails, fix the spec/builder and re-render; do
not weaken the gate to make it pass. **Margin band (§5)**: gerbang yang
lolos tapi margin-nya kritis (<2%) tetap ditandai — lihat ringkasan CLI
`11/11 PASS, N kritis (...)` dan periksa mata.

## 1. Build a clip (the whole flow)

```bash
W=~/workspace/motion-klip/super-engine-rust
cd $W
# Bila build gagal `unable to find -lx264`: symlink dev hilang dari
# target/.../dist/lib (terjadi bila ffmpeg-sys di-build ulang).
bash scripts/ensure-libx264.sh
cargo build --release -p clipvid-cli   # binary: target/release/clip
# Toolchain: 1.100.1 (rust-toolchain.toml). cargo di ~/.cargo/bin.
./target/release/clip --help
```

New clip:

1. **Copy the template spec**: `crates/clipvid-spec/examples/nyolong/clip.json`
   → `clips/<nama>/clip.json` (atau kerja di `crates/clipvid-spec/examples/<nama>/`).
2. **Media** in `<klip>/media/`: VOD 1 file, word-track JSON (from real
   VTT — convert, never fabricate timings), SFX/BGM, font, outro,
   watermark, grain. Symlink big files (VOD), don't copy.
3. **Write `clip.json`** from the Nyolong example: segments (VOD window +
   voice window from real VTT), facecam geometry (from that clip's
   `hf/index.html`), SFX + measured impact frames, VFX, master gain
   (start from -8.6, calibrate from `audio analyze` — §4).
4. **Validate**: `cargo test --release -p clipvid-spec` (validator unit
   tests). The loader also validates on every run and fails fast naming
   the field. Fix the spec, not the validator.
5. **Smoke first** (never jump to a full render):
   ```bash
   B=./target/release/clip --spec clips/<nama>/clip.json --media-dir clips/<nama>/media
   $B timeline        # structure = what you intended?
   $B inspect         # no missing media/fonts, no clipped text
   $B render 0s..3s -o out/smoke.mp4   # first 3 s (range: `10s..20s`, atau frame `0..180`)
   $B frame 200,500                       # single frames as PNG
   $B strip -n 12                         # contact sheet, overall flow
   ```
   **P-7 preflight RAM**: sebelum `render`, engine mengukur durasi VOD
   (ffprobe) + `MemAvailable` dan MENOLAK bila
   `durasi_vod_menit × 23 MB + 1,5 GB` melebihi RAM yang tersedia —
   supaya tidak mati OOM di tengah jalan. Bila ditolak: potong VOD ke
   jendela yang dibutuhkan (metode Moni) lalu build ulang. Pesan
   penolakan menyebut angka estimasi + workaround-nya.
6. **Full render**: `$B render -o out/<klip>.mp4` (Nyolong 16.9 s ≈ 4.5 min).
   Setiap render/gates/thumbnail menulis run report
   `work/runs/<run-id>/report.json` (P-4): spec_sha256, video/audio hash,
   binary md5, git/fframes rev, rustc, range, frames, wall time, peak RSS,
   output md5 + ffprobe. Field yang tidak terukur = `null`, bukan tebakan.
7. **Audit** (see §5): `clip gates` → 11/11.
8. **Preview 480p** for Boss + eye-check 12 frames, immediately after render.

## 2. The spec (`clip.json`)

One file, one clip. Schema v1 (full reference: `references/spec-format.md`):

- `clip, title, fps, width, height, total_frames` — canvas is 1080x1920
  @60fps (Motion Klip standard; other sizes warn, not fail).
- `vod` — one file, video+audio together.
- `facecam {crop, display, clip_rect}` / `gameplay {crop, display, clip_rect}` —
  `display` + `clip_rect` are authoritative (absolute canvas coords);
  `crop` documents where the numbers came from.
- `segments[]` — `frames`, `clip_window` (VOD seconds incl. 0.5 s pre-roll
  when `fade_in`), `voice_window` (global clip seconds), `vod_window_start`,
  `grade {sat, con, bri}`, `fade_in/out`, optional `push_in` / `zoom_punch`.
  `total_frames` must equal sum(segments) + outro.frames.
- `captions {file, font, font_file, size, weight, mode, clock, rect, ...}` —
  word-track JSON from real VTT. Font resolves by FAMILY name ("Kanit",
  not "Kanit Black"). Mode Reveal + clock Global for Motion Klip.
  **Gaya v5** (sejak perbaikan caption Fase 4): italic sintetis skewX 12°,
  kata hero (`hero_words`, cocok teks persis) 80px UPPERCASE saat aktif,
  gradasi emas + gloss 3 lapis di kata aktif/hero, stroke hitam 6px
  (hero 7px) + depth, pop kata + crossfade 5,4f ke settled — lihat
  `references/components.md` §WordCaptions. `mode: Highlight` = satu chunk
  penuh terlihat sejak kata pertama (perilaku v5); `Reveal` = kata muncul
  saat diucapkan (default pilot Nenek — cue panjang, "Damn." baru
  diucapkan 2,9 dtk setelah cue mulai).
- `bgm[]` — file, global range, fades, `duck: none | under_voice | depth`.
- `sfx[]` — file, **frame** (measured impact, onset 1–2f early), gain_db.
- `vfx {sticker_style, stickers[], badge?, cash_pop?, gold_flash?}`.
- `watermark, banner, grain, torn_cut, vignette, outro, master_gain_db`.

Validation is structural (files exist, ranges sane, no overlaps, cue rules)
+ the captions file itself is parsed and checked (cues sorted, words inside
their cue). Errors name the field. Unknown fields are REJECTED
(`deny_unknown_fields`) — a typo fails loudly instead of being ignored.

## 3. Components (what the builder can draw)

Ported 1:1 from the Fase 1 prototype (`references/components.md`):

- **Facecam** — `Clip` VOD + torn-cut white border ~16–18 px (NOT a fade),
  eye midpoint x540 portrait. If the facecam window touches a source edge,
  align the window edge (never the face centre) — Misi Epic v4 black strip.
- **WordCaptions** — fframes `Captions` (Reveal + Global clock, dari
  word-track JSON) + renderer gaya v5 sendiri (`components::render_captions_v5`,
  bukan preset fframes — preset mengukur semua kata pada 1 ukuran font,
  kata hero 80px UPPERCASE butuh lebar ukur sendiri). Gaya v5, SEMUA angka
  diukur dari `Bugatti12.tsx` + frame render v5: italic sintetis skewX -12°
  (terukur 11,5–12°), kata hero 80px (biasa 72px) + UPPERCASE saat aktif,
  gradasi emas aktif `#FFF8BE→#FFE100→#FF8E00` / hero `#FFFFFF→#FFE500→#FF6200` /
  settled putih `#FFFFFF→#F2F6FC→#DAE2F0`, gloss putih 24%→0 di 28%,
  bloom 2 lapis blur (18px op 0,6 + 6px op 0,78), depth `#0A0A0E` + stroke
  (depth 5, hero 6), stroke hitam terlihat 6px (hero 7px), pop kata
  (damped oscillation `wordPop`) + crossfade aktif→settled 5,4f.
  Kata hero = `captions.hero_words` di spec (cocok teks persis, spt `HERO`
  v5). `mode: Highlight` menampilkan satu chunk penuh sejak kata pertama
  (perilaku v5); `Reveal` menyembunyikan kata upcoming. Hanya suara Windah
  yang di-subtitle.
- **HitVfx** — NOT in the builder yet as a per-hit sprite (Tawuran v2d
  flash + ring + speed lines). Nyolong-style VFX that ARE in the builder:
  sticker, badge, cash-pop, gold flash — all data-driven, SVG only
  (shaders need a GPU; the VM has none).
- **Cards/Badges** — static SVG (cached), text measured from the font.
- **Outro** — 4 s outro file as the last scene.

If a clip needs a component that is not in the builder: add it to
`components.rs` + its spec fields + a unit test FIRST, then use it from
JSON. Never fake it with an ffmpeg step.

## 4. Audio (the part that bites)

- **Voice = one AudioTrack per VTT cue** (derived from the captions file,
  not hardcoded) + **gap-filler** tracks (VOD audio in inter-cue gaps,
  WITHOUT `.voice()`). Ducking in fframes is RANGE-based: one voice track
  per segment = flat ducking (1.01x in Fase 1 render #1). Per-cue tracks
  give dynamic ducking (1.83x). Fades: 0.05 s in / 0.0833 s out on outer
  chunks, 5 ms micro-fades on inner splices.
- **BGM** per part (hook/setup/fight) + crossfades; `duck_under_voice()`
  (-12 dB) or `duck {depth_db}` (-6 dB in Nyolong).
- **SFX** at measured impact frames, onset 1–2f BEFORE visual contact
  (Tawuran v2b/v2c: "on time" still sounds late; onset burst = contact).
  SFX and VFX share the same hit list — one source, never two.
- **Loudness**: NEVER `normalize_lufs` per track in a multi-track mix
  (breaks the balance). Measure the mix with `audio analyze`, trim
  `master_gain_db` (non-linear — the -1 dBFS limiter shaves ~1.9 dB at
  gain 0, so iterate 2–3x), verify independently with ffmpeg `ebur128`.
  Target -14 LUFS ±0.5, TP ≤ -1 dBTP. Output audio is 48 kHz since
  Fase 5e (L2, GO Boss 5 Des 11:22 WIB) — `sample_rate: 48000` in
  `EncoderOptions`; the old 44.1 kHz default was an fframes default,
  not an engine limitation.
- **Dissolve is pre-roll**: 0.5 s BEFORE the cut (audio still hard-cuts
  at the boundary, like v5). `Overlap::Previous(0.5)` extends the scene
  30f — fade-out MUST anchor to the REAL scene length (nominal + 30f),
  or you get a 30-frame black hole (Fase 1 §6.3, caught by gate G6b).

## 5. Verify (gates suite — native Rust, `clip gates`)

```bash
# 1) Write the gates spec: copy fase2-gates/specs/nyolong_f1.json ->
#    fase2-gates/specs/<klip>.json, fill from clip.json + measurements
#    (SFX/BGM templates, probe crops, thresholds — see references/gates.md).
#    Calibrate G6b min_game_luma per clip: measure the darkest LEGIT frame
#    in the dissolve window first; never copy-paste 12 blindly.
#    Gates spec WAJIB punya field `render` → path file mp4 yang diaudit.
# 2) Consistency first:
python3 tools/check_spec_consistency.py --clip <clip>.json \
    --gates ../../fase2-gates/specs/<klip>.json
# 3) Run the suite — PRIMARY (native, semua 11 gerbang di Rust):
./target/release/clip gates --spec fase5e/<klip>_5e.json \
    --out work/parity/gates_<klip>_ws \
    --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10
# Exit 0 = 11/11 PASS. Exit 1 = something failed — read gates_report.md.
# Fallback (hanya bila binary native tidak tersedia):
cd fase2-gates && python3 run_gates.py --spec specs/<klip>.json
```

Gates: G1 SFX sync (decomposition, not raw correlation), G2 BGM+ducking,
G3 loudnorm, G4 dominance+A/V, G5 word audit, G6 CUT COUNT, **G6b
black-hole regression** (luma probe in [B-30, B+30] of every dissolve),
G7 frame identity, G8 VFX presence, G9 eye-check (**human verdict still
required** — probe numbers + contact sheet only), G10 outro residue.
The negative fixture (`fixtures/nyolong_blackhole_f472_502.mp4`) MUST fail
G6b/G6/G7/G9 — if it passes, the suite is broken, not the clip.

**Margin band** (roadmap §10, jangan longgarkan ambang): tiap gerbang
yang lolos juga melaporkan `margin` (jarak relatif dari ambang) +
`margin_band`: **aman** >5%, **waspada** 2–5%, **kritis** <2%.
Ringkasan CLI: `11/11 PASS, N kritis (G4, ...)` — gerbang kritis wajib
diperiksa mata sebelum final, walau statusnya PASS. `G6` (biner) tidak
punya margin, hanya band. Detail per gerbang: `references/gates.md`.

## 6. Render profiles & run reports

Profiles `smoke / preview / review / final` (from HyperFrames): smoke =
short range renders for structure checks; final = full render. Every
`render` / `gates` / `thumbnail` writes `work/runs/<run-id>/report.json`
(P-4) — spec_sha256, video/audio hash, binary md5, git/fframes rev,
rustc, range, frames, wall time, peak RSS, output md5 + ffprobe; field
yang tidak terukur = `null`. Fail fast: invalid spec / missing media /
disk < 2 GB / RAM tidak cukup (P-7 preflight) = clear error before
rendering, not halfway. Never run a render together with Whisper or
another render/benchmark on the same CPU.

## 7. Thumbnail (native Rust, `clip thumbnail`)

```bash
./target/release/clip thumbnail --spec clips/<nama>/thumbnail.json
# Preflight: venv + model ONNX + semua aset + md5 aset HD dicek dulu
# (fail-fast bila hilang). Tahap upscale = PINNED ARTIFACT, bukan
# re-eksekusi — GFPGAN PyTorch tidak deterministik (2 run → PSNR
# 54,80 dB antar-run); aset HD yang sudah tervalidasi dipakai ulang
# dengan md5 tercatat, supaya md5 output tetap identik.
```

- `thumbnail.json`: spec per klip (aset facecam/gameplay, teks strip,
  kontrol, geometri 3 format: 9:16 / 16:9 / 3:4 — plus 2:3 untuk Shorts,
  lihat `ATURAN_THUMBNAIL.md` + safe-zone).
- Models (ONNX, hash tercatat): U2Net cutout, Real-ESRGAN upscale,
  GFPGAN face restore, RetinaFace, ParseNet. `ort` 1.16.3 di-vendor
  (di-yank dari crates.io).
- **GFPGAN deterministik**: `randomize_noise=False` (fixed noise) —
  TERBUKTI bit-identik antar-run. Opsi `weight` GFPGAN = no-op
  (tidak berpengaruh ke output, jangan diutak-atik).
- Verifikasi: audit 22/22 + SSIM >0,999 vs jalur Python (blind test 5c).
  Output: 3 format HD (9:16, 16:9, 3:4) + 2:3 Shorts.

## 8. Commands (`clip`, satu binary)

| Perintah | Fungsi | Status |
|---|---|---|
| `render [RANGE] [-o out.mp4]` | Render klip (default) | ✅ produksi |
| `frame N[,M]` | Frame tunggal → PNG | ✅ produksi |
| `strip -n N` | Contact sheet | ✅ produksi |
| `onion` | Blend beberapa frame | ✅ produksi |
| `svg` | Frame → SVG | ✅ produksi |
| `timeline` | Struktur scene/durasi/audio | ✅ produksi |
| `inspect` | Media/font/teks terpotong, tanpa render | ✅ produksi |
| `audio analyze` | Ukur mix audio | ✅ produksi |
| `preview` | Play realtime (butuh GPU window) | ⚠️ tidak di VM |
| `gates --spec … [--gates-native …]` | Audit 11 gerbang native | ✅ produksi |
| `thumbnail --spec …` | Thumbnail native 3 format + 2:3 | ✅ produksi |
| `init` | Draf clip.json dari VOD+VTT+jendela | 🔜 roadmap Minggu 4–5 — BELUM ADA, jangan pakai |
| `review` | Preview 480p + contact sheet + gates md | 🔜 roadmap Minggu 4–5 — BELUM ADA, jangan pakai |
| `migrate` | Migrasi schema clip.json v1→v2 | 🔜 roadmap Minggu 4–5 — BELUM ADA, jangan pakai |

Semua perintah memakai satu `clip.json`, satu workspace, satu binary.
Perintah roadmap (init/review/migrate) HANYA dikerjakan setelah
workspace stabil + ter-push (roadmap §12) — jangan mulai dulu.

## 9. Pitfalls (read `references/pitfalls.md` before debugging)

The short list: black-hole dissolve (fade anchored to nominal duration);
flat ducking (voice per segment); game audio lost in gaps (no gap-filler);
grade in linearRGB (missing `color-interpolation-filters="sRGB"`);
vignette % = FULL dimensions; absolute image coords; libx264 symlink lost
on `cargo clean` / rebuild ffmpeg-sys (run `scripts/ensure-libx264.sh`;
NEVER fix with `.cargo/config.toml` rustflags `-L`); font family name vs
subfamily; `select` frame extraction from a 3 GB VOD is ~15–20 min for
3 frames (extract once, cache, reuse).

## 10. Outside the engine (do NOT move in)

YouTube upload (`yt_manager.py` — duplicate check + oar2 verification),
Drive save (Gdrive chat, save ONLY), source download (Moni method). The
engine takes ONE file + ONE spec and outputs ONE final mp4 + a gates
report + run report. Nothing else.

---
name: clipvid-video
description: >-
  Build Motion Klip Shorts (Windah Basudara GTA VI, channel @kacaunk) with
  ClipVid — the Rust super engine (fframes core + Remotion clip knowledge +
  HyperFrames orchestration). Use whenever the user wants a clip built,
  rendered, audited or fixed with ClipVid, or asks about the ClipVid spec
  format, template, components or audit gates. Covers one clip = one
  clip.json (validated JSON spec), the generic template crate, facecam PiP
  with torn-cut border, word captions from real VTT, per-hit SFX/VFX,
  BGM ducking, -14 LUFS loudness, and the 11-gate audit suite (one command).
  Does NOT cover YouTube upload, Drive save, HD thumbnails, or source
  download — those stay outside the engine (see §8).
---

# Making Motion Klip clips with ClipVid

ClipVid renders a clip from **one validated JSON spec** (`clip.json`) with a
generic Rust builder on top of fframes v1.4.2 (CPU backend, no GPU, no
browser). A new clip = copy the template, write the spec, render, audit.
You do **not** write Rust per clip — unless the clip needs a component the
builder does not have yet (then add the component first, see §6).

Read `references/spec-format.md` for the full `clip.json` schema,
`references/components.md` for the components + audio patterns,
`references/gates.md` for the audit suite, and `references/pitfalls.md`
for the traps found in Fase 0/1/2 (each cost a broken render once).

Template: `fase3-skill/template/` (crate `clipvid-template`, lib `clipvid`,
bin `clip`). Example clip: `template/examples/nyolong/clip.json` (Nyolong
v5, ported 1:1 from the Fase 1 prototype — the reference implementation).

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

A render is not final until the Fase 2 suite passes (`run_gates.py`,
11/11) AND a human looked at the 12 eye-check frames. Gate numbers never
override Boss's ears/eyes — "delay" and VFX quality are judged by Boss,
not by a score. If a gate fails, fix the spec/builder and re-render; do
not weaken the gate to make it pass.

## 1. Build a clip (the whole flow)

```bash
T=~/workspace/motion-klip/super-engine-rust/fase3-skill/template
export CARGO_TARGET_DIR=~/workspace/motion-klip/super-engine-rust/fase0-trial/target
cd $T && cargo build --release        # ~1 min incremental (ffmpeg reused)
# Bila build gagal `unable to find -lx264`:
bash ~/workspace/motion-klip/super-engine-rust/scripts/ensure-libx264.sh
```

New clip:

1. **Copy the template**: `cp -r template clips/<nama>/` (or work in the
   template dir for experiments).
2. **Media** in `<klip>/media/`: VOD 1 file, word-track JSON (from real
   VTT — convert, never fabricate timings), SFX/BGM, font, outro,
   watermark, grain. Symlink big files (VOD), don't copy.
3. **Write `clip.json`** from `examples/nyolong/clip.json`: segments
   (VOD window + voice window from real VTT), facecam geometry (from that
   clip's `hf/index.html`), SFX + measured impact frames, VFX, master gain
   (start from -8.6, calibrate from `audio analyze` — §4).
4. **Validate**: `cargo test --release` (validator unit tests + Nyolong
   fidelity test). The loader also validates on every run and fails fast
   naming the field. Fix the spec, not the validator.
5. **Smoke first** (never jump to a full render):
   ```bash
   B=./target/release/clip --spec examples/nyolong/clip.json
   $B timeline        # structure = what you intended?
   $B inspect         # no missing media/fonts, no clipped text
   $B render 0..180 -o out/smoke.mp4     # first 3 s
   $B frame 200,500                       # single frames as PNG
   $B strip -n 12                         # contact sheet, overall flow
   ```
6. **Full render**: `$B render -o out/<klip>.mp4` (Nyolong 16.9 s ≈ 4.5 min).
7. **Audit** (see §5): gates spec from `clip.json` + measurements →
   `check_spec_consistency.py` → `run_gates.py` → 11/11.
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

## 5. Verify (gates suite, Fase 2)

```bash
# 1) Write the gates spec: copy fase2-gates/specs/nyolong_f1.json ->
#    specs/<klip>.json, fill from clip.json + measurements
#    (SFX/BGM templates, probe crops, thresholds — see references/gates.md).
#    Calibrate G6b min_game_luma per clip: measure the darkest LEGIT frame
#    in the dissolve window first; never copy-paste 12 blindly.
# 2) Consistency first:
python3 tools/check_spec_consistency.py --clip <clip>.json \
    --gates ../../fase2-gates/specs/<klip>.json
# 3) Run the suite (one command, ~90 s for Nyolong):
cd ../../fase2-gates && python3 run_gates.py --spec specs/<klip>.json
# Exit 0 = 11/11 PASS. Exit 1 = something failed — read gates_report.md.
```

Gates: G1 SFX sync (decomposition, not raw correlation), G2 BGM+ducking,
G3 loudnorm, G4 dominance+A/V, G5 word audit, G6 CUT COUNT, **G6b
black-hole regression** (luma probe in [B-30, B+30] of every dissolve),
G7 frame identity, G8 VFX presence, G9 eye-check (**human verdict still
required** — probe numbers + contact sheet only), G10 outro residue.
The negative fixture (`fixtures/nyolong_blackhole_f472_502.mp4`) MUST fail
G6b/G6/G7/G9 — if it passes, the suite is broken, not the clip.

## 6. Render profiles & run reports

Profiles `smoke / preview / review / final` (from HyperFrames): smoke =
short range renders for structure checks; final = full render. Every
render writes its md5 + duration; record them in the clip's VERIFIKASI.md
next to the gates report. Fail fast: invalid spec / missing media / disk
< 2 GB = clear error before rendering, not halfway. Never run a render
together with Whisper or another render/benchmark on the same CPU.

## 7. Pitfalls (read `references/pitfalls.md` before debugging)

The short list: black-hole dissolve (fade anchored to nominal duration);
flat ducking (voice per segment); game audio lost in gaps (no gap-filler);
grade in linearRGB (missing `color-interpolation-filters="sRGB"`);
vignette % = FULL dimensions; absolute image coords; libx264 symlink lost
on `cargo clean` (run `scripts/ensure-libx264.sh`; NEVER fix with
`.cargo/config.toml` rustflags `-L`); font family name vs subfamily;
`select` frame extraction from a 3 GB VOD is ~15–20 min for 3 frames
(extract once, cache, reuse).

## 8. Outside the engine (do NOT move in)

YouTube upload (`yt_manager.py` — duplicate check + oar2 verification),
Drive save (Gdrive chat, save ONLY), HD thumbnail set (Real-ESRGAN +
GFPGAN), source download (Moni method). The engine takes ONE file + ONE
spec and outputs ONE final mp4 + a gates report. Nothing else.

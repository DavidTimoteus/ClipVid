# HyperFrames Motion Klip — tuned setup

HyperFrames setup used to render Motion Klip Shorts (Windah Basudara GTA VI
clips, 1080×1920 60fps) on a small no-GPU VM — tuned until its render beat
Remotion on the same clip: **18 min 31 s vs 25 min** (trial render was
31 min 49 s before tuning).

This repo is the system as it runs on the build machine, published so it can
be audited. It is a snapshot of the working project, not a general-purpose
starter: file names and paths assume the Motion Klip workflow.

## What is inside

- `hf/` — the HyperFrames project (composition + wrapper):
  - `index.html` + `words.js` — the trial composition (Bugatti #12 clip,
    VOD 161.74–207.0 + 4 s outro). The composition is the example; swap the
    media + words for a new clip.
  - `render.sh` — the tuned render wrapper. **Always render through this**
    (or `npm run render`), never the raw CLI. It validates input, checks
    Chrome/FFmpeg/disk/RAM, traps cleanup, and writes a run report JSON to
    `work/runs/<run-id>/` (versions, wall time, peak RSS, asset hashes,
    output md5).
  - `package.json` — scripts: `render` (final), `render:smoke` /
    `render:preview` / `render:review` / `render:final` (profiles, see
    below), `render:draft` (iteration), `render:slice` (5 s test),
    `render:raw` (escape hatch), `lint`, `check`, `snapshot:smoke`,
    `benchmark:baseline`. `hyperframes@0.10.10` is a local exact
    devDependency with `package-lock.json` (Fase 1, 4 Des 2026) — no `npx`
    anywhere in the project anymore.
  - `AGENTS.md` / `CLAUDE.md` — house rules for the project.
  - `gsap.min.js` — local GSAP (no CDN fetches at render time).
- `SETUP_HYPERFRAMES.md` — full research: why the trial was slow, the
  root cause (CLI low-memory mode on <8 GB RAM forcing screenshot capture),
  benchmarks (workers, beginFrame, draft), and the tuned configuration.
  Includes §10, a claim-by-claim verification of an external audit.
- `LAPORAN_AKHIR_TRIAL.md` — trial verdict (quality equal to Remotion,
  render slower before tuning).
- `RENCANA.md`, `VERIFIKASI.md`, `VERIFIKASI_v2.md`, `VERIFIKASI_v3.md` —
  trial plan + gate verifications (10/10 gates each version).
- `scripts/apply-vm-tuning.sh` — re-apply the VM tuning on a fresh machine
  (cache permissions, TMPDIR, RAM guard prerequisites).

## How to run

Prerequisites: Node 24, ffmpeg 8.x. HyperFrames CLI 0.10.10 is a local
dependency: run `npm ci` once in `hf/` (installs from `package-lock.json`).

```bash
cd hf
npm run check        # lint the composition first
npm run render:slice # 5 s draft test before a full render
npm run render -- --output ../out/klip.mp4
```

## Render profiles (Fase 1, 4 Des 2026)

Profiles differ by quality / fps / range — NOT by resolution: CLI 0.10.10
has no 720p/540p preset (`--resolution` only offers
landscape/portrait/4k/square), so every profile renders the same
1080×1920 composition. This deviates from the audit's §5.1 table, which
assumed resolution presets exist.

| Profile | Quality | FPS | Range | Use |
|---|---|---:|---|---|
| `smoke` | draft | 15 | 0–2 s | Composition not broken |
| `preview` | draft | 30 | changed range | Evaluate a visual edit |
| `review` | standard | 30 | full | Editorial review |
| `final` | high | 60 | full | Publication (default) |

```bash
npm run render:smoke -- --output ../work/bench/smoke.mp4
PROFILE=preview START=12 END=16 npm run render -- --output ../work/bench/preview.mp4
```

Audio-only changes (BGM/SFX) never re-render video: mix into the final with
video stream-copy, re-measure the offset, re-loudnorm to −14 LUFS, re-run the
audio gates. See `RENCANA_KERJA_CEPAT.md` in the Motion Klip workspace for
the <50-minute workflow (not included here).

## What is NOT in this repo (bring your own)

These files live in the local project and are intentionally excluded:

- `hf/master.webm` — the source footage (single file, video + audio
  together; the Moni method: full window, no `-ss`, mux `-c copy`).
  Drop your own 1080p60 source file here with this name.
- `hf/outro_1080p60.mp4` — the 4 s campaign outro.
- `hf/watermark_kacaunk.png`, `hf/watermark_resmi.png` — channel watermarks.
- `hf/Kanit-Black.ttf` — subtitle font.
- `hf/grain.png` — film-grain overlay.
- `out/` (render outputs) and `work/bench/` (benchmark logs + videos).

## Machine limits (measured, this VM)

- 4 vCPU shared (~1.5 effective cores), 7.7 GB RAM, no GPU, 150 GB disk.
- RAM 7,934 MB < the CLI's 8,192 MB low-memory threshold, so
  `PRODUCER_LOW_MEMORY_MODE=false` + `PRODUCER_FORCE_SCREENSHOT=false`
  are set by `render.sh` — with 1 worker only (2 workers are 39% slower
  here). Watch `free -m`; do not run Whisper/heavy jobs during a render.
- `/tmp` is a 512 MB tmpfs: `TMPDIR` and the frames cache are redirected
  to disk by `render.sh`.
- One render at a time per account (CLI lock); `render.sh` uses
  `--no-wait` to fail fast on a held lock.
- `zram` is impossible (no kernel module), `/proc/sys` is read-only
  (swappiness locked at 1), swap is 1 GB and already exists.
- `--resolution` has no 720p option in CLI 0.10.10; there is no 4K/WebGPU
  path on this machine.

## Audit notes

- The CLI's `--strict` lint is deliberately NOT enforced in the shared
  wrapper: another live composition (Nyolong) carries 18
  `video_nested_in_timed_element` lint errors (one structural pattern,
  timed wrapper + timed video), and `--strict` would block its renders.
  This trial project itself is clean — `npm run check` 4 Des 2026: **0
  errors** (171 warnings: 164 `line_unread` + 6 layout + 1 lint) — so it
  is a candidate for `--strict` in the future; not enabled yet. Lint is
  checked via `npm run check` after composition changes.
- Local skills 0329/0026 (hyperframes) are outdated vs CLI 0.10.10:
  `--workers` is 1–24, `--quality` defaults to `looks`, and flags such as
  `--start/--end`, `--resume`, `--frames-cache-dir`,
  `--experimental-fast-capture` are absent from them. Trust
  `render --help` + upstream docs over the skills.
- The trial's v3 (record scratch) is the final trial version; the clip
  itself is live on YouTube as a Remotion v2 render, not from this repo.

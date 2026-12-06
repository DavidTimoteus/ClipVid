# Run report (P-4) — `work/runs/<run-id>/report.json`

Setiap `clip render` / `clip gates` / `clip thumbnail` yang nyata menulis
satu laporan JSON. Ditulis dari `crates/clipvid-cli/src/bin/clip.rs`
(melalui `run_report.rs`) — penulisan tidak pernah mengubah exit code
perintah (best-effort; gagal menulis → satu baris warning ke stderr).

## Lokasi

`work/runs/<run-id>/report.json`, relatif terhadap CWD saat `clip`
dijalankan. `run-id` = `<command>-<epoch>` (+ suffix `-2`, `-3` bila
bertabrakan di detik yang sama). `clip --help` / tanpa `--spec` tidak
menulis laporan.

## Field

| Field | Isi | Bila tidak terukur |
|---|---|---|
| `run_id` | ID run | — |
| `command` | render / gates / thumbnail (atau subcommand fframes: frame, strip, …) | — |
| `started_utc` | Waktu mulai (UTC, ISO) | `null` |
| `spec` | Path spec seperti diberikan | `null` |
| `spec_sha256` | sha256sum file spec | `null` |
| `video_hash` | Render: hash stream video output (muxer md5 ffmpeg). Gates: `render_md5` dari gates_report.json (= md5 file render) | `null` |
| `audio_hash` | Render: hash stream audio output (muxer md5 ffmpeg) | `null` (gates/thumbnail tidak mengukur audio) |
| `binary_md5` | md5 `target/release/clip` yang sedang jalan | `null` |
| `git_rev` | `git rev-parse HEAD` saat build (build.rs) | `null` (workspace ini bukan checkout git — di-upload via API) |
| `fframes_rev` | Rev commit fframes dari `Cargo.lock` (build.rs) | `null` |
| `rustc` | `rustc --version` saat build (build.rs) | `null` |
| `range` | Range render, mis. `0s..2s` | `null` |
| `frames` | `total_frames` dari spec | `null` |
| `wall_seconds` | Waktu total perintah (detik, 2 desimal) | — |
| `stage_seconds` | Waktu per tahap (decode/audio/render/encode/mux) | **Selalu `null` sampai tracing (§7.2) mendarat** — engine belum mengeksposnya |
| `peak_rss_mb` | VmHWM proses `clip` sendiri (`/proc/self/status`, Linux) — proses anak ffmpeg TIDAK termasuk | `null` |
| `success` | Exit code perintah 0 atau bukan | — |
| `output` | `{path, md5, ffprobe}` file output (ffprobe JSON lengkap) | `null` (thumbnail: path tidak ditebak — lihat `extra.note`) |
| `extra` | Per perintah: gates → `verdict/gates_pass/gates_total/outdir`; thumbnail → `note`; render → (kosong) | `{}` |

## Prinsip kejujuran

Field yang tidak bisa diukur ditulis `null` — TIDAK PERNAH difabrikasi.
`stage_seconds: null` bukan 0; `git_rev: null` bukan hash palsu.
Contoh nyata: `work/runs/gates-1796577322/report.json` (Nenek,
11/11 PASS) dan `work/runs/render-1796577383/report.json` (range
`0s..2s`, video/audio hash terisi, peak RSS 3547,93 MB).
Run yang ditolak preflight RAM (P-7) juga menulis laporan
(`success: false`, `wall_seconds` kecil, output md5 null).

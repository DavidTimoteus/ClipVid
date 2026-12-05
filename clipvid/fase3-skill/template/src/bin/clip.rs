//! Binary `clip` — render klip ClipVid dari satu `clip.json`.
//!
//! Pakai: `clip --spec <clip.json> [--media-dir <dir>] <perintah fframes>`
//! Perintah fframes: `render [RANGE] [-o out.mp4]`, `frame`, `strip`,
//! `inspect`, `audio analyze`, `timeline` (lihat `clip --help`).
//!
//! Contoh:
//! ```bash
//! clip --spec examples/nyolong/clip.json timeline
//! clip --spec examples/nyolong/clip.json render 0..180 -o out/smoke.mp4
//! clip --spec examples/nyolong/clip.json render -o out/nyolong.mp4
//! ```

use std::process::ExitCode;

fn main() -> ExitCode {
    clipvid::run_cli()
}

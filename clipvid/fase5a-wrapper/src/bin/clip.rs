//! Binary `clip` — render klip ClipVid dari satu `clip.json` (fframes),
//! DITAMBAH Fase 5a: dua subcommand pembungkus di depan.
//!
//! Pakai:
//! ```bash
//! clip gates --spec <gates-spec.json> [--out <dir>] [--gates G1,G2]
//! clip thumbnail --spec <thumbnail.json>
//! clip --spec examples/nyolong/clip.json <perintah fframes>
//! ```
//! Perintah fframes: `render [RANGE] [-o out.mp4]`, `frame`, `strip`,
//! `inspect`, `audio analyze`, `timeline` (lihat `clip --help`).
//!
//! `gates` / `thumbnail` HARUS jadi argumen pertama; bila bukan, perintah
//! diteruskan ke `clipvid::run_cli()` seperti template Fase 3 (perilaku
//! render tidak berubah).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("gates") => clipvid::wrapper::run_gates(&args[2..]),
        Some("thumbnail") => clipvid::wrapper::run_thumbnail(&args[2..]),
        _ => clipvid::run_cli(),
    }
}

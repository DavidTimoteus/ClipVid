//! Binary `clip` — render klip ClipVid dari satu `clip.json` (fframes),
//! DITAMBAH Fase 5a: dua subcommand pembungkus di depan; Fase 5b:
//! `clip gates` mendapat flag `--gates-native` (gerbang yang jalan
//! native di Rust; tanpa flag = perilaku 5a, semua Python).
//!
//! Pakai:
//! ```bash
//! clip gates --spec <gates-spec.json> [--out <dir>] [--gates G1,G2]
//! clip gates --spec <gates-spec.json> --gates-native G6,G3,G10,G8,G6b,G9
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
        Some("gates") => clipvid_cli::wrapper::run_gates(&args[2..]),
        Some("thumbnail") => clipvid_cli::wrapper::run_thumbnail(&args[2..]),
        _ => clipvid::run_cli(),
    }
}

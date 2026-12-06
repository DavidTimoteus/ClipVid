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
//! clip migrate <clip.json> [--force]
//! clip --spec examples/nyolong/clip.json <perintah fframes>
//! ```
//! Perintah fframes: `render [RANGE] [-o out.mp4]`, `frame`, `strip`,
//! `inspect`, `audio analyze`, `timeline` (lihat `clip --help`).
//!
//! `gates` / `thumbnail` / `migrate` HARUS jadi argumen pertama; bila bukan, perintah
//! diteruskan ke `clipvid::run_cli()` seperti template Fase 3 (perilaku
//! render tidak berubah).
//!
//! P-4 run report: setiap `render` / `gates` / `thumbnail` yang nyata
//! menulis `work/runs/<run-id>/report.json` (lihat `run_report`).
//! Penulisan laporan tidak pernah mengubah exit code.

use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let (cmd_name, code) = match command {
        "gates" => ("gates", clipvid_cli::wrapper::run_gates(&args[2..])),
        "thumbnail" => ("thumbnail", clipvid_cli::wrapper::run_thumbnail(&args[2..])),
        "migrate" => ("migrate", clipvid_cli::wrapper::run_migrate(&args[2..])),
        // Jalur fframes: subcommand bisa sesudah --spec (mis. `clip --spec
        // X render ...`), jadi cari token subcommand yang dikenal untuk
        // nama laporan; default "render" bila tidak ada.
        _ => {
            let fframes_cmd = args
                .iter()
                .find(|a| {
                    matches!(
                        a.as_str(),
                        "render" | "frame" | "strip" | "onion" | "svg" | "timeline"
                            | "inspect" | "audio" | "preview"
                    )
                })
                .map(|s| s.as_str())
                .unwrap_or("render");
            (fframes_cmd, clipvid::run_cli())
        }
    };
    // Run report: hanya untuk pekerjaan nyata (bukan --help / tanpa --spec).
    // Best-effort — gagal menulis laporan tidak mengubah exit code.
    if clipvid_cli::run_report::is_real_work(cmd_name, &args) {
        clipvid_cli::run_report::write_run_report(cmd_name, &args, t0, code);
    }
    code
}

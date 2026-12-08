//! Binary `clip` — render klip ClipVid dari satu `clip.json` (fframes),
//! DITAMBAH Fase 5a: dua subcommand pembungkus di depan; Fase 5b:
//! `clip gates` mendapat flag `--gates-native` (gerbang yang jalan
//! native di Rust; tanpa flag = perilaku 5a, semua Python).
//!
//! Pakai:
//! ```bash
//! clip gates --spec <gates-spec.json> [--out <dir>] [--gates G1,G2]
//! clip gates --spec <gates-spec.json> --gates-native G6,G3,G10,G8,G6b,G9
//! clip migrate <clip.json> [--force]
//! clip review --spec <clip.json> --render <render.mp4> --gates-spec <gates-spec.json> [--out <dir>]
//! clip init --vod <vod.mp4> --vtt <captions.vtt> --window A..B --output <clip.json>
//! clip hits suggest --spec <clip.json> --render <render.mp4> [--reference f1,f2,...]
//! clip render --audio-only --reuse-video <render-lama.mp4> --spec <clip.json> -o <out.mp4> --run-report <work/runs/render-*/report.json>
//! clip chunk-render --spec <clip.json> -o <out.mp4> [--chunk-frames 640] [--resume]
//! clip render --chunk-frames 640 [--resume] --spec <clip.json> -o <out.mp4>
//! clip --spec examples/nyolong/clip.json <perintah fframes>
//! ```
//! Perintah fframes: `render [RANGE] [-o out.mp4]`, `frame`, `strip`,
//! `inspect`, `audio analyze`, `timeline` (lihat `clip --help`).
//!
//! `gates` / `migrate` / `review` / `init` / `hits` HARUS
//! jadi argumen pertama; bila bukan, perintah diteruskan ke
//! `clipvid::run_cli()` seperti template Fase 3 (perilaku render tidak
//! berubah).
//!
//! P-4 run report: setiap `render` / `gates` / `review`
//! yang nyata menulis `work/runs/<run-id>/report.json` (lihat
//! `run_report`). Penulisan laporan tidak pernah mengubah exit code.

use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let t0 = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    // Audio-only render (§9.4, Minggu 5-C): `clip render --audio-only …`
    // ditangkap SEBELUM jalur fframes — `run_cli` tidak mengenal flag
    // ini. Laporan run tetap ditulis sebagai "render" (video_hash-nya =
    // hash video yang dipakai ulang).
    if args
        .iter()
        .any(|a| a == clipvid_cli::audio_only::AUDIO_ONLY_FLAG)
    {
        let code = clipvid_cli::audio_only::run_audio_only(&args[1..]);
        if clipvid_cli::run_report::is_real_work("render", &args) {
            clipvid_cli::run_report::write_run_report("render", &args, t0, code);
        }
        return code;
    }
    // Chunked & resumable render: `clip chunk-render ...` atau `clip render
    // --chunk-frames N ...` ditangkap sebelum jalur fframes.
    let is_chunk_mode = args.get(1).map(|s| s.as_str()) == Some("chunk-render")
        || args.iter().any(|a| {
            a == clipvid_cli::chunk_render::CHUNK_FRAMES_FLAG
                || a.starts_with(&format!(
                    "{}=",
                    clipvid_cli::chunk_render::CHUNK_FRAMES_FLAG
                ))
        });
    if is_chunk_mode {
        let (code, crep) = clipvid_cli::chunk_render::run_chunk_render(&args[1..]);
        if clipvid_cli::run_report::is_real_work("chunk-render", &args) {
            let stages = if crep.stage_seconds.is_empty() {
                None
            } else {
                Some(serde_json::Value::Object(crep.stage_seconds))
            };
            let extra = if crep.extra.is_empty() {
                None
            } else {
                Some(crep.extra)
            };
            clipvid_cli::run_report::write_run_report_with_details(
                "chunk-render",
                &args,
                t0,
                code,
                stages,
                extra,
            );
        }
        return code;
    }
    let command = args.get(1).map(|s| s.as_str()).unwrap_or("");
    let (cmd_name, code) = match command {
        "gates" => ("gates", clipvid_cli::wrapper::run_gates(&args[2..])),
        "migrate" => ("migrate", clipvid_cli::wrapper::run_migrate(&args[2..])),
        "review" => ("review", clipvid_cli::review::run_review(&args[2..])),
        "init" => ("init", clipvid_cli::init::run_init(&args[2..])),
        // `clip hits suggest ...` — subcommand dua kata.
        "hits" => (
            "hits",
            if args.get(2).map(|s| s.as_str()) == Some("suggest") {
                clipvid_cli::hits::run_hits_suggest(&args[3..])
            } else if args.get(2).map(|s| s.as_str()) == Some("--help")
                || args.get(2).map(|s| s.as_str()) == Some("-h")
            {
                clipvid_cli::hits::run_hits_suggest(&["--help".to_string()])
            } else {
                eprintln!(
                    "error: subcommand `hits` yang dikenal hanya `suggest` — pakai: clip hits suggest --spec <clip.json> --render <render.mp4>"
                );
                ExitCode::from(2)
            },
        ),
        // Jalur fframes: subcommand bisa sesudah --spec (mis. `clip --spec
        // X render ...`), jadi cari token subcommand yang dikenal untuk
        // nama laporan; default "render" bila tidak ada.
        _ => {
            let fframes_cmd = args
                .iter()
                .find(|a| {
                    matches!(
                        a.as_str(),
                        "render"
                            | "frame"
                            | "strip"
                            | "onion"
                            | "svg"
                            | "timeline"
                            | "inspect"
                            | "audio"
                            | "preview"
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

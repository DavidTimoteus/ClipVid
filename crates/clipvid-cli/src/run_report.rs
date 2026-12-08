//! P-4 run report (roadmap terpadu §7.2 + audit §10A).
//!
//! Setiap `clip render` / `clip gates` / `clip review` /
//! `clip hits suggest` yang nyata menulis satu `work/runs/<run-id>/report.json`
//! (relatif terhadap CWD saat `clip` dijalankan — sama seperti `--out` gates
//! yang relatif terhadap CWD). `clip init` TIDAK menulis run report (tidak
//! punya --spec).
//!
//! Prinsip kejujuran: setiap field yang TIDAK bisa diukur ditulis `null`.
//! Tidak ada nilai yang ditebak atau difabrikasi:
//! - `stage_seconds` selalu `null` sampai tracing (§7.2) mendarat — engine
//!   belum mengekspos waktu per tahap (decode/audio/render/encode/mux).
//! - `audio_hash` hanya diisi untuk `render` (hash stream audio output);
//!   untuk `gates` nilainya `null` (run itu tidak mengukur audio).
//! - `git_rev`/`fframes_rev`/`rustc` berasal dari env var compile-time
//!   (lihat `build.rs`); "unknown" di build → `null` di laporan.
//! - `output.ffprobe` hanya bila `ffprobe` ada dan sukses.
//! - `peak_rss_mb` = VmHWM proses `clip` sendiri (`/proc/self/status`,
//!   Linux saja) — proses anak ffmpeg TIDAK termasuk.
//! - `video_spec_hash` / `video_vfx_hash` (Minggu 5-C, §9.4): hash
//!   kanonis spec yang hanya memengaruhi video / VFX (tanpa field
//!   audio-only) — acuan `clip render --audio-only` untuk membuktikan
//!   video tidak berubah. `null` bila tidak ada --spec / hash gagal
//!   dihitung; TIDAK PERNAH ditebak.
//!
//! Penulisan laporan TIDAK PERNAH mengubah exit code perintah: semua error
//! ditelan (paling banter satu baris warning ke stderr).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::audio_only::{
    video_spec_hash as compute_video_spec_hash, video_vfx_hash as compute_video_vfx_hash,
};

/// Jalankan perintah, kembalikan stdout yang sudah di-trim, atau None bila
/// gagal di-spawn / exit code bukan 0 / stdout kosong.
fn cmd_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// md5 file lewat `md5sum` (coreutils — selalu ada di VM ini).
/// Pola yang sama dengan `md5_of` di wrapper.rs: Rust std tidak punya md5.
fn md5_of(path: &Path) -> Option<String> {
    cmd_stdout("md5sum", &[&path.to_string_lossy()])
        .map(|s| s.split_whitespace().next().unwrap_or_default().to_string())
}

/// sha256 file lewat `sha256sum` (coreutils).
fn sha256_of(path: &Path) -> Option<String> {
    cmd_stdout("sha256sum", &[&path.to_string_lossy()])
        .map(|s| s.split_whitespace().next().unwrap_or_default().to_string())
}

/// Hash SATU stream output lewat muxer md5 ffmpeg (tanpa re-encode —
/// hanya hash byte stream). `stream` = `"0:v:0"` atau `"0:a:0"`.
/// Mengembalikan hash heksa, atau None bila ffmpeg tidak ada / stream
/// tidak ada / file bukan video.
fn stream_hash(path: &Path, stream: &str) -> Option<String> {
    let out = cmd_stdout(
        "ffmpeg",
        &[
            "-nostdin",
            "-v",
            "error",
            "-i",
            &path.to_string_lossy(),
            "-map",
            stream,
            "-c",
            "copy",
            "-f",
            "md5",
            "-",
        ],
    )?;
    out.strip_prefix("MD5=")
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
}

/// ffprobe JSON (format + streams) dari file output, atau None.
fn ffprobe_json(path: &Path) -> Option<Value> {
    let out = cmd_stdout(
        "ffprobe",
        &[
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &path.to_string_lossy(),
        ],
    )?;
    serde_json::from_str(&out).ok()
}

/// VmHWM (peak RSS) proses ini sendiri, dalam MB. Linux saja.
fn peak_rss_mb() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some((kb / 1024.0 * 100.0).round() / 100.0);
        }
    }
    None
}

/// Ambil nilai flag dari argv: `--flag value` atau `--flag=value`.
/// Mengembalikan None bila flag tidak ada / tidak punya nilai.
fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(v) = a.strip_prefix(&format!("{flag}=")) {
            return Some(v.to_string());
        }
        if a == flag {
            return args.get(i + 1).cloned();
        }
        i += 1;
    }
    None
}

/// Nilai compile-time dari build.rs; "unknown" → null di laporan.
fn build_fact(env_name: &str) -> Value {
    match env_name {
        "CLIPVID_GIT_REV" => opt_env(env!("CLIPVID_GIT_REV")),
        "CLIPVID_FFRAMES_REV" => opt_env(env!("CLIPVID_FFRAMES_REV")),
        "CLIPVID_RUSTC_VERSION" => opt_env(env!("CLIPVID_RUSTC_VERSION")),
        _ => Value::Null,
    }
}

fn opt_env(v: &str) -> Value {
    if v.is_empty() || v == "unknown" {
        Value::Null
    } else {
        Value::String(v.to_string())
    }
}

/// Tulis run report untuk satu eksekusi `clip`.
/// - `command`: "render" | "chunk-render" | "gates" | "review" | "hits".
/// - `args`: argv lengkap (argv[0] = binary).
/// - `t0`: Instant saat perintah mulai.
/// - `code`: exit code perintah (hanya dipakai untuk field `success`).
///
/// Tidak pernah panic dan tidak pernah mengubah exit code pemanggil.
pub fn write_run_report(command: &str, args: &[String], t0: Instant, code: ExitCode) {
    write_run_report_with_details(command, args, t0, code, None, None);
}

/// Sama seperti [`write_run_report`], dengan `stage_seconds` + `extra`
/// tambahan yang benar-benar terukur (tidak pernah difabrikasi).
pub fn write_run_report_with_details(
    command: &str,
    args: &[String],
    t0: Instant,
    code: ExitCode,
    stage_seconds: Option<Value>,
    extra_fields: Option<Map<String, Value>>,
) {
    let wall = t0.elapsed().as_secs_f64();
    if let Err(e) = write_run_report_inner(
        command,
        args,
        wall,
        code == ExitCode::SUCCESS,
        stage_seconds,
        extra_fields,
    ) {
        eprintln!("warning: gagal menulis run report: {e}");
    }
}

fn write_run_report_inner(
    command: &str,
    args: &[String],
    wall_seconds: f64,
    success: bool,
    mut stage_seconds: Option<Value>,
    extra_fields: Option<Map<String, Value>>,
) -> Result<(), String> {
    // run-id: <command>-<epoch> (+ suffix bila bertabrakan di detik yang sama).
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let runs_dir = PathBuf::from("work").join("runs");
    let mut run_id = format!("{command}-{epoch}");
    let mut n = 2;
    while runs_dir.join(&run_id).exists() {
        run_id = format!("{command}-{epoch}-{n}");
        n += 1;
    }
    let run_dir = runs_dir.join(&run_id);
    std::fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;

    // --- spec (bila ada --spec) ---
    let spec_arg = flag_value(args, "--spec");
    let spec_path = spec_arg.as_deref().map(PathBuf::from);
    let spec_json: Option<Value> = spec_path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok());
    let spec_sha256 = spec_path
        .as_ref()
        .and_then(|p| sha256_of(p))
        .map(Value::String)
        .unwrap_or(Value::Null);
    // Hash video-relevan spec (§9.4): acuan audio-only render — dari
    // JSON spec yang sama (bukan baca ulang file).
    let video_spec_hash = spec_json
        .as_ref()
        .and_then(compute_video_spec_hash)
        .map(Value::String)
        .unwrap_or(Value::Null);
    let video_vfx_hash = spec_json
        .as_ref()
        .and_then(compute_video_vfx_hash)
        .map(Value::String)
        .unwrap_or(Value::Null);
    let frames = spec_json
        .as_ref()
        .and_then(|j| j.get("total_frames"))
        .and_then(|v| v.as_u64())
        .map(Value::from)
        .unwrap_or(Value::Null);

    // --- binary + fakta build ---
    let binary_md5 = std::env::current_exe()
        .ok()
        .and_then(|p| md5_of(&p))
        .map(Value::String)
        .unwrap_or(Value::Null);

    // --- output per perintah ---
    let mut output: Value = Value::Null;
    let mut video_hash: Value = Value::Null;
    let mut audio_hash: Value = Value::Null;
    let mut range: Value = Value::Null;
    let mut extra = extra_fields.unwrap_or_default();

    match command {
        "render" | "chunk-render" => {
            // Range render: token berisi ".." setelah subcommand render.
            if let Some(pos) = args.iter().position(|a| a == "render") {
                for tok in &args[pos + 1..] {
                    if tok.contains("..") && !tok.starts_with('-') {
                        range = Value::String(tok.clone());
                        break;
                    }
                }
            }
            // Output: flag -o / --output (fframes render / chunk-render).
            let out = flag_value(args, "-o").or_else(|| flag_value(args, "--output"));
            if let Some(out_s) = out {
                let out_path = PathBuf::from(&out_s);
                if out_path.exists() {
                    let md5 = md5_of(&out_path).map(Value::String).unwrap_or(Value::Null);
                    let probe = ffprobe_json(&out_path).unwrap_or(Value::Null);
                    let mut o = Map::new();
                    o.insert("path".into(), Value::String(out_s.clone()));
                    o.insert("md5".into(), md5);
                    o.insert("ffprobe".into(), probe);
                    output = Value::Object(o);
                    video_hash = stream_hash(&out_path, "0:v:0")
                        .map(Value::String)
                        .unwrap_or(Value::Null);
                    audio_hash = stream_hash(&out_path, "0:a:0")
                        .map(Value::String)
                        .unwrap_or(Value::Null);
                } else {
                    // Render sukses tapi file output tidak ada di path yang
                    // diharapkan (mis. default -o lain) — catat path-nya saja.
                    let mut o = Map::new();
                    o.insert("path".into(), Value::String(out_s));
                    o.insert("md5".into(), Value::Null);
                    o.insert("ffprobe".into(), Value::Null);
                    output = Value::Object(o);
                }
            }
        }
        "gates" => {
            // Video yang diaudit = field `render` di gates spec; hash-nya
            // diambil dari gates_report.json bila --out diberikan.
            let render_path = spec_json
                .as_ref()
                .and_then(|j| j.get("render"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let out_dir = flag_value(args, "--out").or_else(|| flag_value(args, "--output"));
            let mut verdict = Value::Null;
            let mut gates_pass = Value::Null;
            let mut gates_total = Value::Null;
            let mut report_md5: Option<String> = None;
            if let Some(od) = &out_dir
                && let Ok(t) = std::fs::read_to_string(PathBuf::from(od).join("gates_report.json"))
                && let Ok(rj) = serde_json::from_str::<Value>(&t)
            {
                verdict = rj.get("verdict").cloned().unwrap_or(Value::Null);
                gates_pass = rj.get("gates_pass").cloned().unwrap_or(Value::Null);
                gates_total = rj.get("gates_total").cloned().unwrap_or(Value::Null);
                report_md5 = rj
                    .get("render_md5")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if stage_seconds.is_none()
                    && let Some(results) = rj.get("results").and_then(|v| v.as_array())
                {
                    let mut stages = Map::new();
                    for r in results {
                        if let (Some(id), Some(es)) = (
                            r.get("id").and_then(|v| v.as_str()),
                            r.get("elapsed_s").and_then(|v| v.as_f64()),
                        ) {
                            stages.insert(id.to_string(), Value::from(es));
                        }
                    }
                    if !stages.is_empty() {
                        stage_seconds = Some(Value::Object(stages));
                    }
                }
            }
            if let Some(rp) = &render_path {
                let p = PathBuf::from(rp);
                let md5 = report_md5
                    .clone()
                    .or_else(|| md5_of(&p))
                    .map(Value::String)
                    .unwrap_or(Value::Null);
                let probe = if p.exists() {
                    ffprobe_json(&p).unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                let mut o = Map::new();
                o.insert("path".into(), Value::String(rp.clone()));
                o.insert("md5".into(), md5);
                o.insert("ffprobe".into(), probe);
                output = Value::Object(o);
                video_hash = report_md5.map(Value::String).unwrap_or(Value::Null);
            }
            extra.insert("verdict".into(), verdict);
            extra.insert("gates_pass".into(), gates_pass);
            extra.insert("gates_total".into(), gates_total);
            if let Some(od) = out_dir {
                extra.insert("outdir".into(), Value::String(od));
            }
        }
        "review" => {
            // Output review = review.json di --out (bila --out diberikan;
            // tanpa --out, outdir dihitung review dari render + timestamp
            // dan tidak bisa ditebak di sini — lihat stdout run itu).
            let out_dir = flag_value(args, "--out").or_else(|| flag_value(args, "--output"));
            if let Some(od) = &out_dir
                && let Ok(t) = std::fs::read_to_string(PathBuf::from(od).join("review.json"))
                && let Ok(rj) = serde_json::from_str::<Value>(&t)
            {
                extra.insert(
                    "verdict".into(),
                    rj.get("verdict").cloned().unwrap_or(Value::Null),
                );
                extra.insert(
                    "gates_pass".into(),
                    rj.get("gates_pass").cloned().unwrap_or(Value::Null),
                );
                extra.insert(
                    "gates_total".into(),
                    rj.get("gates_total").cloned().unwrap_or(Value::Null),
                );
                extra.insert(
                    "preview".into(),
                    rj.get("preview_480p").cloned().unwrap_or(Value::Null),
                );
                extra.insert("outdir".into(), Value::String(od.clone()));
            }
            if let Some(render_path) = flag_value(args, "--render") {
                let p = PathBuf::from(&render_path);
                let md5 = md5_of(&p).map(Value::String).unwrap_or(Value::Null);
                let probe = if p.exists() {
                    ffprobe_json(&p).unwrap_or(Value::Null)
                } else {
                    Value::Null
                };
                let mut o = Map::new();
                o.insert("path".into(), Value::String(render_path));
                o.insert("md5".into(), md5);
                o.insert("ffprobe".into(), probe);
                output = Value::Object(o);
            }
        }
        "hits" => {
            // Output hits = hits.json di --out (bila diberikan; default-nya
            // dihitung dari path render dan tidak ditebak di sini).
            let out_path = flag_value(args, "--out").or_else(|| flag_value(args, "--output"));
            if let Some(op) = &out_path
                && let Ok(t) = std::fs::read_to_string(op)
                && let Ok(hj) = serde_json::from_str::<Value>(&t)
            {
                extra.insert(
                    "gate".into(),
                    hj.get("gate").cloned().unwrap_or(Value::Null),
                );
            }
            if let Some(render_path) = flag_value(args, "--render") {
                let p = PathBuf::from(&render_path);
                let md5 = md5_of(&p).map(Value::String).unwrap_or(Value::Null);
                let mut o = Map::new();
                o.insert("path".into(), Value::String(render_path));
                o.insert("md5".into(), md5);
                o.insert("ffprobe".into(), Value::Null);
                output = Value::Object(o);
            }
        }
        _ => {}
    }

    let started_utc = cmd_stdout("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .map(Value::String)
        .unwrap_or(Value::Null);

    let mut report = Map::new();
    report.insert("run_id".into(), Value::String(run_id));
    report.insert("command".into(), Value::String(command.into()));
    report.insert("started_utc".into(), started_utc);
    report.insert(
        "spec".into(),
        spec_arg.map(Value::String).unwrap_or(Value::Null),
    );
    report.insert("spec_sha256".into(), spec_sha256);
    report.insert("video_spec_hash".into(), video_spec_hash);
    report.insert("video_vfx_hash".into(), video_vfx_hash);
    report.insert("video_hash".into(), video_hash);
    report.insert("audio_hash".into(), audio_hash);
    report.insert("binary_md5".into(), binary_md5);
    report.insert("git_rev".into(), build_fact("CLIPVID_GIT_REV"));
    report.insert("fframes_rev".into(), build_fact("CLIPVID_FFRAMES_REV"));
    report.insert("rustc".into(), build_fact("CLIPVID_RUSTC_VERSION"));
    report.insert("range".into(), range);
    report.insert("frames".into(), frames);
    report.insert(
        "wall_seconds".into(),
        Value::from((wall_seconds * 100.0).round() / 100.0),
    );
    // Stage timing: diisi dari pengukuran nyata modul pemanggil (chunk-render,
    // gates) bila tersedia; null jika engine belum mengekspos sub-tahap.
    report.insert(
        "stage_seconds".into(),
        stage_seconds.unwrap_or(Value::Null),
    );
    report.insert(
        "peak_rss_mb".into(),
        peak_rss_mb().map(Value::from).unwrap_or(Value::Null),
    );
    report.insert("success".into(), Value::Bool(success));
    report.insert("output".into(), output);
    report.insert("extra".into(), Value::Object(extra));

    let text = serde_json::to_string_pretty(&Value::Object(report)).map_err(|e| e.to_string())?;
    std::fs::write(run_dir.join("report.json"), text).map_err(|e| e.to_string())?;
    eprintln!(
        "[clip] run report: {}",
        run_dir.join("report.json").display()
    );
    Ok(())
}

/// Apakah argv ini pekerjaan nyata (bukan --help / tanpa --spec)?
/// Dipakai bin `clip` supaya `clip --help` tidak menulis run report.
pub fn is_real_work(command: &str, args: &[String]) -> bool {
    if args
        .iter()
        .any(|a| a == "--help" || a == "-h" || a == "help")
    {
        return false;
    }
    match command {
        "gates" => flag_value(args, "--spec").is_some(),
        // render: jalur fframes — butuh --spec.
        _ => flag_value(args, "--spec").is_some(),
    }
}

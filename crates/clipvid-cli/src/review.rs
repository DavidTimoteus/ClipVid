//! `clip review` (roadmap §9.3): satu perintah menghasilkan paket review.
//!
//! - Preview 480p (fresh `render --scale 0.25` — lewat preflight RAM yang
//!   sama seperti render penuh; bila preflight menolak, preview dicatat
//!   DITOLAK + angka-angkanya, dan bagian lain tetap diverifikasi).
//! - Contact sheet 12 frame (satu invocation ffmpeg `select` + `tile`).
//! - Eye-check frames (dari `eye_check.frames` di gates spec; fallback:
//!   frame SFX + batas segmen dari clip spec).
//! - `gates_report.md` + `.json` (semua 11 gerbang NATIVE via
//!   `clipvid_gates::runner::run_native` — sama seperti
//!   `clip gates --gates-native` semua).
//! - Ringkasan margin (aman/waspada/kritis, audit §10) + metadata output.
//!
//! Review bekerja dari spec + render yang SUDAH ADA — tidak me-render
//! ulang full-res (kecuali preview 480p di atas).
//!
//! Pakai:
//! ```bash
//! clip review --spec clips/nyolong/clip.json --render out/nyolong_5e.mp4 --gates-spec fase5e/nyolong_5e.json [--out review/nyolong]
//! ```
//! Exit 0 = gates PASS; 1 = gates FAIL; 2 = argumen/IO/preflight review
//! gagal (preflight yang menolak PREVIEW bukan exit 2 — itu dicatat di
//! laporan, review tetap jalan).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use clipvid_gates::report::py_round;
use clipvid_gates::runner as native_runner;
use clipvid_gates::spec::GatesSpec;

/// Urutan gerbang kanonik (sama seperti wrapper.rs).
pub const ALL_GATES: &[&str] = &[
    "G1", "G2", "G3", "G4", "G5", "G6", "G6b", "G7", "G8", "G9", "G10",
];

/// Jumlah frame contact sheet (roadmap §9.3: 12 frame).
pub const CONTACT_SHEET_FRAMES: usize = 12;

/// 12 frame terdistribusi merata di 0..=total-1 (inklusif kedua ujung).
pub fn contact_sheet_frames(total_frames: i64, n: usize) -> Vec<i64> {
    if total_frames <= 0 || n == 0 {
        return vec![];
    }
    if n == 1 {
        return vec![0];
    }
    (0..n)
        .map(|i| i as i64 * (total_frames - 1) / (n as i64 - 1))
        .collect()
}

/// Info render dari ffprobe (durasi, fps, ukuran).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderInfo {
    pub duration_s: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
}

/// Parse output JSON ffprobe (`-show_format -show_streams`).
pub fn parse_render_ffprobe(text: &str) -> Result<RenderInfo, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("ffprobe JSON rusak: {e}"))?;
    let duration_s = v
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .ok_or("ffprobe: format.duration tidak ada / bukan angka")?;
    let streams = v
        .get("streams")
        .and_then(|s| s.as_array())
        .ok_or("ffprobe: streams tidak ada")?;
    let video = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("video"))
        .ok_or("ffprobe: tidak ada stream video")?;
    let fps = {
        let r = video
            .get("avg_frame_rate")
            .and_then(|r| r.as_str())
            .unwrap_or("");
        let (num, den) = r
            .split_once('/')
            .ok_or_else(|| format!("ffprobe: avg_frame_rate tidak valid: '{r}'"))?;
        let num: f64 = num
            .parse()
            .map_err(|_| "ffprobe: fps pembilang bukan angka")?;
        let den: f64 = den
            .parse()
            .map_err(|_| "ffprobe: fps penyebut bukan angka")?;
        if den == 0.0 || num <= 0.0 {
            return Err(format!("ffprobe: fps tidak valid dari '{r}'"));
        }
        num / den
    };
    let width = video
        .get("width")
        .and_then(|w| w.as_u64())
        .ok_or("ffprobe: width tidak ada")? as u32;
    let height = video
        .get("height")
        .and_then(|h| h.as_u64())
        .ok_or("ffprobe: height tidak ada")? as u32;
    Ok(RenderInfo {
        duration_s,
        fps,
        width,
        height,
    })
}

fn probe_render(render: &Path) -> Result<RenderInfo, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &render.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("gagal menjalankan ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe gagal untuk {}: {}",
            render.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    parse_render_ffprobe(&String::from_utf8_lossy(&out.stdout))
}

/// Ambil LUFS + true peak dari hasil G3 di laporan gates (checks
/// terstruktur "Integrated loudness (ebur128)" → value_lufs,
/// "True peak (loudnorm input_tp)" → value_dbtp). None bila tidak ada.
pub fn extract_lufs_tp(report: &serde_json::Value) -> (Option<f64>, Option<f64>) {
    let mut lufs = None;
    let mut tp = None;
    if let Some(results) = report.get("results").and_then(|r| r.as_array()) {
        for r in results {
            if r.get("id").and_then(|v| v.as_str()) != Some("G3") {
                continue;
            }
            if let Some(checks) = r.get("checks").and_then(|c| c.as_array()) {
                for c in checks {
                    let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if name.contains("Integrated loudness") {
                        lufs = c.get("value_lufs").and_then(|v| v.as_f64());
                    }
                    if name.contains("True peak") {
                        tp = c.get("value_dbtp").and_then(|v| v.as_f64());
                    }
                }
            }
        }
    }
    (lufs, tp)
}

/// Hitung margin band (audit §10): aman / waspada / kritis / tanpa-band,
/// + daftar id gerbang kritis.
pub fn margin_counts(report: &serde_json::Value) -> (usize, usize, usize, usize, Vec<String>) {
    let mut safe = 0usize;
    let mut warn = 0usize;
    let mut crit = 0usize;
    let mut unknown = 0usize;
    let mut crit_ids = vec![];
    if let Some(results) = report.get("results").and_then(|r| r.as_array()) {
        for r in results {
            let id = r
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string();
            match r.get("margin_band").and_then(|v| v.as_str()) {
                Some("aman") => safe += 1,
                Some("waspada") => warn += 1,
                Some("kritis") => {
                    crit += 1;
                    crit_ids.push(id);
                }
                _ => unknown += 1,
            }
        }
    }
    (safe, warn, crit, unknown, crit_ids)
}

/// Ringkasan teks format roadmap §9.3 + §10 (dipakai stdout + .md).
/// `preview_note`: "preview_480p.mp4 (md5 …)" atau "preview DITOLAK preflight (…)".
pub fn build_summary_text(
    report: &serde_json::Value,
    duration_s: f64,
    preview_note: &str,
) -> String {
    let verdict = report
        .get("verdict")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let n_pass = report
        .get("gates_pass")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let n_total = report
        .get("gates_total")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let (safe, warn, crit, unknown, crit_ids) = margin_counts(report);
    let (lufs, tp) = extract_lufs_tp(report);
    let mut lines = vec![
        format!("{n_pass}/{n_total} {verdict}"),
        format!("Safe: {safe}"),
        format!("Warning: {warn}"),
        format!("Critical: {crit}"),
    ];
    if unknown > 0 {
        lines.push(format!(
            "Tanpa band margin: {unknown} (laporan gates lama / gerbang biner)"
        ));
    }
    if !crit_ids.is_empty() {
        lines.push(format!("Gerbang kritis: {}", crit_ids.join(", ")));
    }
    lines.push(format!("Duration: {duration_s:.2}s"));
    lines.push(match lufs {
        Some(v) => format!("Integrated loudness: {v:.2} LUFS"),
        None => "Integrated loudness: — (tidak ada di laporan G3)".to_string(),
    });
    lines.push(match tp {
        Some(v) => format!("True peak: {v:.2} dBTP"),
        None => "True peak: — (tidak ada di laporan G3)".to_string(),
    });
    lines.push(format!("Preview 480p: {preview_note}"));
    if crit > 0 {
        lines.push("Manual eye-check required".to_string());
    }
    lines.join("\n")
}

#[derive(Debug)]
struct ReviewArgs {
    spec: PathBuf,
    render: PathBuf,
    gates_spec: PathBuf,
    out: Option<PathBuf>,
}

fn parse_review_args(args: &[String]) -> Result<ReviewArgs, String> {
    let mut spec: Option<String> = None;
    let mut render: Option<String> = None;
    let mut gates_spec: Option<String> = None;
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            "--render" => {
                i += 1;
                render = Some(args.get(i).cloned().ok_or("--render butuh nilai")?);
            }
            "--gates-spec" => {
                i += 1;
                gates_spec = Some(args.get(i).cloned().ok_or("--gates-spec butuh nilai")?);
            }
            "--out" => {
                i += 1;
                out = Some(args.get(i).cloned().ok_or("--out butuh nilai")?);
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    let spec = spec.ok_or("--spec wajib diisi (path ke clip.json)")?;
    let render = render.ok_or("--render wajib diisi (path ke render .mp4)")?;
    let gates_spec = gates_spec.ok_or("--gates-spec wajib diisi (path ke gates spec JSON)")?;
    Ok(ReviewArgs {
        spec: PathBuf::from(spec),
        render: PathBuf::from(render),
        gates_spec: PathBuf::from(gates_spec),
        out: out.map(PathBuf::from),
    })
}

fn review_usage() -> &'static str {
    "Pakai: clip review --spec <clip.json> --render <render.mp4> --gates-spec <gates-spec.json> [--out <dir>]\n\n  Satu perintah: preview 480p + contact sheet 12 frame + eye-check\n  frames + gates_report.md/.json (11 gerbang native) + ringkasan margin\n  + metadata output. --out default: <dir-render>/review-<nama-klip>-<waktu>.\n  Preview 480p = render ulang skala 0.25 (lewat preflight RAM); bila\n  preflight menolak, preview dicatat ditolak + angka, bagian lain tetap jalan."
}

/// md5 file lewat `md5sum` (pola yang sama dengan wrapper.rs).
fn md5_of(path: &Path) -> Result<String, String> {
    let out = Command::new("md5sum")
        .arg(path)
        .output()
        .map_err(|e| format!("gagal menjalankan md5sum: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "md5sum gagal untuk {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(|x| x.to_string())
        .ok_or_else(|| format!("md5sum: output tak terduga untuk {}", path.display()))
}

/// Baca dimensi PNG dari header IHDR (tanpa dependensi eksternal).
fn png_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("gagal membaca {}: {e}", path.display()))?;
    if bytes.len() < 33 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
        return Err(format!("{}: bukan PNG valid", path.display()));
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Ok((w, h))
}

/// Contact sheet: 12 frame merata → tile 3×4 (satu invocation ffmpeg).
/// Frame di-scale 360×640 dulu supaya sheet = 1080×2560 (bukan 3240×7680).
fn build_contact_sheet(
    render: &Path,
    frames: &[i64],
    out_png: &Path,
) -> Result<(u32, u32), String> {
    let sel = frames
        .iter()
        .map(|f| format!("eq(n\\,{f})"))
        .collect::<Vec<_>>()
        .join("+");
    let filter = format!("select='{sel}',scale=360:640,tile=3x4");
    let status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-i",
            &render.to_string_lossy(),
            "-vf",
            &filter,
            "-frames:v",
            "1",
            &out_png.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("gagal menjalankan ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!(
            "ffmpeg contact sheet gagal untuk {} (frames {frames:?})",
            render.display()
        ));
    }
    png_dimensions(out_png)
}

/// Tulis gates_report.md — format SAMA seperti wrapper.rs (fungsi yang
/// sama, dibuat pub(crate) supaya `clip review` memakainya).
fn write_gates_report_md(report: &serde_json::Value, path: &Path) -> Result<(), String> {
    crate::wrapper::write_gates_report_md(report, path)
}

/// `clip review` — lihat header modul.
pub fn run_review(args: &[String]) -> ExitCode {
    let t0 = Instant::now();
    let parsed = match parse_review_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            print!("{}", review_usage());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n{}", review_usage());
            return ExitCode::from(2);
        }
    };
    for (what, p) in [
        ("spec", &parsed.spec),
        ("render", &parsed.render),
        ("gates-spec", &parsed.gates_spec),
    ] {
        if !p.is_file() {
            eprintln!("error: {what} tidak ditemukan: {}", p.display());
            return ExitCode::from(2);
        }
    }
    // --- Spec klip: parse + sanity struktural (tanpa validasi media —
    // review mengaudit render yang sudah ada, bukan membangun ulang).
    let clip_spec = match clipvid_spec::ClipSpec::load(&parsed.spec) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if clip_spec.segments.is_empty() {
        eprintln!("error: spec {}: segments kosong", parsed.spec.display());
        return ExitCode::from(2);
    }
    let seg_frames: usize = clip_spec.segments.iter().map(|s| s.frames).sum();
    if seg_frames + clip_spec.outro.frames != clip_spec.total_frames {
        eprintln!(
            "error: spec {}: total_frames {} != sum(segmen) + outro = {}",
            parsed.spec.display(),
            clip_spec.total_frames,
            seg_frames + clip_spec.outro.frames
        );
        return ExitCode::from(2);
    }
    // --- Info render ---
    let info = match probe_render(&parsed.render) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let render_frames = (info.duration_s * info.fps).round() as i64;
    if (render_frames - clip_spec.total_frames as i64).abs() > 2 {
        eprintln!(
            "warning: durasi render {render_frames}f ({:.2}s @ {:.2}fps) != total_frames spec {}f — lanjut, gates yang menilai",
            info.duration_s, info.fps, clip_spec.total_frames
        );
    }
    let render_md5 = match md5_of(&parsed.render) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    // --- Outdir ---
    let outdir = match &parsed.out {
        Some(o) => o.clone(),
        None => {
            let ts = Command::new("date")
                .arg("+%Y%m%d-%H%M%S")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            let stem = parsed
                .render
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "review".to_string());
            parsed
                .render
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(format!("review-{stem}-{ts}"))
        }
    };
    if let Err(e) = std::fs::create_dir_all(&outdir) {
        eprintln!("error: gagal membuat {}: {e}", outdir.display());
        return ExitCode::from(2);
    }

    // --- 1. Preflight RAM (VOD spec) — penentu preview 480p ---
    let media_dir = clipvid_spec::default_media_dir(&parsed.spec);
    let vod_path = media_dir.join(&clip_spec.vod);
    let mut preview_md5: Option<String> = None;
    let mut preview_path: Option<PathBuf> = None;
    let preview_note = match clipvid::preflight::check_ram_preflight(&vod_path) {
        Ok(()) => {
            // --- Preview 480p: render ulang skala 0.25 via binary ini ---
            let preview = outdir.join("preview_480p.mp4");
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("clip"));
            let status = Command::new(&exe)
                .args([
                    "--spec",
                    &parsed.spec.to_string_lossy(),
                    "render",
                    "--scale",
                    "0.25",
                    "-o",
                    &preview.to_string_lossy(),
                ])
                .status();
            match status {
                Ok(s) if s.success() && preview.is_file() => match md5_of(&preview) {
                    Ok(m) => {
                        let note = format!("preview_480p.mp4 (md5 {m})");
                        preview_md5 = Some(m);
                        preview_path = Some(preview);
                        note
                    }
                    Err(e) => format!("preview gagal di-md5: {e}"),
                },
                Ok(s) => {
                    format!(
                        "preview render gagal (exit {}) — lihat stderr di atas; gates + sheet tetap jalan",
                        s.code().unwrap_or(-1)
                    )
                }
                Err(e) => format!("preview gagal di-spawn: {e}"),
            }
        }
        Err(msg) => {
            // Preflight menolak: CATAT angkanya, lanjutkan bagian lain.
            // (Jangan bypass — preview butuh decode audio VOD penuh.)
            eprintln!(
                "[clip review] preview 480p ditolak preflight (angka di atas) — lanjut ke gates + contact sheet."
            );
            format!("DITOLAK preflight RAM — {msg}")
        }
    };

    // --- 2. Contact sheet 12 frame ---
    let sheet_frames = contact_sheet_frames(render_frames, CONTACT_SHEET_FRAMES);
    let sheet_path = outdir.join("contact_sheet.png");
    let sheet_dims = match build_contact_sheet(&parsed.render, &sheet_frames, &sheet_path) {
        Ok(d) => Some(d),
        Err(e) => {
            eprintln!("[clip review] peringatan: contact sheet gagal: {e}");
            None
        }
    };

    // --- 3. Eye-check frames (gates spec; fallback SFX + batas segmen) ---
    let gates_typed = match GatesSpec::load(&parsed.gates_spec) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let eye_frames: Vec<i64> = match &gates_typed.eye_check {
        Some(ec) if !ec.frames.is_empty() => ec.frames.clone(),
        _ => {
            let mut f: Vec<i64> = clip_spec.sfx.iter().map(|s| s.frame as i64).collect();
            let mut acc = 0i64;
            for s in &clip_spec.segments {
                f.push(acc);
                acc += s.frames as i64;
            }
            f.sort_unstable();
            f.dedup();
            f
        }
    };
    let eye_dir = outdir.join("eye");
    let eye_map = match clipvid_gates::gates::ffmpeg::extract_frames(
        &parsed.render.to_string_lossy(),
        &eye_frames,
        "eye",
        &eye_dir,
    ) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[clip review] peringatan: eye-check frames gagal: {e}");
            BTreeMap::new()
        }
    };

    // --- 4. Gates native (semua 11) atas render yang direview ---
    let mut gates_spec = gates_typed.clone();
    gates_spec.render = parsed
        .render
        .canonicalize()
        .unwrap_or_else(|_| parsed.render.clone())
        .to_string_lossy()
        .to_string();
    let frames_workdir = native_runner::frames_workdir(&outdir);
    if let Err(e) = std::fs::create_dir_all(&frames_workdir) {
        eprintln!("error: gagal membuat {}: {e}", frames_workdir.display());
        return ExitCode::from(2);
    }
    let t_gates = Instant::now();
    let run = native_runner::run_native(&gates_spec, ALL_GATES, &frames_workdir);
    let mut results: Vec<serde_json::Value> = run.results.iter().map(|r| r.to_json()).collect();
    // Urutan kanonik ALL_GATES (runner mengembalikan urutan input, tapi
    // jangan bergantung pada itu).
    results.sort_by_key(|r| {
        r.get("id")
            .and_then(|v| v.as_str())
            .map(|id| ALL_GATES.iter().position(|g| *g == id).unwrap_or(99))
            .unwrap_or(99)
    });
    let n_pass = results
        .iter()
        .filter(|r| r.get("status").and_then(|s| s.as_str()) == Some("PASS"))
        .count();
    let verdict = if n_pass == results.len() {
        "PASS"
    } else {
        "FAIL"
    };
    let clip_name = clip_spec.clip.clone();
    let spec_abs = std::fs::canonicalize(&parsed.spec)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| parsed.spec.to_string_lossy().to_string());
    let gates_report = serde_json::json!({
        "clip": clip_name,
        "spec": spec_abs,
        "render": gates_spec.render,
        "render_md5": render_md5,
        "verdict": verdict,
        "gates_pass": n_pass,
        "gates_total": results.len(),
        "elapsed_s": py_round(t_gates.elapsed().as_secs_f64(), 1),
        "results": results,
    });
    let gates_json_path = outdir.join("gates_report.json");
    if let Err(e) = std::fs::write(
        &gates_json_path,
        serde_json::to_string_pretty(&gates_report).unwrap(),
    ) {
        eprintln!("error: gagal menulis {}: {e}", gates_json_path.display());
        return ExitCode::from(2);
    }
    if let Err(e) = write_gates_report_md(&gates_report, &outdir.join("gates_report.md")) {
        eprintln!("[clip review] peringatan: gagal menulis gates_report.md: {e}");
    }

    // --- 5. Ringkasan + metadata ---
    let summary = build_summary_text(&gates_report, info.duration_s, &preview_note);
    let (safe, warn, crit, unknown, crit_ids) = margin_counts(&gates_report);
    let (lufs, tp) = extract_lufs_tp(&gates_report);
    let review_json = serde_json::json!({
        "clip": clip_name,
        "spec": spec_abs,
        "render": parsed.render.to_string_lossy(),
        "render_md5": render_md5,
        "render_duration_s": (info.duration_s * 100.0).round() / 100.0,
        "render_fps": info.fps,
        "render_size": [info.width, info.height],
        "total_frames_spec": clip_spec.total_frames,
        "total_frames_render": render_frames,
        "verdict": verdict,
        "gates_pass": n_pass,
        "gates_total": results.len(),
        "margin": {"safe": safe, "warning": warn, "critical": crit, "unknown_band": unknown, "critical_ids": crit_ids},
        "lufs": lufs,
        "true_peak_dbtp": tp,
        "preview_480p": preview_path.as_ref().map(|p| p.to_string_lossy().to_string()),
        "preview_md5": preview_md5,
        "preview_note": preview_note,
        "contact_sheet": sheet_path.to_string_lossy(),
        "contact_sheet_frames": sheet_frames,
        "contact_sheet_dims": sheet_dims.map(|(w, h)| [w, h]),
        "eye_check_frames": eye_frames,
        "eye_check_files": eye_map.iter().map(|(f, p)| serde_json::json!({"frame": f, "file": p.to_string_lossy()})).collect::<Vec<_>>(),
        "gates_report": gates_json_path.to_string_lossy(),
        "elapsed_s": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0,
    });
    let review_json_path = outdir.join("review.json");
    if let Err(e) = std::fs::write(
        &review_json_path,
        serde_json::to_string_pretty(&review_json).unwrap(),
    ) {
        eprintln!("error: gagal menulis {}: {e}", review_json_path.display());
        return ExitCode::from(2);
    }
    let md_path = outdir.join("review_summary.md");
    let md_text = format!(
        "# Review — {clip_name}\n\n**{verdict} ({n_pass}/{})** — {:.1} dtk\n\n```\n{summary}\n```\n\n- Render: `{}` (md5 `{render_md5}`)\n- Gates: [gates_report.md](gates_report.md) / [gates_report.json](gates_report.json)\n- Preview 480p: {}\n- Contact sheet: [contact_sheet.png](contact_sheet.png) ({} frame: {:?})\n- Eye-check frames: {} file di [eye/](eye/) ({:?})\n",
        results.len(),
        info.duration_s,
        parsed.render.display(),
        preview_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "— (ditolak preflight / gagal, lihat review.json)".to_string()),
        sheet_frames.len(),
        sheet_frames,
        eye_map.len(),
        eye_frames,
    );
    if let Err(e) = std::fs::write(&md_path, md_text) {
        eprintln!(
            "[clip review] peringatan: gagal menulis {}: {e}",
            md_path.display()
        );
    }

    // --- Ringkasan stdout (format roadmap §9.3) ---
    println!("\n[clip review] {clip_name}");
    println!("{summary}");
    println!(
        "[clip review] native: {} invokasi ffmpeg / {} frame unik; kerja gates {:.1} dtk; total {:.1} dtk",
        run.ffmpeg_invocations,
        run.frames_extracted,
        t_gates.elapsed().as_secs_f64(),
        t0.elapsed().as_secs_f64()
    );
    println!("[clip review] Laporan: {}", review_json_path.display());
    println!("[clip review] Gates: {}", gates_json_path.display());
    if verdict == "PASS" {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_sheet_spreads_twelve_frames_evenly() {
        // 1014 frame → 12 frame merata 0..=1013.
        let f = contact_sheet_frames(1014, 12);
        assert_eq!(f.len(), 12);
        assert_eq!(f[0], 0);
        assert_eq!(f[11], 1013);
        assert!(f.windows(2).all(|w| w[1] > w[0]));
        // Jarak antar-frame ~92 (1013/11).
        assert!((f[1] - f[0] - 92).abs() <= 1);
        assert_eq!(contact_sheet_frames(0, 12), Vec::<i64>::new());
        assert_eq!(contact_sheet_frames(60, 1), vec![0]);
    }

    #[test]
    fn render_ffprobe_parses_duration_fps_dims() {
        let text = r#"{"format": {"duration": "16.900000"}, "streams": [
            {"codec_type": "video", "avg_frame_rate": "60/1", "width": 1080, "height": 1920},
            {"codec_type": "audio"}
        ]}"#;
        let m = parse_render_ffprobe(text).expect("ffprobe contoh harus ter-parse");
        assert!((m.duration_s - 16.9).abs() < 1e-9);
        assert!((m.fps - 60.0).abs() < 1e-9);
        assert_eq!((m.width, m.height), (1080, 1920));
    }

    #[test]
    fn lufs_tp_extracted_from_g3_checks() {
        let report = serde_json::json!({
            "results": [
                {"id": "G3", "checks": [
                    {"name": "Integrated loudness (ebur128)", "ok": true, "value_lufs": -14.3},
                    {"name": "True peak (loudnorm input_tp)", "ok": true, "value_dbtp": -4.37}
                ]},
                {"id": "G1", "checks": []}
            ]
        });
        assert_eq!(extract_lufs_tp(&report), (Some(-14.3), Some(-4.37)));
        assert_eq!(
            extract_lufs_tp(&serde_json::json!({"results": []})),
            (None, None)
        );
    }

    #[test]
    fn margin_counts_handle_missing_bands() {
        let report = serde_json::json!({
            "results": [
                {"id": "G1", "margin_band": "aman"},
                {"id": "G2", "margin_band": "waspada"},
                {"id": "G3", "margin_band": "kritis"},
                {"id": "G4"},
                {"id": "G5", "margin_band": "kritis"}
            ]
        });
        let (safe, warn, crit, unknown, ids) = margin_counts(&report);
        assert_eq!((safe, warn, crit, unknown), (1, 1, 2, 1));
        assert_eq!(ids, vec!["G3".to_string(), "G5".to_string()]);
    }

    #[test]
    fn summary_text_follows_roadmap_format() {
        let report = serde_json::json!({
            "verdict": "PASS", "gates_pass": 11, "gates_total": 11,
            "results": [
                {"id": "G3", "margin_band": "aman", "checks": [
                    {"name": "Integrated loudness (ebur128)", "value_lufs": -14.06},
                    {"name": "True peak (loudnorm input_tp)", "value_dbtp": -1.24}
                ]},
                {"id": "G7", "margin_band": "kritis"}
            ]
        });
        let s = build_summary_text(&report, 49.27, "preview_480p.mp4 (md5 abc)");
        assert!(s.contains("11/11 PASS"), "format roadmap §9.3: {s}");
        assert!(s.contains("Critical: 1"), "kritis dihitung: {s}");
        assert!(s.contains("Duration: 49.27s"), "durasi: {s}");
        assert!(s.contains("Integrated loudness: -14.06 LUFS"), "LUFS: {s}");
        assert!(s.contains("True peak: -1.24 dBTP"), "TP: {s}");
        assert!(
            s.contains("Manual eye-check required"),
            "eye-check bila kritis: {s}"
        );
    }

    #[test]
    fn review_args_require_all_inputs() {
        let err = parse_review_args(&[]).unwrap_err();
        assert!(
            err.contains("--spec"),
            "tanpa --spec harus error jelas: {err}"
        );
    }
}

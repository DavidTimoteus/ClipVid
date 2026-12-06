//! Snapshot insta (§5.3 roadmap) untuk normalized run report (P-4).
//!
//! Fixture = `work/runs/gates-1796577322/report.json` (run `clip gates`
//! Nenek, 6 Des 2026).
//!
//! Normalisasi (field volatil di-strip, struktur + field deterministik
//! dipertahankan):
//! - `run_id` — berisi epoch, berubah tiap run.
//! - `started_utc` — timestamp.
//! - `wall_seconds`, `peak_rss_mb` — waktu / memori, berubah tiap run.
//! - `binary_md5` → placeholder `<binary-md5>` — berubah tiap rebuild
//!   binary (bukan isi laporan yang stabil); struktur field dipertahankan.
//! - `output.path`, `output.ffprobe.format.filename` — path absolut
//!   mesin → basename.
//! - Dipertahankan: `command`, `spec`, `spec_sha256`, `video_hash`,
//!   `audio_hash`, `fframes_rev`, `rustc`, `frames`, `stage_seconds`,
//!   `success`, `output.md5`, `output.ffprobe` (bitrate/durasi/streams),
//!   `extra` (verdict, gates_pass/total, outdir relatif).
//!
//! Lihat `docs/snapshots.md` untuk cara update snapshot.

use serde_json::Value;
use std::path::PathBuf;

/// Baca fixture run report dari `work/runs/`.
fn fixture() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../work/runs/gates-1796577322/report.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("baca fixture {}: {e}", path.display()));
    serde_json::from_str(&text).expect("fixture report.json harus valid JSON")
}

/// Basename dari path (absolut atau relatif); bila gagal, kembalikan apa adanya.
fn basename(p: &str) -> String {
    PathBuf::from(p)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string())
}

/// Normalisasi run report: strip field volatil.
fn normalize(report: Value) -> Value {
    let mut r = report;
    let obj = r.as_object_mut().expect("run report harus objek JSON");
    obj.remove("run_id");
    obj.remove("started_utc");
    obj.remove("wall_seconds");
    obj.remove("peak_rss_mb");
    // md5 binary berubah tiap rebuild — struktur dipertahankan, nilai diganti.
    if obj.contains_key("binary_md5") {
        obj.insert("binary_md5".into(), Value::String("<binary-md5>".into()));
    }
    if let Some(Value::Object(output)) = obj.get_mut("output") {
        if let Some(Value::String(path)) = output.get("path") {
            let base = basename(path);
            output.insert("path".into(), Value::String(base));
        }
        if let Some(Value::Object(ffprobe)) = output.get_mut("ffprobe") {
            if let Some(Value::Object(format)) = ffprobe.get_mut("format") {
                if let Some(Value::String(filename)) = format.get("filename") {
                    let base = basename(filename);
                    format.insert("filename".into(), Value::String(base));
                }
            }
        }
    }
    r
}

#[test]
fn normalized_run_report_gates_snapshot() {
    let report = normalize(fixture());
    // Sanity: fixture memang run gates Nenek yang sukses, 11/11 PASS.
    assert_eq!(report["command"], "gates");
    assert_eq!(report["success"], true);
    assert_eq!(report["extra"]["gates_pass"], 11);
    assert_eq!(report["extra"]["gates_total"], 11);
    assert_eq!(report["extra"]["verdict"], "PASS");
    insta::assert_json_snapshot!("normalized_run_report_gates", report);
}

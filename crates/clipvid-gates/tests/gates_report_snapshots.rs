//! Snapshot insta (§5.3 roadmap) untuk `gates_report.json`.
//!
//! Fixture = laporan gates kanonis workspace (11/11 PASS):
//! - `work/parity/gates_nyolong_ws_v2/gates_report.json`
//! - `work/parity/gates_nenek_ws_v2/gates_report.json`
//!
//! Normalisasi (field volatil di-strip, field deterministik dipertahankan):
//! - `elapsed_s` (top-level + per gerbang) — waktu eksekusi, berubah tiap run.
//! - `render` / `spec` — path absolut mesin → basename saja.
//! - `render_md5` DIPERTAHANKAN — deterministik untuk render yang sama.
//! - `margin` / `margin_band` dipertahankan (bagian dari laporan; ambang
//!   gate TIDAK dilonggarkan — snapshot ini yang mengunci nilainya).
//!
//! Bila snapshot gagal setelah perubahan gates yang disengaja, tinjau diff
//! (`cargo insta review`) dan terima hanya bila perubahan memang diinginkan.
//! Lihat `docs/snapshots.md`.

use serde_json::Value;
use std::path::PathBuf;

/// Baca fixture laporan gates dari `work/parity/`.
fn fixture(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../work/parity")
        .join(name)
        .join("gates_report.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("baca fixture {}: {e}", path.display()));
    serde_json::from_str(&text).expect("fixture gates_report.json harus valid JSON")
}

/// Normalisasi laporan gates: strip field volatil, pertahankan sisanya.
fn normalize(report: Value) -> Value {
    let mut r = report;
    let obj = r.as_object_mut().expect("laporan gates harus objek JSON");
    // Waktu eksekusi total — volatil.
    obj.remove("elapsed_s");
    // Path absolut -> basename (nama file tetap informatif).
    if let Some(Value::String(render)) = obj.get("render") {
        let base = PathBuf::from(render)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| render.clone());
        obj.insert("render".into(), Value::String(base));
    }
    if let Some(Value::String(spec)) = obj.get("spec") {
        let base = PathBuf::from(spec)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| spec.clone());
        obj.insert("spec".into(), Value::String(base));
    }
    // Waktu eksekusi per gerbang — volatil.
    if let Some(Value::Array(results)) = obj.get_mut("results") {
        for g in results.iter_mut() {
            if let Some(gobj) = g.as_object_mut() {
                gobj.remove("elapsed_s");
            }
        }
    }
    r
}

#[test]
fn gates_report_nyolong_v2_snapshot() {
    let report = normalize(fixture("gates_nyolong_ws_v2"));
    // Sanity: fixture memang laporan kanonis 11/11 PASS sebelum snapshot.
    assert_eq!(report["gates_pass"], 11);
    assert_eq!(report["gates_total"], 11);
    assert_eq!(report["verdict"], "PASS");
    insta::assert_json_snapshot!("gates_report_nyolong_v2", report);
}

#[test]
fn gates_report_nenek_v2_snapshot() {
    let report = normalize(fixture("gates_nenek_ws_v2"));
    assert_eq!(report["gates_pass"], 11);
    assert_eq!(report["gates_total"], 11);
    assert_eq!(report["verdict"], "PASS");
    insta::assert_json_snapshot!("gates_report_nenek_v2", report);
}

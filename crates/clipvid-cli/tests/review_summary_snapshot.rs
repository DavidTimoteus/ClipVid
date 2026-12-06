//! Snapshot insta untuk ringkasan `clip review` (roadmap §9.3 + §10).
//!
//! Fixture = salinan `fase5e/work/gates_nyolong_5e/gates_report.json`
//! (laporan gates Python Nyolong 5e, 11/11 PASS). Laporan itu tidak punya
//! band margin (field `margin_band` null) sehingga ringkasan menempuh
//! cabang "Tanpa band margin" — golden ini mengunci format ringkasan untuk
//! laporan gates lama; laporan native (band terisi) diverifikasi langsung
//! oleh `clip review` pada Nyolong 5e (work/review-nyolong/review.json).
//!
//! Normalisasi: durasi 16.9 dtk (ffprobe render Nyolong 5e) dan catatan
//! preview diganti placeholder agar snapshot deterministik.
//!
//! Lihat `docs/snapshots.md` untuk cara update snapshot.

use serde_json::Value;
use std::path::PathBuf;

fn fixture() -> Value {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/review-gates-nyolong.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("baca fixture {}: {e}", path.display()));
    serde_json::from_str(&text).expect("fixture gates_report.json harus valid JSON")
}

#[test]
fn review_summary_nyolong_5e() {
    let report = fixture();
    let summary = clipvid_cli::review::build_summary_text(
        &report,
        16.9,
        "preview_480p.mp4 (md5 <preview-md5>)",
    );
    insta::assert_snapshot!(summary);
}

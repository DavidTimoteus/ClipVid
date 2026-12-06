//! Snapshot insta (§5.3 roadmap) untuk error validator `clipvid-spec`.
//!
//! Dua sumber error:
//! 1. Parse (`serde_json::from_str::<ClipSpec>`) — JSON tak valid, field
//!    hilang, tipe salah, field tak dikenal (`deny_unknown_fields`).
//!    Pesan error serde deterministik untuk input yang sama.
//! 2. `ClipSpec::validate` — rentang / konsistensi struktural
//!    (fps, judul kosong, total_frames, segmen kosong).
//!
//! Basis = spec contoh Nyolong (`examples/nyolong/clip.json`, valid).
//! Mutasi dilakukan pada `serde_json::Value` lalu di-parse ulang, atau
//! pada struct hasil parse untuk kasus `validate`.
//!
//! TODO (§5.3 / §9.7 — `clip migrate` BELUM ADA): `ClipSpec` kini punya
//! field `schema: Option<u32>` (schemars §6, 7 Des 2026), tapi loader
//! TIDAK menolak versi tak dikenal — field ini hanya dicatat (lihat
//! komentar di `spec.rs`: "penolakan + `clip migrate` = pekerjaan
//! terpisah"). Test `unknown_schema_version_recorded_not_rejected`
//! mengunci perilaku itu apa adanya (parse lolos, schema=99 tercatat).
//! Snapshot penolakan versi ("unsupported schema version N") baru bisa
//! dibuat setelah penolakan + `clip migrate` mendarat. Jangan buat-buat
//! perilaku itu di sini.
//!
//! Lihat `docs/snapshots.md` untuk cara update snapshot.

use clipvid_spec::ClipSpec;
use serde_json::{Value, json};
use std::path::PathBuf;

fn example_paths() -> (PathBuf, PathBuf) {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/nyolong");
    (base.join("clip.json"), base.join("media"))
}

/// Spec contoh Nyolong sebagai JSON (basis mutasi parse-error).
fn example_json() -> Value {
    let (spec_path, _) = example_paths();
    let text = std::fs::read_to_string(&spec_path).expect("contoh spec harus ada");
    serde_json::from_str(&text).expect("contoh spec harus valid JSON")
}

/// Spec contoh Nyolong sebagai struct (basis mutasi validate-error).
fn example_spec() -> ClipSpec {
    let (spec_path, _) = example_paths();
    ClipSpec::load(&spec_path).expect("contoh spec harus bisa di-parse")
}

/// Media dir fixture — SALINAN logika `spec.rs::tests::fixture_media_dir`
/// (integration test tidak bisa memakai helper unit-test crate).
/// CI (checkout segar) TIDAK punya file media asli — VOD multi-GB, outro
/// .mp4, font, dan PNG watermark hidup di `fase1-prototype/media/` (di
/// luar repo). Tanpa fixture ini, `validate()` di CI ikut melaporkan
/// error file-hilang sehingga snapshot error (yang hanya berisi error
/// spesifik) gagal. Fixture menyalin captions ASLI (satu-satunya file
/// yang isinya divalidasi) + placeholder kosong untuk file lain yang
/// dirujuk spec (`validate()` hanya cek keberadaannya).
fn fixture_media_dir(spec: &ClipSpec, tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("clipvid-spec-test-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("buat fixture media dir");
    let (_, real_media) = example_paths();
    std::fs::copy(
        real_media.join(&spec.captions.file),
        dir.join(&spec.captions.file),
    )
    .expect("salin captions fixture");
    let touch = |name: &str| {
        if !name.trim().is_empty() {
            let p = dir.join(name);
            if !p.exists() {
                std::fs::write(&p, b"").expect("buat placeholder media");
            }
        }
    };
    touch(&spec.vod);
    touch(&spec.captions.font_file);
    touch(&spec.outro.file);
    touch(&spec.watermark.file);
    touch(&spec.banner.file);
    touch(&spec.grain.file);
    for b in &spec.bgm {
        touch(&b.file);
    }
    for s in &spec.sfx {
        touch(&s.file);
    }
    dir
}

/// Parse JSON jadi ClipSpec; kembalikan pesan error serde (tanpa path
/// absolut — `from_str`, bukan `ClipSpec::load`, supaya snapshot stabil).
fn parse_err(v: &Value) -> String {
    let text = serde_json::to_string(v).expect("mutasi harus bisa di-JSON-kan");
    serde_json::from_str::<ClipSpec>(&text)
        .expect_err("mutasi ini harus gagal parse")
        .to_string()
}

#[test]
fn unknown_field_rejected() {
    // Field salah ketik — deny_unknown_fields menolak di load.
    let mut v = example_json();
    v["titel"] = json!("Nyolong Typo");
    insta::assert_snapshot!("unknown_field_rejected", parse_err(&v));
}

#[test]
fn unknown_schema_version_recorded_not_rejected() {
    // Field `schema` ADA (schemars §6) tapi loader TIDAK menolak versi
    // tak dikenal — parse lolos dan nilainya tercatat apa adanya.
    // Penolakan + `clip migrate` masih TODO (§9.7). Test ini mengunci
    // perilaku saat ini supaya perubahan diam-diam tertangkap.
    let mut v = example_json();
    v["schema"] = json!(99);
    let text = serde_json::to_string(&v).expect("mutasi harus bisa di-JSON-kan");
    let spec: ClipSpec = serde_json::from_str(&text).expect("schema=99 saat ini HARUS lolos parse");
    assert_eq!(spec.schema, Some(99));
    insta::assert_json_snapshot!("unknown_schema_version_recorded", spec.schema);
}

#[test]
fn missing_required_field_rejected() {
    // Field wajib hilang.
    let mut v = example_json();
    v.as_object_mut().unwrap().remove("title");
    insta::assert_snapshot!("missing_required_field_rejected", parse_err(&v));
}

#[test]
fn wrong_type_rejected() {
    // Tipe salah: fps string, bukan angka.
    let mut v = example_json();
    v["fps"] = json!("60");
    insta::assert_snapshot!("wrong_type_rejected", parse_err(&v));
}

#[test]
fn fps_out_of_range_error() {
    // Parse lolos (fps u32), validate menolak: fps di luar 1..=120.
    let mut spec = example_spec();
    spec.fps = 0;
    let media_dir = fixture_media_dir(&spec, "fps");
    let v = spec.validate(&media_dir);
    assert!(!v.is_ok(), "fps=0 harus gagal validasi");
    insta::assert_json_snapshot!("fps_out_of_range_error", v.errors);
}

#[test]
fn empty_title_error() {
    let mut spec = example_spec();
    spec.title = String::new();
    let media_dir = fixture_media_dir(&spec, "title");
    let v = spec.validate(&media_dir);
    assert!(!v.is_ok(), "judul kosong harus gagal validasi");
    insta::assert_json_snapshot!("empty_title_error", v.errors);
}

#[test]
fn total_frames_mismatch_error() {
    // total_frames != sum(segmen) + outro.
    let mut spec = example_spec();
    spec.total_frames = 9999;
    let media_dir = fixture_media_dir(&spec, "frames");
    let v = spec.validate(&media_dir);
    assert!(!v.is_ok(), "total_frames salah harus gagal validasi");
    insta::assert_json_snapshot!("total_frames_mismatch_error", v.errors);
}

#[test]
fn empty_segments_error() {
    // Segmen kosong; total_frames disetel = outro saja. validate() lalu
    // juga melaporkan KASKADE error lain (BGM/SFX/VFX frame di luar
    // klip yang memendek) — snapshot HANYA error "segments"-nya supaya
    // test ini fokus + tidak rapuh terhadap pesan kaskade lain.
    let mut spec = example_spec();
    let outro_frames = spec.outro.frames;
    spec.segments = Vec::new();
    spec.total_frames = outro_frames;
    let media_dir = fixture_media_dir(&spec, "segments");
    let v = spec.validate(&media_dir);
    assert!(!v.is_ok(), "segments kosong harus gagal validasi");
    let seg_errors: Vec<&String> = v
        .errors
        .iter()
        .filter(|e| e.starts_with("segments"))
        .collect();
    assert!(
        !seg_errors.is_empty(),
        "harus ada error segments, got: {:?}",
        v.errors
    );
    insta::assert_json_snapshot!("empty_segments_error", seg_errors);
}

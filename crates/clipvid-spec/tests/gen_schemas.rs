//! Generator JSON Schema dari tipe Rust (schemars, roadmap §6).
//!
//! Menghasilkan `schemas/clip-spec.schema.json` (ClipSpec = clip.json)
//! dan `schemas/captions-file.schema.json` (CaptionsFile = word-track)
//! dari SATU sumber kebenaran: struct di `crates/clipvid-spec/src/spec.rs`.
//!
//! Cara regenerate (dari root workspace):
//! ```bash
//! bash scripts/gen-schemas.sh
//! # atau hanya crate ini:
//! cargo test --release -p clipvid-spec --test gen_schemas
//! ```
//! Test ini MENULIS file lalu mengunci isinya: bila struct berubah tanpa
//! regenerate, file di `schemas/` jadi basi — jalankan perintah di atas
//! (dan `git diff --exit-code schemas/` di CI nanti akan menangkapnya).
//! File yang ditulis SELALU identik bila struct tidak berubah (deterministik).

use std::path::PathBuf;

use schemars::JsonSchema;
use serde_json::Value;

/// Tulis schema untuk `T` ke `schemas/<file>` (root workspace).
/// `$id` kanonis = URL raw GitHub file itu (tempat schema dipublikasikan
/// setelah push); `$schema` = meta-schema draft 2020-12 (default schemars 1.x).
fn write_schema<T: JsonSchema>(file: &str, title: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let dir = root.join("schemas");
    std::fs::create_dir_all(&dir).expect("buat dir schemas");
    let schema = schemars::schema_for!(T);
    let mut v: Value = serde_json::to_value(&schema).expect("schema harus bisa di-JSON-kan");
    let obj = v.as_object_mut().expect("schema root harus object");
    obj.insert(
        "$id".to_string(),
        Value::String(format!(
            "https://raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/{file}"
        )),
    );
    // Judul + deskripsi yang stabil (schemars sudah mengisi title dari nama
    // tipe; tegaskan di sini supaya tidak bergantung pada default derive).
    obj.insert("title".to_string(), Value::String(title.to_string()));
    let text = serde_json::to_string_pretty(&v).expect("pretty-print schema");
    std::fs::write(dir.join(file), format!("{text}\n")).expect("tulis schema");
    // Kunci: file yang baru ditulis HARUS parse kembali sebagai JSON Schema
    // yang valid (bukan sekadar JSON) — schemars sudah menjamin bentuknya,
    // ini menjaga dari kerusakan post-processing ($id/title) di atas.
    let back: Value = serde_json::from_str(&text).expect("schema yang ditulis harus valid JSON");
    assert!(
        back.get("$schema").is_some_and(|s| s.as_str().is_some()),
        "{file}: kehilangan $schema"
    );
    assert!(
        back.get("properties").is_some(),
        "{file}: kehilangan properties (struct kosong?)"
    );
}

#[test]
fn generate_clip_schemas() {
    write_schema::<clipvid_spec::ClipSpec>(
        "clip-spec.schema.json",
        "ClipVid clip spec (clip.json)",
    );
    write_schema::<clipvid_spec::CaptionsFile>(
        "captions-file.schema.json",
        "ClipVid captions word-track file",
    );
}

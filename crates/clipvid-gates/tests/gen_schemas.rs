//! Generator JSON Schema dari tipe Rust (schemars, roadmap §6).
//!
//! Menghasilkan `schemas/gates-spec.schema.json` (GatesSpec = spec audit)
//! dan `schemas/gates-report.schema.json` (GatesReport = gates_report.json)
//! dari SATU sumber kebenaran: struct di `crates/clipvid-gates/src/gates/`.
//!
//! Cara regenerate (dari root workspace):
//! ```bash
//! bash scripts/gen-schemas.sh
//! # atau hanya crate ini:
//! cargo test --release -p clipvid-gates --test gen_schemas
//! ```
//! Lihat `crates/clipvid-spec/tests/gen_schemas.rs` untuk penjelasan pola
//! (tulis + kunci isi; deterministik bila struct tidak berubah).

use std::path::PathBuf;

use schemars::JsonSchema;
use serde_json::Value;

/// Tulis schema untuk `T` ke `schemas/<file>` (root workspace).
fn write_schema<T: JsonSchema>(file: &str, title: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let dir = root.join("schemas");
    std::fs::create_dir_all(&dir).expect("buat dir schemas");
    let schema = schemars::schema_for!(T);
    let mut v: Value =
        serde_json::to_value(&schema).expect("schema harus bisa di-JSON-kan");
    let obj = v.as_object_mut().expect("schema root harus object");
    obj.insert(
        "$id".to_string(),
        Value::String(format!(
            "https://raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/{file}"
        )),
    );
    obj.insert("title".to_string(), Value::String(title.to_string()));
    let text = serde_json::to_string_pretty(&v).expect("pretty-print schema");
    std::fs::write(dir.join(file), format!("{text}\n")).expect("tulis schema");
    let back: Value =
        serde_json::from_str(&text).expect("schema yang ditulis harus valid JSON");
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
fn generate_gates_schemas() {
    write_schema::<clipvid_gates::gates::spec::GatesSpec>(
        "gates-spec.schema.json",
        "ClipVid gates spec (audit input)",
    );
    write_schema::<clipvid_gates::gates::report::GatesReport>(
        "gates-report.schema.json",
        "ClipVid gates report (gates_report.json)",
    );
}

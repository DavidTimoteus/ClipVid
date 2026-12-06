//! ClipVid spec — format `clip.json` + validasi (Fase 3).
//!
//! Satu klip = satu file `clip.json` (data, bukan kode) yang di-parse ke
//! `ClipSpec` bertipe + divalidasi di load. Crate ini TANPA dependensi
//! fframes — kunci CI gratis (audit §4.3).
//!
//! Sumber: `fase3-skill/template/src/spec.rs` (tidak diubah kecuali path
//! test yang mengikuti lokasi workspace).

pub mod migrate;
pub mod spec;

// Re-export SELURUH isi spec di root crate: `clipvid` (lib + components)
// mengakses tipe spec lewat `crate::spec::X` dengan `pub use clipvid_spec
// as spec;` — jadi X harus ada di ROOT clipvid-spec, bukan hanya di
// modul `spec::`. (Tanpa ini build gagal 21 error E0432/E0433/E0425:
// BadgeSpec, CaptionMode, DuckSpec, CaptionsSpec, DISSOLVE_SEC,
// default_media_dir, load_captions_file tidak ketemu di root.)
pub use spec::*;

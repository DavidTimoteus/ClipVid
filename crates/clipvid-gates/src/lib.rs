//! ClipVid gates — 11 gerbang audit native (Fase 5b, stage 3).
//!
//! Sumber: `fase5b-gates/src/gates/` (tidak diubah). ffmpeg CLI tetap
//! subprocess; yang native adalah logika gerbangnya (lihat `gates/mod.rs`).
//!
//! Re-export di sini supaya `clipvid-cli` memakai jalur yang sama seperti
//! wrapper 5b dulu (`crate::gates::…` → `clipvid_gates::…`).

pub mod gates;

pub use gates::{FrameCache, NATIVE_GATES, is_native};
pub use gates::report;
pub use gates::runner;
pub use gates::spec;

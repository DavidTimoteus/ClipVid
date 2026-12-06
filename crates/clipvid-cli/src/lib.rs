//! ClipVid CLI — binary `clip`.
//!
//! `clip gates` / `clip thumbnail` / `clip migrate` ditangani `wrapper` (gabungan Fase 5a +
//! Fase 5b); selain itu perintah diteruskan ke `clipvid::run_cli()`
//! (perilaku render template Fase 3 — tidak berubah).

pub mod run_report;
pub mod wrapper;

//! ClipVid CLI — binary `clip`.
//!
//! `clip gates` / `clip thumbnail` / `clip migrate` ditangani `wrapper` (gabungan Fase 5a +
//! Fase 5b); `clip review` / `clip init` / `clip hits suggest` ditangani modulnya
//! masing-masing (Minggu 4, roadmap §9.1–§9.3); selain itu perintah diteruskan ke
//! `clipvid::run_cli()` (perilaku render template Fase 3 — tidak berubah).

pub mod hits;
pub mod init;
pub mod review;
pub mod run_report;
pub mod wrapper;

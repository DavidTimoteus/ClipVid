//! ClipVid CLI — binary `clip`.
//!
//! `clip gates` / `clip migrate` ditangani `wrapper` (gabungan Fase 5a +
//! Fase 5b); `clip review` / `clip init` / `clip hits suggest` ditangani modulnya
//! masing-masing (Minggu 4, roadmap §9.1–§9.3); `clip render --audio-only`
//! ditangani `audio_only` (§9.4, Minggu 5-C); selain itu perintah diteruskan ke
//! `clipvid::run_cli()` (perilaku render template Fase 3 — tidak berubah).

pub mod audio_only;
pub mod chunk_render;
pub mod hits;
pub mod init;
pub mod review;
pub mod run_report;
pub mod wrapper;

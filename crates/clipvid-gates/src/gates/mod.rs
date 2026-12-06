//! Fase 5b — gerbang gates native (port bertahap dari fase2-gates Python).
//!
//! Stage 1: G6, G3, G10, G8, G6b, G9 — urutan risiko-naik §3.3.
//! Stage 2: + G5, G2 (audio: onset + BGM/ducking, fondasi SOS).
//! Stage 3 (ini): + G7, G1, G4 — SEMUA 11 gerbang native, 0 fallback.
//! ffmpeg CLI tetap subprocess (keputusan §2.3); yang
//! direstrukturisasi adalah EKSTRAKSI FRAME (satu invokasi gabungan per
//! video per run) + DECODE AUDIO (satu invokasi per file per run, cache
//! per path di AudioCtx — f1/raw/v5/template dipakai ulang lintas gerbang;
//! `build_ctx` Python tidak lagi dibangun bila semua gerbang native).
//!
//! Target parity (§3.1, lantai minimum — target sebenarnya SAMA PERSIS):
//! verdict identik + |ΔLUFS| ≤ 0,01, |Δluma| ≤ 0,1, onset ±0.
//! Luma Rec.601 hand-roll (lihat pixels.rs — kalibrasi vs PIL terukur).
//!
//! Pengecualian LUFS (Minggu 5-A, roadmap §8.1): G3 kini diukur crate
//! `ebur128` native (lihat `loudness.rs`), bukan filter ffmpeg.
//! |ΔLUFS| ≤ 0,01 di atas dibaca terhadap `loudnorm input_i` (2
//! desimal); terhadap cetakan `I:` filter ffmpeg yang dibulatkan 0,1
//! LUFS, selisihnya ≤ 0,05 LUFS — itu pembulatan lama, bukan
//! pergeseran. Terhadap `loudnorm input_i`, ΔLUFS terukur ≤ 0,06
//! dan ΔTP = 0,00 pada 4 render (ambang §8.1: < 0,1 / < 0,1 dB).

pub mod audio;
pub mod bgm;
pub mod blackhole;
pub mod cut_count;
pub mod dominance;
pub mod eye;
pub mod ffmpeg;
pub mod filter;
pub mod frame_identity;
pub mod loudness;
pub mod loudnorm;
pub mod outro;
pub mod pixels;
pub mod report;
pub mod runner;
pub mod sfx;
pub mod spec;
pub mod vfx;
pub mod word_audit;

use std::collections::BTreeMap;
use std::path::PathBuf;

/// Cache frame yang diekstrak: nomor frame -> path PNG.
/// Diisi SEKALI per run oleh runner (satu invocation ffmpeg `select`).
pub type FrameCache = BTreeMap<i64, PathBuf>;

/// Urutan gerbang native stage 3 — SEMUA gerbang (subset dari ALL_GATES
/// Python, dalam urutan kanonik).
pub const NATIVE_GATES: &[&str] = &[
    "G1", "G2", "G3", "G4", "G5", "G6", "G6b", "G7", "G8", "G9", "G10",
];

/// Apakah `gid` gerbang native stage 3?
pub fn is_native(gid: &str) -> bool {
    NATIVE_GATES.contains(&gid)
}

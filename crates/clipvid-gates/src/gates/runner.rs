//! Fase 5b — runner gerbang native: ekstraksi frame gabungan + eksekusi
//! gerbang + struktur laporan (mirror run_gates.py).
//!
//! Alur satu run native:
//! 1. Hitung UNION semua frame yang dibutuhkan gerbang video native
//!    (G6b jendela dissolve + G7 titik probe + G8 frame VFX + G9 frame
//!    eye + G10 frame outro) → SATU invocation ffmpeg `select` → cache
//!    per (video, frame) di <outdir>/frames/all_XXXX.png. G7 menambah
//!    ekstraksi v5 (1 invocation) + src VOD (1 invocation, atau 0 bila
//!    cache legacy lengkap).
//! 2. Jalankan tiap gerbang native (G6/G3 tanpa frame; sisanya dari cache).
//! 3. Kembalikan Vec<GateResult> dalam urutan ALL_GATES Python — merge
//!    dengan hasil Python dilakukan di wrapper.rs.
//!
//! Hitung invokasi ffmpeg: runner menghitung sendiri (ekstraksi
//!   gabungan + v5 + src + blackdetect + decode stereo G3 (ebur128
//!   native) + decode audio unik). G3 tidak lagi memanggil filter
//!   `ebur128` / `loudnorm` (Minggu 5-A, roadmap §8.1) — 1 invokasi
//!   decode stereo.
//! Bila semua 11 gerbang native, wrapper TIDAK memanggil run_gates.py
//!   sama sekali — `build_ctx` Python (decode f1/v5/raw eager) tidak
//!   dibangun, jadi tidak ada double-decode (Tugas 4 Stage 3).

use super::audio::AudioCtx;
use super::bgm;
use super::blackhole;
use super::cut_count;
use super::dominance;
use super::eye;
use super::ffmpeg;
use super::frame_identity;
use super::loudnorm;
use super::outro;
use super::report::GateResult;
use super::sfx;
use super::spec::GatesSpec;
use super::vfx;
use super::word_audit;
use super::FrameCache;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Frame-frame yang dibutuhkan SEMUA gerbang video native (union).
pub fn needed_frames_union(spec: &GatesSpec, native: &[&str]) -> Vec<i64> {
    let mut all = BTreeSet::new();
    if native.contains(&"G6b") {
        all.extend(blackhole::needed_frames(spec));
    }
    if native.contains(&"G7") {
        // G7: frame render di titik probe (fin) — masuk union gabungan.
        all.extend(frame_identity::needed_frames(spec));
    }
    if native.contains(&"G8") {
        all.extend(vfx::needed_frames(spec));
    }
    if native.contains(&"G9") {
        all.extend(eye::needed_frames(spec));
    }
    if native.contains(&"G10") {
        all.extend(outro::needed_frames(spec));
    }
    all.into_iter().collect()
}

/// Hasil satu run native: gerbang + statistik invokasi.
pub struct NativeRun {
    pub results: Vec<GateResult>,
    /// Jumlah invocation ffmpeg yang dilakukan sisi native.
    pub ffmpeg_invocations: usize,
    /// Jumlah frame unik yang diekstrak dalam 1 invocation gabungan.
    pub frames_extracted: usize,
    /// Jumlah file audio unik yang di-decode sisi native (cache per path).
    pub audio_files_decoded: usize,
    /// Hit cache band/env/decomp (penghematan komputasi ulang).
    pub audio_cache_hits: (usize, usize, usize),
}

/// Jalankan gerbang native `native` (subset dari NATIVE_GATES) atas `spec`.
/// `workdir` = <outdir>/frames (sama seperti Python build_ctx).
/// Frame diekstrak SEKALI (bila ada gerbang video native); G6/G3 tidak
/// butuh frame. Tiap gerbang yang exception (di Python: try/except →
/// status ERROR) di sini juga jadi GateResult ERROR, bukan panic —
/// suite tidak boleh mati karena satu gerbang.
pub fn run_native(
    spec: &GatesSpec,
    native: &[&str],
    workdir: &Path,
) -> NativeRun {
    let mut invocations = 0usize;
    let mut frames_extracted = 0usize;

    // --- 1. Ekstraksi gabungan (1 invocation) ---
    let need_video = native
        .iter()
        .any(|g| matches!(*g, "G6b" | "G7" | "G8" | "G9" | "G10"));
    let mut cache: FrameCache = BTreeMap::new();
    let mut extract_error: Option<String> = None;
    if need_video {
        let union = needed_frames_union(spec, native);
        frames_extracted = union.len();
        match ffmpeg::extract_frames(&spec.render, &union, "all", workdir) {
            Ok(m) => {
                invocations += 1;
                cache = m;
            }
            Err(e) => extract_error = Some(e),
        }
    }

    // --- 1a. Ekstraksi G7: v5_final + src VOD (bila G7 native) ---
    // Python: fin dari cache union di atas (byte-identik dengan ekstraksi
    // per-gerbang — Stage 1); v5 SELALU diekstrak ulang (1 invocation);
    // src dari cache legacy bila lengkap, kalau tidak diekstrak dari VOD
    // (1 invocation, cache=True di Python). Bila cache legacy dipakai,
    // TIDAK ada invocation src — itu penghematan yang sama dengan Python.
    let mut v5_frames: Option<FrameCache> = None;
    let mut v5_error: Option<String> = None;
    let mut src_frames: BTreeMap<i64, PathBuf> = BTreeMap::new();
    let mut src_error: Option<String> = None;
    if native.contains(&"G7") {
        if let Some(v5_path) = spec
            .references
            .as_ref()
            .and_then(|r| r.v5_final.clone())
        {
            match ffmpeg::extract_frames(
                &v5_path,
                &frame_identity::needed_frames(spec),
                "v5",
                workdir,
            ) {
                Ok(m) => {
                    invocations += 1;
                    v5_frames = Some(m);
                }
                Err(e) => v5_error = Some(e),
            }
        }
        match frame_identity::legacy_src_paths(spec) {
            Some(m) => src_frames = m,
            None => {
                let vod = spec
                    .references
                    .as_ref()
                    .map(|r| r.vod.clone())
                    .unwrap_or_default();
                match frame_identity::vod_idxs(spec) {
                    Ok(idxs) => {
                        match ffmpeg::extract_frames(&vod, &idxs, "src", workdir) {
                            Ok(m) => {
                                invocations += 1;
                                src_frames = m;
                            }
                            Err(e) => src_error = Some(e),
                        }
                    }
                    Err(e) => src_error = Some(e),
                }
            }
        }
    }

    // --- 1b. Konteks audio (1x per run, bila ada gerbang audio native) ---
    // AudioCtx men-decode f1 + raw SEKALI + memuat kata + bank SOS.
    // Dibangun LAZY: gagal di sini (mis. spec tanpa words_file) hanya
    // menggagalkan gerbang audio, bukan gerbang video.
    // Stage 3: v5_final di-decode LAZY di dalam AudioCtx (hanya bila
    // G1/G4 memakainya) — G5/G2 tidak menambah invocation v5.
    let need_audio = native
        .iter()
        .any(|g| matches!(*g, "G1" | "G2" | "G4" | "G5"));
    let mut audio_ctx: Option<AudioCtx> = None;
    let mut audio_error: Option<String> = None;
    if need_audio {
        match AudioCtx::new(spec) {
            Ok(c) => audio_ctx = Some(c),
            Err(e) => audio_error = Some(e),
        }
    }

    // --- 2. Jalankan gerbang (urutan ALL_GATES Python) ---
    // Urutan akhir laporan diatur wrapper saat merge (ALL_GATES);
    // di sini urutan eksekusi mengikuti ALL_GATES Python.
    // Gerbang audio (G1, G2, G4, G5) dijalankan lebih dulu; setelah semuanya
    // selesai, `audio_ctx` langsung di-drop agar buffer PCM f32 dibebaskan
    // sebelum gerbang video (G7, G10, G8, G6b, G9) memuat frame PNG ke RAM.
    let mut results = vec![];
    let mut audio_files = 0usize;
    let mut audio_hits = (0usize, 0usize, 0usize);
    let mut audio_ctx_recorded = false;
    let last_audio_gate = ["G1", "G2", "G4", "G5"]
        .into_iter()
        .filter(|g| native.contains(g))
        .next_back();
    for gid in ["G1", "G2", "G3", "G4", "G5", "G6", "G6b", "G7", "G8", "G9", "G10"] {
        if !native.contains(&gid) {
            continue;
        }
        let t0 = Instant::now();
        let res: Result<GateResult, String> = (|| {
            if let Some(e) = &extract_error {
                if matches!(gid, "G6b" | "G7" | "G8" | "G9" | "G10") {
                    return Err(format!("ekstraksi frame gabungan gagal: {e}"));
                }
            }
            if let Some(e) = &audio_error {
                if matches!(gid, "G1" | "G2" | "G4" | "G5") {
                    return Err(format!("konteks audio gagal: {e}"));
                }
            }
            match gid {
                "G1" => {
                    let c = audio_ctx
                        .as_mut()
                        .ok_or("konteks audio tidak dibangun")?;
                    sfx::gate_sfx(c)
                }
                "G2" => {
                    let c = audio_ctx
                        .as_mut()
                        .ok_or("konteks audio tidak dibangun")?;
                    bgm::gate_bgm(c)
                }
                "G4" => {
                    let c = audio_ctx
                        .as_mut()
                        .ok_or("konteks audio tidak dibangun")?;
                    dominance::gate_dominance(c)
                }
                "G5" => {
                    let c = audio_ctx
                        .as_mut()
                        .ok_or("konteks audio tidak dibangun")?;
                    word_audit::gate_word_audit(c)
                }
                "G6" => {
                    invocations += 1; // blackdetect
                    cut_count::gate_cut_count(spec)
                }
                "G3" => {
                    invocations += 1; // decode stereo -> ebur128 native (§8.1)
                    loudnorm::gate_loudnorm(spec)
                }
                "G7" => {
                    if let Some(e) = &v5_error {
                        return Err(format!("ekstraksi v5 gagal: {e}"));
                    }
                    if let Some(e) = &src_error {
                        return Err(format!("ekstraksi src VOD gagal: {e}"));
                    }
                    frame_identity::gate_frame_identity(spec, &cache, &v5_frames, &src_frames)
                }
                "G10" => outro::gate_outro(spec, &cache),
                "G8" => vfx::gate_vfx(spec, &cache),
                "G6b" => blackhole::gate_blackhole(spec, &cache),
                "G9" => eye::gate_eye_check(spec, &cache, workdir),
                _ => unreachable!(),
            }
        })();
        let mut r = match res {
            Ok(r) => r,
            Err(e) => GateResult::new(
                gid,
                gid,
                "ERROR",
                format!("exception: {e}"),
                serde_json::json!({}),
                vec![],
                vec![],
            ),
        };
        r.elapsed_s = Some(super::report::py_round(t0.elapsed().as_secs_f64(), 1));
        results.push(r);

        if last_audio_gate == Some(gid) && !audio_ctx_recorded {
            if let Some(c) = audio_ctx.take() {
                audio_files = c.audio_files_decoded();
                audio_hits = c.cache_hits;
                invocations += c.ffmpeg_invocations;
                drop(c);
            }
            audio_ctx_recorded = true;
        }
    }

    if !audio_ctx_recorded {
        if let Some(c) = audio_ctx.take() {
            audio_files = c.audio_files_decoded();
            audio_hits = c.cache_hits;
            invocations += c.ffmpeg_invocations;
        }
    }

    NativeRun {
        results,
        ffmpeg_invocations: invocations,
        frames_extracted,
        audio_files_decoded: audio_files,
        audio_cache_hits: audio_hits,
    }
}

/// Path workdir frame Python: <outdir>/frames.
pub fn frames_workdir(outdir: &Path) -> PathBuf {
    outdir.join("frames")
}

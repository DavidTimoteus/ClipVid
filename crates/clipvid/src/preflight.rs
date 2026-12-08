//! P-7 preflight RAM (roadmap terpadu §9.6 + audit §10A + kalibrasi 8 Des 2026).
//!
//! Sejarah & kalibrasi:
//! - Rumus awal (`durasi_vod_menit × 23 MB + 1536 MB`) dibuat sebelum audio
//!   window mode (`voice_window.rs`) ada dan memakai base datar 1536 MB.
//! - Pengukuran live 8 Des 2026 (`ANALISIS-CLIPVID-VS-REMOTION-HYPERFRAMES`)
//!   membuktikan rumus datar itu keliru di kedua ujung:
//!   - Render pendek 120 frame (2 dtk): puncak terukur **464,2 MB** (base
//!     1536 MB menolak mentah-mentah tanpa alasan kuat).
//!   - Render penuh 2130 frame (35,5 dtk, 4 worker): RSS tumbuh **1,13 GB
//!     (0:31) → 1,73 GB (7:06)** karena decoder pool, `PixmapPool`,
//!     `SvgrCache`, dan encoder per-worker menumpuk selama render — di ATAS
//!     estimasi datar 1551 MB.
//!
//! Model terkalibrasi (menggantikan base datar):
//! ```text
//! kebutuhan_MB = BASE_PROCESS_MB
//!              + concurrency × WORKER_OVERHEAD_MB
//!              + render_frames × MB_PER_RENDER_FRAME
//!              + audio_span_menit × MB_PER_VOD_MINUTE
//! ```
//! - `BASE_PROCESS_MB = 250.0` (proses + media/font + metadata).
//! - `WORKER_OVERHEAD_MB = 120.0` per worker thread (`VideoDecodersWorker`,
//!   `SvgrCache`, `PixmapPool`, `SegmentWriter`).
//! - `MB_PER_RENDER_FRAME = 0.48` (pertumbuhan RSS sepanjang render).
//! - `MB_PER_VOD_MINUTE = 23.0` (preload PCM stereo 48 kHz f32 — hanya untuk
//!   jendela voice bila window mode aktif, atau seluruh VOD bila fallback).
//!
//! Bila kebutuhan melebihi `MemAvailable` (`/proc/meminfo`), render DITOLAK
//! sebelum decode apa pun, dengan rincian komponen + saran chunking
//! (`clip chunk-render` / `--chunk-frames 640`) atau `CLIPVID_THREADS=1`.

use std::path::Path;
use std::process::Command;

/// MB per menit audio yang di-decode ke RAM (`decode_all_channels` stereo 48 kHz f32).
pub const MB_PER_VOD_MINUTE: f64 = 23.0;
/// Overhead dasar proses `clip` + metadata media + fontdb (MB).
pub const BASE_PROCESS_MB: f64 = 250.0;
/// Overhead per worker thread fframes (decoder pool + SvgrCache + PixmapPool + encoder, MB).
pub const WORKER_OVERHEAD_MB: f64 = 120.0;
/// Pertumbuhan RSS terkalibrasi per frame yang dirender (MB/frame).
/// Kalibrasi: 2130f @ 4 worker ≈ 250 + 480 + 1022 + 14 = 1766 MB (~1,73 GB terukur).
pub const MB_PER_RENDER_FRAME: f64 = 0.48;
/// Base datar lama (dipertahankan hanya untuk kompatibilitas `estimate_mb`).
const LEGACY_BASE_MB: f64 = 1536.0;

/// Rincian komponen estimasi RAM (MB) untuk transparansi diagnostik.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreflightEstimate {
    pub base_mb: f64,
    pub workers_mb: f64,
    pub frame_growth_mb: f64,
    pub audio_mb: f64,
    pub total_mb: f64,
    pub render_frames: usize,
    pub concurrency: usize,
    pub audio_span_secs: f64,
}

/// Durasi (detik) sebuah file media via ffprobe, atau None bila gagal.
fn media_duration_secs(path: &Path) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            &path.to_string_lossy(),
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
}

/// MemAvailable (MB) dari /proc/meminfo, atau None bila tidak ada.
fn mem_available_mb() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

/// Hitung estimasi RAM terkalibrasi dari jumlah frame yang dirender,
/// jumlah worker (`concurrency`), dan durasi audio yang di-decode (detik).
pub fn estimate_render_breakdown(
    render_frames: usize,
    concurrency: usize,
    audio_span_secs: f64,
) -> PreflightEstimate {
    let workers = concurrency.max(1);
    let span = audio_span_secs.max(0.0);
    let base_mb = BASE_PROCESS_MB;
    let workers_mb = workers as f64 * WORKER_OVERHEAD_MB;
    let frame_growth_mb = render_frames as f64 * MB_PER_RENDER_FRAME;
    let audio_mb = span / 60.0 * MB_PER_VOD_MINUTE;
    let total_mb = base_mb + workers_mb + frame_growth_mb + audio_mb;
    PreflightEstimate {
        base_mb,
        workers_mb,
        frame_growth_mb,
        audio_mb,
        total_mb,
        render_frames,
        concurrency: workers,
        audio_span_secs: span,
    }
}

/// Estimasi kebutuhan RAM (MB) untuk render tertentu.
pub fn estimate_render_mb(render_frames: usize, concurrency: usize, audio_span_secs: f64) -> f64 {
    estimate_render_breakdown(render_frames, concurrency, audio_span_secs).total_mb
}

/// Keputusan tolak/lanjut murni dari model terkalibrasi (dipakai unit test).
pub fn would_refuse_render(
    render_frames: usize,
    concurrency: usize,
    audio_span_secs: f64,
    mem_available_mb: f64,
) -> bool {
    estimate_render_mb(render_frames, concurrency, audio_span_secs) > mem_available_mb
}

/// Estimasi kebutuhan RAM (MB) model lama berbasis durasi VOD saja
/// (dipertahankan untuk referensi / kompatibilitas pemanggil lama).
pub fn estimate_mb(duration_secs: f64) -> f64 {
    duration_secs / 60.0 * MB_PER_VOD_MINUTE + LEGACY_BASE_MB
}

/// Keputusan tolak/lanjut model lama (dipakai tes kompatibilitas).
pub fn would_refuse(duration_secs: f64, mem_available_mb: f64) -> bool {
    estimate_mb(duration_secs) > mem_available_mb
}

/// Estimasi kebutuhan RAM (MB) untuk jendela audio saja (model terkalibrasi
/// dengan asumsi default 2 worker tanpa beban pertumbuhan frame penuh).
pub fn estimate_mb_for_window(audio_span_secs: f64) -> f64 {
    estimate_render_mb(0, 2, audio_span_secs)
}

/// Parse jumlah frame dari argumen range CLI (`"0f..640f"`, `"0..640"`,
/// `"10s..20s"`, `"start..end"`) bila sederhana & deterministik. Mengembalikan
/// `total_frames` bila range tidak diberikan atau berupa nama scene.
pub fn estimate_range_frames(range_arg: Option<&str>, total_frames: usize, fps: usize) -> usize {
    let Some(raw) = range_arg.map(str::trim).filter(|s| !s.is_empty()) else {
        return total_frames;
    };
    if raw == "all" || raw == "*" {
        return total_frames;
    }
    let Some((start_s, end_s)) = raw.split_once("..") else {
        return total_frames;
    };
    let parse_point = |tok: &str, default: usize| -> Option<usize> {
        let t = tok.trim();
        if t.is_empty() {
            return Some(default);
        }
        if t == "start" {
            return Some(0);
        }
        if t == "end" {
            return Some(total_frames);
        }
        if let Some(f) = t.strip_suffix('f') {
            return f.parse::<usize>().ok();
        }
        if let Some(secs) = t.strip_suffix('s') {
            let s = secs.parse::<f64>().ok()?;
            return Some((s * fps.max(1) as f64).round() as usize);
        }
        t.parse::<usize>().ok()
    };
    let Some(start) = parse_point(start_s, 0) else {
        return total_frames;
    };
    let Some(end) = parse_point(end_s, total_frames) else {
        return total_frames;
    };
    let s = start.min(total_frames);
    let e = end.min(total_frames);
    if e > s { e - s } else { total_frames }
}

/// Preflight RAM terkalibrasi sebelum render (`run_cli`).
/// - Bila `window_audio_span_secs` = `Some(span)`, audio hanya dihitung
///   sebesar `span` (window mode §8.3 aktif).
/// - Bila `None` (fallback jalur lama), durasi VOD diukur via `ffprobe`
///   dan seluruh audio VOD dihitung (`23 MB/menit`).
pub fn check_ram_preflight_render(
    vod_path: &Path,
    render_frames: usize,
    concurrency: usize,
    window_audio_span_secs: Option<f64>,
) -> Result<PreflightEstimate, String> {
    let audio_span_secs = match window_audio_span_secs {
        Some(span) => span,
        None => match media_duration_secs(vod_path) {
            Some(dur) => dur,
            None => {
                eprintln!(
                    "warning: preflight RAM dilewati — durasi VOD tidak bisa diukur (ffprobe gagal untuk {}); render lanjut tanpa penolakan dini",
                    vod_path.display()
                );
                return Ok(estimate_render_breakdown(render_frames, concurrency, 0.0));
            }
        },
    };
    let est = estimate_render_breakdown(render_frames, concurrency, audio_span_secs);
    let Some(available) = mem_available_mb() else {
        eprintln!(
            "warning: preflight RAM dilewati — /proc/meminfo tidak ada (bukan Linux); estimasi {:.0} MB ({}f, {} worker)",
            est.total_mb, est.render_frames, est.concurrency
        );
        return Ok(est);
    };
    if est.total_mb <= available {
        eprintln!(
            "info: preflight RAM OK — estimasi {:.0} MB (base {:.0} + {}w×{:.0} + {}f×{:.2} + audio {:.0}) <= MemAvailable {:.0} MB",
            est.total_mb,
            est.base_mb,
            est.concurrency,
            WORKER_OVERHEAD_MB,
            est.render_frames,
            MB_PER_RENDER_FRAME,
            est.audio_mb,
            available
        );
        return Ok(est);
    }
    let mode_label = if window_audio_span_secs.is_some() {
        format!("window audio {:.1} dtk", audio_span_secs)
    } else {
        format!("VOD penuh {:.1} dtk (window mode mati)", audio_span_secs)
    };
    Err(format!(
        "RAM tidak cukup untuk render ini: {render_frames} frame, {concurrency} worker, {mode_label} → estimasi {need:.0} MB (base {base:.0} + worker {w:.0} + frame {fg:.0} + audio {au:.0}), MemAvailable {avail:.0} MB.\n\
         Render ditolak SEBELUM decode supaya tidak mati OOM di tengah jalan.\n\
         Workaround:\n\
         1) Pakai chunked render (reset RSS antar segmen + resume): `clip chunk-render --spec <clip.json> -o <out.mp4> --chunk-frames 640 --resume`\n\
         2) Turunkan worker (hemat ~120 MB/worker): `CLIPVID_THREADS=1 clip ...`",
        need = est.total_mb,
        base = est.base_mb,
        w = est.workers_mb,
        fg = est.frame_growth_mb,
        au = est.audio_mb,
        avail = available
    ))
}

/// Preflight RAM dengan audio window decode (§8.3) — pembungkus kompatibel.
pub fn check_ram_preflight_window(vod_path: &Path, audio_span_secs: f64) -> Result<(), String> {
    check_ram_preflight_render(vod_path, 0, 2, Some(audio_span_secs)).map(|_| ())
}

/// Preflight RAM jalur lama (tanpa window mode) — pembungkus kompatibel.
pub fn check_ram_preflight(vod_path: &Path) -> Result<(), String> {
    check_ram_preflight_render(vod_path, 0, 2, None).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibrated_model_matches_live_vm_measurements() {
        // 1) Render pendek 120 frame (2 dtk), 1–2 worker: terukur 464,2 MB.
        // Model harus dekat (< 600 MB), tidak lagi menolak di ~1538 MB.
        let short_1w = estimate_render_mb(120, 1, 2.0);
        let short_2w = estimate_render_mb(120, 2, 2.0);
        assert!(
            (400.0..500.0).contains(&short_1w),
            "120f 1w harus ~428 MB, dapat {short_1w}"
        );
        assert!(
            (500.0..600.0).contains(&short_2w),
            "120f 2w harus ~548 MB, dapat {short_2w}"
        );
        // Pada MemAvailable 600 MB, render pendek 120f LOLOS (dulu ditolak 1538 > 600).
        assert!(!would_refuse_render(120, 2, 2.0, 600.0));

        // 2) Render penuh 2130 frame (35,5 dtk), 4 worker: terukur 1,73 GB (~1766 MB).
        let full_4w = estimate_render_mb(2130, 4, 35.5);
        assert!(
            (1700.0..1850.0).contains(&full_4w),
            "2130f 4w harus ~1766 MB (live 1,73 GB), dapat {full_4w}"
        );
        // Saat RAM sisa 1551 MB, render 4 worker DITOLAK (mencegah OOM di menit ke-7).
        assert!(would_refuse_render(2130, 4, 35.5, 1551.0));

        // 3) Chunk 640 frame dengan 1 worker hemat RAM jauh di bawah render penuh.
        let chunk_1w = estimate_render_mb(640, 1, 10.7);
        assert!(
            chunk_1w < 700.0,
            "chunk 640f 1w harus < 700 MB, dapat {chunk_1w}"
        );
        assert!(!would_refuse_render(640, 1, 10.7, 800.0));
    }

    #[test]
    fn fallback_without_window_charges_full_vod_audio() {
        // VOD 110 mnt (6600 dtk) tanpa window mode menambah 110 * 23 = 2530 MB.
        let with_win = estimate_render_mb(2130, 2, 35.5);
        let no_win = estimate_render_mb(2130, 2, 6600.0);
        assert!((no_win - with_win - 2516.4).abs() < 1.0);
    }

    #[test]
    fn range_frame_estimator_parses_common_specs() {
        assert_eq!(estimate_range_frames(None, 2130, 60), 2130);
        assert_eq!(estimate_range_frames(Some("all"), 2130, 60), 2130);
        assert_eq!(estimate_range_frames(Some("0f..640f"), 2130, 60), 640);
        assert_eq!(estimate_range_frames(Some("640..1280"), 2130, 60), 640);
        assert_eq!(estimate_range_frames(Some("10s..20s"), 2130, 60), 600);
        assert_eq!(estimate_range_frames(Some("1800f.."), 2130, 60), 330);
        assert_eq!(estimate_range_frames(Some("..500f"), 2130, 60), 500);
    }

    #[test]
    fn formula_matches_audit() {
        // Kompatibilitas API lama estimate_mb: VOD 2 jam = 120 mnt → 4296 MB.
        assert!((estimate_mb(120.0 * 60.0) - 4296.0).abs() < f64::EPSILON);
    }

    #[test]
    fn window_estimate_uses_span_not_vod_duration() {
        let need = estimate_mb_for_window(233.4133);
        assert!(need < estimate_mb(6597.0));
    }

    #[test]
    fn refusal_boundary() {
        assert!(!would_refuse(60.0 * 60.0, 6500.0));
        assert!(would_refuse(300.0 * 60.0, 6500.0));
        assert!(!would_refuse(120.0 * 60.0, 4296.0));
    }

    #[test]
    fn preflight_passes_on_short_vod() {
        let tracked = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../clipvid-spec/examples/nyolong/media/outro_1080p60.mp4");
        let tmp_mp4 = std::env::temp_dir().join(format!(
            "clipvid-preflight-short-{}.mp4",
            std::process::id()
        ));
        let target = if tracked.is_file() {
            tracked
        } else {
            let status = Command::new("ffmpeg")
                .args([
                    "-y",
                    "-v",
                    "error",
                    "-nostdin",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=c=black:s=64x64:r=60:d=4",
                    "-c:v",
                    "libx264",
                    "-t",
                    "4",
                    &tmp_mp4.to_string_lossy(),
                ])
                .status()
                .expect("ffmpeg harus tersedia untuk membuat mp4 sintetis 4 dtk");
            assert!(status.success(), "ffmpeg sintetis 4 dtk gagal");
            tmp_mp4.clone()
        };

        let d = media_duration_secs(&target);
        assert!(d.is_some(), "ffprobe harus bisa mengukur durasi {target:?}");
        let d = d.unwrap();
        assert!(
            (3.5..4.5).contains(&d),
            "durasi mp4 harus ~4 dtk, dapat {d}"
        );
        let res = check_ram_preflight_render(&target, 240, 2, Some(d));
        let _ = std::fs::remove_file(&tmp_mp4);
        assert!(
            res.is_ok(),
            "preflight harus lolos untuk VOD 4 dtk: {res:?}"
        );
    }
}

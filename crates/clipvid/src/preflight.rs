//! P-7 preflight RAM (roadmap terpadu §9.6 + audit §10A).
//!
//! `decode_all_channels` memuat SELURUH audio VOD ke RAM. Untuk VOD panjang
//! ini bisa memakai beberapa gigabyte dan membuat render mati OOM setelah
//! berjalan beberapa menit — jauh lebih buruk daripada ditolak di awal.
//!
//! Rumus estimasi (dari audit, JANGAN diubah tanpa bukti baru):
//! ```text
//! kebutuhan_MB = durasi_vod_menit × 23 MB + 1536 MB
//! ```
//! Bila kebutuhan melebihi `MemAvailable` (`/proc/meminfo`), render
//! DITOLAK sebelum decode apa pun, dengan pesan yang jelas + saran
//! workaround. Bila durasi tidak bisa diukur (ffprobe gagal) atau
//! `/proc/meminfo` tidak ada (bukan Linux), preflight hanya memberi warning
//! dan TIDAK memblokir — tidak ada data, tidak ada penolakan.

use std::path::Path;
use std::process::Command;

/// MB per menit VOD (audio decode) + overhead dasar (MB) — rumus audit.
const MB_PER_VOD_MINUTE: f64 = 23.0;
const BASE_MB: f64 = 1536.0;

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

/// Estimasi kebutuhan RAM (MB) untuk VOD sepanjang `duration_secs`.
pub fn estimate_mb(duration_secs: f64) -> f64 {
    duration_secs / 60.0 * MB_PER_VOD_MINUTE + BASE_MB
}

/// Keputusan tolak/lanjut murni dari angka (dipakai unit test).
pub fn would_refuse(duration_secs: f64, mem_available_mb: f64) -> bool {
    estimate_mb(duration_secs) > mem_available_mb
}

/// Estimasi kebutuhan RAM (MB) bila audio yang di-decode HANYA jendela
/// sepanjang `audio_span_secs` (window mode §8.3) — bukan seluruh VOD.
/// Rumus sama (23 MB/menit + 1,5 GB dasar); yang berubah hanya durasi
/// audionya: span jendela voice, bukan durasi VOD.
pub fn estimate_mb_for_window(audio_span_secs: f64) -> f64 {
    audio_span_secs / 60.0 * MB_PER_VOD_MINUTE + BASE_MB
}

/// Preflight RAM dengan audio window decode (§8.3): kebutuhan dihitung
/// dari span jendela audio (`audio_span_secs`, detik), bukan durasi
/// VOD penuh. `vod_path` hanya dipakai untuk pesan (durasi penuh
/// ditampilkan sebagai konteks bila terukur). Dipakai `run_cli` bila
/// window mode aktif; bila tidak, pakai [`check_ram_preflight`].
pub fn check_ram_preflight_window(vod_path: &Path, audio_span_secs: f64) -> Result<(), String> {
    let Some(available) = mem_available_mb() else {
        eprintln!(
            "warning: preflight RAM dilewati — /proc/meminfo tidak ada (bukan Linux); render lanjut tanpa penolakan dini"
        );
        return Ok(());
    };
    let need = estimate_mb_for_window(audio_span_secs);
    if need <= available {
        return Ok(());
    }
    let dur = media_duration_secs(vod_path);
    let dur_s = match dur {
        Some(d) => format!("{d:.1} detik"),
        None => "tidak terukur".to_string(),
    };
    Err(format!(
        "RAM tidak cukup untuk render ini: VOD {dur_s} → jendela audio {audio_span_secs:.1} detik → estimasi {need:.0} MB (rumus: {span:.1} mnt × 23 MB + 1,5 GB), MemAvailable {avail:.0} MB.\n\
         Render ditolak SEBELUM decode supaya tidak mati OOM di tengah jalan.\n\
         Workaround: potong VOD ke jendela yang dibutuhkan saja (metode Moni: download jendela penuh TANPA -ss, mux -c copy jadi 1 file), lalu build ulang dengan VOD yang lebih pendek.",
        need = need,
        span = audio_span_secs / 60.0,
        avail = available
    ))
}

/// Preflight RAM sebelum render. Mengembalikan Err (pesan untuk pengguna)
/// bila estimasi kebutuhan melebihi MemAvailable — pemanggil harus
/// membatalkan render. Ok(()) bila aman ATAU bila tidak bisa diukur
/// (warning sudah dicetak — jangan memblokir tanpa data).
pub fn check_ram_preflight(vod_path: &Path) -> Result<(), String> {
    let Some(duration) = media_duration_secs(vod_path) else {
        eprintln!(
            "warning: preflight RAM dilewati — durasi VOD tidak bisa diukur (ffprobe gagal untuk {}); render lanjut tanpa penolakan dini",
            vod_path.display()
        );
        return Ok(());
    };
    let Some(available) = mem_available_mb() else {
        eprintln!(
            "warning: preflight RAM dilewati — /proc/meminfo tidak ada (bukan Linux); render lanjut tanpa penolakan dini"
        );
        return Ok(());
    };
    let minutes = duration / 60.0;
    let need = estimate_mb(duration);
    if !would_refuse(duration, available) {
        return Ok(());
    }
    Err(format!(
        "RAM tidak cukup untuk render ini: VOD {durasi:.1} detik ({minutes:.1} menit) → estimasi {need:.0} MB (rumus: {minutes:.1} mnt × 23 MB + 1,5 GB), MemAvailable {avail:.0} MB.\n\
         Render ditolak SEBELUM decode supaya tidak mati OOM di tengah jalan.\n\
         Workaround: potong VOD ke jendela yang dibutuhkan saja (metode Moni: download jendela penuh TANPA -ss, mux -c copy jadi 1 file), lalu build ulang dengan VOD yang lebih pendek.\n\
         (Window mode roadmap §8.3 — ekstrak jendela audio ke WAV sementara — SUDAH tersedia di voice_window.rs; penolakan ini berarti window mode tidak aktif (fallback) atau span jendela sendiri masih terlalu besar.)",
        durasi = duration,
        need = need,
        minutes = minutes,
        avail = available
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_matches_audit() {
        // VOD 2 jam = 120 mnt → 120×23 + 1536 = 4296 MB (target audit: <5 GB).
        assert!((estimate_mb(120.0 * 60.0) - 4296.0).abs() < f64::EPSILON);
        // VOD 24,3 dtk (Nenek) → 0,405×23 + 1536 ≈ 1545 MB — jauh di bawah RAM VM.
        assert!((estimate_mb(24.3) - 1545.3).abs() < 0.1);
    }

    #[test]
    fn window_estimate_uses_span_not_vod_duration() {
        // Nyolong: union voice 233,4133 dtk → 233,4133/60×23 + 1536.
        let need = estimate_mb_for_window(233.4133);
        assert!((need - 1625.48).abs() < 0.1, "need {need}");
        // vs jalur lama (VOD 110 mnt = 6597 dtk → 4065 MB).
        assert!(need < estimate_mb(6597.0));
        // Nenek: span 20,8 dtk (20,3 + pad 0,5) → ~1544 MB.
        assert!((estimate_mb_for_window(20.8) - 1543.97).abs() < 0.1);
    }

    #[test]
    fn refusal_boundary() {
        // VM ~7,7 GB, MemAvailable tipikal ~6,5 GB: VOD 60 mnt (2916 MB) lolos.
        assert!(!would_refuse(60.0 * 60.0, 6500.0));
        // VOD 5 jam (8436 MB) ditolak pada MemAvailable 6500 MB.
        assert!(would_refuse(300.0 * 60.0, 6500.0));
        // Tepat di batas: kebutuhan == tersedia → tidak ditolak.
        assert!(!would_refuse(120.0 * 60.0, 4296.0));
    }

    #[test]
    fn preflight_passes_on_short_vod() {
        // File outro 4 dtk di repo (bukan VOD klip): durasi harus terukur
        // (~4 dtk) dan preflight harus LOLOS — ini jalur positif live,
        // tanpa perlu render penuh / VOD 110 menit + RAM >4 GB.
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../clipvid-spec/examples/nyolong/media/outro_1080p60.mp4");
        let d = media_duration_secs(&path);
        assert!(d.is_some(), "ffprobe harus bisa mengukur durasi {path:?}");
        let d = d.unwrap();
        assert!((3.5..4.5).contains(&d), "durasi outro harus ~4 dtk, dapat {d}");
        assert!(
            check_ram_preflight(&path).is_ok(),
            "preflight harus lolos untuk VOD 4 dtk"
        );
    }
}

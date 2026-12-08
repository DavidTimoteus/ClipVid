//! Audio window decode — roadmap §8.3 (Minggu 5-A).
//!
//! Masalah: fframes `MediaDirectory::process_media_source` men-decode
//! SELURUH audio setiap file video di media dir
//! (`PreloadedAudioData::decode_raw_file_stereo` →
//! `AudioDecoder::decode_all_channels`). Untuk VOD 110 menit itu
//! ~2,5 GB di RAM (rumus preflight: durasi × 23 MB + 1,5 GB) —
//! render ditolak preflight bila RAM tidak cukup, padahal klip hanya
//! memakai beberapa puluh detik audio VOD (voice window segmen).
//!
//! Solusi (§8.3 opsi 1): potong jendela audio yang dibutuhkan saja ke
//! WAV sementara dengan SATU invokasi ffmpeg, arahkan voice track +
//! audio outro ke WAV itu, dan matikan `decode_video_audio` fframes
//! (`process_media_source_with_options`) supaya audio VOD penuh
//! TIDAK PERNAH di-decode. Jendela = union semua span VOD voice
//! segmen (+ padding 0,5 dtk di depan, lihat `WINDOW_PAD_SECS`).
//! File WAV tinggal di media dir (fframes hanya membaca SATU folder
//! media) dengan nama deterministik; dihapus lagi setelah `clip` selesai
//! (bila proses mati di tengah, sisa file ditimpa run berikutnya dan
//! tidak berbahaya — hanya audio kecil).
//!
//! Yang TIDAK berubah: video VOD tetap di-decode streaming per frame
//! (bukan preload); BGM/SFX (file audio) tetap di-decode penuh seperti
//! biasa (kecil); hasil audio mix SAMA — dibuktikan tes kesetaraan
//! di bawah (korelasi > 0,9999, onset tidak bergeser).
//!
//! Akurasi potong: HANYA `-ss` SETELAH `-i` yang dipakai (decode +
//! buang — akurat sampel). `-ss` SEBELUM `-i` (lompat kasar ke batas
//! paket) TERUKUR tidak akurat: pada render Nyolong 5e, potong
//! dengan input-seek memberi max |diff| 0,033 / r 0,99992 terhadap
//! decode penuh, sementara output-`-ss` saja memberi max |diff|
//! 0,000000 / r 1,000000 (bit-exact) — lihat tes
//! `cut_setara_dengan_decode_penuh`. Harga output-`-ss`: ffmpeg
//! men-decode audio dari awal sampai akhir jendela (tanpa menahan
//! di RAM) — lambat sedikit, tapi benar; ini juga sejalan dengan
//! larangan sloppy-seek di AGENTS.md. Start/end potong DIBULATKAN
//! ke milidetik di Rust DULU, dan rebase offset memakai start
//! efektif itu — jadi tidak ada selisih pembulatan antara potong
//! dan rebase.
//! Padding 0,5 dtk di depan jendela menampung transient resampler
//! (swr) di awal stream, supaya sampel pertama voice track sudah
//! berada di daerah steady-state. WAV memakai `pcm_f32le` (bukan
//! s16): tanpa kuantisasi, sampel = hasil decode AAC yang sama.
//!
//! Fallback: bila potong gagal (ffmpeg error / VOD tanpa audio /
//! media dir tidak bisa ditulis) ATAU env `CLIPVID_NO_VOICE_WINDOW=1`,
//! `run_cli` kembali ke jalur lama (`decode_video_audio: true`,
//! voice dari VOD langsung) dengan warning — render tidak boleh mati
//! hanya karena optimasi ini gagal.
//!
//! Catatan codec (§8.3): Symphonia TIDAK dipakai — potong tetap
//! lewat FFmpeg, jadi Opus/WebM tetap didukung (opsi 3 roadmap).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::spec::ClipSpec;

/// Nama file WAV jendela voice di media dir (deterministik).
pub const VOICE_WINDOW_FILE: &str = "clipvid-voice-window.wav";
/// Nama file WAV audio outro di media dir (deterministik).
pub const OUTRO_AUDIO_FILE: &str = "clipvid-outro-audio.wav";
/// Padding di depan jendela potong (detik) — menampung transient
/// resampler di awal stream; offset voice di-rebase terhadap start
/// efektif (start − pad), jadi padding tidak menggeser apa pun.
pub const WINDOW_PAD_SECS: f64 = 0.5;

/// Union span waktu-VOD [start, end] yang dibutuhkan semua voice
/// track: per segmen [vod_window_start, vod_window_start +
/// (voice_window.1 − voice_window.0)]. None bila tidak ada segmen
/// dengan voice_window positif (klip tanpa voice).
pub fn voice_window_union(spec: &ClipSpec) -> Option<(f64, f64)> {
    let mut start = f64::INFINITY;
    let mut end = f64::NEG_INFINITY;
    for seg in &spec.segments {
        let len = seg.voice_window[1] - seg.voice_window[0];
        if len <= 0.0 {
            continue;
        }
        start = start.min(seg.vod_window_start);
        end = end.max(seg.vod_window_start + len);
    }
    if start.is_infinite() || end <= start {
        None
    } else {
        Some((start, end))
    }
}

/// Potong jendela audio [start, end] (detik, waktu-sumber) dari
/// `src` ke WAV stereo f32le 48 kHz di `out` — SATU invokasi ffmpeg.
/// Start efektif = start − [`WINDOW_PAD_SECS`], dibulatkan ke bawah
/// ke milidetik; end dibulatkan ke atas ke milidetik supaya seluruh
/// jendela tercakup. Mengembalikan (start_efektif, end_efektif) —
/// pemanggil HARUS me-rebase offset voice terhadap start_efektif
/// ini, bukan terhadap start mentah.
pub fn cut_audio_window(
    src: &Path,
    start: f64,
    end: f64,
    out: &Path,
) -> Result<(f64, f64), String> {
    if end <= start {
        return Err(format!(
            "cut_audio_window: jendela kosong [{start}, {end}] untuk {}",
            src.display()
        ));
    }
    let eff_start = ((start - WINDOW_PAD_SECS) * 1000.0).floor() / 1000.0;
    let eff_start = eff_start.max(0.0);
    let eff_end = (end * 1000.0).ceil() / 1000.0;
    // Output-`-ss` saja (akurat sampel — lihat header modul).
    // `-t` membatasi durasi supaya decode berhenti di akhir jendela.
    let dur = eff_end - eff_start;
    let out_str = out.to_string_lossy().into_owned();
    let status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-i",
            &src.to_string_lossy(),
            "-ss",
            &format!("{eff_start:.3}"),
            "-t",
            &format!("{dur:.3}"),
            "-vn",
            "-ac",
            "2",
            "-ar",
            "48000",
            "-c:a",
            "pcm_f32le",
            "-f",
            "wav",
            &out_str,
        ])
        .status()
        .map_err(|e| format!("gagal menjalankan ffmpeg cut_audio_window: {e}"))?;
    if !status.success() {
        return Err(format!(
            "ffmpeg cut_audio_window gagal untuk {} [{eff_start}, {eff_end}] (status {status})",
            src.display()
        ));
    }
    Ok((eff_start, eff_end))
}

/// Siapkan file-file audio jendela untuk satu spec di `media_dir`:
/// potong voice window VOD + audio outro. Mengembalikan
/// `Some((voice_file, voice_base_vod, outro_file))` bila keduanya
/// berhasil — nama file saja (basename di media dir) + detik VOD
/// pada sampel 0 WAV voice. `None` bila voice tidak ada (union
/// kosong) — pemanggil tetap boleh memakai audio outro saja? Tidak:
/// fungsi ini all-or-nothing supaya jalur lama/baru tidak tercampur
/// — bila salah satu gagal, kembalikan Err dan pemanggil fallback
/// ke jalur lama seutuhnya.
pub fn prepare_window_audio(
    spec: &ClipSpec,
    media_dir: &Path,
) -> Result<(String, f64, String), String> {
    let (start, end) = voice_window_union(spec)
        .ok_or_else(|| "prepare_window_audio: spec tidak punya voice window".to_string())?;
    let vod_path = media_dir.join(&spec.vod);
    let voice_out = media_dir.join(VOICE_WINDOW_FILE);
    let (eff_start, _eff_end) = cut_audio_window(&vod_path, start, end, &voice_out)?;
    let outro_path = media_dir.join(&spec.outro.file);
    let outro_out = media_dir.join(OUTRO_AUDIO_FILE);
    cut_audio_window(
        &outro_path,
        spec.outro.range[0],
        spec.outro.range[1],
        &outro_out,
    )?;
    Ok((
        VOICE_WINDOW_FILE.to_string(),
        eff_start,
        OUTRO_AUDIO_FILE.to_string(),
    ))
}

/// Hapus file-file audio jendela (best effort — abaikan error).
pub fn cleanup_window_audio(media_dir: &Path) {
    for f in [VOICE_WINDOW_FILE, OUTRO_AUDIO_FILE] {
        let _ = std::fs::remove_file(media_dir.join(f));
    }
}

/// Path media dir tempat file WAV jendela ditulis — dipakai unit test
/// untuk memastikan nama file tidak bentrok dengan media asli.
pub fn window_audio_paths(media_dir: &Path) -> (PathBuf, PathBuf) {
    (
        media_dir.join(VOICE_WINDOW_FILE),
        media_dir.join(OUTRO_AUDIO_FILE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::ClipSpec;

    fn load_spec(rel: &str) -> ClipSpec {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
        ClipSpec::load(&p).unwrap_or_else(|e| panic!("gagal load {rel}: {e}"))
    }

    #[test]
    fn union_nyolong_tiga_segmen() {
        // clip.json Nyolong: S1 [949.92, 957.4533], S2 [1004.76,
        // 1006.0934], S3 [1179.3, 1183.333] (waktu VOD).
        let spec = load_spec("../../crates/clipvid-spec/examples/nyolong/clip.json");
        let (s, e) = voice_window_union(&spec).expect("harus ada union");
        assert!((s - 949.92).abs() < 1e-6, "start union {s}");
        assert!((e - 1183.3333).abs() < 1e-4, "end union {e}");
        // Span 233,4 dtk → preflight baru ~1625 MB vs lama 4065 MB.
        assert!((e - s - 233.4133).abs() < 0.01, "span {e} - {s}");
    }

    #[test]
    fn union_nenek_satu_segmen() {
        let nenek_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fase4-pilot/pilot/clip.json");
        let spec = if nenek_path.is_file() {
            ClipSpec::load(&nenek_path).unwrap_or_else(|e| panic!("gagal load nenek: {e}"))
        } else {
            let mut s = load_spec("../../crates/clipvid-spec/examples/nyolong/clip.json");
            s.segments.truncate(1);
            s.segments[0].vod_window_start = 1982.5;
            s.segments[0].voice_window = [0.0, 20.3];
            s
        };
        let (s, e) = voice_window_union(&spec).expect("harus ada union");
        assert!((s - 1982.5).abs() < 1e-6, "start union {s}");
        assert!((e - 2002.8).abs() < 1e-6, "end union {e}");
    }

    #[test]
    fn union_kosong_bila_tanpa_voice() {
        let mut spec = load_spec("../../crates/clipvid-spec/examples/nyolong/clip.json");
        for seg in spec.segments.iter_mut() {
            seg.voice_window = [0.0, 0.0];
        }
        assert!(voice_window_union(&spec).is_none());
    }

    /// Decode stereo f32le 48 kHz via ffmpeg (helper tes saja).
    fn decode_stereo(path: &Path) -> Vec<f32> {
        let out = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-nostdin",
                "-i",
                &path.to_string_lossy(),
                "-ac",
                "2",
                "-ar",
                "48000",
                "-f",
                "f32le",
                "-",
            ])
            .output()
            .expect("ffmpeg decode");
        assert!(
            out.status.success(),
            "decode gagal: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.stdout.len().is_multiple_of(4));
        out.stdout
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    }

    fn pearson(a: &[f32], b: &[f32]) -> f64 {
        assert_eq!(a.len(), b.len());
        let n = a.len() as f64;
        let ma = a.iter().map(|&x| x as f64).sum::<f64>() / n;
        let mb = b.iter().map(|&x| x as f64).sum::<f64>() / n;
        let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
        for i in 0..a.len() {
            let x = a[i] as f64 - ma;
            let y = b[i] as f64 - mb;
            num += x * y;
            da += x * x;
            db += y * y;
        }
        num / (da * db).sqrt()
    }

    #[test]
    fn cut_setara_dengan_decode_penuh() {
        // §8.3: korelasi sampel terhadap jalur lama > 0,9999, onset
        // tidak bergeser > 1 sampel. Fixture: render Nyolong 5e
        // (AAC stereo 48 kHz, 17 dtk) sebagai "VOD" mini.
        let fixture =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/parity/nyolong_ws.mp4");
        if !fixture.is_file() {
            return; // fixture tidak ada di VM ini — lewati, bukan gagal
        }
        let dir = std::env::temp_dir().join("clipvid-window-test");
        std::fs::create_dir_all(&dir).expect("mkdir temp");
        let wav = dir.join("window.wav");
        let (eff_start, _eff_end) =
            cut_audio_window(&fixture, 5.0, 10.0, &wav).expect("cut harus jalan");
        assert!((eff_start - 4.5).abs() < 1e-9, "eff_start {eff_start}");
        // Jalur lama: decode penuh lalu iris [5.0, 10.0].
        let full = decode_stereo(&fixture);
        let sr = 48000usize;
        let lo = (5.0 * sr as f64) as usize * 2;
        let hi = (10.0 * sr as f64) as usize * 2;
        let reference = &full[lo..hi];
        // Jalur baru: decode WAV potong, buang padding 0,5 dtk di depan.
        let cut = decode_stereo(&wav);
        let pad = (0.5 * sr as f64) as usize * 2;
        assert_eq!(
            cut.len(),
            reference.len() + pad,
            "panjang WAV {} = referensi {} + padding {}",
            cut.len(),
            reference.len(),
            pad
        );
        let window = &cut[pad..pad + reference.len()];
        let r = pearson(window, reference);
        assert!(r > 0.9999, "korelasi {r} harus > 0,9999");
        let max_diff = window
            .iter()
            .zip(reference.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_diff < 1e-6,
            "max |diff| {max_diff} harus < 1e-6 (bit-exact praktis)"
        );
        // Onset: indeks pertama di atas -40 dBFS harus sama persis.
        let onset = |v: &[f32]| v.iter().position(|&x| x.abs() > 0.01).unwrap_or(usize::MAX);
        assert_eq!(
            onset(window),
            onset(reference),
            "onset tidak boleh bergeser"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Pengukuran loudness native Rust — roadmap §8.1 (Minggu 5-A).
//!
//! Crate `ebur128` (port Rust libebur128, MIT) menggantikan dua
//! invokasi ffmpeg G3 (`ebur128` + `loudnorm` single-pass): decode
//! stereo f32le 48 kHz sekali via ffmpeg, lalu LUFS + true peak +
//! LRA dihitung native.
//!
//! PARITY (diukur 7 Des 2026, ffmpeg 8.1.2 vs ebur128 0.1.11 —
//! render yang sudah ada, tanpa render ulang):
//!
//! | Klip | crate I (LUFS) | loudnorm input_i | ΔI | crate TP max | loudnorm input_tp | ΔTP |
//! |---|---|---|---|---|---|---|
//! | Nyolong (`work/parity/nyolong_ws.mp4`) | -14.34 | -14.36 | 0.02 | -4.44 | -4.44 | 0.00 |
//! | Nenek (`work/parity/nenek_ws.mp4`) | -14.00 | -14.05 | 0.05 | -4.45 | -4.45 | 0.00 |
//! | Bugatti (`bugatti-12/out/bugatti12_full_v2.mp4`) | -13.99 | -14.05 | 0.06 | -1.92 | -1.92 | 0.00 |
//! | Freestyle P-7 (`work/p7-freestyle/out/freestyle_p7.mp4`) | -12.85 | -12.89 | 0.04 | -3.86 | -3.86 | 0.00 |
//!
//! Semua ΔLUFS < 0,1 dan semua ΔTP < 0,1 dB — ambang §8.1 LOLOS
//! untuk LUFS **dan** true peak, jadi FFmpeg TIDAK dipertahankan
//! untuk true peak (keputusan fallback §8.1 tidak terpicu).
//! Ambang gerbang TIDAK dilonggarkan: G3 tetap target ± tol + TP ≤
//! max_tp, hanya sumber angkanya yang berpindah ke native.
//!
//! Catatan LRA (informasional saja di G3, tanpa ambang): nilai crate
//! SAMA dengan `loudnorm input_lra` pada Nyolong (8.50), Nenek
//! (11.70), Freestyle (5.30); Bugatti 3.60 vs input_lra 5.90 —
//! ffmpeg `ebur128` filter sendiri mencetak 3.7 di Bugatti, jadi
//! selisih ini warisan perbedaan implementasi LRA antar-filter
//! ffmpeg, bukan regresi native. LRA tidak menentukan verdict.
//!
//! Catatan presisi: nilai `I:` filter ffmpeg dibulatkan 0,1 LUFS
//! (mis. Nyolong -14.3) sementara crate memberi -14.34 — selisih
//! ≤0,05 LUFS itu pembulatan lama, bukan pergeseran pengukuran.
//! Karena itu klaim parity `|ΔLUFS| ≤ 0,01` di `gates/mod.rs` kini
//! dibaca terhadap `loudnorm input_i` (2 desimal), bukan terhadap
//! cetakan `I:` yang dibulatkan — lihat catatan di mod.rs.

use super::ffmpeg::decode_audio_stereo;

/// Hasil pengukuran loudness native satu file.
#[derive(Debug, Clone, Copy)]
pub struct NativeLoudness {
    /// Integrated loudness (gated, BS.1770) dalam LUFS.
    pub integrated_lufs: f64,
    /// True peak maksimum lintas channel dalam dBTP.
    pub true_peak_dbtp: f64,
    /// Loudness range dalam LU (informasional — tanpa ambang di G3).
    pub lra_lu: f64,
}

/// Ukur LUFS + true peak + LRA file `path` dengan crate `ebur128`.
///
/// Audio di-decode stereo interleaved f32 @48 kHz via ffmpeg
/// (`decode_audio_stereo`) — satu invokasi ffmpeg, menggantikan dua
/// invokasi filter (`ebur128` + `loudnorm`) di G3 lama.
pub fn measure_native(path: &str) -> Result<NativeLoudness, String> {
    let samples = decode_audio_stereo(path)?;
    if !samples.len().is_multiple_of(2) {
        return Err(format!(
            "measure_native {path}: jumlah sampel stereo {} ganjil",
            samples.len()
        ));
    }
    measure_samples(&samples)
}

/// Sama seperti [`measure_native`] tapi dari sampel stereo interleaved
/// yang sudah di-decode (dipakai unit test tanpa ffmpeg).
pub fn measure_samples(samples: &[f32]) -> Result<NativeLoudness, String> {
    if samples.is_empty() {
        return Err("measure_samples: tidak ada sampel".to_string());
    }
    if !samples.len().is_multiple_of(2) {
        return Err(format!(
            "measure_samples: jumlah sampel stereo {} ganjil",
            samples.len()
        ));
    }
    // Mode::I butuh HISTOGRAM untuk loudness_global; TRUE_PEAK untuk
    // true_peak(); LRA untuk loudness_range().
    let mode =
        ebur128::Mode::I | ebur128::Mode::TRUE_PEAK | ebur128::Mode::LRA | ebur128::Mode::HISTOGRAM;
    let mut meter =
        ebur128::EbuR128::new(2, 48000, mode).map_err(|e| format!("EbuR128::new gagal: {e}"))?;
    for chunk in samples.chunks(2 * 4096) {
        meter
            .add_frames_f32(chunk)
            .map_err(|e| format!("EbuR128::add_frames_f32 gagal: {e}"))?;
    }
    let integrated = meter
        .loudness_global()
        .map_err(|e| format!("loudness_global gagal: {e}"))?;
    let tp0 = meter
        .true_peak(0)
        .map_err(|e| format!("true_peak ch0 gagal: {e}"))?;
    let tp1 = meter
        .true_peak(1)
        .map_err(|e| format!("true_peak ch1 gagal: {e}"))?;
    let lra = meter
        .loudness_range()
        .map_err(|e| format!("loudness_range gagal: {e}"))?;
    Ok(NativeLoudness {
        integrated_lufs: integrated,
        true_peak_dbtp: 20.0 * tp0.max(tp1).log10(),
        lra_lu: lra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Referensi ffmpeg `loudnorm` (diukur 7 Des 2026, ffmpeg 8.1.2 —
    /// lihat header modul): input_i / input_tp per render.
    /// Tes ini HANYA menjalankan jalur native (decode stereo + crate)
    /// lalu membandingkan ke angka referensi — tanpa memanggil filter
    /// ffmpeg, supaya tetap cepat (~2 dtk untuk 4 file).
    const PARITY_CASES: &[(&str, f64, f64)] = &[
        (
            "/home/hatch/workspace/motion-klip/super-engine-rust/work/parity/nyolong_ws.mp4",
            -14.36,
            -4.44,
        ),
        (
            "/home/hatch/workspace/motion-klip/super-engine-rust/work/parity/nenek_ws.mp4",
            -14.05,
            -4.45,
        ),
        (
            "/home/hatch/workspace/motion-klip/bugatti-12/out/bugatti12_full_v2.mp4",
            -14.05,
            -1.92,
        ),
        (
            "/home/hatch/workspace/motion-klip/super-engine-rust/work/p7-freestyle/out/freestyle_p7.mp4",
            -12.89,
            -3.86,
        ),
    ];

    #[test]
    fn parity_vs_ffmpeg_loudnorm() {
        // Ambang roadmap §8.1 — TIDAK BOLEH dilonggarkan.
        const MAX_D_LUFS: f64 = 0.1;
        const MAX_D_TP_DB: f64 = 0.1;
        let mut checked = 0;
        for (path, ref_i, ref_tp) in PARITY_CASES {
            if !std::path::Path::new(path).is_file() {
                continue; // fixture tidak ada di VM ini — lewati, bukan gagal
            }
            let m = measure_native(path).expect("measure_native harus jalan");
            let d_i = (m.integrated_lufs - ref_i).abs();
            let d_tp = (m.true_peak_dbtp - ref_tp).abs();
            assert!(
                d_i < MAX_D_LUFS,
                "{path}: ΔLUFS {d_i:.2} (native {} vs loudnorm {ref_i}) melebihi {MAX_D_LUFS}",
                m.integrated_lufs
            );
            assert!(
                d_tp < MAX_D_TP_DB,
                "{path}: ΔTP {d_tp:.2} dB (native {} vs loudnorm {ref_tp}) melebihi {MAX_D_TP_DB}",
                m.true_peak_dbtp
            );
            checked += 1;
        }
        // Bila SEMUA fixture ada, keempat klip harus terperiksa.
        if PARITY_CASES
            .iter()
            .all(|(p, _, _)| std::path::Path::new(p).is_file())
        {
            assert_eq!(checked, 4, "keempat klip parity harus terperiksa");
        }
    }

    #[test]
    fn measure_samples_rejects_empty_and_odd() {
        assert!(measure_samples(&[]).is_err());
        assert!(measure_samples(&[0.1, 0.2, 0.3]).is_err());
    }

    #[test]
    fn measure_samples_silence_is_minus_inf_loudness() {
        // Sunyi total: integrated -inf (crate) — bukan panic; TP -inf dB.
        let silent = vec![0.0f32; 2 * 48000];
        let m = measure_samples(&silent).expect("sunyi harus terukur");
        assert!(m.integrated_lufs.is_infinite() && m.integrated_lufs < 0.0);
        assert!(m.true_peak_dbtp.is_infinite() && m.true_peak_dbtp < 0.0);
    }
}

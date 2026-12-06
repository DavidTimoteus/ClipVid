//! `clip hits suggest` (roadmap §9.2): onset detector → kandidat hit.
//!
//! Detektor onset murni Rust (tanpa dependensi baru): decode audio render
//! via ffmpeg ke PCM mono f32 48 kHz, lalu fungsi onset = energi
//! jendela mentah + energi selisih (transien), masing-masing
//! dinormalisasi median-nya, dengan ambang adaptif median + 6·MAD dan
//! peak-picking berjarak minimal. Aubio BOLEH dipakai sebagai alat
//! pembanding bila binary-nya ada di mesin — BUKAN dependency produksi:
//! bila tidak ada, pembanding dilewati dan itu dicatat (bukan gagal).
//!
//! Gerbang (TETAP — jangan dilonggarkan):
//! - Minimal 8 dari 10 impact referensi muncul dalam ±2 frame.
//! - Referensi default = 10 frame SFX pertama di clip.json (urut file).
//!   `--reference` mengganti daftar itu (mis. untuk klip yang SFX-nya
//!   kurang dari 10).
//! - Pengguna tetap memilih frame akhir setelah melihat contact sheet —
//!   perintah ini hanya MENGUSULKAN kandidat, bukan memutuskan.
//!
//! Pakai:
//! ```bash
//! clip hits suggest --spec clips/nyolong/clip.json --render out/nyolong.mp4 [--reference 450,565,566,641,643,666,674,691,716,747] [--out hits.json]
//! ```
//! Exit 0 = gerbang lolos (≥8/10); 1 = gerbang gagal (angka tetap
//! dilaporkan, ambang TIDAK diturunkan); 2 = argumen/IO gagal.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// ±2 frame — toleransi gerbang (roadmap §9.2). JANGAN diubah.
pub const TOL_FRAMES: i64 = 2;
/// Minimal 8 dari 10 — ambang gerbang. JANGAN diturunkan.
pub const GATE_MIN_MATCH: usize = 8;
pub const GATE_TOTAL: usize = 10;

// --- Konstanta detektor (terdokumentasi, bukan tuning buta) ---
/// Jendela analisis 1024 sampel @48 kHz ≈ 21,3 ms (default aubio).
const WIN: usize = 1024;
/// Hop 512 sampel ≈ 10,7 ms → resolusi ~0,64 frame @60 fps (di dalam ±2f).
const HOP: usize = 512;
/// Ambang adaptif = median + 6·MAD (robust terhadap level BGM).
const MAD_K: f64 = 6.0;
/// Jarak minimal antar-puncak 9 hop ≈ 96 ms (satu transien = satu kandidat;
/// Faaah terdekat berjarak 25 frame ≈ 417 ms — aman).
const MIN_PEAK_HOPS: usize = 9;

/// Satu kandidat onset terdeteksi.
#[derive(Debug, Clone, PartialEq)]
pub struct OnsetCandidate {
    /// Frame klip (dibulatkan dari waktu × fps).
    pub frame: i64,
    /// Detik dalam render.
    pub time_s: f64,
    /// Kekuatan onset (fungsi onset ternormalisasi, 2 desimal di output).
    pub strength: f64,
}

/// Hasil pencocokan satu frame referensi.
#[derive(Debug, Clone, PartialEq)]
pub struct RefMatch {
    pub reference: i64,
    /// Frame terdeteksi terdekat (None bila tidak ada dalam ±2 frame).
    pub detected: Option<i64>,
    /// Selisih terdeteksi − referensi, dalam frame.
    pub delta_frames: Option<i64>,
}

/// Median (salinan diurutkan; n genap = rata-rata dua tengah).
fn median(mut xs: Vec<f64>) -> f64 {
    if xs.is_empty() {
        return 0.0;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    }
}

/// Deteksi onset dari sampel PCM mono (f32, `sample_rate` Hz).
/// Mengembalikan kandidat terurut waktu (satu per dampak).
pub fn detect_onsets(samples: &[f32], sample_rate: u32, fps: u32) -> Vec<OnsetCandidate> {
    if samples.len() < WIN || sample_rate == 0 || fps == 0 {
        return vec![];
    }
    let sr = sample_rate as f64;
    // --- Fungsi onset per jendela: energi mentah + energi selisih ---
    let n_win = samples.len().div_ceil(HOP);
    let mut e_raw = Vec::with_capacity(n_win);
    let mut e_d = Vec::with_capacity(n_win);
    for k in 0..n_win {
        let start = k * HOP;
        let end = (start + WIN).min(samples.len());
        let mut acc_r = 0.0f64;
        let mut acc_d = 0.0f64;
        let mut n = 0usize;
        for i in start..end {
            let x = samples[i] as f64;
            acc_r += x * x;
            let prev = if i > 0 { samples[i - 1] as f64 } else { 0.0 };
            let d = x - prev;
            acc_d += d * d;
            n += 1;
        }
        let nf = n.max(1) as f64;
        e_raw.push(acc_r / nf);
        e_d.push(acc_d / nf);
    }
    // Normalisasi median (guard: sinyal sunyi → median 0 → pakai 1.0).
    let m_raw = median(e_raw.clone());
    let m_d = median(e_d.clone());
    let m_raw = if m_raw > 0.0 { m_raw } else { 1.0 };
    let m_d = if m_d > 0.0 { m_d } else { 1.0 };
    let onset: Vec<f64> = e_raw
        .iter()
        .zip(e_d.iter())
        .map(|(r, d)| r / m_raw + d / m_d)
        .collect();
    // --- Ambang adaptif + peak-picking ---
    let med = median(onset.clone());
    let mad = median(onset.iter().map(|o| (o - med).abs()).collect());
    let theta = med + MAD_K * mad;
    let mut peaks: Vec<(usize, f64)> = vec![];
    for k in 1..onset.len().saturating_sub(1) {
        if onset[k] > theta && onset[k] >= onset[k - 1] && onset[k] >= onset[k + 1] {
            if let Some((last_k, _)) = peaks.last()
                && k - *last_k < MIN_PEAK_HOPS
            {
                continue;
            }
            peaks.push((k, onset[k]));
        }
    }
    // --- Jendela → frame klip; gabung puncak dalam ±2 frame (terkuat menang) ---
    let fps_f = fps as f64;
    let mut out: Vec<OnsetCandidate> = vec![];
    for (k, strength) in peaks {
        let center_s = (k * HOP + WIN / 2) as f64 / sr;
        let frame = (center_s * fps_f).round() as i64;
        if let Some(last) = out.last_mut()
            && (frame - last.frame).abs() <= TOL_FRAMES
        {
            if strength > last.strength {
                *last = OnsetCandidate {
                    frame,
                    time_s: center_s,
                    strength,
                };
            }
            continue;
        }
        out.push(OnsetCandidate {
            frame,
            time_s: center_s,
            strength,
        });
    }
    out
}

/// Cocokkan frame referensi dengan kandidat terdeteksi (±2 frame).
/// Tiap referensi mengambil kandidat terdekat (selisih terkecil; seri →
/// yang lebih awal). Kandidat boleh dipakai lebih dari satu referensi
/// (dua impact 1 frame berjarak — mis. scratch 565 + sub-bass 566 —
/// memang satu transien yang sama di telinga).
pub fn match_references(detected: &[OnsetCandidate], references: &[i64]) -> Vec<RefMatch> {
    references
        .iter()
        .map(|&r| {
            let best = detected
                .iter()
                .filter(|c| (c.frame - r).abs() <= TOL_FRAMES)
                .min_by_key(|c| ((c.frame - r).abs(), c.frame));
            match best {
                Some(c) => RefMatch {
                    reference: r,
                    detected: Some(c.frame),
                    delta_frames: Some(c.frame - r),
                },
                None => RefMatch {
                    reference: r,
                    detected: None,
                    delta_frames: None,
                },
            }
        })
        .collect()
}

/// Hitung gerbang: berapa referensi yang cocok.
pub fn gate_count(matches: &[RefMatch]) -> usize {
    matches.iter().filter(|m| m.detected.is_some()).count()
}

/// Decode audio render ke PCM mono f32 48 kHz via ffmpeg (stdout).
/// Mengembalikan sampel; error bila ffmpeg gagal / tidak ada audio.
fn decode_audio_mono(render: &Path) -> Result<Vec<f32>, String> {
    let out = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-i",
            &render.to_string_lossy(),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "-",
        ])
        .output()
        .map_err(|e| format!("gagal menjalankan ffmpeg: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg decode gagal untuk {}: {}",
            render.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    if out.stdout.is_empty() {
        return Err(format!(
            "render {} tidak punya stream audio",
            render.display()
        ));
    }
    let mut samples = Vec::with_capacity(out.stdout.len() / 4);
    // Output f32le selalu kelipatan 4 byte; sisa (bila ada) diabaikan
    // seperti chunks_exact, tapi tanpa lint clippy.
    let (chunks, _rest) = out.stdout.as_chunks::<4>();
    for chunk in chunks {
        samples.push(f32::from_le_bytes(*chunk));
    }
    Ok(samples)
}

/// Pembanding aubio (opsional): bila binary `aubio` ada, jalankan
/// `aubio onset` atas render dan kembalikan jumlah onset-nya.
/// None = aubio tidak tersedia / gagal — BUKAN error.
fn aubio_onset_count(render: &Path) -> Option<usize> {
    let out = Command::new("aubio")
        .args(["onset", "-i", &render.to_string_lossy()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(
        text.lines()
            .filter(|l| l.trim().parse::<f64>().is_ok())
            .count(),
    )
}

#[derive(Debug)]
struct HitsArgs {
    spec: PathBuf,
    render: PathBuf,
    reference: Option<Vec<i64>>,
    out: Option<PathBuf>,
}

fn parse_hits_args(args: &[String]) -> Result<HitsArgs, String> {
    let mut spec: Option<String> = None;
    let mut render: Option<String> = None;
    let mut reference: Option<Vec<i64>> = None;
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            "--render" => {
                i += 1;
                render = Some(args.get(i).cloned().ok_or("--render butuh nilai")?);
            }
            "--reference" => {
                i += 1;
                let raw = args.get(i).cloned().ok_or("--reference butuh nilai")?;
                let mut refs = vec![];
                for part in raw.split(',') {
                    let p = part.trim();
                    if p.is_empty() {
                        continue;
                    }
                    refs.push(
                        p.parse::<i64>()
                            .map_err(|_| format!("--reference: '{p}' bukan nomor frame"))?,
                    );
                }
                if refs.is_empty() {
                    return Err("--reference: daftar kosong".to_string());
                }
                reference = Some(refs);
            }
            "--out" => {
                i += 1;
                out = Some(args.get(i).cloned().ok_or("--out butuh nilai")?);
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    let spec = spec.ok_or("--spec wajib diisi (path ke clip.json)")?;
    let render = render.ok_or("--render wajib diisi (path ke render .mp4)")?;
    Ok(HitsArgs {
        spec: PathBuf::from(spec),
        render: PathBuf::from(render),
        reference,
        out: out.map(PathBuf::from),
    })
}

fn hits_usage() -> &'static str {
    "Pakai: clip hits suggest --spec <clip.json> --render <render.mp4> [--reference f1,f2,...] [--out <hits.json>]\n\n  Onset detector (Rust, tanpa dependensi baru) atas audio render →\n  kandidat hit. Referensi default = 10 frame SFX pertama di clip.json\n  (urut file). Gerbang: minimal 8 dari 10 referensi muncul dalam ±2\n  frame. --out default: <dir-render>/<nama-render>.hits.json.\n  Aubio dipakai sebagai pembanding bila binary-nya tersedia; bila\n  tidak ada, pembanding dilewati (bukan error)."
}

/// `clip hits suggest` — lihat header modul untuk gerbang + makna exit code.
pub fn run_hits_suggest(args: &[String]) -> ExitCode {
    let parsed = match parse_hits_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            print!("{}", hits_usage());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n{}", hits_usage());
            return ExitCode::from(2);
        }
    };
    if !parsed.spec.is_file() {
        eprintln!("error: spec tidak ditemukan: {}", parsed.spec.display());
        return ExitCode::from(2);
    }
    if !parsed.render.is_file() {
        eprintln!("error: render tidak ditemukan: {}", parsed.render.display());
        return ExitCode::from(2);
    }
    let clip_spec = match clipvid_spec::ClipSpec::load(&parsed.spec) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let references: Vec<i64> = match &parsed.reference {
        Some(r) => r.clone(),
        None => {
            let frames: Vec<i64> = clip_spec
                .sfx
                .iter()
                .map(|s| s.frame as i64)
                .take(GATE_TOTAL)
                .collect();
            if frames.len() < GATE_TOTAL {
                eprintln!(
                    "error: spec hanya punya {} SFX (butuh {GATE_TOTAL} referensi default) — pakai --reference f1,f2,... untuk menentukan 10 frame referensi sendiri",
                    frames.len()
                );
                return ExitCode::from(2);
            }
            frames
        }
    };
    if references.len() != GATE_TOTAL {
        eprintln!(
            "error: gerbang 8-dari-10 butuh tepat {GATE_TOTAL} referensi, dapat {} — pakai --reference dengan {GATE_TOTAL} frame",
            references.len()
        );
        return ExitCode::from(2);
    }
    let samples = match decode_audio_mono(&parsed.render) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let detected = detect_onsets(&samples, 48000, clip_spec.fps);
    let matches = match_references(&detected, &references);
    let n_match = gate_count(&matches);
    let pass = n_match >= GATE_MIN_MATCH;

    // --- Pembanding aubio (opsional, tidak memengaruhi verdict) ---
    let aubio_note = match aubio_onset_count(&parsed.render) {
        Some(n) => format!("aubio onset (pembanding): {n} onset terdeteksi"),
        None => "aubio: tidak tersedia di mesin ini — pembanding dilewati (opsional, roadmap §9.2)"
            .to_string(),
    };

    // --- Output JSON ---
    let out_path = parsed.out.clone().unwrap_or_else(|| {
        let stem = parsed
            .render
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "render".to_string());
        parsed
            .render
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{stem}.hits.json"))
    });
    let report = serde_json::json!({
        "clip": clip_spec.clip,
        "spec": parsed.spec.to_string_lossy(),
        "render": parsed.render.to_string_lossy(),
        "fps": clip_spec.fps,
        "tol_frames": TOL_FRAMES,
        "gate": {"required": GATE_MIN_MATCH, "of": GATE_TOTAL, "matched": n_match, "pass": pass},
        "reference_frames": references,
        "detected": detected.iter().map(|c| serde_json::json!({
            "frame": c.frame, "time_s": (c.time_s * 1000.0).round() / 1000.0,
            "strength": (c.strength * 100.0).round() / 100.0,
        })).collect::<Vec<_>>(),
        "matches": matches.iter().map(|m| serde_json::json!({
            "reference": m.reference, "detected": m.detected,
            "delta_frames": m.delta_frames,
        })).collect::<Vec<_>>(),
    });
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        eprintln!("error: gagal membuat {}: {e}", parent.display());
        return ExitCode::from(2);
    }
    if let Err(e) = std::fs::write(&out_path, serde_json::to_string_pretty(&report).unwrap()) {
        eprintln!("error: gagal menulis {}: {e}", out_path.display());
        return ExitCode::from(2);
    }

    // --- Ringkasan stdout ---
    println!(
        "\n[clip hits] {n_match}/{GATE_TOTAL} impact referensi dalam ±{TOL_FRAMES} frame — {}",
        if pass {
            "GATE LOLOS"
        } else {
            "GATE GAGAL (ambang tetap 8/10 — tidak diturunkan)"
        }
    );
    println!("[clip hits] kandidat terdeteksi: {} onset", detected.len());
    for m in &matches {
        match (m.detected, m.delta_frames) {
            (Some(d), Some(delta)) => println!("  [OK] ref f{} → f{d} (Δ{delta:+}f)", m.reference),
            _ => println!(
                "  [--] ref f{} → tidak ada onset dalam ±{TOL_FRAMES}f",
                m.reference
            ),
        }
    }
    println!("[clip hits] {aubio_note}");
    println!("[clip hits] Laporan: {}", out_path.display());
    println!(
        "[clip hits] Catatan: ini KANDIDAT — frame akhir tetap dipilih pengguna setelah melihat contact sheet (roadmap §9.2)."
    );
    if pass {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sinyal sintetis: sunyi + impuls di waktu yang diketahui.
    /// Impuls = 5 ms noise keras — onset harus terdeteksi di frame itu.
    fn synth_impulses(times_s: &[f64], sr: u32) -> Vec<f32> {
        let n = (3.0 * sr as f64) as usize;
        let mut x = vec![0.0f32; n];
        for &t in times_s {
            let c = (t * sr as f64) as usize;
            for k in 0..(0.005 * sr as f64) as usize {
                // Derau deterministik (bukan acak) — hasil test stabil.
                let v = (((c + k) * 2654435761) % 1000) as f32 / 1000.0 * 2.0 - 1.0;
                if c + k < n {
                    x[c + k] = v;
                }
            }
        }
        x
    }

    #[test]
    fn detector_finds_known_impulses_within_two_frames() {
        // Impuls di 0.5s (f30), 1.0s (f60), 2.0s (f120) @60fps.
        let x = synth_impulses(&[0.5, 1.0, 2.0], 48000);
        let det = detect_onsets(&x, 48000, 60);
        for want in [30i64, 60, 120] {
            assert!(
                det.iter().any(|c| (c.frame - want).abs() <= TOL_FRAMES),
                "impuls f{want} harus terdeteksi (±{TOL_FRAMES}f); terdeteksi: {:?}",
                det.iter().map(|c| c.frame).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn detector_silence_yields_nothing() {
        let x = vec![0.0f32; 48000];
        assert!(detect_onsets(&x, 48000, 60).is_empty());
    }

    #[test]
    fn matching_tolerance_is_exactly_two_frames() {
        let det = vec![
            OnsetCandidate {
                frame: 100,
                time_s: 1.0,
                strength: 9.0,
            },
            OnsetCandidate {
                frame: 200,
                time_s: 2.0,
                strength: 9.0,
            },
        ];
        // ref 102 → det 100 (Δ-2) cocok; ref 103 → tidak ada (Δ-3).
        let m = match_references(&det, &[102, 103, 198]);
        assert_eq!(m[0].detected, Some(100));
        assert_eq!(m[0].delta_frames, Some(-2));
        assert_eq!(m[1].detected, None);
        // ref 198 → det 200 (Δ+2) cocok.
        assert_eq!(m[2].detected, Some(200));
        assert_eq!(m[2].delta_frames, Some(2));
        assert_eq!(gate_count(&m), 2);
    }

    #[test]
    fn gate_needs_eight_of_ten() {
        let det: Vec<OnsetCandidate> = (0..8)
            .map(|i| OnsetCandidate {
                frame: 100 + i * 50,
                time_s: 0.0,
                strength: 9.0,
            })
            .collect();
        let refs: Vec<i64> = (0..10).map(|i| 100 + i * 50).collect();
        let m = match_references(&det, &refs);
        assert_eq!(gate_count(&m), 8);
        assert!(gate_count(&m) >= GATE_MIN_MATCH);
        // 7 cocok → gagal.
        let det7 = det[..7].to_vec();
        assert_eq!(gate_count(&match_references(&det7, &refs)), 7);
    }

    #[test]
    fn hits_args_require_spec_and_render() {
        let err = parse_hits_args(&[]).unwrap_err();
        assert!(
            err.contains("--spec"),
            "tanpa --spec harus error jelas: {err}"
        );
        let err = parse_hits_args(&["--spec".into(), "x.json".into()]).unwrap_err();
        assert!(
            err.contains("--render"),
            "tanpa --render harus error jelas: {err}"
        );
    }

    #[test]
    fn hits_args_parse_reference_list() {
        let a = parse_hits_args(&[
            "--spec".into(),
            "x.json".into(),
            "--render".into(),
            "r.mp4".into(),
            "--reference".into(),
            "450, 565,566".into(),
        ])
        .unwrap();
        assert_eq!(a.reference, Some(vec![450, 565, 566]));
    }
}

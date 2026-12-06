//! Fase 5b — pemanggilan ffmpeg (subprocess, SAMA seperti common.py).
//!
//! ffmpeg CLI tetap subprocess — keputusan sadar rencana §2.3 ("just run
//! the ffmpeg binary"). Yang diubah di 5b hanya STRUKTUR pemanggilan:
//! ekstraksi frame yang tadinya 1 invokasi per gerbang (bahkan per
//! boundary G6b) digabung jadi SATU invokasi per video per run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Jalankan perintah, kembalikan stdout+stderr sebagai String (lossy).
/// `check` di Python = subprocess.run(..., check=True) — gagal spawn /
/// exit non-nol jadi Err. Untuk ebur128/loudnorm/blackdetect, Python
/// TIDAK memakai check=True (parse stderr apa adanya) — pemanggil yang
/// menentukan.
pub fn run_capture(cmd: &[&str]) -> Result<(String, String, bool), String> {
    let out = Command::new(cmd[0])
        .args(&cmd[1..])
        .output()
        .map_err(|e| format!("gagal menjalankan {}: {e}", cmd.join(" ")))?;
    Ok((
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    ))
}

/// Decode audio jadi mono float32 @48 kHz — INVOKASI SAMA PERSIS seperti
/// `common.decode_audio`: `ffmpeg -v error -i <path> -ac 1 -ar 48000
/// -f f32le -`. Dipakai gerbang audio tahap 5b berikut (G1/G2/G4/G5);
/// di stage 1 baru infrastruktur + uji bentuknya.
pub fn decode_audio(path: &str) -> Result<Vec<f32>, String> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i", path, "-ac", "1", "-ar", "48000", "-f", "f32le", "-"])
        .output()
        .map_err(|e| format!("gagal menjalankan ffmpeg decode_audio: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg decode_audio gagal untuk {path}: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let bytes = out.stdout;
    if bytes.len() % 4 != 0 {
        return Err(format!(
            "decode_audio {path}: panjang byte {} bukan kelipatan 4",
            bytes.len()
        ));
    }
    let mut v = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.as_chunks::<4>().0 {
        v.push(f32::from_le_bytes(*chunk));
    }
    Ok(v)
}

/// Decode audio jadi stereo interleaved float32 @48 kHz — dipakai
/// pengukuran loudness native (`gates::loudness`): crate `ebur128`
/// butuh semua channel (bobot BS.1770 per channel); downmix mono
/// `decode_audio` di atas TIDAK valid untuk LUFS. Invokasi sama
/// persis polanya, hanya `-ac 2`. Render ClipVid selalu 48 kHz
/// (EncoderOptions sample_rate 48000) jadi resample praktis no-op;
/// bila sumber 44,1 kHz, swresample ffmpeg yang mengonversi (bukan
/// resampling buatan — lihat roadmap §8.4, rubato tidak diperlukan).
pub fn decode_audio_stereo(path: &str) -> Result<Vec<f32>, String> {
    let out = Command::new("ffmpeg")
        .args([
            "-v", "error", "-i", path, "-ac", "2", "-ar", "48000", "-f", "f32le", "-",
        ])
        .output()
        .map_err(|e| format!("gagal menjalankan ffmpeg decode_audio_stereo: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg decode_audio_stereo gagal untuk {path}: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let bytes = out.stdout;
    if bytes.len() % 4 != 0 {
        return Err(format!(
            "decode_audio_stereo {path}: panjang byte {} bukan kelipatan 4",
            bytes.len()
        ));
    }
    let mut v = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.as_chunks::<4>().0 {
        v.push(f32::from_le_bytes(*chunk));
    }
    Ok(v)
}

/// Ekstrak frame-frame `idxs` (sorted, unik) dari `video` dalam SATU
/// invocation ffmpeg `select` — mirror `common.extract_frames`.
///
/// PENTING (pelajaran Fase 2): ffmpeg `select` + `-vsync 0` menulis PNG
/// berurutan (0001, 0002, ...) SESUAI URUTAN idxs — bukan nomor frame-nya.
/// Path dipetakan dari POSISI (1-based), bukan dari nomor frame.
/// Mengembalikan map frame -> path PNG. Menghitung 1 invokasi ffmpeg.
pub fn extract_frames(
    video: &str,
    idxs: &[i64],
    prefix: &str,
    outdir: &Path,
) -> Result<BTreeMap<i64, PathBuf>, String> {
    std::fs::create_dir_all(outdir)
        .map_err(|e| format!("gagal membuat {}: {e}", outdir.display()))?;
    let mut sorted: Vec<i64> = idxs.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut outs = BTreeMap::new();
    for (i, f) in sorted.iter().enumerate() {
        outs.insert(
            *f,
            outdir.join(format!("{prefix}_{:04}.png", i + 1)),
        );
    }
    if sorted.is_empty() {
        return Ok(outs);
    }
    let sel = sorted
        .iter()
        .map(|i| format!("eq(n\\,{i})"))
        .collect::<Vec<_>>()
        .join("+");
    let pattern = outdir.join(format!("{prefix}_%04d.png"));
    let out = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-i",
            video,
            "-vf",
            &format!("select='{sel}'"),
            "-vsync",
            "0",
            &pattern.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("gagal menjalankan ffmpeg extract_frames: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg extract_frames gagal untuk {video}: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    // Verifikasi semua PNG yang diharapkan benar-benar ada (bila frame
    // di luar durasi, ffmpeg diam-diam menulis lebih sedikit).
    for (f, p) in &outs {
        if !p.is_file() {
            return Err(format!(
                "extract_frames: frame {f} tidak menghasilkan {p:?} (di luar durasi?)"
            ));
        }
    }
    Ok(outs)
}

/// CUT COUNT via blackdetect default — mirror `common.blackdetect`:
/// `ffmpeg -nostdin -an -i <path> -vf blackdetect=d=0.1 -f null -`,
/// parse baris yang mengandung `black_start` (token `k:v` dipisah spasi).
pub fn blackdetect(path: &str) -> Result<Vec<(f64, f64, f64)>, String> {
    let (_so, se, _ok) = run_capture(&[
        "ffmpeg",
        "-nostdin",
        "-an",
        "-i",
        path,
        "-vf",
        "blackdetect=d=0.1",
        "-f",
        "null",
        "-",
    ])?;
    let out = se;
    let mut segs = vec![];
    for line in out.lines() {
        if !line.contains("black_start") {
            continue;
        }
        let tail = &line[line.find("black_start").unwrap()..];
        let mut parts: BTreeMap<&str, &str> = BTreeMap::new();
        for kv in tail.split_whitespace() {
            if let Some((k, v)) = kv.split_once(':') {
                parts.insert(k, v);
            }
        }
        if let (Some(s), Some(e), Some(d)) = (
            parts.get("black_start"),
            parts.get("black_end"),
            parts.get("black_duration"),
        ) {
            if let (Ok(s), Ok(e), Ok(d)) = (
                s.parse::<f64>(),
                e.parse::<f64>(),
                d.parse::<f64>(),
            ) {
                segs.push((s, e, d));
            }
        }
    }
    Ok(segs)
}

/// Ringkasan ebur128 — mirror `common.ebur128` (termasuk keanehannya):
/// baris `"Integrated loudness:"` diabaikan (no-op di Python); yang
/// dibaca hanya baris yang diawali `I:`, `True Peak:`/`Peak:`, `LRA:`.
/// ffmpeg 8.1.2 TIDAK mencetak true peak di ringkasan ebur128 — field
/// itu memang (hampir selalu) absen; TP penentu diambil dari loudnorm.
pub fn ebur128(path: &str) -> Option<serde_json::Value> {
    let (_so, se, _ok) = run_capture(&[
        "ffmpeg",
        "-nostdin",
        "-i",
        path,
        "-af",
        "ebur128=framelog=verbose",
        "-f",
        "null",
        "-",
    ])
    .ok()?;
    let out = format!("{se}{_so}");
    let mut vals = serde_json::Map::new();
    for line in out.lines() {
        let line = line.trim();
        if line.starts_with("I:") {
            if let Some(tok) = line.split_whitespace().nth(1) {
                if let Ok(v) = tok.parse::<f64>() {
                    vals.insert("integrated".to_string(), serde_json::json!(v));
                }
            }
        } else if line.starts_with("True Peak:") || line.starts_with("Peak:") {
            if let Some(tok) = line.split_whitespace().nth(1) {
                if let Ok(v) = tok.parse::<f64>() {
                    vals.insert("true_peak".to_string(), serde_json::json!(v));
                }
            }
        } else if line.starts_with("LRA:") {
            if let Some(tok) = line.split_whitespace().nth(1) {
                if let Ok(v) = tok.parse::<f64>() {
                    vals.insert("lra".to_string(), serde_json::json!(v));
                }
            }
        }
    }
    if vals.is_empty() {
        None
    } else {
        Some(serde_json::Value::Object(vals))
    }
}

/// Single-pass loudnorm — mirror `common.loudnorm_measure`: ambil JSON
/// dari `{` pertama sampai `}` terakhir di stderr+stdout digabung.
pub fn loudnorm_measure(
    path: &str,
    target_i: f64,
    target_tp: f64,
    target_lra: f64,
) -> Option<serde_json::Value> {
    let (_so, se, _ok) = run_capture(&[
        "ffmpeg",
        "-nostdin",
        "-i",
        path,
        "-af",
        &format!(
            "loudnorm=I={target_i}:TP={target_tp}:LRA={target_lra}:print_format=json"
        ),
        "-f",
        "null",
        "-",
    ])
    .ok()?;
    let out = format!("{_so}{se}");
    let start = out.find('{')?;
    let end = out.rfind('}')?;
    if end < start {
        return None;
    }
    let d: serde_json::Value = serde_json::from_str(&out[start..=end]).ok()?;
    // Nilai loudnorm JSON ffmpeg adalah STRING ("-14.36"), bukan angka
    // — Python float(d["input_i"]) menerimanya; as_f64() tidak.
    let get = |k: &str| -> Option<f64> {
        match d.get(k) {
            Some(serde_json::Value::Number(n)) => n.as_f64(),
            Some(serde_json::Value::String(s)) => s.parse::<f64>().ok(),
            _ => None,
        }
    };
    let target_offset = match d.get("target_offset") {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    };
    Some(serde_json::json!({
        "input_i": get("input_i")?,
        "input_tp": get("input_tp")?,
        "input_lra": get("input_lra")?,
        "target_offset": target_offset,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blackdetect_parse_matches_python_rule() {
        // Baris stderr ffmpeg yang sebenarnya (format blackdetect).
        // Python: dict(kv.split(":") for kv in line[idx:].split()).
        // Catatan: token "[Parsed_blackdetect_0" ada SEBELUM black_start
        // dan terbuang karena parsing mulai dari index black_start.
        let line = "[Parsed_blackdetect_0 @ 0x55] black_start:0 black_end:0.1 black_duration:0.1";
        let tail = &line[line.find("black_start").unwrap()..];
        let mut parts: BTreeMap<&str, &str> = BTreeMap::new();
        for kv in tail.split_whitespace() {
            if let Some((k, v)) = kv.split_once(':') {
                parts.insert(k, v);
            }
        }
        assert_eq!(parts.get("black_start"), Some(&"0"));
        assert_eq!(parts.get("black_duration"), Some(&"0.1"));
    }

    #[test]
    fn ebur128_parse_ignores_integrated_loudness_header() {
        // Ringkasan ebur128 ffmpeg 8.1.2 (format persis):
        // "Integrated loudness:" lalu "    I:         -14.3 LUFS".
        // Baris header TIDAK boleh dibaca sebagai nilai (Python no-op).
        let sample = "  Integrated loudness:\n    I:         -14.3 LUFS\n    Threshold:   -34.1 LUFS\n\n  Loudness range:\n    LRA:         9.4 LU\n";
        let mut integrated = None;
        let mut lra = None;
        for line in sample.lines() {
            let line = line.trim();
            if line.starts_with("I:") {
                integrated = line.split_whitespace().nth(1).and_then(|t| t.parse::<f64>().ok());
            } else if line.starts_with("LRA:") {
                lra = line.split_whitespace().nth(1).and_then(|t| t.parse::<f64>().ok());
            }
        }
        assert_eq!(integrated, Some(-14.3));
        assert_eq!(lra, Some(9.4));
    }

    #[test]
    fn loudnorm_json_extraction_uses_first_brace_last_brace() {
        let out = "[Parsed_loudnorm_0 @ 0x1] {\n\t\"input_i\" : \"-14.36\",\n\t\"input_tp\" : \"-4.37\",\n\t\"input_lra\" : \"8.60\",\n\t\"target_offset\" : \"-0.55\"\n}\n[null @ 0x2] done";
        let start = out.find('{').unwrap();
        let end = out.rfind('}').unwrap();
        let d: serde_json::Value = serde_json::from_str(&out[start..=end]).unwrap();
        assert_eq!(d["input_i"].as_str(), Some("-14.36"));
        assert_eq!(d["target_offset"].as_str(), Some("-0.55"));
    }

    #[test]
    fn decode_audio_shape_on_real_fixture() {
        // Fixture kecil yang ada di disk: sfx ka-ching (wav).
        // Panjang + nilai awal diukur dari Python decode_audio yang sama
        // persis (ffmpeg invocation identik): 81.602 sampel, first3
        // [-0.05679642, -0.10323483, -0.05109951]. Bila Rust mengembalikan
        // panjang/nilai yang sama, konversi byte->f32 sudah benar.
        let p = "/home/hatch/workspace/motion-klip/alhamdulillah-nyolong-g2/hf/sfx_kaching.wav";
        if !std::path::Path::new(p).is_file() {
            return; // fixture tidak ada di VM ini — lewati, bukan gagal
        }
        let v = decode_audio(p).expect("decode_audio harus jalan");
        assert_eq!(v.len(), 81602, "jumlah sampel harus sama dengan Python");
        assert!((v[0] - (-0.05679642)).abs() < 1e-6);
        assert!((v[1] - (-0.10323483)).abs() < 1e-6);
        assert!((v[2] - (-0.05109951)).abs() < 1e-6);
        assert!(v.iter().all(|x| x.is_finite()));
    }
}

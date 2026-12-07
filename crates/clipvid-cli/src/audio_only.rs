//! Audio-only render (roadmap §9.4, Minggu 5-C).
//!
//! ```text
//! clip render --audio-only --reuse-video out/klip.mp4 \
//!   --spec clip.json -o out/klip-baru.mp4 \
//!   --run-report work/runs/render-<id>/report.json
//! ```
//!
//! Alur: (1) verifikasi bahwa video di `--reuse-video` MASIH video yang
//! sama dengan render penuh sebelumnya — hash stream video file itu harus
//! sama dengan `video_hash` di run report render penuh, DAN hash
//! video-relevan spec saat ini harus sama dengan `video_spec_hash` di
//! report itu; (2) render HANYA mix audio baru (`clip --spec … audio
//! render`, tanpa frame video — tidak kena preflight RAM render);
//! (3) mux video lama (stream copy, byte-identik) + audio baru (AAC
//! 192k 48 kHz, sama dengan encoder render penuh) jadi output.
//!
//! Penolakan (gagal-aman, tanpa menulis output):
//! - VFX berubah (hash `video_vfx_hash` berbeda) → ditolak dengan pesan
//!   yang menyebut VFX + perintah render penuh. VFX hidup di frame
//!   video, jadi iterasi audio TIDAK BOLEH mengubahnya.
//! - Konten video lain berubah (grade, geometri, segmen, dsb. — hash
//!   `video_spec_hash` berbeda tapi VFX sama) → ditolak juga.
//! - File `--reuse-video` bukan video render penuh itu (`video_hash`
//!   berbeda) → ditolak.
//! - Tidak ada acuan hash (`--run-report` maupun `--expected-video-hash`
//!   tidak diberikan) → ditolak: tanpa acuan, engine tidak bisa
//!   membuktikan video tidak berubah.
//!
//! Hash video-relevan spec (`video_spec_hash` / `video_vfx_hash`,
//! lihat `run_report`): spec JSON kanonis TANPA field audio-only —
//! `bgm`, `sfx`, `hits[].sfx`, `master_gain_db` dihapus; `hits`
//! dipertahankan sebagai `{frame, vfx}` saja (frame ikut VFX —
//! puncak efek di frame itu — jadi perubahan frame hit = perubahan
//! video). Kunci JSON diurutkan (serde_json `Value` = BTreeMap) supaya
//! hash deterministik terhadap urutan field di file.
//!
//! `video_hash` sendiri (hash stream video output, ffmpeg muxer md5)
//! sudah ada di run report P-4 (`run_report.rs`) — dipakai ulang di
//! sini tanpa perubahan arti.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde_json::{Map, Value};

/// Nama flag CLI audio-only (dipakai bin `clip` untuk dispatch).
pub const AUDIO_ONLY_FLAG: &str = "--audio-only";

const USAGE: &str = "Pakai: clip render --audio-only --reuse-video <video-lama.mp4> --spec <clip.json> -o <out.mp4> --run-report <work/runs/render-*/report.json>\n\n  Render ulang HANYA audio (BGM/SFX/master gain boleh berubah) dan pakai ulang\n  stream video dari render penuh sebelumnya (byte-identik, tanpa re-encode).\n  --run-report wajib (atau --expected-video-hash + --expected-video-spec-hash):\n  report render penuh itu menyimpan video_hash + video_spec_hash pembanding.\n  Bila VFX / konten video berubah, audio-only DITOLAK — jalankan `clip render` penuh.";

/// Jalankan perintah, kembalikan stdout yang sudah di-trim, atau None bila
/// gagal di-spawn / exit code bukan 0 / stdout kosong.
fn cmd_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// sha256 string lewat `sha256sum` (stdin) — pola yang sama dengan
/// `sha256_of` di run_report (Rust std tidak punya sha256).
fn sha256_str(text: &str) -> Option<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    child.stdin.as_mut()?.write_all(text.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.split_whitespace().next().map(|h| h.to_string())
}

/// Hash SATU stream output lewat muxer md5 ffmpeg (tanpa re-encode).
/// Sama persis dengan `stream_hash` di run_report (didupikasi supaya
/// modul ini mandiri + bisa diuji tanpa report).
pub fn stream_hash(path: &Path, stream: &str) -> Option<String> {
    let out = cmd_stdout(
        "ffmpeg",
        &[
            "-nostdin",
            "-v",
            "error",
            "-i",
            &path.to_string_lossy(),
            "-map",
            stream,
            "-c",
            "copy",
            "-f",
            "md5",
            "-",
        ],
    )?;
    out.strip_prefix("MD5=")
        .map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
}

/// Spec JSON kanonis yang HANYA memengaruhi VIDEO (dipakai
/// `video_spec_hash`): salinan spec tanpa field audio-only.
/// `hits` dipertahankan sebagai `{frame, vfx}` — frame ikut VFX.
pub fn canonical_video_spec_json(spec_json: &Value) -> String {
    let mut v = spec_json.clone();
    if let Some(obj) = v.as_object_mut() {
        obj.remove("bgm");
        obj.remove("sfx");
        obj.remove("master_gain_db");
        if let Some(Value::Array(hits)) = obj.get_mut("hits") {
            for h in hits.iter_mut() {
                if let Some(hobj) = h.as_object_mut() {
                    hobj.remove("sfx");
                }
            }
        }
    }
    serde_json::to_string(&v).unwrap_or_default()
}

/// Spec JSON kanonis yang HANYA memengaruhi VFX (dipakai
/// `video_vfx_hash`): `{vfx, hits: [{frame, vfx}]}` saja. Perubahan
/// di sini = alasan penolakan menyebut VFX secara eksplisit.
pub fn canonical_video_vfx_json(spec_json: &Value) -> String {
    let mut out = Map::new();
    if let Some(vfx) = spec_json.get("vfx") {
        out.insert("vfx".into(), vfx.clone());
    }
    if let Some(Value::Array(hits)) = spec_json.get("hits") {
        let hv: Vec<Value> = hits
            .iter()
            .map(|h| {
                let mut m = Map::new();
                if let Some(f) = h.get("frame") {
                    m.insert("frame".into(), f.clone());
                }
                if let Some(v) = h.get("vfx") {
                    m.insert("vfx".into(), v.clone());
                }
                Value::Object(m)
            })
            .collect();
        out.insert("hits".into(), Value::Array(hv));
    }
    serde_json::to_string(&Value::Object(out)).unwrap_or_default()
}

/// Hash sha256 `canonical_video_spec_json(spec)` — bandingkan dengan
/// `video_spec_hash` di run report render penuh.
pub fn video_spec_hash(spec_json: &Value) -> Option<String> {
    sha256_str(&canonical_video_spec_json(spec_json))
}

/// Hash sha256 `canonical_video_vfx_json(spec)` — bandingkan dengan
/// `video_vfx_hash` di run report render penuh.
pub fn video_vfx_hash(spec_json: &Value) -> Option<String> {
    sha256_str(&canonical_video_vfx_json(spec_json))
}

/// Acuan pembanding audio-only: hash-hash yang diharapkan, dari run
/// report render penuh (`--run-report`) atau flag eksplisit.
#[derive(Debug, Clone, Default)]
pub struct AudioOnlyExpectations {
    /// `video_hash` report render penuh (hash stream video output).
    pub video_hash: Option<String>,
    /// `video_spec_hash` report render penuh.
    pub video_spec_hash: Option<String>,
    /// `video_vfx_hash` report render penuh.
    pub video_vfx_hash: Option<String>,
}

/// Baca hash-hash pembanding dari `report.json` run render penuh.
pub fn expectations_from_report(path: &Path) -> Result<AudioOnlyExpectations, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("baca run report {}: {e}", path.display()))?;
    let report: Value = serde_json::from_str(&text)
        .map_err(|e| format!("parse run report {}: {e}", path.display()))?;
    let str_field = |name: &str| {
        report
            .get(name)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    };
    Ok(AudioOnlyExpectations {
        video_hash: str_field("video_hash"),
        video_spec_hash: str_field("video_spec_hash"),
        video_vfx_hash: str_field("video_vfx_hash"),
    })
}

/// Verifikasi audio-only BOLEH jalan. Mengembalikan Err dengan pesan
/// yang menyebut alasan penolakan + perintah render penuh bila ada
/// perubahan video/VFX. `spec_json` = isi clip.json saat ini (sudah
/// di-parse); `reuse_video` = file video yang mau dipakai ulang.
pub fn verify_audio_only(
    spec_json: &Value,
    reuse_video: &Path,
    expected: &AudioOnlyExpectations,
) -> Result<(), String> {
    if !reuse_video.is_file() {
        return Err(format!(
            "error: --reuse-video tidak ditemukan: {} — audio-only butuh video render penuh sebelumnya",
            reuse_video.display()
        ));
    }
    let Some(expected_video_hash) = &expected.video_hash else {
        return Err(
            "error: tidak ada acuan video_hash — berikan --run-report <work/runs/render-*/report.json> (atau --expected-video-hash <hash>) supaya engine bisa membuktikan video tidak berubah; tanpa acuan, audio-only DITOLAK"
                .to_string(),
        );
    };
    let Some(expected_spec_hash) = &expected.video_spec_hash else {
        return Err(
            "error: run report acuan tidak punya video_spec_hash (render penuh dari binary lama, sebelum Minggu 5-C?) — jalankan render penuh sekali dengan binary ini, lalu ulangi audio-only dengan report barunya"
                .to_string(),
        );
    };
    // 1. VFX berubah? — pesan menyebut VFX secara eksplisit.
    if let (Some(expected_vfx), Some(current_vfx)) =
        (&expected.video_vfx_hash, video_vfx_hash(spec_json))
        && expected_vfx != &current_vfx
    {
        return Err(format!(
            "error: VFX BERUBAH (video_vfx_hash {expected_vfx} != {current_vfx}) — audio-only render DITOLAK: VFX hidup di frame video, jadi perubahan VFX butuh render penuh. Jalankan: clip render --spec <clip.json> -o <out.mp4>"
        ));
    }
    // 2. Konten video lain berubah (grade/geometri/segmen/dll.)?
    let Some(current_spec_hash) = video_spec_hash(spec_json) else {
        return Err(
            "error: gagal menghitung video_spec_hash spec saat ini (sha256sum tidak ada?) — audio-only DITOLAK"
                .to_string(),
        );
    };
    if expected_spec_hash != &current_spec_hash {
        return Err(format!(
            "error: KONTEN VIDEO BERUBAH (video_spec_hash {expected_spec_hash} != {current_spec_hash}) — audio-only render DITOLAK: selain audio (BGM/SFX/master gain), spec berubah; jalankan render penuh: clip render --spec <clip.json> -o <out.mp4>"
        ));
    }
    // 3. File reuse-video memang video render penuh itu?
    let Some(actual_video_hash) = stream_hash(reuse_video, "0:v:0") else {
        return Err(format!(
            "error: gagal menghitung video_hash {} (ffmpeg tidak ada / bukan video?) — audio-only DITOLAK",
            reuse_video.display()
        ));
    };
    if expected_video_hash != &actual_video_hash {
        return Err(format!(
            "error: VIDEO BERBEDA (video_hash reuse-video {actual_video_hash} != {expected_video_hash} dari render penuh) — audio-only render DITOLAK: --reuse-video harus file output render penuh yang sama; jalankan render penuh: clip render --spec <clip.json> -o <out.mp4>"
        ));
    }
    Ok(())
}

struct AudioOnlyArgs {
    spec: PathBuf,
    media_dir: Option<String>,
    reuse_video: PathBuf,
    output: PathBuf,
    report: Option<PathBuf>,
    expected_video_hash: Option<String>,
    expected_video_spec_hash: Option<String>,
    expected_video_vfx_hash: Option<String>,
}

fn parse_audio_only_args(args: &[String]) -> Result<AudioOnlyArgs, String> {
    let mut spec: Option<String> = None;
    let mut media_dir: Option<String> = None;
    let mut reuse_video: Option<String> = None;
    let mut output: Option<String> = None;
    let mut report: Option<String> = None;
    let mut expected_video_hash: Option<String> = None;
    let mut expected_video_spec_hash: Option<String> = None;
    let mut expected_video_vfx_hash: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--audio-only" => {}
            // Kata subcommand `render` sendiri (bentuk `clip render
            // --audio-only …`) — bukan flag, diabaikan di sini.
            "render" => {}
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            "--media-dir" => {
                i += 1;
                media_dir = Some(args.get(i).cloned().ok_or("--media-dir butuh nilai")?);
            }
            "--reuse-video" => {
                i += 1;
                reuse_video = Some(args.get(i).cloned().ok_or("--reuse-video butuh nilai")?);
            }
            "-o" | "--output" => {
                i += 1;
                output = Some(args.get(i).cloned().ok_or("-o butuh nilai")?);
            }
            "--run-report" => {
                i += 1;
                report = Some(args.get(i).cloned().ok_or("--run-report butuh nilai")?);
            }
            "--expected-video-hash" => {
                i += 1;
                expected_video_hash = Some(
                    args.get(i)
                        .cloned()
                        .ok_or("--expected-video-hash butuh nilai")?,
                );
            }
            "--expected-video-spec-hash" => {
                i += 1;
                expected_video_spec_hash = Some(
                    args.get(i)
                        .cloned()
                        .ok_or("--expected-video-spec-hash butuh nilai")?,
                );
            }
            "--expected-video-vfx-hash" => {
                i += 1;
                expected_video_vfx_hash = Some(
                    args.get(i)
                        .cloned()
                        .ok_or("--expected-video-vfx-hash butuh nilai")?,
                );
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    Ok(AudioOnlyArgs {
        spec: PathBuf::from(spec.ok_or("--spec wajib diisi")?),
        media_dir,
        reuse_video: PathBuf::from(reuse_video.ok_or("--reuse-video wajib diisi")?),
        output: PathBuf::from(output.ok_or("-o/--output wajib diisi")?),
        report: report.map(PathBuf::from),
        expected_video_hash,
        expected_video_spec_hash,
        expected_video_vfx_hash,
    })
}

/// `clip render --audio-only …` — verifikasi → render mix audio →
/// mux video lama + audio baru. Mengembalikan exit code (2 = pemakaian
/// salah / verifikasi gagal, tanpa menulis output).
pub fn run_audio_only(args: &[String]) -> ExitCode {
    let parsed = match parse_audio_only_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = run_audio_only_inner(&parsed) {
        eprintln!("{e}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}

fn run_audio_only_inner(a: &AudioOnlyArgs) -> Result<(), String> {
    // 0. Spec: load + validasi penuh (termasuk validator HitVfx —
    // audio-only tidak boleh lolos dengan spec yang tidak valid).
    let spec_text = std::fs::read_to_string(&a.spec)
        .map_err(|e| format!("baca spec {}: {e}", a.spec.display()))?;
    let spec_json: Value = serde_json::from_str(&spec_text)
        .map_err(|e| format!("parse spec {}: {e}", a.spec.display()))?;
    let spec = clipvid_spec::ClipSpec::load(&a.spec).map_err(|e| format!("error: {e}"))?;
    let media_dir = match &a.media_dir {
        Some(d) => PathBuf::from(d),
        None => clipvid_spec::default_media_dir(&a.spec),
    };
    let validation = spec.validate(&media_dir);
    for w in &validation.warnings {
        eprintln!("warning: {w}");
    }
    if !validation.is_ok() {
        let mut msg = String::from("error: spec tidak valid:");
        for e in &validation.errors {
            msg.push_str(&format!("\nerror: {e}"));
        }
        return Err(msg);
    }

    // 1. Acuan hash: --run-report diutamakan; flag eksplisit mengisi
    // yang kosong (berguna untuk pengujian / report dari mesin lain).
    let mut expected = AudioOnlyExpectations::default();
    if let Some(rp) = &a.report {
        expected = expectations_from_report(rp)?;
    }
    if let Some(h) = &a.expected_video_hash {
        expected.video_hash = Some(h.clone());
    }
    if let Some(h) = &a.expected_video_spec_hash {
        expected.video_spec_hash = Some(h.clone());
    }
    if let Some(h) = &a.expected_video_vfx_hash {
        expected.video_vfx_hash = Some(h.clone());
    }

    // 2. Verifikasi: VFX / konten video / file reuse-video.
    verify_audio_only(&spec_json, &a.reuse_video, &expected)?;
    eprintln!(
        "[clip audio-only] verifikasi lolos — video dipakai ulang dari {}",
        a.reuse_video.display()
    );

    // 3. Render HANYA mix audio via binary ini sendiri (`audio render`
    // fframes → WAV 48 kHz stereo; tanpa frame video, tanpa preflight).
    // `--float`: mix dipertahankan 32-bit float (seperti jalur render
    // penuh — f32 langsung ke encoder AAC), tanpa kuantisasi 16-bit
    // perantara. Terukur pada fixture tiny: AAC dari WAV float vs audio
    // render penuh = mean |diff| 30,7 (16-bit: 36,1) skala 16-bit — sisa
    // selisih = keputusan psychoacoustic encoder AAC (fframes libav vs
    // ffmpeg CLI), bukan isi mix; video yang dijamin identik, audio
    // adalah mix ulang dari spec yang sama.
    let wav_path =
        std::env::temp_dir().join(format!("clipvid-audio-only-{}-mix.wav", std::process::id()));
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mut audio_cmd = Command::new(&exe);
    audio_cmd
        .arg("--spec")
        .arg(&a.spec)
        .arg("audio")
        .arg("render")
        .arg("--float")
        .arg("-o")
        .arg(&wav_path);
    if let Some(md) = &a.media_dir {
        audio_cmd.arg("--media-dir").arg(md);
    }
    let status = audio_cmd
        .status()
        .map_err(|e| format!("jalankan audio render: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&wav_path);
        return Err(
            "error: audio render gagal (lihat error di atas) — audio-only DITOLAK, output tidak ditulis"
                .to_string(),
        );
    }

    // 4. Mux: video lama (copy, byte-identik) + audio baru (AAC 192k
    // 48 kHz — sama dengan encoder render penuh fframes).
    let mux = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-i",
            &a.reuse_video.to_string_lossy(),
            "-i",
            &wav_path.to_string_lossy(),
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-ar",
            "48000",
            "-shortest",
            "-movflags",
            "+faststart",
            &a.output.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("jalankan ffmpeg mux: {e}"))?;
    let _ = std::fs::remove_file(&wav_path);
    if !mux.success() {
        return Err(
            "error: mux video+audio gagal (ffmpeg) — audio-only DITOLAK, output tidak ditulis"
                .to_string(),
        );
    }

    // 5. Bukti: hash stream video output HARUS sama dengan reuse-video.
    let out_video_hash = stream_hash(&a.output, "0:v:0").unwrap_or_default();
    let reuse_video_hash = stream_hash(&a.reuse_video, "0:v:0").unwrap_or_default();
    if out_video_hash != reuse_video_hash {
        return Err(format!(
            "error: video output TIDAK identik dengan reuse-video (video_hash {out_video_hash} != {reuse_video_hash}) — ada yang salah di mux; output TIDAK boleh dipakai"
        ));
    }
    let out_audio_hash = stream_hash(&a.output, "0:a:0").unwrap_or_default();
    println!(
        "[clip audio-only] OK: {} (video stream byte-identik dengan reuse-video, video_hash {out_video_hash}; audio_hash baru {out_audio_hash})",
        a.output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec_json() -> Value {
        json!({
            "clip": "test",
            "bgm": [{"file": "bgm.wav", "start": 0.0, "end": 5.0}],
            "sfx": [{"file": "punch.wav", "frame": 10, "gain_db": -3.0}],
            "master_gain_db": -8.6,
            "vfx": {"gold_flash": {"frame": 5, "rise_frames": 2, "fall_frames": 10, "peak": 0.5}},
            "hits": [
                {"frame": 472, "sfx": {"file": "punch.wav", "gain_db": -3.0},
                 "vfx": {"flash": true, "ring": true, "speed_lines": true, "anchor": [540, 980]}},
                {"frame": 500, "sfx": {"file": "kick.wav", "gain_db": 0.0},
                 "vfx": {"flash": false, "ring": true, "speed_lines": false, "anchor": [300, 1200]}}
            ],
            "segments": [{"name": "S1", "frames": 100}]
        })
    }

    #[test]
    fn video_spec_hash_ignores_audio_only_fields() {
        let base = spec_json();
        let h1 = video_spec_hash(&base).expect("sha256sum harus ada");
        // Ubah HANYA audio: BGM / SFX / master gain / SFX di dalam hit.
        let mut changed = base.clone();
        changed["bgm"] = json!([{"file": "lain.wav", "start": 0.0, "end": 5.0}]);
        changed["sfx"] = json!([]);
        changed["master_gain_db"] = json!(0.0);
        changed["hits"][0]["sfx"]["gain_db"] = json!(0.0);
        assert_eq!(video_spec_hash(&changed).unwrap(), h1);
        // Ubah VFX di dalam hit -> hash video berubah.
        let mut vfx_changed = base.clone();
        vfx_changed["hits"][0]["vfx"]["ring"] = json!(false);
        assert_ne!(video_spec_hash(&vfx_changed).unwrap(), h1);
        // Ubah field video lain (segmen) -> hash berubah.
        let mut seg_changed = base.clone();
        seg_changed["segments"][0]["frames"] = json!(200);
        assert_ne!(video_spec_hash(&seg_changed).unwrap(), h1);
    }

    #[test]
    fn video_vfx_hash_only_tracks_vfx() {
        let base = spec_json();
        let h1 = video_vfx_hash(&base).expect("sha256sum harus ada");
        // Ubah audio + segmen: hash VFX TIDAK berubah.
        let mut changed = base.clone();
        changed["sfx"] = json!([]);
        changed["segments"][0]["frames"] = json!(200);
        changed["vfx"]["gold_flash"]["peak"] = json!(0.5);
        assert_eq!(video_vfx_hash(&changed).unwrap(), h1);
        // Ubah VFX hit (anchor) -> hash berubah.
        let mut vfx_changed = base.clone();
        vfx_changed["hits"][1]["vfx"]["anchor"] = json!([301, 1200]);
        assert_ne!(video_vfx_hash(&vfx_changed).unwrap(), h1);
        // Ubah frame hit -> hash berubah (frame ikut VFX: puncak efek).
        let mut frame_changed = base.clone();
        frame_changed["hits"][0]["frame"] = json!(473);
        assert_ne!(video_vfx_hash(&frame_changed).unwrap(), h1);
    }

    #[test]
    fn canonical_video_spec_json_is_key_order_independent() {
        // Urutan field di file JSON tidak boleh mengubah hash.
        let a: Value =
            serde_json::from_str(r#"{"sfx": [], "vfx": {"a": 1}, "bgm": [], "clip": "x"}"#)
                .unwrap();
        let b: Value =
            serde_json::from_str(r#"{"clip": "x", "vfx": {"a": 1}, "bgm": [], "sfx": []}"#)
                .unwrap();
        assert_eq!(canonical_video_spec_json(&a), canonical_video_spec_json(&b));
    }

    #[test]
    fn verify_rejects_without_expectations() {
        let spec = spec_json();
        let err = verify_audio_only(
            &spec,
            Path::new("/tmp/tidak-ada.mp4"),
            &AudioOnlyExpectations::default(),
        )
        .unwrap_err();
        assert!(
            err.contains("tidak ditemukan"),
            "pesan harus menyebut file hilang: {err}"
        );
    }

    #[test]
    fn verify_rejects_vfx_change_with_vfx_message() {
        let spec = spec_json();
        // File reuse-video harus ada (cek keberadaan file mendahului cek
        // VFX); isinya tidak dibaca sampai cek hash lolos — VFX ditolak
        // duluan, jadi placeholder kosong cukup.
        let reuse = std::env::temp_dir().join(format!(
            "clipvid-audio-only-test-{}-reuse.mp4",
            std::process::id()
        ));
        std::fs::write(&reuse, b"").expect("tulis placeholder reuse-video");
        let expected = AudioOnlyExpectations {
            video_hash: Some("abc".into()),
            video_spec_hash: video_spec_hash(&spec),
            video_vfx_hash: Some("hash-vfx-lama".into()),
        };
        let err = verify_audio_only(&spec, &reuse, &expected).unwrap_err();
        let _ = std::fs::remove_file(&reuse);
        assert!(
            err.contains("VFX BERUBAH"),
            "penolakan VFX harus menyebut VFX: {err}"
        );
        assert!(
            err.contains("render penuh"),
            "pesan harus mengarahkan ke render penuh: {err}"
        );
    }
}

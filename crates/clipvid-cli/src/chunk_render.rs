//! Chunked & resumable render (`clip chunk-render` / `clip render --chunk-frames N [--resume]`).
//!
//! Masalah yang diselesaikan (Audit ClipVid 8 Des 2026 §3.3 & §7):
//! 1. Render penuh yang berjalan lama menumpuk RSS per frame di satu proses
//!    (terukur 1,13 → 1,73 GB untuk 35,5 dtk), berisiko OOM di VM dengan
//!    balon hypervisor.
//! 2. Render tanpa chunking/resume berarti kegagalan di tengah = ulang dari nol.
//!
//! Desain:
//! - Pecah timeline `0..total_frames` menjadi chunk deterministik (default
//!   maks `640` frame ≈ 10,7 dtk @ 60 fps, resep terbukti HyperFrames di VM
//!   ini) dengan mengutamakan batas segmen dan menghindari pemotongan di
//!   tengah jendela dissolve (`Overlap::Previous(0.5)` = 30f).
//! - Setiap chunk dirender di proses anak terpisah (`clip --spec ... render
//!   <start>f..<end>f -o chunk_XXXX.mp4`), sehingga RSS kembali ke nol antar
//!   chunk dan preflight hanya menghitung RAM untuk chunk tersebut.
//! - Status disimpan ke `manifest.json` (`spec_sha256`, rentang frame, md5
//!   chunk) setelah SETIAP chunk selesai. Dengan `--resume`, chunk yang
//!   sudah selesai + lolos cek `ffprobe` & `md5` dilewati.
//! - Audio dirender SEKALI utuh (`clip --spec ... audio render --float`)
//!   lalu di-mux bersama concat video (`-c:v copy -c:a aac -b:a 192k -ar 48000`)
//!   agar TIDAK terjadi pergeseran audio ~90 ms di sambungan chunk (pelajaran
//!   HyperFrames `SETUP_HYPERFRAMES.md`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use clipvid_spec::{ClipSpec, DISSOLVE_SEC};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const DEFAULT_CHUNK_FRAMES: usize = 640;
pub const MIN_CHUNK_FRAMES: usize = 60;
pub const CHUNK_FRAMES_FLAG: &str = "--chunk-frames";

const USAGE: &str = "Pakai:
  clip chunk-render --spec <clip.json> -o <out.mp4> [opsi]
  clip render --chunk-frames <N> [--resume] --spec <clip.json> -o <out.mp4> [opsi]

Opsi:
  --spec <clip.json>        Path spec ClipVid (wajib)
  -o, --output <out.mp4>    File video output (default: out.mp4)
  --media-dir <dir>         Folder media (default: <dir-spec>/media)
  --chunk-frames <N>        Maks frame per chunk (default: 640, min: 60)
  --chunks-dir <dir>        Folder kerja chunk & manifest.json
                            (default: work/chunks/<clip>-<hash8>)
  --resume                  Lanjutkan dari chunk selesai yang valid
  --keep-chunks             Jangan hapus folder chunk setelah sukses";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkPlan {
    pub index: usize,
    pub start_frame: usize,
    pub end_frame: usize,
}

impl ChunkPlan {
    pub fn frame_count(&self) -> usize {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkState {
    pub index: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub file: String,
    pub md5: Option<String>,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkManifest {
    pub spec_sha256: String,
    pub total_frames: usize,
    pub fps: usize,
    pub max_chunk_frames: usize,
    pub chunks: Vec<ChunkState>,
}

#[derive(Debug, Clone, Default)]
pub struct ChunkRunReport {
    pub stage_seconds: Map<String, Value>,
    pub extra: Map<String, Value>,
    pub output_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct ChunkRenderArgs {
    pub spec: PathBuf,
    pub media_dir: Option<String>,
    pub output: PathBuf,
    pub chunk_frames: usize,
    pub chunks_dir: Option<PathBuf>,
    pub resume: bool,
    pub keep_chunks: bool,
}

pub fn parse_chunk_render_args(args: &[String]) -> Result<ChunkRenderArgs, String> {
    let mut spec: Option<String> = None;
    let mut media_dir: Option<String> = None;
    let mut output: Option<String> = None;
    let mut chunk_frames: usize = DEFAULT_CHUNK_FRAMES;
    let mut chunks_dir: Option<String> = None;
    let mut resume = false;
    let mut keep_chunks = false;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(val) = a.strip_prefix("--chunk-frames=") {
            chunk_frames = val
                .parse::<usize>()
                .map_err(|_| format!("--chunk-frames harus bilangan bulat positif: {val}"))?;
            i += 1;
            continue;
        }
        match a.as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "render" | "chunk-render" => {}
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            "--media-dir" => {
                i += 1;
                media_dir = Some(args.get(i).cloned().ok_or("--media-dir butuh nilai")?);
            }
            "-o" | "--output" => {
                i += 1;
                output = Some(args.get(i).cloned().ok_or("-o/--output butuh nilai")?);
            }
            "--chunk-frames" => {
                i += 1;
                let raw = args.get(i).ok_or("--chunk-frames butuh nilai")?;
                chunk_frames = raw
                    .parse::<usize>()
                    .map_err(|_| format!("--chunk-frames harus bilangan bulat positif: {raw}"))?;
            }
            "--chunks-dir" => {
                i += 1;
                chunks_dir = Some(args.get(i).cloned().ok_or("--chunks-dir butuh nilai")?);
            }
            "--resume" => resume = true,
            "--keep-chunks" => keep_chunks = true,
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }

    if chunk_frames < MIN_CHUNK_FRAMES {
        return Err(format!(
            "--chunk-frames minimal {MIN_CHUNK_FRAMES} frame (dapat {chunk_frames})"
        ));
    }

    Ok(ChunkRenderArgs {
        spec: PathBuf::from(spec.ok_or("--spec wajib diisi")?),
        media_dir,
        output: PathBuf::from(output.unwrap_or_else(|| "out.mp4".to_string())),
        chunk_frames,
        chunks_dir: chunks_dir.map(PathBuf::from),
        resume,
        keep_chunks,
    })
}

/// Hitung jendela dissolve `[boundary - overlap, boundary)` yang tidak boleh
/// dipotong di tengah oleh batas chunk.
fn dissolve_windows(spec: &ClipSpec) -> Vec<(usize, usize)> {
    let overlap = (spec.fps as f64 * DISSOLVE_SEC).round() as usize;
    let mut windows = Vec::new();
    if overlap == 0 {
        return windows;
    }
    let mut cursor = 0usize;
    for (idx, seg) in spec.segments.iter().enumerate() {
        if idx > 0 && seg.fade_in {
            windows.push((cursor.saturating_sub(overlap), cursor));
        }
        cursor += seg.frames;
    }
    windows
}

/// Rencanakan pemecahan `0..spec.total_frames` menjadi chunk yang:
/// 1) Kontigu tanpa celah atau tumpang-tindih.
/// 2) Mengutamakan batas segmen yang bebas dissolve bila muat.
/// 3) Menghindari pemotongan di tengah jendela dissolve 30f.
pub fn plan_chunks(spec: &ClipSpec, max_chunk_frames: usize) -> Result<Vec<ChunkPlan>, String> {
    if max_chunk_frames < MIN_CHUNK_FRAMES {
        return Err(format!(
            "max_chunk_frames minimal {MIN_CHUNK_FRAMES} (dapat {max_chunk_frames})"
        ));
    }
    let total = spec.total_frames;
    if total == 0 {
        return Err("total_frames = 0 — tidak ada yang dirender".to_string());
    }
    if total <= max_chunk_frames {
        return Ok(vec![ChunkPlan {
            index: 0,
            start_frame: 0,
            end_frame: total,
        }]);
    }

    // Batas segmen aman = akhir segmen i bila segmen (i+1) TIDAK fade_in
    // (tidak ada overlap dissolve melintasi batas itu).
    let mut safe_boundaries: Vec<usize> = Vec::new();
    let mut cursor = 0usize;
    for (idx, seg) in spec.segments.iter().enumerate() {
        cursor += seg.frames;
        let next_dissolve = spec.segments.get(idx + 1).is_some_and(|n| n.fade_in);
        if !next_dissolve && cursor < total {
            safe_boundaries.push(cursor);
        }
    }
    // Batas sebelum outro selalu bersih (outro tidak memakai Overlap::Previous).
    let outro_start = total.saturating_sub(spec.outro.frames);
    if outro_start > 0 && outro_start < total && !safe_boundaries.contains(&outro_start) {
        safe_boundaries.push(outro_start);
    }
    safe_boundaries.sort_unstable();
    safe_boundaries.dedup();

    let dissolves = dissolve_windows(spec);
    let mut chunks = Vec::new();
    let mut start = 0usize;

    while start < total {
        let remaining = total - start;
        if remaining <= max_chunk_frames {
            chunks.push(ChunkPlan {
                index: chunks.len(),
                start_frame: start,
                end_frame: total,
            });
            break;
        }

        let hard_end = (start + max_chunk_frames).min(total);
        // Pilih batas segmen aman terjauh di dalam (start, hard_end].
        let mut chosen = safe_boundaries
            .iter()
            .copied()
            .filter(|&b| b > start && b <= hard_end)
            .next_back()
            .unwrap_or(hard_end);

        // Bila memotong di tengah jendela dissolve [ds, de), geser ke sebelum
        // dissolve (ds) bila tetap maju; kalau tidak muat, geser setelah de.
        for &(ds, de) in &dissolves {
            if chosen > ds && chosen < de {
                if ds > start {
                    chosen = ds;
                } else if de < total {
                    chosen = de;
                }
            }
        }

        if chosen <= start {
            chosen = hard_end;
        }

        chunks.push(ChunkPlan {
            index: chunks.len(),
            start_frame: start,
            end_frame: chosen,
        });
        start = chosen;
    }

    Ok(chunks)
}

fn sha256_of_file(path: &Path) -> Result<String, String> {
    let out = Command::new("sha256sum")
        .arg(path)
        .output()
        .map_err(|e| format!("sha256sum gagal dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(format!("sha256sum gagal untuk {}", path.display()));
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(|s| s.to_string())
        .ok_or_else(|| format!("sha256sum output kosong untuk {}", path.display()))
}

fn md5_of_file(path: &Path) -> Result<String, String> {
    let out = Command::new("md5sum")
        .arg(path)
        .output()
        .map_err(|e| format!("md5sum gagal dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(format!("md5sum gagal untuk {}", path.display()));
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .map(|s| s.to_string())
        .ok_or_else(|| format!("md5sum output kosong untuk {}", path.display()))
}

/// Verifikasi chunk video sudah valid via `ffprobe` (ada stream video dan
/// jumlah frame cocok bila dilaporkan oleh container).
fn verify_chunk_video(path: &Path, expected_frames: usize) -> bool {
    if !path.is_file() {
        return false;
    }
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=nb_frames,codec_type",
            "-of",
            "json",
            &path.to_string_lossy(),
        ])
        .output();
    let Ok(out) = out else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) else {
        return false;
    };
    let Some(stream) = v
        .get("streams")
        .and_then(|s| s.as_array())
        .and_then(|arr| arr.first())
    else {
        return false;
    };
    if stream.get("codec_type").and_then(|c| c.as_str()) != Some("video") {
        return false;
    }
    if let Some(nb) = stream
        .get("nb_frames")
        .and_then(|n| n.as_str())
        .and_then(|s| s.parse::<usize>().ok())
    {
        return nb == expected_frames;
    }
    true
}

fn write_manifest(path: &Path, manifest: &ChunkManifest) -> Result<(), String> {
    let text = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("gagal menulis {}: {e}", path.display()))
}

fn round2(secs: f64) -> Value {
    Value::from((secs * 100.0).round() / 100.0)
}

fn escape_concat_path(path: &Path) -> String {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    abs.to_string_lossy().replace('\'', "'\\''")
}

/// Jalankan `clip chunk-render` (atau `clip render --chunk-frames ...`).
pub fn run_chunk_render(args: &[String]) -> (ExitCode, ChunkRunReport) {
    let mut report = ChunkRunReport::default();
    let parsed = match parse_chunk_render_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            println!("{USAGE}");
            return (ExitCode::SUCCESS, report);
        }
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return (ExitCode::from(2), report);
        }
    };
    report.output_path = Some(parsed.output.clone());
    match run_chunk_render_inner(&parsed, &mut report) {
        Ok(()) => (ExitCode::SUCCESS, report),
        Err(e) => {
            eprintln!("error: {e}");
            (ExitCode::FAILURE, report)
        }
    }
}

fn run_chunk_render_inner(a: &ChunkRenderArgs, report: &mut ChunkRunReport) -> Result<(), String> {
    let t_plan0 = Instant::now();
    let spec = ClipSpec::load(&a.spec)?;
    let media_dir = match &a.media_dir {
        Some(d) => PathBuf::from(d),
        None => clipvid_spec::default_media_dir(&a.spec),
    };
    let validation = spec.validate(&media_dir);
    for w in &validation.warnings {
        eprintln!("warning: {w}");
    }
    if !validation.is_ok() {
        let mut msg = String::from("spec tidak valid:");
        for e in &validation.errors {
            msg.push_str(&format!("\n  - {e}"));
        }
        return Err(msg);
    }

    let spec_sha = sha256_of_file(&a.spec)?;
    let plans = plan_chunks(&spec, a.chunk_frames)?;
    let chunks_dir = match &a.chunks_dir {
        Some(d) => d.clone(),
        None => {
            let slug: String = spec
                .clip
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let short = &spec_sha[..8.min(spec_sha.len())];
            PathBuf::from("work")
                .join("chunks")
                .join(format!("{slug}-{short}"))
        }
    };
    std::fs::create_dir_all(&chunks_dir)
        .map_err(|e| format!("gagal membuat chunks dir {}: {e}", chunks_dir.display()))?;
    let manifest_path = chunks_dir.join("manifest.json");

    let mut manifest = if a.resume && manifest_path.is_file() {
        let raw = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("gagal membaca {}: {e}", manifest_path.display()))?;
        let existing: ChunkManifest = serde_json::from_str(&raw)
            .map_err(|e| format!("manifest rusak {}: {e}", manifest_path.display()))?;
        if existing.spec_sha256 != spec_sha {
            return Err(format!(
                "manifest resume tidak cocok: spec_sha256 berubah ({} != {}); hapus {} atau pakai --chunks-dir baru",
                existing.spec_sha256,
                spec_sha,
                chunks_dir.display()
            ));
        }
        if existing.total_frames != spec.total_frames
            || existing.max_chunk_frames != a.chunk_frames
        {
            return Err(format!(
                "manifest resume tidak cocok: parameter berubah (frames {}/{} vs {}/{})",
                existing.total_frames,
                existing.max_chunk_frames,
                spec.total_frames,
                a.chunk_frames
            ));
        }
        existing
    } else {
        let states = plans
            .iter()
            .map(|p| ChunkState {
                index: p.index,
                start_frame: p.start_frame,
                end_frame: p.end_frame,
                file: format!("chunk_{:04}.mp4", p.index),
                md5: None,
                completed: false,
            })
            .collect();
        ChunkManifest {
            spec_sha256: spec_sha.clone(),
            total_frames: spec.total_frames,
            fps: spec.fps,
            max_chunk_frames: a.chunk_frames,
            chunks: states,
        }
    };
    write_manifest(&manifest_path, &manifest)?;
    let plan_s = t_plan0.elapsed().as_secs_f64();

    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let total_chunks = manifest.chunks.len();
    let mut reused = 0usize;
    let mut rendered = 0usize;
    eprintln!(
        "[clip chunk-render] rencana {} chunk (maks {} frame/chunk, total {} frame) di {}",
        total_chunks,
        a.chunk_frames,
        spec.total_frames,
        chunks_dir.display()
    );

    let t_chunks0 = Instant::now();
    for idx in 0..total_chunks {
        let (start, end, file_name, prev_completed, prev_md5) = {
            let st = &manifest.chunks[idx];
            (
                st.start_frame,
                st.end_frame,
                st.file.clone(),
                st.completed,
                st.md5.clone(),
            )
        };
        let chunk_path = chunks_dir.join(&file_name);
        let expected_frames = end - start;

        if a.resume && prev_completed {
            let md5_ok = prev_md5
                .as_deref()
                .is_some_and(|exp| md5_of_file(&chunk_path).ok().as_deref() == Some(exp));
            if md5_ok && verify_chunk_video(&chunk_path, expected_frames) {
                reused += 1;
                eprintln!(
                    "[clip chunk-render] [{}/{}] RESUME skip {} ({start}f..{end}f)",
                    idx + 1,
                    total_chunks,
                    file_name
                );
                continue;
            }
            eprintln!(
                "[clip chunk-render] [{}/{}] chunk lama tidak valid — render ulang {}",
                idx + 1,
                total_chunks,
                file_name
            );
        }

        eprintln!(
            "[clip chunk-render] [{}/{}] render {} ({start}f..{end}f, {expected_frames} frame)",
            idx + 1,
            total_chunks,
            file_name
        );
        let mut cmd = Command::new(&exe);
        cmd.arg("--spec").arg(&a.spec);
        if let Some(md) = &a.media_dir {
            cmd.arg("--media-dir").arg(md);
        }
        cmd.arg("render")
            .arg(format!("{start}f..{end}f"))
            .arg("-o")
            .arg(&chunk_path);
        let status = cmd
            .status()
            .map_err(|e| format!("gagal menjalankan worker chunk {idx}: {e}"))?;
        if !status.success() {
            return Err(format!(
                "render chunk {idx} ({start}f..{end}f) gagal (status {status}) — jalankan ulang dengan --resume untuk melanjutkan"
            ));
        }
        if !verify_chunk_video(&chunk_path, expected_frames) {
            return Err(format!(
                "chunk {idx} ({}) gagal verifikasi ffprobe",
                chunk_path.display()
            ));
        }
        let md5 = md5_of_file(&chunk_path)?;
        manifest.chunks[idx].completed = true;
        manifest.chunks[idx].md5 = Some(md5);
        write_manifest(&manifest_path, &manifest)?;
        rendered += 1;
    }
    let chunks_render_s = t_chunks0.elapsed().as_secs_f64();

    // Render SATU mix audio utuh (tanpa frame video, tanpa drift 90ms antar-chunk).
    let t_audio0 = Instant::now();
    let audio_wav = chunks_dir.join("audio_full.wav");
    let mut audio_cmd = Command::new(&exe);
    audio_cmd.arg("--spec").arg(&a.spec);
    if let Some(md) = &a.media_dir {
        audio_cmd.arg("--media-dir").arg(md);
    }
    audio_cmd
        .arg("audio")
        .arg("render")
        .arg("--float")
        .arg("-o")
        .arg(&audio_wav);
    let audio_status = audio_cmd
        .status()
        .map_err(|e| format!("gagal menjalankan audio render: {e}"))?;
    if !audio_status.success() {
        return Err("audio render penuh gagal".to_string());
    }
    let audio_mix_s = t_audio0.elapsed().as_secs_f64();

    // Concat video stream-copy + mux audio AAC 48 kHz 192k dalam 1 invokasi.
    let t_mux0 = Instant::now();
    if let Some(parent) = a.output.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("gagal membuat folder output {}: {e}", parent.display()))?;
    }
    let concat_list = chunks_dir.join("concat.txt");
    let mut list_body = String::new();
    for ch in &manifest.chunks {
        let escaped = escape_concat_path(&chunks_dir.join(&ch.file));
        list_body.push_str(&format!("file '{escaped}'\n"));
    }
    std::fs::write(&concat_list, list_body)
        .map_err(|e| format!("gagal menulis {}: {e}", concat_list.display()))?;

    let mux_status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &concat_list.to_string_lossy(),
            "-i",
            &audio_wav.to_string_lossy(),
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
        .map_err(|e| format!("gagal menjalankan ffmpeg concat+mux: {e}"))?;
    if !mux_status.success() {
        return Err(format!(
            "ffmpeg concat+mux gagal (status {mux_status}) — chunk tetap tersimpan di {}",
            chunks_dir.display()
        ));
    }
    let concat_mux_s = t_mux0.elapsed().as_secs_f64();

    if !a.keep_chunks {
        let _ = std::fs::remove_dir_all(&chunks_dir);
    }

    report.stage_seconds.insert("plan_s".into(), round2(plan_s));
    report
        .stage_seconds
        .insert("chunks_render_s".into(), round2(chunks_render_s));
    report
        .stage_seconds
        .insert("audio_mix_s".into(), round2(audio_mix_s));
    report
        .stage_seconds
        .insert("concat_mux_s".into(), round2(concat_mux_s));
    report
        .extra
        .insert("chunks_total".into(), Value::from(total_chunks));
    report
        .extra
        .insert("chunks_reused".into(), Value::from(reused));
    report
        .extra
        .insert("chunks_rendered".into(), Value::from(rendered));
    report
        .extra
        .insert("max_chunk_frames".into(), Value::from(a.chunk_frames));

    println!(
        "[clip chunk-render] OK: {} ({total_chunks} chunk: {rendered} dirender, {reused} di-resume) dalam {:.1}s",
        a.output.display(),
        plan_s + chunks_render_s + audio_mix_s + concat_mux_s
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn nyolong_spec() -> ClipSpec {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../clipvid-spec/examples/nyolong/clip.json");
        ClipSpec::load(&path).expect("nyolong spec valid")
    }

    #[test]
    fn plan_chunks_covers_entire_video_contiguously_and_avoids_dissolves() {
        let spec = nyolong_spec();
        let chunks = plan_chunks(&spec, 400).expect("plan_chunks ok");
        assert!(chunks.len() >= 2);
        assert_eq!(chunks.first().unwrap().start_frame, 0);
        assert_eq!(chunks.last().unwrap().end_frame, spec.total_frames);
        for pair in chunks.windows(2) {
            assert_eq!(pair[0].end_frame, pair[1].start_frame);
            assert!(pair[0].frame_count() > 0);
        }
        // Tidak ada batas chunk di dalam jendela dissolve 30f.
        let dissolves = dissolve_windows(&spec);
        for c in &chunks[..chunks.len() - 1] {
            for &(ds, de) in &dissolves {
                assert!(
                    !(c.end_frame > ds && c.end_frame < de),
                    "batas chunk {} jatuh di tengah dissolve [{ds}, {de})",
                    c.end_frame
                );
            }
        }
    }

    #[test]
    fn plan_chunks_single_chunk_when_under_limit() {
        let spec = nyolong_spec();
        let chunks = plan_chunks(&spec, 5000).unwrap();
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].start_frame, 0);
        assert_eq!(chunks[0].end_frame, spec.total_frames);
    }

    #[test]
    fn parse_chunk_render_supports_both_subcommands() {
        let a = parse_chunk_render_args(&[
            "render".into(),
            "--chunk-frames".into(),
            "640".into(),
            "--resume".into(),
            "--spec".into(),
            "clip.json".into(),
            "-o".into(),
            "out.mp4".into(),
        ])
        .unwrap();
        assert_eq!(a.chunk_frames, 640);
        assert!(a.resume);
        assert_eq!(a.spec, PathBuf::from("clip.json"));
        assert_eq!(a.output, PathBuf::from("out.mp4"));

        let err = parse_chunk_render_args(&[
            "--chunk-frames=10".into(),
            "--spec".into(),
            "clip.json".into(),
        ])
        .unwrap_err();
        assert!(err.contains("minimal"));
    }
}

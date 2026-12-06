//! `clip init` (roadmap §9.1): draf `clip.json` dari VOD, VTT, dan jendela.
//!
//! Yang diisi OTOMATIS (terukur dari file): durasi, FPS, caption track
//! (dari VTT), voice window, total frame, metadata media, kandidat scene
//! boundary (dari awal cue VTT — PySceneDetect TIDAK tersedia di mesin
//! ini, jadi kandidat bersifat manual; bila scenedetect terpasang,
//! jalankan terpisah dan tempel hasilnya ke daftar kandidat).
//!
//! Yang TIDAK BOLEH DITEBAK — ditulis sebagai placeholder NOL + masuk
//! `todo_measure`, dan validator MENOLAK render final selama daftar itu
//! tidak kosong (lihat `clipvid_spec::ClipSpec::todo_measure`):
//! frame impact, hero words, master gain, VFX anchor, pilihan thumbnail
//! akhir, geometri facecam/gameplay, timing kata-per-kata (VTT hanya
//! memberi timing per cue — kata diinterpolasi merata di dalam cue dan
//! DITANDAI belum terukur).
//!
//! Pakai:
//! ```bash
//! clip init --vod media/vod.mp4 --vtt media/captions.vtt --window 161.733..207.0 --output clips/nama/clip.json [--clip nama] [--title "Judul"] [--force]
//! ```
//! Menulis `<output>` (clip.json draf), `<output-dir>/media/<slug>_words.captions.json`,
//! dan `<output-dir>/<slug>.candidates.json` (kandidat scene + metadata media
//! + checklist). Menolak menimpa file yang sudah ada tanpa `--force`.
//!
//! Exit 0 = draf ditulis; 2 = argumen/IO/gagal ukur.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// URI `$schema` kanonis (sama seperti `clip migrate`).
const SCHEMA_URI: &str = clipvid_spec::SCHEMA_CANONICAL_URI;

/// Field yang TIDAK BOLEH ditebak `clip init` — selalu masuk
/// `todo_measure` di draf (roadmap §9.1).
pub const TODO_MEASURE_DEFAULT: &[&str] = &[
    "sfx.frame (frame impact — ukur dari render/contact sheet)",
    "captions.hero_words",
    "master_gain_db",
    "vfx.anchor (cash_pop/badge/gold_flash)",
    "thumbnail (pilihan akhir)",
    "facecam.display",
    "gameplay.display",
    "captions.word_timing (interpolasi dari VTT — ukur onset per kata)",
];

/// Satu cue VTT (waktu detik, teks sudah dibersihkan dari tag).
#[derive(Debug, Clone, PartialEq)]
pub struct VttCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// Satu kata word-track (hasil interpolasi di dalam cue VTT).
#[derive(Debug, Clone, PartialEq)]
pub struct WordTiming {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// Parse timestamp VTT: `HH:MM:SS.mmm` atau `MM:SS.mmm`.
pub fn parse_vtt_timestamp(s: &str) -> Option<f64> {
    let s = s.trim();
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.len() {
        3 => (
            parts[0].parse::<f64>().ok()?,
            parts[1].parse::<f64>().ok()?,
            parts[2].parse::<f64>().ok()?,
        ),
        2 => (
            0.0,
            parts[0].parse::<f64>().ok()?,
            parts[1].parse::<f64>().ok()?,
        ),
        _ => return None,
    };
    if !(0.0..60.0).contains(&m) || !(0.0..60.0).contains(&sec) || h < 0.0 {
        return None;
    }
    Some(h * 3600.0 + m * 60.0 + sec)
}

/// Bersihkan teks cue: buang tag `<...>` + `{...}`, gabung spasi.
fn clean_cue_text(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut in_brace = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            '{' => in_brace = true,
            '}' => in_brace = false,
            _ if !in_tag && !in_brace => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parse file WebVTT → cue-cue (id cue opsional dilewati; baris teks
/// multi-baris digabung dengan spasi; cue kosong dibuang).
pub fn parse_vtt(text: &str) -> Result<Vec<VttCue>, String> {
    let mut cues = vec![];
    let mut lines = text.lines().peekable();
    // Header WEBVTT (wajib di baris pertama non-kosong) — dilewati.
    let mut saw_header = false;
    let mut header_done = false;
    let mut pending: Vec<String> = vec![];
    let flush = |pending: &mut Vec<String>, cues: &mut Vec<VttCue>| -> Result<(), String> {
        if pending.is_empty() {
            return Ok(());
        }
        // Blok komentar WebVTT (NOTE ...) / STYLE / REGION — dilewati.
        let first = pending[0].trim_start();
        if first == "NOTE"
            || first.starts_with("NOTE ")
            || first.starts_with("NOTE\t")
            || first == "STYLE"
            || first.starts_with("STYLE ")
            || first == "REGION"
            || first.starts_with("REGION ")
        {
            pending.clear();
            return Ok(());
        }
        // Baris pertama = id (bila tidak mengandung -->) atau timing.
        let mut idx = 0;
        if !pending[0].contains("-->") {
            idx = 1;
        }
        if idx >= pending.len() {
            return Err(format!("cue tanpa baris waktu: {:?}", pending.join(" | ")));
        }
        let timing = &pending[idx];
        let (a, b) = timing
            .split_once("-->")
            .ok_or_else(|| format!("baris waktu tanpa -->: {timing}"))?;
        // Bagian waktu bisa membawa setting setelah timestamp ("... position:..").
        let start_s = a.split_whitespace().next().unwrap_or("");
        let end_s = b.split_whitespace().next().unwrap_or("");
        let start = parse_vtt_timestamp(start_s)
            .ok_or_else(|| format!("timestamp awal tidak valid: {start_s}"))?;
        let end = parse_vtt_timestamp(end_s)
            .ok_or_else(|| format!("timestamp akhir tidak valid: {end_s}"))?;
        if end <= start {
            return Err(format!("cue end <= start: {timing}"));
        }
        let text = clean_cue_text(&pending[idx + 1..].join(" "));
        if !text.is_empty() {
            cues.push(VttCue { start, end, text });
        }
        pending.clear();
        Ok(())
    };
    for line in lines.by_ref() {
        let line = line.trim_end_matches('\r');
        // Pemisah blok = baris BENAR-BENAR kosong. Baris yang hanya berisi
        // spasi (" ") adalah PAYLOAD di VTT yt-dlp (baris "teks sebelumnya"
        // yang kosong) — BUKAN pemisah; memperlakukannya sebagai pemisah
        // memecah cue jadi dua blok dan merusak parse (temuan verifikasi
        // init atas VTT VOD #8 asli, 7 Des 2026).
        if !saw_header {
            if line.trim().is_empty() {
                continue;
            }
            if !line.trim_start().starts_with("WEBVTT") {
                return Err("file bukan WebVTT (baris pertama harus WEBVTT)".to_string());
            }
            saw_header = true;
            continue;
        }
        if !header_done {
            // Metadata header (Kind:, Language:, Style:, REGION, ...) —
            // semua baris sampai baris kosong pertama adalah header, bukan
            // cue. VTT yt-dlp selalu membawa "Kind: captions" +
            // "Language: id" di sini; parser lama mencoba mem-parse-nya
            // sebagai cue dan gagal (temuan tes regresi, 7 Des 2026).
            if line.is_empty() {
                header_done = true;
            }
            continue;
        }
        if line.is_empty() {
            flush(&mut pending, &mut cues)?;
        } else {
            pending.push(line.to_string());
        }
    }
    flush(&mut pending, &mut cues)?;
    if !saw_header {
        return Err("file bukan WebVTT (tidak ada header WEBVTT)".to_string());
    }
    if cues.is_empty() {
        return Err("VTT tidak berisi cue apa pun".to_string());
    }
    Ok(cues)
}

/// Parse jendela `--window A..B` (detik, A >= 0, B > A).
pub fn parse_window(raw: &str) -> Result<(f64, f64), String> {
    let (a, b) = raw
        .split_once("..")
        .ok_or_else(|| format!("--window harus berbentuk A..B (detik), dapat '{raw}'"))?;
    let a: f64 = a
        .trim()
        .parse()
        .map_err(|_| format!("--window: awal '{a}' bukan angka"))?;
    let b: f64 = b
        .trim()
        .parse()
        .map_err(|_| format!("--window: akhir '{b}' bukan angka"))?;
    if a < 0.0 || b <= a {
        return Err(format!("--window {a}..{b} tidak valid (butuh 0 <= A < B)"));
    }
    Ok((a, b))
}

/// Potong cue ke jendela [win_a, win_b] + geser ke waktu relatif klip.
/// Cue di luar jendela dibuang; cue yang terpotong dijepit ke batas.
pub fn cues_in_window(cues: &[VttCue], win_a: f64, win_b: f64) -> Vec<VttCue> {
    cues.iter()
        .filter(|c| c.end > win_a && c.start < win_b)
        .map(|c| VttCue {
            start: (c.start - win_a).max(0.0),
            end: (c.end - win_a).min(win_b - win_a),
            text: c.text.clone(),
        })
        .filter(|c| c.end > c.start)
        .collect()
}

/// Interpolasi kata di dalam satu cue: kata-kata dibagi MERATA sepanjang
/// durasi cue. Hasilnya DITANDAI belum terukur (masuk `todo_measure` —
/// timing kata yang benar diukur dari onset, bukan dari pembagian rata).
pub fn cue_to_words(cue: &VttCue) -> Vec<WordTiming> {
    let words: Vec<&str> = cue.text.split_whitespace().collect();
    if words.is_empty() {
        return vec![];
    }
    let dur = (cue.end - cue.start) / words.len() as f64;
    words
        .iter()
        .enumerate()
        .map(|(i, w)| WordTiming {
            text: w.to_string(),
            start: cue.start + i as f64 * dur,
            end: cue.start + (i + 1) as f64 * dur,
        })
        .collect()
}

/// Info media dari ffprobe (durasi, fps, ukuran, jumlah stream audio).
#[derive(Debug, Clone, PartialEq)]
pub struct MediaInfo {
    pub duration_s: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub audio_streams: usize,
    /// Peringatan: >1 stream audio = risiko track dubbing (aturan
    /// campaign: pakai track asli — cek bahasa sebelum build).
    pub audio_warning: Option<String>,
}

/// Parse output JSON ffprobe (`-show_format -show_streams`) → MediaInfo.
/// Dipisah dari pemanggilan ffprobe supaya bisa di-unit-test.
pub fn parse_ffprobe_json(text: &str) -> Result<MediaInfo, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("ffprobe JSON rusak: {e}"))?;
    let duration_s = v
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .ok_or("ffprobe: format.duration tidak ada / bukan angka")?;
    let streams = v
        .get("streams")
        .and_then(|s| s.as_array())
        .ok_or("ffprobe: streams tidak ada")?;
    let video = streams
        .iter()
        .find(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("video"))
        .ok_or("ffprobe: tidak ada stream video")?;
    let fps = {
        let r = video
            .get("r_frame_rate")
            .and_then(|r| r.as_str())
            .unwrap_or("");
        let (num, den) = r
            .split_once('/')
            .ok_or_else(|| format!("ffprobe: r_frame_rate tidak valid: '{r}'"))?;
        let num: f64 = num
            .parse()
            .map_err(|_| format!("ffprobe: r_frame_rate pembilang bukan angka: '{r}'"))?;
        let den: f64 = den
            .parse()
            .map_err(|_| format!("ffprobe: r_frame_rate penyebut bukan angka: '{r}'"))?;
        if den == 0.0 || num <= 0.0 {
            return Err(format!("ffprobe: fps tidak valid dari '{r}'"));
        }
        num / den
    };
    let width = video
        .get("width")
        .and_then(|w| w.as_u64())
        .ok_or("ffprobe: width tidak ada")? as u32;
    let height = video
        .get("height")
        .and_then(|h| h.as_u64())
        .ok_or("ffprobe: height tidak ada")? as u32;
    let audio_streams = streams
        .iter()
        .filter(|s| s.get("codec_type").and_then(|c| c.as_str()) == Some("audio"))
        .count();
    let audio_warning = if audio_streams > 1 {
        Some(format!(
            "{audio_streams} stream audio terdeteksi — cek bahasa/track ASLI sebelum build (jangan pakai dubbing)"
        ))
    } else if audio_streams == 0 {
        Some("tidak ada stream audio — VOD bisu?".to_string())
    } else {
        None
    };
    Ok(MediaInfo {
        duration_s,
        fps,
        width,
        height,
        audio_streams,
        audio_warning,
    })
}

/// Ukur VOD via ffprobe.
fn probe_vod(vod: &Path) -> Result<MediaInfo, String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &vod.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("gagal menjalankan ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe gagal untuk {}: {}",
            vod.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    parse_ffprobe_json(&String::from_utf8_lossy(&out.stdout))
}

/// Kandidat scene boundary (MANUAL): awal tiap cue VTT (relatif klip).
/// PySceneDetect tidak terpasang di mesin ini (cek: `python3 -c
/// "import scenedetect"` gagal) — kandidat dicatat sebagai manual,
/// bukan keputusan otomatis (roadmap §9.1).
pub fn scene_candidates_from_cues(cues: &[VttCue]) -> Vec<serde_json::Value> {
    cues.iter()
        .map(|c| {
            serde_json::json!({
                "time_s": (c.start * 10000.0).round() / 10000.0,
                "source": "vtt-cue-start",
                "note": "kandidat manual — konfirmasi dari frame render",
            })
        })
        .collect()
}

#[derive(Debug)]
struct InitArgs {
    vod: PathBuf,
    vtt: PathBuf,
    window: (f64, f64),
    output: PathBuf,
    clip: Option<String>,
    title: Option<String>,
    force: bool,
}

fn parse_init_args(args: &[String]) -> Result<InitArgs, String> {
    let mut vod: Option<String> = None;
    let mut vtt: Option<String> = None;
    let mut window: Option<String> = None;
    let mut output: Option<String> = None;
    let mut clip: Option<String> = None;
    let mut title: Option<String> = None;
    let mut force = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--vod" => {
                i += 1;
                vod = Some(args.get(i).cloned().ok_or("--vod butuh nilai")?);
            }
            "--vtt" => {
                i += 1;
                vtt = Some(args.get(i).cloned().ok_or("--vtt butuh nilai")?);
            }
            "--window" => {
                i += 1;
                window = Some(args.get(i).cloned().ok_or("--window butuh nilai")?);
            }
            "--output" => {
                i += 1;
                output = Some(args.get(i).cloned().ok_or("--output butuh nilai")?);
            }
            "--clip" => {
                i += 1;
                clip = Some(args.get(i).cloned().ok_or("--clip butuh nilai")?);
            }
            "--title" => {
                i += 1;
                title = Some(args.get(i).cloned().ok_or("--title butuh nilai")?);
            }
            "--force" => force = true,
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    let vod = vod.ok_or("--vod wajib diisi (path ke VOD .mp4)")?;
    let vtt = vtt.ok_or("--vtt wajib diisi (path ke captions .vtt)")?;
    let window = window.ok_or("--window wajib diisi (bentuk A..B detik)")?;
    let output = output.ok_or("--output wajib diisi (path clip.json draf)")?;
    Ok(InitArgs {
        vod: PathBuf::from(vod),
        vtt: PathBuf::from(vtt),
        window: parse_window(&window)?,
        output: PathBuf::from(output),
        clip,
        title,
        force,
    })
}

fn init_usage() -> &'static str {
    "Pakai: clip init --vod <vod.mp4> --vtt <captions.vtt> --window <A..B> --output <clip.json> [--clip <slug>] [--title <judul>] [--force]\n\n  Draf clip.json dari VOD + VTT + jendela (detik, waktu VOD). Menulis\n  clip.json draf + word-track JSON + file kandidat scene di sampingnya.\n  Field yang tidak boleh ditebak (frame impact, hero words, master gain,\n  VFX anchor, thumbnail, geometri facecam/gameplay, timing kata)\n  ditulis placeholder + masuk `todo_measure` — validator MENOLAK render\n  final sampai daftar itu kosong. Jendela + VTT harus satu timeline\n  (bila VOD adalah potongan, VTT-nya harus relatif terhadap potongan itu)."
}

/// Bangun nilai JSON clip.json draf dari pengukuran.
/// `slug`, `title`, `media` (ffprobe), `win` (A..B), `cues` (relatif klip).
pub fn build_draft_spec(
    slug: &str,
    title: &str,
    media: &MediaInfo,
    win: (f64, f64),
    cues: &[VttCue],
    vod_basename: &str,
) -> serde_json::Value {
    let (win_a, win_b) = win;
    let fps = media.fps.round() as u32;
    let dur = win_b - win_a;
    let frames = (dur * media.fps).round() as usize;
    let total_frames = frames + 240; // + outro 240f (4 dtk @60fps).
    let voice_start = cues.first().map(|c| c.start).unwrap_or(0.0);
    let voice_end = cues.last().map(|c| c.end).unwrap_or(dur);
    let todo: Vec<String> = TODO_MEASURE_DEFAULT.iter().map(|s| s.to_string()).collect();
    serde_json::json!({
        "$schema": SCHEMA_URI,
        "_comment": format!("DRAF clip init (roadmap §9.1) — VOD {vod_basename} [{win_a}..{win_b}], {cues_len} cue VTT. Field TODO_MEASURE belum diukur — JANGAN render final sebelum daftar itu kosong. Geometri facecam/gameplay + styling caption + VFX + overlay memakai default standar campaign (Nyolong v5) sebagai placeholder, BUKAN hasil ukur klip ini.", cues_len = cues.len()),
        "schema": clipvid_spec::SCHEMA_VERSION,
        "clip": slug,
        "title": title,
        "fps": fps,
        "width": 1080,
        "height": 1920,
        "total_frames": total_frames,
        "vod": vod_basename,
        "facecam": {"crop": [0, 0, 0, 0], "display": [0, 0, 0, 0], "clip_rect": [0, 0, 0, 0]},
        "gameplay": {"crop": [0, 0, 0, 0], "display": [0, 0, 0, 0], "clip_rect": [0, 0, 0, 0]},
        "segments": [{
            "name": "S1",
            "frames": frames,
            "clip_window": [win_a, win_b],
            "voice_window": [voice_start, voice_end],
            "vod_window_start": win_a,
            "grade": {"sat": 1.0, "con": 1.0, "bri": 1.0},
            "fade_in": false,
            "fade_out": false,
            "note": "Satu segmen utuh jendela init — pecah jadi segmen-segmen dari kandidat scene setelah diukur.",
        }],
        "captions": {
            "file": format!("{slug}_words.captions.json"),
            "font": "Kanit",
            "font_file": "Kanit-Black.ttf",
            "size": 72,
            "weight": 900,
            "line_height": 1.15,
            "mode": "Reveal",
            "clock": "Global",
            "rect": [40, 745, 1000, 90],
            "active": "#ffd166",
            "spoken": "#ffffff",
            "outline": ["#000000", 3.0],
            "hero_words": [],
        },
        "bgm": [],
        "sfx": [],
        "vfx": {
            "sticker_style": {"w": 279.0, "h": 92.0, "font_size": 52.0, "text_color": "#E60026", "bg_color": "#FFFDF5", "border_color": "#FFFFFF", "border_width": 5.0, "shadow_offset": [4, 6], "shadow_opacity": 0.35, "text_offset": [29, 58], "skew_deg": -12.0, "pop_frames": 6, "pop_from_scale": 1.8, "back_out_s": 2.5, "corner_radius": 12.0},
            "stickers": [],
        },
        "watermark": {"file": "watermark_kacaunk.png", "frames": [48, frames]},
        "banner": {"file": "watermark_resmi.png", "frames": [48, frames], "y": 540.0, "height": 188.0},
        "grain": {"file": "grain.png", "opacity": 0.05},
        "torn_cut": {"points": "0,529 90,525 180,530 270,525 360,529 450,525 540,530 630,526 720,530 810,525 900,530 990,526 1080,530 1080,540 0,540", "until_frame": frames},
        "vignette": {"cx": 0.5, "cy": 0.46, "r": 0.75, "transparent_until": 0.55, "max_opacity": 0.3},
        "outro": {"file": "outro_1080p60.mp4", "frames": 240, "range": [0.0, 4.0]},
        "master_gain_db": 0.0,
        "todo_measure": todo,
    })
}

/// `clip init` — lihat header modul.
pub fn run_init(args: &[String]) -> ExitCode {
    let parsed = match parse_init_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            print!("{}", init_usage());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n{}", init_usage());
            return ExitCode::from(2);
        }
    };
    if !parsed.vod.is_file() {
        eprintln!("error: VOD tidak ditemukan: {}", parsed.vod.display());
        return ExitCode::from(2);
    }
    if !parsed.vtt.is_file() {
        eprintln!("error: VTT tidak ditemukan: {}", parsed.vtt.display());
        return ExitCode::from(2);
    }
    if parsed.output.exists() && !parsed.force {
        eprintln!(
            "error: {} sudah ada — pakai --force untuk menimpa (atau pilih --output lain)",
            parsed.output.display()
        );
        return ExitCode::from(2);
    }
    let media = match probe_vod(&parsed.vod) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let (win_a, win_b) = parsed.window;
    if win_b > media.duration_s + 1e-3 {
        eprintln!(
            "error: jendela akhir {win_b} melebihi durasi VOD {:.3} dtk",
            media.duration_s
        );
        return ExitCode::from(2);
    }
    let vtt_text = match std::fs::read_to_string(&parsed.vtt) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: gagal membaca {}: {e}", parsed.vtt.display());
            return ExitCode::from(2);
        }
    };
    let all_cues = match parse_vtt(&vtt_text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: VTT tidak bisa di-parse: {e}");
            return ExitCode::from(2);
        }
    };
    let cues = cues_in_window(&all_cues, win_a, win_b);
    if cues.is_empty() {
        eprintln!(
            "error: tidak ada cue VTT di jendela {win_a}..{win_b} (VTT punya {} cue di luar jendela — cek: jendela + VTT harus satu timeline)",
            all_cues.len()
        );
        return ExitCode::from(2);
    }
    // --- Slug + judul ---
    let slug = parsed.clip.clone().unwrap_or_else(|| {
        parsed
            .output
            .parent()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty() && s != ".")
            .unwrap_or_else(|| "klip".to_string())
    });
    let title = parsed.title.clone().unwrap_or_else(|| slug.clone());

    // --- Word-track JSON (interpolasi — DITANDAI belum terukur) ---
    let words_file_name = format!("{slug}_words.captions.json");
    let out_dir = parsed
        .output
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let media_dir = out_dir.join("media");
    if let Err(e) = std::fs::create_dir_all(&media_dir) {
        eprintln!("error: gagal membuat {}: {e}", media_dir.display());
        return ExitCode::from(2);
    }
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("error: gagal membuat {}: {e}", out_dir.display());
        return ExitCode::from(2);
    }
    let word_cues: Vec<serde_json::Value> = cues
        .iter()
        .map(|c| {
            let words = cue_to_words(c);
            serde_json::json!({
                "start": (c.start * 10000.0).round() / 10000.0,
                "end": (c.end * 10000.0).round() / 10000.0,
                "words": words.iter().map(|w| serde_json::json!({
                    "text": w.text,
                    "start": (w.start * 10000.0).round() / 10000.0,
                    "end": (w.end * 10000.0).round() / 10000.0,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let captions_path = media_dir.join(&words_file_name);
    if let Err(e) = std::fs::write(
        &captions_path,
        serde_json::to_string_pretty(&serde_json::json!({ "cues": word_cues })).unwrap(),
    ) {
        eprintln!("error: gagal menulis {}: {e}", captions_path.display());
        return ExitCode::from(2);
    }

    // --- clip.json draf ---
    let vod_basename = parsed
        .vod
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "vod.mp4".to_string());
    let draft = build_draft_spec(&slug, &title, &media, parsed.window, &cues, &vod_basename);
    if let Err(e) = std::fs::write(
        &parsed.output,
        serde_json::to_string_pretty(&draft).unwrap(),
    ) {
        eprintln!("error: gagal menulis {}: {e}", parsed.output.display());
        return ExitCode::from(2);
    }

    // --- Kandidat scene + metadata (sidecar — BUKAN di clip.json, yang
    // deny_unknown_fields) ---
    let candidates = scene_candidates_from_cues(&cues);
    let scenedetect_available = Command::new("python3")
        .args(["-c", "import scenedetect"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let sidecar = serde_json::json!({
        "clip": slug,
        "window": [win_a, win_b],
        "vod": parsed.vod.to_string_lossy(),
        "vod_duration_s": (media.duration_s * 1000.0).round() / 1000.0,
        "fps": media.fps,
        "vod_size": [media.width, media.height],
        "audio_streams": media.audio_streams,
        "audio_warning": media.audio_warning,
        "cues_in_window": cues.len(),
        "cues_total_vtt": all_cues.len(),
        "scene_candidates": candidates,
        "scene_detector": if scenedetect_available { "pyscene-detect (tersedia — jalankan terpisah bila mau kandidat otomatis)" } else { "tidak tersedia — kandidat di atas MANUAL dari awal cue VTT (roadmap §9.1: pengusul saja, bukan keputusan)" },
        "checklist_media_dir": [
            format!("salin {vod_basename} ke {}", media_dir.display()),
            "Kanit-Black.ttf (font caption)".to_string(),
            "outro_1080p60.mp4 (outro 4 dtk)".to_string(),
            "watermark_kacaunk.png + watermark_resmi.png".to_string(),
            "grain.png".to_string(),
        ],
    });
    let sidecar_path = out_dir.join(format!("{slug}.candidates.json"));
    if let Err(e) = std::fs::write(
        &sidecar_path,
        serde_json::to_string_pretty(&sidecar).unwrap(),
    ) {
        eprintln!("error: gagal menulis {}: {e}", sidecar_path.display());
        return ExitCode::from(2);
    }

    // --- Bukti diri: draf HARUS ditolak validator (TODO_MEASURE) ---
    let self_check = clipvid_spec::ClipSpec::load(&parsed.output)
        .map(|s| s.todo_measure.len())
        .unwrap_or(0);

    println!("\n[clip init] draf ditulis: {}", parsed.output.display());
    println!(
        "[clip init] VOD: {} ({:.1} dtk, {:.0} fps, {}x{}, {} stream audio)",
        parsed.vod.display(),
        media.duration_s,
        media.fps,
        media.width,
        media.height,
        media.audio_streams
    );
    if let Some(w) = &media.audio_warning {
        println!("[clip init] PERINGATAN: {w}");
    }
    println!(
        "[clip init] jendela {win_a}..{win_b} ({:.1} dtk) → {} frame + outro 240f = {} frame total; {} cue VTT ({} kata terinterpolasi)",
        win_b - win_a,
        ((win_b - win_a) * media.fps).round() as usize,
        (((win_b - win_a) * media.fps).round() as usize) + 240,
        cues.len(),
        cues.iter()
            .map(|c| c.text.split_whitespace().count())
            .sum::<usize>()
    );
    println!(
        "[clip init] word-track: {} | kandidat scene: {} (manual, dari awal cue VTT) | sidecar: {}",
        captions_path.display(),
        candidates.len(),
        sidecar_path.display()
    );
    println!(
        "[clip init] TODO_MEASURE: {self_check} field belum diukur — render final DITOLAK validator sampai daftar ini kosong (cek: `clip --spec {} inspect`)",
        parsed.output.display()
    );
    for t in TODO_MEASURE_DEFAULT {
        println!("  - {t}");
    }
    println!("[clip init] Checklist media dir: {}", media_dir.display());
    println!(
        "[clip init]   salin {vod_basename} + Kanit-Black.ttf + outro_1080p60.mp4 + watermark_kacaunk.png + watermark_resmi.png + grain.png ke media dir itu."
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_VTT: &str = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHalo <b>dunia</b>, ini tes.\n\n00:00:05.000 --> 00:00:06.000\nBaris kedua\nlanjutan baris.\n\nNOTE ini komentar\n\n00:01:10.250 --> 00:01:12.000\nAkhir.\n";

    #[test]
    fn vtt_timestamp_forms() {
        assert!((parse_vtt_timestamp("00:00:01.000").unwrap() - 1.0).abs() < 1e-9);
        assert!((parse_vtt_timestamp("01:02:03.500").unwrap() - 3723.5).abs() < 1e-9);
        assert!((parse_vtt_timestamp("02:03.250").unwrap() - 123.25).abs() < 1e-9);
        assert!(parse_vtt_timestamp("bukan-waktu").is_none());
        assert!(parse_vtt_timestamp("00:61:00.000").is_none());
    }

    #[test]
    fn vtt_parses_cues_ids_tags_multiline() {
        let cues = parse_vtt(SAMPLE_VTT).expect("VTT contoh harus ter-parse");
        assert_eq!(cues.len(), 3);
        assert!((cues[0].start - 1.0).abs() < 1e-9);
        assert!((cues[0].end - 3.5).abs() < 1e-9);
        // Tag <b> dibuang; teks digabung.
        assert_eq!(cues[0].text, "Halo dunia, ini tes.");
        assert_eq!(cues[1].text, "Baris kedua lanjutan baris.");
        assert!((cues[2].start - 70.25).abs() < 1e-9);
    }

    #[test]
    fn vtt_parses_yt_dlp_space_line() {
        // VTT yt-dlp: tiap cue punya baris payload " " (spasi) — baris
        // "teks sebelumnya" yang kosong — di antara baris waktu dan teks.
        // Baris itu BUKAN pemisah blok; parser lama memperlakukannya sebagai
        // pemisah dan gagal pada VTT VOD #8 asli (7 Des 2026).
        let text = "WEBVTT\nKind: captions\nLanguage: id\n\n00:00:00.960 --> 00:00:03.590\n \nSelamat<00:00:01.400><c> malam</c> teman-teman.\n\n00:00:03.590 --> 00:00:03.600\nSelamat malam teman-teman.\n \n\n00:00:03.600 --> 00:00:06.230\nSelamat malam teman-teman.\nBalik<00:00:03.919><c> lagi</c> bersama aku.\n";
        let cues = parse_vtt(text).expect("VTT yt-dlp harus ter-parse");
        assert_eq!(cues.len(), 3);
        assert_eq!(cues[0].text, "Selamat malam teman-teman.");
        assert_eq!(cues[1].text, "Selamat malam teman-teman.");
        assert_eq!(
            cues[2].text,
            "Selamat malam teman-teman. Balik lagi bersama aku."
        );
        assert!((cues[2].start - 3.6).abs() < 1e-9);
    }

    #[test]
    fn vtt_rejects_non_webvtt_and_empty() {
        assert!(parse_vtt("bukan vtt").is_err());
        assert!(parse_vtt("WEBVTT\n\n").is_err());
    }

    #[test]
    fn window_parse_and_validation() {
        assert_eq!(parse_window("161.733..207.0").unwrap(), (161.733, 207.0));
        assert_eq!(parse_window("0..103").unwrap(), (0.0, 103.0));
        assert!(parse_window("207..161").is_err());
        assert!(parse_window("-1..5").is_err());
        assert!(parse_window("161").is_err());
        assert!(parse_window("a..b").is_err());
    }

    #[test]
    fn cues_clipped_to_window() {
        let cues = vec![
            VttCue {
                start: 0.0,
                end: 5.0,
                text: "sebelum".into(),
            },
            VttCue {
                start: 8.0,
                end: 12.0,
                text: "dalam".into(),
            },
            VttCue {
                start: 21.0,
                end: 25.0,
                text: "lewat".into(),
            },
        ];
        let got = cues_in_window(&cues, 10.0, 20.0);
        assert_eq!(got.len(), 1);
        assert!((got[0].start - 0.0).abs() < 1e-9); // 10-10
        assert!((got[0].end - 2.0).abs() < 1e-9); // 12-10
        assert_eq!(got[0].text, "dalam");
    }

    #[test]
    fn words_interpolated_evenly_inside_cue() {
        let cue = VttCue {
            start: 10.0,
            end: 13.0,
            text: "satu dua tiga".into(),
        };
        let words = cue_to_words(&cue);
        assert_eq!(words.len(), 3);
        assert!((words[0].start - 10.0).abs() < 1e-9);
        assert!((words[0].end - 11.0).abs() < 1e-9);
        assert!((words[2].start - 12.0).abs() < 1e-9);
        assert!((words[2].end - 13.0).abs() < 1e-9);
        // Berurutan, tidak tumpang tindih, di dalam cue.
        for w in words.windows(2) {
            assert!(w[1].start >= w[0].end - 1e-9);
        }
    }

    #[test]
    fn ffprobe_json_parses_and_warns_dual_audio() {
        let text = r#"{"format": {"duration": "103.000000"}, "streams": [
            {"codec_type": "video", "r_frame_rate": "60/1", "width": 1920, "height": 1080},
            {"codec_type": "audio"}, {"codec_type": "audio"}
        ]}"#;
        let m = parse_ffprobe_json(text).expect("ffprobe JSON contoh harus ter-parse");
        assert!((m.duration_s - 103.0).abs() < 1e-9);
        assert!((m.fps - 60.0).abs() < 1e-9);
        assert_eq!((m.width, m.height), (1920, 1080));
        assert_eq!(m.audio_streams, 2);
        assert!(m.audio_warning.is_some(), "dual audio harus diperingatkan");
    }

    #[test]
    fn draft_spec_math_and_todo_measure() {
        let media = MediaInfo {
            duration_s: 200.0,
            fps: 60.0,
            width: 1920,
            height: 1080,
            audio_streams: 1,
            audio_warning: None,
        };
        let cues = vec![
            VttCue {
                start: 0.5,
                end: 2.0,
                text: "halo dunia".into(),
            },
            VttCue {
                start: 40.0,
                end: 44.0,
                text: "akhir".into(),
            },
        ];
        let draft = build_draft_spec("uji", "Uji", &media, (10.0, 55.0), &cues, "vod.mp4");
        // 45 dtk × 60fps = 2700f + outro 240 = 2940.
        assert_eq!(draft["total_frames"], 2940);
        assert_eq!(draft["segments"][0]["frames"], 2700);
        assert_eq!(
            draft["segments"][0]["clip_window"],
            serde_json::json!([10.0, 55.0])
        );
        assert_eq!(
            draft["segments"][0]["voice_window"],
            serde_json::json!([0.5, 44.0])
        );
        assert_eq!(draft["vod"], "vod.mp4");
        // Semua yang tak boleh ditebak masuk todo_measure.
        let todo = draft["todo_measure"]
            .as_array()
            .expect("todo_measure harus array");
        assert_eq!(todo.len(), TODO_MEASURE_DEFAULT.len());
        let joined = todo
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        for must in [
            "sfx.frame",
            "captions.hero_words",
            "master_gain_db",
            "vfx.anchor",
            "thumbnail",
            "facecam.display",
            "gameplay.display",
            "captions.word_timing",
        ] {
            assert!(
                joined.contains(must),
                "todo_measure harus memuat {must}: {joined}"
            );
        }
        // Draf harus bisa di-parse kembali sebagai ClipSpec (field dikenal).
        let spec: clipvid_spec::ClipSpec =
            serde_json::from_value(draft).expect("draf harus parse sebagai ClipSpec");
        assert_eq!(spec.todo_measure.len(), TODO_MEASURE_DEFAULT.len());
    }

    #[test]
    fn init_args_require_all_inputs() {
        let err = parse_init_args(&[]).unwrap_err();
        assert!(
            err.contains("--vod"),
            "tanpa --vod harus error jelas: {err}"
        );
    }
}

//! Fase 5a — pembungkus Rust (`clip gates` + `clip thumbnail`).
//! Fase 5b — `clip gates --gates-native G6,G3,...`: gerbang yang disebut
//! jalan NATIVE di Rust (src/gates/), sisanya tetap fallback Python via
//! subprocess 5a; laporan digabung jadi satu gates_report.json/.md.
//! Default TANPA --gates-native = perilaku 5a (semua Python) — tidak
//! berubah. Native stage 3: SEMUA 11 gerbang (lihat gates/mod.rs). Tanpa --gates-native = perilaku 5a (semua Python); dengan --gates-native semua 11, run_gates.py TIDAK dipanggil sama sekali (tidak ada decode Python).
//!
//! BUKAN port native: kedua perintah memanggil KODE PYTHON YANG SAMA
//! PERSIS via subprocess, lalu memvalidasi outputnya. Karena kode
//! penghitungnya sama, angka/md5 harus IDENTIK dengan menjalankan script
//! Python langsung (keputusan Boss 5 Des 13:32 WIB, Q2: "usahakan sama
//! persis" — untuk 5a terpenuhi by construction).
//!
//! Yang TIDAK dibangun di sini (keputusan Boss Q6): `clip upload` /
//! `clip drive-save` — upload + Drive DI LUAR ClipVid, tetap kerjaan
//! worker via jalur Python/CLI. Fase 5d DIBATALKAN sebagai bagian ClipVid.
//!
//! Desain:
//! - `clip gates --spec <gates-spec.json> [--out <dir>] [--gates G1,G2]`
//!   → `python3 <fase2-gates>/run_gates.py --spec … --out …`; teruskan
//!   exit code yang sama; baca `gates_report.json`; cetak ringkasan.
//! - `clip thumbnail --spec <thumbnail.json>` → preflight (venv + model
//!   + semua aset + md5 aset HD) → builder Python per format → validasi
//!   output (file ada, dimensi PNG benar, md5 = expected_md5).
//!
//! Tahap upscale di `clip thumbnail` adalah PINNED ARTIFACT, bukan
//! re-eksekusi — lihat `ThumbnailSpec.upscale.mode`: GFPGAN PyTorch
//! TIDAK deterministik (2 run → PSNR 54,80 dB antar-run, temuan RE 5 Des)
//! dan trim HD→trim440 tidak punya skrip; menjalankan ulang upscale akan
//! MERUSAK md5-identik yang jadi gerbang GO 5a. Wrapper memverifikasi
//! venv + model tetap ada (fail-fast bila hilang) dan aset HD yang sudah
//! tervalidasi dipakai ulang dengan md5 tercatat.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

use serde::Deserialize;

use clipvid_gates::report::py_round;
use clipvid_gates::runner as native_runner;
use clipvid_gates::spec::GatesSpec;
use clipvid_gates::{NATIVE_GATES, is_native};

/// Urutan gerbang kanonik (ALL_GATES di run_gates.py).
const ALL_GATES: &[&str] = &[
    "G1", "G2", "G3", "G4", "G5", "G6", "G6b", "G7", "G8", "G9", "G10",
];

// ---------------------------------------------------------------------------
// Util umum
// ---------------------------------------------------------------------------

/// Jalankan perintah, teruskan stdout/stderr ke terminal pemanggil.
/// Mengembalikan exit code proses (atau Err bila gagal di-spawn).
fn run_inherit(cmd: &mut Command, what: &str) -> Result<i32, String> {
    let status = cmd
        .status()
        .map_err(|e| format!("gagal menjalankan {what}: {e}"))?;
    Ok(status.code().unwrap_or(-1))
}

/// md5 file lewat `md5sum` (coreutils — selalu ada di VM ini).
/// Rust std tidak punya md5; menambah crate hanya untuk ini tidak sepadan.
fn md5_of(path: &Path) -> Result<String, String> {
    let out = Command::new("md5sum")
        .arg(path)
        .output()
        .map_err(|e| format!("gagal menjalankan md5sum: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "md5sum gagal untuk {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.split_whitespace()
        .next()
        .map(|x| x.to_string())
        .ok_or_else(|| format!("md5sum: output tak terduga untuk {}", path.display()))
}

/// Baca dimensi PNG dari header IHDR (tanpa dependensi eksternal).
fn png_dimensions(path: &Path) -> Result<(u32, u32), String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("gagal membaca {}: {e}", path.display()))?;
    if bytes.len() < 33 {
        return Err(format!("{}: terlalu kecil untuk PNG", path.display()));
    }
    if &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(format!("{}: bukan file PNG", path.display()));
    }
    if &bytes[12..16] != b"IHDR" {
        return Err(format!("{}: chunk pertama bukan IHDR", path.display()));
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Ok((w, h))
}

fn file_exists(path: &Path) -> bool {
    path.is_file()
}

/// Hapus field volatil (`elapsed_s`) dari nilai JSON, rekursif — supaya
/// dua laporan gates bisa dibandingkan secara kanonik (md5-identik setelah
/// field waktu dibuang). Waktu jalan memang beda tiap run; yang harus
/// identik adalah verdict + angka tiap gerbang.
fn strip_volatile(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(map) => {
            map.remove("elapsed_s");
            // Margin + band adalah metadata TURUNAN dari angka yang
            // sama (audit §7.2) — baseline Python lama tidak punya
            // field ini; bandingkan pengukurannya, bukan turunannya.
            map.remove("margin");
            map.remove("margin_band");
            for (_, val) in map.iter_mut() {
                strip_volatile(val);
            }
        }
        serde_json::Value::Array(arr) => {
            for val in arr.iter_mut() {
                strip_volatile(val);
            }
        }
        _ => {}
    }
}

/// Normalisasi nama outdir di semua string JSON (evidence G9 berisi path
/// `work/<nama-run>/frames/...` — nama run beda tiap outdir, bukan beda
/// angka). Ganti dengan placeholder `<OUTDIR>`.
fn normalize_outdir(v: &mut serde_json::Value, tag: &str) {
    match v {
        serde_json::Value::String(s) => {
            if s.contains(tag) {
                *s = s.replace(tag, "<OUTDIR>");
                // Path evidence G9 relatif terhadap cwd saat run (work/…
                // vs results/… vs absolut) — yang bermakna hanya ekor
                // "<OUTDIR>/frames/…", bukan prefix cwd-nya.
                if let Some(pos) = s.find("<OUTDIR>") {
                    *s = s[pos..].to_string();
                }
            }
        }
        serde_json::Value::Object(map) => {
            for (_, val) in map.iter_mut() {
                normalize_outdir(val, tag);
            }
        }
        serde_json::Value::Array(arr) => {
            for val in arr.iter_mut() {
                normalize_outdir(val, tag);
            }
        }
        _ => {}
    }
}

fn outdir_tag(path: &Path) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Bandingkan dua gates_report.json secara kanonik (setelah buang
/// `elapsed_s`). Mengembalikan Ok(true) bila identik, Ok(false) + daftar
/// gerbang yang berbeda bila tidak.
pub fn reports_match(a_path: &Path, b_path: &Path) -> Result<(bool, Vec<String>), String> {
    let a_raw = std::fs::read_to_string(a_path)
        .map_err(|e| format!("gagal membaca {}: {e}", a_path.display()))?;
    let b_raw = std::fs::read_to_string(b_path)
        .map_err(|e| format!("gagal membaca {}: {e}", b_path.display()))?;
    let mut a: serde_json::Value =
        serde_json::from_str(&a_raw).map_err(|e| format!("JSON rusak {a_path:?}: {e}"))?;
    let mut b: serde_json::Value =
        serde_json::from_str(&b_raw).map_err(|e| format!("JSON rusak {b_path:?}: {e}"))?;
    strip_volatile(&mut a);
    strip_volatile(&mut b);
    let tag_a = outdir_tag(a_path);
    let tag_b = outdir_tag(b_path);
    if !tag_a.is_empty() {
        normalize_outdir(&mut a, &tag_a);
    }
    if !tag_b.is_empty() {
        normalize_outdir(&mut b, &tag_b);
    }
    if a == b {
        return Ok((true, vec![]));
    }
    // Cari gerbang mana yang berbeda (untuk pesan error yang berguna).
    let mut diffs = vec![];
    let a_res = a
        .get("results")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let b_res = b
        .get("results")
        .and_then(|r| r.as_array())
        .cloned()
        .unwrap_or_default();
    let mut b_by_id: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for r in &b_res {
        if let Some(id) = r.get("id").and_then(|x| x.as_str()) {
            b_by_id.insert(id.to_string(), r.clone());
        }
    }
    for r in &a_res {
        let id = r
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("?")
            .to_string();
        match b_by_id.get(&id) {
            Some(br) if br == r => {}
            Some(_) => diffs.push(format!("{id}: isi berbeda")),
            None => diffs.push(format!("{id}: hilang di laporan B")),
        }
    }
    if a.get("verdict") != b.get("verdict") {
        diffs.push(format!(
            "verdict: {:?} vs {:?}",
            a.get("verdict"),
            b.get("verdict")
        ));
    }
    if a.get("render_md5") != b.get("render_md5") {
        diffs.push("render_md5 berbeda".to_string());
    }
    Ok((false, diffs))
}

// ---------------------------------------------------------------------------
// `clip gates`
// ---------------------------------------------------------------------------

const GATES_DIR_DEFAULT: &str = "/home/hatch/workspace/motion-klip/super-engine-rust/fase2-gates";

fn gates_usage() -> &'static str {
    "Pakai: clip gates --spec <gates-spec.json> [--out <dir>] [--gates G1,G2] [--gates-dir <dir>] [--gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10]\n\n  Memanggil fase2-gates/run_gates.py via subprocess, meneruskan exit\n  code yang sama, lalu mencetak ringkasan dari gates_report.json.\n  --out default: <fase2-gates>/results/<nama-spec>-<waktu> (sama seperti\n  run_gates.py langsung). --gates-dir default: $CLIPVID_GATES_DIR atau\n  /home/hatch/workspace/motion-klip/super-engine-rust/fase2-gates.\n  --gates-native (Fase 5b): gerbang yang jalan NATIVE di Rust; yang\n  tidak disebut tetap fallback Python. Tanpa flag ini = perilaku 5a\n  (semua Python). Gerbang native stage 3: SEMUA 11 (G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10)."
}

#[derive(Debug)]
struct GatesArgs {
    spec: PathBuf,
    out: Option<PathBuf>,
    gates: Option<String>,
    gates_dir: PathBuf,
    gates_native: Option<String>,
}

fn parse_gates_args(args: &[String]) -> Result<GatesArgs, String> {
    let mut spec: Option<String> = None;
    let mut out: Option<String> = None;
    let mut gates: Option<String> = None;
    let mut gates_dir: Option<String> = None;
    let mut gates_native: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            "--out" => {
                i += 1;
                out = Some(args.get(i).cloned().ok_or("--out butuh nilai")?);
            }
            "--gates" => {
                i += 1;
                gates = Some(args.get(i).cloned().ok_or("--gates butuh nilai")?);
            }
            "--gates-native" => {
                i += 1;
                gates_native = Some(args.get(i).cloned().ok_or("--gates-native butuh nilai")?);
            }
            "--gates-dir" => {
                i += 1;
                gates_dir = Some(args.get(i).cloned().ok_or("--gates-dir butuh nilai")?);
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    let spec = spec.ok_or("--spec wajib diisi (path ke gates spec JSON)")?;
    let dir = gates_dir
        .or_else(|| std::env::var("CLIPVID_GATES_DIR").ok())
        .unwrap_or_else(|| GATES_DIR_DEFAULT.to_string());
    Ok(GatesArgs {
        spec: PathBuf::from(spec),
        out: out.map(PathBuf::from),
        gates,
        gates_dir: PathBuf::from(dir),
        gates_native,
    })
}

/// `clip migrate <clip.json> [--force]` (roadmap §9.7, schema v2).
///
/// Baca clip.json v1 → hasilkan v2 (stamp `schema: 2` + `$schema`
/// kanonis) → tampilkan diff tingkat field → tulis HANYA dengan
/// `--force` atau konfirmasi interaktif `y`. Tanpa keduanya, file
/// TIDAK diubah. Render-identik: v1 tanpa `speed` ≡ v2 hasil migrate
/// (`speed` default 1.0), jadi migrate aman untuk spec produksi.
pub fn run_migrate(args: &[String]) -> ExitCode {
    const USAGE: &str = "Pakai: clip migrate <clip.json> [--force]\n\n  Menaikkan clip.json v1 ke v2 (schema: 2 + $schema kanonis). \
Menampilkan diff dulu; menulis file HANYA dengan --force atau bila \
Anda menjawab y pada prompt konfirmasi. Tanpa konfirmasi, file tidak \
diubah. File yang sudah v2 dilaporkan tanpa perubahan; versi > 2 ditolak.";
    let mut file: Option<String> = None;
    let mut force = false;
    for a in args {
        match a.as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--force" => force = true,
            _ if a.starts_with('-') => {
                eprintln!("error: flag tidak dikenal: {a}\n{USAGE}");
                return ExitCode::from(2);
            }
            _ if file.is_none() => file = Some(a.clone()),
            _ => {
                eprintln!("error: hanya satu file yang bisa di-migrate\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(file) = file else {
        eprintln!("error: file clip.json wajib diisi\n{USAGE}");
        return ExitCode::from(2);
    };
    let path = Path::new(&file);
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: gagal membaca {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let m = match clipvid_spec::migrate::migrate_spec_text(&text) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: migrate gagal: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "migrate: {} (schema v{} -> v{})",
        path.display(),
        m.old_version,
        clipvid_spec::SCHEMA_VERSION
    );
    for line in &m.diff {
        println!("  {line}");
    }
    if m.already_current {
        println!("tidak ada perubahan — file sudah v2.");
        return ExitCode::SUCCESS;
    }
    if !force {
        use std::io::Write;
        print!("Tulis perubahan ke {}? [y/N]: ", path.display());
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        match std::io::stdin().read_line(&mut answer) {
            Ok(_) => {
                let a = answer.trim().to_ascii_lowercase();
                if a != "y" && a != "yes" {
                    println!(
                        "dibatalkan — file tidak diubah (pakai --force untuk menulis tanpa konfirmasi)."
                    );
                    return ExitCode::SUCCESS;
                }
            }
            Err(e) => {
                eprintln!("error: gagal membaca konfirmasi: {e} — file tidak diubah.");
                return ExitCode::FAILURE;
            }
        }
    }
    match std::fs::write(path, &m.new_text) {
        Ok(()) => {
            println!(
                "ditulis: {} (schema v{} -> v2)",
                path.display(),
                m.old_version
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: gagal menulis {}: {e}", path.display());
            ExitCode::FAILURE
        }
    }
}

pub fn run_gates(args: &[String]) -> ExitCode {
    let t_wrap0 = Instant::now();
    let parsed = match parse_gates_args(args) {
        Ok(a) => a,
        Err(e) if e == "__HELP__" => {
            print!("{}", gates_usage());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n{}", gates_usage());
            return ExitCode::from(2);
        }
    };

    // --- Preflight (fail-fast, SEBELUM kerja) ---
    let runner = parsed.gates_dir.join("run_gates.py");
    // run_gates.py hanya wajib bila ada gerbang yang jalan via Python:
    // tanpa --gates-native semua gerbang Python; dengan flag itu, hanya
    // bila masih ada sisa gerbang Python (dicek lagi di jalur hybrid).
    if parsed.gates_native.is_none() && !file_exists(&runner) {
        eprintln!(
            "error: run_gates.py tidak ditemukan: {} (periksa --gates-dir / CLIPVID_GATES_DIR)",
            runner.display()
        );
        return ExitCode::from(2);
    }
    if !file_exists(&parsed.spec) {
        eprintln!(
            "error: gates spec tidak ditemukan: {}",
            parsed.spec.display()
        );
        return ExitCode::from(2);
    }
    let spec_text = match std::fs::read_to_string(&parsed.spec) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: gagal membaca spec {}: {e}", parsed.spec.display());
            return ExitCode::from(2);
        }
    };
    let spec_json: serde_json::Value = match serde_json::from_str(&spec_text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!(
                "error: spec bukan JSON valid {}: {e}",
                parsed.spec.display()
            );
            return ExitCode::from(2);
        }
    };
    let render = spec_json
        .get("render")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();
    if render.is_empty() || !file_exists(Path::new(&render)) {
        eprintln!("error: render tidak ditemukan: {render} (field `render` di spec)");
        return ExitCode::from(2);
    }
    let outdir = match &parsed.out {
        Some(o) => o.clone(),
        None => {
            let stem = parsed
                .spec
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "gates".to_string());
            let ts = std::process::Command::new("date")
                .arg("+%Y%m%d-%H%M%S")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            parsed
                .gates_dir
                .join("results")
                .join(format!("{stem}-{ts}"))
        }
    };
    if let Err(e) = std::fs::create_dir_all(&outdir) {
        eprintln!("error: gagal membuat outdir {}: {e}", outdir.display());
        return ExitCode::from(2);
    }

    // --- Fase 5b: jalur hybrid (native + Python) bila --gates-native ada ---
    if let Some(native_list) = &parsed.gates_native {
        return run_gates_hybrid(&parsed, &spec_json, native_list, &outdir, t_wrap0);
    }

    // --- Subprocess (kode Python yang sama persis) ---
    let mut cmd = Command::new("python3");
    cmd.arg(&runner)
        .arg("--spec")
        .arg(&parsed.spec)
        .arg("--out")
        .arg(&outdir);
    if let Some(g) = &parsed.gates {
        cmd.arg("--gates").arg(g);
    }
    let pre_spawn = t_wrap0.elapsed();
    let t_py0 = Instant::now();
    let code = match run_inherit(&mut cmd, "run_gates.py") {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if code < 0 {
        eprintln!("[clip gates] run_gates.py mati oleh sinyal (exit code {code})");
        return ExitCode::FAILURE;
    }
    let py_elapsed = t_py0.elapsed();
    let t_wrap1 = Instant::now();

    // --- Baca laporan + ringkasan (bagian dari overhead wrapper) ---
    let report_path = outdir.join("gates_report.json");
    if file_exists(&report_path) {
        match std::fs::read_to_string(&report_path) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(rep) => {
                    let verdict = rep.get("verdict").and_then(|v| v.as_str()).unwrap_or("?");
                    let np = rep.get("gates_pass").and_then(|v| v.as_u64()).unwrap_or(0);
                    let nt = rep.get("gates_total").and_then(|v| v.as_u64()).unwrap_or(0);
                    let md5 = rep
                        .get("render_md5")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?");
                    let spec_md5 = spec_json
                        .get("render_md5")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    println!(
                        "\n[clip gates] VERDIK: {verdict} — {np}/{nt} PASS (render md5 {md5})"
                    );
                    if !spec_md5.is_empty() && spec_md5 != md5 {
                        println!(
                            "[clip gates] PERINGATAN: md5 render {md5} != md5 spec {spec_md5}"
                        );
                    }
                    if let Some(results) = rep.get("results").and_then(|r| r.as_array()) {
                        for r in results {
                            let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("?");
                            let st = r.get("status").and_then(|v| v.as_str()).unwrap_or("?");
                            let sum = r.get("summary").and_then(|v| v.as_str()).unwrap_or("");
                            println!("[{st}] {id} — {sum}");
                        }
                    }
                    println!("[clip gates] Laporan: {}", report_path.display());
                }
                Err(e) => {
                    eprintln!("[clip gates] peringatan: gates_report.json rusak: {e}");
                }
            },
            Err(e) => {
                eprintln!("[clip gates] peringatan: gagal membaca laporan: {e}");
            }
        }
    } else {
        eprintln!(
            "[clip gates] peringatan: gates_report.json tidak ada di {} (python exit {code})",
            outdir.display()
        );
    }
    let post_wait = t_wrap1.elapsed();
    let overhead = pre_spawn + post_wait;
    println!(
        "[clip gates] overhead wrapper: {:.3} dtk (pre-spawn {:.3} + pasca {:.3}) — di luar kerja Python {:.1} dtk",
        overhead.as_secs_f64(),
        pre_spawn.as_secs_f64(),
        post_wait.as_secs_f64(),
        py_elapsed.as_secs_f64()
    );
    ExitCode::from(code.clamp(0, 255) as u8)
}

// ---------------------------------------------------------------------------
// Fase 5b — jalur hybrid `clip gates --gates-native ...`
// ---------------------------------------------------------------------------

/// Jalankan gerbang native (Rust, in-process) + sisanya via Python,
/// lalu gabung jadi SATU gates_report.json/.md (struktur sama seperti
/// run_gates.py: clip, spec, render, render_md5, verdict, gates_pass,
/// gates_total, elapsed_s, results dalam urutan ALL_GATES).
/// Exit 0 bila semua gerbang yang diminta PASS, 1 bila ada FAIL/ERROR
/// (sama seperti run_gates.py), 2 bila argumen/preflight gagal.
fn run_gates_hybrid(
    parsed: &GatesArgs,
    spec_json: &serde_json::Value,
    native_list: &str,
    outdir: &Path,
    t_wrap0: Instant,
) -> ExitCode {
    // --- Bagi gerbang yang diminta: native vs Python ---
    let wanted: Vec<&str> = match &parsed.gates {
        Some(g) => g
            .split(',')
            .map(|s| s.trim())
            .filter(|s| ALL_GATES.contains(s))
            .collect(),
        None => ALL_GATES.to_vec(),
    };
    if wanted.is_empty() {
        eprintln!(
            "error: --gates tidak berisi gerbang yang dikenal (pilih dari G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10)"
        );
        return ExitCode::from(2);
    }
    let mut native_req: Vec<&str> = vec![];
    for g in native_list
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        if !is_native(g) {
            eprintln!(
                "error: --gates-native: {g} belum native di stage 3 (native: {})",
                NATIVE_GATES.join(",")
            );
            return ExitCode::from(2);
        }
        if wanted.contains(&g) && !native_req.contains(&g) {
            native_req.push(g);
        }
    }
    // Urutan kanonik ALL_GATES untuk kedua daftar.
    let native_wanted: Vec<&str> = ALL_GATES
        .iter()
        .copied()
        .filter(|g| native_req.contains(g))
        .collect();
    let python_wanted: Vec<&str> = ALL_GATES
        .iter()
        .copied()
        .filter(|g| wanted.contains(g) && !native_wanted.contains(g))
        .collect();

    let typed = match GatesSpec::load(&parsed.spec) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    // --- 1. Gerbang native (in-process) ---
    let workdir = native_runner::frames_workdir(outdir);
    if let Err(e) = std::fs::create_dir_all(&workdir) {
        eprintln!("error: gagal membuat {}: {e}", workdir.display());
        return ExitCode::from(2);
    }
    let mut native_by_id: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut native_stats = (0usize, 0usize);
    if !native_wanted.is_empty() {
        println!("[clip gates] native (Rust): {}", native_wanted.join(","));
        let t0 = Instant::now();
        let run = native_runner::run_native(&typed, &native_wanted, &workdir);
        native_stats = (run.ffmpeg_invocations, run.frames_extracted);
        for r in &run.results {
            let mark = match r.status.as_str() {
                "PASS" => "PASS",
                "FAIL" => "FAIL",
                _ => "ERROR",
            };
            println!(
                "[{mark}] {} {} — {} ({}s)",
                r.id,
                r.name,
                r.summary,
                r.elapsed_s
                    .map(|e| format!("{e:.1}"))
                    .unwrap_or_else(|| "?".to_string())
            );
            native_by_id.insert(r.id.clone(), r.to_json());
        }
        println!(
            "[clip gates] native: {} invokasi ffmpeg (ekstraksi gabungan {} frame unik + blackdetect/decode-stereo-G3-ebur128-native + decode audio {} file unik, cache band/env/decomp hit {:?}) dalam {:.1} dtk",
            run.ffmpeg_invocations,
            run.frames_extracted,
            run.audio_files_decoded,
            run.audio_cache_hits,
            t0.elapsed().as_secs_f64()
        );
    }

    // --- 2. Sisa gerbang via Python (subprocess 5a) ---
    let mut python_by_id: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut py_elapsed = std::time::Duration::ZERO;
    if !python_wanted.is_empty() {
        let runner = parsed.gates_dir.join("run_gates.py");
        if !file_exists(&runner) {
            eprintln!(
                "error: run_gates.py tidak ditemukan: {} (perlukan untuk gerbang Python: {})",
                runner.display(),
                python_wanted.join(",")
            );
            return ExitCode::from(2);
        }
        println!(
            "[clip gates] python (fallback 5a): {}",
            python_wanted.join(",")
        );
        let mut cmd = Command::new("python3");
        cmd.arg(&runner)
            .arg("--spec")
            .arg(&parsed.spec)
            .arg("--out")
            .arg(outdir)
            .arg("--gates")
            .arg(python_wanted.join(","));
        let t_py0 = Instant::now();
        let code = match run_inherit(&mut cmd, "run_gates.py") {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        };
        py_elapsed = t_py0.elapsed();
        if code < 0 {
            eprintln!("[clip gates] run_gates.py mati oleh sinyal (exit code {code})");
            return ExitCode::FAILURE;
        }
        // run_gates.py menulis gates_report.json (subset Python) ke
        // outdir — dibaca, lalu DITIMPA laporan gabungan di bawah.
        let py_report_path = outdir.join("gates_report.json");
        match std::fs::read_to_string(&py_report_path) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(rep) => {
                    if let Some(results) = rep.get("results").and_then(|r| r.as_array()) {
                        for r in results {
                            if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                                python_by_id.insert(id.to_string(), r.clone());
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[clip gates] peringatan: gates_report.json Python rusak: {e}");
                }
            },
            Err(e) => {
                eprintln!("[clip gates] peringatan: gagal membaca laporan Python: {e}");
            }
        }
    }

    // --- 3. Merge (urutan ALL_GATES) + tulis laporan gabungan ---
    let mut results: Vec<serde_json::Value> = vec![];
    for gid in wanted.iter() {
        if let Some(r) = native_by_id.get(*gid) {
            results.push(r.clone());
        } else if let Some(r) = python_by_id.get(*gid) {
            results.push(r.clone());
        } else {
            results.push(serde_json::json!({
                "id": gid, "name": gid, "status": "ERROR",
                "summary": "exception: gerbang tidak menghasilkan laporan",
                "evidence": {}, "checks": [], "notes": [],
                "elapsed_s": 0.0,
            }));
        }
    }
    let n_pass = results
        .iter()
        .filter(|r| r.get("status").and_then(|s| s.as_str()) == Some("PASS"))
        .count();
    let verdict = if n_pass == results.len() {
        "PASS"
    } else {
        "FAIL"
    };
    let render = typed.render.clone();
    let render_md5 = match md5_of(Path::new(&render)) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("[clip gates] peringatan: md5 render gagal: {e}");
            String::new()
        }
    };
    let spec_md5 = spec_json
        .get("render_md5")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let clip_name = spec_json
        .get("_meta")
        .and_then(|m| m.get("clip"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            parsed
                .spec
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "gates".to_string())
        });
    let spec_abs = std::fs::canonicalize(&parsed.spec)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| parsed.spec.to_string_lossy().to_string());
    let total_elapsed = py_round(t_wrap0.elapsed().as_secs_f64(), 1);
    let report = serde_json::json!({
        "clip": clip_name,
        "spec": spec_abs,
        "render": render,
        "render_md5": render_md5,
        "verdict": verdict,
        "gates_pass": n_pass,
        "gates_total": results.len(),
        "elapsed_s": total_elapsed,
        "results": results,
    });
    let report_path = outdir.join("gates_report.json");
    if let Err(e) = std::fs::write(&report_path, serde_json::to_string_pretty(&report).unwrap()) {
        eprintln!("error: gagal menulis {}: {e}", report_path.display());
        return ExitCode::from(2);
    }
    if let Err(e) = write_gates_report_md(&report, &outdir.join("gates_report.md")) {
        eprintln!("[clip gates] peringatan: gagal menulis gates_report.md: {e}");
    }

    // --- 4. Ringkasan ---
    // Margin band (audit §7.2): hitung gerbang "kritis" supaya Boss dan
    // agen tahu kapan perlu eye-check tambahan — tanpa mengubah ambang.
    let kritis: Vec<String> = report
        .get("results")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|r| r.get("margin_band").and_then(|v| v.as_str()) == Some("kritis"))
                .filter_map(|r| r.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let kritis_s = if kritis.is_empty() {
        String::new()
    } else {
        format!(", {} kritis ({})", kritis.len(), kritis.join(", "))
    };
    println!(
        "\n[clip gates] VERDIK: {verdict} — {n_pass}/{} PASS{kritis_s} (render md5 {render_md5})",
        results.len()
    );
    if !spec_md5.is_empty() && spec_md5 != render_md5 {
        println!("[clip gates] PERINGATAN: md5 render {render_md5} != md5 spec {spec_md5}");
    }
    if let Some(arr) = report.get("results").and_then(|r| r.as_array()) {
        for r in arr {
            let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            let st = r.get("status").and_then(|v| v.as_str()).unwrap_or("?");
            let sum = r.get("summary").and_then(|v| v.as_str()).unwrap_or("");
            let src = if native_by_id.contains_key(id) {
                "native"
            } else {
                "python"
            };
            println!("[{st}] {id} — {sum} [{src}]");
        }
    }
    println!("[clip gates] Laporan: {}", report_path.display());
    println!(
        "[clip gates] native: {} invokasi ffmpeg / {} frame unik; kerja Python {:.1} dtk; total {:.1} dtk",
        native_stats.0,
        native_stats.1,
        py_elapsed.as_secs_f64(),
        total_elapsed
    );
    if verdict == "PASS" {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// Tulis gates_report.md — format SAMA seperti run_gates.py (judul,
/// tabel ringkas, lalu per gerbang + checks + notes). Detail check
/// dicetak sebagai JSON ringkas (Python mencetak repr dict — isinya
/// sama, formatnya sedikit berbeda; yang kanonik adalah .json).
pub(crate) fn write_gates_report_md(report: &serde_json::Value, path: &Path) -> Result<(), String> {
    let clip = report.get("clip").and_then(|v| v.as_str()).unwrap_or("?");
    let verdict = report
        .get("verdict")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let n_pass = report
        .get("gates_pass")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let n_total = report
        .get("gates_total")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let elapsed = report
        .get("elapsed_s")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let render = report.get("render").and_then(|v| v.as_str()).unwrap_or("?");
    let md5 = report
        .get("render_md5")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let mut md = vec![
        format!("# Hasil gates — {clip}"),
        format!("**Verdik: {verdict} ({n_pass}/{n_total} PASS)** — {elapsed} dtk"),
        format!("Render: `{render}` (md5 `{md5}`)"),
        String::new(),
        "| Gerbang | Hasil | Margin | Ringkasan |".to_string(),
        "|---|---|---|---|".to_string(),
    ];
    let empty = vec![];
    let results = report
        .get("results")
        .and_then(|r| r.as_array())
        .unwrap_or(&empty);
    for r in results {
        let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("?");
        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("?");
        let st = r.get("status").and_then(|v| v.as_str()).unwrap_or("?");
        let sum = r.get("summary").and_then(|v| v.as_str()).unwrap_or("");
        // Margin band (audit §7.2): "kritis 0.014" / "aman 0.61" / "—".
        let margin_s = match (
            r.get("margin").and_then(|v| v.as_f64()),
            r.get("margin_band").and_then(|v| v.as_str()),
        ) {
            (Some(m), Some(b)) => format!("{b} {m:.4}"),
            (None, Some(b)) => b.to_string(),
            _ => "—".to_string(),
        };
        md.push(format!("| {id} {name} | **{st}** | {margin_s} | {sum} |"));
    }
    md.push(String::new());
    for r in results {
        let id = r.get("id").and_then(|v| v.as_str()).unwrap_or("?");
        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("?");
        let st = r.get("status").and_then(|v| v.as_str()).unwrap_or("?");
        let sum = r.get("summary").and_then(|v| v.as_str()).unwrap_or("");
        md.push(format!("## {id} {name} — {st}"));
        md.push(sum.to_string());
        if let Some(checks) = r.get("checks").and_then(|c| c.as_array()) {
            for c in checks {
                let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                let ok = c.get("ok");
                let mark = match ok {
                    Some(serde_json::Value::Bool(true)) => "OK",
                    Some(serde_json::Value::Bool(false)) => "FLAG",
                    _ => "—",
                };
                let mut detail = serde_json::Map::new();
                if let Some(obj) = c.as_object() {
                    for (k, v) in obj {
                        if k != "name" && k != "ok" {
                            detail.insert(k.clone(), v.clone());
                        }
                    }
                }
                md.push(format!(
                    "- [{mark}] {cname}: {}",
                    serde_json::Value::Object(detail)
                ));
            }
        }
        if let Some(notes) = r.get("notes").and_then(|n| n.as_array()) {
            for n in notes {
                if let Some(s) = n.as_str() {
                    md.push(format!("> {s}"));
                }
            }
        }
        md.push(String::new());
    }
    std::fs::write(path, md.join("\n")).map_err(|e| format!("{e}"))
}

// ---------------------------------------------------------------------------
// `clip thumbnail`
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// `clip thumbnail`
// ---------------------------------------------------------------------------

fn thumbnail_usage() -> &'static str {
    "Pakai: clip thumbnail --spec <thumbnail.json>\n\n  Dua jalur, dipilih lewat field `upscale.mode` di spec (tanpa flag baru):\n  - \"pinned\" (default): jalur 5a — preflight (venv upscaler + model +\n    semua aset + md5 aset HD) → builder Python per format → validasi\n    output (file ada, dimensi PNG benar, md5 = expected_md5). Tahap\n    upscale TIDAK di-re-run: aset HD di-pin dengan md5 (GFPGAN\n    non-deterministik + trim tanpa skrip — lihat wrapper.rs).\n  - \"native\" (Tahap 5c): pipeline Rust end-to-end via subprocess 4\n    binary native — cutout (u2net_human_seg) → Real-ESRGAN 2x →\n    GFPGAN (upscale=1, fixed-noise) → compositing; intermediate +\n    output di <dir-spec>/work/tahap5/run-native/ + run-report.json.\n    TIDAK ADA proses Python di jalur ini. Binary di\n    $CLIPVID_FASE5C_DIR/target/release (default\n    /home/hatch/workspace/motion-klip/super-engine-rust/fase5c-thumbnail);\n    ORT_DYLIB_PATH di-set ke default bila belum ada di env.\n    TIDAK ada validasi md5 == expected_md5 untuk output native (md5 PNG\n    Rust != PIL by encoder; yang berlaku SSIM/PSNR oleh harness).\n  Exit 0 = semua format lolos validasi; 1 = build/validasi gagal;\n  2 = spec/preflight gagal (fail-fast, sebelum kerja)."
}

/// Satu segmen teks kartu: [teks, warna] — warna "pink" | "black" | "gold".
/// Field dibaca saat validasi struktur; pemakaian nilainya ada di builder
/// Python (bukan di wrapper) — jadi sengaja tidak dibaca di sini.
#[allow(dead_code)]
#[derive(Debug, Deserialize)]
struct CardSeg(String, String);

#[derive(Debug, Deserialize)]
struct UpscaleSpec {
    venv_python: String,
    /// Skrip upscale (dokumentasi jalur pipeline; eksekusi upscale TIDAK
    /// dilakukan wrapper — aset HD di-pin, lihat mode + wrapper.rs header).
    #[allow(dead_code)]
    script: String,
    models: Vec<String>,
    /// Pemilih jalur `clip thumbnail`: "pinned" (jalur Python 5a) atau
    /// "native" (pipeline Rust Tahap 5c). Dibaca `run_thumbnail` untuk
    /// dispatch; nilai lain selain keduanya → exit 2.
    mode: String,
    #[allow(dead_code)]
    source: String,
    #[allow(dead_code)]
    output: String,
}

#[derive(Debug, Deserialize)]
struct FacecamSpec {
    asset_hd: String,
    asset_hd_md5: String,
    #[allow(dead_code)]
    asset_hd_size: Option<[u32; 2]>,
    /// Input mentah langkah 1 jalur native (cutout) — wajib bila
    /// `upscale.mode == "native"`; diabaikan jalur pinned.
    asset_raw: Option<String>,
    /// md5 `asset_raw` — wajib bila mode native (preflight).
    asset_raw_md5: Option<String>,
    /// Model cutout produksi (`u2net_human_seg.onnx`, path absolut) —
    /// wajib bila mode native; diabaikan jalur pinned.
    cutout_model: Option<String>,
    /// md5 `cutout_model` — wajib bila mode native (preflight).
    cutout_model_md5: Option<String>,
    /// Iris baris [0:trim_rows] dari HD 560x520 sebelum compositing —
    /// wajib bila mode native; harus == `asset_hd_size[1]`.
    trim_rows: Option<u64>,
    #[allow(dead_code)]
    pupil_hd: [f64; 2],
    #[allow(dead_code)]
    scale: f64,
    #[allow(dead_code)]
    pupil_canvas: [i64; 2],
    #[allow(dead_code)]
    arc_base: i64,
    #[allow(dead_code)]
    frame: Option<i64>,
    #[allow(dead_code)]
    frame_note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GameplaySpec {
    asset: String,
    #[allow(dead_code)]
    frame: Option<i64>,
    #[allow(dead_code)]
    crop: Option<[u32; 2]>,
    #[allow(dead_code)]
    x_bias: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct CardSpec {
    #[allow(dead_code)]
    lines: Vec<Vec<CardSeg>>,
    #[allow(dead_code)]
    y0: i64,
    #[allow(dead_code)]
    size: Option<[u32; 2]>,
}

#[derive(Debug, Deserialize)]
struct LabelStripSpec {
    #[allow(dead_code)]
    labels: Vec<String>,
    #[allow(dead_code)]
    gold_last: bool,
    #[allow(dead_code)]
    gold_cx: f64,
}

#[derive(Debug, Deserialize)]
struct FormatSpec {
    builder: String,
    output: String,
    size: [u32; 2],
    expected_md5: Option<String>,
    #[allow(dead_code)]
    overrides: Option<BTreeMap<String, serde_json::Value>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThumbnailSpec {
    /// Metadata dokumentasi (asal angka, catatan) — diabaikan saat build.
    #[serde(default)]
    _meta: Option<serde_json::Value>,
    clip: String,
    version: String,
    work_dir: String,
    out_dir: String,
    python: String,
    /// Palet warna / grid / watermark — dipakai binary `thumbnail`
    /// (fase5c), bukan wrapper; wrapper hanya memvalidasi keberadaannya
    /// sebagai JSON (spec Kartu v4 memilikinya; tanpa field ini
    /// `deny_unknown_fields` menolak spec asli).
    #[serde(default)]
    #[allow(dead_code)]
    colors: Option<serde_json::Value>,
    #[serde(default)]
    #[allow(dead_code)]
    grid: Option<serde_json::Value>,
    #[serde(default)]
    #[allow(dead_code)]
    watermark: Option<serde_json::Value>,
    upscale: UpscaleSpec,
    facecam: FacecamSpec,
    gameplay: GameplaySpec,
    /// Kartu + label strip: parameter yang HIDUP di builder Python;
    /// wrapper memvalidasi strukturnya, nilainya dipakai builder.
    #[allow(dead_code)]
    card: CardSpec,
    #[allow(dead_code)]
    label_strip: LabelStripSpec,
    assets: BTreeMap<String, String>,
    formats: BTreeMap<String, FormatSpec>,
}

fn parse_thumbnail_args(args: &[String]) -> Result<PathBuf, String> {
    let mut spec: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Err("__HELP__".to_string()),
            "--spec" => {
                i += 1;
                spec = Some(args.get(i).cloned().ok_or("--spec butuh nilai")?);
            }
            other => return Err(format!("argumen tidak dikenal: {other}")),
        }
        i += 1;
    }
    spec.map(PathBuf::from)
        .ok_or_else(|| "--spec wajib diisi (path ke thumbnail.json)".to_string())
}

pub fn run_thumbnail(args: &[String]) -> ExitCode {
    let t_wrap0 = Instant::now();
    let spec_path = match parse_thumbnail_args(args) {
        Ok(p) => p,
        Err(e) if e == "__HELP__" => {
            print!("{}", thumbnail_usage());
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n{}", thumbnail_usage());
            return ExitCode::from(2);
        }
    };

    // --- 1. Load + validasi spec ---
    let spec_text = match std::fs::read_to_string(&spec_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: gagal membaca spec {}: {e}", spec_path.display());
            return ExitCode::from(2);
        }
    };
    let spec: ThumbnailSpec = match serde_json::from_str(&spec_text) {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "error: thumbnail.json tidak valid {}: {e}",
                spec_path.display()
            );
            return ExitCode::from(2);
        }
    };
    if spec.formats.is_empty() {
        eprintln!("error: thumbnail.json: `formats` kosong — tidak ada yang dibangun");
        return ExitCode::from(2);
    }
    let work_dir = PathBuf::from(&spec.work_dir);
    let out_dir = PathBuf::from(&spec.out_dir);
    println!(
        "[clip thumbnail] {} {} — {} format: {}",
        spec.clip,
        spec.version,
        spec.formats.len(),
        spec.formats.keys().cloned().collect::<Vec<_>>().join(", ")
    );

    // --- Dispatch jalur (SPEC_TAHAP5 §2.2/§3.1): "pinned" = jalur 5a lama,
    // "native" = pipeline Rust Tahap 5c. Nilai lain → exit 2.
    match spec.upscale.mode.as_str() {
        "native" => return run_thumbnail_native(spec, &spec_path),
        "pinned" | "" => {}
        other => {
            eprintln!(
                "error: upscale.mode tidak dikenal: {other:?} — harus \"pinned\" atau \"native\""
            );
            return ExitCode::from(2);
        }
    }

    // --- 2. Preflight (fail-fast, SEBELUM kerja) ---
    let mut missing: Vec<String> = vec![];
    let check_file = |label: &str, p: &Path, missing: &mut Vec<String>| {
        if !file_exists(p) {
            missing.push(format!("{label}: {}", p.display()));
        }
    };
    // Python + venv upscaler (tahap upscale: venv + model harus ada
    // walau upscale di-skip — hilangnya venv harus ketahuan di sini,
    // bukan di tengah build). Probe venv SENGAJA ringan (`--version`,
    // bukan `import torch`): import torch makan ~7 dtk dan hanya relevan
    // bila upscale benar-benar dijalankan — di 5a upscale di-pin (tidak
    // di-run), jadi import berat itu akan menggelembungkan overhead
    // wrapper melewati gerbang <5 dtk tanpa manfaat. Cek import torch
    // penuh menjadi bagian jalur eksekusi upscale (5c), bukan wrapper 5a.
    let venv_py = PathBuf::from(&spec.upscale.venv_python);
    check_file("venv python (upscaler)", &venv_py, &mut missing);
    if file_exists(&venv_py) {
        let probe = Command::new(&venv_py).arg("--version").output();
        match probe {
            Ok(o) if o.status.success() => {}
            Ok(o) => missing.push(format!(
                "venv python tidak bisa dijalankan (--version): {}",
                String::from_utf8_lossy(&o.stderr).trim()
            )),
            Err(e) => missing.push(format!("venv python tidak bisa dijalankan: {e}")),
        }
    }
    let models_dir = venv_py
        .parent()
        .and_then(|b| b.parent())
        .map(|v| v.join("models"));
    if let Some(md) = &models_dir {
        for m in &spec.upscale.models {
            check_file("model upscaler", &md.join(m), &mut missing);
        }
    } else {
        missing.push("tidak bisa menurunkan models/ dari venv_python".to_string());
    }
    // Aset HD (pinned) + md5-nya.
    let face_hd = work_dir.join(&spec.facecam.asset_hd);
    check_file("facecam.asset_hd", &face_hd, &mut missing);
    if file_exists(&face_hd) {
        match md5_of(&face_hd) {
            Ok(m) if m == spec.facecam.asset_hd_md5 => {
                println!("[clip thumbnail] upscale: SKIP — aset HD sudah ada, md5 cocok ({m})");
            }
            Ok(m) => {
                eprintln!(
                    "error: facecam.asset_hd md5 TIDAK COCOK: {} = {m}, spec minta {}.\n\
                     Jangan rebuild diam-diam: GFPGAN non-deterministik + trim HD->trim440\n\
                     tidak punya skrip, jadi hasil upscale ulang tidak akan md5-identik\n\
                     dengan aset yang tervalidasi. Perbaiki asetnya atau update spec\n\
                     (asset_hd_md5) dengan sengaja, lalu jalankan lagi.",
                    face_hd.display(),
                    spec.facecam.asset_hd_md5
                );
                return ExitCode::from(2);
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    // Gameplay + aset bersama + builder per format.
    check_file(
        "gameplay.asset",
        &work_dir.join(&spec.gameplay.asset),
        &mut missing,
    );
    for (name, rel) in &spec.assets {
        check_file(&format!("assets.{name}"), Path::new(rel), &mut missing);
    }
    for (fmt, f) in &spec.formats {
        check_file(
            &format!("formats.{fmt}.builder"),
            &work_dir.join(&f.builder),
            &mut missing,
        );
    }
    // Python sistem untuk builder (numpy + PIL saja, tanpa cv2/torch).
    let py_probe = Command::new(&spec.python)
        .args(["-c", "import numpy, PIL; print('py-ok')"])
        .output();
    match py_probe {
        Ok(o) if o.status.success() => {}
        Ok(o) => missing.push(format!(
            "python sistem ({}) gagal import numpy/PIL: {}",
            spec.python,
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => missing.push(format!("python sistem tidak bisa dijalankan: {e}")),
    }
    if !missing.is_empty() {
        eprintln!("error: preflight GAGAL (fail-fast, belum ada kerja):");
        for m in &missing {
            eprintln!("  - {m}");
        }
        return ExitCode::from(2);
    }
    println!("[clip thumbnail] preflight LOLOS (venv + model + aset + builder ada)");

    // --- 3. Builder per format (subprocess, kode Python yang sama) ---
    let pre_spawn = t_wrap0.elapsed();
    let mut py_total = std::time::Duration::ZERO;
    let mut rows: Vec<(String, String, u64, String, String)> = vec![]; // fmt, output, size, md5, status
    let mut failed = false;
    for (fmt, f) in &spec.formats {
        let builder = work_dir.join(&f.builder);
        let out_path = out_dir.join(&f.output);
        println!("[clip thumbnail] build {fmt}: {} ...", f.builder);
        let t0 = Instant::now();
        let code = run_inherit(
            Command::new(&spec.python)
                .arg(&builder)
                .current_dir(&work_dir),
            &format!("builder {fmt}"),
        );
        let dt = t0.elapsed();
        py_total += dt;
        match code {
            Err(e) => {
                eprintln!("[clip thumbnail] {fmt}: error: {e}");
                failed = true;
                continue;
            }
            Ok(c) if c != 0 => {
                eprintln!("[clip thumbnail] {fmt}: builder exit {c} (lihat output di atas)");
                failed = true;
                continue;
            }
            Ok(_) => {}
        }
        println!(
            "[clip thumbnail] {fmt}: builder selesai {:.1} dtk",
            dt.as_secs_f64()
        );
        // --- 4. Audit output: file ada, dimensi PNG benar, md5 cocok ---
        match validate_thumbnail_output(&out_path, f) {
            Ok((size_b, md5)) => {
                rows.push((fmt.clone(), f.output.clone(), size_b, md5, "OK".to_string()));
            }
            Err(e) => {
                eprintln!("[clip thumbnail] {fmt}: VALIDASI GAGAL: {e}");
                failed = true;
            }
        }
    }
    let post_wait = Instant::now().duration_since(t_wrap0) - pre_spawn - py_total;

    println!("\n[clip thumbnail] Hasil:");
    println!("| format | output | bytes | md5 |");
    println!("|---|---|---|---|");
    for (fmt, out, size_b, md5, st) in &rows {
        println!("| {fmt} | {out} | {size_b} | {md5} | {st} |");
    }
    let overhead = pre_spawn + post_wait;
    println!(
        "[clip thumbnail] overhead wrapper: {:.3} dtk (pre-spawn {:.3} + pasca {:.3}) — di luar kerja Python {:.1} dtk",
        overhead.as_secs_f64(),
        pre_spawn.as_secs_f64(),
        post_wait.as_secs_f64(),
        py_total.as_secs_f64()
    );
    if failed {
        eprintln!("[clip thumbnail] GAGAL — lihat error di atas");
        return ExitCode::from(1);
    }
    println!("[clip thumbnail] SEMUA FORMAT LOLOS validasi");
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------------------
// `clip thumbnail` — jalur native (Tahap 5c, SPEC_TAHAP5 §2.2–§2.5)
// ---------------------------------------------------------------------------

/// Direktori crate fase5c-thumbnail (binary + model ONNX native).
/// Bisa di-override lewat env `CLIPVID_FASE5C_DIR`.
const FASE5C_DIR_DEFAULT: &str =
    "/home/hatch/workspace/motion-klip/super-engine-rust/fase5c-thumbnail";

/// dylib ONNX Runtime yang dipakai semua parity Tahap 1–4.
/// Dipakai bila `ORT_DYLIB_PATH` belum di-set di env (jangan timpa yang sudah ada).
const ORT_DYLIB_DEFAULT: &str = "/home/hatch/workspace/motion-klip/rembg-venv/lib/python3.12/site-packages/onnxruntime/capi/libonnxruntime.so.1.32.0";

/// Direktori models/ thumbnail native di layout workspace:
/// <ws>/crates/clipvid-thumbnail/models (symlink ke fase5c-thumbnail/models).
/// Fallback: <FASE5C_DIR_DEFAULT>/models bila layout tidak terdeteksi.
fn workspace_thumbnail_models_dir() -> PathBuf {
    if let Some(exe) = std::env::current_exe().ok() {
        if let Some(ws) = exe
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
        {
            let m = ws.join("crates/clipvid-thumbnail/models");
            if m.is_dir() {
                return m;
            }
        }
    }
    PathBuf::from(FASE5C_DIR_DEFAULT).join("models")
}

fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Satu langkah pipeline native: jalankan subprocess (stdout/stderr
/// diteruskan), catat perintah + exit code + waktu + md5 output.
/// Mengembalikan `Ok(elapsed)` bila exit 0, `Err(code)` bila gagal.
fn run_native_step(
    cmd_parts: &[String],
    ort_dylib: &str,
    what: &str,
    report_steps: &mut Vec<serde_json::Value>,
    outputs: &[(String, PathBuf)],
) -> Result<std::time::Duration, i32> {
    let t0 = Instant::now();
    let mut cmd = Command::new(&cmd_parts[0]);
    cmd.args(&cmd_parts[1..]);
    cmd.env("ORT_DYLIB_PATH", ort_dylib);
    let code = match run_inherit(&mut cmd, what) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[clip thumbnail] native {what}: error: {e}");
            -1
        }
    };
    let dt = t0.elapsed();
    let mut outs = serde_json::Map::new();
    for (label, p) in outputs {
        match md5_of(p) {
            Ok(m) => {
                outs.insert(label.clone(), serde_json::Value::String(m));
            }
            Err(e) => {
                outs.insert(
                    label.clone(),
                    serde_json::Value::String(format!("(tidak ada: {e})")),
                );
            }
        }
    }
    report_steps.push(serde_json::json!({
        "name": what,
        "cmd": cmd_parts,
        "exit_code": code,
        "elapsed_s": dt.as_secs_f64(),
        "outputs": outs,
    }));
    if code != 0 {
        return Err(code);
    }
    Ok(dt)
}

/// Jalur native `clip thumbnail` (SPEC_TAHAP5 §2.2): subprocess 4 binary
/// Rust — cutout → upscale → GFPGAN → compositing. TIDAK ADA proses Python
/// di jalur ini (tidak ada probe venv/`python` — bukti G5-1).
///
/// Exit: 0 = semua format lolos validasi dimensi; 1 = langkah gagal / wajah
/// != 1 / output tidak valid; 2 = preflight gagal (fail-fast).
fn run_thumbnail_native(spec: ThumbnailSpec, spec_path: &Path) -> ExitCode {
    let t_wrap0 = Instant::now();
    let work_dir = PathBuf::from(&spec.work_dir);
    // Direktori kerja native: <dir-spec>/work/tahap5/run-native/
    // (spec kanonik tinggal di fase5c-thumbnail/, jadi run-dir =
    // fase5c-thumbnail/work/tahap5/run-native/ — SPEC §2.2).
    let spec_dir = spec_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let run_dir = spec_dir.join("work/tahap5/run-native");
    // (CLIPVID_FASE5C_DIR kini dibaca langsung di resolusi bin_dir/models_dir
    // di bawah — tidak ada lagi variabel fase5c_dir.)
    let ort_dylib =
        std::env::var("ORT_DYLIB_PATH").unwrap_or_else(|_| ORT_DYLIB_DEFAULT.to_string());
    let mut report_steps: Vec<serde_json::Value> = vec![];

    // --- Preflight native (fail-fast, SEBELUM kerja — SPEC §2.3) ---
    let mut missing: Vec<String> = vec![];
    let check_file = |label: &str, p: &Path, missing: &mut Vec<String>| {
        if !file_exists(p) {
            missing.push(format!("{label}: {}", p.display()));
        }
    };
    // Workspace ClipVid: binary native (cutout/upscale/gfpgan/thumbnail)
    // dibangun crate clipvid-thumbnail ke target/release yang SAMA dengan
    // binary `clip` ini — cari di direktori exe dulu. Env CLIPVID_FASE5C_DIR
    // (path crate lama) tetap didahulukan bila di-set.
    let bin_dir = match std::env::var("CLIPVID_FASE5C_DIR") {
        Ok(d) => PathBuf::from(d).join("target/release"),
        Err(_) => match std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.to_path_buf()))
        {
            Some(d) => d,
            None => PathBuf::from(FASE5C_DIR_DEFAULT).join("target/release"),
        },
    };
    for b in ["cutout", "upscale", "gfpgan", "thumbnail"] {
        let p = bin_dir.join(b);
        if !is_executable(&p) {
            missing.push(format!(
                "binary native tidak ada/bukan executable: {}",
                p.display()
            ));
        }
    }
    // Model ONNX di crates/clipvid-thumbnail/models/ (symlink ke
    // fase5c-thumbnail/models/); fallback path lama bila layout
    // workspace tidak terdeteksi.
    let models_dir = match std::env::var("CLIPVID_FASE5C_DIR") {
        Ok(d) => PathBuf::from(d).join("models"),
        Err(_) => workspace_thumbnail_models_dir(),
    };
    for m in [
        "RealESRGAN_x2plus.onnx",
        "GFPGANv1.4.onnx",
        "retinaface_resnet50.onnx",
        "parsenet.onnx",
    ] {
        check_file("model ONNX native", &models_dir.join(m), &mut missing);
    }
    if !file_exists(Path::new(&ort_dylib)) {
        missing.push(format!("ORT_DYLIB_PATH tidak menunjuk file: {ort_dylib}"));
    }
    // Field native wajib di spec (Lampiran B).
    let asset_raw = match &spec.facecam.asset_raw {
        Some(a) => a.clone(),
        None => {
            missing.push("facecam.asset_raw wajib di mode native (Lampiran B)".to_string());
            String::new()
        }
    };
    let asset_raw_md5 = match &spec.facecam.asset_raw_md5 {
        Some(m) => m.clone(),
        None => {
            missing.push("facecam.asset_raw_md5 wajib di mode native (Lampiran B)".to_string());
            String::new()
        }
    };
    let cutout_model = match &spec.facecam.cutout_model {
        Some(m) => m.clone(),
        None => {
            missing.push("facecam.cutout_model wajib di mode native (Lampiran B)".to_string());
            String::new()
        }
    };
    let cutout_model_md5 = match &spec.facecam.cutout_model_md5 {
        Some(m) => m.clone(),
        None => {
            missing.push("facecam.cutout_model_md5 wajib di mode native (Lampiran B)".to_string());
            String::new()
        }
    };
    let trim_rows = match spec.facecam.trim_rows {
        Some(t) => t,
        None => {
            missing.push("facecam.trim_rows wajib di mode native (Lampiran B)".to_string());
            0
        }
    };
    if let Some(hd_size) = spec.facecam.asset_hd_size {
        if spec.facecam.trim_rows.is_some() && trim_rows != u64::from(hd_size[1]) {
            missing.push(format!(
                "facecam.trim_rows {trim_rows} != asset_hd_size[1] {} (kontrak §1.4)",
                hd_size[1]
            ));
        }
    }
    if !cutout_model.is_empty() {
        check_file(
            "facecam.cutout_model",
            Path::new(&cutout_model),
            &mut missing,
        );
    }
    // Aset mentah + md5-nya.
    let raw_path = work_dir.join(&asset_raw);
    if !asset_raw.is_empty() {
        check_file("facecam.asset_raw", &raw_path, &mut missing);
        if file_exists(&raw_path) {
            match md5_of(&raw_path) {
                Ok(m) if m == asset_raw_md5 => {
                    println!("[clip thumbnail] native: asset_raw md5 cocok ({m})");
                }
                Ok(m) => {
                    eprintln!(
                        "error: facecam.asset_raw md5 TIDAK COCOK: {} = {m}, spec minta {asset_raw_md5}",
                        raw_path.display()
                    );
                    return ExitCode::from(2);
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            }
        }
    }
    // Model cutout + md5-nya.
    if !cutout_model.is_empty() && file_exists(Path::new(&cutout_model)) {
        match md5_of(Path::new(&cutout_model)) {
            Ok(m) if m == cutout_model_md5 => {
                println!("[clip thumbnail] native: cutout_model md5 cocok ({m})");
            }
            Ok(m) => {
                eprintln!(
                    "error: facecam.cutout_model md5 TIDAK COCOK: {cutout_model} = {m}, spec minta {cutout_model_md5}"
                );
                return ExitCode::from(2);
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    // Aset HD pinned (referensi/fallback) + md5-nya — tetap dicek walau
    // tidak dipakai sebagai input (SPEC §2.3 butir 6).
    let face_hd = work_dir.join(&spec.facecam.asset_hd);
    check_file(
        "facecam.asset_hd (pinned, referensi)",
        &face_hd,
        &mut missing,
    );
    if file_exists(&face_hd) {
        match md5_of(&face_hd) {
            Ok(m) if m == spec.facecam.asset_hd_md5 => {
                println!(
                    "[clip thumbnail] native: aset HD pinned ada, md5 cocok ({m}) — referensi saja"
                );
            }
            Ok(m) => {
                eprintln!(
                    "error: facecam.asset_hd md5 TIDAK COCOK: {} = {m}, spec minta {}",
                    face_hd.display(),
                    spec.facecam.asset_hd_md5
                );
                return ExitCode::from(2);
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(2);
            }
        }
    }
    // Gameplay + aset bersama (sama seperti preflight 5a).
    check_file(
        "gameplay.asset",
        &work_dir.join(&spec.gameplay.asset),
        &mut missing,
    );
    for (name, rel) in &spec.assets {
        check_file(&format!("assets.{name}"), Path::new(rel), &mut missing);
    }
    // Run-dir dapat dibuat/ditulis.
    if let Err(e) = std::fs::create_dir_all(&run_dir) {
        missing.push(format!("gagal membuat run-dir {}: {e}", run_dir.display()));
    }
    if !missing.is_empty() {
        eprintln!("error: preflight native GAGAL (fail-fast, belum ada kerja):");
        for m in &missing {
            eprintln!("  - {m}");
        }
        return ExitCode::from(2);
    }
    println!("[clip thumbnail] native: preflight LOLOS (binary + model + aset + run-dir ada)");

    // Helper tulis run-report.json (dipakai di semua jalur keluar setelah
    // preflight — sukses maupun gagal di tengah langkah).
    let write_report = |verdict: &str, steps: &[serde_json::Value]| {
        let report = serde_json::json!({
            "mode": "native",
            "spec": spec_path.display().to_string(),
            "run_dir": run_dir.display().to_string(),
            "verdict": verdict,
            "elapsed_s": t_wrap0.elapsed().as_secs_f64(),
            "steps": steps,
        });
        let rp = run_dir.join("run-report.json");
        if let Err(e) = std::fs::write(
            &rp,
            serde_json::to_string_pretty(&report).unwrap_or_default(),
        ) {
            eprintln!(
                "[clip thumbnail] native: peringatan: gagal tulis {}: {e}",
                rp.display()
            );
        }
    };

    // Nama intermediate tetap (SPEC §2.2).
    let mask_png = run_dir.join("mask.png");
    let cutout_png = run_dir.join("face_kartu_cutout_native.png");
    let re_png = run_dir.join("kartu390_realesrgan2x_native.png");
    let alpha2_png = run_dir.join("alpha2.png");
    let gfpgan_dir = run_dir.join("gfpgan");
    let hd_png = run_dir.join("windah_kartu_390_hd_native.png");

    // --- (1) Cutout: raw -> mask + RGBA (u2net_human_seg, SPEC §1.1) ---
    let cutout_bin = bin_dir.join("cutout");
    let step1 = vec![
        cutout_bin.display().to_string(),
        "--model".to_string(),
        cutout_model.clone(),
        "--input".to_string(),
        raw_path.display().to_string(),
        "--output".to_string(),
        mask_png.display().to_string(),
        "--rgba-out".to_string(),
        cutout_png.display().to_string(),
        "--threads".to_string(),
        "2".to_string(),
    ];
    println!("[clip thumbnail] native (1/5) cutout ...");
    match run_native_step(
        &step1,
        &ort_dylib,
        "cutout",
        &mut report_steps,
        &[
            ("mask.png".to_string(), mask_png.clone()),
            (
                "face_kartu_cutout_native.png".to_string(),
                cutout_png.clone(),
            ),
        ],
    ) {
        Ok(dt) => println!(
            "[clip thumbnail] native cutout selesai {:.1} dtk",
            dt.as_secs_f64()
        ),
        Err(code) => {
            eprintln!("[clip thumbnail] native cutout GAGAL (exit {code}) — berhenti");
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
    }

    // --- (2) Upscale Real-ESRGAN 2x: RGBA 280x260 -> RGBA 560x520 (§1.2) ---
    let upscale_bin = bin_dir.join("upscale");
    let step2 = vec![
        upscale_bin.display().to_string(),
        "--model".to_string(),
        models_dir
            .join("RealESRGAN_x2plus.onnx")
            .display()
            .to_string(),
        "--rgba".to_string(),
        "--tile".to_string(),
        "200".to_string(),
        "--input".to_string(),
        cutout_png.display().to_string(),
        "--output".to_string(),
        re_png.display().to_string(),
        "--alpha-out".to_string(),
        alpha2_png.display().to_string(),
        "--threads".to_string(),
        "2".to_string(),
    ];
    println!("[clip thumbnail] native (2/5) upscale ...");
    match run_native_step(
        &step2,
        &ort_dylib,
        "upscale",
        &mut report_steps,
        &[
            (
                "kartu390_realesrgan2x_native.png".to_string(),
                re_png.clone(),
            ),
            ("alpha2.png".to_string(), alpha2_png.clone()),
        ],
    ) {
        Ok(dt) => println!(
            "[clip thumbnail] native upscale selesai {:.1} dtk",
            dt.as_secs_f64()
        ),
        Err(code) => {
            eprintln!("[clip thumbnail] native upscale GAGAL (exit {code}) — berhenti");
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
    }

    // --- (3) GFPGAN upscale=1: RGB 560x520 -> restore + alpha (§1.3) ---
    let gfpgan_bin = bin_dir.join("gfpgan");
    let step3 = vec![
        gfpgan_bin.display().to_string(),
        "--input".to_string(),
        re_png.display().to_string(),
        "--upscale".to_string(),
        "1".to_string(),
        "--alpha".to_string(),
        alpha2_png.display().to_string(),
        "--out-dir".to_string(),
        gfpgan_dir.display().to_string(),
        "--tag".to_string(),
        "kartu390".to_string(),
        "--models".to_string(),
        models_dir.display().to_string(),
        "--threads".to_string(),
        "2".to_string(),
    ];
    println!("[clip thumbnail] native (3/5) gfpgan ...");
    let final_rgba = gfpgan_dir.join("kartu390.final_rgba.png");
    match run_native_step(
        &step3,
        &ort_dylib,
        "gfpgan",
        &mut report_steps,
        &[
            (
                "kartu390.final.png".to_string(),
                gfpgan_dir.join("kartu390.final.png"),
            ),
            ("kartu390.final_rgba.png".to_string(), final_rgba.clone()),
        ],
    ) {
        Ok(dt) => println!(
            "[clip thumbnail] native gfpgan selesai {:.1} dtk",
            dt.as_secs_f64()
        ),
        Err(code) => {
            eprintln!("[clip thumbnail] native gfpgan GAGAL (exit {code}) — berhenti");
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
    }
    // K6: fail-fast bila jumlah wajah != 1 (baca meta.json GFPGAN).
    let meta_path = gfpgan_dir.join("kartu390.meta.json");
    let n_faces: Option<u64> = std::fs::read_to_string(&meta_path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("n_faces_detected").and_then(|n| n.as_u64()));
    match n_faces {
        Some(1) => println!("[clip thumbnail] native: n_faces_detected = 1 (K6 LOLOS)"),
        Some(n) => {
            eprintln!(
                "error: gfpgan menemukan {n} wajah, pipeline native Tahap 5 hanya mendukung 1 — berhenti"
            );
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
        None => {
            eprintln!(
                "error: tidak bisa membaca n_faces_detected dari {} — berhenti",
                meta_path.display()
            );
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
    }
    // Salin final_rgba -> windah_kartu_390_hd_native.png (nama per upscale.output).
    if let Err(e) = std::fs::copy(&final_rgba, &hd_png) {
        eprintln!(
            "error: gagal menyalin {} -> {}: {e}",
            final_rgba.display(),
            hd_png.display()
        );
        write_report("FAIL", &report_steps);
        return ExitCode::from(1);
    }
    match md5_of(&hd_png) {
        Ok(m) => println!("[clip thumbnail] native: windah_kartu_390_hd_native.png md5 {m}"),
        Err(e) => {
            eprintln!("error: {e}");
            write_report("FAIL", &report_steps);
            return ExitCode::from(1);
        }
    }

    // --- (5) Compositing per format: thumbnail binary + override HD (§1.4/§1.5) ---
    let thumb_bin = bin_dir.join("thumbnail");
    let mut failed = false;
    let mut rows: Vec<(String, String, u64, String, String)> = vec![];
    for (fmt, f) in &spec.formats {
        let out_name = format!("thumbnail_{fmt}_native.png");
        let out_path = run_dir.join(&out_name);
        let step = vec![
            thumb_bin.display().to_string(),
            "--spec".to_string(),
            spec_path.display().to_string(),
            "--format".to_string(),
            fmt.clone(),
            "--out".to_string(),
            out_path.display().to_string(),
            "--facecam-hd".to_string(),
            hd_png.display().to_string(),
            "--facecam-trim-rows".to_string(),
            trim_rows.to_string(),
        ];
        println!("[clip thumbnail] native (5) compositing {fmt} ...");
        match run_native_step(
            &step,
            &ort_dylib,
            &format!("thumbnail-{fmt}"),
            &mut report_steps,
            &[(out_name.clone(), out_path.clone())],
        ) {
            Ok(dt) => {
                println!(
                    "[clip thumbnail] native thumbnail {fmt} selesai {:.1} dtk",
                    dt.as_secs_f64()
                );
            }
            Err(code) => {
                eprintln!("[clip thumbnail] native thumbnail {fmt} GAGAL (exit {code})");
                failed = true;
                continue;
            }
        }
        // Validasi output seperti 5a — TANPA md5 == expected_md5 (§2.5).
        if !file_exists(&out_path) {
            eprintln!(
                "[clip thumbnail] native {fmt}: output tidak ada: {}",
                out_path.display()
            );
            failed = true;
            continue;
        }
        let size_b = match std::fs::metadata(&out_path) {
            Ok(m) => m.len(),
            Err(e) => {
                eprintln!(
                    "[clip thumbnail] native {fmt}: gagal stat {}: {e}",
                    out_path.display()
                );
                failed = true;
                continue;
            }
        };
        if size_b == 0 {
            eprintln!("[clip thumbnail] native {fmt}: output kosong (0 byte)");
            failed = true;
            continue;
        }
        match png_dimensions(&out_path) {
            Ok((w, h)) if [w, h] == f.size => {}
            Ok((w, h)) => {
                eprintln!(
                    "[clip thumbnail] native {fmt}: dimensi salah: {w}x{h}, spec minta {}x{}",
                    f.size[0], f.size[1]
                );
                failed = true;
                continue;
            }
            Err(e) => {
                eprintln!("[clip thumbnail] native {fmt}: {e}");
                failed = true;
                continue;
            }
        }
        match md5_of(&out_path) {
            Ok(m) => rows.push((fmt.clone(), out_name, size_b, m, "OK".to_string())),
            Err(e) => {
                eprintln!("[clip thumbnail] native {fmt}: {e}");
                failed = true;
            }
        }
    }

    println!("\n[clip thumbnail] native Hasil:");
    println!("| format | output | bytes | md5 |");
    println!("|---|---|---|---|");
    for (fmt, out, size_b, md5, st) in &rows {
        println!("| {fmt} | {out} | {size_b} | {md5} | {st} |");
    }
    println!(
        "[clip thumbnail] native: run-dir {} (run-report.json di dalamnya)",
        run_dir.display()
    );
    if failed {
        eprintln!("[clip thumbnail] native GAGAL — lihat error di atas");
        write_report("FAIL", &report_steps);
        return ExitCode::from(1);
    }
    write_report("PASS", &report_steps);
    println!("[clip thumbnail] native SEMUA FORMAT LOLOS validasi");
    ExitCode::SUCCESS
}

/// Validasi satu PNG hasil builder: ada, dimensi sesuai spec, md5 sesuai
/// expected_md5 (bila tercantum). Mengembalikan (ukuran byte, md5).
fn validate_thumbnail_output(path: &Path, f: &FormatSpec) -> Result<(u64, String), String> {
    if !file_exists(path) {
        return Err(format!("output tidak ada: {}", path.display()));
    }
    let size_b = std::fs::metadata(path)
        .map_err(|e| format!("gagal stat {}: {e}", path.display()))?
        .len();
    if size_b == 0 {
        return Err(format!("output kosong (0 byte): {}", path.display()));
    }
    let (w, h) = png_dimensions(path)?;
    if [w, h] != f.size {
        return Err(format!(
            "dimensi salah: {} = {w}x{h}, spec minta {}x{}",
            path.display(),
            f.size[0],
            f.size[1]
        ));
    }
    let md5 = md5_of(path)?;
    if let Some(exp) = &f.expected_md5 {
        if &md5 != exp {
            return Err(format!(
                "md5 TIDAK COCOK: {} = {md5}, spec minta {exp} — builder berubah / aset berubah",
                path.display()
            ));
        }
    }
    Ok((size_b, md5))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_volatile_makes_reports_comparable() {
        let mut a: serde_json::Value = serde_json::json!({
            "verdict": "PASS", "gates_pass": 11, "elapsed_s": 86.7,
            "results": [
                {"id": "G1", "status": "PASS", "elapsed_s": 12.3,
                 "summary": "11/11 SFX terbukti"},
                {"id": "G2", "status": "PASS", "elapsed_s": 4.1,
                 "summary": "ducking 1.83x"}
            ]
        });
        let mut b: serde_json::Value = serde_json::json!({
            "verdict": "PASS", "gates_pass": 11, "elapsed_s": 119.4,
            "results": [
                {"id": "G1", "status": "PASS", "elapsed_s": 15.9,
                 "summary": "11/11 SFX terbukti"},
                {"id": "G2", "status": "PASS", "elapsed_s": 3.8,
                 "summary": "ducking 1.83x"}
            ]
        });
        strip_volatile(&mut a);
        strip_volatile(&mut b);
        assert_eq!(a, b, "laporan yang hanya beda waktu harus sama");
    }

    #[test]
    fn strip_volatile_detects_real_difference() {
        let mut a: serde_json::Value = serde_json::json!({
            "verdict": "PASS",
            "results": [{"id": "G2", "status": "PASS", "summary": "ducking 1.83x"}]
        });
        let mut b: serde_json::Value = serde_json::json!({
            "verdict": "PASS",
            "results": [{"id": "G2", "status": "PASS", "summary": "ducking 1.50x"}]
        });
        strip_volatile(&mut a);
        strip_volatile(&mut b);
        assert_ne!(a, b, "beda angka gerbang harus ketahuan");
    }

    #[test]
    fn reports_match_ignores_elapsed_and_outdir() {
        // Dua laporan yang hanya beda waktu jalan + nama outdir (path
        // evidence G9) harus dinyatakan IDENTIK secara kanonik.
        let dir = std::env::temp_dir().join("clipvid-5a-test-reports");
        let _ = std::fs::create_dir_all(dir.join("run-a"));
        let _ = std::fs::create_dir_all(dir.join("run-b"));
        let ra = serde_json::json!({
            "verdict": "PASS", "gates_pass": 11, "elapsed_s": 86.7,
            "render_md5": "abc",
            "results": [
                {"id": "G1", "status": "PASS", "elapsed_s": 2.5, "summary": "11/11"},
                {"id": "G9", "status": "PASS", "elapsed_s": 9.4, "summary": "12/12",
                 "evidence": {"contact_sheet": "work/run-a/frames/eye_contact_sheet.jpg"}}
            ]
        });
        let mut rb = ra.clone();
        rb["elapsed_s"] = serde_json::json!(119.4);
        rb["results"][1]["evidence"]["contact_sheet"] =
            serde_json::json!("work/run-b/frames/eye_contact_sheet.jpg");
        let pa = dir.join("run-a").join("gates_report.json");
        let pb = dir.join("run-b").join("gates_report.json");
        std::fs::write(&pa, serde_json::to_string(&ra).unwrap()).unwrap();
        std::fs::write(&pb, serde_json::to_string(&rb).unwrap()).unwrap();
        let (same, diffs) = reports_match(&pa, &pb).unwrap();
        assert!(
            same,
            "laporan yang hanya beda waktu+outdir harus sama: {diffs:?}"
        );
    }

    #[test]
    fn png_dimensions_reads_ihdr() {
        // Header PNG minimal: signature + IHDR (1080x1920).
        let mut bytes = vec![];
        bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&1080u32.to_be_bytes());
        bytes.extend_from_slice(&1920u32.to_be_bytes());
        bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        let dir = std::env::temp_dir().join("clipvid-5a-test-png");
        let _ = std::fs::create_dir_all(&dir);
        let p = dir.join("t.png");
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(png_dimensions(&p).unwrap(), (1080, 1920));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn gates_args_require_spec() {
        let err = parse_gates_args(&[]).unwrap_err();
        assert!(
            err.contains("--spec"),
            "tanpa --spec harus error jelas: {err}"
        );
    }

    #[test]
    fn gates_args_reject_unknown_flag() {
        let err =
            parse_gates_args(&["--spec".into(), "x.json".into(), "--nope".into()]).unwrap_err();
        assert!(
            err.contains("tidak dikenal"),
            "flag asing harus ditolak: {err}"
        );
    }

    #[test]
    fn thumbnail_args_require_spec() {
        let err = parse_thumbnail_args(&[]).unwrap_err();
        assert!(
            err.contains("--spec"),
            "tanpa --spec harus error jelas: {err}"
        );
    }

    #[test]
    fn kartu_v4_thumbnail_spec_parses_and_pins_real_files() {
        // Spec contoh 5a — field memakai nama yang hidup di kode builder
        // Kartu v4 (SCALE/PUPIL_HD/ARC_BASE/LINES), bukan FACE_T.
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/kartu-v4");
        let text = std::fs::read_to_string(base.join("thumbnail.json"))
            .expect("examples/kartu-v4/thumbnail.json harus ada");
        let spec: ThumbnailSpec = serde_json::from_str(&text).expect("thumbnail.json harus valid");
        assert_eq!(spec.clip, "Kartu Rahasia");
        assert_eq!(spec.version, "v4");
        assert_eq!(spec.facecam.scale, 1.95);
        assert_eq!(spec.facecam.pupil_hd, [347.5, 179.0]);
        assert_eq!(spec.facecam.arc_base, 710);
        assert_eq!(spec.formats.len(), 2);
        assert!(spec.formats.contains_key("9x16"));
        assert!(spec.formats.contains_key("3x4"));
        // Aset yang di-pin harus benar-benar ada di disk (bukan janji).
        let work = PathBuf::from(&spec.work_dir);
        assert!(work.join(&spec.facecam.asset_hd).is_file());
        assert!(work.join(&spec.gameplay.asset).is_file());
        for f in spec.formats.values() {
            assert!(work.join(&f.builder).is_file());
        }
    }
}

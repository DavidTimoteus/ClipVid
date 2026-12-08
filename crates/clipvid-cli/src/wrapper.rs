//! Fase 5a — pembungkus Rust (`clip gates`).
//! Fase 5b — `clip gates --gates-native G6,G3,...`: gerbang yang disebut
//! jalan NATIVE di Rust (src/gates/), sisanya tetap fallback Python via
//! subprocess 5a; laporan digabung jadi satu gates_report.json/.md.
//! Default TANPA --gates-native = perilaku 5a (semua Python) — tidak
//! berubah. Native stage 3: SEMUA 11 gerbang (lihat gates/mod.rs). Tanpa --gates-native = perilaku 5a (semua Python); dengan --gates-native semua 11, run_gates.py TIDAK dipanggil sama sekali (tidak ada decode Python).
//!
//! BUKAN port native: perintah `clip gates` memanggil KODE PYTHON YANG SAMA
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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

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
#[cfg(test)]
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
}

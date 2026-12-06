//! CLI render thumbnail Kartu v4 (Fase 5c Tahap 3).
//!
//! ```text
//! thumbnail --spec thumbnail_kartu_v4.json --format 9x16 --out work/tahap3/thumbnail_9x16_rust.png
//! thumbnail --spec thumbnail_kartu_v4.json --format 3x4  --out work/tahap3/thumbnail_3x4_rust.png
//! ```
//!
//! Alur: parse + validasi statis spec (file + md5 aset + pin) →
//! build combo facecam sekali (validasi dinamis: auto-fit + SHIFT) →
//! render format → simpan PNG RGB → cetak md5 + dimensi.
//!
//! md5 PNG hasil AKAN berbeda dari `expected_md5` di spec (encoder
//! PNG crate `image` ≠ PIL) — itu ekspektasi, bukan kegagalan.
//! Yang diukur terhadap referensi adalah SSIM/PSNR (harness terpisah).
//!
//! `--facecam-hd` + `--facecam-trim-rows` (Tahap 5, SPEC §1.4): override
//! input facecam — muat HD RGBA dari path itu (bukan `asset_hd` pinned),
//! iris baris `[0:trim_rows]` (pasangan `hd[0:440]`), lalu bangun combo
//! dari hasil trim. `trim_rows` harus == `asset_hd_size[1]` (divalidasi
//! terhadap spec). Tanpa kedua flag: perilaku Tahap 3 TIDAK BERUBAH.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clipvid_thumbnail::composite::{build_facecam, build_facecam_from_rgba, render, trim_rows_rgba};
use clipvid_thumbnail::thumbnail_json::{Format, ThumbnailSpec};

fn usage() -> String {
    "penggunaan: thumbnail --spec <thumbnail.json> --format 9x16|3x4 --out <png> [--facecam-hd <hd.png> --facecam-trim-rows <n>]".to_string()
}

fn parse_args(args: &[String]) -> Result<(PathBuf, Format, PathBuf, Option<PathBuf>, Option<u32>), String> {
    let mut spec: Option<PathBuf> = None;
    let mut format: Option<Format> = None;
    let mut out: Option<PathBuf> = None;
    let mut facecam_hd: Option<PathBuf> = None;
    let mut trim_rows: Option<u32> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--spec" => {
                i += 1;
                spec = Some(PathBuf::from(args.get(i).ok_or("--spec butuh nilai")?));
            }
            "--format" => {
                i += 1;
                format = Some(Format::from_str(args.get(i).ok_or("--format butuh nilai")?)?);
            }
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(args.get(i).ok_or("--out butuh nilai")?));
            }
            "--facecam-hd" => {
                i += 1;
                facecam_hd = Some(PathBuf::from(args.get(i).ok_or("--facecam-hd butuh nilai")?));
            }
            "--facecam-trim-rows" => {
                i += 1;
                trim_rows = Some(
                    args.get(i)
                        .ok_or("--facecam-trim-rows butuh nilai")?
                        .parse()
                        .map_err(|_| "--facecam-trim-rows harus bilangan".to_string())?,
                );
            }
            other => return Err(format!("argumen tidak dikenal: {other} ({})", usage())),
        }
        i += 1;
    }
    Ok((
        spec.ok_or_else(|| format!("--spec wajib ({})", usage()))?,
        format.ok_or_else(|| format!("--format wajib ({})", usage()))?,
        out.ok_or_else(|| format!("--out wajib ({})", usage()))?,
        facecam_hd,
        trim_rows,
    ))
}

fn md5_file(path: &Path) -> Result<String, String> {
    let mut f =
        std::fs::File::open(path).map_err(|e| format!("buka {}: {e}", path.display()))?;
    let mut data = Vec::new();
    f.read_to_end(&mut data)
        .map_err(|e| format!("baca {}: {e}", path.display()))?;
    Ok(format!("{:x}", md5::compute(&data)))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (spec_path, format, out_path, facecam_hd, trim_rows) = parse_args(&args)?;
    let t0 = std::time::Instant::now();

    let spec = ThumbnailSpec::load(&spec_path)?;
    let checks = spec.validate_static()?;
    for c in &checks {
        println!("  cek: {c}");
    }
    let fspec = spec.format_spec(format)?;
    println!(
        "format {}: {}x{}, referensi md5 {}",
        format.key(),
        fspec.size[0],
        fspec.size[1],
        fspec.expected_md5
    );

    // Override facecam native (Tahap 5): --facecam-hd WAJIB bersama
    // --facecam-trim-rows (trim adalah bagian dari memuat input facecam,
    // SPEC §1.4). trim_rows harus == asset_hd_size[1] — bila spec punya
    // field trim_rows, flag CLI harus sama dengannya.
    let facecam = match (facecam_hd, trim_rows) {
        (None, None) => build_facecam(&spec)?,
        (Some(hd_path), Some(rows)) => {
            let expected = spec.facecam.asset_hd_size[1];
            if rows != expected {
                return Err(format!(
                    "--facecam-trim-rows {rows} harus == asset_hd_size[1] {expected}"
                ));
            }
            if let Some(spec_trim) = spec.facecam.trim_rows {
                if spec_trim != rows {
                    return Err(format!(
                        "--facecam-trim-rows {rows} != spec facecam.trim_rows {spec_trim}"
                    ));
                }
            }
            let hd = image::open(&hd_path)
                .map_err(|e| format!("buka facecam HD {}: {e}", hd_path.display()))?
                .to_rgba8();
            println!(
                "facecam HD override {} {}x{} -> trim {} baris",
                hd_path.display(),
                hd.width(),
                hd.height(),
                rows
            );
            let trimmed = trim_rows_rgba(&hd, rows)?;
            build_facecam_from_rgba(&spec, &trimmed)?
        }
        _ => {
            return Err(
                "--facecam-hd dan --facecam-trim-rows harus dipakai bersamaan".to_string(),
            );
        }
    };
    println!(
        "facecam: combo {}x{}, SHIFT {}, LEFT {}, TOP {}",
        facecam.combo.width(),
        facecam.combo.height(),
        facecam.shift,
        facecam.left,
        facecam.top
    );

    let img = render(&spec, format, &facecam)?;
    let (w, h) = img.dimensions();
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("buat dir {}: {e}", parent.display()))?;
        }
    }
    img.save(&out_path)
        .map_err(|e| format!("simpan {}: {e}", out_path.display()))?;
    let md5 = md5_file(&out_path)?;
    let bytes = std::fs::metadata(&out_path)
        .map(|m| m.len())
        .unwrap_or(0);
    println!(
        "SAVED {} {w}x{h} {bytes} bytes md5 {md5} ({:.1}s)",
        out_path.display(),
        t0.elapsed().as_secs_f32()
    );
    println!("(md5 referensi PIL {fspec_expected} — beda encoder itu ekspektasi)",
        fspec_expected = fspec.expected_md5);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("thumbnail: GAGAL: {e}");
            ExitCode::FAILURE
        }
    }
}

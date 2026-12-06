//! build.rs — sematkan fakta build ke binary `clip` untuk run report (P-4).
//!
//! Tiga nilai ditulis sebagai env var compile-time:
//! - `CLIPVID_GIT_REV`: `git rev-parse HEAD` di root workspace ("unknown"
//!   bila workspace bukan checkout git — contohnya mesin ini, yang
//!   di-upload ke GitHub via API tanpa `.git` lokal).
//! - `CLIPVID_FFRAMES_REV`: rev commit fframes dari `Cargo.lock`
//!   (sumber `git+https://github.com/DavidTimoteus/fframes#<sha>`).
//! - `CLIPVID_RUSTC_VERSION`: `rustc --version` saat build.
//!
//! Semua dibaca best-effort: bila salah satu tidak bisa diukur, nilainya
//! "unknown" dan run report menulis null — TIDAK PERNAH difabrikasi.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run_capture(cmd: &str, args: &[&str], dir: &Path) -> Option<String> {
    let out = Command::new(cmd)
        .args(args)
        .current_dir(dir)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Rev fframes dari Cargo.lock: cari blok `[[package]]` dengan
/// `name = "fframes"`, lalu ambil fragmen `#<sha>` dari `source = ...`.
fn fframes_rev_from_lock(lock_path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(lock_path).ok()?;
    let mut in_fframes = false;
    for line in text.lines() {
        let t = line.trim();
        if t == "name = \"fframes\"" {
            in_fframes = true;
            continue;
        }
        if in_fframes {
            if t.starts_with("source = ") {
                // source = "git+https://github.com/DavidTimoteus/fframes#8a151fc9..."
                let hash = t.rsplit('#').next()?;
                let rev = hash.trim_matches('"').trim().to_string();
                if rev.len() >= 7 {
                    return Some(rev);
                }
                return None;
            }
            if t.starts_with("[[package]]") || t.starts_with('[') {
                return None;
            }
        }
    }
    None
}

fn main() {
    // Root workspace = dua tingkat di atas crates/clipvid-cli.
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.join("..").join("..");
    let root = std::fs::canonicalize(&root).unwrap_or(root);

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", root.join("Cargo.lock").display());

    let git_rev =
        run_capture("git", &["rev-parse", "HEAD"], &root).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=CLIPVID_GIT_REV={git_rev}");

    let fframes_rev = root
        .join("Cargo.lock")
        .exists()
        .then(|| fframes_rev_from_lock(&root.join("Cargo.lock")))
        .flatten()
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=CLIPVID_FFRAMES_REV={fframes_rev}");

    let rustc = run_capture("rustc", &["--version"], &root).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=CLIPVID_RUSTC_VERSION={rustc}");
}

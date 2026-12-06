//! Parse + validasi `thumbnail.json` (SPEC §3.2/§3.3).
//!
//! Dua lapis validasi:
//! - **Statis** (`validate_static`, di sini): struktur JSON lengkap,
//!   semua path aset ada, md5 aset cocok dengan pin JSON (facecam +
//!   gameplay) dan dengan SPEC §2 (8 aset bersama), pin ukuran font
//!   final (62/36) + pin SHIFT (54) + konsistensi override 3:4.
//! - **Dinamis** (di `composite.rs`, butuh font + combo terbangun):
//!   auto-fit kartu di 62 harus berhenti (`max_w` ≤ 664 dan sama
//!   dengan `max_w_measured` 528,56), auto-fit label di 36 harus
//!   berhenti (semua gap ≥ 10) dan di 38 harus BELUM berhenti,
//!   SHIFT hitung-ulang dari combo harus == pin 54 (FAIL bila beda).
//!
//! md5 aset bersama (SPEC §2, terukur 5 Des 2026) di-hardcode di sini
//! karena `thumbnail.json` §3.3 tidak membawa md5 untuk kedelapan
//! aset itu — validator-lah yang mengikatnya ke SPEC.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;

// ---------------------------------------------------------------------------
// Schema (serde) — nama field persis thumbnail.json §3.3.
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ThumbnailSpec {
    /// Versi skema thumbnail.json (roadmap §6 — kebijakan di
    /// `schemas/README.md`). `None` (field tidak ada) = v1 — semua spec
    /// thumbnail produksi saat ini. Loader saat ini TIDAK menolak versi
    /// tak dikenal (penolakan + `clip migrate` = pekerjaan terpisah).
    /// JANGAN dikacaukan dengan `version` di bawah (versi DESAIN thumbnail,
    /// mis. "v4") — `schema` adalah versi FORMAT file ini.
    #[serde(default)]
    pub schema: Option<u32>,
    /// URI skema JSON untuk file ini (dipakai editor; loader mengabaikannya).
    #[serde(default, rename = "$schema")]
    pub schema_uri: Option<String>,
    pub clip: String,
    pub version: String,
    #[serde(default)]
    pub work_dir: String,
    #[serde(default)]
    pub out_dir: String,
    #[serde(default)]
    pub python: String,
    pub assets: Assets,
    pub facecam: Facecam,
    pub gameplay: Gameplay,
    pub grid: Grid,
    pub card: Card,
    pub label_strip: LabelStrip,
    pub colors: Colors,
    pub watermark: Watermark,
    pub formats: HashMap<String, FormatSpec>,
    #[serde(default)]
    pub upscale: Option<serde_json::Value>,
    #[serde(default)]
    pub _meta: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Assets {
    pub font_anton: String,
    pub font_bold: String,
    pub font_regular: String,
    pub gtavi_logo: String,
    pub paper_tex: String,
    pub rockstar: String,
    pub sunset: String,
    pub watermark: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Facecam {
    pub arc_base: i32,
    pub arc_coeff: f64,
    pub asset_hd: String,
    pub asset_hd_md5: String,
    pub asset_hd_size: [u32; 2],
    pub bw_contrast: f64,
    pub facecam_left: i32,
    pub facecam_top: i32,
    pub frame: u32,
    #[serde(default)]
    pub frame_note: String,
    pub neon_cyan: [u8; 3],
    pub neon_pink: [u8; 3],
    pub neon_strength: f64,
    pub pad: u32,
    pub paper_dilate: u32,
    pub paper_noise_amp: f64,
    pub paper_threshold: u8,
    pub pupil_canvas: [i32; 2],
    pub pupil_hd: [f64; 2],
    pub scale: f64,
    pub shadow_blur: u32,
    pub shadow_offset: [i32; 2],
    pub shadow_opacity: f64,
    pub shift: i32,
    #[serde(default)]
    pub shift_computed_from: String,
    pub soft_knee: SoftKnee,
    pub torn_clip: f64,
    pub torn_seed_bottom: u64,
    pub torn_seed_paper: u64,
    // --- Field native Tahap 5 (SPEC Lampiran B) — semuanya opsional
    // (#[serde(default)]): spec lama tanpa field ini tetap parse. ---
    /// Crop mentah facecam (input langkah 1 native), relatif ke work_dir.
    #[serde(default)]
    pub asset_raw: Option<String>,
    /// md5 file `asset_raw` (pin, seperti `asset_hd_md5`).
    #[serde(default)]
    pub asset_raw_md5: Option<String>,
    /// Model cutout produksi (path absolut; `u2net_human_seg`, K4).
    #[serde(default)]
    pub cutout_model: Option<String>,
    /// md5 file model cutout (`c09ddc2e…` untuk human_seg).
    #[serde(default)]
    pub cutout_model_md5: Option<String>,
    /// Jumlah baris trim HD (`hd[0:trim_rows]`); harus == asset_hd_size[1].
    #[serde(default)]
    pub trim_rows: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SoftKnee {
    pub factor: f64,
    pub threshold: u8,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Gameplay {
    pub asset: String,
    pub asset_md5: String,
    pub brightness: f64,
    pub contrast: f64,
    pub crop: [u32; 2],
    pub frame: u32,
    pub sunset_brightness: f64,
    pub unsharp: Unsharp,
    pub x_bias: f64,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Unsharp {
    pub percent: i32,
    pub radius: i32,
    pub threshold: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Grid {
    pub alpha: u8,
    pub verticals: Vec<i32>,
    pub width: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Card {
    pub divider_gap: i32,
    pub font_size_final: u32,
    pub font_size_min: u32,
    pub font_size_start: u32,
    pub hl_pad: [i32; 2],
    pub line_gap: i32,
    pub line_h: i32,
    /// LINES: tiap baris = daftar (teks, nama_warna).
    pub lines: Vec<Vec<(String, String)>>,
    pub logo_d: u32,
    pub logo_gap_after_hl: i32,
    pub max_w: f64,
    pub max_w_measured: f64,
    pub radius: i32,
    pub row_font_size: u32,
    pub row_gap: i32,
    pub row_icon_gap: i32,
    pub shadow: CardShadow,
    pub size: [u32; 2],
    pub y0: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CardShadow {
    pub alpha: u8,
    pub blur: u32,
    pub dx: i32,
    pub dy: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LabelStrip {
    pub centers: Vec<f64>,
    pub font_size_final: u32,
    pub font_size_min: u32,
    pub font_size_start: u32,
    pub gold_cx: f64,
    pub gold_last: bool,
    pub labels: Vec<String>,
    pub min_gap: f64,
    pub strip_alpha: u8,
    pub text_dy_9x16: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Colors {
    pub base: [u8; 3],
    pub black: [u8; 3],
    pub divider: [u8; 3],
    pub gold: [u8; 3],
    pub hl_blue: [u8; 3],
    pub pink: [u8; 3],
    pub ring: [u8; 3],
    pub row_text: [u8; 3],
    pub white: [u8; 3],
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Watermark {
    pub at: [i32; 2],
    pub size: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FormatSpec {
    pub bar_y0: i32,
    #[serde(default)]
    pub builder: String,
    pub crossfade: Crossfade,
    pub expected_md5: String,
    pub flip_c: [i32; 2],
    pub grid_horizontals: Vec<i32>,
    pub mini_thumb_at: [i32; 2],
    pub output: String,
    #[serde(default)]
    pub overrides: Option<FormatOverrides>,
    #[serde(default)]
    pub seam: Option<i32>,
    pub shutter_cy: i32,
    pub size: [u32; 2],
    pub strip: Strip,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FormatOverrides {
    #[serde(default)]
    pub card_y0: Option<i32>,
    #[serde(default)]
    pub facecam_left: Option<i32>,
    #[serde(default)]
    pub pupil_canvas_after_shift: Option<[i32; 2]>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Crossfade {
    pub y0: i32,
    pub y1: i32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct Strip {
    pub y0: i32,
    pub y1: i32,
}

// ---------------------------------------------------------------------------
// Format kanvas.
// ---------------------------------------------------------------------------

/// Format output yang dirender CLI `--format`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    NineSixteen,
    ThreeFour,
}

impl Format {
    pub fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "9x16" => Ok(Format::NineSixteen),
            "3x4" => Ok(Format::ThreeFour),
            other => Err(format!(
                "format tidak dikenal: {other:?} (pakai 9x16 atau 3x4)"
            )),
        }
    }

    /// Kunci di `formats` pada thumbnail.json.
    pub fn key(self) -> &'static str {
        match self {
            Format::NineSixteen => "9x16",
            Format::ThreeFour => "3x4",
        }
    }
}

// ---------------------------------------------------------------------------
// Validasi statis.
// ---------------------------------------------------------------------------

/// md5 aset bersama — SPEC §2.2 (terukur 5 Des 2026).
const ASSET_MD5: [(&str, &str); 8] = [
    ("sunset", "932b7dc118ee58772e98eae3f1515a7a"),
    ("rockstar", "931ac359c600c048fac11164d3cd607a"),
    ("watermark", "fe57e9e9e9527b695c164c7873b00133"),
    ("gtavi_logo", "bf3869a8b23f46eab3b3456c834bbd22"),
    ("paper_tex", "ba84dbd6a233735aa1ec087dd838dd01"),
    ("font_anton", "da0af4e9427ac8ddcac1a4eb0fb06f69"),
    ("font_bold", "859f42498d3fcae33f5ae809c4f8c885"),
    ("font_regular", "d36dcb78f876e306e0dd9e7b4c2f7628"),
];

fn md5_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|e| format!("baca {}: {e}", path.display()))?;
    Ok(format!("{:x}", md5::compute(&data)))
}

fn check_file_md5(label: &str, path: &Path, want: &str) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("aset {label} tidak ada: {}", path.display()));
    }
    let got = md5_file(path)?;
    if got != want {
        return Err(format!(
            "md5 {label} tidak cocok: dapat {got}, harap {want} ({})",
            path.display()
        ));
    }
    Ok(())
}

impl ThumbnailSpec {
    /// Muat + parse thumbnail.json.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("baca spec {}: {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("parse spec {}: {e}", path.display()))
    }

    /// Path absolut aset facecam HD (`work_dir` + nama file relatif).
    pub fn facecam_path(&self) -> PathBuf {
        Path::new(&self.work_dir).join(&self.facecam.asset_hd)
    }

    /// Path absolut crop mentah facecam (`work_dir` + `asset_raw`).
    /// `None` bila spec tidak punya field `asset_raw` (spec pinned lama).
    pub fn facecam_raw_path(&self) -> Option<PathBuf> {
        self.facecam
            .asset_raw
            .as_ref()
            .map(|a| Path::new(&self.work_dir).join(a))
    }

    /// Path absolut aset gameplay (`work_dir` + nama file relatif).
    pub fn gameplay_path(&self) -> PathBuf {
        Path::new(&self.work_dir).join(&self.gameplay.asset)
    }

    /// Spec format untuk kunci ("9x16"/"3x4").
    pub fn format_spec(&self, format: Format) -> Result<&FormatSpec, String> {
        self.formats
            .get(format.key())
            .ok_or_else(|| format!("formats.{} tidak ada di spec", format.key()))
    }

    /// Validasi statis: file + md5 + pin + konsistensi format.
    /// Mengembalikan daftar cek yang lolos (untuk laporan).
    pub fn validate_static(&self) -> Result<Vec<String>, String> {
        let mut ok: Vec<String> = Vec::new();
        let work = Path::new(&self.work_dir);
        if !work.is_dir() {
            return Err(format!("work_dir bukan direktori: {}", work.display()));
        }
        check_file_md5(
            "facecam HD",
            &self.facecam_path(),
            &self.facecam.asset_hd_md5,
        )?;
        ok.push(format!(
            "facecam HD {} md5 {}",
            self.facecam.asset_hd, self.facecam.asset_hd_md5
        ));
        // Field native Tahap 5 (bila ada di spec): cek keberadaan + md5.
        // Spec pinned lama tidak punya field ini -> dilewati (kompatibel).
        if let (Some(raw), Some(md5)) = (&self.facecam.asset_raw, &self.facecam.asset_raw_md5)
        {
            let path = Path::new(&self.work_dir).join(raw);
            check_file_md5("facecam raw", &path, md5)?;
            ok.push(format!("facecam raw {raw} md5 {md5}"));
        }
        if let (Some(model), Some(md5)) = (
            &self.facecam.cutout_model,
            &self.facecam.cutout_model_md5,
        ) {
            check_file_md5("model cutout", Path::new(model), md5)?;
            ok.push(format!("model cutout {model} md5 {md5}"));
        }
        if let Some(trim) = self.facecam.trim_rows {
            if trim != self.facecam.asset_hd_size[1] {
                return Err(format!(
                    "facecam.trim_rows {trim} harus == asset_hd_size[1] {} (SPEC §1.4)",
                    self.facecam.asset_hd_size[1]
                ));
            }
            ok.push(format!("trim_rows {trim} == asset_hd_size[1]"));
        }
        check_file_md5("gameplay", &self.gameplay_path(), &self.gameplay.asset_md5)?;
        ok.push(format!(
            "gameplay {} md5 {}",
            self.gameplay.asset, self.gameplay.asset_md5
        ));
        let assets: [(&str, &Path); 8] = [
            ("sunset", Path::new(&self.assets.sunset)),
            ("rockstar", Path::new(&self.assets.rockstar)),
            ("watermark", Path::new(&self.assets.watermark)),
            ("gtavi_logo", Path::new(&self.assets.gtavi_logo)),
            ("paper_tex", Path::new(&self.assets.paper_tex)),
            ("font_anton", Path::new(&self.assets.font_anton)),
            ("font_bold", Path::new(&self.assets.font_bold)),
            ("font_regular", Path::new(&self.assets.font_regular)),
        ];
        for (label, want) in ASSET_MD5 {
            let path = assets
                .iter()
                .find(|(l, _)| *l == label)
                .map(|(_, p)| *p)
                .unwrap();
            check_file_md5(label, path, want)?;
            ok.push(format!("{label} md5 {want}"));
        }
        // Pin ukuran font final (SPEC §5.2: JANGAN auto-fit ulang).
        if self.card.font_size_final != 62 {
            return Err(format!(
                "card.font_size_final harus 62 (pin), dapat {}",
                self.card.font_size_final
            ));
        }
        if self.label_strip.font_size_final != 36 {
            return Err(format!(
                "label_strip.font_size_final harus 36 (pin), dapat {}",
                self.label_strip.font_size_final
            ));
        }
        ok.push("pin font kartu 62, label 36".to_string());
        // Pin SHIFT.
        if self.facecam.shift != 54 {
            return Err(format!(
                "facecam.shift harus 54 (pin), dapat {}",
                self.facecam.shift
            ));
        }
        ok.push("pin SHIFT 54".to_string());
        // Konsistensi format.
        let f916 = self.format_spec(Format::NineSixteen)?;
        if f916.size != [1080, 1920] {
            return Err(format!("formats.9x16.size harus [1080,1920], dapat {:?}", f916.size));
        }
        if f916.grid_horizontals != [640, 1280] {
            return Err(format!(
                "formats.9x16.grid_horizontals harus [640,1280], dapat {:?}",
                f916.grid_horizontals
            ));
        }
        let f34 = self.format_spec(Format::ThreeFour)?;
        if f34.size != [1080, 1440] {
            return Err(format!("formats.3x4.size harus [1080,1440], dapat {:?}", f34.size));
        }
        if f34.grid_horizontals != [480, 960] {
            return Err(format!(
                "formats.3x4.grid_horizontals harus [480,960], dapat {:?}",
                f34.grid_horizontals
            ));
        }
        let ov = f34
            .overrides
            .as_ref()
            .ok_or_else(|| "formats.3x4.overrides tidak ada".to_string())?;
        if ov.card_y0 != Some(751) {
            return Err(format!(
                "formats.3x4.overrides.card_y0 harus 751, dapat {:?}",
                ov.card_y0
            ));
        }
        ok.push("format 9x16 1080x1920 + 3x4 1080x1440 konsisten".to_string());
        // Label: jumlah label == jumlah centers; emas terakhir.
        if self.label_strip.labels.len() != self.label_strip.centers.len() {
            return Err(format!(
                "label_strip: {} label vs {} centers",
                self.label_strip.labels.len(),
                self.label_strip.centers.len()
            ));
        }
        if self.label_strip.labels.last().map(|s| s.as_str()) != Some("GTA VI") {
            return Err("label_strip: label terakhir harus GTA VI (emas)".to_string());
        }
        ok.push(format!(
            "{} label strip, emas terakhir",
            self.label_strip.labels.len()
        ));
        Ok(ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_path() -> PathBuf {
        PathBuf::from("thumbnail_kartu_v4.json")
    }

    #[test]
    fn spec_parses_and_validates() {
        let spec = ThumbnailSpec::load(&spec_path()).unwrap();
        assert_eq!(spec.clip, "Kartu Rahasia");
        assert_eq!(spec.version, "v4");
        let checks = spec.validate_static().unwrap();
        // 2 aset klip + 8 aset bersama + pin font + pin SHIFT + format + label.
        assert_eq!(checks.len(), 14, "cek statis: {checks:?}");
    }

    #[test]
    fn spec_wrong_md5_rejected() {
        let mut spec = ThumbnailSpec::load(&spec_path()).unwrap();
        spec.facecam.asset_hd_md5 = "00000000000000000000000000000000".to_string();
        assert!(spec.validate_static().is_err());
    }

    #[test]
    fn spec_wrong_font_pin_rejected() {
        let mut spec = ThumbnailSpec::load(&spec_path()).unwrap();
        spec.card.font_size_final = 60;
        assert!(spec.validate_static().is_err());
        let mut spec = ThumbnailSpec::load(&spec_path()).unwrap();
        spec.label_strip.font_size_final = 38;
        assert!(spec.validate_static().is_err());
    }

    #[test]
    fn format_keys() {
        assert_eq!(Format::from_str("9x16").unwrap(), Format::NineSixteen);
        assert_eq!(Format::from_str("3x4").unwrap(), Format::ThreeFour);
        assert!(Format::from_str("16x9").is_err());
    }
}

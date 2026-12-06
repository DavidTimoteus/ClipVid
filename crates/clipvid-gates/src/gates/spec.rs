//! Fase 5b — spec JSON gates (subset yang dipakai gerbang native).
//!
//! Hanya field yang dipakai G6/G3/G10/G8/G6b/G9 + runner yang di-parse
//! secara ketat; field lain (sfx, bgm, words, ...) diabaikan — gerbang
//! Python yang memakainya tetap jalan via wrapper 5a.

use schemars::JsonSchema;
use serde::Deserialize;

/// [y0, y1, x0, x1] — urutan SAMA seperti Python `crop = (y0, y1, x0, x1)`.
pub type Crop = [i64; 4];

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct LoudnormSpec {
    pub target_lufs: f64,
    pub tol: f64,
    pub max_tp: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DissolveSpec {
    pub boundaries: Vec<i64>,
    pub half_window: i64,
    /// Disimpan sebagai Value mentah (bukan f64) supaya JSON laporan
    /// menulis int bila spec-nya int (12, bukan 12.0) — koreksi kosmetik
    /// Stage 2 (koordinator menemukan 12.0 vs 12 di diff JSON mentah).
    /// Akses numerik lewat min_*_f64() di bawah.
    pub min_full_luma: serde_json::Value,
    pub min_game_luma: serde_json::Value,
    pub step: i64,
}

impl DissolveSpec {
    pub fn min_full_luma_f64(&self) -> f64 {
        self.min_full_luma.as_f64().unwrap_or(0.0)
    }
    pub fn min_game_luma_f64(&self) -> f64 {
        self.min_game_luma.as_f64().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ProbesSpec {
    pub crop_final: Crop,
    /// Stage 3 (G7): crop sumber + daftar probe + resize + ambang.
    #[serde(default)]
    pub crop_src: Crop,
    #[serde(default)]
    pub points: Vec<i64>,
    #[serde(default)]
    pub resize: [i64; 2],
    #[serde(default)]
    pub max_diff: f64,
    #[serde(default)]
    pub arbiter_max_r: f64,
}

/// Satu segmen [clip_start, clip_end, vod_start_s] (G7 clip→VOD).
pub type Segment = [f64; 3];

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct SrcFrameCacheSpec {
    pub dir: String,
    pub pattern: String,
}

/// Satu SFX (G1): nama + pita + durasi + kind + start + template.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct SfxSpec {
    pub band: [i64; 2],
    pub dur: i64,
    pub kind: String,
    pub name: String,
    pub start: i64,
    pub template: String,
}

/// Satu batas dominance (G4): boundary + kata pertama + toleransi.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DominanceSpec {
    pub boundary: i64,
    pub first_word: String,
    pub tol: i64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct EyeCheckSpec {
    pub frames: Vec<i64>,
    pub min_full_luma_outro: f64,
    pub min_full_luma_pre_outro: f64,
    pub min_game_luma: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct OutroSpec {
    pub frames: Vec<i64>,
    pub min_blue_frac: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CashPopSpec {
    #[serde(rename = "box")]
    pub box_: Crop,
    pub frame: i64,
    pub min_frac: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct BadgeSpec {
    #[serde(rename = "box")]
    pub box_: Crop,
    pub frame: i64,
    pub min_frac: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct FlashSpec {
    pub center: [i64; 2],
    pub f0: i64,
    pub f1: i64,
    pub min_lift: f64,
    pub radius: i64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct VfxSpec {
    /// [x, y, pop_frame] per sticker.
    pub stickers: Vec<[i64; 3]>,
    pub sticker_min_red: f64,
    #[serde(default)]
    pub cash_pop: Option<CashPopSpec>,
    #[serde(default)]
    pub badge: Option<BadgeSpec>,
    #[serde(default)]
    pub flash: Option<FlashSpec>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct ReferencesSpec {
    #[serde(default)]
    pub v5_final: Option<String>,
    #[serde(default)]
    pub v5_raw_dialog: String,
    /// Stage 3 (G7): VOD sumber (untuk ekstraksi frame bila cache kosong).
    #[serde(default)]
    pub vod: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DecompSpec {
    pub dialog_windows_frames: Vec<[i64; 2]>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct DuckingSpec {
    pub gap_frames: [i64; 2],
    pub gap_seconds: [f64; 2],
    pub min_dynamic_ratio: f64,
    pub scheming_template: String,
    pub voice_frames: [i64; 2],
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct BgmSpec {
    pub band: [i64; 2],
    pub dur: i64,
    pub name: String,
    pub start: i64,
    pub template: String,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct WordAuditSpec {
    pub min_count: i64,
    pub tol_frames: i64,
    #[serde(default)]
    pub total: i64,
}

#[derive(Debug, Clone, Deserialize, Default, JsonSchema)]
pub struct GatesSpec {
    /// Versi skema gates-spec.json (roadmap §6 — kebijakan di
    /// `schemas/README.md`). `None` (field tidak ada) = v1 — semua spec
    /// gates produksi saat ini. Loader saat ini TIDAK menolak versi tak
    /// dikenal (penolakan + `clip migrate` = pekerjaan terpisah).
    #[serde(default)]
    pub schema: Option<u32>,
    /// URI skema JSON untuk file ini (dipakai editor; loader mengabaikannya).
    #[serde(default, rename = "$schema")]
    pub schema_uri: Option<String>,
    pub render: String,
    #[serde(default)]
    pub base_dir: String,
    #[serde(default)]
    pub references: Option<ReferencesSpec>,
    #[serde(default)]
    pub words_file: String,
    #[serde(default)]
    pub decomp: Option<DecompSpec>,
    #[serde(default)]
    pub ducking: Option<DuckingSpec>,
    #[serde(default)]
    pub bgm: Vec<BgmSpec>,
    #[serde(default)]
    pub word_audit: Option<WordAuditSpec>,
    #[serde(default)]
    pub total_frames: i64,
    #[serde(default)]
    pub outro_start: i64,
    #[serde(default)]
    pub loudnorm: Option<LoudnormSpec>,
    #[serde(default)]
    pub dissolve: Option<DissolveSpec>,
    #[serde(default)]
    pub probes: Option<ProbesSpec>,
    #[serde(default)]
    pub eye_check: Option<EyeCheckSpec>,
    #[serde(default)]
    pub outro: Option<OutroSpec>,
    #[serde(default)]
    pub vfx: Option<VfxSpec>,
    // --- Stage 3 (G7/G1/G4) ---
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub src_frame_cache: Option<SrcFrameCacheSpec>,
    #[serde(default)]
    pub sfx: Vec<SfxSpec>,
    #[serde(default)]
    pub sfx_decomp_min_peak_baseline: f64,
    #[serde(default)]
    pub dominance: Vec<DominanceSpec>,
    #[serde(default)]
    pub dominance_corr_windows_frames: Vec<[i64; 2]>,
    #[serde(default)]
    pub dominance_corr0_min: f64,
}

impl GatesSpec {
    pub fn load(path: &std::path::Path) -> Result<GatesSpec, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("gagal membaca spec {}: {e}", path.display()))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("spec bukan JSON valid {}: {e}", path.display()))
    }
}

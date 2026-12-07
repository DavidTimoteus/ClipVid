//! Format spec klip ClipVid v1 — diputuskan Fase 3 (lihat LAPORAN_FASE3.md §1).
//!
//! Satu klip = satu file `clip.json` (data, bukan kode) yang di-parse ke
//! `ClipSpec` bertipe + divalidasi di load. Alasan singkat: agen klip menulis
//! data, bukan Rust (klip baru = salin clip.json + isi angka, tanpa recompile
//! untuk tiap ubah angka); validasi gagal di load dengan nama field-nya
//! (PRD FR-01); format yang sama dengan spec audit JSON Fase 2 + word-track
//! JSON fframes (satu format data untuk render + audit).
//!
//! Aturan keras format ini:
//! - TIDAK ADA angka yang ditebak: frame impact, window VOD, dan word timing
//!   harus berasal dari pengukuran (VTT asli / frame render).
//! - `deny_unknown_fields`: field yang salah ketik DITOLAK di load, bukan
//!   diam-diam diabaikan.
//! - Validasi bersifat struktural (file ada, rentang masuk akal, tidak
//!   tumpang tindih). Kebijakan campaign (mis. kanvas HARUS 1080x1920)
//!   ditegakkan oleh skill + gerbang, bukan validator — supaya builder tetap
//!   bisa dipakai untuk eksperimen ukuran lain bila Boss memerintahkan.

use schemars::JsonSchema;
use serde::Deserialize;
use std::path::{Path, PathBuf};

// ---------- konstanta desain (PRD FR-02: dissolve 0,5 dtk) ----------

/// Durasi cross-dissolve antar-segmen, detik. `Overlap::Previous(0.5)`.
pub const DISSOLVE_SEC: f64 = 0.5;

/// Versi skema clip.json saat ini (roadmap §6). Spec tanpa field `schema`
/// dianggap v1. Naikkan HANYA pada perubahan yang memecah kompatibilitas
/// (field wajib baru / hapus / ubah tipe) — lihat `schemas/README.md`.
/// v2 (7 Des 2026): `SegmentSpec.speed` — field opsional dengan default,
/// tapi loader kini MENOLAK versi tak dikenal (dulu diabaikan) + `clip
/// migrate` tersedia, jadi bump ini menandai "builder ini paham speed".
pub const SCHEMA_VERSION: u32 = 2;

/// URI `$schema` kanonis untuk clip.json (dipakai `clip migrate` saat
/// men-stamp file ke v2; `$id` di `schemas/clip-spec.schema.json` sama).
pub const SCHEMA_CANONICAL_URI: &str =
    "https://raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/clip-spec.schema.json";

/// Rentang `SegmentSpec.speed` yang valid (0,25×–4×). Alasan: fframes
/// `PlaybackSpeed` mengkuantisasi ke 1/1000 (0,25 = 250, presisi cukup);
/// di bawah 0,25× gerakan jadi slideshow + satu segmen 60 fps butuh
/// jendela VOD 4× durasi scene; di atas 4× nyaris tidak ada VOD yang
/// tercakup per frame + risiko blank (lihat validasi cakupan clip_window).
pub const SPEED_MIN: f64 = 0.25;
/// Lihat `SPEED_MIN`.
pub const SPEED_MAX: f64 = 4.0;

/// Geometri HitVfx (roadmap §9.5) — SATU sumber kebenaran untuk validator
/// (`ClipSpec::validate`) + renderer (`components::hit_vfx_svg`).
/// - `HIT_RING_MAX_RADIUS`: radius akhir ring di frame puncak (120px di
///   kanvas 1080×1920 — cincin 240px jelas terlihat tanpa menelan layar).
/// - `HIT_SPEED_LINE_LEN`: panjang garis kecepatan dari anchor.
/// - `HIT_FLASH_RADIUS`: radius glow flash (cahaya lembut, BUKAN oklusi —
///   seperti `gold_flash` full-screen yang sudah diterima sistem).
/// - `HIT_OCCLUSION_RADIUS`: radius lingkaran efek yang TIDAK BOLEH
///   menyentuh zona lindung (wajah/subtitle/badge/banner) = max(ring,
///   speed-lines) = 120. Dipilih supaya anchor contoh audit §9.5
///   [540, 980] pada spec Nyolong LOLOS: jarak ke subtitle (bawah y835)
///   = 145px > 120, ke banner (bawah y728) = 252px, ke badge (x≥770)
///   tidak bersinggungan — margin terketat 25px.
/// - `HIT_VFX_FRAMES`: durasi efek terpanjang (ring 12f); flash 1f naik +
///   8f turun, speed-lines 8f — lihat `hit_vfx_svg`.
pub const HIT_RING_MAX_RADIUS: f64 = 120.0;
pub const HIT_SPEED_LINE_LEN: f64 = 120.0;
pub const HIT_FLASH_RADIUS: f64 = 220.0;
pub const HIT_OCCLUSION_RADIUS: f64 = 120.0;
pub const HIT_VFX_FRAMES: usize = 12;
/// Durasi tiap komponen hit (frame): flash 8f, ring 12f (= HIT_VFX_FRAMES),
/// speed-lines 8f. Flash mencapai puncak DI frame impact (bukan naik
/// dulu — pukulan tidak menunggu), lalu meluruh linear.
pub const HIT_FLASH_FRAMES: usize = 8;
pub const HIT_RING_FRAMES: usize = 12;
pub const HIT_SPEED_LINES_FRAMES: usize = 8;

/// Toleransi perbandingan float untuk nilai yang dibulatkan ke 4 desimal
/// (semua waktu di spec ditulis dari frame/60 yang dibulatkan).
const EPS: f64 = 1e-3;

// ---------- spec ----------

/// Satu klip penuh. Field `_comment` / `note` diabaikan builder (untuk
/// catatan manusia di JSON, karena JSON tidak punya komentar).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClipSpec {
    /// Versi skema clip.json (roadmap §6 — kebijakan versioning di
    /// `schemas/README.md`). `None` (field tidak ada) = v1 — semua spec
    /// produksi saat ini. Versi yang dikenal loader ini: tidak ada (= v1),
    /// 1, 2 (`SCHEMA_VERSION`). Versi lain DITOLAK di load dengan pesan
    /// yang menyebut `clip migrate` — jangan render spec dari masa depan
    /// dengan builder yang tidak paham field barunya.
    #[serde(default)]
    pub schema: Option<u32>,
    /// URI skema JSON untuk file ini (mis. path `schemas/clip-spec.schema.json`
    /// — dipakai editor untuk autocomplete; loader mengabaikannya).
    #[serde(default, rename = "$schema")]
    pub schema_uri: Option<String>,
    /// Slug klip, mis. "nyolong". Dipakai nama output default + run report.
    pub clip: String,
    /// Judul YouTube (metadata — TIDAK di-render ke video).
    pub title: String,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    /// Jumlah frame total = sum(segmen) + outro.frames.
    pub total_frames: usize,
    /// File VOD tunggal (video+audio, metode Moni), basename di media dir.
    pub vod: String,
    pub facecam: FacecamSpec,
    pub gameplay: GameplaySpec,
    pub segments: Vec<SegmentSpec>,
    pub captions: CaptionsSpec,
    #[serde(default)]
    pub bgm: Vec<BgmSpec>,
    #[serde(default)]
    pub sfx: Vec<SfxSpec>,
    /// Hit gabungan SFX + VFX (roadmap §9.5): satu frame impact = satu
    /// SFX yang onset-nya TEPAT di frame itu + VFX (flash/ring/
    /// speed-lines) yang puncaknya di frame itu. Field opsional dengan
    /// default kosong — spec lama (tanpa `hits`) tetap valid dan
    /// me-render identik; TIDAK ada bump versi skema (tetap v2, kebijakan
    /// di `schemas/README.md`: field opsional baru = tidak bump).
    /// Alasan TIDAK bump: tidak ada field lama yang berubah arti/tipe,
    /// tidak ada field wajib baru; builder lama menolak spec berhits
    /// (`deny_unknown_fields`) — gagal-aman, bukan render diam-diam.
    #[serde(default)]
    pub hits: Vec<HitSpec>,
    pub vfx: VfxSpec,
    pub watermark: OverlaySpec,
    pub banner: BannerSpec,
    pub grain: GrainSpec,
    pub torn_cut: TornCutSpec,
    pub vignette: VignetteSpec,
    pub outro: OutroSpec,
    /// Trim master gain (dB) — dikalibrasi dari `audio analyze` + ebur128
    /// independen (bukan per-track normalize_lufs — PRD FR-05).
    pub master_gain_db: f32,
    /// Field yang BELUM diukur — status `TODO_MEASURE` (roadmap §9.1).
    /// Diisi `clip init` untuk semua yang tidak boleh ditebak (frame
    /// impact, hero words, master gain, VFX anchor, pilihan thumbnail
    /// akhir, geometri facecam/gameplay, timing kata interpolasi).
    /// Selama daftar ini tidak kosong, `validate()` MENOLAK render final
    /// — draf spec bisa di-parse + dibaca, tapi tidak bisa di-render.
    /// Cara menyelesaikan: ukur tiap field, isi nilainya, lalu HAPUS dari
    /// daftar ini. Daftar kosong = spec terukur penuh.
    ///
    /// Kompatibilitas: field opsional dengan default kosong — spec lama
    /// (tanpa field ini) tetap valid dan berperilaku sama; TIDAK ada bump
    /// versi skema (kebijakan di `schemas/README.md`: bump hanya untuk
    /// perubahan yang memecah kompatibilitas). Builder lama yang belum
    /// mengenal field ini menolak spec yang membawanya (`deny_unknown_fields`)
    /// — itu gagal-aman, bukan render diam-diam.
    #[serde(default)]
    pub todo_measure: Vec<String>,
    #[serde(rename = "_comment", default)]
    pub comment: Option<String>,
}

/// Facecam PiP: crop dari VOD asli + posisi tampil + clip rect.
/// `crop` bersifat dokumentasi (angka otoritatif = `display`, yang dihitung
/// dari crop + skala di RENCANA klip); builder memakai `display` + `clip_rect`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FacecamSpec {
    /// [x, y, w, h] kotak webcam dalam piksel VOD, mis. [1560, 820, 360, 180].
    pub crop: [f64; 4],
    /// [x, y, w, h] gambar facecam di kanvas (koordinat ABSOLUT).
    pub display: [f64; 4],
    /// [x, y, w, h] clip-path kanvas facecam, mis. [0, 0, 1080, 540].
    pub clip_rect: [f64; 4],
}

/// Gameplay utama (cover-fit). Sama seperti facecam: `display` + `clip_rect`
/// yang dipakai builder; `crop` dokumentasi.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GameplaySpec {
    /// [x, y, w, h] crop gameplay dalam piksel VOD, mis. [350, 0, 845, 1080].
    pub crop: [f64; 4],
    /// [x, y, w, h] gambar gameplay di kanvas (koordinat ABSOLUT).
    pub display: [f64; 4],
    /// [x, y, w, h] clip-path kanvas gameplay, mis. [0, 540, 1080, 1380].
    pub clip_rect: [f64; 4],
}

/// Satu segmen (scene). `scene_global_start` TIDAK disimpan — dihitung
/// builder dari frame kumulatif (dikurangi 30f bila fade_in, karena
/// `Overlap::Previous(0.5)` memperpanjang scene — LAPORAN_FASE1 §6.3).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SegmentSpec {
    pub name: String,
    /// Durasi segmen dalam frame (nominal, tanpa pre-roll dissolve).
    pub frames: usize,
    /// [start, end] detik VOD yang dimainkan Clip (TERMASUK 0,5 dtk pre-roll
    /// bila fade_in — jendela tayang + pre-roll).
    pub clip_window: [f64; 2],
    /// [start, end] detik global klip yang dicakup voice segmen ini.
    pub voice_window: [f64; 2],
    /// Detik VOD pada voice_window[0] (dipakai hitung offset voice track).
    pub vod_window_start: f64,
    /// Laju maju waktu-VOD GAMEPLAY di dalam segmen ini (slow-mo /
    /// fast-forward), 0.25..=4.0, default 1.0 (tidak ada di spec v1 =
    /// 1.0). 0.5 = setengah kecepatan: gameplay hanya menempuh
    /// `clip_window × speed` detik VOD selama segmen — sisanya "tertinggal"
    /// dari voice, BY DESIGN (preseden: Criminal Date v4 Remotion —
    /// slow-mo gameplay-only, gameplay ketinggalan voice ~1,5 dtk setelah
    /// zona, Boss terima).
    ///
    /// Yang TIDAK berubah: `frames`, `total_frames`, `scene_global_start`,
    /// `voice_window` — durasi klip tetap; yang berubah hanya berapa detik
    /// VOD yang dicakup gambar gameplay. Facecam TIDAK ikut (selalu 1×),
    /// voice/audio/caption/SFX/BGM tetap 1× (tidak di-stretch).
    /// Wiring: `components::SegmentScene::new` — `.speed()` HANYA pada
    /// Clip gameplay.
    ///
    /// Batas bawah implisit: `clip_window / speed` harus masih menutupi
    /// durasi scene (divalidasi — bila tidak, ekor segmen gameplay-nya
    /// kosong karena fframes `Clip::source_seconds` mengembalikan None
    /// melewati akhir klip).
    #[serde(default = "default_segment_speed")]
    pub speed: f64,
    pub grade: GradeSpec,
    pub fade_in: bool,
    pub fade_out: bool,
    #[serde(default)]
    pub push_in: Option<PushInSpec>,
    #[serde(default)]
    pub zoom_punch: Option<ZoomPunchSpec>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GradeSpec {
    pub sat: f64,
    pub con: f64,
    pub bri: f64,
}

/// Push-in gameplay linear (S1 Nyolong: 1.00 -> 1.05, origin absolut).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PushInSpec {
    pub from: f64,
    pub to: f64,
    /// [x, y] titik origin absolut kanvas, mis. [540, 1230].
    pub origin: [f64; 2],
}

/// Zoom-punch facecam (S3 Nyolong: snap 1.0 -> 1.12 di "Alhamdulillah").
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ZoomPunchSpec {
    pub scale: f64,
    /// Detik scene-local snap dimulai, mis. 1.1.
    pub snap_at: f64,
    /// Frame untuk snap (ease-out), mis. 6.
    pub snap_frames: usize,
    /// Detik scene-local hold berakhir / ramp-out dimulai, mis. 4.2833.
    pub hold_until: f64,
    /// Frame untuk ramp-out (ease-in-out), mis. 15.
    pub release_frames: usize,
    /// [x, y] titik origin absolut, mis. [345, 225] (pusat wajah facecam).
    pub origin: [f64; 2],
}

/// Subtitle kata-per-kata (komponen fframes `Captions`, file JSON word-track
/// dari VTT asli — timing TIDAK BOLEH difabrikasi).
///
/// Gaya v5 (standar Motion Klip, diukur dari frame render v5 Bugatti #12 —
/// lihat `components::render_captions_v5`): italic sintetis (skewX 12°),
/// kata hero 80px UPPERCASE saat aktif (emas gradasi + gloss), kata biasa
/// 72px, gradasi emas di kata aktif / putih di kata settled, stroke hitam
/// 6px (hero 7px) + depth, pop kata saat aktif, crossfade 5,4f ke settled.
/// Field `hero_words` / `hero_size` / `italic_skew_deg` / `word_gap`
/// mengaktifkan gaya itu; tanpa mereka (default) caption tetap gaya lama
/// (tegak, 1 ukuran, fill datar) supaya spec lama tetap me-render sama.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CaptionsSpec {
    /// File word-track JSON di media dir, mis. "nyolong_words.captions.json".
    pub file: String,
    /// Family font (di-resolve by family name, mis. "Kanit" — BUKAN "Kanit Black").
    pub font: String,
    /// File font di media dir (dicek keberadaannya), mis. "Kanit-Black.ttf".
    pub font_file: String,
    pub size: usize,
    pub weight: u16,
    pub line_height: f64,
    /// "Highlight" | "Karaoke" | "Reveal" | "Word" (default Reveal).
    pub mode: CaptionMode,
    /// "Global" | "Scene" (Motion Klip: Global — satu transkrip satu video).
    pub clock: CaptionClock,
    /// [x, y, w, h] rect caption di kanvas.
    pub rect: [f64; 4],
    /// Warna fill kata aktif / spoken (gaya LAMA — dipertahankan untuk
    /// kompatibilitas; renderer v5 memakai gradasi emas/putih tetap, lihat
    /// `components::V5_CAPTION_*`). Field ini tetap di-parse, tidak dipakai
    /// menggambar bila gaya v5 aktif.
    pub active: String,
    pub spoken: String,
    /// [warna, lebar] outline (gaya LAMA — renderer v5 memakai stroke
    /// 6px/7px tetap; field ini tetap di-parse).
    pub outline: (String, f64),
    /// Kata hero v5 — cocok persis dengan `text` di word-track (termasuk
    /// tanda baca, mis. "bug."), seperti `HERO` di `Bugatti12.tsx`.
    /// Kata hero tampil 80px dan UPPERCASE saat aktif.
    #[serde(default)]
    pub hero_words: Vec<String>,
    /// Ukuran font kata hero (v5: 80). None = `size` (tidak ada hero).
    #[serde(default)]
    pub hero_size: Option<usize>,
    /// Sudut italic sintetis (skewX, derajat) — v5: 12, diukur dari frame
    /// render v5 (shear-maximization atas "BUGATINYA" + "Bang,": 11,5–12°).
    /// 0 = tegak (gaya lama).
    #[serde(default)]
    pub italic_skew_deg: f64,
    /// Jarak antar-kata dalam px (v5: `margin-right: 30px`).
    #[serde(default = "default_word_gap")]
    pub word_gap: f64,
}

fn default_word_gap() -> f64 {
    30.0
}

/// Default `SegmentSpec.speed`: 1.0 (tanpa slow-mo). Dipakai serde
/// `default = ...` — `#[serde(default)]` polos pada f64 memberi 0.0,
/// yang BUKAN kecepatan valid.
fn default_segment_speed() -> f64 {
    1.0
}

impl CaptionsSpec {
    /// Ukuran font efektif kata hero (hero_size, atau size bila None).
    pub fn effective_hero_size(&self) -> usize {
        self.hero_size.unwrap_or(self.size)
    }

    /// Apakah teks kata ini hero (cocok persis — lihat `hero_words`).
    pub fn is_hero(&self, text: &str) -> bool {
        self.hero_words.iter().any(|h| h == text)
    }

    /// Apakah gaya caption v5 aktif (ada kata hero ATAU skew italic).
    pub fn is_v5_style(&self) -> bool {
        !self.hero_words.is_empty() || self.italic_skew_deg > 0.0
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, JsonSchema)]
pub enum CaptionMode {
    Highlight,
    Karaoke,
    Reveal,
    Word,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, JsonSchema)]
pub enum CaptionClock {
    Global,
    Scene,
}

/// Satu track BGM (bagian hook/setup/tarung).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BgmSpec {
    pub file: String,
    /// [start, end] detik global klip.
    pub start: f64,
    pub end: f64,
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    pub duck: DuckSpec,
}

/// Ducking BGM. `depth` = `Ducking { depth_db }` (mis. -6 dB);
/// `under_voice` = `duck_under_voice()` (-12 dB default fframes).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum DuckSpec {
    #[serde(rename = "none")]
    None,
    #[serde(rename = "under_voice")]
    UnderVoice,
    #[serde(rename = "depth")]
    Depth { db: f32 },
}

/// Satu SFX pada frame impact (onset 1-2f LEBIH AWAL dari kontak visual —
/// pelajaran Tawuran v2b/v2c: onset burst = kontak).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SfxSpec {
    pub file: String,
    /// Frame klip tempat SFX mulai (bukan detik — frame yang diukur).
    pub frame: usize,
    pub gain_db: f32,
}

/// Satu hit gabungan SFX + VFX (roadmap §9.5) — contoh kanonis dari audit:
///
/// ```json
/// { "frame": 472,
///   "sfx": { "file": "punch.wav", "gain_db": -3.0 },
///   "vfx": { "flash": true, "ring": true, "speed_lines": true,
///            "anchor": [540, 980] } }
/// ```
///
/// `frame` adalah SATU sumber kebenaran untuk selaras audio-visual:
/// onset SFX = `frame` (track audio mulai di `frame/fps`), puncak VFX =
/// `frame` (flash mencapai puncak 1f sesudahnya, ring mulai mengembang).
/// Prinsip yang sudah berlaku: SFX dibuktikan kehadiran + selaras frame
/// impact (gates G9) — hit yang SFX-nya tidak selaras VFX-nya tidak
/// pernah lolos audit telinga Boss.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HitSpec {
    /// Frame klip tempat hit terjadi (SFX onset + puncak VFX).
    pub frame: usize,
    pub sfx: HitSfxSpec,
    pub vfx: HitVfxSpec,
}

/// SFX di dalam satu hit — bentuknya sama dengan `SfxSpec` tanpa `frame`
/// (frame-nya milik hit, bukan SFX-nya).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HitSfxSpec {
    pub file: String,
    pub gain_db: f32,
}

/// VFX di dalam satu hit. Minimal SATU dari flash/ring/speed_lines harus
/// true (validator menolak hit tanpa efek). `anchor` = titik tumbukan di
/// kanvas (mis. titik kontak tangan + target) — validator memastikan
/// lingkaran efek (radius `HIT_OCCLUSION_RADIUS`) tidak menutupi wajah,
/// subtitle, badge, atau banner.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HitVfxSpec {
    pub flash: bool,
    pub ring: bool,
    pub speed_lines: bool,
    /// [x, y] titik tumbukan di kanvas 1080×1920.
    pub anchor: [f64; 2],
}

/// Semua VFX overlay (data-driven; animasinya perilaku tetap builder).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VfxSpec {
    /// Gaya bersama semua sticker (satu jenis sticker per klip).
    pub sticker_style: StickerStyle,
    #[serde(default)]
    pub stickers: Vec<StickerSpec>,
    #[serde(default)]
    pub badge: Option<BadgeSpec>,
    #[serde(default)]
    pub cash_pop: Option<CashPopSpec>,
    #[serde(default)]
    pub gold_flash: Option<GoldFlashSpec>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StickerStyle {
    pub w: f64,
    pub h: f64,
    pub font_size: f64,
    pub text_color: String,
    pub bg_color: String,
    pub border_color: String,
    pub border_width: f64,
    /// [dx, dy] bayangan datar (tanpa blur — lambat di CPU).
    pub shadow_offset: [f64; 2],
    pub shadow_opacity: f64,
    /// [dx, dy] offset teks dari sudut kiri-atas sticker.
    pub text_offset: [f64; 2],
    pub skew_deg: f64,
    /// Frame animasi pop-in (back.out dari skala pop_from_scale).
    pub pop_frames: usize,
    pub pop_from_scale: f64,
    pub back_out_s: f64,
    pub corner_radius: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StickerSpec {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub rot_deg: f64,
    pub pop_frame: usize,
    /// Frame terakhir sticker tampil (eksklusif).
    pub until_frame: usize,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BadgeSpec {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub font_size: f64,
    pub text_color: String,
    pub bg_color: String,
    pub bg_opacity: f64,
    pub border_color: String,
    pub border_width: f64,
    pub rot_deg: f64,
    /// [dx, dy] offset teks dari sudut kiri-atas badge.
    pub text_offset: [f64; 2],
    pub skew_deg: f64,
    pub pop_frame: usize,
    pub out_frame: usize,
    /// Frame terakhir badge tampil (eksklusif).
    pub until_frame: usize,
    pub corner_radius: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CashPopSpec {
    pub text: String,
    /// [cx, cy] titik origin skala (pusat pop).
    pub center: [f64; 2],
    /// [x, y] posisi teks (text-anchor middle).
    pub text_pos: [f64; 2],
    pub font_size: f64,
    pub fill: String,
    pub stroke: String,
    pub stroke_width: f64,
    pub skew_deg: f64,
    pub pop_frame: usize,
    pub out_start_frame: usize,
    pub out_end_frame: usize,
}

/// Flash emas radial di satu frame (mis. "Alhamdulillah" clip 568).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GoldFlashSpec {
    pub frame: usize,
    pub rise_frames: usize,
    pub fall_frames: usize,
    pub peak: f64,
}

/// Gambar overlay full-frame (watermark) pada rentang frame.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OverlaySpec {
    pub file: String,
    /// [start, end) frame tampil.
    pub frames: [usize; 2],
}

/// Banner (watermark resmi) — gambar di satu strip horizontal.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BannerSpec {
    pub file: String,
    /// [start, end) frame tampil.
    pub frames: [usize; 2],
    pub y: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GrainSpec {
    pub file: String,
    pub opacity: f64,
}

/// Tepi torn-cut putih di bawah facecam (poligon jagged — titik-titik
/// eksak disimpan sebagai data, bukan ditebak prosedural).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TornCutSpec {
    /// Titik poligon "x,y x,y ..." (termasuk penutup bawah).
    pub points: String,
    /// Frame terakhir torn-cut tampil (eksklusif, = outro_start).
    pub until_frame: usize,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VignetteSpec {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    /// Offset stop transparan (0..1), mis. 0.55.
    pub transparent_until: f64,
    /// Opasitas hitam maksimum di tepi, mis. 0.3.
    pub max_opacity: f64,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutroSpec {
    pub file: String,
    pub frames: usize,
    /// [start, end] detik file outro yang dimainkan.
    pub range: [f64; 2],
}

// ---------- word-track (captions file) ----------

/// Isi file word-track JSON (`cues[]` dari VTT asli). Voice chunks untuk
/// ducking DINAMIS diturunkan dari cue di sini — BUKAN di-hardcode di spec
/// (terbukti: 11 cue Nyolong == 11 CHUNKS hardcode Fase 1, persis).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CaptionsFile {
    pub cues: Vec<Cue>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub words: Vec<CueWord>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct CueWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

// ---------- hasil validasi ----------

#[derive(Debug, Default)]
pub struct Validation {
    /// Error = spec TIDAK BOLEH di-render (gagal di load).
    pub errors: Vec<String>,
    /// Warning = mencurigakan tapi bukan blocker (dicetak, render lanjut).
    pub warnings: Vec<String>,
}

impl Validation {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

// ---------- load + validate ----------

/// Versi `schema` yang dikenal loader ini: tidak ada (= v1), 1, 2.
/// Versi lain ditolak — spec dari builder yang lebih baru bisa membawa
/// field yang builder ini tidak pahami, jadi diam-diam mengabaikan versi
/// (perilaku lama) dilarang. Pesan menyebut `clip migrate` sebagai jalan
/// keluar (v1 → v2; versi > 2 butuh builder yang lebih baru).
pub fn check_schema_version(schema: Option<u32>) -> Result<(), String> {
    match schema {
        None | Some(1) | Some(2) => Ok(()),
        Some(v) => Err(format!(
            "schema: versi {v} tidak dikenal builder ini (dikenal: 1, 2) — \
             jangan render spec ini sebelum diperiksa; spec v1 (tanpa field \
             `schema`, atau `schema: 1`) dimigrasi dengan `clip migrate <file>`; \
             versi {v} > {SCHEMA_VERSION} butuh builder ClipVid yang lebih baru"
        )),
    }
}

impl ClipSpec {
    /// Baca + parse clip.json. Error di sini = JSON tidak valid / field
    /// tidak dikenal (deny_unknown_fields) / tipe salah — dengan pesan serde
    /// — ATAU versi `schema` tak dikenal (lihat `check_schema_version`).
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("baca spec {}: {e}", path.display()))?;
        Self::load_str(&text, &path.display().to_string())
    }

    /// Parse clip.json dari string (dipakai `load` + `clip migrate` untuk
    /// memverifikasi hasil migrasi tanpa tulis file dulu).
    pub fn load_str(text: &str, what: &str) -> Result<Self, String> {
        let spec: Self =
            serde_json::from_str(text).map_err(|e| format!("parse spec {what}: {e}"))?;
        check_schema_version(spec.schema)?;
        Ok(spec)
    }

    /// Durasi total klip dalam detik.
    pub fn total_seconds(&self) -> f64 {
        self.total_frames as f64 / self.fps as f64
    }

    /// Detik global tempat scene ke-i mulai di video (durasi scene =
    /// frames + 30f bila fade_in — Overlap::Previous memperpanjang scene).
    /// S1 = 0; S2 Nyolong = (452-30)/60 = 7.0333; S3 = (532-30)/60 = 8.3667.
    pub fn scene_global_start(&self, index: usize) -> f64 {
        let overlap = (self.fps as f64 * DISSOLVE_SEC).round() as usize;
        let mut frames_before = 0usize;
        for (i, seg) in self.segments.iter().enumerate() {
            if i == index {
                break;
            }
            frames_before += seg.frames;
        }
        let mut start = frames_before as f64 / self.fps as f64;
        if self.segments[index].fade_in {
            start -= overlap as f64 / self.fps as f64;
        }
        start
    }

    /// Detik global tempat scene ke-i berakhir (start + panjang sebenarnya).
    pub fn scene_global_end(&self, index: usize) -> f64 {
        let overlap = (self.fps as f64 * DISSOLVE_SEC).round() as usize;
        let seg = &self.segments[index];
        let real_frames = seg.frames + if seg.fade_in { overlap } else { 0 };
        self.scene_global_start(index) + real_frames as f64 / self.fps as f64
    }

    /// Validasi struktural penuh (termasuk file media + isi captions file).
    /// Mengembalikan error (gagal load) + warning (cetak, lanjut).
    pub fn validate(&self, media_dir: &Path) -> Validation {
        let mut v = Validation::default();
        let err = |v: &mut Validation, msg: String| v.errors.push(msg);
        let warn = |v: &mut Validation, msg: String| v.warnings.push(msg);

        // TODO_MEASURE (roadmap §9.1): draf `clip init` belum boleh
        // di-render final selama ada field yang belum diukur — penolakan
        // ini di depan supaya pesannya tidak tenggelam di antara error
        // struktural lain.
        if !self.todo_measure.is_empty() {
            err(
                &mut v,
                format!(
                    "TODO_MEASURE masih tersisa ({}): {} — ukur tiap field, isi nilainya, lalu hapus dari `todo_measure`; render final DITOLAK sampai daftar ini kosong",
                    self.todo_measure.len(),
                    self.todo_measure.join(", ")
                ),
            );
        }

        if self.clip.trim().is_empty() {
            err(&mut v, "clip: slug kosong".into());
        }
        if self.title.trim().is_empty() {
            err(&mut v, "title: judul kosong".into());
        }
        if !(1..=120).contains(&self.fps) {
            err(&mut v, format!("fps: {} di luar 1..=120", self.fps));
        }
        if self.width == 0 || self.height == 0 {
            err(
                &mut v,
                format!("canvas: {}x{} tidak valid", self.width, self.height),
            );
        }
        if self.width != 1080 || self.height != 1920 {
            warn(
                &mut v,
                format!(
                    "canvas: {}x{} bukan 1080x1920 (standar Motion Klip) — lanjut, tapi gerbang + Boss yang menilai",
                    self.width, self.height
                ),
            );
        }
        if self.segments.is_empty() {
            err(
                &mut v,
                "segments: kosong — klip butuh minimal 1 segmen".into(),
            );
        }
        let seg_frames: usize = self.segments.iter().map(|s| s.frames).sum();
        if seg_frames + self.outro.frames != self.total_frames {
            err(
                &mut v,
                format!(
                    "total_frames: {} != sum(segmen {}f) + outro ({}f) = {}",
                    self.total_frames,
                    seg_frames,
                    self.outro.frames,
                    seg_frames + self.outro.frames
                ),
            );
        }

        // File media harus ada di media dir.
        let need_file = |v: &mut Validation, field: &str, file: &str| {
            if file.trim().is_empty() {
                v.errors.push(format!("{field}: nama file kosong"));
            } else if !media_dir.join(file).is_file() {
                v.errors.push(format!(
                    "{field}: file '{file}' tidak ada di {}",
                    media_dir.display()
                ));
            }
        };
        need_file(&mut v, "vod", &self.vod);
        need_file(&mut v, "captions.file", &self.captions.file);
        need_file(&mut v, "captions.font_file", &self.captions.font_file);
        need_file(&mut v, "outro.file", &self.outro.file);
        need_file(&mut v, "watermark.file", &self.watermark.file);
        need_file(&mut v, "banner.file", &self.banner.file);
        need_file(&mut v, "grain.file", &self.grain.file);
        for (i, b) in self.bgm.iter().enumerate() {
            need_file(&mut v, &format!("bgm[{i}].file"), &b.file);
        }
        for (i, s) in self.sfx.iter().enumerate() {
            need_file(&mut v, &format!("sfx[{i}].file"), &s.file);
        }
        for (i, h) in self.hits.iter().enumerate() {
            need_file(&mut v, &format!("hits[{i}].sfx.file"), &h.sfx.file);
        }

        // Segmen.
        for (i, seg) in self.segments.iter().enumerate() {
            let p = format!("segments[{i}] ({})", seg.name);
            if seg.frames == 0 {
                err(&mut v, format!("{p}.frames: 0"));
            }
            if seg.clip_window[1] <= seg.clip_window[0] || seg.clip_window[0] < 0.0 {
                err(
                    &mut v,
                    format!("{p}.clip_window: {:?} tidak valid", seg.clip_window),
                );
            }
            // Slow-mo (v2): rentang + cakupan. Di luar 0.25..=4.0 ditolak
            // (lihat SPEED_MIN/SPEED_MAX untuk alasannya); NaN juga
            // tertolak karena `contains` mengembalikan false untuk NaN.
            if !(SPEED_MIN..=SPEED_MAX).contains(&seg.speed) {
                err(
                    &mut v,
                    format!(
                        "{p}.speed: {} di luar {SPEED_MIN}..={SPEED_MAX} (0.5 = setengah kecepatan)",
                        seg.speed
                    ),
                );
            } else {
                // Cakupan clip_window: gameplay menempuh clip_window/speed
                // detik VOD selama scene; bila kurang dari durasi scene,
                // ekor segmen gameplay-nya KOSONG (fframes Clip mengembalikan
                // None melewati akhir klip). Toleransi 1 frame untuk
                // pembulatan 4 desimal (Nyolong S1/S3 di 1× sudah defisit
                // ~0,003 dtk dan tetap valid — ekornya tertutup dissolve).
                let overlap = (self.fps as f64 * DISSOLVE_SEC).round() as usize;
                let real_frames = seg.frames + if seg.fade_in { overlap } else { 0 };
                let scene_dur = real_frames as f64 / self.fps as f64;
                let covered = (seg.clip_window[1] - seg.clip_window[0]) / seg.speed;
                if covered < scene_dur - 1.0 / self.fps as f64 - EPS {
                    err(
                        &mut v,
                        format!(
                            "{p}.speed: {} terlalu cepat untuk clip_window {:?} — gameplay hanya menutupi {covered:.4}s VOD dari durasi scene {scene_dur:.4}s (ekor segmen akan kosong); perpanjang clip_window atau turunkan speed",
                            seg.speed, seg.clip_window
                        ),
                    );
                }
            }
            if seg.voice_window[1] <= seg.voice_window[0] || seg.voice_window[0] < 0.0 {
                err(
                    &mut v,
                    format!("{p}.voice_window: {:?} tidak valid", seg.voice_window),
                );
            }
            if seg.vod_window_start < seg.clip_window[0] - EPS
                || seg.vod_window_start >= seg.clip_window[1] + EPS
            {
                err(
                    &mut v,
                    format!(
                        "{p}.vod_window_start: {} di luar clip_window {:?}",
                        seg.vod_window_start, seg.clip_window
                    ),
                );
            }
            let pre_roll = seg.vod_window_start - seg.clip_window[0];
            if seg.fade_in && (pre_roll - DISSOLVE_SEC).abs() > EPS {
                err(
                    &mut v,
                    format!(
                        "{p}: fade_in tapi pre-roll {pre_roll:.4}s != dissolve {DISSOLVE_SEC}s (clip_window harus mulai 0,5 dtk sebelum vod_window_start)"
                    ),
                );
            }
            if !seg.fade_in && pre_roll.abs() > EPS {
                err(
                    &mut v,
                    format!(
                        "{p}: tanpa fade_in tapi pre-roll {pre_roll:.4}s != 0 (clip_window harus == vod_window_start)"
                    ),
                );
            }
            if seg.voice_window[0] < self.scene_global_start(i) - EPS
                || seg.voice_window[1] > self.scene_global_end(i) + EPS
            {
                err(
                    &mut v,
                    format!(
                        "{p}.voice_window: {:?} di luar jangkauan scene [{:.4}, {:.4}]",
                        seg.voice_window,
                        self.scene_global_start(i),
                        self.scene_global_end(i)
                    ),
                );
            }
            if !(0.2..=3.0).contains(&seg.grade.sat)
                || !(0.2..=3.0).contains(&seg.grade.con)
                || !(0.2..=3.0).contains(&seg.grade.bri)
            {
                err(
                    &mut v,
                    format!(
                        "{p}.grade: sat/con/bri {:?} di luar 0.2..=3.0",
                        (seg.grade.sat, seg.grade.con, seg.grade.bri)
                    ),
                );
            }
            if let Some(pu) = &seg.push_in
                && (pu.from <= 0.0 || pu.to <= 0.0)
            {
                err(&mut v, format!("{p}.push_in: skala harus > 0"));
            }
            if let Some(zp) = &seg.zoom_punch
                && (zp.scale <= 0.0 || zp.snap_at < 0.0 || zp.hold_until <= zp.snap_at)
            {
                err(&mut v, format!("{p}.zoom_punch: parameter tidak valid"));
            }
        }
        if let Some(first) = self.segments.first()
            && first.fade_in
        {
            err(
                &mut v,
                "segments[0].fade_in: segmen pertama tidak boleh fade_in (tidak ada scene sebelumnya untuk dissolve)".into(),
            );
        }
        if let Some(last) = self.segments.last()
            && last.fade_out
        {
            err(
                &mut v,
                "segments[-1].fade_out: segmen terakhir tidak boleh fade_out (outro langsung setelahnya — fade akan menghitamkan sebelum outro)".into(),
            );
        }
        for w in self.segments.windows(2) {
            if w[0].voice_window[1] > w[1].voice_window[0] + EPS {
                err(
                    &mut v,
                    format!(
                        "voice_window tumpang tindih: {} {:?} vs {} {:?}",
                        w[0].name, w[0].voice_window, w[1].name, w[1].voice_window
                    ),
                );
            }
            if (w[1].voice_window[0] - w[0].voice_window[1]).abs() > EPS {
                warn(
                    &mut v,
                    format!(
                        "voice_window ada gap {:.4}s antara {} dan {} (cek: voice hilang di situ?)",
                        w[1].voice_window[0] - w[0].voice_window[1],
                        w[0].name,
                        w[1].name
                    ),
                );
            }
        }

        // Captions.
        let cap = &self.captions;
        if !(10..=200).contains(&cap.size) {
            err(
                &mut v,
                format!("captions.size: {} di luar 10..=200", cap.size),
            );
        }
        if !(100..=1000).contains(&cap.weight) {
            err(
                &mut v,
                format!("captions.weight: {} di luar 100..=1000", cap.weight),
            );
        }
        if !(0.5..=3.0).contains(&cap.line_height) {
            err(
                &mut v,
                format!(
                    "captions.line_height: {} di luar 0.5..=3.0",
                    cap.line_height
                ),
            );
        }
        // Gaya caption v5 (field baru — default = gaya lama, tetap valid).
        if let Some(hs) = cap.hero_size
            && !(10..=200).contains(&hs)
        {
            err(&mut v, format!("captions.hero_size: {hs} di luar 10..=200"));
        }
        if !(0.0..=30.0).contains(&cap.italic_skew_deg) {
            err(
                &mut v,
                format!(
                    "captions.italic_skew_deg: {} di luar 0..=30",
                    cap.italic_skew_deg
                ),
            );
        }
        if !(0.0..=100.0).contains(&cap.word_gap) {
            err(
                &mut v,
                format!("captions.word_gap: {} di luar 0..=100", cap.word_gap),
            );
        }
        for h in &cap.hero_words {
            if h.trim().is_empty() {
                err(&mut v, "captions.hero_words: ada kata hero kosong".into());
            }
        }
        let r = cap.rect;
        if r[0] < 0.0
            || r[1] < 0.0
            || r[2] <= 0.0
            || r[3] <= 0.0
            || r[0] + r[2] > self.width as f64 + EPS
            || r[1] + r[3] > self.height as f64 + EPS
        {
            err(&mut v, format!("captions.rect: {r:?} di luar kanvas"));
        }
        // Isi file captions (cue = voice chunk untuk ducking).
        match load_captions_file(&media_dir.join(&cap.file)) {
            Ok(cues) => {
                let cue_errs = validate_cues(&cues);
                for e in cue_errs {
                    err(&mut v, format!("captions.file: {e}"));
                }
            }
            Err(e) => err(&mut v, format!("captions.file: {e}")),
        }

        // BGM.
        for (i, b) in self.bgm.iter().enumerate() {
            let p = format!("bgm[{i}] ({})", b.file);
            if b.end <= b.start || b.start < 0.0 || b.end > self.total_seconds() + EPS {
                err(
                    &mut v,
                    format!("{p}: range [{}, {}] di luar klip", b.start, b.end),
                );
            }
            if b.fade_in < 0.0 || b.fade_out < 0.0 || b.fade_in + b.fade_out >= (b.end - b.start) {
                err(&mut v, format!("{p}: fade_in/fade_out tidak valid"));
            }
            if let DuckSpec::Depth { db } = b.duck
                && !(-30.0..=0.0).contains(&db)
            {
                err(&mut v, format!("{p}.duck.db: {db} di luar -30..=0"));
            }
        }

        // SFX.
        for (i, s) in self.sfx.iter().enumerate() {
            if s.frame >= self.total_frames {
                err(
                    &mut v,
                    format!(
                        "sfx[{i}] ({}): frame {} di luar klip (total {})",
                        s.file, s.frame, self.total_frames
                    ),
                );
            }
            if !(-60.0..=12.0).contains(&s.gain_db) {
                err(
                    &mut v,
                    format!("sfx[{i}].gain_db: {} di luar -60..=12", s.gain_db),
                );
            }
        }

        // Hits (§9.5): SFX + VFX dalam satu frame impact.
        //
        // Aturan oklusi — TIDAK ADA aturan VFX-menutupi sebelum ini
        // (validator lama hanya mengecek rect di dalam kanvas), jadi aturan
        // ini BARU dan didefinisikan di sini:
        // - Zona lindung = rect yang TIDAK BOLEH disentuh lingkaran efek
        //   (radius HIT_OCCLUSION_RADIUS di sekitar anchor): facecam
        //   (clip_rect = area wajah yang tampil di kanvas), subtitle
        //   (captions.rect), badge, banner (full-width, y..y+height).
        // - Watermark TIDAK masuk zona lindung: ia full-frame + VFX
        //   di-render DI BAWAH watermark (z-order), jadi VFX tidak pernah
        //   menutupinya; flash glow juga cahaya lembut, bukan oklusi.
        // - Gameplay juga bukan zona lindung: hit MEMANG mendarat di
        //   aksi gameplay (itulah gunanya anchor).
        // - Anchor sendiri harus di dalam kanvas; lingkaran boleh
        //   melewati tepi kanvas (ter-clip, bukan error).
        let circle_hits_rect = |cx: f64, cy: f64, r: f64, rect: [f64; 4]| -> bool {
            let nx = cx.clamp(rect[0], rect[0] + rect[2]);
            let ny = cy.clamp(rect[1], rect[1] + rect[3]);
            (cx - nx).powi(2) + (cy - ny).powi(2) < r * r
        };
        let mut protected: Vec<(&str, [f64; 4])> = vec![
            ("facecam", self.facecam.clip_rect),
            ("subtitle", self.captions.rect),
            (
                "banner",
                [0.0, self.banner.y, self.width as f64, self.banner.height],
            ),
        ];
        if let Some(b) = &self.vfx.badge {
            protected.push(("badge", [b.x, b.y, b.w, b.h]));
        }
        for (i, h) in self.hits.iter().enumerate() {
            let p = format!("hits[{i}] (frame {})", h.frame);
            if h.frame >= self.total_frames {
                err(
                    &mut v,
                    format!(
                        "{p}: frame {} di luar klip (total {})",
                        h.frame, self.total_frames
                    ),
                );
            }
            if h.sfx.file.trim().is_empty() {
                err(&mut v, format!("{p}.sfx.file: nama file kosong"));
            }
            if !(-60.0..=12.0).contains(&h.sfx.gain_db) {
                err(
                    &mut v,
                    format!("{p}.sfx.gain_db: {} di luar -60..=12", h.sfx.gain_db),
                );
            }
            if !h.vfx.flash && !h.vfx.ring && !h.vfx.speed_lines {
                err(
                    &mut v,
                    format!(
                        "{p}.vfx: tanpa efek (flash/ring/speed_lines semua false) — hit tanpa VFX bukan hit"
                    ),
                );
            }
            let (ax, ay) = (h.vfx.anchor[0], h.vfx.anchor[1]);
            if !(0.0..=self.width as f64).contains(&ax) || !(0.0..=self.height as f64).contains(&ay)
            {
                err(
                    &mut v,
                    format!(
                        "{p}.vfx.anchor: [{ax}, {ay}] di luar kanvas {}x{}",
                        self.width, self.height
                    ),
                );
            }
            for (name, rect) in &protected {
                if circle_hits_rect(ax, ay, HIT_OCCLUSION_RADIUS, *rect) {
                    err(
                        &mut v,
                        format!(
                            "{p}.vfx: lingkaran efek (r={HIT_OCCLUSION_RADIUS} di sekitar anchor [{ax}, {ay}]) menutupi {name} {rect:?} — geser anchor menjauhi {name}"
                        ),
                    );
                }
            }
            // SFX ganda = bunyi ganda: hit yang (frame, file)-nya sama
            // dengan SFX biasa / hit lain akan memutar file itu 2× di
            // frame yang sama (audio() menambah track untuk keduanya).
            for s in self.sfx.iter() {
                if s.frame == h.frame && s.file == h.sfx.file {
                    err(
                        &mut v,
                        format!(
                            "{p}.sfx: file '{}' sudah ada di sfx[] pada frame yang sama — SFX akan berbunyi 2×; hapus salah satunya",
                            h.sfx.file
                        ),
                    );
                }
            }
            for (j, h2) in self.hits.iter().enumerate() {
                if j < i && h2.frame == h.frame && h2.sfx.file == h.sfx.file {
                    err(
                        &mut v,
                        format!(
                            "{p}.sfx: duplikat hits[{j}] (frame + file sama) — SFX akan berbunyi 2×"
                        ),
                    );
                }
            }
        }

        // VFX.
        let check_rect = |v: &mut Validation, what: &str, x: f64, y: f64, w: f64, h: f64| {
            if x < 0.0
                || y < 0.0
                || x + w > self.width as f64 + EPS
                || y + h > self.height as f64 + EPS
            {
                v.errors.push(format!(
                    "{what}: rect ({x}, {y}, {w}, {h}) di luar kanvas {}x{}",
                    self.width, self.height
                ));
            }
        };
        let st = &self.vfx.sticker_style;
        if st.w <= 0.0 || st.h <= 0.0 || st.font_size <= 0.0 {
            err(&mut v, "vfx.sticker_style: w/h/font_size harus > 0".into());
        }
        for (i, s) in self.vfx.stickers.iter().enumerate() {
            check_rect(&mut v, &format!("vfx.stickers[{i}]"), s.x, s.y, st.w, st.h);
            if s.pop_frame >= self.total_frames || s.until_frame > self.total_frames {
                err(
                    &mut v,
                    format!("vfx.stickers[{i}]: pop/until_frame di luar klip"),
                );
            }
            if s.until_frame <= s.pop_frame {
                err(
                    &mut v,
                    format!("vfx.stickers[{i}]: until_frame <= pop_frame"),
                );
            }
        }
        if let Some(b) = &self.vfx.badge {
            check_rect(&mut v, "vfx.badge", b.x, b.y, b.w, b.h);
            if b.pop_frame >= self.total_frames
                || b.out_frame > self.total_frames
                || b.until_frame > self.total_frames
            {
                err(&mut v, "vfx.badge: pop/out/until_frame di luar klip".into());
            }
        }
        if let Some(c) = &self.vfx.cash_pop {
            if c.center[0] < 0.0
                || c.center[0] > self.width as f64
                || c.center[1] < 0.0
                || c.center[1] > self.height as f64
            {
                err(&mut v, "vfx.cash_pop.center: di luar kanvas".into());
            }
            if c.pop_frame >= self.total_frames || c.out_end_frame > self.total_frames {
                err(&mut v, "vfx.cash_pop: pop/out_frame di luar klip".into());
            }
        }
        if let Some(g) = &self.vfx.gold_flash
            && (g.frame >= self.total_frames || !(0.0..=1.0).contains(&g.peak))
        {
            err(&mut v, "vfx.gold_flash: frame/peak tidak valid".into());
        }

        // Overlay / grain / torn-cut / vignette / outro.
        let check_frames = |v: &mut Validation, what: &str, f: [usize; 2]| {
            if f[0] >= f[1] || f[1] > self.total_frames {
                v.errors.push(format!(
                    "{what}: frames {f:?} di luar klip (total {})",
                    self.total_frames
                ));
            }
        };
        check_frames(&mut v, "watermark.frames", self.watermark.frames);
        check_frames(&mut v, "banner.frames", self.banner.frames);
        if !(0.0..=1.0).contains(&self.grain.opacity) {
            err(
                &mut v,
                format!("grain.opacity: {} di luar 0..=1", self.grain.opacity),
            );
        }
        if self.torn_cut.until_frame > self.total_frames {
            err(
                &mut v,
                format!(
                    "torn_cut.until_frame: {} di luar klip",
                    self.torn_cut.until_frame
                ),
            );
        }
        let n_points = self
            .torn_cut
            .points
            .split_whitespace()
            .filter(|p| p.contains(','))
            .count();
        if n_points < 4 {
            err(
                &mut v,
                "torn_cut.points: butuh minimal 4 titik 'x,y'".into(),
            );
        }
        let vg = &self.vignette;
        if !(0.0..=1.0).contains(&vg.cx)
            || !(0.0..=1.0).contains(&vg.cy)
            || !(0.0..=2.0).contains(&vg.r)
            || !(0.0..1.0).contains(&vg.transparent_until)
            || !(0.0..=1.0).contains(&vg.max_opacity)
        {
            err(&mut v, "vignette: parameter di luar rentang".into());
        }
        if self.outro.frames == 0 {
            err(&mut v, "outro.frames: 0".into());
        }
        if self.outro.range[1] <= self.outro.range[0] || self.outro.range[0] < 0.0 {
            err(
                &mut v,
                format!("outro.range: {:?} tidak valid", self.outro.range),
            );
        }
        if !(-40.0..=6.0).contains(&self.master_gain_db) {
            err(
                &mut v,
                format!("master_gain_db: {} di luar -40..=6", self.master_gain_db),
            );
        }

        v
    }
}

/// Baca file word-track JSON.
pub fn load_captions_file(path: &Path) -> Result<Vec<Cue>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("baca {}: {e}", path.display()))?;
    let file: CaptionsFile =
        serde_json::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))?;
    Ok(file.cues)
}

/// Validasi cue word-track (aturan parser fframes: kata berurutan, tidak
/// tumpang tindih, di dalam cue-nya). Dipakai validator spec + builder.
pub fn validate_cues(cues: &[Cue]) -> Vec<String> {
    let mut errs = Vec::new();
    if cues.is_empty() {
        errs.push("cues kosong".into());
        return errs;
    }
    for (i, cue) in cues.iter().enumerate() {
        if cue.end <= cue.start {
            errs.push(format!("cues[{i}]: end <= start"));
        }
        if cue.words.is_empty() {
            errs.push(format!("cues[{i}]: tidak ada kata"));
        }
        for (j, w) in cue.words.iter().enumerate() {
            if w.text.trim().is_empty() {
                errs.push(format!("cues[{i}].words[{j}]: teks kosong"));
            }
            if w.start < cue.start - EPS || w.end > cue.end + EPS || w.end <= w.start {
                errs.push(format!(
                    "cues[{i}].words[{j}] ('{}'): [{}, {}] di luar cue [{}, {}]",
                    w.text, w.start, w.end, cue.start, cue.end
                ));
            }
        }
        for w in cue.words.windows(2) {
            if w[1].start < w[0].end - EPS {
                errs.push(format!(
                    "cues[{i}]: kata '{}' dan '{}' tumpang tindih",
                    w[0].text, w[1].text
                ));
            }
        }
    }
    for w in cues.windows(2) {
        if w[1].start < w[0].end - EPS {
            errs.push(format!(
                "cues tumpang tindih: [{}, {}] vs [{}, {}]",
                w[0].start, w[0].end, w[1].start, w[1].end
            ));
        }
    }
    errs
}

/// Path default media dir untuk sebuah spec: `<dir-spec>/media` bila ada,
/// kalau tidak `media` (CWD) — sama seperti Fase 1 (`FFRAMES_MEDIA_DIR`
/// tetap didahulukan bila di-set).
pub fn default_media_dir(spec_path: &Path) -> PathBuf {
    if let Ok(dir) = std::env::var("FFRAMES_MEDIA_DIR") {
        return PathBuf::from(dir);
    }
    let spec_dir = spec_path.parent().unwrap_or(Path::new("."));
    let candidate = spec_dir.join("media");
    if candidate.is_dir() {
        candidate
    } else {
        PathBuf::from("media")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_paths() -> (PathBuf, PathBuf) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/nyolong");
        (base.join("clip.json"), base.join("media"))
    }

    fn load_example() -> ClipSpec {
        let (spec_path, _) = example_paths();
        ClipSpec::load(&spec_path).expect("contoh spec Nyolong harus bisa di-parse")
    }

    /// Media dir fixture untuk test yang memanggil `validate()` sampai
    /// `is_ok()`: CI (checkout segar) TIDAK punya file media asli —
    /// VOD multi-GB, outro .mp4, font, dan PNG watermark hidup di
    /// `fase1-prototype/media/` (di luar repo, tidak bisa di-commit).
    /// Fixture ini menyalin file captions ASLI dari contoh Nyolong
    /// (satu-satunya file media yang isinya ikut divalidasi — cue
    /// di-parse + dicek urutannya) dan membuat placeholder KOSONG untuk
    /// semua file lain yang dirujuk spec — `validate()` hanya mengecek
    /// keberadaannya (`is_file()`), bukan isinya. Jadi validasi numerik
    /// dan captions tetap diuji dengan data asli, tanpa dependensi file
    /// di luar repo.
    ///
    /// `tag` membedakan dir tiap test (nextest jalan paralel dalam
    /// satu proses).
    fn fixture_media_dir(spec: &ClipSpec, tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("clipvid-spec-test-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("buat fixture media dir");
        // Captions asli (repo) — disalin, bukan ditulis ulang.
        let (_, real_media) = example_paths();
        std::fs::copy(
            real_media.join(&spec.captions.file),
            dir.join(&spec.captions.file),
        )
        .expect("salin captions fixture");
        // Placeholder kosong untuk semua file lain yang dirujuk spec.
        let touch = |name: &str| {
            if !name.trim().is_empty() {
                let p = dir.join(name);
                if !p.exists() {
                    std::fs::write(&p, b"").expect("buat placeholder media");
                }
            }
        };
        touch(&spec.vod);
        touch(&spec.captions.font_file);
        touch(&spec.outro.file);
        touch(&spec.watermark.file);
        touch(&spec.banner.file);
        touch(&spec.grain.file);
        for b in &spec.bgm {
            touch(&b.file);
        }
        for s in &spec.sfx {
            touch(&s.file);
        }
        dir
    }

    #[test]
    fn valid_nyolong_spec_passes() {
        let spec = load_example();
        let media_dir = fixture_media_dir(&spec, "nyolong");
        let v = spec.validate(&media_dir);
        assert!(
            v.is_ok(),
            "spec contoh harus lolos validasi, error: {:?} (warning: {:?})",
            v.errors,
            v.warnings
        );
        assert_eq!(spec.total_frames, 1014);
        assert_eq!(spec.segments.len(), 3);
    }

    /// Hit §9.5 bentuk kanonis audit (frame 472, punch, anchor
    /// [540, 980]) LOLOS pada spec Nyolong — kalibrasi radius oklusi:
    /// anchor ini 145px dari subtitle, 252px dari banner, di luar badge.
    /// File SFX memakai `sfx_kaching.wav` (sudah ada di fixture media).
    #[test]
    fn hit_audit_example_passes_on_nyolong() {
        let mut spec = load_example();
        spec.hits.push(HitSpec {
            frame: 472,
            sfx: HitSfxSpec {
                file: "sfx_kaching.wav".into(),
                gain_db: -3.0,
            },
            vfx: HitVfxSpec {
                flash: true,
                ring: true,
                speed_lines: true,
                anchor: [540.0, 980.0],
            },
        });
        let media_dir = fixture_media_dir(&spec, "hit-ok");
        let v = spec.validate(&media_dir);
        assert!(
            v.is_ok(),
            "hit contoh audit harus lolos, error: {:?}",
            v.errors
        );
        // Bentuk JSON §9.5 persis (frame/sfx/vfx) ter-parse ke HitSpec.
        let hit: HitSpec = serde_json::from_str(
            r#"{"frame": 472, "sfx": {"file": "punch.wav", "gain_db": -3.0},
                "vfx": {"flash": true, "ring": true, "speed_lines": true,
                        "anchor": [540, 980]}}"#,
        )
        .expect("JSON hit §9.5 harus ter-parse");
        assert_eq!(hit.frame, 472);
        assert_eq!(hit.sfx.file, "punch.wav");
        assert!(hit.vfx.ring);
        assert_eq!(hit.vfx.anchor, [540.0, 980.0]);
    }

    fn spec_with_hit(frame: usize, anchor: [f64; 2]) -> (ClipSpec, PathBuf) {
        let mut spec = load_example();
        spec.hits.push(HitSpec {
            frame,
            sfx: HitSfxSpec {
                file: "sfx_kaching.wav".into(),
                gain_db: -3.0,
            },
            vfx: HitVfxSpec {
                flash: true,
                ring: true,
                speed_lines: true,
                anchor,
            },
        });
        let media_dir = fixture_media_dir(
            &spec,
            &format!("hit-{frame}-{}-{}", anchor[0] as i64, anchor[1] as i64),
        );
        (spec, media_dir)
    }

    fn assert_hit_rejected(spec: &ClipSpec, media_dir: &Path, needle: &str) {
        let v = spec.validate(media_dir);
        assert!(
            !v.is_ok(),
            "hit ini harus DITOLAK, tapi lolos (needle: {needle})"
        );
        assert!(
            v.errors.iter().any(|e| e.contains(needle)),
            "error harus menyebut '{needle}', error yang ada: {:?}",
            v.errors
        );
    }

    #[test]
    fn hit_anchor_on_subtitle_rejected() {
        // Captions Nyolong: rect [40, 745, 1000, 90] — anchor di tengahnya.
        let (spec, dir) = spec_with_hit(472, [540.0, 790.0]);
        assert_hit_rejected(&spec, &dir, "subtitle");
    }

    #[test]
    fn hit_anchor_on_facecam_rejected() {
        // Facecam tampil di clip_rect [0, 0, 1080, 540].
        let (spec, dir) = spec_with_hit(472, [540.0, 270.0]);
        assert_hit_rejected(&spec, &dir, "facecam");
    }

    #[test]
    fn hit_anchor_on_banner_rejected() {
        // Banner Nyolong: y 540..728, full-width.
        let (spec, dir) = spec_with_hit(472, [540.0, 600.0]);
        assert_hit_rejected(&spec, &dir, "banner");
    }

    #[test]
    fn hit_anchor_on_badge_rejected() {
        // Badge Nyolong: [770, 1030, 301, 70].
        let (spec, dir) = spec_with_hit(472, [900.0, 1060.0]);
        assert_hit_rejected(&spec, &dir, "badge");
    }

    #[test]
    fn hit_ring_grazing_subtitle_rejected() {
        // Anchor 100px di bawah subtitle (bawah y835): lingkaran r=120
        // menyentuh rect meski anchor-nya di luar — tetap ditolak.
        let (spec, dir) = spec_with_hit(472, [540.0, 935.0]);
        assert_hit_rejected(&spec, &dir, "subtitle");
    }

    #[test]
    fn hit_without_any_effect_rejected() {
        let mut spec = load_example();
        spec.hits.push(HitSpec {
            frame: 472,
            sfx: HitSfxSpec {
                file: "sfx_kaching.wav".into(),
                gain_db: -3.0,
            },
            vfx: HitVfxSpec {
                flash: false,
                ring: false,
                speed_lines: false,
                anchor: [540.0, 980.0],
            },
        });
        let media_dir = fixture_media_dir(&spec, "hit-noeffect");
        assert_hit_rejected(&spec, &media_dir, "tanpa efek");
    }

    #[test]
    fn hit_frame_out_of_range_rejected() {
        let (spec, dir) = spec_with_hit(2000, [540.0, 980.0]);
        assert_hit_rejected(&spec, &dir, "di luar klip");
    }

    #[test]
    fn hit_duplicate_sfx_rejected() {
        // sfx[0] Nyolong = sfx_kaching.wav di frame 450 — hit yang sama
        // (frame + file) akan memutar file 2×.
        let (spec, dir) = spec_with_hit(450, [540.0, 980.0]);
        assert_hit_rejected(&spec, &dir, "2×");
    }

    #[test]
    fn hit_gain_out_of_range_rejected() {
        let mut spec = load_example();
        spec.hits.push(HitSpec {
            frame: 472,
            sfx: HitSfxSpec {
                file: "sfx_kaching.wav".into(),
                gain_db: 20.0,
            },
            vfx: HitVfxSpec {
                flash: true,
                ring: false,
                speed_lines: false,
                anchor: [540.0, 980.0],
            },
        });
        let media_dir = fixture_media_dir(&spec, "hit-gain");
        assert_hit_rejected(&spec, &media_dir, "gain_db");
    }

    #[test]
    fn hit_anchor_outside_canvas_rejected() {
        let (spec, dir) = spec_with_hit(472, [2000.0, 980.0]);
        assert_hit_rejected(&spec, &dir, "di luar kanvas");
    }

    /// Field gaya caption v5: field baru ter-parse, validasi lolos, dan
    /// default gaya lama tetap berlaku untuk spec Nyolong (tanpa field
    /// baru — lihat `spec_fidelity_matches_fase1`).
    ///
    /// Nilai v5 di sini = nilai persis dari spec pilot Nenek (Fase 4:
    /// hero 80px, skew 12°, word-gap 30px, hero "nenek-nenek"/"Seram.").
    /// Test ini DULU membaca `fase4-pilot/pilot/clip.json` langsung —
    /// file itu TIDAK bisa masuk repo (VOD-nya multi-GB + outro .mp4
    /// hidup di luar repo), jadi di CI test selalu gagal dengan
    /// "No such file". Sekarang field v5-nya diterapkan ke contoh
    /// Nyolong (repo) — yang diuji tetap sama: parsing field baru +
    /// validasi lolos + helper hero.
    #[test]
    fn v5_caption_fields_pass_and_validate() {
        let mut spec = load_example();
        spec.captions.hero_size = Some(80);
        spec.captions.italic_skew_deg = 12.0;
        spec.captions.word_gap = 30.0;
        spec.captions.hero_words = vec!["nenek-nenek".into(), "Seram.".into()];
        let media_dir = fixture_media_dir(&spec, "v5");
        let v = spec.validate(&media_dir);
        assert!(
            v.is_ok(),
            "spec pilot harus lolos validasi, error: {:?} (warning: {:?})",
            v.errors,
            v.warnings
        );
        assert_eq!(spec.captions.hero_size, Some(80));
        assert!((spec.captions.italic_skew_deg - 12.0).abs() < f64::EPSILON);
        assert!((spec.captions.word_gap - 30.0).abs() < f64::EPSILON);
        assert_eq!(spec.captions.effective_hero_size(), 80);
        assert!(spec.captions.is_hero("nenek-nenek"));
        assert!(spec.captions.is_hero("Seram."));
        assert!(!spec.captions.is_hero("bet"));
        assert!(spec.captions.is_v5_style());
        // Spec lama (Nyolong) tanpa field baru = gaya lama.
        let nyolong = load_example();
        assert!(!nyolong.captions.is_v5_style());
        assert_eq!(nyolong.captions.effective_hero_size(), 72);
    }

    /// Port ini setia pada Fase 1: tiap angka kunci sama dengan konstanta
    /// `nyolong_clip.rs` (LAPORAN_FASE1 §2). Bila ada yang berubah, test ini
    /// yang pertama berteriak — jangan ubah angka test tanpa mengukur ulang.
    #[test]
    fn spec_fidelity_matches_fase1() {
        let spec = load_example();
        assert_eq!(spec.fps, 60);
        assert_eq!((spec.width, spec.height), (1080, 1920));
        // Segmen: frames + window VOD + voice window (Fase 1 §2).
        assert_eq!(
            spec.segments.iter().map(|s| s.frames).collect::<Vec<_>>(),
            vec![452, 80, 242]
        );
        assert_eq!(spec.segments[0].clip_window, [949.92, 957.45]);
        assert_eq!(spec.segments[1].clip_window, [1004.26, 1006.10]);
        assert_eq!(spec.segments[2].clip_window, [1178.80, 1183.333]);
        assert_eq!(spec.segments[0].voice_window, [0.0, 7.5333]);
        assert_eq!(spec.segments[1].voice_window, [7.5333, 8.8667]);
        assert_eq!(spec.segments[2].voice_window, [8.8667, 12.9]);
        assert_eq!(spec.segments[1].vod_window_start, 1004.76);
        assert_eq!(spec.segments[2].vod_window_start, 1179.30);
        // Geometri otoritatif dari hf/index.html (bukan ringkasan).
        assert_eq!(spec.facecam.crop, [1560.0, 820.0, 360.0, 180.0]);
        assert_eq!(spec.facecam.display, [-4680.0, -2460.0, 5760.0, 3240.0]);
        assert_eq!(spec.gameplay.display, [-447.0, 540.0, 2454.0, 1380.0]);
        // SFX: 11, frame impact terukur (Fase 1 §2).
        assert_eq!(spec.sfx.len(), 11);
        assert_eq!(
            spec.sfx.iter().map(|s| s.frame).collect::<Vec<_>>(),
            vec![450, 565, 566, 643, 674, 747, 641, 666, 691, 716, 741]
        );
        // VFX: 5 sticker + badge + cash-pop + gold flash.
        assert_eq!(spec.vfx.stickers.len(), 5);
        assert_eq!(spec.vfx.stickers[0].pop_frame, 644);
        assert_eq!(spec.vfx.stickers[4].pop_frame, 744);
        assert_eq!(spec.vfx.badge.as_ref().unwrap().pop_frame, 452);
        assert_eq!(spec.vfx.cash_pop.as_ref().unwrap().pop_frame, 452);
        assert_eq!(spec.vfx.gold_flash.as_ref().unwrap().frame, 568);
        // Audio: master gain hasil kalibrasi `audio analyze` (-8.6 dB).
        assert!((spec.master_gain_db - (-8.6)).abs() < f32::EPSILON);
        // Scene starts (dihitung, bukan disimpan): S2 = 422/60, S3 = 502/60.
        assert!((spec.scene_global_start(0) - 0.0).abs() < EPS);
        assert!((spec.scene_global_start(1) - 422.0 / 60.0).abs() < EPS);
        assert!((spec.scene_global_start(2) - 502.0 / 60.0).abs() < EPS);
    }

    /// Voice chunks diturunkan dari cue captions file — dan 11 cue itu
    /// persis 11 CHUNKS hardcode Fase 1 (verifikasi: python, 4 Des).
    #[test]
    fn cues_match_fase1_chunks() {
        let (_, media_dir) = example_paths();
        let spec = load_example();
        let cues = load_captions_file(&media_dir.join(&spec.captions.file)).unwrap();
        let bounds: Vec<(f64, f64)> = cues.iter().map(|c| (c.start, c.end)).collect();
        let chunks = vec![
            (0.0, 0.4),
            (0.4, 2.1833),
            (5.6, 6.4833),
            (6.4833, 7.5333),
            (7.5333, 7.9667),
            (7.9667, 8.9667),
            (8.9667, 10.2),
            (10.2, 11.2833),
            (11.2833, 11.9667),
            (11.9667, 12.45),
            (12.45, 12.9),
        ];
        assert_eq!(bounds, chunks);
        let total_words: usize = cues.iter().map(|c| c.words.len()).sum();
        assert_eq!(total_words, 31);
    }

    #[test]
    fn frames_sum_mismatch_is_error() {
        let mut spec = load_example();
        spec.total_frames += 1;
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("total_frames")));
    }

    #[test]
    fn missing_media_file_is_error() {
        let mut spec = load_example();
        spec.vod = "tidak-ada.mp4".into();
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("vod")));
    }

    #[test]
    fn overlapping_voice_windows_is_error() {
        let mut spec = load_example();
        spec.segments[1].voice_window = [7.0, 8.8667]; // tumpang tindih S1
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("tumpang tindih")));
    }

    #[test]
    fn sfx_out_of_range_is_error() {
        let mut spec = load_example();
        spec.sfx[0].frame = spec.total_frames;
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("sfx[0]")));
    }

    #[test]
    fn first_segment_fade_in_is_error() {
        let mut spec = load_example();
        spec.segments[0].fade_in = true;
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("fade_in")));
    }

    #[test]
    fn pre_roll_mismatch_is_error() {
        let mut spec = load_example();
        // S2 tanpa pre-roll padahal fade_in: clip_window mulai di vod start.
        spec.segments[1].clip_window = [1004.76, 1006.10];
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(v.errors.iter().any(|e| e.contains("pre-roll")));
    }

    #[test]
    fn cue_overlap_is_error() {
        let cues = vec![
            Cue {
                start: 0.0,
                end: 1.0,
                words: vec![CueWord {
                    text: "a".into(),
                    start: 0.0,
                    end: 0.5,
                }],
            },
            Cue {
                start: 0.9, // tumpang tindih cue pertama
                end: 2.0,
                words: vec![CueWord {
                    text: "b".into(),
                    start: 0.9,
                    end: 1.5,
                }],
            },
        ];
        let errs = validate_cues(&cues);
        assert!(!errs.is_empty());
        assert!(errs.iter().any(|e| e.contains("tumpang tindih")));
    }

    #[test]
    fn word_outside_cue_is_error() {
        let cues = vec![Cue {
            start: 0.0,
            end: 1.0,
            words: vec![CueWord {
                text: "a".into(),
                start: 0.0,
                end: 1.5, // keluar dari cue
            }],
        }];
        let errs = validate_cues(&cues);
        assert!(!errs.is_empty());
    }

    // ---------- slow-mo v2 (7 Des 2026) ----------

    /// Spec v1 (tanpa field `speed`) = speed 1.0 di semua segmen, dan
    /// tetap lolos validasi (kompatibel mundur).
    #[test]
    fn speed_defaults_to_1_for_v1_spec() {
        let spec = load_example();
        assert!(spec.schema.is_none(), "contoh Nyolong adalah spec v1");
        assert!(spec.segments.iter().all(|s| s.speed == 1.0));
        let media_dir = fixture_media_dir(&spec, "speed-default");
        assert!(spec.validate(&media_dir).is_ok());
    }

    /// Speed di luar 0.25..=4.0 ditolak validator dengan pesan yang
    /// menyebut rentangnya; batasnya sendiri diterima.
    #[test]
    fn speed_out_of_range_is_error() {
        for bad in [0.1, 0.24, 4.01, 8.0] {
            let mut spec = load_example();
            spec.segments[0].speed = bad;
            // Fixture hermetic juga di sini: di CI, media dir contoh
            // tidak punya file media asli — asersi harus mengandalkan
            // error speed-nya saja, bukan error "file tidak ada".
            let media_dir = fixture_media_dir(&spec, &format!("speed-bad-{bad}"));
            let v = spec.validate(&media_dir);
            assert!(!v.is_ok(), "speed {bad} harus ditolak");
            assert!(
                v.errors.iter().any(|e| e.contains("speed")),
                "speed {bad}: error harus menyebut speed, dapat {:?}",
                v.errors
            );
        }
        for ok in [0.25, 0.5, 1.0, 2.0, 4.0] {
            let mut spec = load_example();
            // S1 window 7.53 dtk menutupi scene 7.5333 dtk hanya bila
            // speed <= ~1.0 — untuk speed > 1 pakai segmen yang
            // clip_window-nya diperpanjang supaya yang diuji HANYA rentang.
            spec.segments[0].clip_window = [949.92, 949.92 + 7.5333 * ok];
            spec.segments[0].speed = ok;
            // Fixture hermetic (P0-1): checkout segar CI TIDAK punya file
            // media asli — JANGAN pakai media dir contoh langsung di sini
            // (dulu begitu: speed 0.25 gagal di CI karena vod/wav/png
            // "tidak ada", padahal speed-nya valid).
            let media_dir = fixture_media_dir(&spec, &format!("speed-ok-{ok}"));
            let v = spec.validate(&media_dir);
            assert!(
                v.is_ok(),
                "speed {ok} harus diterima, error: {:?}",
                v.errors
            );
        }
    }

    /// Speed 0.5 (kebutuhan Boss: slow-mo Freestyle v2) lolos validasi
    /// dan tidak mengubah frames/total_frames/scene_global_start.
    #[test]
    fn speed_half_is_valid_and_keeps_timing() {
        let mut spec = load_example();
        spec.segments[0].speed = 0.5;
        let media_dir = fixture_media_dir(&spec, "speed-half");
        let v = spec.validate(&media_dir);
        assert!(v.is_ok(), "speed 0.5 harus lolos, error: {:?}", v.errors);
        assert_eq!(spec.total_frames, 1014);
        assert_eq!(spec.segments[0].frames, 452);
        assert!((spec.scene_global_start(1) - 422.0 / 60.0).abs() < EPS);
    }

    /// Speed terlalu cepat untuk clip_window-nya ditolak: gameplay akan
    /// kosong di ekor segmen (fframes Clip habis sebelum scene selesai).
    #[test]
    fn speed_too_fast_for_clip_window_is_error() {
        let mut spec = load_example();
        spec.segments[0].speed = 2.0; // window 7.53 dtk -> cuma 3.77 dtk VOD
        let (_, media_dir) = example_paths();
        let v = spec.validate(&media_dir);
        assert!(!v.is_ok());
        assert!(
            v.errors
                .iter()
                .any(|e| e.contains("speed") && e.contains("clip_window")),
            "error harus menyebut speed + clip_window, dapat {:?}",
            v.errors
        );
    }

    /// Loader menerima: tanpa `schema` (= v1), `schema: 1`, `schema: 2`.
    #[test]
    fn schema_v1_and_v2_load() {
        let (spec_path, _) = example_paths();
        let text = std::fs::read_to_string(&spec_path).unwrap();
        // v1 implisit (asli) + v1 eksplisit + v2.
        assert!(ClipSpec::load(&spec_path).is_ok());
        let v1 = text.replacen(
            "\"clip\":\"nyolong\"",
            "\"schema\":1,\"clip\":\"nyolong\"",
            1,
        );
        let s1 = ClipSpec::load_str(&v1, "v1").expect("schema 1 harus diterima");
        assert_eq!(s1.schema, Some(1));
        assert!(s1.segments.iter().all(|s| s.speed == 1.0));
        let v2 = text.replacen(
            "\"clip\":\"nyolong\"",
            "\"schema\":2,\"clip\":\"nyolong\"",
            1,
        );
        let s2 = ClipSpec::load_str(&v2, "v2").expect("schema 2 harus diterima");
        assert_eq!(s2.schema, Some(2));
        assert_eq!(SCHEMA_VERSION, 2);
    }

    /// Versi tak dikenal ditolak di load — dan pesannya menyebut
    /// `clip migrate` sebagai jalan keluar.
    #[test]
    fn unknown_schema_version_is_rejected_with_migrate_hint() {
        let (spec_path, _) = example_paths();
        let text = std::fs::read_to_string(&spec_path).unwrap();
        for bad in [0, 3, 99] {
            let t = text.replacen(
                "\"clip\":\"nyolong\"",
                &format!("\"schema\":{bad},\"clip\":\"nyolong\""),
                1,
            );
            let err = ClipSpec::load_str(&t, "bad").expect_err("harus ditolak");
            assert!(
                err.contains("migrate"),
                "schema {bad}: pesan harus menyebut migrate, dapat: {err}"
            );
        }
    }

    /// TODO_MEASURE (roadmap §9.1): spec lama tanpa field ini = daftar
    /// kosong = tetap lolos; spec draf `clip init` yang membawa daftar
    /// berisi DITOLAK render final oleh validator — dan error-nya
    /// menyebut nama field yang belum diukur.
    #[test]
    fn todo_measure_empty_by_default_and_blocks_render_when_set() {
        // Spec Nyolong (tanpa field) — default kosong, validasi lolos.
        let spec = load_example();
        assert!(spec.todo_measure.is_empty());
        let media_dir = fixture_media_dir(&spec, "todo-default");
        assert!(
            spec.validate(&media_dir).is_ok(),
            "spec tanpa todo_measure harus tetap lolos"
        );

        // Draf dengan 3 field belum diukur — parse OK, validate MENOLAK.
        let (spec_path, _) = example_paths();
        let text = std::fs::read_to_string(&spec_path).unwrap();
        let draft = text.replacen(
            "\"clip\":\"nyolong\"",
            "\"todo_measure\":[\"sfx.frame\",\"captions.hero_words\",\"master_gain_db\"],\"clip\":\"nyolong\"",
            1,
        );
        let mut draft_spec = ClipSpec::load_str(&draft, "draft").expect("draf harus bisa di-parse");
        assert_eq!(draft_spec.todo_measure.len(), 3);
        let v = draft_spec.validate(&media_dir);
        assert!(
            !v.is_ok(),
            "draf dengan TODO_MEASURE harus ditolak: {:?}",
            v.errors
        );
        assert!(
            v.errors.iter().any(|e| e.contains("TODO_MEASURE")
                && e.contains("sfx.frame")
                && e.contains("captions.hero_words")
                && e.contains("master_gain_db")),
            "error harus menyebut TODO_MEASURE + ketiga field, dapat {:?}",
            v.errors
        );

        // Setelah semua field diukur + dihapus dari daftar — lolos lagi.
        draft_spec.todo_measure.clear();
        assert!(
            draft_spec.validate(&media_dir).is_ok(),
            "setelah daftar dikosongkan spec harus lolos"
        );
    }
}

//! Komponen klip generik ClipVid — port dari `nyolong_clip.rs` (Fase 1) ke
//! bentuk data-driven: semua angka datang dari `ClipSpec`, bukan konstanta
//! hardcode. Logika yang terbukti di Fase 1 TIDAK diubah (dissolve pre-roll,
//! ducking per-chunk, semantik durasi scene, grade sRGB) — hanya sumber
//! angkanya yang pindah ke spec.
//!
//! Aturan yang mengikat di sini (jangan "diperbaiki" tanpa mengukur ulang):
//! - `Overlap::Previous(0.5)` MEMPERPANJANG scene 30f — durasi fade HARUS
//!   memakai panjang scene sebenarnya (nominal + 30f bila fade_in).
//!   Pelanggaran = lubang hitam 30f (LAPORAN_FASE1 §6.3, gerbang G6b).
//! - Ducking fframes RANGE-based: voice SATU track per segmen = ducking
//!   FLAT. Pola yang benar: satu AudioTrack per cue VTT + gap-filler tanpa
//!   `.voice()` (LAPORAN_FASE1 §6.1/§6.2).
//! - `feColorMatrix` WAJIB `color-interpolation-filters="sRGB"` (di defs
//!   lib.rs) atau darks hancur (Fase 1 §6.4).
//! - Semua koordinat image = koordinat kanvas ABSOLUT.

use fframes::captions::{
    CaptionClock, CaptionMode, CaptionRect, CaptionWordView, Captions, WordState,
};
use fframes::{
    AudioMap, AudioTimestamp::*, AudioTrack, Clip, Duration, FFramesContext, FontQuery, Frame,
    Overlap, Rotate, Scale, Scene, Svgr, Transform, diagnostics, svgr,
};

use crate::spec::{
    BadgeSpec, CashPopSpec, Cue, DISSOLVE_SEC, GoldFlashSpec, HIT_FLASH_FRAMES, HIT_FLASH_RADIUS,
    HIT_RING_FRAMES, HIT_RING_MAX_RADIUS, HIT_SPEED_LINE_LEN, HIT_SPEED_LINES_FRAMES, HitSpec,
    PushInSpec, SegmentSpec, StickerSpec, StickerStyle, ZoomPunchSpec,
};

/// Frame per detik — dari spec (60 untuk Motion Klip).
pub const FPS: f64 = 60.0;

// ---------- easings (sama persis dengan Fase 1) ----------

/// GSAP back.out(s): f(0)=0, f(1)=1, overshoots above 1 mid-way.
pub fn back_out(s: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let u = t - 1.0;
    1.0 + (s + 1.0) * u * u * u + s * u * u
}

pub fn ease_out_quad(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

pub fn ease_in_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Combined saturate -> contrast -> brightness as one feColorMatrix 4x5.
/// (Sama persis dengan Fase 1 — dihitung di Rust, bukan ditebak.)
pub fn grade_matrix(sat: f64, con: f64, bri: f64) -> String {
    let l = [0.2126, 0.7152, 0.0722];
    let mut s = [[0.0f64; 5]; 5];
    for (i, row) in s.iter_mut().enumerate().take(3) {
        for (j, cell) in row.iter_mut().enumerate().take(3) {
            *cell = (1.0 - sat) * l[j] + if i == j { sat } else { 0.0 };
        }
    }
    s[3][3] = 1.0;
    s[4][4] = 1.0;
    let mut c = [[0.0f64; 5]; 5];
    for (i, row) in c.iter_mut().enumerate().take(3) {
        row[i] = con;
        row[4] = 0.5 * (1.0 - con);
    }
    c[3][3] = 1.0;
    c[4][4] = 1.0;
    let mut b = [[0.0f64; 5]; 5];
    for (i, row) in b.iter_mut().enumerate().take(3) {
        row[i] = bri;
    }
    b[3][3] = 1.0;
    b[4][4] = 1.0;
    let mul = |a: &[[f64; 5]; 5], b: &[[f64; 5]; 5]| -> [[f64; 5]; 5] {
        let mut out = [[0.0; 5]; 5];
        for i in 0..5 {
            for j in 0..5 {
                for k in 0..5 {
                    out[i][j] += a[i][k] * b[k][j];
                }
            }
        }
        out
    };
    let m = mul(&b, &mul(&c, &s));
    let mut parts = Vec::with_capacity(20);
    for row in m.iter().take(4) {
        for val in row {
            parts.push(format!("{val:.4}"));
        }
    }
    parts.join(" ")
}

/// Scale (optionally + rotate) around a canvas point, as one Transform.
/// Order inside Transform: translate -> rotate -> scale, i.e. p -> T(R(S(p))).
/// We want p -> R*S*(p-c) + c, so t = c - R*S*c.
pub fn around(cx: f64, cy: f64, scale: f64, rot_deg: f64) -> Transform {
    let th = rot_deg.to_radians();
    let (co, si) = (th.cos(), th.sin());
    let rx = scale * (co * cx - si * cy);
    let ry = scale * (si * cx + co * cy);
    Transform {
        translate_x: cx - rx,
        translate_y: cy - ry,
        rotate: Rotate {
            angle: rot_deg,
            origin: None,
        },
        scale: Scale { x: scale, y: scale },
        ..Default::default()
    }
}

// ---------- captions ----------

/// Bangun komponen `Captions` fframes dari spec (mode + clock + gaya).
pub fn build_captions(spec: &crate::spec::CaptionsSpec) -> Captions {
    let mode = match spec.mode {
        crate::spec::CaptionMode::Highlight => CaptionMode::Highlight,
        crate::spec::CaptionMode::Karaoke => CaptionMode::Karaoke,
        crate::spec::CaptionMode::Reveal => CaptionMode::Reveal,
        crate::spec::CaptionMode::Word => CaptionMode::Word,
    };
    let clock = match spec.clock {
        crate::spec::CaptionClock::Global => CaptionClock::Global,
        crate::spec::CaptionClock::Scene => CaptionClock::Scene,
    };
    Captions::from_media(
        spec.file.clone(),
        CaptionRect::new(spec.rect[0], spec.rect[1], spec.rect[2], spec.rect[3]),
    )
    .font(spec.font.as_str(), spec.size)
    .font_weight(spec.weight)
    .line_height(spec.line_height)
    .mode(mode)
    .clock(clock)
    .active_fill(spec.active.as_str())
    .spoken_fill(spec.spoken.as_str())
    .outline(spec.outline.0.as_str(), spec.outline.1)
}

// ---------- captions gaya v5 (standar Motion Klip) ----------
//
// Resep v5 — SEMUA angka diukur dari `Bugatti12.tsx` + `hf/index.html` +
// frame render v5 Bugatti #12, bukan ditebak:
// - Italic sintetis: skewX -12° (shear-maximization atas "BUGATINYA" +
//   "Bang," + frame f170: 11,5–12°; preseden `sticker_style.skew_deg = -12`).
// - Hero: kata di `hero_words` (cocok teks persis, spt `HERO` v5) — 80px
//   (biasa 72px), UPPERCASE saat aktif, gradasi emas hero.
// - Aktif: gradasi emas `#FFF8BE → #FFE100 → #FF8E00`; settled (putih):
//   `#FFFFFF → #F2F6FC → #DAE2F0`; gloss putih 24% → transparan di 28%.
// - Bloom: 2 lapis blur (18px op 0,6 + 6px op 0,78) di kata aktif/hero;
//   settled 1 lapis hitam blur 9 op 0,62 offset (5,8).
// - Depth: salinan `#0A0A0E` + stroke, geser (depth*0,55, depth),
//   depth 5 (hero 6). Stroke: 8-arah v5 = outline TERLIHAT 6px
//   (hero 7px) → `stroke-width` SVG 12/14 (`paint-order="stroke fill"`,
//   stroke memanjang setengah lebar ke luar glyph).
// - Pop kata saat aktif (damped oscillation `wordPop` v5) + crossfade
//   aktif→settled 5,4 frame setelah kata berakhir.
// - Layout: seperti v5 — tiap cue = 1 chunk; kata inline-block,
//   gap 30px, baris di-wrap bila melebihi rect, tiap baris di-tengah,
//   baseline baris 1 = rect.y + size, pitch antar-baris = size*line_height.
// Gradien + filter blur didefinisikan SEKALI di `<defs>` lib.rs
// (`cap-grad-*`, `cap-gloss`, `cap-blur6/9/18`) — fungsi ini hanya
// mereferensikannya. Timing kata TIDAK diubah (dari word-track VTT);
// yang berubah hanya tampilan.
//
// Catatan arsitektur: layout + gambar kata dilakukan sendiri di sini
// (bukan `Captions::render` preset) karena preset fframes mengukur semua
// kata pada 1 ukuran font + teks asli — kata hero (80px UPPERCASE) butuh
// lebar ukur sendiri, kalau tidak ia menabrak kata sebelah. State kata
// (Active/Spoken/Upcoming) + posisi cue tetap dari `Captions::words_at`.

/// Frame crossfade aktif→settled setelah kata berakhir (v5: 5,4f).
pub const V5_CAPTION_SETTLE_FRAMES: f64 = 5.4;

/// Macam kata untuk resep gloss (v5 `GlossKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlossKind {
    Active,
    Hero,
    Settled,
}

impl GlossKind {
    fn gradient_id(self) -> &'static str {
        match self {
            GlossKind::Active => "cap-grad-active",
            GlossKind::Hero => "cap-grad-hero",
            GlossKind::Settled => "cap-grad-settled",
        }
    }

    /// Outline TERLIHAT (px) — v5 `strokePx` (hero 7, biasa 6).
    fn stroke_px(self) -> f64 {
        match self {
            GlossKind::Hero => 7.0,
            _ => 6.0,
        }
    }

    /// Depth bayangan (v5 `depth` — hero 6, biasa 5).
    fn depth(self) -> f64 {
        match self {
            GlossKind::Hero => 6.0,
            _ => 5.0,
        }
    }

    /// Lapis bloom v5: (warna, filter blur, opasitas, dx, dy).
    fn bloom(self) -> &'static [(&'static str, &'static str, f64, f64, f64)] {
        match self {
            GlossKind::Active => &[
                ("#FFC300", "cap-blur18", 0.6, 0.0, 0.0),
                ("#FFEB50", "cap-blur6", 0.78, 0.0, 0.0),
            ],
            GlossKind::Hero => &[
                ("#FFAF00", "cap-blur18", 0.6, 0.0, 0.0),
                ("#FFF06E", "cap-blur6", 0.78, 0.0, 0.0),
            ],
            GlossKind::Settled => &[("#000000", "cap-blur9", 0.62, 5.0, 8.0)],
        }
    }
}

/// Pop kata v5 (`wordPop` di Bugatti12.tsx): dt = detik sejak kata mulai.
/// Mengembalikan (scale, dy_px, rot_deg); `even` = paritas indeks kata
/// (tanda rotasi selang-seling, seperti `wordIndex % 2` v5).
fn word_pop(dt: f64, even: bool) -> (f64, f64, f64) {
    let decay = (-18.0 * dt).exp();
    let scale = (1.07 - 0.58 * decay * (24.0 * dt).cos()).max(0.75);
    let dy = 10.0 * decay * (16.0 * dt).cos();
    let rot = (if even { -3.8 } else { 3.8 }) * (-14.0 * dt).exp();
    (scale, dy, rot)
}

/// Satu kata gaya v5 (tumpuk gloss) dalam koordinat lokal: x=0 di kiri kata,
/// baseline y=`size`. Urutan lapis (belakang→depan): bloom → depth →
/// stroke → face (gradasi) → gloss (kilau putih atas).
fn gloss_word_svg<'a>(text: &str, kind: GlossKind, size: usize, font: &'a str) -> Svgr<'a> {
    let size_f = size as f64;
    // stroke-width SVG = 2× outline terlihat (stroke memanjang W/2 ke luar).
    let stroke_w = kind.stroke_px() * 2.0;
    let depth = kind.depth();
    let (depth_dx, depth_dy) = (depth * 0.55, depth);
    let text_attr = |fill: &'a str| -> Svgr<'a> {
        svgr!(
            <text x="0" y={size_f} font-family={font} font-size={size} font-weight="900"
                fill={fill}>{text.to_string()}</text>
        )
    };
    let mut nodes: Vec<Svgr> = Vec::new();
    for (color, blur, op, dx, dy) in kind.bloom() {
        nodes.push(svgr!(
            <g filter={format!("url(#{blur})")} opacity={*op}
                transform={format!("translate({dx} {dy})")}>
                {text_attr(color)}
            </g>
        ));
    }
    // Depth: salinan gelap + stroke, geser (dx, dy).
    nodes.push(svgr!(
        <g transform={format!("translate({depth_dx} {depth_dy})")}>
            <text x="0" y={size_f} font-family={font} font-size={size} font-weight="900"
                fill="#0A0A0E" stroke="#000000" stroke-width={stroke_w}
                stroke-linejoin="round" paint-order="stroke fill">{text.to_string()}</text>
        </g>
    ));
    // Stroke: siluet hitam (fill + stroke hitam).
    nodes.push(svgr!(
        <text x="0" y={size_f} font-family={font} font-size={size} font-weight="900"
            fill="#000000" stroke="#000000" stroke-width={stroke_w}
            stroke-linejoin="round" paint-order="stroke fill">{text.to_string()}</text>
    ));
    // Face: gradasi emas/putih + gloss putih di atasnya.
    nodes.push(svgr!(
        <text x="0" y={size_f} font-family={font} font-size={size} font-weight="900"
            fill={format!("url(#{})", kind.gradient_id())}>{text.to_string()}</text>
    ));
    nodes.push(svgr!(
        <text x="0" y={size_f} font-family={font} font-size={size} font-weight="900"
            fill="url(#cap-gloss)">{text.to_string()}</text>
    ));
    nodes.into_iter().collect()
}

/// Lebar kata pada ukuran tampilnya (diukur dari font asli — bukan tebakan).
/// Fallback: lebar advance preset (72px, teks asli) diskalakan.
///
/// `Frame::text_width` butuh `&str` yang hidup selama `ctx` (invarian) —
/// teks tampil (mis. UPPERCASE hero) adalah String lokal, jadi hasil ukur
/// di-cache di `WORD_WIDTH_CACHE` dan String-nya di-leak SEKALI per kata
/// unik (terbatas: ≤ jumlah kata unik klip, proses CLI mati sesudah render).
/// Tanpa cache, tiap frame mengukur ulang + me-leak ulang.
type WordWidthMap = std::collections::HashMap<(String, String, usize), f64>;

static WORD_WIDTH_CACHE: std::sync::LazyLock<std::sync::Mutex<WordWidthMap>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

fn measure_word(
    frame: &mut Frame,
    ctx: &FFramesContext<'_, '_>,
    style: &crate::spec::CaptionsSpec,
    text: &str,
    size: usize,
    fallback_w: f64,
) -> f64 {
    let key = (style.font.clone(), text.to_string(), size);
    if let Some(w) = WORD_WIDTH_CACHE.lock().unwrap().get(&key) {
        return *w;
    }
    let query = FontQuery {
        family: &style.font,
        size,
        weight: style.weight,
        ..Default::default()
    };
    let leaked: &'static str = Box::leak(text.to_string().into_boxed_str());
    let w = match frame.text_width(ctx, query, leaked) {
        Some(w) => w as f64,
        None => fallback_w * (size as f64 / style.size as f64),
    };
    WORD_WIDTH_CACHE.lock().unwrap().insert(key, w);
    w
}

/// Render caption gaya v5 untuk frame ini (dipakai `ClipVideo::render_frame`
/// menggantikan `Captions::render` preset). Mengembalikan `Svgr::empty()`
/// bila tidak ada cue aktif / track gagal dimuat (diagnostik dilaporkan,
/// seperti preset).
pub fn render_captions_v5<'a>(
    captions: &Captions,
    style: &'a crate::spec::CaptionsSpec,
    frame: &mut Frame,
    ctx: &FFramesContext<'a, '_>,
) -> Svgr<'a> {
    let t = match style.clock {
        crate::spec::CaptionClock::Global => frame.global_index as f64 / FPS,
        crate::spec::CaptionClock::Scene => frame.index as f64 / FPS,
    };
    let words = match captions.words_at(t, frame, ctx) {
        Ok(w) => w,
        Err(error) => {
            diagnostics::report(diagnostics::Diagnostic::CaptionError {
                message: error.to_string(),
            });
            return Svgr::empty();
        }
    };
    // Reveal: kata Upcoming disembunyikan (seperti preset). Highlight:
    // kata Upcoming TAMPIL sebagai settled-putih — itulah perilaku v5
    // (satu chunk penuh terlihat sejak kata pertama; dibuktikan frame v5
    // f20: "Bugatinya/mana,/Guys?" putih padahal baru aktif f23/f59/f80).
    // Pilot Nenek tetap Reveal (cue-nya panjang: "Damn." di cue8 baru
    // diucapkan 2,9 dtk setelah cue mulai — Highlight akan menampilkannya
    // selama jeda hening; chunking v5 memecah kalimat itu jadi 2 chunk).
    // Klip dengan chunk pendek bisa opt-in Highlight lewat spec.mode.
    let show_upcoming = matches!(style.mode, crate::spec::CaptionMode::Highlight);
    let visible: Vec<&CaptionWordView> = words
        .iter()
        .filter(|w| show_upcoming || w.state != WordState::Upcoming)
        .collect();
    if visible.is_empty() {
        return Svgr::empty();
    }
    // Kelompokkan per cue (cue_index naik, kata berurutan).
    let mut cues: Vec<Vec<&CaptionWordView>> = Vec::new();
    for w in &visible {
        let same_cue = cues
            .last()
            .and_then(|c| c.last())
            .is_some_and(|last| last.cue_index == w.cue_index);
        if same_cue {
            cues.last_mut().unwrap().push(w);
        } else {
            cues.push(vec![w]);
        }
    }
    let rect = style.rect;
    let base_size = style.size;
    let hero_size = style.effective_hero_size();
    let pitch = base_size as f64 * style.line_height;
    let settle_sec = V5_CAPTION_SETTLE_FRAMES / FPS;
    let skew = style.italic_skew_deg;
    let mut nodes: Vec<Svgr> = Vec::new();
    for cue_words in &cues {
        // Ukur tiap kata pada teks + ukuran TAMPILNYA (hero: 80px UPPERCASE
        // saat aktif/settling, teks asli saat settled — seperti v5).
        let mut measured: Vec<(usize, String, usize, f64)> = Vec::new();
        for (i, w) in cue_words.iter().enumerate() {
            let hero = style.is_hero(w.text);
            let size = if hero { hero_size } else { base_size };
            let settling = w.state == WordState::Spoken
                && w.end.is_some_and(|e| t - e >= 0.0 && t - e < settle_sec);
            let display = if hero && (w.state == WordState::Active || settling) {
                w.text.to_uppercase()
            } else {
                w.text.to_string()
            };
            let width = measure_word(frame, ctx, style, &display, size, w.rect.width);
            measured.push((i, display, size, width));
        }
        // Greedy wrap dalam rect.w (seperti wrap chunk v5).
        let mut lines: Vec<Vec<(usize, String, usize, f64)>> = vec![Vec::new()];
        let mut line_w = 0.0;
        for m in measured {
            let add = if lines.last().unwrap().is_empty() {
                m.3
            } else {
                style.word_gap + m.3
            };
            if !lines.last().unwrap().is_empty() && line_w + add > rect[2] {
                line_w = m.3;
                lines.push(vec![m]);
            } else {
                line_w += add;
                lines.last_mut().unwrap().push(m);
            }
        }
        // Gambar tiap baris: baseline baris k = rect.y + size + k*pitch,
        // baris di-tengah dalam rect (pusat = pusat kanvas, seperti v5).
        for (k, line) in lines.iter().enumerate() {
            let total_w: f64 = line.iter().map(|m| m.3).sum::<f64>()
                + style.word_gap * line.len().saturating_sub(1) as f64;
            let mut x = rect[0] + (rect[2] - total_w) / 2.0;
            let baseline = rect[1] + base_size as f64 + k as f64 * pitch;
            for (idx, display, size, width) in line {
                let w = cue_words[*idx];
                let hero = style.is_hero(w.text);
                let kind = if w.state == WordState::Active {
                    if hero {
                        GlossKind::Hero
                    } else {
                        GlossKind::Active
                    }
                } else {
                    GlossKind::Settled
                };
                // Pop (aktif penuh; settling meluruh ke identitas).
                let (mut scale, mut dy, mut rot) = (1.0, 0.0, 0.0);
                let mut settling_u: Option<f64> = None;
                if let (Some(start), WordState::Active) = (w.start, w.state) {
                    (scale, dy, rot) = word_pop(t - start, w.token_index % 2 == 0);
                } else if let Some(end) = w.end {
                    let dt_end = t - end;
                    if w.state == WordState::Spoken && dt_end >= 0.0 && dt_end < settle_sec {
                        let u = dt_end / settle_sec;
                        settling_u = Some(u);
                        let (s, d, r) =
                            word_pop(t - w.start.unwrap_or(end), w.token_index % 2 == 0);
                        scale = s * (1.0 - u) + u;
                        dy = d * (1.0 - u);
                        rot = r * (1.0 - u);
                    }
                }
                // Transform: posisi → pop (skala/rotasi di sekitar tengah-bawah)
                // → skew italic (di sekitar tengah visual kata).
                let cx = width / 2.0;
                let size_f = *size as f64;
                let pop_tf = format!(
                    "translate(0 {dy}) translate({cx} {size_f}) scale({scale}) rotate({rot}) translate({} {})",
                    -cx, -size_f
                );
                let mid_y = size_f * 0.65;
                let skew_tf = format!(
                    "translate({cx} {mid_y}) skewX({}) translate({} {})",
                    -skew, -cx, -mid_y
                );
                let pos_tf = format!("translate({x} {})", baseline - size_f);
                // Isi kata: settling = crossfade emas (teks tampil) → putih
                // (teks asli); selain itu 1 lapis sesuai state.
                let content: Svgr = if let Some(u) = settling_u {
                    let active_kind = if hero {
                        GlossKind::Hero
                    } else {
                        GlossKind::Active
                    };
                    svgr!(
                        <g>
                            <g opacity={1.0 - u}>{gloss_word_svg(display, active_kind, *size, &style.font)}</g>
                            <g opacity={u}>{gloss_word_svg(w.text, GlossKind::Settled, *size, &style.font)}</g>
                        </g>
                    )
                } else {
                    let text = if kind == GlossKind::Settled {
                        w.text
                    } else {
                        display.as_str()
                    };
                    gloss_word_svg(text, kind, *size, &style.font)
                };
                nodes.push(svgr!(
                    <g transform={pos_tf}>
                        <g transform={pop_tf}>
                            <g transform={skew_tf}>
                                {content}
                            </g>
                        </g>
                    </g>
                ));
                x += width + style.word_gap;
            }
        }
    }
    nodes.into_iter().collect()
}

// ---------- satu segmen ----------

#[derive(Debug)]
pub struct SegmentScene<'a> {
    gameplay: Clip<'a>,
    facecam: Clip<'a>,
    frames: usize,
    fade_in: bool,
    fade_out: bool,
    grade_filter: String,
    push_in: Option<PushInSpec>,
    zoom_punch: Option<ZoomPunchSpec>,
    scene_global_start: f64,
    voice_window: (f64, f64),
    vod_window_start: f64,
    /// File audio voice (roadmap §8.3, window mode): basename di media
    /// dir — default = file VOD (jalur lama). Bila window mode aktif,
    /// ini `clipvid-voice-window.wav` dan offset di-rebase terhadap
    /// `voice_base` (detik VOD pada sampel 0 file voice).
    voice_file: &'a str,
    voice_base: f64,
    /// Cue VTT (dari captions file) — voice chunks untuk ducking dinamis.
    cues: &'a [Cue],
    gameplay_display: [f64; 4],
    facecam_display: [f64; 4],
    gameplay_clip_rect: [f64; 4],
}

impl<'a> SegmentScene<'a> {
    /// Aktifkan window mode (§8.3): voice track dibaca dari `file`
    /// (basename di media dir), offset di-rebase terhadap `base_vod`
    /// (detik VOD pada sampel 0 file). Dipanggil `ClipVideo` dari
    /// `run_cli` setelah WAV jendela dipotong.
    pub fn set_voice_source(&mut self, file: &'a str, base_vod: f64) {
        self.voice_file = file;
        self.voice_base = base_vod;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        spec: &'a SegmentSpec,
        vod_file: &'a str,
        cues: &'a [Cue],
        scene_global_start: f64,
        grade_filter: String,
        gameplay_display: [f64; 4],
        facecam_display: [f64; 4],
        gameplay_clip_rect: [f64; 4],
    ) -> Self {
        Self {
            // Slow-mo v2: `.speed()` HANYA pada gameplay — facecam tetap
            // 1× (lihat `SegmentSpec.speed`: frames/total_frames/voice
            // tetap; gameplay menempuh clip_window × speed detik VOD).
            // Audio/caption/SFX/BGM tidak di sini (tetap 1×).
            gameplay: Clip::new(vod_file, spec.clip_window[0]..spec.clip_window[1])
                .speed(spec.speed as f32),
            facecam: Clip::new(vod_file, spec.clip_window[0]..spec.clip_window[1]),
            frames: spec.frames,
            fade_in: spec.fade_in,
            fade_out: spec.fade_out,
            grade_filter,
            push_in: spec.push_in.clone(),
            zoom_punch: spec.zoom_punch.clone(),
            scene_global_start,
            voice_window: (spec.voice_window[0], spec.voice_window[1]),
            vod_window_start: spec.vod_window_start,
            voice_file: vod_file,
            voice_base: 0.0,
            cues,
            gameplay_display,
            facecam_display,
            gameplay_clip_rect,
        }
    }
}

impl Scene for SegmentScene<'_> {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames(self.frames)
    }

    fn overlap(&self) -> Overlap {
        if self.fade_in {
            Overlap::Previous(DISSOLVE_SEC as f32)
        } else {
            Overlap::None
        }
    }

    fn audio(&self) -> AudioMap<'_> {
        // Satu voice track per cue VTT yang beririsan dengan voice window
        // segmen ini (ducking fframes range-based — lihat header file).
        // Fade segmen (v5: 0.05s masuk / 0.0833s keluar) hanya di chunk
        // terluar; 5ms micro-fade di splice dalam (tidak terdengar, cegah klik).
        let mut tracks = Vec::new();
        let mut parts: Vec<(f32, f32, f32)> = Vec::new(); // (local start, end, VOD offset)
        for cue in self.cues.iter() {
            let s = cue.start.max(self.voice_window.0);
            let e = cue.end.min(self.voice_window.1);
            if e <= s {
                continue;
            }
            let local_s = (s - self.scene_global_start) as f32;
            let local_e = (e - self.scene_global_start) as f32;
            let vod_off = (self.vod_window_start + (s - self.voice_window.0)) as f32;
            parts.push((local_s, local_e, vod_off));
        }
        let n = parts.len();
        for (i, (ls, le, off)) in parts.iter().enumerate() {
            let fi = if i == 0 { 0.05 } else { 0.005 };
            let fo = if i == n - 1 { 0.0833 } else { 0.005 };
            // Rebase offset ke file voice (§8.3): dihitung f64 lalu
            // sekali cast ke f32 (presisi jalur lama: offset fframes
            // memang f32; selisih pembulatan ≤ 1 sampel — dalam
            // kriteria §8.3). Jalur lama: voice_base = 0.0, no-op.
            let off = (*off as f64 - self.voice_base) as f32;
            tracks.push(
                AudioTrack::new(self.voice_file, Second(*ls)..Second(*le))
                    .offset(off)
                    .fade_in(fi)
                    .fade_out(fo)
                    .voice(),
            );
        }
        // Gap filler: audio VOD di gap antar-cue dalam voice window, TANPA
        // `.voice()` (tidak boleh mengaktifkan lagi ducking). Tanpa ini,
        // gap dialog jadi sunyi kecuali BGM dan LRA membalon.
        for w in parts.windows(2) {
            let gap_s = w[0].1;
            let gap_e = w[1].0;
            if gap_e <= gap_s {
                continue;
            }
            let gap_global = self.scene_global_start + gap_s as f64;
            let vod_off = (self.vod_window_start + (gap_global - self.voice_window.0)) as f32;
            let off = (vod_off as f64 - self.voice_base) as f32;
            tracks.push(
                AudioTrack::new(self.voice_file, Second(gap_s)..Second(gap_e))
                    .offset(off)
                    .fade_in(0.005)
                    .fade_out(0.005),
            );
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'b>(&'b self, frame: Frame, ctx: &FFramesContext<'b, '_>) -> Svgr<'b> {
        let t = frame.seconds() as f64; // scene-local seconds
        // `dur` HARUS panjang scene SEBENARNYA (nominal + 30f bila fade_in)
        // — lihat header file (lubang hitam Fase 1 §6.3).
        let overlap_frames = (FPS * DISSOLVE_SEC).round() as usize;
        let dur = (self.frames + if self.fade_in { overlap_frames } else { 0 }) as f64 / FPS;
        // Cross-dissolve linear 0,5 dtk: fade-in di awal, fade-out di akhir.
        let mut op = 1.0;
        if self.fade_in && t < DISSOLVE_SEC {
            op = (t / DISSOLVE_SEC).clamp(0.0, 1.0);
        }
        if self.fade_out && t > dur - DISSOLVE_SEC {
            op = ((dur - t) / DISSOLVE_SEC).clamp(0.0, 1.0);
        }
        // Push-in gameplay (bila ada): skala linear, origin absolut.
        let push_tf = match &self.push_in {
            Some(p) => {
                let s = p.from + (p.to - p.from) * (t / dur).clamp(0.0, 1.0);
                Transform {
                    translate_x: p.origin[0] * (1.0 - s),
                    translate_y: p.origin[1] * (1.0 - s),
                    scale: Scale { x: s, y: s },
                    ..Default::default()
                }
            }
            None => Transform {
                ..Default::default()
            },
        };
        // Zoom-punch facecam (bila ada): snap + hold + ramp-out.
        let zoom = match &self.zoom_punch {
            Some(z) => {
                if t < z.snap_at {
                    1.0
                } else if t < z.snap_at + z.snap_frames as f64 / FPS {
                    1.0 + (z.scale - 1.0)
                        * ease_out_quad((t - z.snap_at) / (z.snap_frames as f64 / FPS))
                } else if t < z.hold_until {
                    z.scale
                } else if t < z.hold_until + z.release_frames as f64 / FPS {
                    z.scale
                        - (z.scale - 1.0)
                            * ease_in_out((t - z.hold_until) / (z.release_frames as f64 / FPS))
                } else {
                    1.0
                }
            }
            None => 1.0,
        };
        let zoom_origin = self
            .zoom_punch
            .as_ref()
            .map(|z| z.origin)
            .unwrap_or([0.0, 0.0]);
        let zoom_tf = Transform {
            translate_x: zoom_origin[0] * (1.0 - zoom),
            translate_y: zoom_origin[1] * (1.0 - zoom),
            scale: Scale { x: zoom, y: zoom },
            ..Default::default()
        };
        let gameplay = self.gameplay.image(&frame, ctx);
        // L4 DIREVERT Fase 5e (5 Des) — image_at_width(360) membuat
        // facecam BURAM TOTAL (crop 360px dari frame 1920px jadi ~67px lalu
        // di-upscale 16x; mata jadi smudge). image_at_width me-resize
        // SELURUH frame, bukan crop-nya — jangan coba lagi tanpa crop-first.
        let facecam = self.facecam.image(&frame, ctx);
        let gd = self.gameplay_display;
        let fd = self.facecam_display;
        let gr = self.gameplay_clip_rect;
        svgr!(
            <g opacity={op}>
                <g clip-path="url(#gameplay-crop)">
                    <g filter={self.grade_filter.as_str()}>
                        <g transform={push_tf}>
                            {gameplay.map(|image| svgr!(
                                <image href={image.href()} x={gd[0]} y={gd[1]}
                                    width={gd[2]} height={gd[3]}
                                    preserveAspectRatio="none" />
                            ))}
                            <rect x={gr[0]} y={gr[1]} width={gr[2]} height={gr[3]} fill="url(#vig)" />
                        </g>
                    </g>
                </g>
                <g clip-path="url(#facecam-crop)">
                    <g transform={zoom_tf}>
                        {facecam.map(|image| svgr!(
                            <image href={image.href()} x={fd[0]} y={fd[1]}
                                width={fd[2]} height={fd[3]}
                                preserveAspectRatio="none" />
                        ))}
                    </g>
                </g>
            </g>
        )
    }
}

// ---------- outro ----------

#[derive(Debug)]
pub struct OutroScene<'a> {
    clip: Clip<'a>,
    frames: usize,
    audio_range: [f64; 2],
    /// File audio outro (§8.3 window mode): default = file clip.
    /// Bila window mode aktif, ini `clipvid-outro-audio.wav`
    /// (potongan [range.0, range.1] dari file outro).
    audio_file: &'a str,
}

impl<'a> OutroScene<'a> {
    pub fn new(file: &'a str, range: [f64; 2], frames: usize) -> Self {
        Self {
            clip: Clip::new(file, range[0]..range[1]),
            frames,
            audio_range: range,
            audio_file: file,
        }
    }

    /// Aktifkan window mode (§8.3) untuk audio outro.
    pub fn set_audio_source(&mut self, file: &'a str) {
        self.audio_file = file;
    }
}

impl Scene for OutroScene<'_> {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames(self.frames)
    }

    fn audio(&self) -> AudioMap<'_> {
        // Audio outro = file outro pada range yang sama dengan Clip-nya
        // (Fase 1: outro_1080p60.mp4 0..4 dtk). Window mode (§8.3):
        // audio_file = WAV potongan [range.0, range.1] — track yang
        // sama persis, hanya sumbernya yang sudah dipotong (file WAV
        // dimulai di range.0, offset file 0 = konten yang sama).
        AudioMap::from([AudioTrack::new(
            self.audio_file,
            Second(self.audio_range[0] as f32)..Second(self.audio_range[1] as f32),
        )])
    }

    fn render_frame<'b>(&'b self, frame: Frame, ctx: &FFramesContext<'b, '_>) -> Svgr<'b> {
        let outro = self.clip.image(&frame, ctx);
        svgr!(
            <g>
                {outro.map(|image| svgr!(
                    <image href={image.href()} x="0" y="0" width="1080" height="1920"
                        preserveAspectRatio="none" />
                ))}
            </g>
        )
    }
}

// ---------- VFX overlay (data-driven) ----------

/// Satu sticker teks (pop-in slap back.out dari skala besar, lalu nempel
/// sampai until_frame). Perilaku animasi tetap; semua angka dari spec.
pub fn sticker_svg<'a>(style: &'a StickerStyle, s: &'a StickerSpec, g: usize) -> Svgr<'a> {
    if g < s.pop_frame || g >= s.until_frame {
        return Svgr::empty();
    }
    let (x, y) = (s.x, s.y);
    let (cx, cy) = (x + style.w / 2.0, y + style.h / 2.0);
    let (mut scale, mut op) = (1.0, 1.0);
    if g < s.pop_frame + style.pop_frames {
        let f = back_out(
            style.back_out_s,
            (g - s.pop_frame) as f64 / style.pop_frames as f64,
        );
        scale = style.pop_from_scale - (style.pop_from_scale - 1.0) * f;
        op = f.clamp(0.0, 1.0);
    }
    let tf = around(cx, cy, scale, s.rot_deg);
    let (tx, ty) = (x + style.text_offset[0], y + style.text_offset[1]);
    // §8.6: isi di dalam `isolation="isolate"` TIDAK berubah antar
    // frame (semua angka dari spec; animasi hanya di wrapper luar
    // `opacity`/`transform`) — SvgrCache memakai ulang raster-nya
    // antar frame (subpixmap LRU, content hash) alih-alih me-raster
    // ulang teks + rect tiap frame. Isolasi tidak mengubah gambar:
    // grup tanpa filter/mask di-composite SourceOver 1:1.
    svgr!(
        <g opacity={op} transform={tf}>
            <g isolation="isolate">
            <rect x={x + style.shadow_offset[0]} y={y + style.shadow_offset[1]}
                width={style.w} height={style.h} rx={style.corner_radius}
                fill="#000000" fill-opacity={style.shadow_opacity} />
            <rect x={x} y={y} width={style.w} height={style.h} rx={style.corner_radius}
                fill={style.bg_color.as_str()} stroke={style.border_color.as_str()}
                stroke-width={style.border_width} />
            <g transform={Transform { translate_x: tx, translate_y: ty, skew_x: style.skew_deg, ..Default::default() }}>
                <text x="0" y="0" font-family="Kanit" font-weight="900" font-size={style.font_size} fill={style.text_color.as_str()}>
                    {s.text.as_str()}
                </text>
            </g>
            </g>
        </g>
    )
}

/// Badge (pop-in di pop_frame, fade-out di out_frame..until_frame).
pub fn badge_svg<'a>(b: &'a BadgeSpec, g: usize) -> Svgr<'a> {
    if g < b.pop_frame || g >= b.until_frame {
        return Svgr::empty();
    }
    let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    let (mut scale, mut op) = (1.0, 1.0);
    if g < b.pop_frame + 6 {
        let f = back_out(2.0, (g - b.pop_frame) as f64 / 6.0);
        scale = 0.6 + 0.4 * f;
        op = f.clamp(0.0, 1.0);
    } else if g >= b.out_frame {
        op = (1.0 - (g - b.out_frame) as f64 / 6.0).clamp(0.0, 1.0);
    }
    let tf = around(cx, cy, scale, b.rot_deg);
    let (tx, ty) = (b.x + b.text_offset[0], b.y + b.text_offset[1]);
    // §8.6: lihat `sticker_svg` — isi statis di-isolasi supaya
    // raster-nya dipakai ulang antar frame.
    svgr!(
        <g opacity={op} transform={tf}>
            <g isolation="isolate">
            <rect x={b.x} y={b.y} width={b.w} height={b.h}
                rx={b.corner_radius} fill={b.bg_color.as_str()} fill-opacity={b.bg_opacity}
                stroke={b.border_color.as_str()} stroke-width={b.border_width} />
            <g transform={Transform { translate_x: tx, translate_y: ty, skew_x: b.skew_deg, ..Default::default() }}>
                <text x="0" y="0" font-family="Kanit" font-weight="900" font-size={b.font_size} fill={b.text_color.as_str()}>
                    {b.text.as_str()}
                </text>
            </g>
            </g>
        </g>
    )
}

/// Cash-pop (pop-in overshoot, settle, fade-out). Perilaku animasi tetap
/// (5f pop back.out(2) 0.5->1.5, settle 1.2 dalam 3f).
pub fn cash_pop_svg<'a>(c: &'a CashPopSpec, g: usize) -> Svgr<'a> {
    if g < c.pop_frame || g >= c.out_end_frame {
        return Svgr::empty();
    }
    let (cx, cy) = (c.center[0], c.center[1]);
    let (mut scale, mut op) = (1.2, 1.0);
    if g < c.pop_frame + 5 {
        let f = back_out(2.0, (g - c.pop_frame) as f64 / 5.0);
        scale = 0.5 + 1.0 * f;
        op = f.clamp(0.0, 1.0);
    } else if g < c.pop_frame + 8 {
        scale = 1.5 - 0.3 * (g - (c.pop_frame + 5)) as f64 / 3.0;
    } else if g >= c.out_start_frame {
        op = (1.0 - (g - c.out_start_frame) as f64 / (c.out_end_frame - c.out_start_frame) as f64)
            .clamp(0.0, 1.0);
    }
    let tf = around(cx, cy, scale, 0.0);
    // §8.6: lihat `sticker_svg` — isi statis di-isolasi supaya
    // raster-nya dipakai ulang antar frame.
    svgr!(
        <g opacity={op} transform={tf}>
            <g isolation="isolate">
            <g transform={Transform { translate_x: c.text_pos[0], translate_y: c.text_pos[1], skew_x: c.skew_deg, ..Default::default() }}>
                <text x="0" y="0" text-anchor="middle" font-family="Kanit" font-weight="900"
                    font-size={c.font_size} fill={c.fill.as_str()} stroke={c.stroke.as_str()} stroke-width={c.stroke_width}
                    paint-order="stroke">
                    {c.text.as_str()}
                </text>
            </g>
            </g>
        </g>
    )
}

/// Opasitas gold flash di frame global g: 0 -> peak dalam rise_frames,
/// kembali 0 dalam fall_frames (Fase 1: 0 -> 0.5 dalam 2f, balik 0 dalam 10f).
pub fn gold_flash_opacity(flash: &GoldFlashSpec, g: usize) -> f64 {
    if g < flash.frame || g >= flash.frame + flash.rise_frames + flash.fall_frames {
        0.0
    } else if g < flash.frame + flash.rise_frames {
        flash.peak * (g - flash.frame) as f64 / flash.rise_frames as f64
    } else {
        flash.peak * (1.0 - (g - flash.frame - flash.rise_frames) as f64 / flash.fall_frames as f64)
    }
}

// ---------- HitVfx (§9.5) ----------
//
// Satu hit = flash + ring + speed-lines yang puncaknya di frame impact
// (`hit.frame`) dan meluruh dalam 8–12f. Perilaku animasi tetap (seperti
// sticker/badge/cash-pop); semua angka dari spec + konstanta HIT_* di
// `clipvid-spec` (satu sumber kebenaran dengan validator).
// - Flash: glow radial putih-emas (gradasi `#hit-flash-grad` di defs
//   lib.rs) — puncak 0.55 DI frame impact, luruh linear 8f. Glow adalah
//   cahaya, bukan oklusi (lihat validator: tidak masuk radius oklusi).
// - Ring: cincin putih mengembang 30 -> 120px dalam 12f, opasitas
//   0.9 -> 0.
// - Speed-lines: 8 garis radial (tiap 45°) dari r=60 mengembang ke
//   r=180 dalam 8f, opasitas 0.9 -> 0.

/// Puncak flash hit = 0.55 — sedikit di atas peak gold flash biasa
/// (0.5) karena flash hit lokal + singkat, bukan full-screen.
pub const HIT_FLASH_PEAK: f64 = 0.55;
/// Radius awal ring (px) — cincin mulai kecil lalu mengembang.
pub const HIT_RING_MIN_RADIUS: f64 = 30.0;
/// Radius dalam speed-lines (px) — garis mulai di sini, bukan di anchor.
pub const HIT_SPEED_LINES_INNER: f64 = 60.0;
/// Jumlah garis kecepatan (tiap 45°).
pub const HIT_SPEED_LINES_COUNT: usize = 8;

/// Opasitas flash hit di frame global g (0 bila flash mati / di luar
/// jendela 8f). Puncak DI frame impact.
pub fn hit_flash_opacity(hit: &HitSpec, g: usize) -> f64 {
    if !hit.vfx.flash {
        return 0.0;
    }
    let dt = g as i64 - hit.frame as i64;
    if dt < 0 || dt >= HIT_FLASH_FRAMES as i64 {
        0.0
    } else {
        HIT_FLASH_PEAK * (1.0 - dt as f64 / HIT_FLASH_FRAMES as f64)
    }
}

/// (radius, opasitas) ring hit di frame g, atau None bila ring mati /
/// di luar jendela 12f.
pub fn hit_ring_state(hit: &HitSpec, g: usize) -> Option<(f64, f64)> {
    if !hit.vfx.ring {
        return None;
    }
    let dt = g as i64 - hit.frame as i64;
    if dt < 0 || dt >= HIT_RING_FRAMES as i64 {
        return None;
    }
    let t = dt as f64 / HIT_RING_FRAMES as f64;
    Some((
        HIT_RING_MIN_RADIUS + (HIT_RING_MAX_RADIUS - HIT_RING_MIN_RADIUS) * t,
        0.9 * (1.0 - t),
    ))
}

/// (radius luar, opasitas) speed-lines hit di frame g, atau None bila
/// mati / di luar jendela 8f.
pub fn hit_speed_lines_state(hit: &HitSpec, g: usize) -> Option<(f64, f64)> {
    if !hit.vfx.speed_lines {
        return None;
    }
    let dt = g as i64 - hit.frame as i64;
    if dt < 0 || dt >= HIT_SPEED_LINES_FRAMES as i64 {
        return None;
    }
    let t = dt as f64 / HIT_SPEED_LINES_FRAMES as f64;
    Some((
        HIT_SPEED_LINES_INNER + HIT_SPEED_LINE_LEN * t,
        0.9 * (1.0 - t),
    ))
}

/// SVG VFX satu hit di frame global g — kosong di luar jendela efek
/// (frame..frame+12). Dipanggil `ClipVideo::render_frame` untuk tiap hit.
pub fn hit_vfx_svg<'a>(hit: &'a HitSpec, g: usize) -> Svgr<'a> {
    let flash_op = hit_flash_opacity(hit, g);
    let ring = hit_ring_state(hit, g);
    let lines = hit_speed_lines_state(hit, g);
    if flash_op == 0.0 && ring.is_none() && lines.is_none() {
        return Svgr::empty();
    }
    let (ax, ay) = (hit.vfx.anchor[0], hit.vfx.anchor[1]);
    let flash = if flash_op > 0.0 {
        svgr!(
            <circle cx={ax} cy={ay} r={HIT_FLASH_RADIUS} fill="url(#hit-flash-grad)" opacity={flash_op} />
        )
    } else {
        Svgr::empty()
    };
    let ring_svg = match ring {
        Some((r, op)) => svgr!(
            <circle cx={ax} cy={ay} r={r} fill="none" stroke="#FFFFFF" stroke-width="10" opacity={op} />
        ),
        None => Svgr::empty(),
    };
    let lines_svg: Vec<Svgr> = match lines {
        Some((r_out, op)) => (0..HIT_SPEED_LINES_COUNT)
            .map(|k| {
                let a = (k as f64 * 360.0 / HIT_SPEED_LINES_COUNT as f64).to_radians();
                let (x1, y1) = (
                    ax + HIT_SPEED_LINES_INNER * a.cos(),
                    ay + HIT_SPEED_LINES_INNER * a.sin(),
                );
                let (x2, y2) = (ax + r_out * a.cos(), ay + r_out * a.sin());
                svgr!(
                    <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="#FFFFFF" stroke-width="8" opacity={op} />
                )
            })
            .collect(),
        None => Vec::new(),
    };
    svgr!(
        <g>
            {flash}
            {ring_svg}
            {lines_svg}
        </g>
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{ClipSpec, load_captions_file};

    /// Wiring slow-mo v2: `.speed()` hanya pada Clip gameplay, facecam
    /// tetap 1×. Dibuktikan lewat field `speed` fframes `Clip` (pub) —
    /// bukan lewat render (render butuh VOD + RAM, lihat preflight).
    #[test]
    fn hit_flash_peaks_at_impact_and_decays() {
        let hit = HitSpec {
            frame: 472,
            sfx: crate::spec::HitSfxSpec {
                file: "punch.wav".into(),
                gain_db: -3.0,
            },
            vfx: crate::spec::HitVfxSpec {
                flash: true,
                ring: false,
                speed_lines: false,
                anchor: [540.0, 980.0],
            },
        };
        // Puncak DI frame impact, bukan 1f sesudahnya.
        assert!((hit_flash_opacity(&hit, 472) - 0.55).abs() < 1e-9);
        assert!((hit_flash_opacity(&hit, 476) - 0.275).abs() < 1e-9);
        assert_eq!(hit_flash_opacity(&hit, 480), 0.0);
        assert_eq!(hit_flash_opacity(&hit, 471), 0.0);
        // Flash mati -> selalu 0.
        let mut off = hit.clone();
        off.vfx.flash = false;
        assert_eq!(hit_flash_opacity(&off, 472), 0.0);
    }

    #[test]
    fn hit_ring_expands_and_fades() {
        let hit = HitSpec {
            frame: 472,
            sfx: crate::spec::HitSfxSpec {
                file: "punch.wav".into(),
                gain_db: -3.0,
            },
            vfx: crate::spec::HitVfxSpec {
                flash: false,
                ring: true,
                speed_lines: false,
                anchor: [540.0, 980.0],
            },
        };
        let (r0, o0) = hit_ring_state(&hit, 472).unwrap();
        assert!((r0 - 30.0).abs() < 1e-9);
        assert!((o0 - 0.9).abs() < 1e-9);
        let (r6, o6) = hit_ring_state(&hit, 478).unwrap();
        assert!((r6 - 75.0).abs() < 1e-9);
        assert!((o6 - 0.45).abs() < 1e-9);
        assert!(hit_ring_state(&hit, 484).is_none());
        assert!(hit_ring_state(&hit, 471).is_none());
    }

    #[test]
    fn hit_speed_lines_expand_and_fade() {
        let hit = HitSpec {
            frame: 472,
            sfx: crate::spec::HitSfxSpec {
                file: "punch.wav".into(),
                gain_db: -3.0,
            },
            vfx: crate::spec::HitVfxSpec {
                flash: false,
                ring: false,
                speed_lines: true,
                anchor: [540.0, 980.0],
            },
        };
        let (r0, o0) = hit_speed_lines_state(&hit, 472).unwrap();
        assert!((r0 - 60.0).abs() < 1e-9);
        assert!((o0 - 0.9).abs() < 1e-9);
        let (r4, o4) = hit_speed_lines_state(&hit, 476).unwrap();
        assert!((r4 - 120.0).abs() < 1e-9);
        assert!((o4 - 0.45).abs() < 1e-9);
        assert!(hit_speed_lines_state(&hit, 480).is_none());
    }

    #[test]
    fn segment_scene_wires_speed_to_gameplay_only() {
        let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../clipvid-spec/examples/nyolong");
        let spec = ClipSpec::load(&base.join("clip.json")).unwrap();
        let cues = load_captions_file(&base.join("media").join(&spec.captions.file)).unwrap();
        let mut seg = spec.segments[0].clone();
        seg.speed = 0.5;
        let scene = SegmentScene::new(
            &seg,
            spec.vod.as_str(),
            &cues,
            0.0,
            "url(#grade-0)".to_string(),
            spec.gameplay.display,
            spec.facecam.display,
            spec.gameplay.clip_rect,
        );
        assert!((scene.gameplay.speed - 0.5).abs() < f32::EPSILON);
        assert!((scene.facecam.speed - 1.0).abs() < f32::EPSILON);
        // frames/total/scene-start tidak berubah oleh speed.
        assert_eq!(scene.frames, 452);
    }

    #[test]
    fn segment_scene_default_speed_is_1() {
        let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../clipvid-spec/examples/nyolong");
        let spec = ClipSpec::load(&base.join("clip.json")).unwrap();
        let cues = load_captions_file(&base.join("media").join(&spec.captions.file)).unwrap();
        let scene = SegmentScene::new(
            &spec.segments[0],
            spec.vod.as_str(),
            &cues,
            0.0,
            "url(#grade-0)".to_string(),
            spec.gameplay.display,
            spec.facecam.display,
            spec.gameplay.clip_rect,
        );
        assert!((scene.gameplay.speed - 1.0).abs() < f32::EPSILON);
        assert!((scene.facecam.speed - 1.0).abs() < f32::EPSILON);
    }
}

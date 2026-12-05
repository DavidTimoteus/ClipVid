//! Fase 1 prototype: rebuild Nyolong v5 ("Alhamdulillah Berhasil Nyolong")
//! end-to-end in Rust (fframes) — proof that the ClipVid super engine can
//! carry a real, already-valid clip: 3 segments + dissolve + SFX/BGM mix +
//! stickers/badges + outro, at 1080x1920 60fps, -14 LUFS.
//!
//! Spec source (all measured, nothing fabricated):
//! - `~/workspace/motion-klip/alhamdulillah-nyolong-g2/hf/index.html` (v5,
//!   authoritative composition + geometry)
//! - `.../hf/words.js` (31 words / 11 chunks, VTT timings, converted to
//!   `media/nyolong_words.captions.json` — true chunk boundaries, true word
//!   times; the v5 SUB_SWITCH (+15f) is NOT applied: words appear at their
//!   true onset, 9-15f earlier than v5's mid-dissolve switch)
//! - `.../work/VERIFIKASI_v5.md` (final v5 md5 f9ab6543..., 1014f, -14.02 LUFS)
//! - Fase 0 trial: PiP crop (1560,820) 360x180, font family "Kanit",
//!   normalize_lufs(-14) verified at -14.0 LUFS by ebur128.
//!
//! Deliberate deviations from v5 (documented, not hidden):
//! 1. Dissolve placement: fframes `Overlap::Previous(0.5)` cross-fades in the
//!    0.5s BEFORE the audio cut (422-452, 502-532); v5 dissolves in the 0.5s
//!    AFTER the cut (452-482, 532-562) with the outgoing video extended.
//!    The dissolve itself is a true 0.5s linear cross-dissolve in both cases;
//!    the incoming clip uses a 0.5s VOD pre-roll so A/V sync at and after the
//!    cut is EXACT (voice starts at the boundary, video shows the window
//!    start at the boundary). Audio stays hard-cut at 452/532 like v5.
//! 2. Torn-cut white edge along the facecam bottom (y 524-540): v5 has a hard
//!    edge there; the prototype adds the torn-cut per PRD FR-03 / task spec.
//! 3. Captions: fframes `Captions` component, Reveal mode, Kanit 900 upright
//!    72px (v5: italic 72px, hero words 80px, gold gradient + gloss).
//!    Timing (words, chunks) is identical to v5.
//! 4. Grade (saturate/contrast/brightness) via one feColorMatrix per segment.
//! 5. Sticker/badge/cash-pop shadows are flat offset rects (no blur —
//!    feGaussianBlur is slow on the CPU backend), text skewed -12 deg to
//!    mimic the browser-synthesised italic of Kanit Black.

use fframes::captions::{CaptionClock, CaptionMode, CaptionRect, Captions};
use fframes::{
    AudioMap, AudioMixOptions, AudioTimestamp::*, AudioTrack, Clip, Ducking, Duration,
    FFramesContext, Frame, MediaDirectory, Overlap, RenderOptions, Rotate, Scale, Scene,
    Scenes, Svgr, Transform, Video, cli, svgr,
};
use std::process::ExitCode;

// ---------- canvas / timing ----------
const FPS: f64 = 60.0;

// ---------- geometry (from hf/index.html, measured) ----------
// Gameplay: crop 845x1080 @ (350,0) -> display 2454x1380 @ (-447,540),
// wrapper (0,540,1080,1380). Facecam: crop 360x180 @ (1560,820) ->
// display 5760x3240 @ (-4680,-2460), wrapper (0,0,1080,540).
// NOTE: all image coords are ABSOLUTE canvas coords (there is no
// translate(0,540) wrapper in the SVG); an earlier build placed the
// gameplay image at y=0 (wrapper-local), which showed the BOTTOM 60% of
// the VOD frame and left the bottom 480px black (smoke f200, 4 Des).
const GAMEPLAY_IMG: (f64, f64, f64, f64) = (-447.0, 540.0, 2454.0, 1380.0);
const FACECAM_IMG: (f64, f64, f64, f64) = (-4680.0, -2460.0, 5760.0, 3240.0);

// VOD windows (seconds of vod-gameplay-02.mp4, VOD-GAMEPLAY #2).
// S2/S3 clips start 0.5s BEFORE their window (pre-roll) so the dissolve
// (Overlap::Previous) shows the incoming shot fading in while the voice
// still starts exactly at the boundary — A/V sync preserved.
const S1_VOD: (f64, f64) = (949.92, 957.45);
const S2_VOD: (f64, f64) = (1004.26, 1006.10); // window 1004.76-1006.10 + 0.5s pre-roll
const S3_VOD: (f64, f64) = (1178.80, 1183.333); // window 1179.30-1183.333 + 0.5s pre-roll

// Segment durations in frames (clip frames, v5 structure).
const S1_FRAMES: usize = 452;
const S2_FRAMES: usize = 80;
const S3_FRAMES: usize = 242;
const OUTRO_FRAMES: usize = 240;

// ---------- overlays ----------
// Stickers "DOSA +++": (x, y, rotation_deg, pop_frame). Measured text width
// 221px @52px -> box 279x92 (padding 14/24/16 + border 5).
const STICKERS: [(f64, f64, f64, usize); 5] = [
    (70.0, 1060.0, -8.0, 644),
    (640.0, 1080.0, 7.0, 669),
    (110.0, 1330.0, 10.0, 694),
    (600.0, 1380.0, -6.0, 719),
    (330.0, 1620.0, 9.0, 744),
];
const STICKER_W: f64 = 279.0;
const STICKER_H: f64 = 92.0;
// Badge AURA +9999: (770,1030), box 301x70 (text 259px @44px + padding + border).
const BADGE_POS: (f64, f64) = (770.0, 1030.0);
const BADGE_W: f64 = 301.0;
const BADGE_H: f64 = 70.0;

// SFX placement (clip frames, v5 — burst lands 0-3f before its visual beat).
// ka-ching 450 (cash-pop 452) / scratch 565 + sub-bass 566 ("Alhamdulillah" 568)
// / WOMP WOMP 643 ("nyolong." 644) / AKH 674 ("Eh," 677) / BRUH 747 ("ngomong" 747)
// / Faaah 641/666/691/716/741 (sticker pops - 3f).
const SFX: [(&str, f32, f32); 11] = [
    ("sfx_kaching.wav", 450.0 / 60.0, 0.0), // gain dB: vol 1.0
    ("sfx_scratch.wav", 565.0 / 60.0, -0.92), // vol 0.9
    ("sub_bass_impact.wav", 566.0 / 60.0, 0.83), // vol 1.1
    ("sfx_wompwomp.wav", 643.0 / 60.0, 0.0), // vol 1.0
    ("akh_trim.wav", 674.0 / 60.0, -1.94), // vol 0.8
    ("bruh_trim.wav", 747.0 / 60.0, -1.94), // vol 0.8
    ("faaah_trim.wav", 641.0 / 60.0, -1.94),
    ("faaah_trim.wav", 666.0 / 60.0, -1.94),
    ("faaah_trim.wav", 691.0 / 60.0, -1.94),
    ("faaah_trim.wav", 716.0 / 60.0, -1.94),
    ("faaah_trim.wav", 741.0 / 60.0, -1.94),
];

// ---------- voice chunks (from hf/words.js — true VTT chunk boundaries,
// global clip seconds) ----------
// Ducking in fframes is RANGE-based (Ducking doc: "attenuation while a
// voice plays"; voice ranges < merge_gap apart are merged): one voice
// track per SEGMENT keeps the BGM ducked at a CONSTANT depth for the
// whole segment, because the voice track's range is the whole window.
// v5's post-mix sidechain is LEVEL-based (threshold): the BGM swells in
// the 2.18-5.6s dialog gap (gap/voice 1.32x, measured on mix_v5-render).
// To get the same dynamic ducking in fframes, the voice is split into
// one track per CHUNK, so the ducking releases in the inter-chunk gaps
// (only the 2.18-5.6s gap is wider than merge_gap 0.8s).
const CHUNKS: [(f64, f64); 11] = [
    (0.0, 0.4),       // Entar dulu ada
    (0.4, 2.1833),    // polisi depan, Men.
    (5.6, 6.4833),    // Uh, nice banget.
    (6.4833, 7.5333), // Sambil sebat gila kita
    (7.5333, 7.9667), // guys, jangan bilang
    (7.9667, 8.9667), // siapa-siapa, Guys.
    (8.9667, 10.2),   // Nice. Alhamdulillah
    (10.2, 11.2833),  // kita berhasil nyolong.
    (11.2833, 11.9667), // Eh, gak gak
    (11.9667, 12.45), // pantas enggak sih
    (12.45, 12.9),    // ngomong gitu?
];

/// GSAP back.out(s): f(0)=0, f(1)=1, overshoots above 1 mid-way.
fn back_out(s: f64, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let u = t - 1.0;
    1.0 + (s + 1.0) * u * u * u + s * u * u
}

fn ease_out_quad(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

fn ease_in_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// Combined saturate -> contrast -> brightness as one feColorMatrix 4x5.
fn grade_matrix(sat: f64, con: f64, bri: f64) -> String {
    let l = [0.2126, 0.7152, 0.0722];
    let mut s = [[0.0f64; 5]; 5];
    for i in 0..3 {
        for j in 0..3 {
            s[i][j] = (1.0 - sat) * l[j] + if i == j { sat } else { 0.0 };
        }
    }
    s[3][3] = 1.0;
    s[4][4] = 1.0;
    let mut c = [[0.0f64; 5]; 5];
    for i in 0..3 {
        c[i][i] = con;
        c[i][4] = 0.5 * (1.0 - con);
    }
    c[3][3] = 1.0;
    c[4][4] = 1.0;
    let mut b = [[0.0f64; 5]; 5];
    for i in 0..3 {
        b[i][i] = bri;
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
    for i in 0..4 {
        for j in 0..5 {
            parts.push(format!("{:.4}", m[i][j]));
        }
    }
    parts.join(" ")
}

/// Scale (optionally + rotate) around a canvas point, as one Transform.
/// Order inside Transform: translate -> rotate -> scale, i.e. p -> T(R(S(p))).
/// We want p -> R*S*(p-c) + c, so t = c - R*S*c.
fn around(cx: f64, cy: f64, scale: f64, rot_deg: f64) -> Transform {
    let th = rot_deg.to_radians();
    let (co, si) = (th.cos(), th.sin());
    // R*S*c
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

// ---------- one segment (S1/S2/S3) ----------

#[derive(Debug)]
pub struct SegmentScene {
    gameplay: Clip<'static>,
    facecam: Clip<'static>,
    frames: usize,
    fade_in: bool,
    fade_out: bool,
    grade_filter: &'static str, // "url(#grade-s1)" etc. — filter lives in video <defs>
    push_in: bool,              // S1: slow gameplay push-in 1.00 -> 1.05
    zoom_punch: bool,           // S3: facecam snap 1.0 -> 1.12 at "Alhamdulillah"
    scene_global_start: f64, // global clip seconds where this scene's video starts
    voice_window: (f64, f64), // global clip seconds the voice covers
    vod_window_start: f64,   // VOD seconds at voice_window.0
}

impl Scene for SegmentScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames(self.frames)
    }

    fn overlap(&self) -> Overlap {
        if self.fade_in {
            Overlap::Previous(0.5)
        } else {
            Overlap::None
        }
    }

    fn audio(&self) -> AudioMap<'_> {
        // One voice track per VTT chunk overlapping this segment's voice
        // window (see the CHUNKS note above): fframes ducking is
        // range-based, so chunk tracks let the BGM release in the
        // inter-chunk gaps instead of staying ducked for the whole segment.
        let mut tracks = Vec::new();
        let mut parts: Vec<(f32, f32, f32)> = Vec::new(); // (local start, end, VOD offset)
        for &(cs, ce) in CHUNKS.iter() {
            let s = cs.max(self.voice_window.0);
            let e = ce.min(self.voice_window.1);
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
            // Segment-boundary fades (v5: 0.05s in / 0.0833s out) only on
            // the outer chunks; 5ms micro-fades on inner chunk splices
            // (inaudible, avoids clicks at contiguous word boundaries).
            let fi = if i == 0 { 0.05 } else { 0.005 };
            let fo = if i == n - 1 { 0.0833 } else { 0.005 };
            tracks.push(
                AudioTrack::new("vod-gameplay-02.mp4", Second(*ls)..Second(*le))
                    .offset(*off)
                    .fade_in(fi)
                    .fade_out(fo)
                    .voice(),
            );
        }
        // Gap fillers: the VOD audio between chunks (game sounds, footsteps,
        // safe foley) must keep playing — the voice is SPLIT at chunk
        // boundaries only so the ducking can release, not to mute the game.
        // A filler covers each inter-chunk gap inside the voice window,
        // NOT marked .voice() (it must not re-engage the ducking). Without
        // this, the 2.18-5.6s gap (RAW RMS up to 0.51 — loud safe foley)
        // goes silent except for BGM, and the ebur128 LRA balloons to 16.
        for w in parts.windows(2) {
            let gap_s = w[0].1;
            let gap_e = w[1].0;
            if gap_e <= gap_s {
                continue;
            }
            // VOD offset of the gap start: window VOD start + (gap start
            // global - window global start). Gap start global =
            // scene_global_start + gap_s (gap_s is scene-local).
            let gap_global = self.scene_global_start + gap_s as f64;
            let vod_off = (self.vod_window_start + (gap_global - self.voice_window.0)) as f32;
            tracks.push(
                AudioTrack::new("vod-gameplay-02.mp4", Second(gap_s)..Second(gap_e))
                    .offset(vod_off)
                    .fade_in(0.005)
                    .fade_out(0.005),
            );
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let t = frame.seconds() as f64; // scene-local seconds
        // BUG (ketemu 4 Des ~19:35, gate G7 clip 500): `dur` HARUS panjang
        // scene SEBENARNYA, bukan `self.frames`. Overlap::Previous(0.5)
        // memperpanjang scene 30f (S2: durasi nominal 80f, scene nyata
        // 422..532 = 110f). Dengan dur nominal, fade-out S2 mulai di
        // t=0.833s (global 472) dan mencapai 0 di global 502 — padahal S3
        // baru mulai 502 — jadi ada lubang HITAM 30f (472..502) + dissolve
        // S2/S3 jadi fade-from-black, bukan cross-dissolve. Bukti: F1 f500
        // hampir hitam total (facecam + gameplay gelap, hanya overlay yang
        // kelihatan) vs v5 f500 terang normal; F1-vs-v5 full frame 43.36.
        // S1 tidak kena (tanpa pre-roll, durasi nominal = nyata).
        let dur = (self.frames + if self.fade_in { 30 } else { 0 }) as f64 / FPS;
        // Cross-dissolve (linear, like v5 ease none): fade in over the first
        // 0.5s (Overlap window), fade out over the last 0.5s.
        let mut op = 1.0;
        if self.fade_in && t < 0.5 {
            op = (t / 0.5).clamp(0.0, 1.0);
        }
        if self.fade_out && t > dur - 0.5 {
            op = ((dur - t) / 0.5).clamp(0.0, 1.0);
        }
        // S1 push-in: gameplay scale 1.00 -> 1.05 linear, origin (540,690)
        // in WRAPPER-local coords = absolute (540,1230) on the canvas.
        let push = if self.push_in {
            1.0 + 0.05 * (t / dur).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let push_tf = Transform {
            translate_x: 540.0 * (1.0 - push),
            translate_y: 1230.0 * (1.0 - push),
            scale: Scale { x: push, y: push },
            ..Default::default()
        };
        // S3 zoom-punch: facecam 1.0 -> 1.12 snap 6f at scene-local 1.1s
        // (clip 568), hold, ramp-out 15f at scene-local 4.2833s (clip 759),
        // origin = face centre (345,225) in the facecam wrapper.
        let zoom = if self.zoom_punch {
            if t < 1.1 {
                1.0
            } else if t < 1.2 {
                1.0 + 0.12 * ease_out_quad((t - 1.1) / 0.1)
            } else if t < 4.2833 {
                1.12
            } else if t < 4.5333 {
                1.12 - 0.12 * ease_in_out((t - 4.2833) / 0.25)
            } else {
                1.0
            }
        } else {
            1.0
        };
        let zoom_tf = Transform {
            translate_x: 345.0 * (1.0 - zoom),
            translate_y: 225.0 * (1.0 - zoom),
            scale: Scale { x: zoom, y: zoom },
            ..Default::default()
        };
        let gameplay = self.gameplay.image(&frame, ctx);
        let facecam = self.facecam.image(&frame, ctx);
        svgr!(
            <g opacity={op}>
                <g clip-path="url(#gameplay-crop)">
                    <g filter={self.grade_filter}>
                        <g transform={push_tf}>
                            {gameplay.map(|image| svgr!(
                                <image href={image.href()} x={GAMEPLAY_IMG.0} y={GAMEPLAY_IMG.1}
                                    width={GAMEPLAY_IMG.2} height={GAMEPLAY_IMG.3}
                                    preserveAspectRatio="none" />
                            ))}
                            <rect x="0" y="540" width="1080" height="1380" fill="url(#vig)" />
                        </g>
                    </g>
                </g>
                <g clip-path="url(#facecam-crop)">
                    <g transform={zoom_tf}>
                        {facecam.map(|image| svgr!(
                            <image href={image.href()} x={FACECAM_IMG.0} y={FACECAM_IMG.1}
                                width={FACECAM_IMG.2} height={FACECAM_IMG.3}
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
pub struct OutroScene {
    clip: Clip<'static>,
}

impl Scene for OutroScene {
    fn duration(&self) -> Duration<'_> {
        Duration::Frames(OUTRO_FRAMES)
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::from([AudioTrack::new(
            "outro_1080p60.mp4",
            Second(0.)..Second(4.),
        )])
    }

    fn render_frame<'a>(&'a self, frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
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

// ---------- the clip ----------

pub struct NyolongClip {
    s1: SegmentScene,
    s2: SegmentScene,
    s3: SegmentScene,
    outro: OutroScene,
    captions: Captions,
    grade_s1: String,
    grade_s2: String,
    grade_s3: String,
}

impl NyolongClip {
    fn new() -> Self {
        Self {
            s1: SegmentScene {
                gameplay: Clip::new("vod-gameplay-02.mp4", S1_VOD.0..S1_VOD.1),
                facecam: Clip::new("vod-gameplay-02.mp4", S1_VOD.0..S1_VOD.1),
                frames: S1_FRAMES,
                fade_in: false,
                fade_out: true,
                grade_filter: "url(#grade-s1)",
                push_in: true,
                zoom_punch: false,
                scene_global_start: 0.0,
                voice_window: (0.0, 7.5333),
                vod_window_start: 949.92,
            },
            s2: SegmentScene {
                gameplay: Clip::new("vod-gameplay-02.mp4", S2_VOD.0..S2_VOD.1),
                facecam: Clip::new("vod-gameplay-02.mp4", S2_VOD.0..S2_VOD.1),
                frames: S2_FRAMES,
                fade_in: true,
                fade_out: true,
                grade_filter: "url(#grade-s2)",
                push_in: false,
                zoom_punch: false,
                scene_global_start: 422.0 / 60.0,
                voice_window: (7.5333, 8.8667),
                vod_window_start: 1004.76,
            },
            s3: SegmentScene {
                gameplay: Clip::new("vod-gameplay-02.mp4", S3_VOD.0..S3_VOD.1),
                facecam: Clip::new("vod-gameplay-02.mp4", S3_VOD.0..S3_VOD.1),
                frames: S3_FRAMES,
                fade_in: true,
                fade_out: false,
                grade_filter: "url(#grade-s3)",
                push_in: false,
                zoom_punch: true,
                scene_global_start: 502.0 / 60.0,
                voice_window: (8.8667, 12.9),
                vod_window_start: 1179.30,
            },
            outro: OutroScene {
                clip: Clip::new("outro_1080p60.mp4", 0.0..4.0),
            },
            captions: Captions::from_media(
                "nyolong_words.captions.json",
                CaptionRect::new(40.0, 745.0, 1000.0, 90.0),
            )
            .font("Kanit", 72)
            .font_weight(900)
            .line_height(1.15)
            .mode(CaptionMode::Reveal)
            .clock(CaptionClock::Global)
            .active_fill("#ffd166")
            .spoken_fill("#ffffff")
            .outline("#000000", 3.0),
            // Grades from hf/index.html: S1 sat 1.05/con 1.03, S2 sat 1.28/
            // con 1.10/bri 1.03, S3 sat 1.12/con 1.06.
            grade_s1: grade_matrix(1.05, 1.03, 1.0),
            grade_s2: grade_matrix(1.28, 1.10, 1.03),
            grade_s3: grade_matrix(1.12, 1.06, 1.0),
        }
    }

    /// Gold radial flash at "Alhamdulillah" (clip 568): 0 -> 0.5 in 2f,
    /// back to 0 in 10f. Under the subtitles, over the video.
    fn gold_flash_opacity(g: usize) -> f64 {
        if g < 568 || g >= 580 {
            0.0
        } else if g < 570 {
            0.5 * (g - 568) as f64 / 2.0
        } else {
            0.5 * (1.0 - (g - 570) as f64 / 10.0)
        }
    }

    /// Badge AURA +9999: pop-in at clip 452 (6f back.out(2)), out at 644 (6f).
    fn badge_aura(&self, g: usize) -> Svgr<'_> {
        if g < 452 || g >= 650 {
            return Svgr::empty();
        }
        let (cx, cy) = (BADGE_POS.0 + BADGE_W / 2.0, BADGE_POS.1 + BADGE_H / 2.0);
        let (mut scale, mut op) = (1.0, 1.0);
        if g < 458 {
            let f = back_out(2.0, (g - 452) as f64 / 6.0);
            scale = 0.6 + 0.4 * f;
            op = f.clamp(0.0, 1.0);
        } else if g >= 644 {
            op = (1.0 - (g - 644) as f64 / 6.0).clamp(0.0, 1.0);
        }
        let tf = around(cx, cy, scale, -2.0);
        svgr!(
            <g opacity={op} transform={tf}>
                <rect x={BADGE_POS.0} y={BADGE_POS.1} width={BADGE_W} height={BADGE_H}
                    rx="12" fill="#001408" fill-opacity="0.82"
                    stroke="#00E676" stroke-width="3" />
                <g transform={Transform { translate_x: BADGE_POS.0 + 21.0, translate_y: BADGE_POS.1 + 45.0, skew_x: -12.0, ..Default::default() }}>
                    <text x="0" y="0" font-family="Kanit" font-weight="900" font-size="44" fill="#00E676">
                        "AURA +9999"
                    </text>
                </g>
            </g>
        )
    }

    /// One DOSA +++ sticker (pop-in slap 6f back.out(2.5) from scale 1.8),
    /// stays stuck until the outro at 774.
    fn sticker(&self, idx: usize, g: usize) -> Svgr<'_> {
        let (x, y, rot, pop) = STICKERS[idx];
        if g < pop || g >= 774 {
            return Svgr::empty();
        }
        let (cx, cy) = (x + STICKER_W / 2.0, y + STICKER_H / 2.0);
        let (mut scale, mut op) = (1.0, 1.0);
        if g < pop + 6 {
            let f = back_out(2.5, (g - pop) as f64 / 6.0);
            scale = 1.8 - 0.8 * f;
            op = f.clamp(0.0, 1.0);
        }
        let tf = around(cx, cy, scale, rot);
        svgr!(
            <g opacity={op} transform={tf}>
                <rect x={x + 4.0} y={y + 6.0} width={STICKER_W} height={STICKER_H}
                    rx="12" fill="#000000" fill-opacity="0.35" />
                <rect x={x} y={y} width={STICKER_W} height={STICKER_H}
                    rx="12" fill="#FFFDF5" stroke="#FFFFFF" stroke-width="5" />
                <g transform={Transform { translate_x: x + 29.0, translate_y: y + 58.0, skew_x: -12.0, ..Default::default() }}>
                    <text x="0" y="0" font-family="Kanit" font-weight="900" font-size="52" fill="#E60026">
                        "DOSA +++"
                    </text>
                </g>
            </g>
        )
    }

    /// Cash-pop "+$1,449": pop-in at 452 (5f, 0.5x -> 1.5x back.out(2)),
    /// settle 1.2x in 3f, fade out 522-532.
    fn cash_pop(&self, g: usize) -> Svgr<'_> {
        if g < 452 || g >= 532 {
            return Svgr::empty();
        }
        let (cx, cy) = (540.0, 892.0);
        let (mut scale, mut op) = (1.2, 1.0);
        if g < 457 {
            let f = back_out(2.0, (g - 452) as f64 / 5.0);
            scale = 0.5 + 1.0 * f;
            op = f.clamp(0.0, 1.0);
        } else if g < 460 {
            scale = 1.5 - 0.3 * (g - 457) as f64 / 3.0;
        } else if g >= 522 {
            op = (1.0 - (g - 522) as f64 / 10.0).clamp(0.0, 1.0);
        }
        let tf = around(cx, cy, scale, 0.0);
        svgr!(
            <g opacity={op} transform={tf}>
                <g transform={Transform { translate_x: 540.0, translate_y: 906.0, skew_x: -12.0, ..Default::default() }}>
                    <text x="0" y="0" text-anchor="middle" font-family="Kanit" font-weight="900"
                        font-size="64" fill="#FFE500" stroke="#000000" stroke-width="3"
                        paint-order="stroke">
                        "+$1,449"
                    </text>
                </g>
            </g>
        )
    }
}

impl Video for NyolongClip {
    const FPS: usize = 60;
    const WIDTH: usize = 1080;
    const HEIGHT: usize = 1920;

    fn duration(&self) -> Duration<'_> {
        Duration::Auto // 452 + 80 + 242 + 240 = 1014f = 16.9s
    }

    fn define_scenes(&self) -> Scenes<'_> {
        let scenes: Vec<&dyn Scene> = vec![&self.s1, &self.s2, &self.s3, &self.outro];
        Scenes::from(scenes)
    }

    fn audio(&self) -> AudioMap<'_> {
        // BGM + SFX live on the video timeline (global seconds).
        // Relative levels mirror the v5 post-mix (vol -> dB); the master
        // loudness is trimmed with RenderOptions.audio_mix.master_gain_db
        // after measuring `audio analyze` (no per-track normalize_lufs —
        // that would break the mix balance).
        let mut tracks: Vec<AudioTrack> = vec![
            AudioTrack::new("scheming_8s.wav", Second(0.)..Second(8.))
                .fade_in(0.1)
                .fade_out(0.5)
                .duck(Ducking {
                    depth_db: -6.0,
                    ..Default::default()
                }),
            AudioTrack::new("covert_480_774.wav", Second(8.)..Second(12.9))
                .fade_in(0.5)
                .duck_under_voice(),
        ];
        for (file, at, gain_db) in SFX.iter() {
            tracks.push(
                AudioTrack::new(*file, Second(*at)..Eof).gain_db(*gain_db),
            );
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let g = frame.global_index;
        let scenes = ctx.render_scenes(&frame);
        let captions = self.captions.render(&mut frame, ctx);
        let wm = ctx.get_image("watermark_kacaunk.png");
        let banner = ctx.get_image("watermark_resmi.png");
        let grain = ctx.get_image("grain.png");
        let show_wm = (48..774).contains(&g); // segments only: v5 f770
        // shows the pill (dark-px frac 0.661) but v5 f900 (outro, inside
        // the "48-930" range quoted in VERIFIKASI_v5.md) shows NO pill
        // (0.000) and NO banner — the outro scene covers / ends them.
        // The torn-cut edge is the facecam edge: segment-only too.
        let flash_op = Self::gold_flash_opacity(g);
        svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1920" viewBox="0 0 1080 1920">
                <defs>
                    <clipPath id="gameplay-crop">
                        <rect x="0" y="540" width="1080" height="1380" />
                    </clipPath>
                    <clipPath id="facecam-crop">
                        <rect x="0" y="0" width="1080" height="540" />
                    </clipPath>
                    // Vignette: v5 CSS `radial-gradient(ellipse 78% 72%
                    // at 50% 46%, transparent 55%, rgba(0,0,0,0.30))` —
                    // CSS ellipse percentages are relative to the FULL
                    // width/height, so rx=0.78*1080=842, ry=0.72*1380=994.
                    // In objectBoundingBox units a circle r maps to
                    // rx=r*1080, ry=r*1380; r=0.75 gives (810,1035),
                    // within 4% of v5. (An earlier build wrongly halved
                    // the radii to r=0.375 — that darkened the bottom
                    // edge to F1/RAW 0.82 where v5 is 1.00.)
                    <radialGradient id="vig" cx="0.5" cy="0.46" r="0.75">
                        <stop offset="0" stop-color="#000000" stop-opacity="0" />
                        <stop offset="0.55" stop-color="#000000" stop-opacity="0" />
                        <stop offset="1" stop-color="#000000" stop-opacity="0.3" />
                    </radialGradient>
                    <radialGradient id="gold-grad" cx="0.5" cy="0.42" r="0.75">
                        <stop offset="0" stop-color="#FFD700" stop-opacity="0.85" />
                        <stop offset="0.45" stop-color="#FFAA00" stop-opacity="0.35" />
                        <stop offset="0.75" stop-color="#FFAA00" stop-opacity="0" />
                    </radialGradient>
                    // color-interpolation-filters="sRGB" is REQUIRED: the
                    // SVG default is linearRGB, and tiny-skia then applies
                    // the matrix (designed for sRGB values, with its -0.015
                    // contrast offset) to linear values — crushing darks
                    // and dimming mid-tones (smoke f200: F1/RAW 0.62-0.68
                    // in the gameplay zone, facecam untouched at 1.06).
                    // v5's CSS grade runs in sRGB; the filter must too.
                    <filter id="grade-s1" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
                        <feColorMatrix type="matrix" values={self.grade_s1.as_str()} />
                    </filter>
                    <filter id="grade-s2" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
                        <feColorMatrix type="matrix" values={self.grade_s2.as_str()} />
                    </filter>
                    <filter id="grade-s3" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
                        <feColorMatrix type="matrix" values={self.grade_s3.as_str()} />
                    </filter>
                    <pattern id="grain-pat" width="256" height="256" patternUnits="userSpaceOnUse">
                        {grain.map(|img| svgr!(
                            <image href={img.href()} x="0" y="0" width="256" height="256" />
                        ))}
                    </pattern>
                </defs>
                {scenes}
                // Torn-cut white edge along the facecam bottom (PRD FR-03).
                // Segment-only (g < 774): v5's outro has no facecam and no
                // torn edge (v5 f800 is clean there).
                {if g < 774 { svgr!(
                <polygon fill="#ffffff" points="0,529 90,525 180,530 270,525 360,529 450,525 540,530 630,526 720,530 810,525 900,530 990,526 1080,530 1080,540 0,540" />
                ) } else { Svgr::empty() }}
                // Gold flash at "Alhamdulillah" (under subtitles, over video).
                <rect x="0" y="0" width="1080" height="1920" fill="url(#gold-grad)" opacity={flash_op} />
                // Film grain (static, 5%).
                <rect x="0" y="0" width="1080" height="1920" fill="url(#grain-pat)" opacity="0.05" />
                // Watermark + banner, frames 48-930.
                {if show_wm { wm.map(|img| svgr!(
                    <image href={img.href()} x="0" y="0" width="1080" height="1920" />
                )) } else { None }}
                {captions}
                {if show_wm { banner.map(|img| svgr!(
                    <image href={img.href()} x="0" y="540" width="1080" height="188" />
                )) } else { None }}
                {self.badge_aura(g)}
                {self.sticker(0, g)}
                {self.sticker(1, g)}
                {self.sticker(2, g)}
                {self.sticker(3, g)}
                {self.sticker(4, g)}
                {self.cash_pop(g)}
            </svg>
        )
    }
}

fn main() -> ExitCode {
    let media_dir = std::env::var("FFRAMES_MEDIA_DIR").unwrap_or_else(|_| "media".to_string());
    let folder = match MediaDirectory::read_folder(&media_dir) {
        Ok(folder) => folder,
        Err(error) => {
            eprintln!("read media folder {media_dir}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let media = match folder.process_media_source() {
        Ok(media) => media,
        Err(error) => {
            eprintln!("process media: {error}");
            return ExitCode::FAILURE;
        }
    };
    let video = NyolongClip::new();
    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            // Master trim measured from `audio analyze`: raw mix integrated
            // -7.4 LUFS (v5 loudnorm pass-1 measured -7.67 on the same mix).
            // -6.6 dB -> -12.1 LUFS (the -1 dBFS master limiter was shaving
            // ~1.9 dB at gain 0, so the change was not 1:1). -8.5 dB ->
            // -14.0 LUFS with per-segment voice tracks. After splitting the
            // voice into per-chunk tracks (dynamic ducking releases the BGM
            // in the 2.18-5.6s gap) the integrated level rose to -13.9,
            // so -8.6 dB restores -14.0. Verified by `audio analyze` after
            // this change; independent check by ffmpeg ebur128 on the
            // rendered file (gate 3).
            audio_mix: AudioMixOptions {
                master_gain_db: -8.6,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .run()
}

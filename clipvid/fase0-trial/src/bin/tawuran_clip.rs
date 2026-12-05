//! Fase 0 trial (b): one real VOD window through fframes.
//!
//! Content (all measured, nothing fabricated):
//! - Footage: tawuran_bar_3vs1_raw.mp4 (VOD-GAMEPLAY #2 window 4992-5068s,
//!   md5 d09f09daf0aae8a261490896635ef468), file seconds 20.0..30.0
//!   (= clip frames 1200..1800 = raw 20-30 s, S2 circle fight).
//! - Word timings: hf/words.js (generated from the real VTT), converted to
//!   video-relative seconds in media/tawuran_words.captions.json.
//! - Facecam PiP crop: source rect (1560,820) 360x180 — the webcam box in
//!   VOD pixels (tawuran hf/index.html: crop 360x180 @ (1560,820)).
//! - Audio: the file's own audio, file seconds 20..30, normalize_lufs(-14).
//!
//! Tests TBD (a): Clip::new as a facecam PiP source (crop via SVG clipPath +
//! white torn-cut border polygon) and TBD (b): normalize_lufs vs -14 LUFS.
use fframes::captions::{CaptionMode, CaptionRect, Captions};
use fframes::{
    AudioMap, AudioTimestamp::*, AudioTrack, Clip, Duration, FFramesContext, Frame,
    MediaDirectory, RenderOptions, Svgr, Video, cli, svgr,
};
use std::process::ExitCode;

// Source is 1920x1080 landscape; cover-fit into 1080x1920 portrait:
// scale = 1920/1080 = 1.7778 -> display 3413.33x1920, centred.
const COVER_W: f64 = 1920.0 * 1920.0 / 1080.0;
const COVER_X: f64 = (1080.0 - COVER_W) / 2.0;

// Facecam PiP: crop source rect (1560,820) 360x180 into a 360x180 box at (40,1560).
// Source rect = the webcam box in VOD pixels (index.html: crop 360x180 @ (1560,820)).
// scale = 360/360 = 1.0; displayed image 1920x1080.
const PIP_SCALE: f64 = 360.0 / 360.0;
const PIP_IMG_W: f64 = 1920.0 * PIP_SCALE;
const PIP_IMG_H: f64 = 1080.0 * PIP_SCALE;
const PIP_IMG_X: f64 = 40.0 - 1560.0 * PIP_SCALE;
const PIP_IMG_Y: f64 = 1560.0 - 820.0 * PIP_SCALE;

pub struct TawuranClip {
    clip: Clip<'static>,
    pip: Clip<'static>,
    captions: Captions,
}

impl TawuranClip {
    fn new() -> Self {
        Self {
            clip: Clip::new("tawuran_raw.mp4", 20.0..30.0),
            pip: Clip::new("tawuran_raw.mp4", 20.0..30.0),
            captions: Captions::from_media(
                "tawuran_words.captions.json",
                CaptionRect::new(60.0, 1150.0, 960.0, 280.0),
            )
            .font("Kanit", 64)
            .font_weight(900)
            .mode(CaptionMode::Highlight)
            .active_fill("#ffd166")
            .upcoming_fill("#c0c5ce")
            .spoken_fill("#ffffff")
            .outline("#000000", 3.0),
        }
    }
}

impl Video for TawuranClip {
    const FPS: usize = 60;
    const WIDTH: usize = 1080;
    const HEIGHT: usize = 1920;

    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(10.0)
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::from([
            AudioTrack::new("tawuran_raw.mp4", Second(0.)..Second(10.))
                .offset(20.)
                .normalize_lufs(-14.),
        ])
    }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let main = self.clip.image(&frame, ctx);
        let pip = self.pip.image(&frame, ctx);
        let captions = self.captions.render(&mut frame, ctx);
        svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1920" viewBox="0 0 1080 1920">
                <defs>
                    <clipPath id="pip-crop">
                        <rect x="40" y="1560" width="360" height="180" />
                    </clipPath>
                </defs>
                // Main footage, cover-fit.
                {main.map(|image| svgr!(
                    <image href={image.href()} x={COVER_X} y="0"
                        width={COVER_W} height="1920" preserveAspectRatio="none" />
                ))}
                // Facecam PiP: white torn-cut border (jagged polygon) + cropped frame.
                <polygon fill="#ffffff" points="36,1556 140,1554 240,1558 340,1554 404,1558 408,1650 402,1744 300,1742 200,1746 100,1742 36,1744 32,1650" />
                <g clip-path="url(#pip-crop)">
                    {pip.map(|image| svgr!(
                        <image href={image.href()} x={PIP_IMG_X} y={PIP_IMG_Y}
                            width={PIP_IMG_W} height={PIP_IMG_H} preserveAspectRatio="none" />
                    ))}
                </g>
                // Trial label.
                <rect x="36" y="36" width="560" height="52" fill="#000000" opacity="0.55" />
                <text x="52" y="72" font-family="Kanit" font-weight="900" font-size="28" fill="#ffffff">
                    "FASE 0 — TAWURAN 20–30s"
                </text>
                {captions}
            </svg>
        )
    }
}

fn main() -> ExitCode {
    let media_dir =
        std::env::var("FFRAMES_MEDIA_DIR").unwrap_or_else(|_| "media".to_string());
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
    let video = TawuranClip::new();
    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            ..Default::default()
        },
    )
    .run()
}

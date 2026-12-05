//! Fase 0 trial (a): the bundled fframes captions example, re-laid-out for a
//! portrait 1080x1920 canvas at 60 fps. Same speech.json track and DM Sans font
//! as examples/captions — only the layout and canvas change, so the test
//! measures the Captions component itself, not new content.
use fframes::captions::{CaptionMode, CaptionRect, Captions};
use fframes::{AudioMap, Duration, FFramesContext, Frame, MediaDirectory, RenderOptions, Svgr, Video, cli, svgr};
use std::process::ExitCode;

pub struct CaptionsPortrait {
    captions: Captions,
}

impl CaptionsPortrait {
    fn new() -> Self {
        Self {
            captions: Captions::from_media("speech.json", CaptionRect::new(90.0, 1300.0, 900.0, 420.0))
                .font("DM Sans", 58)
                .font_weight(500)
                .mode(CaptionMode::Highlight)
                .active_fill("#77e6cf")
                .upcoming_fill("#64748b")
                .spoken_fill("#f4f7fb")
                .outline("#0c1423", 2.0),
        }
    }
}

impl Video for CaptionsPortrait {
    const FPS: usize = 60;
    const WIDTH: usize = 1080;
    const HEIGHT: usize = 1920;

    fn duration(&self) -> Duration<'_> {
        Duration::Seconds(8.0)
    }

    fn audio(&self) -> AudioMap<'_> {
        AudioMap::none()
    }

    fn render_frame<'a>(&'a self, mut frame: Frame, ctx: &FFramesContext<'a, '_>) -> Svgr<'a> {
        let captions = self.captions.render(&mut frame, ctx);
        svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1920" viewBox="0 0 1080 1920">
                <rect width="1080" height="1920" fill="#0c1423" />
                <g font-family="DM Sans" font-weight="500" fill="#f4f7fb">
                    <text x="90" y="150" font-size="54">"Captions, portrait"</text>
                    <text x="90" y="210" font-size="30" fill="#91a3b9">"1080x1920 @ 60fps — Highlight"</text>
                </g>
                {captions}
            </svg>
        )
    }
}

fn main() -> ExitCode {
    let media_dir = std::env::var("FFRAMES_MEDIA_DIR")
        .unwrap_or_else(|_| "media".to_string());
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
    let video = CaptionsPortrait::new();
    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            ..Default::default()
        },
    )
    .run()
}

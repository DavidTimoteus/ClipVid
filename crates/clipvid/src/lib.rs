//! ClipVid template — satu klip = satu `clip.json` + builder generik.
//!
//! `ClipVideo::from_spec` membangun video fframes dari spec yang sudah
//! divalidasi. Semua angka datang dari spec; tidak ada konstanta klip
//! hardcode di sini (kecuali perilaku animasi tetap yang didokumentasikan
//! di `components.rs`).

pub mod components;
pub mod preflight;
pub mod voice_window;
// Spec tinggal di crate `clipvid-spec` (tanpa dependensi fframes — kunci
// CI gratis); di-re-export di sini supaya `crate::spec::…` di components.rs
// tetap jalan tanpa ubah kode render.
pub use clipvid_spec as spec;

use std::path::Path;

use components::{
    OutroScene, SegmentScene, badge_svg, build_captions, cash_pop_svg, gold_flash_opacity,
    grade_matrix, hit_vfx_svg, render_captions_v5, sticker_svg,
};
use fframes::captions::Captions;
use fframes::cli::clap;
use fframes::pix_fmt::YuvMatrix;
use fframes::{
    AudioMap, AudioMixOptions, AudioTimestamp::*, AudioTrack, Ducking, Duration, EncoderOptions,
    FFramesContext, Frame, MediaProcessingOptions, RenderOptions, Scene, Scenes, Svgr, Video, cli,
    svgr,
};
use spec::{ClipSpec, Cue};

/// Satu klip ClipVid, dibangun dari spec. Meminjam spec + cue (dimiliki
/// pemanggil — biasanya `main`), supaya nama file media tidak perlu
/// di-`'static`-kan.
pub struct ClipVideo<'a> {
    spec: &'a ClipSpec,
    segments: Vec<SegmentScene<'a>>,
    outro: OutroScene<'a>,
    captions: Captions,
    grades: Vec<String>,
}

impl<'a> ClipVideo<'a> {
    /// Bangun video dari spec yang SUDAH divalidasi (`spec.validate()`).
    /// Mengembalikan error (nama field) bila ada yang tidak konsisten —
    /// jangan panggil dengan spec yang belum divalidasi.
    pub fn from_spec(spec: &'a ClipSpec, cues: &'a [Cue]) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        if spec.segments.is_empty() {
            errors.push("segments: kosong".into());
        }
        if cues.is_empty() {
            errors.push("captions.file: tidak ada cue".into());
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        let vod_file = spec.vod.as_str();
        let mut segments = Vec::with_capacity(spec.segments.len());
        let mut grades = Vec::with_capacity(spec.segments.len());
        for (i, seg) in spec.segments.iter().enumerate() {
            grades.push(grade_matrix(seg.grade.sat, seg.grade.con, seg.grade.bri));
            segments.push(SegmentScene::new(
                seg,
                vod_file,
                cues,
                spec.scene_global_start(i),
                format!("url(#grade-{i})"),
                spec.gameplay.display,
                spec.facecam.display,
                spec.gameplay.clip_rect,
            ));
        }
        Ok(Self {
            spec,
            segments,
            outro: OutroScene::new(
                spec.outro.file.as_str(),
                spec.outro.range,
                spec.outro.frames,
            ),
            captions: build_captions(&spec.captions),
            grades,
        })
    }

    /// Aktifkan audio window decode (§8.3) untuk semua segmen:
    /// voice track dibaca dari `file` (basename di media dir),
    /// offset di-rebase terhadap `base_vod` (detik VOD pada sampel 0
    /// file). Dipanggil `run_cli` setelah WAV jendela dipotong.
    pub fn set_voice_source(&mut self, file: &'a str, base_vod: f64) {
        for seg in self.segments.iter_mut() {
            seg.set_voice_source(file, base_vod);
        }
    }

    /// Aktifkan audio window decode (§8.3) untuk outro.
    pub fn set_outro_audio_source(&mut self, file: &'a str) {
        self.outro.set_audio_source(file);
    }

    /// Opasitas gold flash di frame global g (0 bila tidak ada flash di spec).
    fn gold_flash_opacity(&self, g: usize) -> f64 {
        match &self.spec.vfx.gold_flash {
            Some(flash) => gold_flash_opacity(flash, g),
            None => 0.0,
        }
    }
}

impl Video for ClipVideo<'_> {
    const FPS: usize = 60;
    const WIDTH: usize = 1080;
    const HEIGHT: usize = 1920;

    fn duration(&self) -> Duration<'_> {
        Duration::Auto // sum(segmen) + outro
    }

    fn define_scenes(&self) -> Scenes<'_> {
        let mut scenes: Vec<&dyn Scene> = Vec::with_capacity(self.segments.len() + 1);
        for seg in self.segments.iter() {
            scenes.push(seg);
        }
        scenes.push(&self.outro);
        Scenes::from(scenes)
    }

    fn audio(&self) -> AudioMap<'_> {
        // BGM + SFX hidup di timeline video (detik global). Level relatif
        // mengikuti post-mix v5 (vol -> dB); loudness master di-trim lewat
        // RenderOptions.audio_mix.master_gain_db (bukan normalize_lufs
        // per-track — merusak balance mix, PRD FR-05).
        let fps = self.spec.fps as f64;
        let mut tracks: Vec<AudioTrack> = Vec::new();
        for b in self.spec.bgm.iter() {
            let mut t = AudioTrack::new(
                b.file.as_str(),
                Second(b.start as f32)..Second(b.end as f32),
            )
            .fade_in(b.fade_in as f32)
            .fade_out(b.fade_out as f32);
            t = match &b.duck {
                spec::DuckSpec::None => t,
                spec::DuckSpec::UnderVoice => t.duck_under_voice(),
                spec::DuckSpec::Depth { db } => t.duck(Ducking {
                    depth_db: *db,
                    ..Default::default()
                }),
            };
            tracks.push(t);
        }
        for s in self.spec.sfx.iter() {
            tracks.push(
                AudioTrack::new(s.file.as_str(), Second(s.frame as f32 / fps as f32)..Eof)
                    .gain_db(s.gain_db),
            );
        }
        // Hit (§9.5): SFX hit onset-nya TEPAT di frame impact — frame yang
        // sama dengan puncak VFX-nya. Validator menolak hit yang (frame,
        // file)-nya duplikat sfx[] — jadi track di sini tidak pernah
        // berbunyi 2× dengan track di atas.
        for h in self.spec.hits.iter() {
            tracks.push(
                AudioTrack::new(
                    h.sfx.file.as_str(),
                    Second(h.frame as f32 / fps as f32)..Eof,
                )
                .gain_db(h.sfx.gain_db),
            );
        }
        AudioMap::from(tracks)
    }

    fn render_frame<'b>(&'b self, mut frame: Frame, ctx: &FFramesContext<'b, '_>) -> Svgr<'b> {
        let g = frame.global_index;
        let spec = self.spec;
        let scenes = ctx.render_scenes(&frame);
        // Caption gaya v5 (italic + hero + gradasi emas + gloss) — lihat
        // `components::render_captions_v5`. Komponen `Captions` tetap
        // dipakai untuk state kata (words_at); gambar preset-nya tidak.
        let captions = render_captions_v5(&self.captions, &spec.captions, &mut frame, ctx);
        let wm = ctx.get_image(spec.watermark.file.as_str());
        let banner = ctx.get_image(spec.banner.file.as_str());
        let grain = ctx.get_image(spec.grain.file.as_str());
        // Watermark + banner hanya di segmen (bukan outro): v5 f770 masih
        // menampilkan pill, v5 f900 (outro) bersih.
        let show_wm = (spec.watermark.frames[0]..spec.watermark.frames[1]).contains(&g);
        let show_banner = (spec.banner.frames[0]..spec.banner.frames[1]).contains(&g);
        let show_torn = g < spec.torn_cut.until_frame;
        let flash_op = self.gold_flash_opacity(g);
        let gr = spec.gameplay.clip_rect;
        let fr = spec.facecam.clip_rect;
        let vg = &spec.vignette;
        // Grade filters: satu per segmen, id grade-{i}.
        // color-interpolation-filters="sRGB" WAJIB (default linearRGB
        // menghancurkan darks — Fase 1 §6.4).
        let grade_filters: Vec<Svgr> = self
            .grades
            .iter()
            .enumerate()
            .map(|(i, matrix)| {
                svgr!(
                    <filter id={format!("grade-{i}")} x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB">
                        <feColorMatrix type="matrix" values={matrix.as_str()} />
                    </filter>
                )
            })
            .collect();
        let stickers: Vec<Svgr> = spec
            .vfx
            .stickers
            .iter()
            .map(|s| sticker_svg(&spec.vfx.sticker_style, s, g))
            .collect();
        let badge = match &spec.vfx.badge {
            Some(b) => badge_svg(b, g),
            None => Svgr::empty(),
        };
        let cash_pop = match &spec.vfx.cash_pop {
            Some(c) => cash_pop_svg(c, g),
            None => Svgr::empty(),
        };
        // HitVfx (§9.5): satu SVG per hit yang aktif di frame ini.
        let hits: Vec<Svgr> = spec.hits.iter().map(|h| hit_vfx_svg(h, g)).collect();
        svgr!(
            <svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1920" viewBox="0 0 1080 1920">
                <defs>
                    <clipPath id="gameplay-crop">
                        <rect x={gr[0]} y={gr[1]} width={gr[2]} height={gr[3]} />
                    </clipPath>
                    <clipPath id="facecam-crop">
                        <rect x={fr[0]} y={fr[1]} width={fr[2]} height={fr[3]} />
                    </clipPath>
                    // Vignette: % radial-gradient ellipse = LEBAR/TINGGI
                    // PENUH (bukan setengah) — Fase 1 §6.4.
                    <radialGradient id="vig" cx={vg.cx} cy={vg.cy} r={vg.r}>
                        <stop offset="0" stop-color="#000000" stop-opacity="0" />
                        <stop offset={vg.transparent_until} stop-color="#000000" stop-opacity="0" />
                        <stop offset="1" stop-color="#000000" stop-opacity={vg.max_opacity} />
                    </radialGradient>
                    <radialGradient id="gold-grad" cx="0.5" cy="0.42" r="0.75">
                        <stop offset="0" stop-color="#FFD700" stop-opacity="0.85" />
                        <stop offset="0.45" stop-color="#FFAA00" stop-opacity="0.35" />
                        <stop offset="0.75" stop-color="#FFAA00" stop-opacity="0" />
                    </radialGradient>
                    // Hit flash (§9.5): glow putih-emas di sekitar anchor —
                    // objectBoundingBox (default) memetakan gradasi ke
                    // bounding box lingkaran flash (r=220).
                    <radialGradient id="hit-flash-grad" cx="0.5" cy="0.5" r="0.5">
                        <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.9" />
                        <stop offset="0.5" stop-color="#FFD700" stop-opacity="0.45" />
                        <stop offset="1" stop-color="#FFD700" stop-opacity="0" />
                    </radialGradient>
                    // Caption gaya v5 (lihat components::render_captions_v5):
                    // gradasi emas kata aktif / hero / putih settled + gloss
                    // putih + blur bloom. objectBoundingBox (default):
                    // gradasi vertikal sepanjang glyph.
                    <linearGradient id="cap-grad-active" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0" stop-color="#FFF8BE" />
                        <stop offset="0.5" stop-color="#FFE100" />
                        <stop offset="1" stop-color="#FF8E00" />
                    </linearGradient>
                    <linearGradient id="cap-grad-hero" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0" stop-color="#FFFFFF" />
                        <stop offset="0.5" stop-color="#FFE500" />
                        <stop offset="1" stop-color="#FF6200" />
                    </linearGradient>
                    <linearGradient id="cap-grad-settled" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0" stop-color="#FFFFFF" />
                        <stop offset="0.5" stop-color="#F2F6FC" />
                        <stop offset="1" stop-color="#DAE2F0" />
                    </linearGradient>
                    <linearGradient id="cap-gloss" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0" stop-color="#FFFFFF" stop-opacity="0.24" />
                        <stop offset="0.28" stop-color="#FFFFFF" stop-opacity="0" />
                    </linearGradient>
                    <filter id="cap-blur6" x="-5%" y="-30%" width="110%" height="160%">
                        <feGaussianBlur stdDeviation="6" />
                    </filter>
                    <filter id="cap-blur9" x="-5%" y="-30%" width="110%" height="160%">
                        <feGaussianBlur stdDeviation="9" />
                    </filter>
                    <filter id="cap-blur18" x="-5%" y="-30%" width="110%" height="160%">
                        <feGaussianBlur stdDeviation="18" />
                    </filter>
                    {grade_filters}
                    <pattern id="grain-pat" width="256" height="256" patternUnits="userSpaceOnUse">
                        {grain.map(|img| svgr!(
                            <image href={img.href()} x="0" y="0" width="256" height="256" />
                        ))}
                    </pattern>
                </defs>
                {scenes}
                // Torn-cut putih di bawah facecam (PRD FR-03). Segmen saja.
                {if show_torn { svgr!(
                <polygon fill="#ffffff" points={spec.torn_cut.points.as_str()} />
                ) } else { Svgr::empty() }}
                // Gold flash (di bawah subtitle, di atas video).
                <rect x="0" y="0" width="1080" height="1920" fill="url(#gold-grad)" opacity={flash_op} />
                // HitVfx (§9.5): di atas video + gold flash, di bawah grain/
                // watermark/subtitle — VFX tidak pernah menutupi UI.
                {hits}
                // Film grain statis.
                <rect x="0" y="0" width="1080" height="1920" fill="url(#grain-pat)" opacity={spec.grain.opacity} />
                // Watermark + banner, hanya di segmen.
                {if show_wm { wm.map(|img| svgr!(
                    <image href={img.href()} x="0" y="0" width="1080" height="1920" />
                )) } else { None }}
                {captions}
                {if show_banner { banner.map(|img| svgr!(
                    <image href={img.href()} x="0" y={spec.banner.y} width="1080" height={spec.banner.height} />
                )) } else { None }}
                {badge}
                {stickers}
                {cash_pop}
            </svg>
        )
    }
}

/// CLI entry (dipakai bin `clip`): parse argumen `--spec` / `--media-dir`,
/// load + validasi spec, lalu jalankan fframes CLI atas video dari spec.
/// Folder + media sengaja jadi local di fungsi ini (seperti `main` Fase 1):
/// `DynamicMediaProvider` meminjam folder, jadi keduanya harus hidup
/// berdampingan selama render.
pub fn run_cli() -> std::process::ExitCode {
    use std::process::ExitCode;

    #[derive(Debug, clap::Args)]
    struct Args {
        /// Path ke clip.json (wajib).
        #[arg(long)]
        spec: String,
        /// Media dir (default: <dir-spec>/media bila ada, kalau tidak "media").
        #[arg(long)]
        media_dir: Option<String>,
    }

    let args = cli::parse::<Args>();
    let spec_path = Path::new(&args.app.spec);
    let media_dir = match &args.app.media_dir {
        Some(d) => Path::new(d).to_path_buf(),
        None => spec::default_media_dir(spec_path),
    };
    let spec = match ClipSpec::load(spec_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let validation = spec.validate(&media_dir);
    for w in &validation.warnings {
        eprintln!("warning: {w}");
    }
    if !validation.is_ok() {
        for e in validation.errors {
            eprintln!("error: {e}");
        }
        return ExitCode::FAILURE;
    }
    // Audio window decode (§8.3, Minggu 5-A): potong jendela audio
    // VOD + outro ke WAV sementara SEBELUM media dibaca, supaya
    // fframes tidak men-decode SELURUH audio VOD. Gagal potong →
    // fallback jalur lama (warning) — render tidak boleh mati hanya
    // karena optimasi ini gagal. Env CLIPVID_NO_VOICE_WINDOW=1
    // mematikan window mode sepenuhnya (escape hatch / pengujian A-B).
    let window_disabled = std::env::var("CLIPVID_NO_VOICE_WINDOW")
        .map(|v| v == "1")
        .unwrap_or(false);
    let union = voice_window::voice_window_union(&spec);
    let mut window: Option<(String, f64, String)> = None;
    let mut window_span_secs = 0.0;
    if !window_disabled && let Some((us, ue)) = union {
        match voice_window::prepare_window_audio(&spec, &media_dir) {
            Ok((vf, base, of)) => {
                window_span_secs = ue - base;
                eprintln!(
                    "info: audio window mode aktif — voice VOD [{us:.2}, {ue:.2}] dtk → {vf} (base {base:.3}), outro → {of}"
                );
                window = Some((vf, base, of));
            }
            Err(e) => {
                eprintln!(
                    "warning: audio window mode gagal ({e}) — fallback ke decode audio VOD penuh (jalur lama)"
                );
            }
        }
    }
    // Guard: hapus WAV jendela saat run_cli selesai — di SEMUA jalur
    // keluar (termasuk early return error + panic unwind).
    struct WindowCleanup<'a> {
        dir: &'a Path,
        active: bool,
    }
    impl Drop for WindowCleanup<'_> {
        fn drop(&mut self) {
            if self.active {
                voice_window::cleanup_window_audio(self.dir);
            }
        }
    }
    let _window_cleanup = WindowCleanup {
        dir: &media_dir,
        active: window.is_some(),
    };
    // Tentukan concurrency & cache SVG sebelum preflight supaya estimasi RAM
    // mencerminkan jumlah worker yang benar-benar akan di-spawn.
    // Default concurrency dibatasi <= 2 (hemat ~240 MB dibanding 4 worker pada
    // VM shared-core); override lewat CLIPVID_THREADS atau FFRAMES_NUM_THREADS.
    let concurrency = std::env::var("CLIPVID_THREADS")
        .ok()
        .or_else(|| std::env::var("FFRAMES_NUM_THREADS").ok())
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 1)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get().clamp(1, 2))
                .unwrap_or(2)
        });
    let svg_cache_capacity = std::env::var("CLIPVID_SVG_CACHE")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(16);

    // P-7 preflight RAM terkalibrasi (§9.6 + kalibrasi 8 Des): hanya untuk
    // render (default maupun eksplisit) — perintah lain (frame/strip/inspect/
    // timeline/audio) tidak merender seluruh rentang. Ditolak SEBELUM decode.
    let (is_render, range_arg) = match &args.command {
        None => (true, None),
        Some(cli::Command::Render(r)) => (true, r.range.as_deref()),
        Some(_) => (false, None),
    };
    if is_render {
        let vod_path = media_dir.join(&spec.vod);
        let render_frames =
            preflight::estimate_range_frames(range_arg, spec.total_frames, spec.fps);
        let window_span = window.as_ref().map(|_| window_span_secs);
        if let Err(e) = preflight::check_ram_preflight_render(
            &vod_path,
            render_frames,
            concurrency,
            window_span,
        ) {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    }
    let cues = match spec::load_captions_file(&media_dir.join(&spec.captions.file)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let folder = match fframes::MediaDirectory::read_folder(
        media_dir.to_str().unwrap_or("media"),
    ) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: read media folder {}: {e}", media_dir.display());
            return ExitCode::FAILURE;
        }
    };
    // Window mode aktif → audio video TIDAK di-decode (voice +
    // outro sudah dipotong ke WAV); jalur lama → default fframes
    // (decode_video_audio: true).
    let media = match match &window {
        Some(_) => folder.process_media_source_with_options(MediaProcessingOptions {
            decode_video_audio: false,
        }),
        None => folder.process_media_source(),
    } {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: process media: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut video = match ClipVideo::from_spec(&spec, &cues) {
        Ok(v) => v,
        Err(errs) => {
            for e in errs {
                eprintln!("error: {e}");
            }
            return ExitCode::FAILURE;
        }
    };
    // Arahkan voice + outro ke WAV jendela (bila window mode aktif).
    // String nama file hidup di scope run_cli — video meminjamnya.
    if let Some((voice_file, base, outro_file)) = &window {
        video.set_voice_source(voice_file, *base);
        video.set_outro_audio_source(outro_file);
    }
    cli::new(
        &video,
        RenderOptions {
            media: Some(&media),
            // Master trim dari spec (dikalibrasi `audio analyze` + ebur128 —
            // bukan normalize_lufs per-track, PRD FR-05).
            audio_mix: AudioMixOptions {
                master_gain_db: spec.master_gain_db,
                ..Default::default()
            },
            // Fase 5e L1+L2 (GO Boss 5 Des 11:22 WIB): matriks warna encode
            // Bt709 (cocok VOD; default Bt601 men-tag smpte170m) + audio
            // 48 kHz (default 44100).
            video_encoder_options: EncoderOptions {
                color_matrix: YuvMatrix::Bt709,
                ..Default::default()
            },
            audio_encoder_options: EncoderOptions {
                sample_rate: 48000,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .backend(fframes::cpu::CpuRenderingBackend {
        cache_capacity: svg_cache_capacity,
        concurrency,
        text_cache_capacity: 10,
    })
    .args(args)
    .run()
}

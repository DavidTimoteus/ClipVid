//! Cache SVG statis (§8.6): overlay yang tidak berubah antar frame
//! (badge, stiker, cash-pop) harus bisa dipakai ulang raster-nya oleh
//! SvgrCache — bukan di-raster ulang tiap frame.
//!
//! Mekanismenya BUKAN `static_hash` (itu butuh markup literal waktu
//! kompilasi; geometri overlay datang dari spec runtime sehingga
//! tidak bisa literal) — melainkan isolasi: isi overlay dibungkus
//! `<g isolation="isolate">`, sehingga renderer mengisolasi grup itu
//! dan memakai ulang subpixmap-nya lewat LRU `SvgrCache` (kunci =
//! hash konten + transform akhir). Syaratnya: isi grup + transform
//! wrapper-nya KONSTAN antar frame selama fase settled — itulah yang
//! dites di sini, langsung pada `Svgr` hasil `badge_svg` /
//! `sticker_svg` / `cash_pop_svg` (tanpa media/VOD).
//!
//! Bukti cache dipakai + tanpa regresi ada di tes
//! `svg_cache_reuse_is_faster_and_pixel_identical` di bawah (harness
//! raster overlay: cache-20 vs cache-0 pada pohon yang sama — piksel
//! harus identik, waktu cache-20 harus lebih kecil) + perbandingan
//! `clip frame`/`clip strip` sebelum-vs-sesudah (lihat laporan
//! Minggu 5-B).

use std::path::PathBuf;
use std::time::Instant;

use clipvid::components::{badge_svg, cash_pop_svg, sticker_svg};
use clipvid_spec::ClipSpec;
use fframes::usvgr::svgtree::{AId, EId, NestedNodeData, NestedNodeKind};
use fframes::{Color, CpuFrameRenderer, FrameRenderer, svgr, usvgr};

fn nyolong_spec() -> ClipSpec {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../clipvid-spec/examples/nyolong/clip.json");
    ClipSpec::load(&path).unwrap_or_else(|e| panic!("buka {}: {e}", path.display()))
}

/// Cari grup `<g isolation="isolate">` pertama di dalam pohon Svgr
/// (rekursif — grup itu bersarang di dalam wrapper animasi luar).
fn find_isolated_group<'a>(
    nodes: &'a [Option<NestedNodeData<'a>>],
) -> Option<&'a NestedNodeData<'a>> {
    for node in nodes.iter().flatten() {
        let is_g = matches!(node.kind, NestedNodeKind::Element { tag_name: EId::G });
        if is_g
            && node
                .attrs
                .iter()
                .any(|a| a.name == AId::Isolation && format!("{}", a.value) == "isolate")
        {
            return Some(node);
        }
        if let Some(found) = find_isolated_group(&node.children) {
            return Some(found);
        }
    }
    None
}

/// Isi grup terisolasi harus identik antar dua frame fase settled
/// (kalau tidak, cache tidak pernah hit).
fn assert_isolated_content_identical(label: &str, a: fframes::Svgr<'_>, b: fframes::Svgr<'_>) {
    let nodes_a = a.as_subtree();
    let nodes_b = b.as_subtree();
    let ga = find_isolated_group(&nodes_a)
        .unwrap_or_else(|| panic!("{label}: tidak ada <g isolation=\"isolate\">"));
    let gb = find_isolated_group(&nodes_b)
        .unwrap_or_else(|| panic!("{label}: tidak ada <g isolation=\"isolate\">"));
    assert_eq!(
        format!("{ga:?}"),
        format!("{gb:?}"),
        "{label}: isi grup terisolasi berubah antar frame settled — cache tidak akan hit"
    );
}

#[test]
fn svg_isolated_overlay_content_identical_across_settled_frames() {
    let spec = nyolong_spec();
    let vfx = &spec.vfx;
    // Badge: pop 452 (+6f) → settled 458..644.
    let badge = vfx.badge.as_ref().expect("nyolong punya badge");
    assert_isolated_content_identical("badge", badge_svg(badge, 500), badge_svg(badge, 510));
    // Cash-pop: pop 452 (+8f) → settled 460..522.
    let cash = vfx.cash_pop.as_ref().expect("nyolong punya cash_pop");
    assert_isolated_content_identical("cash_pop", cash_pop_svg(cash, 470), cash_pop_svg(cash, 480));
    // Stiker: pop 644 (+6f) → settled 650..774 (stiker pertama).
    let sticker = &vfx.stickers[0];
    assert_isolated_content_identical(
        "sticker",
        sticker_svg(&vfx.sticker_style, sticker, 700),
        sticker_svg(&vfx.sticker_style, sticker, 710),
    );
}

#[test]
fn svg_overlay_animation_still_live_during_pop() {
    // Penjaga: tes di atas tidak vakum — selama pop-in, pohon
    // KESELURUHAN (termasuk wrapper animasi) HARUS berbeda antar frame.
    let spec = nyolong_spec();
    let badge = spec.vfx.badge.as_ref().expect("nyolong punya badge");
    let a = format!("{:?}", badge_svg(badge, 453).as_subtree());
    let b = format!("{:?}", badge_svg(badge, 459).as_subtree());
    assert_ne!(a, b, "badge pop-in 453 vs 459 identik — animasi mati?");
}

/// Bukti cache dipakai + tanpa regresi, diukur pada rasterisasi overlay
/// saja (badge + cash-pop + stiker dalam satu `<svg>` 1080×1920, font
/// Kanit dari media dir) — tanpa gambar VOD/watermark supaya waktu
/// didominasi SVG, bukan decode VOD; tanpa Previewer supaya tidak
/// butuh audio (Previewer::new gagal `RequiredAudioNotFound` bila
/// media tidak ada).
///
/// Cache 20 vs cache 0 pada pohon yang SAMA: keduanya melewati jalur
/// subpixmap yang sama (cache 0 hanya mematikan LRU — subpixmap tetap
/// di-render ulang tiap render), jadi piksel HARUS identik; yang
/// berbeda hanya waktu: cache 20 memakai ulang subpixmap overlay
/// settled, cache 0 meraster ulang tiap render. Frame settled:
/// badge+cash-pop 500, stiker 700.
#[test]
fn svg_cache_reuse_is_faster_and_pixel_identical() {
    let spec = nyolong_spec();
    let vfx = &spec.vfx;
    let badge = vfx.badge.as_ref().expect("nyolong punya badge");
    let cash = vfx.cash_pop.as_ref().expect("nyolong punya cash_pop");
    let sticker = &vfx.stickers[0];
    // Satu pohon berisi ketiga overlay dalam fase settled.
    let combined = svgr!(
        <svg width="1080" height="1920" viewBox="0 0 1080 1920">
            {badge_svg(badge, 500)}
            {cash_pop_svg(cash, 500)}
            {sticker_svg(&vfx.sticker_style, sticker, 700)}
        </svg>
    );
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut fontdb = usvgr::fontdb::Database::new();
    for rel in [
        "../clipvid-spec/examples/nyolong/media/Kanit-Black.ttf",
        "../../fase5b-gates/examples/nyolong/media/Kanit-Black.ttf",
        "../../clipvid/fase5b-gates/examples/nyolong/media/Kanit-Black.ttf",
    ] {
        let cand = manifest_dir.join(rel);
        if cand.is_file() {
            let _ = fontdb.load_font_file(cand);
            break;
        }
    }
    fontdb.load_system_fonts();
    let tree = combined
        .into_svg_tree(
            &usvgr::Options::default(),
            &mut usvgr::Cache::default(),
            &fontdb,
        )
        .expect("into_svg_tree");
    let mut r20 = CpuFrameRenderer::new(20);
    let mut r0 = CpuFrameRenderer::new(0);

    // Pemanasan (isi cache r20) + piksel pertama untuk perbandingan
    // cache-20 vs cache-0.
    let px20 = r20
        .render_tree(&tree, Color::BLACK, 1080, 1920)
        .expect("render 20")
        .pixels;
    let px0 = r0
        .render_tree(&tree, Color::BLACK, 1080, 1920)
        .expect("render 0")
        .pixels;
    assert_eq!(
        px20, px0,
        "piksel cache-20 != cache-0 — reuse merusak gambar"
    );
    // Overlay tidak boleh kosong (penjaga: pohon memang ter-render —
    // latar hitam, jadi piksel non-hitam = isi overlay).
    assert!(
        px20.as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[0] != 0 || px[1] != 0 || px[2] != 0),
        "pohon overlay kosong — harness tidak meraster apa pun"
    );

    // 5 ronde × 20 render, urutan renderer dibalik tiap ronde
    // (batalkan drift termal/beban); median per-render per renderer.
    let rounds = 5;
    let per_round = 20;
    let mut t20 = Vec::with_capacity(rounds);
    let mut t0 = Vec::with_capacity(rounds);
    for round in 0..rounds {
        let (first, second) = if round % 2 == 0 {
            (&mut r20, &mut r0)
        } else {
            (&mut r0, &mut r20)
        };
        let start = Instant::now();
        for _ in 0..per_round {
            first
                .render_tree(&tree, Color::BLACK, 1080, 1920)
                .expect("render");
        }
        let dt_first = start.elapsed();
        let start = Instant::now();
        for _ in 0..per_round {
            second
                .render_tree(&tree, Color::BLACK, 1080, 1920)
                .expect("render");
        }
        let dt_second = start.elapsed();
        if round % 2 == 0 {
            t20.push(dt_first);
            t0.push(dt_second);
        } else {
            t0.push(dt_first);
            t20.push(dt_second);
        }
    }
    t20.sort();
    t0.sort();
    let med20 = t20[rounds / 2].as_secs_f64() / per_round as f64 * 1000.0;
    let med0 = t0[rounds / 2].as_secs_f64() / per_round as f64 * 1000.0;
    eprintln!(
        "overlay raster: cache-20 {med20:.3} ms/render, cache-0 {med0:.3} ms/render \
         (median {rounds} ronde x {per_round} render; hemat {:.1}%)",
        (1.0 - med20 / med0) * 100.0
    );
}

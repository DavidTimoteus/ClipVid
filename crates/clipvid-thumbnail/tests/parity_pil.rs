//! Parity PIL vs Rust — per-pixel exact (0 px diff) untuk semua operasi
//! `pil.rs` + `pil_draw.rs` yang dipakai pipeline Kartu v4.
//!
//! Fixture dibuat `scripts/gen_parity_fixtures.py` (Pillow 10.2.0).
//! Bila satu piksel pun berbeda, tes gagal dan mencetak jumlah piksel
//! berbeda + max |diff| + koordinat pertama yang berbeda.

use clipvid_thumbnail::pil::*;
use clipvid_thumbnail::pil_draw::*;
use image::{DynamicImage, GrayImage, RgbImage, RgbaImage};

const DIR: &str = "tests/data/parity";

fn load_rgba(name: &str) -> RgbaImage {
    image::open(format!("{DIR}/{name}"))
        .unwrap()
        .to_rgba8()
}

fn load_rgb(name: &str) -> RgbImage {
    image::open(format!("{DIR}/{name}")).unwrap().to_rgb8()
}

fn load_gray(name: &str) -> GrayImage {
    image::open(format!("{DIR}/{name}")).unwrap().to_luma8()
}

fn assert_same_rgba(got: &RgbaImage, expected: &RgbaImage, label: &str) {
    assert_eq!(got.dimensions(), expected.dimensions(), "{label}: dimensi");
    let mut diff = 0u64;
    let mut maxd = 0u8;
    let mut first = None;
    for (i, (g, e)) in got.pixels().zip(expected.pixels()).enumerate() {
        for c in 0..4 {
            let d = (g.0[c] as i32 - e.0[c] as i32).unsigned_abs() as u8;
            if d > 0 {
                diff += 1;
                if d > maxd {
                    maxd = d;
                }
                if first.is_none() {
                    let w = got.width() as usize;
                    first = Some((i % w, i / w, c, g.0[c], e.0[c]));
                }
            }
        }
    }
    assert_eq!(
        diff, 0,
        "{label}: {diff} channel berbeda, max|diff|={maxd}, pertama={first:?}"
    );
}

fn assert_same_gray(got: &GrayImage, expected: &GrayImage, label: &str) {
    assert_eq!(got.dimensions(), expected.dimensions(), "{label}: dimensi");
    let mut diff = 0u64;
    let mut maxd = 0u8;
    let mut first = None;
    for (i, (g, e)) in got.pixels().zip(expected.pixels()).enumerate() {
        let d = (g.0[0] as i32 - e.0[0] as i32).unsigned_abs() as u8;
        if d > 0 {
            diff += 1;
            if d > maxd {
                maxd = d;
            }
            if first.is_none() {
                let w = got.width() as usize;
                first = Some((i % w, i / w, g.0[0], e.0[0]));
            }
        }
    }
    assert_eq!(
        diff, 0,
        "{label}: {diff} piksel berbeda, max|diff|={maxd}, pertama={first:?}"
    );
}

fn assert_same_rgb(got: &RgbImage, expected: &RgbImage, label: &str) {
    assert_eq!(got.dimensions(), expected.dimensions(), "{label}: dimensi");
    let mut diff = 0u64;
    let mut maxd = 0u8;
    let mut first = None;
    for (i, (g, e)) in got.pixels().zip(expected.pixels()).enumerate() {
        for c in 0..3 {
            let d = (g.0[c] as i32 - e.0[c] as i32).unsigned_abs() as u8;
            if d > 0 {
                diff += 1;
                if d > maxd {
                    maxd = d;
                }
                if first.is_none() {
                    let w = got.width() as usize;
                    first = Some((i % w, i / w, c, g.0[c], e.0[c]));
                }
            }
        }
    }
    assert_eq!(
        diff, 0,
        "{label}: {diff} channel berbeda, max|diff|={maxd}, pertama={first:?}"
    );
}

#[test]
fn gaussian_blur_radii() {
    let src = load_rgba("in_rgba.png");
    for (r, name) in [
        (1.0f32, "blur1.png"),
        (2.0, "blur2.png"),
        (2.5, "blur2_5.png"),
        (14.0, "blur14.png"),
        (18.0, "blur18.png"),
    ] {
        let got = gaussian_blur_rgba(&src, r);
        assert_same_rgba(&got, &load_rgba(name), &format!("gaussian_blur r={r}"));
    }
    let g = load_gray("in_gray.png");
    let got = gaussian_blur_gray(&g, 1.0);
    assert_same_gray(&got, &load_gray("blur_gray1.png"), "gaussian_blur gray r=1");
}

#[test]
fn max_filter_37() {
    let g = load_gray("in_gray.png");
    let got = max_filter_gray(&g, 37);
    assert_same_gray(&got, &load_gray("max37.png"), "max_filter 37");
}

#[test]
fn unsharp_mask() {
    let src = load_rgb("in_rgb.png");
    let got = unsharp_mask_rgb(&src, 2.0, 20, 2);
    assert_same_rgb(&got, &load_rgb("unsharp.png"), "unsharp_mask(2,20,2)");
}

#[test]
fn brightness_contrast() {
    let rgb = load_rgb("in_rgb.png");
    assert_same_rgb(
        &brightness_rgb(&rgb, 0.92),
        &load_rgb("bright092.png"),
        "brightness rgb 0.92",
    );
    let g = load_gray("in_gray.png");
    assert_same_gray(
        &brightness_gray(&g, 1.03),
        &load_gray("bright103.png"),
        "brightness gray 1.03",
    );
    assert_same_gray(
        &contrast_gray(&g, 0.95),
        &load_gray("contrast095.png"),
        "contrast gray 0.95",
    );
    assert_same_rgb(
        &contrast_rgb(&rgb, 1.2),
        &load_rgb("contrast12.png"),
        "contrast rgb 1.2",
    );
}

#[test]
fn composite_convert_cover_crop() {
    let mut dst = load_rgba("in_rgba.png");
    let src = load_rgba("in_rgba2.png");
    alpha_composite(&mut dst, &src);
    assert_same_rgba(&dst, &load_rgba("composite.png"), "alpha_composite");
    let rgb = load_rgb("in_rgb.png");
    assert_same_gray(&grayscale(&rgb), &load_gray("gray.png"), "convert L");
    let got = cover_crop_rgb(&rgb, 80, 60, 0.7, 0.0);
    assert_same_rgb(&got, &load_rgb("cover_crop.png"), "cover_crop(80,60,0.7)");
}

#[test]
fn draw_rgba_shapes() {
    let mut c = RgbaImage::new(200, 200);
    line_rgba(&mut c, 0, 10, 199, 10, [255, 255, 255, 90], 2);
    line_rgba(&mut c, 10, 0, 10, 199, [255, 255, 255, 90], 2);
    line_rgba(&mut c, 20, 180, 180, 20, [255, 255, 255, 255], 5);
    rectangle_fill_rgba(&mut c, 30, 40, 90, 120, [200, 30, 40, 255]);
    rounded_rectangle_fill_rgba(&mut c, 100, 20, 190, 110, 28, [10, 200, 60, 255]);
    ellipse_fill_rgba(&mut c, 120, 120, 180, 180, [0, 0, 255, 255]);
    ellipse_outline_rgba(&mut c, 10, 130, 70, 190, [255, 255, 0, 255], 3);
    arc_rgba(&mut c, 100, 120, 190, 190, 200.0, 340.0, [255, 255, 255, 255], 5);
    arc_rgba(&mut c, 100, 120, 190, 190, 20.0, 160.0, [255, 255, 255, 255], 5);
    assert_same_rgba(&c, &load_rgba("draw_rgba.png"), "draw RGBA");
}

#[test]
fn draw_gray_shapes() {
    let mut g = GrayImage::new(200, 200);
    rounded_rectangle_fill_gray(&mut g, 5, 5, 54, 54, 10, 255);
    ellipse_fill_gray(&mut g, 100, 100, 159, 159, 255);
    rectangle_fill_gray(&mut g, 70, 10, 120, 60, 200);
    ellipse_outline_gray(&mut g, 130, 10, 190, 70, 128, 6);
    arc_gray(&mut g, 10, 100, 90, 180, 200.0, 340.0, 255, 5);
    assert_same_gray(&g, &load_gray("draw_gray.png"), "draw gray");
}

#[test]
fn png_roundtrip_keeps_rgba_values() {
    // Sanity: PNG load/save tidak mengubah nilai (alpha 0 ikut tersimpan).
    let img = load_rgba("draw_rgba.png");
    let dyn_img = DynamicImage::ImageRgba8(img.clone());
    let mut buf = Vec::new();
    dyn_img
        .write_to(
            &mut std::io::Cursor::new(&mut buf),
            image::ImageFormat::Png,
        )
        .unwrap();
    let back = image::load_from_memory(&buf).unwrap().to_rgba8();
    assert_same_rgba(&back, &img, "png roundtrip");
}

#[test]
fn rgba_resize_premultiplied_matches_pil() {
    // Resize RGBA PIL = convert RGBa (premultiply) -> resize -> convert
    // RGBA (un-premultiply). Tanpa premultiply, 19,7% piksel facecam
    // beda (max 254). Fixture: resize LANCZOS PIL 10.2.0 dari aset v4.
    let face = image::open(
        "/home/hatch/workspace/motion-klip/kartu-rahasia/out/thumb_work/windah_kartu_390_hd_trim440.png",
    )
    .unwrap()
    .to_rgba8();
    let got = resize_rgba_pil(&face, 1092, 858);
    assert_same_rgba(
        &got,
        &load_rgba("rgba_resize_facecam_1092x858.png"),
        "resize RGBA facecam",
    );
    let wm = image::open(
        "/home/hatch/workspace/user/media_library/image/Kacauunk_Watermark_Subscribe_150x150.png",
    )
    .unwrap()
    .to_rgba8();
    let got_wm = resize_rgba_pil(&wm, 68, 68);
    assert_same_rgba(
        &got_wm,
        &load_rgba("rgba_resize_watermark_68x68.png"),
        "resize RGBA watermark",
    );
}

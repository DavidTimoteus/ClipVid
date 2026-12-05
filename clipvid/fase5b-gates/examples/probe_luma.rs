//! Probe dev Stage 2 — hitung frame_luma Rust atas PNG yang disebut
//! di argv (full + crop [1300,1700,300,780]), cetak mentah presisi penuh.
//! Dipakai untuk deep-dive luma (bukti mean Rust = mean eksak integer-sum).
use clipvid::gates::pixels::{frame_luma, load_rgb};
fn main() {
    for p in std::env::args().skip(1) {
        let img = load_rgb(std::path::Path::new(&p)).expect("buka PNG");
        let full = frame_luma(&img, None);
        let crop = frame_luma(&img, Some([1300, 1700, 300, 780]));
        println!("{p} full={full:.15} crop={crop:.15}");
    }
}

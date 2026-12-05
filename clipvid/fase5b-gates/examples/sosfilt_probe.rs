//! Probe sementara Stage 2 — sosfiltfilt Rust atas audio nyata.
//! Pakai: sosfilt_probe <audio.f32le> <filter-key> <out.f64le>
//! Membaca bank SOS yang sama dengan gerbang (include_str!), jadi yang
//! diuji adalah kode produksi filter.rs, bukan salinan.
use clipvid::gates::filter::{SosBank, sosfiltfilt};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("pakai: sosfilt_probe <audio.f32le> <filter-key> <out.f64le>");
        std::process::exit(2);
    }
    let raw = std::fs::read(&args[1]).expect("baca audio f32le");
    assert!(raw.len() % 4 == 0, "panjang byte audio bukan kelipatan 4");
    let x: Vec<f64> = raw
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64)
        .collect();
    let bank = SosBank::load().expect("bank SOS");
    let f = bank.get(&args[2]).expect("filter ada");
    let y = sosfiltfilt(f, &x).expect("sosfiltfilt jalan");
    let mut out = Vec::with_capacity(y.len() * 8);
    for v in &y {
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(&args[3], out).expect("tulis output f64le");
    println!("{}: {} sampel -> {} (filter {})", args[1], x.len(), args[3], args[2]);
}

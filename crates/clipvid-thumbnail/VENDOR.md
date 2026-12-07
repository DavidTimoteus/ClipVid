# Vendor: ort 1.16.3

`ort` 1.16.0–1.16.3 **yanked** di crates.io (diketahui 5 Des 2026) — cargo menolak
memilihnya untuk resolusi baru. Karena keputusan Boss Q5 mem-pin `ort` stabil
1.16.3 (bukan RC 2.0), sumber crate ini di-vendor dari arsip resmi crates.io:

- File: `ort-1.16.3.crate` dari https://static.crates.io/crates/ort/ort-1.16.3.crate
- SHA-256: `889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d`
  (cocok dengan `cksum` entri 1.16.3 di sparse index crates.io — terverifikasi
  5 Des 2026 dari `~/.cargo/registry/index/.../.cache/3/o/ort`).
- Isi di-unpack apa adanya ke `vendor/ort-1.16.3/` (tidak ada patch).
- `Cargo.toml` memakai path dependency + `default-features = false` +
  `features = ["load-dynamic"]` — jadi tidak ada download binary ORT 1.16
  dari GitHub saat build; dylib dimuat runtime via `ORT_DYLIB_PATH`.

## Patch vendor 6 Des 2026 — hapus 3 file test/contoh yang butuh feature `download`

`cargo test` pertama di workspace (6 Des 2026, EXIT 101): cargo menjadikan
path dep di dalam root workspace OTOMATIS sebagai member workspace, sehingga
ikut membangun test integrasi ort. Tiga file gagal compile (E0599) karena
memakai API yang hanya ada bila feature `download` aktif
(`SessionBuilder::with_model_downloaded`,
`OrtDownloadError::FetchError`) — feature itu TIDAK diaktifkan (dan tidak
boleh: repo rilis onnxruntime Microsoft sudah 404 sejak ~18 Nov 2026,
model tidak bisa diunduh lagi):

- `tests/mnist.rs` — DIHAPUS
- `tests/squeezenet.rs` — DIHAPUS
- `examples/gpt.rs` — DIHAPUS

Yang tersisa dan tetap jalan: lib test ort + `tests/upsample.rs` +
`tests/vectorizer.rs` (keduanya memakai model lokal di `tests/data/`).
Upaya lain yang GAGAL dan JANGAN diulang: `exclude` di root `Cargo.toml`
(cargo 1.100 tetap menjadikan ort member — exclude hanya memengaruhi
glob `members`, bukan auto-inclusion path dep); tabel `[workspace]` kosong
di `Cargo.toml` ort (cargo menolak: "multiple workspace roots found in
the same workspace").

## Migrasi ke ort 2.x — Minggu 5-D (7 Des 2026, §8.7)

Pipeline thumbnail TIDAK LAGI memakai vendor ini. Spike tract vs ORT
(`SPIKE_ORT2_TRACT.md`): tract kalah waktu 2,16–2,99× pada ke-5 model
(kriteria ≤1,5×) meski tensor setara (PSNR 108–162 dB); pipeline pindah
ke `ort` 2.0.0-rc.15 dari crates.io (`default-features=false`,
`features=["load-dynamic"]`, dylib 1.32.0 via `ORT_DYLIB_PATH` — tanpa
download binary; CDN pyke.io 403 + GitHub microsoft 404 dari VM ini).

Vendor ini TETAP ADA di tree sebagai fallback yang tidak dipakai —
JANGAN hapus sebelum migrasi ort 2.x terbukti di CI + pemakaian
(keputusan penghapusan terpisah). Bila suatu saat kembali ke 1.16.3:
kembalikan dep `ort` di `Cargo.toml` ke path vendor ini + `ndarray`
=0.15.6 + `ORT_STRATEGY=system`, dan kembalikan `&self` pada
`mask`/`upscale`/`detect`/`restore_face`/`parse_soft_mask`/`enhance`
(ort 2.x butuh `&mut self`).

Dampak migrasi pada advisory: 16 advisory ort 1.16.3 HILANG dari
`cargo deny check` (zip 0367/0368/0369/0429/0545/0548, rustls-webpki
0049/0098/0099/0104/0382, rustls 0285/0346/0348/0349, webpki-roots
0381) — `ureq`/`zip` hanya build-dep jalur download ort 1.x.
Tersisa RUSTSEC-2026-0206 (`rustybuzz` unmaintained, bukan ort).

Catatan RC: 2.0.0-rc.15 adalah RC — belum ada rilis stabil 2.0.0 per
7 Des 2026. Bila stabil keluar, naikkan pin ke `=2.0.0`.

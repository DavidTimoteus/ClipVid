# HyperFrames — legacy (jalur lama)

**HyperFrames BUKAN lagi engine utama.** Sejak keputusan Boss 5 Des 2026
23:09 WIB ("Udah pas, GO ClipVid"), engine utama adalah **ClipVid** (Rust,
lihat README root). HyperFrames + Remotion jadi jalur lama / cadangan.

## Isi folder ini

- `RENCANA.md` — rencana trial HyperFrames 3 Des 2026 (Bugatti #12 REBUILD,
  head-to-head vs Remotion). Dipindah dari root repo ke sini 6 Des 2026
  (audit §6). Isinya TIDAK diubah — diverifikasi byte-identik dengan
  `RENCANA.md` root di commit `94232c48` (git blob
  `57d3a6a8c34af4f1f7a9ae3a7806713e53ada231`).

## Yang TIDAK ada di sini

Kode trial HyperFrames (`hf/` + `render.sh` + `SETUP_HYPERFRAMES.md`) tidak
ikut terbawa ke tree lokal workspace ini. Di repo GitHub (`DavidTimoteus/ClipVid`,
commit `94232c48`) file-file itu masih ada di root (`hf/render.sh` dkk.) —
bila suatu saat dibutuhkan sebagai pembanding, ambil dari riwayat git, jangan
bangun ulang dari folder ini.

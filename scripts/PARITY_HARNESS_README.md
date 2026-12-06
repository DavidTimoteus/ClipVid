# Rust-Anything Parity Harness (§5.4 roadmap)

Harness reusable untuk membuktikan paritas engine Rust (`clip`) vs produksi
fase5e — satu klip, satu perintah, verdict PASS/FAIL per kriteria.
Implementasi: **satu script Python stdlib** (`scripts/parity_harness.py`,
tanpa dependensi baru, tanpa restrukturisasi crate, tanpa `clipvid-core`).

## Cara pakai

```bash
cd ~/workspace/motion-klip/super-engine-rust
python3 scripts/parity_harness.py nyolong            # mode light (default)
python3 scripts/parity_harness.py nyolong --mode full   # light + render penuh
python3 scripts/parity_harness.py nenek --mode light
python3 scripts/parity_harness.py --list
```

Exit code 0 = PASS, 1 = FAIL. Laporan JSON + MD ditulis ke
`work/parity/harness_runs/<klip>_<YYYYMMDD-HHMMSS>/`:
`parity_report.json` (lengkap, termasuk per-frame + framemd5),
`parity_report.md` (ringkasan), `gates/` (laporan gates run ini),
`frames_ref/` + `frames_ws/` (PNG checkpoint).

## Kriteria (sama dengan FRAME_PARITY.md / GATES_PARITY.md — AMBANG TIDAK BOLEH DILUONGGARKAN)

| Kriteria | Lolos bila |
|---|---|
| **Frame** | Tiap checkpoint (tiap 100 frame + frame terakhir) pixel-identik (md5 PNG) **ATAU** PSNR ≥ 45 dB. md5 mentah full-video **bukan** kriteria: render x264 tidak bit-deterministik antar-run (56/1014 frame beda, PSNR 51 dB = noise kuantisasi, konten identik — FRAME_PARITY.md §Determinisme). `framemd5` penuh hanya dicatat sebagai info. |
| **Gates** | `clip gates` 11/11 PASS **dan** laporan kanonik IDENTIK vs referensi 5e (strip volatil: `elapsed_s`, `margin`, `margin_band`, nama outdir — replika `work/parity/compare_reports.py`, yang HARUS tetap IDENTIK). Dua selisih kosmetik terdokumentasi di GATES_PARITY.md lolos sebagai **COSMETIC-ONLY**: (1) nama file evidence G9 `all_NNNN` vs `eye_NNNN`; (2) pembulatan float 1e-4 (mis. G1 `decomp_peak` 0,2735 vs 0,2736). Selisih lain = FAIL. |
| **Audio** | Mean loudness (volumedetect) IDENTIK (±0,1 dB). Max loudness boleh beda **hanya** bila konsisten dengan Fix A ceiling limiter −4,5 dBFS (ws max ≤ −4,4 dBFS dan ws max < ref max) — pengecualian disengaja, terdokumentasi, bukan celah. md5 audio ter-decode memang beda karena Fix A; bukan kriteria. |

## Mode ringan vs penuh

- **light (default):** gates + bandingkan render yang **sudah ada**
  (`work/parity/<klip>_ws.mp4` vs `fase5e/out/*`). Tanpa re-render.
  Dipakai bila RAM sempit — ini mode normal di VM saat ini.
- **full:** light + satu render penuh via `clip render`. Render **hanya**
  jalan bila preflight RAM lolos (MemAvailable ≥ 4066 MB, aturan P-7).
  Bila preflight menolak, render dicatat **SKIPPED (bukan FAIL)** dan
  artefak yang ada yang dibandingkan. Jangan paksa render bila preflight
  menolak.

## Yang TIDAK dilakukan harness

- Tidak mengubah logika gates/render (hanya memanggil + membandingkan).
- Tidak menyentuh folder `fase*` (referensi produksi, read-only — hanya baca).
- Tidak menghapus/menimpa `work/parity/*.mp4` yang ada.
- Tidak push GitHub, tidak upload YouTube, tidak swap thumbnail.

## Menambah klip baru

Tambah satu entri ke dict `CLIPS` di `scripts/parity_harness.py`:
`clip_spec`, `media_dir`, `gates_spec`, `ref_mp4`, `ws_mp4`,
`ref_gates_report`, `frames` (jumlah frame total). Lalu:
`python3 scripts/parity_harness.py <nama> --mode light`.

## Riwayat run

- 7 Des 2026 ~00:44–00:51 WIB — Nyolong light: **PASS** (frames 12/12
  md5-identik, gates 11/11 PASS + compare COSMETIC-ONLY, audio mean identik
  −19,1 dB). Laporan: `work/parity/harness_runs/nyolong_20261206-174422/`
- 7 Des 2026 ~00:51 WIB — Nyolong full: **PASS**, render **SKIPPED
  (preflight)** — MemAvailable 2.284 MB < 4.066 MB yang disyaratkan P-7,
  jadi jalur render tidak dipaksa; gates + frame + audio tetap jalan penuh.
  Laporan: `work/parity/harness_runs/nyolong_20261206-175039/`
  (catatan: nama dir memakai jam UTC — 17:xx UTC = 00:xx WIB; isi laporan
  dan `timestamp` sudah WIB setelah perbaikan 7 Des 00:5x.)
- Run pertama (nyolong_20261206-173819) FAIL semu: dua bug harness yang
  sudah diperbaiki — (1) perbandingan kosmetik memakai pembulatan 4dp yang
  tidak menutup selisih 0,2735 vs 0,2736 → diganti `_tolerant_equal`
  (|Δ| ≤ 1e-4); (2) `framemd5` tanpa `-map 0:v` ikut meng-hash paket audio
  (yang memang beda karena Fix A) → kini video-only, hasilnya
  `0ff26d9d…` identik di kedua file, sesuai FRAME_PARITY.md.

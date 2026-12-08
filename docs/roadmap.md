# Roadmap — ClipVid (status fase terkini)

> Dokumen hidup pengganti `RENCANA.md` (roadmap + gerbang). Arsip rencana
> awal dan laporan fase lama berada di [`docs/history/`](history/).

Diperbarui: **8 Des 2026**.

## Status sekarang

- **⭐ ClipVid RESMI engine utama** — GO Boss 5 Des 2026 23:09 WIB.
  HyperFrames/Remotion = jalur lama (lihat `legacy/hyperframes/`).
- **Fase 0–5e: SEMUA GO.** Thumbnail native dipisah ke ThumbClip (7 Des 2026).
  Gerbang native (`clip gates`) 11/11.
- **Workspace tunggal:** 4 crate aktif di `crates/`:
  `clipvid-spec`, `clipvid`, `clipvid-gates`, `clipvid-cli`.
- **Optimasi & ketahanan memori (8 Des 2026):**
  - Audio window decode (`voice_window.rs`) aktif untuk memotong jendela
    audio VOD sebelum `MediaDirectory` mem-preload audio.
  - Preflight RAM (`preflight.rs`) dikalibrasi ulang berdasarkan jumlah
    frame, jumlah worker (`concurrency`), dan span audio — menggantikan
    base datar `1536 MB`.
  - Default worker concurrency dibatasi `<= 2` (`CLIPVID_THREADS`) dan
    `AudioCtx` di `clipvid-gates` dilepas lebih awal sebelum gerbang video.
  - **Chunked & resumable render** (`clip chunk-render` / `clip render
    --chunk-frames 640 --resume`) tersedia: setiap chunk berjalan di proses
    terpisah agar RSS kembali ke nol antar segmen, dengan `manifest.json`
    untuk resume dan single-pass audio mix agar bebas drift 90 ms.
- **Observability:** `work/runs/<run-id>/report.json` mencatat `stage_seconds`
  nyata untuk `chunk-render` dan `gates`.
- **CI/CD:** `.github/workflows/ci.yml` mencakup `lint`, `test-spec`,
  `test-gates`, dan `build-full` (`ubuntu-22.04` dengan `libx264-163`).
- **Build container portabel:** `docker/portable.Dockerfile` (Ubuntu 22.04)
  tersedia di samping `docker/build.Dockerfile` (VM Hatch).
- **Hygiene dokumen:** laporan fase & verifikasi lama di root dipindahkan ke
  `docs/history/`.

## Antrean berikutnya

| Pekerjaan | Status |
|---|---|
| Uji lapangan 5 klip berturut-turut dengan `chunk-render` + preflight baru | Siap dijalankan di VM produksi |
| Ekspos stage internal `fframes` (decode/raster/encode) ke `stage_seconds` | Belum (butuh hook di fork `fframes`) |
| Fixture negatif blackhole di `tests/fixtures/` + regresi golden-frame otomatis di CI | Belum (data golden sudah ada di `tests/golden/`) |
| Benchmark ulang HyperFrames dengan metodologi 3-run median yang setara (`bench/README.md`) | Belum — klaim lama 2,5–3,3× tetap ditarik |

## Rujukan

- Persyaratan: [`PRD.md`](../PRD.md). Arsitektur: [`design.md`](../design.md).
- Build yang bisa diulang: [`docs/build.md`](build.md), [`docs/fframes-fork.md`](fframes-fork.md).
- Riwayat fase & laporan lama: [`docs/history/`](history/).

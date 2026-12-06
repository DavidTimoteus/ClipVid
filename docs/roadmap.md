# Roadmap — ClipVid (status fase terkini)

> Dokumen hidup pengganti `RENCANA.md` (roadmap + gerbang). Rencana awal 4 Des
> 2026 sudah USANG — arsipnya di `docs/history/2026-12-04-rencana-awal.md`.
> PRD dan design merujuk ke file ini untuk status fase terkini.

Diperbarui: **6 Des 2026** (migrasi workspace + parity LOLOS).

## Status sekarang

- **⭐ ClipVid RESMI engine utama** — GO Boss 5 Des 2026 23:09 WIB
  ("Udah pas, GO ClipVid", atas preview v2 Nenek). Syarat efektifnya
  terpenuhi: Bintang 4 v2 tayang PUBLIC 6 Des 08:57 WIB.
  HyperFrames/Remotion = jalur lama (lihat `legacy/hyperframes/`).
- **Fase 0–5e: SEMUA GO.** Fase 5e (Bt709 + 48 kHz) GO Boss 5 Des 11:22 WIB.
  Thumbnail native (`clip thumbnail`) GO PENUH 5 Des 21:06 WIB (PSNR 54–55 dB,
  SSIM 0,999+, audit 22/22). Gerbang native (`clip gates`) 11/11.
- **Workspace tunggal (P1 audit §4.3): SELESAI 6 Des 2026** — commit
  `94232c48`. Satu `Cargo.toml` workspace, 5 crate di `crates/`:
  `clipvid-spec`, `clipvid`, `clipvid-gates`, `clipvid-thumbnail`,
  `clipvid-cli` (binary `clip`: render + gates + thumbnail native sekaligus —
  pertama kalinya ketiganya native dalam satu binary).
- **Parity workspace vs produksi fase5e: LOLOS 6 Des 2026**
  (`work/parity/FRAME_PARITY.md`) — Nyolong 1014/1014 frame pixel-identik,
  Nenek 1458/1458 frame pixel-identik, gates 11/11 PASS identik di kedua sisi.
  (Audio beda sebagai konsekuensi Fix A ceiling limiter −4,5 dBFS yang
  disengaja — loudness sama, volumedetect identik.)
- **Hitungan 5 klip stabilitas: JALAN** sejak Bintang 4 v2 tayang. Freestyle v3
  sudah 1/5 (lolos 6 Des 18:37 WIB). Freestyle v2 = klip test #1 (perintah
  Boss 6 Des 09:31 WIB). Tanpa freeze (keputusan Boss 6 Des 09:24 WIB):
  selesaikan klip terakhir → langsung eksekusi perbaikan audit.
- **Fondasi P0 (audit §11): SELESAI sebagian** — `LICENSE` (GPL-3.0-or-later)
  + `THIRD_PARTY_NOTICES.md` ada di root; `.gitignore` baru sudah
  meng-ignore `target/`, model, dan rahasia, plus pengecualian
  `tests/golden/` + `tests/fixtures/`. Toolchain di-pulihkan via
  `scripts/ensure-libx264.sh` (langkah 0 audit). PAT klasik kedaluwarsa
  ~11 Des 2026 — perbarui sebelum tanggal itu (Boss).

## Yang sedang / berikutnya

| Pekerjaan | Status |
|---|---|
| CI tahap 1 (`lint`) + 2 (`test-spec`) | Dikerjakan 6 Des 2026 — `.github/workflows/ci.yml` (hanya `clipvid-spec`, jalan di runner gratis) |
| CI tahap 3 (`build-full`) + 4 (`regression`) | BELUM — butuh self-hosted runner / image Docker (belum ada) |
| Golden frames (`tests/golden/`) | Ada — 5 frame/klip (Nyolong + Nenek), data untuk job regresi tahap 4 |
| Margin band di gates report (audit §7.2) | Belum — G4 Nenek kini 0,914 (dulu 0,903), tetap tipis |
| Spec tunggal: blok `audit` di `clip.json` (audit §7.3) | Belum |
| Benchmark 3-run median (audit §7.1) | Belum — angka 2,5–3,3× masih dari satu run |
| Workaround preload audio ~2,5 GB / VOD 110 mnt (audit §10) | Belum — risiko OOM untuk VOD >2 jam |
| Peningkatan 10A (SKILL.md, `clip init/review`, run report, preflight RAM, gerbang duplikat upload) | Belum — antrean minggu 4–6 audit |

## Rujukan

- Persyaratan: `PRD.md`. Arsitektur: `design.md`.
- Temuan + rekomendasi lengkap: `~/workspace/user/files/AUDIT_CLIPVID_v2.md`
  (audit v2, 6 Des 2026) + koreksinya `VERIFIKASI-AUDIT-V2.md` dan
  `VERIFIKASI-AUDIT-V2-REV2.md` (di root repo ini).
- Riwayat fase: `docs/history/` (rencana awal) + laporan `LAPORAN_FASE*.md`
  di folder `fase*/`.
- Build yang bisa diulang: `docs/build.md`, `docs/fframes-fork.md`,
  `PATCH_WIRING.md`, `docker/`.

# Laporan Akhir — Trial HyperFrames: Bugatti #12 Rebuild

**Tanggal:** 3 Des 2026 · **Status: SELESAI** · **Tidak ada upload, tidak ada simpan Drive** — Bugatti #12 sudah live sebagai Remotion v2 (https://www.youtube.com/shorts/_LV4KQLY6Kw); trial ini hanya pembuktian mesin render.

## Verdict Boss

- **11:38 WIB — preview v1 VALID, LANJUT.**
- **12:42 WIB — preview v3 VALID, LANJUT → trial SELESAI, v3 = versi trial final.**

## Versi trial final — v3

`out/bugatti12_hf_final_v3.mp4` — md5 `35bbc2ae0f1583c8190bcaad7bb2b8b5`, 1080×1920 60fps, 2957f, −14,06 LUFS / TP −1,94.
Video stream MD5 `a032ccba…` IDENTIK dengan v1/v2 (piksel-identik). Audio: SFX Patrick "pembohong kau pembohong" di clip 148 (volume 0,9) + record scratch standar campaign di onset 'bug.' pertama (clip 148, volume 1,0). Tanpa BGM (opsi (c) Boss 12:27 WIB).
Gerbang audio v3: word audit 142/142 max 0,00f; offset final +0,0 ms (r=0,964); scratch terukur tepat di beat (2,467–3,767 dtk, scratch/dialog 0,88). Catatan: 'gak' (r=0,484) + 'mau' (r=0,480) sedikit di bawah 0,5 karena scratch volume 1,0 — timing tetap tepat; perbaikan bila perlu: scratch 0,7 (mix ulang ~10 mnt).
Preview v3: `out/preview_480p_v3.mp4` (md5 `8b9b39d363d2b86c16288eaa375e2b62`). Detail: `VERIFIKASI_v3.md`.

## v1 — gerbang 10/10

`out/bugatti12_hf_final.mp4` — md5 `6768c31ee6b1e9a314de1fc60ba1ea55`, 212.287.579 B, 1080×1920 60fps, −14,04 LUFS / TP −1,89.

| # | Gerbang | Hasil |
|---|---|---|
| 1 | Identitas | LOLOS* — 2957f (bukan 2956f): frame ekstra = duplikat f2955, tanpa dampak visual |
| 2 | Word audit | LOLOS — 142/142 max 0,46f |
| 3 | Lip-aperture Method B | LOLOS — 8/8, mean lag −2,4f (Remotion v1: −2,9f) |
| 4 | Frame-match | LOLOS — 8/8, drift ±2f |
| 5 | Onset "Bang," | LOLOS — xcorr +0,78f pre-kompensasi → 0,00f post |
| 6 | Offset final | LOLOS — +0,0 ms (+0,00f), r=0,998 |
| 7 | CUT count | LOLOS — CUT 0 |
| 8 | Tepi facecam | LOLOS — 6/6, tanpa strip hitam |
| 9 | Mata | LOLOS — mata terlihat, zoom klimaks 1,12× benar |
| 10 | SFX/BGM | N/A di v1 (sengaja tanpa SFX, fair comparison) |

Detail: `VERIFIKASI.md`. Preview v1 yang Boss nilai: `out/preview_480p_final.mp4` (md5 `ac565517…`).

## v2 — SFX Patrick (audio-only, ~12 mnt)

`out/bugatti12_hf_final_v2.mp4` — md5 `20a2afea1e574c88808c9259f07a19bc`. Video stream-copy dari v1. Gerbang audio lolos (offset +0,0 ms, word audit 142/142 max 0,00f, −14,05 LUFS). Detail: `VERIFIKASI_v2.md`.

## Perbandingan waktu render vs Remotion

| Metrik | HyperFrames | Remotion (Bugatti v1) |
|---|---|---|
| Render | **31 mnt 48,7 dtk** (10:38:45–11:10:39 WIB; capture 31 mnt 30 dtk, assemble 6,5 dtk) | **25 mnt** |
| Total kerja (di luar setup) | ~2 jam 10 mnt | 69 mnt |

**Kenapa lambat:** render jatuh ke screenshot-capture (~0,64 dtk/frame) dengan 1 worker (bukan 4 — RAM ~0,9 GB) + software GL. **Insiden:** render ke-1 mati di tengah jalan karena restart runtime (bukan gagal HyperFrames); setelah restart, browser-ensure menolak `~/.cache` group-writable → diperbaiki `chmod go-w /home/hatch` → render ulang selesai 11:10:39.

## Rekomendasi

**HyperFrames dipertahankan sebagai CADANGAN** (bila Remotion bermasalah) dan untuk klip yang butuh animasi GSAP/DOM yang sulit di Remotion — dengan catatan ~32 mnt/klip. **BUKAN pengganti Remotion untuk klip reguler.**

## File kunci

- `VERIFIKASI.md` (v1 + gerbang 10/10) · `VERIFIKASI_v2.md` (v2 SFX Patrick) · `VERIFIKASI_v3.md` (v3 + scratch) · `RENCANA.md`
- `out/bugatti12_hf_final.mp4` (v1) · `out/bugatti12_hf_final_v2.mp4` (v2) · `out/bugatti12_hf_final_v3.mp4` (v3, versi trial final)
- `out/preview_480p_final.mp4` (preview v1) · `out/preview_480p_v2.mp4` (preview v2) · `out/preview_480p_v3.mp4` (preview v3)

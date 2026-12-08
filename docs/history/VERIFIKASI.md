# VERIFIKASI — UJI COBA HYPERFRAMES: Bugatti #12 REBUILD (ganti Remotion)

**Trial head-to-head:** momen, sumber, layout, dan subtitle SAMA PERSIS dengan build Remotion v1 — satu-satunya beda: mesin render (HyperFrames 0.10.10, HTML+GSAP) vs Remotion.
**Momen:** VOD-GAMEPLAY #12 (WnVFoAGVftc, "PERSIAPAN MERAMPOK BANK TERBESAR"), VOD 161.74–207.0 + outro 4 dtk = 2956f target.
**Sumber:** `work/master.webm` = copy `bugatti-12/work/master_dl/master.webm` (md5 `ee3f03bee6fbe61fc256ccbae3945053`, audit sumber LOLOS 3 Des 10:07 WIB).
**Verdict Boss (3 Des 11:38 WIB, chat Remotion): preview 480p VALID, LANJUT.**

## File final (v1, tanpa SFX — ekuivalen Remotion v1)

| Item | Nilai |
|---|---|
| File | `out/bugatti12_hf_final.mp4` |
| md5 | `6768c31ee6b1e9a314de1fc60ba1ea55` |
| Ukuran | 212.287.579 B |
| Video | h264 1080×1920 60fps, 2957 frame |
| Audio | AAC 48 kHz stereo |
| Loudnorm | **−14,04 LUFS / TP −1,89** (target −14 / TP ≤ −1,0) |
| Render mentah | `out/bugatti12_hf.mp4`, md5 `1144516f2ba31fc8e46d8db396b957b2`, 212.296.099 B |
| Preview 480p | `out/preview_480p_final.mp4`, md5 `ac565517debb8940b390ffcbb8f59de2`, 540×960 60fps, 49,387 dtk |

## Waktu — head-to-head vs Remotion

| Tahap | HyperFrames | Remotion (Bugatti v1) |
|---|---|---|
| Setup sekali-jalan (install CLI 0.10.10, pre-cache chrome-headless-shell, doctor, scaffold) | ~25 mnt (09:47–~10:12) | — (sudah ada) |
| RENCANA + audit sumber + komposisi + check + snapshot | ~35 mnt | ~15 mnt (RENCANA) |
| **Render** | **31 mnt 48,7 dtk** (10:38:45–11:10:39 WIB) | **25 mnt** |
| Loudnorm + offset + kompensasi | ~7 mnt | ~4 mnt |
| Gerbang 10/10 | ~55 mnt (Method B 20 mnt, fm_match 17 mnt, edge 13 mnt — ekstraksi per-probe lambat) | ~10 mnt (aturan cepat) |
| **Total trial (di luar setup)** | **~2 jam 10 mnt** (10:05–~12:15 WIB, termasuk 2× render karena restart runtime) | **69 mnt** (build v1) |

**Rincian render ke-2 (yang selesai):** compile 8,2 dtk · extract 0,8 dtk · audio 12,7 dtk · probe 5,7 dtk · setup 0,1 dtk · **capture 31 mnt 30,1 dtk** · encode (selama capture) 31 mnt 30,0 dtk · assemble 6,5 dtk. `totalFrames 2957, framesCompleted 2957, workerCount 1, captureMode screenshot, forceScreenshot true`. Pesan CLI: *"Screenshot capture (slower): BeginFrame did not run. Needs chrome-headless-shell and no --resolution upscale. Heavy compositions can stall on software GL."*
**Render ke-1 (10:21:52–~10:37 WIB) MATI di tengah jalan karena restart runtime** (bukan gagal HyperFrames): video-only.mp4 100,4 MB tanpa moov atom (tidak bisa diselamatkan) → render ulang dari frames-cache hangat. Insiden: setelah restart, `~/.cache` / `/home/hatch` group-writable ditolak browser-ensure → diperbaiki `chmod go-w /home/hatch` → browser "Ready to render".
**Kenapa lambat:** capture screenshot per-frame (~0,64 dtk/frame) dengan 1 worker (bukan 4 — RAM ~0,9 GB) + software GL; frames-cache 421 MB tidak mempercepat render ulang secara berarti (capture tetap jalan penuh).

## Gerbang 10/10 (file final v1)

| # | Gerbang | Hasil | Angka |
|---|---|---|---|
| 1 | Identitas | LOLOS* | 1080×1920 60fps h264+AAC; −14,04 LUFS / TP −1,89; durasi 49,283 dtk. *2957f (bukan 2956f): frame ekstra = duplikat f2955 (mean\|diff\| 0,0007, max 6,0, luma sama 107,01) — render HyperFrames menyertakan frame di t=durasi persis; tidak ada dampak visual. |
| 2 | Word audit | LOLOS | Data 142/142, max\|err\| 0,46f, mean −0,01f. Render-level (baca frame): f6 "Bang," gold aktif ✓; f200 "bug" gold ✓; f1700 "BUG." gold UPPERCASE (HERO) ✓; f2422 "MENDING" gold UPPERCASE ✓; f2715 "mau." gold ✓; karaoke settled→active benar (f2422→f2450 "Mending" settled, "pakai" gold). |
| 3 | Lip-aperture Method B | LOLOS | 8/8 (6 LOLOS + 2 LOLOS* — menutup tapi tidak membuka jelas, pola sama seperti v1 Remotion); lag penutupan vs onset [1,−5,−5,−4,2,−2,−4,−2], mean −2,4f (Remotion v1: −2,9f). |
| 4 | Frame-match | LOLOS | 8/8 probe, drift ±2f (100:−1, 500:+1, 1000:−2, 1500:+2, 2000:−1, 2450:+2 skala 3,024 karena zoom 1,12×, 2600:0, 2700:+2). |
| 5 | Onset "Bang," | LOLOS | xcorr "Bang," err +0,78f pre-kompensasi (r=0,998) → 0,00f post. Skrip onset.py GAGAL artifak (baseline master tidak valid: ambang 0,3493 vs max RMS 0,3490 — pre-roll master berisik; SAMA seperti v1 Remotion, dinilai via xcorr + burst-jump: master burst 161,84 → final ~0,11 dtk ≈ +0,6f). |
| 6 | Offset final | LOLOS | **+0,0 ms (+0,00f)**, r=0,998 (target 0,00f TEPAT). Pre-kompensasi +13,0 ms (+0,78f) — sesuai prediksi priming (render +7,5 ms + loudnorm +5,0 ms); kompensasi audio-only `-itsoffset −0,013`. |
| 7 | CUT count | LOLOS | **CUT 0** (blackdetect d=0,1 default, tidak ada segmen; blink hitam sumber 5f < ambang 0,1 dtk). |
| 8 | Tepi facecam | LOLOS | 6/6 (f6, f100, f1000, f2000, f2450, f2710 — semua tepi terang, tidak ada strip hitam; nilai tepi terendah 33,2 vs interior 62,3). |
| 9 | Mata | LOLOS | f6, f20, f2422, f2450, f2715, outro — mata terlihat, wajah utuh, rambut tidak terpotong; zoom klimaks 1,12× benar (f2422→f2450 membesar). |
| 10 | SFX/BGM | N/A (v1) | v1 sengaja tanpa SFX/BGM (ekuivalen Remotion v1, fair comparison). SFX Patrick ditambahkan di v2 (lihat VERIFIKASI_v2.md). |

**Gerbang: 10/10 LOLOS** (Gerbang 1 dengan catatan 1 frame duplikat; Gerbang 10 N/A di v1).

## Verdict trial (untuk Boss/Sye)

- **Kualitas: HyperFrames LOLOS semua gerbang — hasil render setara Remotion** (sinkron 0,00f, subtitle karaoke benar, layout/zoom/banner/outro benar).
- **Kecepatan: HyperFrames LEBIH LAMBAT — render 31 mnt 49 dtk vs Remotion 25 mnt (+27%)**, total kerja trial ~2 jam 10 mnt vs 69 mnt (sebagian karena insiden restart + gerbang per-probe yang lambat, bukan mesin).
- **Penyebab lambat:** screenshot-capture fallback (BeginFrame tidak jalan, software GL) + 1 worker. Di VM ini HyperFrames tidak memakai jalur cepatnya.
- **Rekomendasi:** JANGAN ganti Remotion untuk klip reguler (lebih lambat, tanpa keuntungan kualitas yang terukur). HyperFrames layak dipertahankan sebagai **cadangan** bila Remotion bermasalah, dan untuk klip yang butuh animasi GSAP/DOM yang sulit di Remotion — dengan catatan waktu render ~32 mnt/klip.
- **Tidak di-upload, tidak disimpan Drive** (perintah trial; preview dinilai Boss dulu — verdict VALID 11:38 WIB).

## Jejak file

- `hf/index.html` (komposisi), `hf/words.js` (142 kata), `work/master.webm` (sumber, md5 cocok)
- `out/bugatti12_hf.mp4` (render mentah), `work/bugatti12_hf_norm.mp4` (loudnorm), `out/bugatti12_hf_final.mp4` (final v1)
- `out/preview_480p_final.mp4` (preview Boss, md5 ac565517…)
- `work/gate/` — word_audit, xcorr_audit, onset, method_b_final, fm_match, edge_check, load_words + `frames_hf/` (12 frame bukti)
- `RENCANA.md`, `work/STOP_DOWNLOAD_BOSS.md`, `work/loudnorm.sh`

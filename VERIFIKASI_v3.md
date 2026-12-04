# VERIFIKASI v3 — Bugatti #12 HyperFrames + SFX Patrick + Record Scratch

**Perintah Boss 3 Des 12:27 WIB (opsi (c) di widget trial): TAMBAH RECORD SCRATCH di beat 'bug.' pertama sebagai SFX kedua, TANPA BGM.**
**Koreksi:** opsi (a) unduh BGM yang Boss ketuk 12:26 itu di widget BARBERSHOP — hanya berlaku untuk barbershop, trial TIDAK pakai BGM.
**Aturan 2 RENCANA_KERJA_CEPAT: audio saja, JANGAN render ulang video (video stream-copy).**

## Pipeline (TANPA render ulang)

1. **Mix** `out/bugatti12_hf_final_v2.mp4` (v2 HF, offset 0,00f, Patrick di clip 148) + `work/sfx_scratch.wav` (copy `cilukba-brankas/work/sfx_scratch_trim.wav`, md5 `2aa4f7491b092d9265c64140f0342003` — file standar campaign yang sama dipakai Cilukba + Cukur Makeover, 1,30 dtk, 48 kHz stereo, mean −13,9 dB / max −3,4 dB):
   `volume=1.0 (standar campaign — CilukbaClip.tsx:644 dan CukurMakeover.tsx:532 sama-sama volume={1}), adelay=2467ms (= clip 148, onset kata "bug." PERTAMA — "Bugatti itu bug!", hero, clipStart 148–162 dari hf/words.js; kata 'bug' kedua ada di clip 200), amix normalize=0` → `work/v3_mix.mp4` (video `-c:v copy`, audio AAC 192k 48kHz). SFX Patrick TIDAK disentuh — sudah menyatu di audio v2, tetap di clip 148 volume 0.9.
2. **Loudnorm** two-pass (`work/loudnorm.sh`): input I=−14,05 TP=−1,94 → `work/v3_norm.mp4`.
3. **Offset** diukur di v3_norm (xcorr_audit.py): **+5,0 ms (+0,30f)**, r=0,970 (priming AAC encode baru — sama seperti v2: +5,0 ms).
4. **Kompensasi** `-itsoffset −0,005` (audio-only, two-input) → `out/bugatti12_hf_final_v3.mp4`.

## File final v3

| Item | Nilai |
|---|---|
| File | `out/bugatti12_hf_final_v3.mp4` |
| md5 | `35bbc2ae0f1583c8190bcaad7bb2b8b5` |
| Video | h264 1080×1920 60fps, 2957f — **stream MD5 `a032ccba1c64933519ccb303c965f50b`, IDENTIK dengan v1/v2** (piksel-identik; gerbang 3/4/7/8/9 berlaku dari v1) |
| Audio | AAC 48 kHz stereo |
| Loudnorm final | **−14,06 LUFS / TP −1,94** (target −14 / TP ≤ −1,0) |
| Durasi container | 49,592 dtk (video 2957f = 49,283 dtk; selisih = padding trailing AAC — tiap generasi AAC menambah ~0,1 dtk padding, tidak terdengar; sama polanya seperti v2 49,493 dtk) |
| Preview 480p | `out/preview_480p_v3.mp4`, md5 `8b9b39d363d2b86c16288eaa375e2b62`, 13.332.263 B, 540×960 60fps, 2957f, 49,592 dtk |

## Gerbang audio v3 (diukur ulang dari final v3)

| # | Gerbang | Hasil | Angka |
|---|---|---|---|
| 2 | Word audit (xcorr) | LOLOS | 142/142, max\|err\|=**0,00f**, mean=+0,00f, median=+0,00f; r min=0,480 mean=0,968; 0 kata \|err\|>6f; **2 kata r<0,5** — lihat catatan jujur di bawah. |
| 5 | Onset "Bang," | LOLOS | Berlaku v1 (xcorr "Bang," 0,00f post-kompensasi v1; video+dialog tidak berubah, hanya tambah SFX di 2,47 dtk). |
| 6 | Offset final | LOLOS | **+0,0 ms (+0,00f)**, r=0,964 (target 0,00f TEPAT; pre-kompensasi +5,0 ms). |
| 10 | SFX scratch (energi diff v3−v2, ter-align) | LOLOS | Scratch terukur tepat di beat: pre-scratch 0–2,40 dtk diff RMS 0,0183 (lantai); **jendela scratch 2,467–3,767 dtk diff RMS 0,1390, scratch/dialog 0,88**; post-scratch 3,80–6,00 dtk 0,0169 (berakhir bersih). Profil per 0,25 dtk: 2,50–2,75: 0,1852; 2,75–3,00: 0,1795; 3,00–3,25: 0,1760; lalu turun 3,25–3,50: 0,0315 (scratch decay cepat — energi kerasnya ~0,8 dtk pertama). Tidak ada bocor sebelum 2,47 dtk. |
| 10 | SFX Patrick masih ada (energi diff v3−v1) | LOLOS | **LOUD 3,32–5,97 dtk diff RMS 0,0731, rasio 0,52** (v2 dulu: 0,0781 / 0,56 — turun ~6% karena pass loudnorm v3 sedikit berbeda gainnya, timing sama). Soft 2,47–3,30 dtk 0,1738 (Patrick soft + scratch). Pre 0–2,40 dtk 0,0242, post 6,0–8,0 dtk 0,0231 (berakhir bersih). |

## Catatan jujur — 2 kata r<0,5 di jendela scratch (bukan gagal timing)

Scratch (volume 1.0, standar campaign) menekan korelasi kata-kata yang jatuh di dalam jendelanya — TIMING-nya tetap tepat (+0,00f, sama seperti semua kata lain), hanya korelasi template yang turun karena noise broadband scratch di atas dialog:

| Kata | Clip | err | r (v3) | Keterangan |
|---|---|---|---|---|
| 'bug.' (HERO) | 148 | +0,00f | **0,603** | Kata target scratch — masih jelas terdeteksi (r>0,5). |
| 'Gua' | 162 | +0,00f | 0,513 | Masih di atas 0,5. |
| 'gak' | 169 | +0,00f | **0,484** | Sedikit di bawah 0,5. |
| 'mau' | 176 | +0,00f | **0,480** | Sedikit di bawah 0,5. |
| 'pakai' | 186 | +0,00f | 0,685 | Pulih. |
| 'bug' (kedua) | 200 | +0,00f | 0,865 | Tidak terdampak. |

Gerbang word audit (max|err| ≤ 6f) LOLOS — 0 kata mistimed. v2 dulu: r min 0,790. Penurunan ini harga dari scratch volume 1.0 di beat yang sama dengan Patrick (risiko yang sudah dicatat di VERIFIKASI_v2.md §BGM dan Boss tetap memilih opsi (c)). Bila Boss menilai 'gak mau' terdengar ketutup, opsi perbaikan: turunkan volume scratch ke ~0,7 (mix ulang audio-only, ~10 mnt) — jangan ubah timing.

## BGM

TIDAK ADA — sesuai perintah Boss opsi (c): TANPA BGM.

## Efek visual

TIDAK ditambahkan — butuh render ulang video (~32 mnt, melanggar aturan audio-only).

## Waktu v3 (audio-only)

Mix ~1 mnt · loudnorm ~1 mnt · ukur offset + word audit ~1 mnt · kompensasi ~2 mnt · gerbang energi SFX ~1 mnt · preview 480p ~3 mnt → **total ~10 mnt** (tanpa render ulang).

## Jejak file

- `work/v3_mix.mp4`, `work/v3_norm.mp4`, `out/bugatti12_hf_final_v3.mp4`, `out/preview_480p_v3.mp4`
- `work/sfx_scratch.wav` (copy scratch, md5 cocok dengan standar campaign)
- v1 (`out/bugatti12_hf_final.mp4`, md5 `6768c31e…`) dan v2 (`out/bugatti12_hf_final_v2.mp4`, md5 `20a2afea…`) TETAP UTUH sebagai fallback.
- **JANGAN upload, JANGAN simpan Drive** — preview v3 dinilai Boss dulu (chat Remotion).

# VERIFIKASI v2 — Bugatti #12 HyperFrames + SFX Patrick "Pembohong kau pembohong"

**Perintah Boss 3 Des 11:39 WIB (chat Remotion): klip trial JANGAN flat — tambahkan efek, BGM, dan SFX yang bagus + sesuai.**
**Aturan 2 RENCANA_KERJA_CEPAT: audio saja, JANGAN render ulang video (video stream-copy).**

## Pipeline (TANPA render ulang)

1. **Mix** `out/bugatti12_hf_final.mp4` (v1 HF, offset 0,00f) + `work/sfx_patrick.mp3` (copy `bugatti-12/work/sfx/patrick_pembohong.mp3`, md5 `8dc2cab536a7c2e33c3eccd6f38271be`, 3,506 dtk, 44,1 kHz, mean −22,1 dB, max −9,1 dB):
   `volume=0.9, adelay=2467ms (= clip 148, onset kata "bug."), amix normalize=0` → `work/v2_mix.mp4` (video `-c:v copy`, audio AAC 192k 48kHz). Timing SAMA PERSIS dengan Remotion v2 (Boss-approved 09:20 WIB).
2. **Loudnorm** two-pass (`work/loudnorm.sh`): input I=−13,98 TP=−1,92 → `work/v2_norm.mp4`.
3. **Offset** diukur di v2_norm: **+5,0 ms (+0,30f)**, r=0,985 (priming AAC encode baru — sama seperti Remotion v2: +4,9 ms).
4. **Kompensasi** `-itsoffset −0,005` (audio-only, two-input) → `out/bugatti12_hf_final_v2.mp4`.

## File final v2

| Item | Nilai |
|---|---|
| File | `out/bugatti12_hf_final_v2.mp4` |
| md5 | `20a2afea1e574c88808c9259f07a19bc` |
| Video | h264 1080×1920 60fps, 2957f — **stream MD5 `a032ccba1c64933519ccb303c965f50b`, IDENTIK dengan v1** (piksel-identik; gerbang 3/4/7/8/9 berlaku dari v1) |
| Audio | AAC 48 kHz stereo |
| Loudnorm final | **−14,05 LUFS / TP −1,96** (target −14 / TP ≤ −1,0) |
| Preview 480p | `out/preview_480p_v2.mp4`, md5 `d955baea006203008c4076e517a960e9`, 12.248.337 B, 540×960 60fps, 2957f, 49,493 dtk |

## Gerbang audio v2 (diukur ulang dari final v2)

| # | Gerbang | Hasil | Angka |
|---|---|---|---|
| 2 | Word audit (xcorr) | LOLOS | 142/142, max\|err\|=0,00f, mean=+0,00f, median=+0,00f; r min=0,790 mean=0,987; 0 kata \|err\|>6f; 0 kata r<0,5. SFX tidak mengganggu timing kata. |
| 5 | Onset "Bang," | LOLOS | Berlaku v1 (xcorr "Bang," 0,00f post-kompensasi v1; video+dialog tidak berubah, hanya tambah SFX di 2,47 dtk). |
| 6 | Offset final | LOLOS | **+0,0 ms (+0,00f)**, r=0,985 (target 0,00f TEPAT). |
| 10 | SFX (energi, bukan Pearson mentah) | LOLOS | SFX Patrick terukur di final v2 (diff v2−v1, ter-align): pre-SFX 0–2,40 dtk diff RMS 0,0090 (tidak ada bocor); soft 2,47–3,30 dtk 0,0116; **LOUD 3,32–5,97 dtk diff RMS 0,0781, SFX/dialog 0,56**; post-SFX 6,0–8,0 dtk 0,0107 (berakhir bersih). Profil per 0,25 dtk: melonjak 3,15 dtk, puncak 0,10+ di 3,65–3,90 dtk dan 5,15 dtk, turun 6,15 dtk (akhir ~clip 358). = SFX mulai clip 148, keras dari clip ~199, berakhir ~clip 358 — SAMA dengan Remotion v2 (SFX/dialog 0,48). |
| 10 | BGM | **TIDAK ADA** | Lihat §BGM di bawah — TIDAK ADA file BGM yang cocok di kit lokal; TIDAK ditempel asal. |

## §BGM — kenapa tidak ada BGM (jujur, sesuai perintah "jangan asal tempel")

Kit lokal campaign yang dicek (durasi terukur):
- `hitman-botol-bir/work/bgm_phonk_raw.mp3` — 11,75 dtk, phonk agresif/gelap → **salah vibe** untuk momen komedi ringan "Bugatti itu bug", dan terlalu pendek (butuh 49 dtk).
- `hitman-botol-bir/work/bgm_phonk_6s.wav` — 5,85 dtk, terlalu pendek.
- `cilukba-brankas/work/bgm_detective.wav` — 26,75 dtk, misterius/detektif → **salah vibe**, dan terlalu pendek.
- BGM Topi 'Heartbreaking' (Kevin MacLeod) — **file tidak ada di VM** (hanya disebut di MEMORY).
- SFX lokal lain yang dicek: `sfx_scratch_trim.wav` (record scratch 1,3 dtk, cilukba) — cocok sebagai SFX komedi, TAPI menumpuk dengan Patrick di beat yang sama (risiko mengotori mix yang sudah Boss-approve); `mobil-dewa` SFX suara Windah ("wow beautiful" dll) — isi tidak cocok untuk momen ini.

**Keputusan:** v2 = SFX Patrick saja (yang sudah Boss-approve di Remotion v2). **BGM butuh keputusan Sye/Boss — opsi:**
- (a) Unduh BGM chill/komedi yang cocok (mis. Kevin MacLeod "Carefree"/"Monkeys Spinning Monkeys" atau sejenis — butuh pilih + unduh, ~5–10 mnt), lalu mix ulang audio-only (video tetap stream-copy).
- (b) Setujui v2 SFX-only ini sebagai final (Patrick saja sudah mengangkat momen; BGM berisiko menutupi dialog).
- (c) Tambah record scratch di beat "bug." pertama sebagai SFX kedua (tanpa BGM).

**Efek visual:** TIDAK ditambahkan — butuh render ulang video (melanggar aturan 2 + merusak perbandingan trial). Bila Boss mau efek visual (zoom ekstra, shake, dsb), itu render baru HyperFrames ~32 mnt.

## Waktu v2 (audio-only)

Mix ~2 mnt · loudnorm ~1 mnt · ukur offset ~1 mnt · kompensasi ~2 mnt · gerbang audio ~2 mnt · preview 480p ~3 mnt → **total ~12 mnt** (tanpa render ulang — bukti aturan 2 bekerja).

## Jejak file

- `work/v2_mix.mp4`, `work/v2_norm.mp4`, `out/bugatti12_hf_final_v2.mp4`, `out/preview_480p_v2.mp4`
- `work/sfx_patrick.mp3` (copy Patrick, md5 cocok dengan sumber Remotion v2)
- v1 final TETAP UTUH sebagai fallback (`out/bugatti12_hf_final.mp4`, md5 `6768c31e…`).
- **JANGAN upload, JANGAN simpan Drive** — preview v2 dinilai Boss dulu (chat Remotion).

# ClipVid audit gates — Fase 2

Suite tes otomatis untuk 10 gerbang audit Motion Klip + 1 gerbang regresi
baru (lubang-hitam dissolve). Port dari skrip gerbang Fase 1
(`fase1-prototype/work/gate_*.py`) — logika pengukuran TIDAK diubah,
hanya dipindah ke modul + digerakkan oleh spec JSON per klip.

## Jalan (satu perintah)

```bash
bash run_gates.sh --spec specs/nyolong_f1.json
# atau langsung:
python3 run_gates.py --spec specs/nyolong_f1.json [--gates G1,G2,G3] [--out results/...]
```

Exit 0 bila semua gerbang PASS, 1 bila ada yang FAIL. Hasil:
`results/<spec>-<waktu>/gates_report.json` + `gates_report.md`
(frame probe di `results/.../frames/`).

## Gerbang

| # | Nama | Metode (warisan Fase 1) | Kriteria PASS |
|---|---|---|---|
| G1 | SFX sync | Korelasi template + dekomposisi (mix − dialog-only) | 11/11 SFX: template r > 0,3 ATAU decomp peak/baseline ≥ 1,25× |
| G2 | BGM + ducking | Gain BGM/0,5 dtk + BGM-band gap/voice | Ducking dinamis > 1,15× dan diff gap/voice > 1 |
| G3 | Loudnorm | ffmpeg ebur128 (BS.1770) | −14 ± 0,5 LUFS, TP ≤ −1 dBTP (loudnorm = bukti silang) |
| G4 | Dominance + A/V | Onset kata pertama + xcorr dialog @ lag 0 | Onset dalam tol spec; corr ≥ 0,9 |
| G5 | Word audit | Onset max-rise vs timing VTT | ≥ min_count kata dalam ±3f (band v5) |
| G6 | CUT COUNT | blackdetect default (`d=0.1`, `-an`) | 0 segmen hitam |
| G6b | Regresi lubang-hitam | Luma crop gameplay tiap frame di jendela dissolve | Tidak ada frame < ambang di [B−30, B+30] |
| G7 | Frame identity | Nearest-probe vs VOD (+ penengah referensi) | mean\|diff\| < 12, atau penengah-ref lolos |
| G8 | VFX presence | Pixel check di frame final asli | 8/8 (sticker, cash-pop, badge, flash) |
| G9 | Eye-check | Probe angka + contact sheet | Probe lolos; **mata manusia tetap wajib** |
| G10 | Outro residue | Biru outro di band bawah | 0 sebelum outro_start, ADA sesudahnya |

## Menambah klip baru

Salin `specs/nyolong_f1.json` → `specs/<klip>.json`, isi semua field
dari pengukuran klip itu (SFX, BGM, segmen, VFX, probe, outro). Jangan
tebak angka — ambil dari words.js / VTT asli / frame render. Satu
spec = satu klip; suite tidak meng-hardcode apa pun tentang Nyolong
di luar spec.

## Regresi lubang-hitam (G6b)

Kasus asal: LAPORAN_FASE1 §6.3 (render #3, f500 hitam total di batas
S2/S3). Fixture negatif `fixtures/nyolong_blackhole_f472_502.mp4`
(render final Fase 1 + frame 472–502 dihitamkan, sintetis — file
render #3 asli sudah tidak ada di disk). Verifikasi:

```bash
python3 run_gates.py --spec specs/nyolong_blackhole_fixture.json --gates G6b
# HARUS FAIL (G6b menangkap lubang hitam)
```

## Yang belum otomatis (jujur)

- **G9 eye-check**: probe angka + contact sheet otomatis, tapi verdict
  akhir tetap mata manusia (12 frame wajib dilihat). Suite menandai
  `eye_check_human_required: true` di JSON.
- **G1**: env-r > 0,3 tidak dipakai sebagai syarat (bentuk envelope
  template vs diff tidak cocok untuk burst pendek — kesimpulan Fase 1);
  bukti yang dipakai = peak/baseline dekomposisi.
- **G3**: loudnorm single-pass dilaporkan sebagai bukti silang saja
  (Fase 0: ia bisa outlier).
- **G7**: probe bisa gagal karena sticker menutupi crop — penengah
  referensi (F1-vs-v5) yang menentukan, sesuai audit manual Fase 1.
- Suite ini Python + ffmpeg (numpy/scipy/Pillow). Port Rust-native
  (`cargo test`) adalah opsi Fase 3, bukan syarat gerbang Fase 2.

## Catatan performa

Frame VOD diekstrak sekali + dipakai ulang (cache di `frames/`,
prefix `src_`); frame render selalu diekstrak ulang. Jangan jalankan
dua run gates / render bersamaan di CPU yang sama. Satu run penuh
Nyolong ≈ 2–4 menit di VM ini.

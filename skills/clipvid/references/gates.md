# Audit gerbang ClipVid — cara pakai suite (native Rust)

Suite: **`clip gates`** — 11 gerbang (10 + regresi G6b) native di Rust
(`crates/clipvid-gates/`), digerakkan spec JSON per klip. Jalur Python
(`fase2-gates/run_gates.py`) hanya FALLBACK bila binary native tidak
tersedia — logika pengukurannya sama, angka harus IDENTIK (keputusan
Boss 5 Des 13:32 WIB: "usahakan sama persis"). Paritas native vs Python
terbukti: Nenek 102/102, Nyolong 11/11 (laporan `work/parity/`).

## Menjalankan suite (PRIMARY)

```bash
./target/release/clip gates --spec fase5e/<klip>_5e.json \
    --out work/parity/gates_<klip>_ws \
    --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10
# Exit 0 = 11/11 PASS; exit 1 = ada FAIL. Hasil: <out>/gates_report.json
# + gates_report.md (frame probe di <out>/frames/).
# Satu run penuh Nyolong ≈ 60–90 dtk (frame VOD di-cache).
```

Fallback Python (hanya bila binary native tidak tersedia):

```bash
cd fase2-gates
python3 run_gates.py --spec specs/<klip>.json [--gates G1,G2,G3] [--out results/...]
# atau: bash run_gates.sh --spec specs/<klip>.json
```

Gates spec per klip WAJIB punya field `render` → path file mp4 yang
diaudit (contoh: `fase5e/nyolong_5e.json` → `fase5e/out/nyolong_5e.mp4`).
Spec clip render (`fase5e/work/*_clip.json`) TIDAK punya field `render`
— jangan pakai itu untuk gates.

## Menulis gates spec klip baru

Salin `fase2-gates/specs/nyolong_f1.json` → `specs/<klip>.json`, isi SEMUA
field dari pengukuran klip itu. Jangan tebak angka — ambil dari words.js /
VTT asli / template SFX/BGM / frame render. Satu spec = satu klip; suite
tidak meng-hardcode apa pun tentang Nyolong di luar spec.

Field yang berasal dari `clip.json` (cek konsistensi dulu!):

```bash
python3 tools/check_spec_consistency.py \
    --clip <klip>/clip.json --gates ../../fase2-gates/specs/<klip>.json
```

Yang dicek: total_frames, segmen (boundary + vod_window_start), SFX
(file + frame), BGM (file + start), VFX (posisi + frame), dissolve
boundaries, outro_start, words file.

Field yang HANYA ada di gates spec (data audit, ukur sendiri):

| Field | Dari mana |
|---|---|
| `sfx[].band/dur/kind` | Pita SFX (diukur dari template: ka-ching 2000–8000, sub-bass 30–120, dst.); `kind: wav` (korelasi langsung) vs `env` (hanya dekomposisi — untuk SFX yang tenggelam di bawah dialog+BGM) |
| `sfx_decomp_min_peak_baseline` | 1.25 (kalibrasi Fase 1) |
| `bgm[].band/dur/template` | Template BGM dari file asli; band 200–4000 Hz |
| `ducking.gap_seconds/gap_frames` | Gap dialog terlebar (Nyolong: 2.18–5.6 dtk, frame 150–300) |
| `dominance[]` | Kata pertama tiap boundary + toleransi (dari words.js) |
| `dominance_corr_windows_frames` | Jendela dialog-padat BEBAS SFX (Nyolong: [0,120]+[336,452]) — JANGAN pakai jendela yang didominasi SFX (ka-ching/scratch tidak ada di RAW → korelasi 0.19–0.38) |
| `probes.crop_final/crop_src` | Crop probe G7 (hindari area sticker/overlay!) + `resize` |
| `eye_check.frames` | 12 frame kunci (lihat G9) |
| `outro.frames` | Frame cek biru outro (JANGAN 780 — fade-in outro, v5 f780 juga 0.000) |
| `dissolve.min_game_luma` | **KALIBRASI PER KLIP — lihat G6b di bawah** |

## Gerbang (kriteria PASS — ambang TIDAK BOLEH dilonggarkan)

| # | Nama | Metode | PASS |
|---|---|---|---|
| G1 | SFX sync | Korelasi template + dekomposisi (mix − dialog-only) | 11/11: template r > 0.3 ATAU decomp peak/baseline ≥ 1.25x |
| G2 | BGM + ducking | Gain BGM/0.5 dtk + BGM-band gap/voice | Ducking dinamis > 1.15x dan diff gap/voice > 1 |
| G3 | Loudnorm | ffmpeg ebur128 (BS.1770) | -14 ± 0.5 LUFS, TP ≤ -1 dBTP (loudnorm = bukti silang saja — bisa outlier, Fase 0: -12.68) |
| G4 | Dominance + A/V | Onset kata pertama + xcorr dialog @ lag 0 | Onset dalam tol spec; corr ≥ 0.9 (jendela dialog-padat bebas SFX!) |
| G5 | Word audit | Onset max-rise vs timing VTT | ≥ min_count kata dalam ±3f (band v5) |
| G6 | CUT COUNT | blackdetect default (`d=0.1`, `-an`) | 0 segmen hitam |
| G6b | Regresi lubang-hitam | Luma crop gameplay tiap frame di jendela dissolve | Tidak ada frame < ambang di [B−30, B+30] |
| G7 | Frame identity | Nearest-probe vs VOD (+ arbiter vs_ref — lihat di bawah) | mean\|diff\| < 12, atau arbiter vs_ref lolos |
| G8 | VFX presence | Pixel check di frame final asli | 8/8 (sticker, cash-pop, badge, flash) |
| G9 | Eye-check | Probe angka + contact sheet | Probe lolos; **mata manusia tetap wajib** |
| G10 | Outro residue | Biru outro di band bawah | 0 sebelum outro_start, ADA sesudahnya |

## Margin band (roadmap §10)

Tiap gerbang yang lolos juga melaporkan `margin` (jarak relatif dari
ambang) + `margin_band` di `gates_report.json`:

- **aman**: margin > 5%
- **waspada**: margin 2–5%
- **kritis**: margin < 2%

Ringkasan CLI mencetak `11/11 PASS, N kritis (G4, ...)` dan
`gates_report.md` punya kolom Margin. Gerbang kritis = lolos TAPI tanpa
sisa — periksa mata sebelum final. `G6` (biner: ada/tidak ada segmen
hitam) tidak punya margin, hanya band. Nilai yang tercatat (6 Des 2026,
binary workspace): G4 Nenek 0,0152 kritis, G4 Nyolong 0,0 kritis
(kedua cek onset Nyolong duduk TEPAT di batas toleransi), G1 Nyolong
0,0925 aman. Margin dihitung dari nilai internal tak-terbulatkan;
`margin`/`margin_band` adalah metadata turunan — perbandingan laporan
(`compare_reports.py` / `strip_volatile`) membuang keduanya dan hanya
membandingkan pengukuran.

## G7 — arbiter vs_ref adalah ATURAN RESMI (bukan pengecualian)

Per probe, gerbang memakai margin TERBAIK dari dua jalur:

1. **Direct**: frame render vs VOD (`mean|diff|` crop probe < 12).
2. **Arbiter vs_ref**: frame render vs **render referensi yang sudah
   terbukti benar** (render produksi fase5e dari spec yang sama).

Probe lolos bila SALAH SATU jalur lolos; margin probe =
`max(margin_direct, margin_arbiter)`; margin gerbang = min atas semua
probe. Ini ATURAN, bukan pengecualian darurat: crop probe bisa tertutup
sticker/overlay (probe gagal padahal frame-nya benar), sementara
perbandingan terhadap render referensi membuktikan frame itu identik
dengan hasil yang sudah divalidasi. Syarat arbiter: file `vs_ref` HARUS
render produksi dari spec yang sama (bukan render lain / bukan tebakan).
Preseden: G7 Nyolong 12,02 vs ambang 12 — lolos melalui arbiter.

## G6b — kalibrasi ambang (PENTING, jangan copy-paste)

`min_game_luma = 12` di Nyolong margin-nya TIPIS: frame legit tergelap di
jendela dissolve (f444) = 12.80 vs ambang 12 (margin 0.80). Frame
lubang-hitam = 0.0 — jurangnya besar, tapi klip dengan scene lebih gelap
WAJIB kalibrasi ulang:

1. Render klip, ekstrak frame di tiap jendela dissolve [B−30, B+30].
2. Ukur luma crop gameplay tiap frame (skrip gates: `blackhole_gate.py`).
3. Tetapkan `min_game_luma` di TENGAH antara frame legit tergelap dan 0
   (Nyolong: 12.80 → ambang 12; bila frame legit tergelap 6, ambang 3).
4. Verifikasi fixture negatif tetap FAIL: render final + frame dissolve
   dihitamkan harus gagal G6b (lihat `fixtures/` + README Fase 2).

## Yang belum otomatis (jujur)

- **G9 eye-check**: probe angka + contact sheet otomatis, verdict akhir
  tetap mata manusia (12 frame wajib dilihat). Suite menandai
  `eye_check_human_required: true`.
- **G1**: env-r > 0.3 tidak dipakai sebagai syarat (envelope template vs
  diff tidak cocok untuk burst pendek); bukti = peak/baseline dekomposisi.
- **G7**: probe bisa gagal karena sticker menutupi crop — arbiter vs_ref
  (aturan resmi di atas) yang menentukan.
- **Gerbang KO belum ada sebagai gerbang terpisah** — Nyolong tidak punya
  KO. Klip ber-KO butuh gerbang KO sendiri di spec-nya (KO SFX terdengar
  + di frame badan kena tanah).

# Paritas gerbang — workspace `clip` vs baseline fase5e

Tanggal: 6 Des 2026 ~22:52 WIB (15:52 UTC). Binary workspace:
`target/release/clip` md5 `a35f5581a13645e7b65c66b318ad09c5`
(setelah fix E0308 + build #6 hijau; `cargo test --release` #7 EXIT 0,
135 passed + 1 ignored).

Perintah (keduanya native semua 11 gerbang):
`clip gates --spec fase5e/<nama>_5e.json --out work/parity/gates_<nama>_ws
--gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10`

## Hasil

| Klip | Verdict ws | Render md5 ws | Render md5 5e | Waktu |
|------|------------|---------------|---------------|-------|
| Nyolong | PASS 11/11 | `16e642ee29adb5120ac018e8b92c53da` | sama persis | 58,1 dtk |
| Nenek v2 | PASS 11/11 | `e9df84bf66e8c0dda8d82a39f9b2377f` | sama persis | 30,0 dtk |

Ringkasan per gerbang IDENTIK di kedua klip (status, summary, semua angka
evidence). Log: `~/workspace/tools/gates-nyolong-ws.log`,
`~/workspace/tools/gates-nenek-ws.log`.
Laporan: `work/parity/gates_nyolong_ws/gates_report.json`,
`work/parity/gates_nenek_ws/gates_report.json`.
Pembanding kanonik: `work/parity/compare_reports.py`
(replika `reports_match` di `crates/clipvid-cli/src/wrapper.rs`:
buang `elapsed_s` rekursif + normalisasi nama outdir).

## Perbedaan kanonik (bukan perbedaan pengukuran)

`compare_reports.py` memberi COMPARE_EXIT=1 di kedua klip, dengan
penyebab yang sama dan sudah dianalisis per-field:

1. **G9 `evidence.frames` — nama file saja.** Workspace (native,
   ekstraksi gabungan): `frames/all_0001.png, all_0010.png, ...`
   (nomor = nomor frame global). Baseline 5e: `frames/eye_0001.png,
   eye_0002.png, ...` (penomoran sekuensial per-gerbang, jalur lama).
   `checks` G9 IDENTIK (12/12 probe, angka sama), summary identik,
   status PASS. Yang beda hanya nama file bukti — isi probe sama.
   Memaksa nama `eye_` di native runner berarti membohongi evidence
   (file itu tidak ada di disk) — TIDAK dilakukan.
2. **G1 Nyolong, check "WOMP WOMP" — `decomp_peak` 0,2735 vs 0,2736.**
   Satu digit terakhir (pembulatan float 1e-4). `ok: true`,
   `template_r`, `lag`, `via` sama; evidence G1 identik. Tidak
   memengaruhi verdict apa pun. (Nenek: G1 identik penuh.)

## Kesimpulan

Paritas gerbang TERPENUHI secara pengukuran: 11/11 PASS di kedua klip,
render md5 identik dengan referensi 5e, semua ringkasan + angka evidence
sama kecuali 1 nilai pembulatan float (1e-4) dan penamaan file evidence
G9. `reports_match` ketat memberi false hanya karena 2 hal kosmetik
di atas — dicatat di sini, bukan disembunyikan.

## Margin band — verifikasi ulang dengan binary baru (6 Des 2026 ~00:05 WIB)

Binary workspace baru `target/release/clip` md5
`90752969bd66bbda2c5e4b05d2e3a8ff` (setelah perbaikan warning `tpl_margin`
+ margin band). Gates diulang ke direktori baru `gates_<nama>_ws_v2`
(laporan parity v1 di `gates_<nama>_ws/` TIDAK disentuh):

- Nyolong: `clip gates --spec fase5e/nyolong_5e.json --out work/parity/gates_nyolong_ws_v2 --gates-native G1,G2,G3,G4,G5,G6,G6b,G7,G8,G9,G10` → **11/11 PASS, 1 kritis (G4)**, 65,5 dtk, render md5 `16e642ee…` (sama dengan 5e).
- Nenek v2: spec `fase5e/nenek_v2_5e.json` → **11/11 PASS, 1 kritis (G4)**, 30,9 dtk, render md5 `e9df84bf…` (sama dengan 5e).
- Log: `~/workspace/tools/gates-v2-margin.log`.

### Margin per gerbang (v2)

| Gerbang | Nyolong | Nenek v2 |
|---|---|---|
| G1 | 0,0925 aman | 2,9954 aman |
| G2 | 0,5905 aman | 1,7864 aman |
| G3 | 0,4 aman | 1,0 aman |
| G4 | **0,0 kritis** | **0,0152 kritis** |
| G5 | 0,2 aman | 0,3043 aman |
| G6 | — (biner) aman | — (biner) aman |
| G6b | 0,0722 aman | 20,25 aman |
| G7 | 0,3106 aman | 0,8274 aman |
| G8 | 1,9601 aman | 2,2398 aman |
| G9 | 1,0428 aman | 6,195 aman |
| G10 | 1,0 aman | 1,0 aman |

### Verifikasi angka kritis (bukan asumsi — dihitung ulang dari evidence laporan)

- **G4 Nyolong = 0,0 (BENAR).** Kedua cek onset penentu duduk TEPAT di
  batas toleransi: batas 452 `delta_frames 2 / tol_frames 2` dan batas 532
  `delta_frames -3 / tol_frames 3` → `(tol-|d|)/tol = 0` di keduanya.
  Gerbang lolos tapi TANPA sisa — inilah tepatnya yang harus ditandai
  kritis. Cek ketiga (korelasi broadband 0,976 vs min 0,9) memberi 0,0844.
- **G1 Nyolong = 0,0925 (BENAR).** SFX terlemah adalah Faaah #3/#5:
  `decomp_peak_baseline` internal ≈ 1,3656 vs ambang 1,25 →
  `(1,3656-1,25)/1,25 = 0,0925`. Laporan menampilkan 1,37 (pembulatan 2dp);
  margin dihitung dari nilai internal tak-terbulatkan. (Angka 1,26–1,27 di
  tabel audit §10 merujuk kuantitas lain/versi lama — bukan nilai ini.)
- **G4 Nenek = 0,0152 (BENAR).** Sesuai tabel audit (0,914/0,9 → 0,0156);
  selisih 0,0004 karena nilai internal 0,9137, bukan 0,914 bulat.

### Margin = metadata murni, pengukuran tidak berubah

`compare_reports.py` (strip `margin`/`margin_band`, baris 18–19) memberi
**IDENTIK, exit 0** untuk kedua klip (v2 vs v1). Ringkasan CLI kini mencetak
`11/11 PASS, 1 kritis (G4)`. Aturan strip yang sama berlaku di
`crates/clipvid-cli/src/wrapper.rs::strip_volatile`.

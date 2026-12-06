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

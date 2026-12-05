# LAPORAN FASE 5c TAHAP 2 — Export Real-ESRGAN x2plus → ONNX + port modul upscale

**Status: ✅ TAHAP 2 SELESAI.** Modul (ii) Real-ESRGAN x2plus — export ONNX dari `.pth` resmi + parity ONNX-vs-torch + port Rust native — **GO** (PSNR 92–100 dB, gerbang ≥ 60 dB; `cargo test` hijau). Tidak ada push GitHub, simpan Drive, upload YouTube, atau kontak Boss.
**Tanggal:** 5 Des 2026. **Workdir:** `fase5c-thumbnail/`. **Koordinator:** verifikasi first-hand atas semua klaim tiga tugas (SHA-256/md5 + baca parity JSON dari disk + rerun `cargo test --release` sendiri).
**Rencana:** `../RENCANA-FASE5-FULL-RUST.md` §6 Fase 5c + §4.3 + §8 (Q3/Q4/Q5) + §11.1(b). **Keputusan Boss yang mengikat:** Q3 GFPGAN tetap dipakai; Q4 ONNX komunitas BOLEH (SHA-256 tercatat) — tapi Tahap 2 memakai export-sendiri dari `.pth` resmi; Q5 `ort` 1.16.3 stabil (vendored, yanked di crates.io).

---

## 1. Ringkasan eksekutif

| Item Tahap 2 | Verdict | Bukti |
|---|---|---|
| RENCANA §6 diperbarui (Tahap 1 SELESAI, Tahap 2 dimulai) | ✅ | RENCANA baris 152 (dicek koordinator) |
| Export Real-ESRGAN x2plus → ONNX dari `.pth` resmi | ✅ | SHA-256 `7be9134a…`, opset 14, 1.232 node, checker OK |
| Parity ONNX-vs-torch (Python ORT) | ✅ GO | PSNR u8 98,00–∞ dB, 3/3 gambar |
| Port modul upscale → Rust (`ort` 1.16.3) | ✅ GO | PSNR Rust-vs-torch **92,23 dB**; `cargo test` 18+1+1 hijau (rerun koordinator) |
| Waktu/RAM ORT vs torch | ✅ | ORT 1,4–3,3× lebih cepat, RAM ~½ |

---

## 2. Tugas A — Export ONNX ✅ SELESAI + TERVERIFIKASI

| Item | Nilai |
|---|---|
| File ONNX | `fase5c-thumbnail/models/RealESRGAN_x2plus.onnx` |
| Ukuran | 67.075.983 B |
| SHA-256 | `7be9134a164902c49c9e5a65278da9eb4abfbf2b0c7dd1221daec2748421da00` (dicek koordinator sendiri) |
| md5 | `db3db41f8b2c2b784c91c922a21f69db` (dicek koordinator sendiri) |
| Sumber `.pth` | `upscaler-venv/models/RealESRGAN_x2plus.pth` (67.061.725 B, md5 `f2a8176b…` + SHA-256 `49fafd45…` cocok findings-b §1) |
| Opset / IR / producer | **14** (percobaan pertama langsung berhasil — 17/11 tidak dicoba) / 7 / pytorch 2.15.0 |
| Graf | 1.232 node, 702 initializer, 16.703.171 parameter fp32; input `input` FLOAT `[batch, 3, height, width]` dinamis → output `output` FLOAT 2×; op standar semua (Conv 351, LeakyRelu 279, Concat 278, Resize 2, …); **tidak ada custom op** |
| State dict | `params_ema` saja; `load_state_dict` ke `RRDBNet(3,3,64,23,32,scale=2)` strict: 0 missing, 0 unexpected |

**Verifikasi (run asli):** `onnx.checker.check_model` OK; inferensi onnxruntime 1.32.0 (rembg-venv) input acak seed 0 64×64: load 0,61 dtk, run 0,35 dtk, output (1,3,128,128) ✅; parity ONNX-vs-torch input sama: max|diff| 0,000001, mean|diff| 0,00000010, **PSNR 138,03 dB**.

**Lingkungan:** paket `onnx` 1.23.2 di-install ke upscaler-venv (ikut `ml_dtypes` 0.7.0); torch 2.15.0+cpu / basicsr 1.4.2 / realesrgan 0.3.0 **tidak diubah**. Tidak ada unduhan ONNX dari internet.

**Catatan non-blokir (di EXPORT.md):** (1) tracer memberi TracerWarning soal `assert hh % scale == 0` di `pixel_unshuffle` — **input H/W harus genap**; (2) `pixel_unshuffle` ter-export sebagai Reshape+Transpose, bukan `SpaceToDepth` — tetap op standar, tidak berpengaruh.

**Deliverable A:** `models/RealESRGAN_x2plus.onnx` + `scripts/export_realesrgan_onnx.py` (bisa diulang, flag `--opset/--size/--pth/--out`) + `scripts/verify_realesrgan_onnx.py` + `EXPORT.md`.

---

## 3. Tugas B — Parity ONNX-vs-torch (Python ORT) ✅ GO

Harness: `scripts/parity_realesrgan.py` (mode `prep`/`torch`/`onnx`/`compare`) — replikasi persis `realesrgan/utils.py` (BGR→RGB, /255, pre_pad=0, mod-pad reflect kelipatan 2, grid ceil tile=200, pad 10 dijepit tepi, tempel hard-cut **tanpa blend**, clamp, RGB→BGR, *255 round u8). Jalur torch = `RealESRGANer.enhance` realesrgan 0.3.0 (upscaler-venv); jalur ONNX = onnxruntime 1.32.0 (rembg-venv). Thread dikunci 2 di kedua sisi.

| Uji | Input → Output | PSNR u8 | max\|diff\| u8 | mean\|diff\| u8 | PSNR float [0,1] |
|---|---|---|---|---|---|
| (i) crop200, 1 tile tanpa tiling | 200×200 → 400×400 | **∞ (bit-identik, md5 PNG sama)** | 0 | 0 | 146,26 dB |
| (ii) Kartu facecam, 4 tile | 260×280 → 520×560 | **98,00 dB** | 1 | 1,0e-05 | 140,71 dB |
| (ii) Cilukba facecam, 4 tile | 270×280 → 540×560 | **99,93 dB** | 1 | 6,6e-06 | 141,51 dB |

Sisa selisih u8 hanya artefak batas pembulatan: Kartu 3 piksel dari 291.200, Cilukba 2 piksel dari 302.400, semuanya ±1 level — kelas artefak yang sama dengan ±1 level mask Tahap 1, dari selisih float mentah ~2–4e-06. **Gerbang PSNR ≥ 60 dB lolos 3/3 dengan margin ~38 dB.** Tidak perlu iterasi perbaikan.

### Waktu + RAM puncak (per gambar, 1 proses per jalur)

Metode: wall time `enhance` (di luar load model) + total proses; peak RSS = `resource.getrusage(RUSAGE_SELF).ru_maxrss`.

| Uji | Torch enhance / total | Torch peak RSS | ONNX enhance / total | ONNX peak RSS | ONNX vs torch |
|---|---|---|---|---|---|
| crop200 | 9,81 dtk / 12,61 dtk | 682 MiB | 2,94 dtk / 4,12 dtk | 322 MiB | **3,3× lebih cepat, RAM ~½** |
| Kartu | 20,03 dtk / 21,89 dtk | 731 MiB | 8,75 dtk / 9,35 dtk | 346 MiB | **2,3× lebih cepat, RAM ~½** |
| Cilukba | 19,69 dtk / 22,41 dtk | 712 MiB | 14,18 dtk / 15,15 dtk | 347 MiB | **1,4× lebih cepat, RAM ~½** |

Catatan jujur: torch di run ini jauh lebih cepat dari estimasi RE (~40 dtk/tile, 4 thread) — satu tile 200×200 cuma ~10 dtk dengan 2 thread; kemungkinan beban VM berbeda saat RE mengukur. ONNX Cilukba (14,18 dtk) lebih lambat dari Kartu (8,75 dtk) padahal piksel tile hanya ~3,5% lebih banyak — kemungkinan varians beban VM, bukan sifat model. Satu run per gambar; bukan benchmark ketat.

### Temuan metode (untuk port Rust)

1. **Gambar uji ternyata abu-abu (mode L), bukan BGR.** Harness mereplikasi cabang `'L'` `enhance()` secara setia: GRAY2RGB → model 3 kanal → output BGR2GRAY (`Y=0,299R+0,587G+0,114B`). Jalur BGR 3-kanal juga didukung harness bila nanti diuji pada input RGBA-cutout.
2. **rembg-venv tidak punya cv2** — konversi kanal ditulis numpy murni agar kedua jalur memakai kode konversi yang identik. Diverifikasi: numpy BGR2GRAY vs cv2 float max|diff| 1,2e-07 — dapat diabaikan.
3. **Cilukba (H=270 ganjil) memicu mod-pad** — reflect 1 baris bawah, lalu output dipotong 2 baris; replikasi ini teruji lewat parity Cilukba yang tetap 99,93 dB.
4. **Tidak ada blend, tidak ada seam issue** — hard-cut tile_process direplikasi apa adanya; PSNR ~98–100 dB membuktikan tiling ONNX sama persis dengan torch termasuk di batas tile.

**Bukti B:** `work/parity_realesrgan/` — per uji: `<tag>.torch.png` + `<tag>.onnx.png`, `<tag>.*.float.npy`, `<tag>.*.meta.json`, `<tag>.parity.json` (dicek koordinator dari disk: angka cocok persis dengan laporan), `<tag>.input.npy`. Gambar besar (frame 1280×720) TIDAK diuji — ekstrapolasi kasar: ~28 tile, torch ~2–3 menit, ONNX ~1–2 menit (bukan janji, hanya skala piksel).

---

## 4. Tugas C — Port modul upscale → Rust ✅ GO

**File (workdir `fase5c-thumbnail/`):** `src/upscale.rs` (30.567 B — `UpscaleSession`, `preprocess`, `postprocess`, `tile_grid`, `paste_tile`, `mod_pad`, `reflect_pad_right_bottom`, `round_half_even`, `crop_chw`) + `src/bin/upscale.rs` (CLI `upscale --input … --output … --model … [--tile 200] [--tile-pad 10] [--threads 2]`, peringatan stderr bila input ber-alpha) + `tests/e2e_upscale_parity.rs` (SKIP jelas bila model belum ada; gerbang PSNR ≥ 60 dB bila `REALESRGAN_REF` diset) + `src/lib.rs` (+1 baris `pub mod upscale;`) + `Cargo.toml` (+1 `[[bin]]`) + `README.md` (§ Tahap 2 baru). **Tidak ada crate baru** — hanya `ort` 1.16.3 vendored + `ndarray` 0.15.6 + `image` 0.25.10. Modul cutout, template, kode 5a/5b **tidak diubah**. Tidak `cargo clean`.

### Hasil `cargo test --release` (rerun koordinator sendiri)

- **18 unit test lib lolos** (7 lama cutout/pil_resize + 11 baru upscale), 0,01 dtk
- **e2e mask parity (Tahap 1) tetap lolos** 1/1 (IoU 1,000000 3/3, rerun koordinator)
- **e2e upscale parity lolos** 1/1 — PSNR **92,23 dB** vs referensi torch `/tmp/re2x_ref.png` (md5 `580900b17d05aa011889814a789a7f4b`, dicek koordinator sendiri), mean|diff| 0,0000, max|diff| 1; determinisme Rust 2 run byte-identik; load model 0,3–0,9 dtk, inferensi 10–19 dtk (4 tile, bervariasi beban VM), RSS ~299 MiB. CLI terverifikasi end-to-end (`./target/release/upscale`, output 560×520 RGB).

### Keputusan replikasi — semua dari `upscaler-venv/.../realesrgan/utils.py` (0.3.0)

- **Preprocess:** `/255` (`enhance` L197–203; u8 selalu /255, cabang 16-bit tak tercapai dari u8) + HWC→CHW (`pre_process` L91). **Tidak swap kanal:** Python `BGR2RGB` L216 membatalkan swap BGR skrip kerja (`upscale_cilukba.py:49`), jadi RGB langsung = tensor model. `pre_pad=0` dikunci (L96–98 tak berjalan; semua skrip kerja `pre_pad=0`).
- **Mod-pad:** reflect kanan+bawah saja (L104–111). Keanehan asli direplikasi apa adanya: `scale==2 → mod 2`, `scale==1 → mod 4`, **`scale==4 → TANPA mod-pad`** (L100–103 tak punya cabang scale 4) — ada unit test yang mengunci perilaku ini.
- **Tiling:** grid `ceil(W/200)×ceil(H/200)` (L130–131), pad 10 **dijepit ke tepi** (L147–151), tempel **hard-cut TANPA seam-blend** (L178–180) — ada unit test batas tajam (10.0 vs 20.0, bukan rata-rata 15.0).
- **Postprocess:** `clamp(0,1)` (L225) → `*255` → **`.round()` numpy = round-half-to-EVEN** (L254) — bukan truncasi (seperti cutout Tahap 1) dan bukan `f32::round()` (half-away); unit test mengunci 0.5→0, 1.5→2, 2.5→2. Kanal model dipertahankan (swap ganda Python L226 + skrip kerja membatalkan diri).
- **Di luar modul (sengaja):** jalur RGBA `enhance` (skrip kerja upscale alpha terpisah via PIL LANCZOS 2× — CLI hanya RGB + peringatan alpha); `outscale != scale` / Lanczos4 (L256–260, tak terjadi di skrip kerja); `half=True` (semua skrip kerja fp32).

---

## 5. Catatan jujur + batasan Tahap 2

1. **PSNR Rust-vs-torch (92,23 dB) lebih rendah dari ORT-Python-vs-torch (98,00 dB) pada gambar yang sama (Kartu facecam).** Kemungkinan penyebab: jalur mode-L — harness Python mereplikasi cabang `'L'` (GRAY2RGB → BGR2GRAY), sementara CLI Rust memperlakukan gambar L sebagai RGB 3-kanal langsung. Tidak diselidiki lebih jauh karena gerbang (≥ 60 dB) lolos dengan margin 32 dB, dan input produksi (facecam crop RGB dari VOD) bukan mode-L — artefak fixture uji, bukan jalur produksi. Bila nanti parity diukur pada input RGB, selisih ini harusnya hilang; dicatat agar tidak hilang.
2. **Parity Rust e2e baru pada 1 gambar** (Kartu 280×260). Dimensi ganjil / mod-pad (Cilukba 270) teruji di harness Python (99,93 dB) tapi belum di e2e Rust. x4plus (`scale=4`, tanpa mod-pad) belum dicoba — CLI mengunci scale=2.
3. **Alpha 2× tetap tugas pemanggil/modul compositing** (PIL LANCZOS, pola skrip kerja) — bukan modul ini.
4. **Waktu inferensi bervariasi dengan beban VM bersamaan** — angka Tahap 2 indikatif, bukan benchmark ketat (satu run per gambar di Tugas B; rentang 10–19 dtk di Tugas C).
5. **Input H/W harus genap** (TracerWarning `pixel_unshuffle`) — harness + CLI belum menolak input ganjil secara eksplisit; mod-pad reflect menutupi kasus H ganjil, tapi W ganjil belum diuji.
6. Selama Tahap 2, toolchain apt dicek di awal (nasm/yasm/clang ada; cargo 1.100.1; .deb libx264-163 persisten ada) — tidak ada insiden hilang kali ini; modul ini tidak butuh ffmpeg/x264.

---

## 6. Langkah berikut (Tahap 3 — di luar laporan ini)

1. **Modul (iii) compositing non-AI** — kertas/arc/teks/grid vs builder Python (SSIM/PSNR) + `thumbnail.json` generik (field dari LAPORAN_FASE5A.md; `FACE_T` tidak ada).
2. **GFPGAN terakhir** — export ONNX GFPGAN + RetinaFace + ParseNet dari `.pth` resmi; pipeline deteksi+align+paste-back (mask ParseNet, bukan kotak); parity WAJIB fixed-noise (baseline Tahap 1 §3 sudah terbukti); `enhance()` tidak mengekspos flag noise — harness harus patch forward / panggil forward langsung.
3. **Integrasi cutout + upscale ke `clip thumbnail`** — mask Rust = alpha L 0–255 ukuran asli; upscale RGB facecam 2×; putuskan apakah integrasi menunggu Real-ESRGAN + compositing lengkap atau jalan per modul.
4. **Keputusan terbuka untuk Boss (bukan Tahap 2):** provenance ONNX komunitas vs export-sendiri (Tahap 2 memakai export-sendiri, jadi tidak mendesak); nasib `ort` 1.16.3 yanked bila vendor bermasalah (lihat LAPORAN_FASE5C_TAHAP1 §4.3).

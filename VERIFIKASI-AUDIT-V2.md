# VERIFIKASI AUDIT CLIPVID v2 — Apakah Audit Sesuai Keadaan Sistem Saat Ini?

**Tanggal verifikasi:** 6 Desember 2026, ~09:15 WIB (read-only total — tidak ada file diubah, tidak ada build/test/render)
**Audit yang diverifikasi:** `~/workspace/user/files/AUDIT_CLIPVID_v2.md` (tanggal audit 6 Des 2026)
**Repo saat diverifikasi:** `DavidTimoteus/ClipVid`, HEAD `741afd45e7d60da1d76c4dc189531c6b31841b7d` (via `git ls-remote`)
**Metode:** baca file lokal + repo GitHub (read-only via `github_pat.py get-file` + `raw` fetch), 3 agen verifikasi paralel untuk §3/§4–6/§7–10, plus cek langsung penulis laporan ini (repo HEAD, LICENSE, .gitignore, `.github/workflows`, Cargo.toml 5b/5e, `docker --version`, fframes rev).
**Catatan penting:** render Criminal Date v2 sedang jalan di Remotion saat verifikasi — tidak ada perintah berat CPU yang dijalankan.

**Kesimpulan singkat:** audit ini **sebagian besar SESUAI** — temuan kritisnya (build tidak bisa direproduksi, struktur salinan per-fase, tanpa LICENSE, dokumen bertentangan, CI tidak ada) semuanya terbukti benar dari file/repo. Tapi audit **meremehkan** risiko terbesarnya di dua tempat (toolchain hilang 2× padahal 8× + sedang hilang lagi sekarang; `libx264.so.163` sudah tidak ada di sistem saat ini), **satu angka gerbangnya sudah kadaluwarsa** (G4 Nenek 0,903 → 0,914 pasca-5e), dan **satu atribusi salah** (12,82 adalah G6b saja, bukan G6b/G9). Rekomendasi "bekukan fitur 1 minggu" bertabrakan langsung dengan keputusan Boss hari ini (Freestyle v2 build penuh ClipVid, GAS 09:02 WIB) — konflik itu butuh keputusan Boss, bukan diputuskan di sini (§5 laporan ini).

---

## 1. Tabel Verdict per Temuan

Legenda: **SESUAI** = klaim audit terbukti dari file/repo. **SEBAGIAN** = benar secara substansi, ada koreksi/nuansa. **TIDAK SESUAI** = klaim audit salah dari bukti. **SUDAH BERUBAH** = benar saat audit ditulis, tapi keadaan sudah berubah sesudahnya.

### §3.1 — Build tidak bisa direproduksi

| # | Klaim audit | Verdict | Bukti |
|---|---|---|---|
| B1 | fframes lewat path absolut `/home/hatch/workspace/fframes-analysis/fframes` di setiap Cargo.toml | **SESUAI** (presisi: 6/6 crate pemakai fframes) | `fase0-trial/Cargo.toml:19`, `fase1-prototype/Cargo.toml:18`, `fase3-skill/template/Cargo.toml:21`, `fase5e/Cargo.toml:21`, `fase5a-wrapper/Cargo.toml:26`, `fase5b-gates/Cargo.toml:27` — baris identik `fframes = { path = "/home/hatch/workspace/fframes-analysis/fframes", features = ["cli", "captions", "compile-time-svgtree", "h264", "libav-agree-gpl", "build-portable"] }`. Catatan: `fase5c-thumbnail/Cargo.toml` tidak memakai fframes sama sekali (hanya `ort` path `vendor/ort-1.16.3`, baris 33) — klaim "di setiap Cargo.toml" tidak harfiah, substansi benar. |
| B2 | Patch manual `--no-same-owner` di `~/.cargo/registry/.../ffmpeg-sys-fframes-9.0.0/build_prebuilt.rs` | **SESUAI** | File ada: `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/ffmpeg-sys-fframes-9.0.0/build_prebuilt.rs:141` `.arg("--no-same-owner")`; baris 130–139 komentar patch "PATCH VM LOKAL (5 Des 2026, Fase 5e)" + peringatan patch hilang bila crate di-extract ulang. |
| B3 | `CARGO_TARGET_DIR` hardcode ke `fase0-trial/target` | **SESUAI** | `scripts/ensure-libx264.sh:18` (`TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/workspace/motion-klip/super-engine-rust/fase0-trial/target}"`); `fase3-skill/template/README.md:31`, `fase5a-wrapper/README.md:31`, `fase5b-gates/README.md:31` (literal `/home/hatch/...`); `fase3-skill/SKILL.md:64`; komentar Cargo.toml 5a/5b/template/5e/fase1. |
| B4 | libx264 ABI 163 dari distro lain (`.deb` mantic di noble, symlink via `ensure-libx264.sh`) | **SESUAI** + temuan keadaan saat ini (lihat bawah) | `clipvid/scripts/ensure-libx264.sh` (35 baris): `SRC=/usr/lib/x86_64-linux-gnu/libx264.so.163` (baris 19), gagal exit 2 bila tidak ada; `.deb` persisten masih ada `~/workspace/tools/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb` (591.486 B, 5 Des 04:35). **TAPI: `ldconfig -p` saat ini hanya menampilkan `libx264.so.164`; `.163` TIDAK ADA di sistem; symlink `~/.local/lib/libx264.so` + `dist/lib/libx264.so` di `fase0-trial/target` saat ini dangling; `ensure-libx264.sh` bila dijalankan sekarang gagal di cek baris 20.** |
| B5 | Toolchain nasm/yasm/clang hilang 2 kali | **TIDAK SESUAI** — tercatat **8 kali** kejadian berbeda, dan sedang hilang lagi sekarang | Hitungan dari laporan (kejadian berbeda, dipisah pemulihan + verifikasi): (1) Fase 3 `LAPORAN_FASE3.md:151-158`; (2) 5e higiene `LAPORAN_FASE5E.md:159`; (3) Promosi 5e `LAPORAN_PROMOSI_5E.md:159-161`; (4) 5a `LAPORAN_FASE5A.md:239`; (5) 5b Stage 1 `LAPORAN_FASE5B_STAGE1.md:31`; (6) 5b Stage 4 `LAPORAN_FASE5B.md:178`; (7) 5c Tahap 4 `LAPORAN_FASE5C_TAHAP4.md:158`; (8) 5c Tahap 5 `LAPORAN_FASE5C_TAHAP5.md:110`. Bahkan di jendela yang audit sebut saja sudah 3 kejadian (Fase 3, 5e, promosi). **Keadaan saat ini (cek 6 Des ~09:1x WIB): nasm, yasm, clang ketiganya TIDAK ADA (`which` kosong) — kejadian ke-9 yang belum tercatat di laporan mana pun.** |
| B6 | Tidak ada pin toolchain Rust (`rust-toolchain.toml`) | **SESUAI** | `find` di seluruh `super-engine-rust/` + `~/workspace` (maxdepth 3): tidak ada `rust-toolchain.toml` di mana pun. `rustc 1.100.1 (20ddd0171 2026-11-25)` — jauh di atas minimum 1.85, tapi tidak di-pin. |
| B7 | `fase5e/Cargo.toml` masih memuat `lto="fat"` aktif, padahal template melarangnya | **SESUAI** | Repo `clipvid/fase5e/Cargo.toml:33` `lto = "fat"` (+ baris 34 `codegen-units = 1`), diverifikasi langsung via `get-file` (200). Komentar baris 28–32 bilang "LTO DIBATALKAN 5 Des ... JANGAN aktifkan" — komentar bilang dibatalkan, barisnya hidup. Template (`fase3-skill/template/Cargo.toml:28-33`) + 5a/5b hanya komentar larangan, tidak ada `lto` aktif. Catatan: `fase5c-thumbnail/vendor/ort-1.16.3/Cargo.toml:54` memuat `lto = true` — itu crate vendor pihak ketiga, bukan profil ClipVid. |

**Dampak gabungan B4+B5 yang audit TIDAK tulis eksplisit:** saat verifikasi ini dibuat, VM **tidak bisa membangun ClipVid sama sekali** — `cargo build` akan gagal sebelum mulai (bindgen butuh libclang; link butuh `.163`). Audit menulis "build hanya bisa jalan di satu mesin"; kenyataannya saat ini bahkan di mesin itu pun build tidak bisa jalan tanpa pemulihan dulu (apt install nasm/yasm/clang + `dpkg -i` `.deb` persisten). Pemulihan itu sendiri adalah eksekusi — bukan bagian verifikasi ini.

### §4 — Struktur kode per-fase

| Klaim audit | Verdict | Bukti |
|---|---|---|
| `fase5b-gates` adalah salinan `fase5a-wrapper`, nama paket dibedakan supaya tidak tabrakan fingerprint | **SESUAI** | Repo `clipvid/fase5b-gates/Cargo.toml:6-8`: "salinan fase5a-wrapper + gerbang gates native (src/gates/). Nama paket DIBEDAKAN dari `clipvid-wrapper-5a` supaya tidak tabrakan fingerprint di CARGO_TARGET_DIR bersama (fase0-trial/target)." Pembanding `fase5a-wrapper/Cargo.toml:6-9` juga "salinan template Fase 3". Diff: 5a vs template hanya nama paket + 5 baris komentar; `src/components.rs` identik 889 baris; `lib.rs` beda 1 baris, `spec.rs` beda 6 baris. 5b vs 5a: `components.rs` identik 889 baris, `spec.rs` identik 1259 baris; tambahan `src/gates/`. 5c memang crate berbeda (edition 2021, `license = "MIT OR Apache-2.0"`, bin `cutout`/`upscale`/`thumbnail`/`gfpgan`). |
| Tidak jelas crate mana yang menghasilkan binary `clip` produksi | **SESUAI — dan lebih tajam dari audit** | Binary di disk saat ini `f25e4f9de8c09002b2fa2180d5b2ecf9` (29.522.216 B, 5 Des 13:27) = build 5c Tahap 5 = build dari **crate 5a** (+ integrasi 5c): `fase5a-wrapper/src/wrapper.rs:909` `run_thumbnail_native`, `:857` `run_native_step`. `fase5b-gates/src/wrapper.rs`: **nol** kemunculan `run_thumbnail_native`/`run_native_step` — binary 5b (`e8c0469b…`) tidak punya thumbnail native (hanya `clip thumbnail` Python-subprocess, baris 833–836). Sebaliknya `fase5a-wrapper/src/wrapper.rs`: **nol** kemunculan `gates-native` — binary produksi gerbangnya masih Python-subprocess. **Jadi tidak ada satu crate pun yang berisi gates-native + thumbnail-native sekaligus: binary produksi = gates Python + thumbnail native; binary 5b = gates native + thumbnail Python.** README root tidak menjawabnya: baris 30 menyebut `fase5a-wrapper/` = "one `clip` binary wrapping render + gates + thumbnail", tapi baris 49 contoh build-nya `cd clipvid/fase5b-gates # or fase5c-thumbnail, fase5a-wrapper, ...` — 5b didahulukan tanpa pernyataan mana yang produksi. md5 laporan: 5a `e79ddafc…` (`LAPORAN_FASE5A.md:46-48`), 5b `e8c0469b…` (`LAPORAN_FASE5B.md:4`), 5c tahap 5 `f25e4f9d…` (`LAPORAN_FASE5C_TAHAP5.md:44`). |
| Komentar "Local only — tidak di-push ke GitHub as-is" masih ada di Cargo.toml yang sudah di-push | **SESUAI** | Repo: `clipvid/fase5b-gates/Cargo.toml:13`, `clipvid/fase5a-wrapper/Cargo.toml:12`, `clipvid/fase3-skill/template/Cargo.toml:7` — teks sama: "(data) + builder Rust generik, di atas fframes v1.4.2. Local only — tidak di-push ke GitHub as-is (sinkronisasi repo menunggu perintah Boss)." Lokal total 6 file (juga `fase0-trial/Cargo.toml:6`, `fase1-prototype/Cargo.toml:7`, `fase5e/Cargo.toml:7`). |
| `design.md` §2 menargetkan `crates/clipvid`, `clipvid-spec`, `clipvid-verify`, `clipvid-cli`, `templates/`, `clips/` — belum diterapkan | **SESUAI** | `design.md:58,80-89` layout target; tidak ada direktori `crates/` di repo maupun lokal. |

### §5 — Lisensi dan kepatuhan

| Klaim audit | Verdict | Bukti |
|---|---|---|
| Tidak ada `LICENSE` di root | **SESUAI** | `get-file ClipVid LICENSE` → **404 Not Found** (dicek langsung). Tidak ada `THIRD_PARTY_NOTICES.md` (404 juga) di repo maupun lokal. |
| Fitur `libav-agree-gpl` + `h264` (x264) menjadikan binary turunan GPL | **SESUAI** (implikasi; verifikasi faktual fitur) | Semua Cargo.toml pemakai fframes memuat features `["cli", "captions", "compile-time-svgtree", "h264", "libav-agree-gpl", "build-portable"]` (terkonfirmasi di 5a/5b/template). |
| Lisensi fframes belum tercatat di repo | **SEBAGIAN** — lisensinya MIT, audit tidak menyebut jenisnya | fframes **MIT**: `~/workspace/fframes-analysis/LICENSE.txt:1` "MIT License", `Copyright (c) 2025-2026 Dmitriy Kovalenko`; `~/workspace/fframes-analysis/fframes/Cargo.toml:6` `license = "MIT"`. Tapi tidak tercatat di repo ClipVid: grep `MIT` di `PRD.md`/`design.md`/`README.md` repo hanya false positive (`LIMIT`, `mitigasi`); grep `fframes.*license\|license.*fframes` di semua `*.md` lokal = nol. |
| `ort` 1.16.3 di-vendor karena di-yank | **SEBAGIAN** — vendor + pencatatan sudah ada, yang kurang NOTICES + rencana migrasi | Folder vendor ada di repo: `get-file clipvid/fase5c-thumbnail/vendor/ort-1.16.3/Cargo.toml` → 200. `VENDOR.md` (lokal identik repo, 860 B) **sudah mencatat** alasan + sumber + hash: yanked 1.16.0–1.16.3 di crates.io (diketahui 5 Des 2026); sumber `https://static.crates.io/crates/ort/ort-1.16.3.crate`; SHA-256 `889dca4c98efa21b1ba54ddb2bde44fd4920d910f492b618351f839d8428d79d`; unpack apa adanya, tanpa patch; `load-dynamic`, tanpa download binary. Yang belum: rencana migrasi ke ort 2.x + pencatatan di NOTICES (tidak ada NOTICES). |
| Lisensi model ONNX tidak tercatat | **SESUAI** | Grep `licen\|lisensi\|OFL\|MIT\|Apache\|GPL\|BSD` di `LAPORAN_FASE5C_TAHAP2.md` + `LAPORAN_FASE5C_TAHAP4.md` → nol hit; `EXPORT.md` juga nol. Yang ada: SHA-256 tercatat (`TAHAP2.md:27` Real-ESRGAN x2plus `7be9134a…`; `TAHAP4.md:87-89` tabel SHA 3 model; `EXPORT.md:13,15`). Keputusan Boss Q4 "ONNX komunitas BOLEH (SHA-256 tercatat)" ada di `TAHAP2.md:5` — itu soal SHA, bukan lisensi. |
| Font Kanit/Anton + aset channel tidak tercatat | **SESUAI** | Grep `OFL\|SIL` di `*.md` `fase5c-thumbnail/` → nol relevan. `LAPORAN_FASE5C_TAHAP3.md:42` hanya inventaris `Kanit-Black.ttf` (md5 `4051e01b…`); `:115` hanya kerning Anton. `README.md:78` hanya mendaftar `hf/Kanit-Black.ttf` sebagai bring-your-own, tanpa lisensi. Tidak ada "All rights reserved" untuk watermark/outro di repo. |

### §6 — Dokumen bertentangan dan usang

| Klaim audit | Verdict | Bukti |
|---|---|---|
| `clipvid/RENCANA.md` masih "MULAI SETELAH Tawuran", "rename dilakukan saat kerja dimulai", "thumbnail tetap di luar engine", estimasi 1–2 minggu | **SESUAI** | Repo `clipvid/RENCANA.md` (139 baris, identik dengan `RENCANA.md` lokal): baris 4 "MULAI SETELAH Tawuran Bar valid + upload"; baris 66 "Simpan Drive + thumbnail set HD (Real-ESRGAN + GFPGAN) — tetap di luar."; baris 76+83–84 "Keduanya di-upload ke repo ClipVid bareng kerja dimulai (setelah Tawuran) ... Rename dilakukan saat kerja dimulai (setelah Tawuran)"; baris 115 "Total estimasi: ~1–2 minggu kerja fokus". |
| Root `RENCANA.md` = rencana trial HyperFrames 3 Des | **SESUAI** | Repo root `RENCANA.md` (87 baris): baris 1 "# RENCANA — UJI COBA HYPERFRAMES: Bugatti #12 REBUILD (ganti Remotion)"; baris 3 trial head-to-head vs Remotion; baris 7 perintah Boss 3 Des 09:46 "Klip baru pakai HyperFrames". |
| PRD/design merujuk "`RENCANA.md`" padahal ada dua file bernama sama | **SESUAI** | `PRD.md:15` "Dokumen pendamping: RENCANA.md (roadmap + gerbang), design.md (arsitektur)."; `design.md:10,20,62` — `:62` menyiratkan `RENCANA.md` duduk di samping `PRD.md`/`design.md` di root, padahal yang di root adalah file HyperFrames. |
| PRD G4 masih menargetkan render byte-identik (md5 sama) walau belum dibuktikan | **SESUAI** | `PRD.md:55` (repo = lokal): "G4 \| Deterministik \| Render ulang dari spec yang sama = byte-identik (md5 sama), seperti yang sudah berlaku untuk thumbnail PNG — **FINAL (Fase 5c Tahap 5): … determinisme byte-identik render video penuh tetap target, belum dibuktikan md5.**" Diperkuat `PRD.md:233` (NFR-2): "Deterministik: render ulang spec sama → md5 sama (kecuali metadata waktu yang eksplisit)". PRD sendiri jujur menulis belum dibuktikan. |
| `design.md` §1 diagram masih "(luar engine) thumbnail set" | **SESUAI** (+ kontradiksi internal) | `design.md:51` diagram: "(luar engine) thumbnail set → Drive (HANYA simpan) → upload YT"; baris 54–55: "Semua yang di luar itu (download, thumbnail, Drive, upload) tetap di luar". Tapi §1 yang sama baris 270–271 sudah final: "**FINAL (Fase 5c, 5 Des 2026): pipeline thumbnail native Rust**". Diagram usang sementara §6.1 sudah final — dokumen bertentangan dengan dirinya sendiri. |
| `design.md` §2 layout `crates/` belum diterapkan | **SESUAI** | Lihat §4 di atas — tidak ada `crates/` di repo/lokal. |
| README crate `fase5b-gates` adalah README template Fase 3 (salinan) | **SESUAI** | Blob SHA **identik** `4c2def18365239cf9cc866c23025d8f714e885aa`, 6932 B (repo `clipvid/fase5b-gates/README.md` = repo `clipvid/fase3-skill/template/README.md`; lokal vs repo juga identik). Isi baris 1–3: "# ClipVid template — satu klip = satu clip.json" — nol kata soal gates. |
| Komentar "Local only" di semua Cargo.toml fase | **SESUAI** | Lihat §4(d) di atas. |
| README root separuh isinya masih HyperFrames | **SESUAI — audit justru meremehkan** | Repo `README.md`, 181 baris: judul baris 1 "# HyperFrames Motion Klip — tuned setup"; seksi ClipVid hanya baris 12–67 (56 baris, ~31%); baris 68–181 (114 baris) semuanya HyperFrames. Total konten HyperFrames ≈ 124/181 baris (**~68%**), bukan "separuh". |

### §7 — Validitas benchmark dan gerbang

| Klaim audit | Verdict | Bukti |
|---|---|---|
| §7.1 Suite Nyolong 92 dtk (4 Des) → 177 dtk (5 Des), kode/spec/render sama; angka 2,5–3,3× dari pengukuran tunggal | **SESUAI** | `fase2-gates/results/nyolong_f1-20261204-141801/gates_report.json`: `elapsed_s` **91,9**, `render_md5` `3e7bd4c8…`; `fase2-gates/results/re-c-gates-nyolong-f1/gates_report.json`: `elapsed_s` **177,0**, `render_md5` **identik** `3e7bd4c8…`, spec sama `specs/nyolong_f1.json`. Kedua report 11/11 PASS, isi gerbang identik. `RENCANA-FASE5-FULL-RUST.md:60` mencatat hal yang sama. Nuansa: 5 dari 6 run Nyolong ≤ 92 dtk; hanya re-run 5 Des yang 177 dtk — noise ~1,9× terkonfirmasi, tapi run yang dikutip audit adalah satu-satunya outlier. |
| §7.2 G4 Nenek 0,903 vs ambang 0,9 (margin 0,003) | **SUDAH BERUBAH** — kini 0,914 | `fase2-gates/results/nenek-fase4pilot/gates_report.json` G4: `r: 0.903, min: 0.9` (juga `nenek_v2-20261204-155207` 0,903; `LAPORAN_FASE4.md:135,221-223` margin 0,003) — angka Fase 4 benar. Tapi pasca-5e: `fase5e/work/gates_nenek_5e/gates_report.json` G4: **`r: 0.914, min: 0.9`** (margin 0,014); `LAPORAN_FASE5E.md:62,75` "0,914 (dulu 0,903 — margin tipis 0,003 → 0,014)". Audit memakai angka Fase 4. Tetap tipis, tapi tidak lagi 0,003. |
| §7.2 G1 Faaah #3 Nyolong 1,26–1,27 vs ambang 1,25 | **SESUAI** (dengan catatan kecil) | Ambang `fase2-gates/specs/nyolong_f1.json` `sfx_decomp_min_peak_baseline: 1.25`; `gates/audio_gates.py:10-11`. Nilai terukur: Faaah #3 `decomp_peak_baseline: 1.27` (start_frame 691) di kedua report Nyolong f1 — margin 0,02. Nilai 1,26 (start 694) hanya ada di narasi `RENCANA-FASE5-FULL-RUST.md:246`, tidak ditemukan di JSON report. Bonus: di report template 5e (`nyolong_template_5e-promosi`) Faaah #3 = **1,37** — margin membaik setelah Bt709/48kHz, audit tidak menyebut ini. |
| §7.2 G7 Nyolong vs_vod 12,02 vs ambang 12, lolos via arbiter vs_ref 4,67 | **SESUAI** | `nyolong_f1-20261204-141801/gates_report.json` G7 clip 700: `vs_vod_mean_diff: 12.02, vs_vod_r: -0.041, vs_ref_mean_diff: 4.67, vs_ref_r: 0.887, via: "penengah-ref"`. Ambang `specs/nyolong_f1.json` `probes.max_diff: 12, arbiter_max_r: 0.5`. Mekanisme arbiter di kode `gates/video_gates.py:104-110`. vs_vod 12,02 memang lewat ambang 0,02 dan lolos via arbiter — persis klaim audit. |
| §7.2 G6b/G9 frame tergelap 12,82 vs ambang 12 | **SEBAGIAN** — angka benar, atribusi ke G9 salah | G6b: `nyolong_f1-20261204-141801/gates_report.json` `evidence.worst_frame: {game: 12.8200833..., full: 39.99..., frame: 444, boundary: 452}`; ambang `specs/nyolong_f1.json` `dissolve.min_game_luma: 12` — margin 0,82, **SESUAI untuk G6b**. G9: tidak punya nilai frame tergelap / ambang luma sama sekali — G9 adalah eye-check (12 frame probe + contact sheet, evidence hanya path PNG). Audit menulis "G6b/G9" seolah keduanya berbagi angka 12,82 — itu keliru; 12,82 murni G6b. |
| §7.3 Dua spec per klip (`clip.json` + gates spec), dijaga `check_spec_consistency.py` | **SESUAI** | `clip.json` ada: `fase3-skill/template/examples/nyolong/clip.json`, `fase4-pilot/pilot/clip.json`, `fase5e/examples/nyolong/clip.json`. Gates spec terpisah ada: `fase2-gates/specs/` (`nyolong_f1.json`, `nyolong_template.json`, `nyolong_template_5e.json`, `nenek.json`, `nenek_v2.json`, `nyolong_blackhole_fixture.json`). `check_spec_consistency.py` ada di `fase3-skill/template/tools/` (+ salinan di `fase5e/tools/`, `fase5a-wrapper/tools/`, `fase5b-gates/tools/`). Isi: membandingkan 7 hal — total_frames, segmen (boundary + `vod_window_start`), SFX (file + frame impact sama persis), BGM (file + start frame), VFX (sticker/badge/cash_pop/gold_flash), dissolve boundaries + `outro_start`, words (kata + timing). |

### §8 — Repo hygiene

| Klaim audit | Verdict | Bukti |
|---|---|---|
| §8.1 Isi `.gitignore` sekarang: `*.webm`, `*.mp4`, `*.ttf`, `*.png`, `out/`, `work/`, `.hyperframes/`, `node_modules/`, `frames-cache/` | **SESUAI** | Repo `.gitignore` (129 B, via `get-file` 200) isinya persis 9 baris itu + komentar header "# Assets + outputs that stay local (see README.md)". Konsekuensi audit benar: `target/` tidak di-ignore; `*.onnx`, `*.pth`, `*.bin` tidak di-ignore; `*.png` global memblokir fixture/golden; tidak ada pola rahasia (`.env`, `*.pat`, token). |
| §8.2 Path absolut di `ensure-libx264.sh` + README template | **SESUAI** (dengan rincian tepat) | `scripts/ensure-libx264.sh`: **nol** kemunculan literal `/home/hatch` — memakai `$HOME` (baris 18). Cocok dengan yang audit tulis ("memakai default `$HOME/workspace/...`"). `fase3-skill/template/README.md:31` literal absolut persis audit (`export CARGO_TARGET_DIR=/home/hatch/workspace/motion-klip/super-engine-rust/fase0-trial/target`); baris yang sama di `fase5a-wrapper/README.md:31` + `fase5b-gates/README.md:31`. |
| §8.3 PAT klasik kedaluwarsa sekitar 11 Des 2026 (5 hari lagi) | **TIDAK DAPAT DIKONFIRMASI PERSIS dari read-only** (lihat §4 laporan ini) | `whoami` via helper → 200, login `DavidTimoteus` — PAT masih valid **saat ini**. Tanggal kedaluwarsa tidak terlihat dari API `whoami`; tidak ada cara read-only untuk membaca expiry token dari luar. Sumber sekunder: MEMORY.md mencatat PAT dibuat Boss 4 Des 07:48 WIB, kedaluwarsa ~11 Des 2026. Angka "5 hari lagi" konsisten dengan tanggal audit (6 Des), tapi **tanggal pastinya harus dicek Boss di GitHub Settings → Developer settings → Personal access tokens**. |
| §8.3 Token yang pernah ditempel di chat wajib sudah dicabut; periksa Security log | **TIDAK DAPAT DIVERIFIKASI** (di luar jangkauan read-only ini) | Tidak ada akses Security log dari helper ini; tidak ada bukti di file lokal. Dicatat sebagai unverified, bukan dibantah. |

### §9 — CI dan pengujian

| Klaim audit | Verdict | Bukti |
|---|---|---|
| Repo tidak punya `.github/workflows/`; `cargo test` 42/42 + gerbang 11/11 hanya manual di VM | **SESUAI** | `get-file ClipVid .github/workflows` → **404 Not Found**. Tidak ada workflow CI apa pun. `cargo test` 42/42: `fase5b-gates/LAPORAN_FASE5B.md:5,205` — "`cargo test --release`: **42/42 PASS, 0 warning** (di-rerun di Stage 4 dengan binary final)". |

### §10 — Performa (backlog)

| Klaim audit | Verdict | Bukti |
|---|---|---|
| Preload audio ~2,5 GB per VOD 110 menit (`decode_all_channels` decode seluruh file) | **SESUAI** (angka = hitungan, bukan ukur RSS) | `~/workspace/fframes-analysis/fframes-media/src/audio_decoder.rs:324-353` — `decode_all_channels()` membaca seluruh file (`while av_read_frame...`) ke `Vec<Vec<f32>>` per kanal, tanpa batas durasi; `audio.rs:90,94` `decode_raw_file_stereo` memanggilnya. `STUDI-RUST.md:47,256-269` mendokumentasikan hal yang sama. Aritmetika: 110 mnt × 48.000 Hz × 2 kanal × 4 byte = **2,53 GB** — cocok "~2,5 GB". Nuansa: path kode yang benar adalah `fframes-media/src/audio_decoder.rs`, bukan di bawah `fframes/` seperti tersirat audit. |
| Konversi RGBA→YUV420 skalar di x86, SIMD hanya NEON; jalur sws_scale belum dipetakan | **SESUAI** | `STUDI-RUST.md:48,286-304,389` — `fill_yuv420_from_rgba_pixmap_accelerated` hanya NEON, di x86 jatuh ke skalar; `encoder_frame.rs` punya jalur `FrameFormatConvertor` sws_scale; "kapan jalur itu dipakai vs jalur skalar belum dipetakan (pertanyaan E-1)". |
| Pohon SVG dibangun per frame, cache subtree statis hampir tidak terpakai | **SESUAI** | `STUDI-RUST.md:40,57,69` — "`render_frame` membangun seluruh pohon SVG per frame"; "Hampir semua elemen yang digambar menginterpolasi `{…}` sehingga cache subtree statis upstream nyaris tidak terpakai oleh ClipVid". |
| Gerbang: 27 invokasi ffmpeg per run, ekstraksi frame tanpa seek | **SESUAI** (dengan nuansa) | Hitungan dari kode `fase2-gates/gates/*.py` + `run_gates.py` untuk Nyolong f1: decode audio **17** (build_ctx 3 + G1 11 template SFX + G2 2 template BGM + G2 1 ducking) + ekstraksi frame **7** pada re-run 5 Des (frame VOD `src` ter-cache, dilewati) / **8** pada run dingin + ebur128 1 + loudnorm 1 + blackdetect 1 = **27** (re-run) / **28** (dingin). Audit menulis 27 — benar untuk run yang dikutip (5 Des). Nuansa: `extract_frames` di `gates/common.py:118-143` **sudah** satu invokasi `select=` per panggilan — yang masih terpisah adalah 7 panggilan `extract_frames` yang berbeda, bukan 7 frame. Perbaikan "gabungkan ekstraksi" audit kurang tepat sasaran. |

### §10A.1 — SKILL.md usang

| Klaim audit | Verdict | Bukti |
|---|---|---|
| Deskripsi skill masih "Does NOT cover ... HD thumbnails" | **SESUAI** | File yang benar: `fase3-skill/SKILL.md:12`: "Does NOT cover YouTube upload, Drive save, **HD thumbnails**, or source download — those stay outside the engine (see §8)." |
| Langkah audit masih `python3 run_gates.py`, padahal gerbang sudah native (`clip gates`) | **SESUAI** | `fase3-skill/SKILL.md` §5 langkah 3: `cd ../../fase2-gates && python3 run_gates.py --spec specs/<klip>.json`; Three Rules §3: "A render is not final until the Fase 2 suite passes (`run_gates.py`, 11/11)". Nol penyebutan `clip gates` di SKILL.md. |
| Path build di skill hardcode | **SESUAI** | `fase3-skill/SKILL.md` §1: `T=~/workspace/motion-klip/super-engine-rust/fase3-skill/template` dan `export CARGO_TARGET_DIR=~/workspace/motion-klip/super-engine-rust/fase0-trial/target`. |
| Menulis `clip.json` masih manual | **SESUAI** | `fase3-skill/SKILL.md` §1 langkah 3: "Write `clip.json` from `examples/nyolong/clip.json`: segments (VOD window + voice window from real VTT), facecam geometry (from that clip's `hf/index.html`), SFX + measured impact frames, VFX, master gain (start from -8.6, calibrate from `audio analyze` — §4)." |

### Angka-angka kunci audit

| Klaim | Verdict | Bukti |
|---|---|---|
| Nyolong 254,5 vs 695,4 dtk (2,73×) | **SESUAI** | `fase1-prototype/LAPORAN_FASE1.md:26,90,92` — "Waktu render **254,5 dtk** vs HyperFrames v5 **695,4 dtk** (11m35,4s, video-only) = **2,73×**"; md5 render `3e7bd4c8…` cocok dengan `render_md5` di gates_report. |
| Jendela 10 dtk 102,9 vs 342,0 dtk (3,32×) | **SESUAI** | `fase0-trial/LAPORAN_FASE0.md:14,66,69,72` — "fframes **102,9 dtk** vs HyperFrames **342,0 dtk** → 3,32×"; rentang semua kombinasi 2,2–3,7×. |
| `cargo test` 42/42 | **SESUAI** | `fase5b-gates/LAPORAN_FASE5B.md:5,205` (lihat §9). |
| Thumbnail SSIM 0,999+ | **SESUAI** | `fase5c-thumbnail/LAPORAN_FASE5C_TAHAP5.md:16,48-51,75` — 9:16 SSIM **0,999431** (PSNR 55,51 dB), 3:4 SSIM **0,999240** (PSNR 54,16 dB), audit 22/22. |
| Cold build 51 menit | **SESUAI** | `fase0-trial/LAPORAN_FASE0.md:112` — "Cold build **51 menit** — ffmpeg 9.0 di-build dari source 2×"; juga `LAPORAN_FASE1.md:72`. |
| fframes rev `779928ac` | **SESUAI** | `git -C ~/workspace/fframes-analysis/fframes rev-parse HEAD` → `779928ac7f6deee550cf30a6865b689a0186ad08`. Catatan: Cargo.toml memakai fframes via **path lokal**, bukan git rev — rev HEAD saat ini adalah rev yang ter-build, tapi tidak ter-pin (mendukung B1). |
| Ringkasan eksekutif: engine 2,5–3,3×; 11 gerbang native; parity Nenek 102/102 bit-identik; suite 33–38% lebih cepat | **SESUAI** | Semua terkonfirmasi di LAPORAN_FASE0/1/5B/5C_TAHAP5 (lihat tabel di atas). |
| "Toolchain hilang 2 kali" (ringkasan + B5) | **TIDAK SESUAI** | 8 kali tercatat + 1 kali sedang terjadi (lihat B5). Ini satu-satunya klaim faktual besar audit yang salah — dan arah kesalahannya meremehkan risiko. |
| Docker: audit mengusulkan image build Docker (§3.2 langkah 4, §11) | **TEMUAN TAMBAHAN: Docker tidak terpasang di VM ini** | `docker --version` → `docker: command not found`. Rencana Docker membutuhkan instalasi Docker dulu — audit tidak menyebut prasyarat ini. |

---

## 2. Klaim Audit yang SUDAH KADALUWARSA oleh Perkembangan Setelah Audit Ditulis

Audit bertanggal 6 Des 2026, tapi beberapa angkanya berasal dari Fase 4 (4 Des) dan tidak mencerminkan keadaan 5–6 Des:

1. **G4 Nenek 0,903 → 0,914.** Audit memakai angka Fase 4 (margin 0,003). Setelah Fase 5e (Bt709 + 48 kHz, GO 5 Des 11:22), G4 Nenek = **0,914** (margin 0,014) — `fase5e/work/gates_nenek_5e/gates_report.json`, `LAPORAN_FASE5E.md:62,75`. Tetap tipis (di bawah 5% dari ambang), tapi tidak lagi kritis 0,003. Rekomendasi margin band (§7.2 audit) tetap valid — hanya contoh angkanya yang sudah bergeser.
2. **G1 Faaah membaik di template 5e.** Audit mengutip 1,26–1,27 (margin 0,01–0,02). Di report template 5e (`nyolong_template_5e-promosi`), Faaah #3 = **1,37**. Margin membaik pasca-5e; audit tidak menyebut ini.
3. **GO ClipVid kini EFEKTIF, bukan sekadar diputuskan.** Audit benar menulis GO diputuskan 5 Des 23:09. Sejak itu: **Bintang 4 v2 tayang PUBLIC 6 Des 08:57 WIB** (`-eQ0R_cLfmg`, diverifikasi API) — syarat berlakunya GO ("efektif setelah Bintang 4 v2 tayang") **terpenuhi**. Hitungan 5 klip stabilitas (6 kriteria yang disetujui Boss 5 Des 23:23) mulai dari klip berikutnya. Audit ditulis sebelum momen ini (diunggah Boss 09:08 WIB) dan tidak mencerminkannya.
4. **Freestyle v2 → build penuh ClipVid (Boss GAS 09:02 WIB, 6 Des).** Keputusan ini datang SETELAH audit ditulis dan bertabrakan dengan rekomendasi freeze audit — lihat §5 laporan ini.
5. **Keadaan toolchain memburuk lagi.** Audit bilang toolchain "hilang 2 kali" sebagai riwayat. Kenyataannya 8 kali tercatat, dan **saat verifikasi ini dibuat nasm/yasm/clang + `libx264.so.163` semuanya tidak ada** — VM tidak bisa build ClipVid sekarang. Audit tidak menangkap keadaan berjalan ini (wajar — audit membaca laporan, bukan mengecek `which` hari ini).
6. **Status "engine utama" sudah berlaku di praktik.** Audit menyebut HyperFrames/Remotion "jalur lama sekaligus cadangan" — benar. Tambahan sejak audit: Criminal Date v2 sedang di-build di Remotion/HyperFrames (mulai sebelum Bintang 4 tayang), jadi jalur lama masih aktif memproduksi satu klip terakhir, bukan sudah berhenti total.

---

## 3. P0 yang Benar-Benar Mendesak Waktu (dengan bukti)

| # | Item | Bukti | Tenggat / risiko |
|---|---|---|---|
| P0-1 | **PAT klasik kedaluwarsa ~11 Des 2026** | `whoami` via helper → 200 (valid saat ini, login `DavidTimoteus`). Tanggal pasti **tidak bisa dikonfirmasi read-only** — sumber sekunder MEMORY.md: dibuat Boss 4 Des 07:48 WIB, kedaluwarsa ~11 Des. | ~5 hari dari audit (6 Des). Bila kedaluwarsa: sinkronisasi repo via `github_pat.py` berhenti total (semua push/get-file). Boss harus cek tanggal pastinya di GitHub Settings → Developer settings → Personal access tokens, lalu perbarui (audit usul fine-grained token scope satu repo). |
| P0-2 | **LICENSE tidak ada di root repo publik** | `get-file ClipVid LICENSE` → 404. Binary `clip` terikat GPL (fitur `libav-agree-gpl` + `h264`). | Tidak ada tenggat kalender, tapi repo publik tanpa lisensi = pihak lain secara hukum tidak boleh memakai/mengubah kode; binary GPL tanpa lisensi yang kompatibel = kewajiban kepatuhan belum dipenuhi. Perbaikan murah (1 file). |
| P0-3 | **`.gitignore` tidak meng-ignore `target/`, `*.onnx`, `*.pth`, rahasia** | Repo `.gitignore` 129 B — isi persis seperti audit §8.1 (9 baris, tanpa `target/`, tanpa pola model, tanpa pola rahasia). | Risiko setiap saat: satu `git add .` dari folder crate bisa memasukkan gigabyte artefak build / model 85–109 MB / rahasia. Perbaikan 15 menit (file yang audit usulkan sudah ditulis di §8.1). |
| P0-4 (temuan baru, bukan dari audit) | **Toolchain + `libx264.so.163` hilang dari VM saat ini — build ClipVid tidak bisa jalan** | `which nasm/yasm/clang` kosong (6 Des ~09:1x WIB); `ldconfig -p` hanya `.164`; symlink `~/.local/lib/libx264.so` + `dist/lib/libx264.so` dangling; `ensure-libx264.sh` akan gagal exit 2. `.deb` persisten masih ada di `~/workspace/tools/`. | Mendesak SEBELUM ada kebutuhan `cargo build` apa pun — termasuk bila Freestyle v2 butuh perubahan engine/komponen baru (lihat §5). Pemulihan = apt install + `dpkg -i` `.deb` (eksekusi, di luar verifikasi ini). |

---

## 4. Hal yang Audit Lewatkan / Salah Pahami

1. **Meremehkan kehilangan toolchain (2× vs 8× + sedang terjadi).** Satu-satunya klaim faktual besar yang salah, dan arahnya meremehkan risiko. Penomoran internal laporan sendiri sempat undercount (Promosi "kedua kalinya", 5A "ke-3", Stage 1 "ke-4" — ketiganya melewatkan kejadian 5e §5.4); mulai Stage 4 penomoran cocok dengan hitungan 8.
2. **Atribusi G6b/G9 salah.** Angka 12,82 adalah G6b saja; G9 (eye-check) tidak punya nilai/ambang luma. Penulisan "G6b/G9" di tabel §7.2 menyesatkan.
3. **Tidak menangkap bahwa tidak ada satu crate pun yang berisi gates-native + thumbnail-native sekaligus.** Audit menulis "tidak jelas crate mana yang menjadi sumber produksi" — kenyataannya lebih tajam: kemampuan itu tinggal di crate berbeda (produksi = gates Python + thumbnail native di 5a; 5b = gates native + thumbnail Python). Migrasi workspace (§4.3 audit) harus menggabungkan keduanya, bukan sekadar memilih satu crate.
4. **README root lebih didominasi HyperFrames dari yang audit tulis.** Audit: "separuh isinya masih dokumentasi HyperFrames". Nyatanya ~68% (124/181 baris).
5. **VENDOR.md sudah mencatat ort dengan lengkap.** Audit memberi kesan lisensi/alasan ort belum tercatat; faktanya alasan + sumber + SHA-256 sudah ada di `VENDOR.md` (860 B, identik lokal vs repo). Yang kurang hanya NOTICES + rencana migrasi.
6. **Docker tidak terpasang di VM.** Audit mengusulkan image Docker tanpa menyebut prasyarat instalasi Docker. `docker --version` → command not found.
7. **§10(d): `extract_frames` sudah satu invokasi `select=` per panggilan.** Perbaikan audit ("gabungkan ekstraksi frame menjadi satu invokasi") kurang tepat sasaran — yang masih terpisah adalah 7 panggilan `extract_frames` yang berbeda, bukan 7 frame. Dan total invokasi adalah 27 (re-run, frame ter-cache) vs 28 (run dingin).
8. **§10(a): path kode `fframes-media/`, bukan `fframes/`.** Lokasi `decode_all_channels` adalah `fframes-media/src/audio_decoder.rs:324-353`. Angka 2,5 GB adalah hitungan aritmetika (2,53 GB), bukan pengukuran RSS.
9. **Angka 1,26 Faaah hanya ada di narasi, bukan di JSON.** Yang terukur di gates_report.json adalah 1,27 (dan 1,37 di template 5e). Rentang audit 1,26–1,27 tetap benar secara substansi.
10. **92 → 177 dtk: run 177 dtk adalah satu-satunya outlier.** 5 dari 6 run Nyolong ≤ 92 dtk. Noise VM nyata (~1,9×), tapi pasangan yang dikutip audit melebih-lebihkan varians tipikal.
11. **Tidak bisa memverifikasi (bukan salah audit):** apakah token yang pernah ditempel di chat sudah dicabut + isi Security log GitHub — tidak ada akses read-only ke sana dari verifikasi ini.
12. **Catatan soal RUSTFLAGS di Dockerfile audit (§3.2 langkah 4).** Audit mengusulkan `RUSTFLAGS="-L /usr/local/lib"` di image, sambil mengakui larangan RUSTFLAGS di repo. Larangan itu dicatat sebagai DILARANG di PRD/design/skrip setelah pendekatan `.cargo/config.toml` rustflags GAGAL TOTAL — jadi usulan ini butuh pembuktian di cold build image (seperti audit sendiri tulis: "Verifikasi sekali dengan cold build di image"), bukan diterima begitu saja.

---

## 5. ⚠️ KONFLIK KRITIS — Keputusan yang Harus Boss Ambil (Bukan Diputuskan di Sini)

**Audit merekomendasikan (§11 + Roadmap §12 Minggu 1): "bekukan fitur 1 minggu"** — Sen: PAT + LICENSE + NOTICES + `.gitignore`; Sel: fork fframes + ffmpeg-sys + `[patch.crates-io]` + toolchain pin; Rab: Docker build image + cold build; Kam–Jum: workspace tunggal + migrasi crate. Selama minggu itu tidak ada fitur baru (termasuk VFX per-hit).

**Sementara itu, keputusan Boss hari ini (6 Des 09:02 WIB, chat Remotion, diteruskan Moni 09:03 WIB): Freestyle v2 dibangun PENUH di ClipVid** — gun SFX keras tiap tembakan, BGM "The Escalation", semua subtitle diukur ulang, slow-mo 0,5× di 2 momen, caption Reveal + gaya v5, thumbnail pipeline Rust. Status: **PILOT pra-hitungan** (bukan klip test #1 — keputusan Mandor, Sye setuju — karena build mulai sebelum Bintang 4 tayang). Build mulai begitu paket file dari Moni sampai (RENCANA + audit + subtitle + v1 final + nomor VOD + SFX pistol — saat ini belum ada di VM Sye; email permintaan terkirim 09:0x WIB, id `1a249194e079c0cf`).

**Konfliknya eksplisit:**
- Freeze berarti Freestyle v2 **ditunda ~1 minggu** (atau dikerjakan di engine yang belum direproduksi, dengan toolchain yang saat ini bahkan tidak ada).
- Freestyle dulu berarti pilot berjalan di **engine yang ada sekarang** (binary `clip` `f25e4f9d…` sudah ada di disk; build dari spec + gates tidak butuh `cargo build` ulang — KECUALI bila v2 butuh komponen/field spec baru yang belum ada di template, mis. dukungan slow-mo di spec, yang akan butuh recompile → butuh toolchain yang saat ini hilang).
- Criminal Date v2 juga sedang berjalan di Remotion/HyperFrames paralel — antrean kerja tidak kosong selama freeze.

**Pilihan yang bisa Boss ambil (verifikasi ini tidak memilih):**
- **(a) Freeze dulu, Freestyle ditunda** — fondasi dibereskan dulu (PAT, LICENSE, `.gitignore`, fork, Docker, workspace), Freestyle mulai setelah Minggu 1.
- **(b) Freestyle dulu sebagai pilot di engine yang ada, freeze sesudahnya** — pilot membuktikan ClipVid di klip nyata; fondasi dikerjakan setelah pilot lolos (risiko: bila pilot butuh perubahan engine, toolchain harus dipulihkan dulu — P0-4).
- **(c) Jalan paralel** — pulihkan toolchain + kerjakan P0 (PAT, LICENSE, `.gitignore`, 1 hari) SEBELUM paket Moni sampai, lalu Freestyle jalan sambil fondasi (fork/Docker/workspace) dikerjakan bertahap.

**Yang verifikasi ini tegaskan sebagai fakta, bukan pilihan:** apa pun pilihannya, **P0-4 (toolchain + `.163` hilang) harus dipulihkan sebelum ada `cargo build` ClipVid apa pun**, dan **P0-1 (PAT ~11 Des) tidak menunggu keputusan freeze** — tenggatnya kalender, bukan pilihan.

---

## 6. Ringkasan Verdict Keseluruhan

| Bagian audit | Penilaian |
|---|---|
| Ringkasan eksekutif (engine terbukti, build tidak bisa diulang) | **SESUAI** — kesimpulan utama benar dan didukung bukti |
| §3.1 B1–B4, B6, B7 (reproduksibilitas) | **SESUAI** semua (dengan presisi: B1 6/6 crate fframes; B4 + keadaan saat ini lebih buruk) |
| §3.1 B5 (toolchain hilang 2×) | **TIDAK SESUAI** — 8× tercatat + sedang hilang lagi |
| §4 struktur per-fase | **SESUAI**, dengan temuan tambahan: tidak ada crate yang berisi gates-native + thumbnail-native sekaligus |
| §5 lisensi | **SESUAI** (LICENSE tidak ada, model/font tidak tercatat) + **SEBAGIAN** (fframes MIT + VENDOR.md ort sudah lengkap) |
| §6 dokumen bertentangan | **SESUAI** semua (README root ~68% HyperFrames, bukan "separuh") |
| §7.1 benchmark satu run | **SESUAI** (92→177 dtk, render md5 identik) |
| §7.2 margin gerbang | **SEBAGIAN / SUDAH BERUBAH** — G4 0,903→0,914 pasca-5e; G6b/G9 atribusi salah; G1/G7 sesuai |
| §7.3 dua spec | **SESUAI** |
| §8 hygiene | **SESUAI** (.gitignore persis seperti dikutip; PAT expiry tidak dapat dikonfirmasi persis read-only) |
| §9 CI | **SESUAI** (tidak ada `.github/workflows`) |
| §10 performa | **SESUAI** (dengan nuansa path, 27 vs 28 invokasi, `select=` sudah per panggilan) |
| §10A.1 SKILL.md usang | **SESUAI** semua |
| Angka-angka (254,5/695,4; 102,9/342,0; 42/42; SSIM 0,999+; cold build 51 mnt; rev 779928ac) | **SESUAI** semua |
| Rekomendasi freeze 1 minggu | **BERTABRAKAN dengan keputusan Boss hari ini** — lihat §5 |

**Keputusan audit yang paling tepat untuk segera dijalankan (tanpa menunggu Boss, karena murah + tidak mengubah engine):** tidak ada — semua perbaikan adalah eksekusi dan di luar mandat verifikasi ini; Boss sudah memerintahkan "pahami dulu, JANGAN langsung eksekusi". Yang mendesak waktu dan butuh Boss: PAT (~11 Des), pilihan freeze vs Freestyle (§5), dan pemulihan toolchain sebelum build apa pun.

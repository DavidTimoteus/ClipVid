# Minggu 5-A — Pipeline audio: ebur128 parity + ekstraksi FFmpeg gabungan + audio window decode + resampling

Worker tunggal, 7 Des 2026. Roadmap terpadu §8.1–§8.4 + daftar Minggu 5
(urutan 1–4). Item no. 7 (`clip hits suggest`) TIDAK dikerjakan — sudah
milik worker Minggu 4. Item Minggu 5 lain (YUV SIMD, SVG cache, HitVfx,
ort 2.x/tract, audio-only render) TIDAK disentuh.

## 1. ebur128 parity (§8.1) — SELESAI, FFmpeg tidak dipertahankan untuk TP

Crate `ebur128` 0.1.11 (MIT — sudah di allowlist `deny.toml`, tanpa
dependensi baru selain `dasp_sample`/`dasp_frame`, keduanya MIT/Apache).
G3 kini: 1 invokasi ffmpeg (decode stereo f32le 48 kHz) → LUFS + true
peak + LRA dihitung native (`crates/clipvid-gates/src/gates/loudness.rs`).
Dua invokasi filter lama (`ebur128` + `loudnorm`) dihapus dari G3;
fungsi `ffmpeg::ebur128` / `loudnorm_measure` dipertahankan (pub, untuk
perbandingan ad-hoc). Nama cek G3 dipertahankan (`review.rs` membacanya
lewat nama); blok bukti-silang `loudnorm single-pass` diganti tes parity
`loudness::tests::parity_vs_ffmpeg_loudnorm`. Ambang gerbang TIDAK
dilonggarkan (target ± tol, TP ≤ max_tp).

Parity terukur 7 Des 2026 (ffmpeg 8.1.2 vs ebur128 0.1.11, render yang
sudah ada — tanpa render ulang):

| Klip | crate I (LUFS) | loudnorm input_i | ΔI | crate TP max | loudnorm input_tp | ΔTP |
|---|---|---|---|---|---|---|
| Nyolong (`work/parity/nyolong_ws.mp4`) | -14.34 | -14.36 | 0.02 | -4.44 | -4.44 | 0.00 |
| Nenek (`work/parity/nenek_ws.mp4`) | -14.00 | -14.05 | 0.05 | -4.45 | -4.45 | 0.00 |
| Bugatti (`bugatti-12/out/bugatti12_full_v2.mp4`) | -13.99 | -14.05 | 0.06 | -1.92 | -1.92 | 0.00 |
| Freestyle P-7 (`work/p7-freestyle/out/freestyle_p7.mp4`) | -12.85 | -12.89 | 0.04 | -3.86 | -3.86 | 0.00 |

Semua ΔLUFS < 0,1 dan semua ΔTP < 0,1 dB → ambang §8.1 lolos untuk LUFS
**dan** true peak → keputusan fallback §8.1 (pertahankan FFmpeg untuk TP)
**tidak terpicu**. Catatan: nilai `I:` filter ffmpeg dibulatkan 0,1 LUFS
(mis. Nyolong -14.3) sementara crate memberi -14.34 — selisih ≤ 0,05 itu
pembulatan lama; klaim `|ΔLUFS| ≤ 0,01` di `gates/mod.rs` kini dibaca
terhadap `loudnorm input_i` (2 desimal). LRA informational: crate =
`loudnorm input_lra` pada Nyolong (8.50), Nenek (11.70), Freestyle
(5.30); Bugatti 3.60 vs input_lra 5.90 — filter ffmpeg `ebur128` sendiri
mencetak 3.7 di Bugatti, jadi ini perbedaan implementasi LRA antar-filter
ffmpeg, bukan regresi native. LRA tidak menentukan verdict.

Verifikasi G3 (binary baru, spec gates yang sama, render md5 sama):
- Nyolong: 11/11 PASS, G3 -14.34 LUFS / TP -4.37 (lama: -14.3 / -4.37),
  margin 0.4 → 0.3286 (band tetap aman), elapsed G3 8.2 dtk → 0.2 dtk.
- Nenek v2: 11/11 PASS, G3 -13.99 / TP -3.21 (lama: -14.0 / -3.22),
  margin 1.0 → 0.9771 (aman), elapsed G3 11.6 dtk → 0.2 dtk.

## 2. Ekstraksi FFmpeg gabungan (§8.2) — SUDAH SELESAI di Fase 5b, diverifikasi

`extract_frames` (satu invokasi `select` per video per run, union semua
frame gerbang video) sudah ada sejak Fase 5b — tidak ada yang perlu
diubah. Verifikasi ulang dengan binary baru:
- Nyolong: 83 frame unik / 1 invokasi gabungan, 16 invokasi ffmpeg total
  (was 17 — G3 kini 1, bukan 2), 50.9 dtk (was 65.5 dtk), 11/11 PASS.
- Nenek v2: 16 frame unik, 7 invokasi total, 18.3 dtk (was 30.9 dtk),
  11/11 PASS. Report sebelum/sesudah: verdict identik semua gerbang.

## 3. Audio window decode (§8.3) — SELESAI

`crates/clipvid/src/voice_window.rs` + wiring `components.rs` /
`lib.rs` / `preflight.rs`:
- Union span voice VOD dari spec → potong SATU WAV stereo f32le 48 kHz
  (`clipvid-voice-window.wav`, + audio outro `clipvid-outro-audio.wav`)
  dengan satu invokasi ffmpeg → voice/outro track di-rebase ke WAV →
  `process_media_source_with_options(decode_video_audio: false)` supaya
  audio VOD penuh tidak pernah di-decode. WAV dihapus otomatis saat
  `run_cli` selesai (Drop guard, semua jalur keluar).
- Preflight kini memakai span jendela: Nyolong 233,4 dtk → ~1625 MB
  (lama: VOD 110 mnt → 4065 MB); Nenek 20,8 dtk → ~1544 MB.
- Fallback: potong gagal / `CLIPVID_NO_VOICE_WINDOW=1` → jalur lama
  (warning), render tidak mati karena optimasi ini.
- Akurasi potong (temuan penting): `-ss` SEBELUM `-i` TERUKUR tidak
  akurat (max |diff| 0,033 / r 0,99992 vs decode penuh) — HANYA `-ss`
  SETELAH `-i` yang dipakai (bit-exact: max |diff| 0,000000 /
  r 1,000000, onset sama persis). Sejalan dengan larangan sloppy-seek.
- Bukti kesetaraan (§8.3): tes `cut_setara_dengan_decode_penuh`
  (korelasi > 0,9999 — terukur 1,000000; onset tidak bergeser);
  integrasi `clip audio render` spec Nenek: exit 0, output 24.30 dtk,
  mix -14.03 LUFS / TP -4.48 (≈ render Nenek -14.05 / -4.45),
  voice r = 0,894 vs jendela VOD (BGM+SFX di atas voice; lag 0
  terbaik — tidak ada pergeseran onset), outro tidak sunyi,
  WAV sementara terhapus sesudahnya.
- Target §8.3 "peak RSS VOD 2 jam < 5 GB": tidak bisa diukur langsung
  saat ini (render penuh VOD panjang butuh RAM > yang tersedia di VM
  saat ini; preflight lama menolak 4065 MB) — yang terbukti: kebutuhan
  decode audio turun dari durasi VOD penuh ke span jendela (rumus sama,
  durasi diganti), dan mix audio identik dengan jalur lama.

## 4. Resampling / rubato (§8.4) — TIDAK DIPERLUKAN

Tidak ada resampling linear buatan sendiri di mana pun: semua konversi
sample rate lewat FFmpeg swresample — decode gates (`-ar 48000`),
`AudioDecoder` fframes (SwrContext), potong window (`-ar 48000`).
Render ClipVid selalu 48 kHz (EncoderOptions sample_rate 48000).
Sesuai §8.4 ("jika jalur sekarang sudah memakai FFmpeg swresample
dengan benar, rubato tidak diperlukan") — rubato TIDAK ditambahkan,
tanpa dependency baru. G1–G4 tidak berubah (gates 11/11 identik, §1–2).

## File yang diubah

- `Cargo.toml`, `Cargo.lock` (+ `ebur128` 0.1.11, `dasp_sample`,
  `dasp_frame`; `deny.toml` TIDAK diubah — MIT sudah diizinkan)
- `crates/clipvid-gates/src/gates/loudness.rs` (baru — ukur native + tes parity)
- `crates/clipvid-gates/src/gates/loudnorm.rs` (G3 native; summary 2 desimal)
- `crates/clipvid-gates/src/gates/mod.rs` (modul + catatan parity LUFS)
- `crates/clipvid-gates/src/gates/runner.rs` (invokasi G3 2 → 1)
- `crates/clipvid-gates/src/gates/ffmpeg.rs` (`decode_audio_stereo`;
  `chunks_exact` → `as_chunks` di kedua decode fn — peringatan clippy
  1.100, perubahan mekanis tanpa ubah perilaku)
- `crates/clipvid-cli/src/wrapper.rs` (string log invokasi)
- `crates/clipvid/src/voice_window.rs` (baru — union + potong + tes)
- `crates/clipvid/src/components.rs` (voice_file/voice_base SegmentScene,
  audio_file OutroScene; field `vod_file` yang jadi mati dihapus)
- `crates/clipvid/src/lib.rs` (set_voice_source/set_outro_audio_source,
  wiring window mode + Drop-guard cleanup di run_cli)
- `crates/clipvid/src/preflight.rs` (`estimate_mb_for_window`,
  `check_ram_preflight_window`, pesan §8.3 diperbarui, tes window)
- `work/parity/gates_nyolong_ws_m5a/`, `work/parity/gates_nenek_ws_m5a/`
  (laporan gates binary baru — pembanding v2 tidak disentuh)
- `work/minggu5a-audio-pipeline.md` (file ini)

## Verifikasi (angka)

- `cargo test --release -p clipvid-gates --lib gates::loudness`: 3/3
  (parity 4 klip 2,56 dtk, silence, reject empty/odd).
- `cargo test --release -p clipvid --lib voice_window`: 4/4
  (union Nyolong/Nenek/kosong, cut bit-exact).
- Gates Nyolong + Nenek v2: 11/11 PASS, verdict identik dengan v2.
- `clip audio render` Nenek (window mode): exit 0, 24.30 dtk.
- fmt: file baru/ubah bersih (`loudness.rs`, `loudnorm.rs`,
  `voice_window.rs`); sisa 482 diff `cargo fmt --check` workspace
  adalah gaya rustfmt 1.100 pada kode lama (CI hanya mengunci fmt
  `-p clipvid-spec`) — tidak disentuh.
- clippy `-D warnings`: wilayah edit bersih (loudness/loudnorm/runner
  doc/ffmpeg decode fns/lib.rs let-chain/voice_window/preflight).
  Sisa error adalah lint baru clippy 1.100 pada kode lama yang tidak
  disentuh: clipvid-gates 10 (audio.rs, ffmpeg.rs blackdetect,
  runner.rs), clipvid 6 (components.rs), clipvid-cli 0 (sendiri).
  CI hanya mengunci clippy `-p clipvid-spec` — di luar wilayah ini.
- `cargo deny check licenses bans sources`: HIJAU (ebur128/dasp_* tidak
  menambah lisensi/ban/source baru). `cargo deny check` penuh: advisories
  GAGAL — RUSTSEC-2026-0548 (zip 0.6.6 via ort 1.16.3) + webpki dkk.,
  semuanya di pohon lama yang tidak disentuh sesi ini (ort vendored,
  tidak ada satupun advisory menyentuh ebur128/dasp_*); perbaikan
  advisory itu urusan worker ort 2.x/tract, bukan sesi ini.
- `cargo test --release --workspace` (7 Des, 2 run): HIJAU PENUH —
  199 passed, 0 failed (30 suite, semua ok). Termasuk
  `preflight_passes_on_short_vod` ok + `vectorizer` (ort) ok.

## Masih terbuka (bukan regresi — sudah ada sebelum sesi ini)

- Tes `preflight_passes_on_short_vod` (flake RAM Minggu 4) TERKONFIRMASI
  murni tergantung RAM: GAGAL saat MemAvailable ~1282 MB (< 1538 MB yang
  dibutuhkan estimasi outro 4 dtk), LOLOS saat MemAvailable 2562 MB
  (run penuh kedua sesi ini). Jalurnya (`check_ram_preflight` lama)
  tidak diubah sesi ini — bukan regresi.
- Tes vectorizer ort (locale): `locale -a` menampilkan `en_US.utf8` —
  TERKONFIRMASI LOLOS di run penuh (`test vectorizer ... ok`).
- Render penuh VOD panjang dengan window mode belum dicoba end-to-end
  (RAM VM saat ini tidak cukup bahkan untuk preflight baru Nenek
  ~1544 MB; butuh jendela RAM > 1,6 GB) — verifikasi mix sudah lewat
  `clip audio render`; render video penuh menunggu RAM memungkinkan.

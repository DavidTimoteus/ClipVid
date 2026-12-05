# ClipVid template — satu klip = satu `clip.json`

Template crate ClipVid (Fase 3): builder Rust generik di atas fframes v1.4.2.
Klip baru = **salin folder ini + tulis `clip.json` + symlink media** — tanpa
tulis Rust. Format spec diputuskan Fase 3: **JSON tervalidasi** (lihat
`../references/spec-format.md` untuk skema lengkap + alasan keputusan).

## Struktur

```
template/
├── Cargo.toml            # clipvid-template (lib `clipvid` + bin `clip`)
├── src/
│   ├── lib.rs            # ClipVideo (Video impl) + run_cli
│   ├── spec.rs           # skema clip.json + validasi + unit test
│   ├── components.rs     # SegmentScene/OutroScene/VFX (port Fase 1)
│   └── bin/clip.rs       # binary `clip`
├── examples/nyolong/
│   ├── clip.json         # contoh lengkap (Nyolong v5, port dari Fase 1)
│   └── media/            # symlink ke media Fase 1 (VOD 3,1 GB TIDAK dicopy)
└── tools/
    └── check_spec_consistency.py   # clip.json vs gates spec Fase 2
```

## Build (sekali, ~1 menit inkremental)

```bash
# WAJIB: pakai target dir bersama Fase 0 (ffmpeg 9.0 sudah dibangun di sana,
# 51 menit cold — jangan rebuild). Bila build gagal `unable to find -lx264`:
bash ../../scripts/ensure-libx264.sh   # dari super-engine-rust/
export CARGO_TARGET_DIR=/home/hatch/workspace/motion-klip/super-engine-rust/fase0-trial/target
cargo build --release
```

DILARANG: `.cargo/config.toml` rustflags `-L` (terbukti merusak build —
Fase 2 §7). Jangan `cargo clean` target dir bersama tanpa menjalankan
`ensure-libx264.sh` sesudahnya.

## Jebakan build (Fase 5e, 5 Des 2026 — baca sebelum build gagal)

1. **Tarball prebuilt ffmpeg gagal chown.** VM memblokir syscall `chown`
   bahkan untuk root. Perubahan APAPUN pada `fframes/Cargo.toml` atau
   `[profile.release]` menginvalidasi fingerprint build script
   `ffmpeg-sys-fframes` → script re-run → `tar` gagal EPERM → fallback
   compile-from-source → configure gagal. Perbaikan: patch
   `--no-same-owner` di `~/.cargo/registry/.../ffmpeg-sys-fframes-9.0.0/build_prebuilt.rs`
   (sudah terpasang) + **WAJIB `rm -rf target/release/build/ffmpeg-sys-fframes`**
   agar build script ter-recompile (edit sumber registry saja TIDAK
   memicu recompile). Patch hilang bila sumber crate di-extract ulang.
2. **Toolchain nasm/yasm/clang bisa HILANG dari VM** (terjadi 2×: Fase 3→5e
   dan 5e→promosi — penyebab belum diketahui, diduga reset image sistem;
   file di `/home/hatch` tidak terpengaruh). Bila build gagal
   `nasm not found` / `Unable to find libclang`, pulihkan dulu:
   ```bash
   apt-get update && apt-get install -y nasm yasm clang libclang-dev
   ```
3. **x264 API 163 vs 164.** Prebuilt `libavcodec.a` butuh
   `x264_encoder_open_163`; noble hanya menyediakan 164. Pasang 163 dari
   .deb mantic, lalu jalankan `ensure-libx264.sh`:
   ```bash
   curl -O http://archive.ubuntu.com/ubuntu/pool/universe/x/x264/libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb
   dpkg -i libx264-163_0.163.3060+git5db6aa6-2build1_amd64.deb
   bash ../../scripts/ensure-libx264.sh
   ```
   JANGAN arahkan symlink ke .164 — link gagal `undefined symbol:
   x264_encoder_open_163`. **LTO DILARANG** di `[profile.release]`
   (lihat `Cargo.toml`) — pemicu jebakan rebuild no. 1.
4. **Pola build 2 langkah** bila link gagal `-lx264`: build #1 (build
   script re-run → OUT_DIR baru) → `ensure-libx264.sh` → build #2.

## Klip baru (langkah-langkah)

1. **Salin template** ke folder klip baru (atau pakai folder ini langsung
   untuk eksperimen): `cp -r template clips/<nama-klip>/`.
2. **Siapkan media** di `<klip>/media/`: VOD 1 file (metode Moni — video+audio
   nyatu, tanpa `-ss`), word-track JSON dari VTT asli, SFX/BGM, font,
   outro, watermark, grain. VOD besar di-symlink, jangan dicopy.
3. **Tulis `clip.json`** dari `examples/nyolong/clip.json`: ganti segmen
   (window VOD + voice window dari VTT asli), geometri facecam (dari
   `hf/index.html` klip itu — JANGAN dari ringkasan), SFX + frame impact
   (diukur dari frame render), VFX, master gain (mulai dari -8.6, lalu
   kalibrasi dari `audio analyze`).
4. **Validasi spec** (gagal di load bila ada yang salah — baca pesannya,
   ia menyebut field-nya):
   ```bash
   cargo test --release   # unit test validator + fidelity Nyolong
   ```
5. **Smoke render** — JANGAN langsung render penuh. Cek struktur + frame dulu:
   ```bash
   ./target/release/clip --spec examples/nyolong/clip.json timeline
   ./target/release/clip --spec examples/nyolong/clip.json inspect
   ./target/release/clip --spec examples/nyolong/clip.json render 0..180 -o out/smoke.mp4
   ./target/release/clip --spec examples/nyolong/clip.json frame 200,500
   ```
6. **Render penuh** (Nyolong 16,9 dtk ≈ 4,5 menit di VM ini):
   ```bash
   ./target/release/clip --spec examples/nyolong/clip.json render -o out/nyolong.mp4
   ```
7. **Audit pakai suite Fase 2** (satu perintah, 11 gerbang):
   ```bash
   # 1) salin specs/nyolong_f1.json -> specs/<klip>.json, isi dari clip.json
   #    + pengukuran (lihat skill: references/gates.md)
   # 2) cek konsistensi dulu:
   python3 tools/check_spec_consistency.py --clip examples/nyolong/clip.json \
       --gates ../../fase2-gates/specs/nyolong_f1.json
   # 3) jalankan gerbang:
   cd ../../fase2-gates && python3 run_gates.py --spec specs/<klip>.json
   ```
8. **Preview 480p** untuk Boss + eye-check 12 frame (wajib — G9 tidak
   bisa digantikan angka).

## Yang TIDAK bisa dinyatakan sebagai data (butuh Rust)

Bila klip butuh komponen/VFX yang belum ada di builder (mis. VFX sprite
per-hit Tawuran — flash + ring + speed lines), JANGAN akali dari JSON:
tambahkan dulu jenis komponennya ke `components.rs` + field spec-nya +
unit test, baru pakai dari `clip.json`. Daftar komponen yang ada:
`SegmentScene` (dissolve, grade, push-in, zoom-punch), `OutroScene`,
sticker, badge, cash-pop, gold flash, watermark, banner, grain, torn-cut,
vignette. Daftar lengkap + pola audio ada di `../references/components.md`.

## Aturan keras (dari Fase 0/1/2 — dilanggar = render salah diam-diam)

- Voice = satu AudioTrack **per cue VTT** (bukan per segmen) + gap-filler
  tanpa `.voice()` — ducking fframes range-based.
- Fade-out berjangkar di panjang scene **sebenarnya** (nominal + 30f bila
  fade_in) — kalau tidak, lubang hitam 30f (gerbang G6b menangkapnya).
- `feColorMatrix` WAJIB `color-interpolation-filters="sRGB"`.
- Koordinat image = koordinat kanvas ABSOLUT.
- `normalize_lufs` per-track DILARANG di mix multi-track — trim master
  gain + ukur `audio analyze` + verifikasi ebur128.
- Jangan tulis skrip ffmpeg/shell yang memotong, me-retime, atau
  meng-grade media di luar engine.
- Output default sejak Fase 5e (GO Boss 5 Des 11:22 WIB): matriks warna
  **Bt709** + audio **48 kHz** (`src/lib.rs` — bukan Bt601/44,1 kHz).
  Jangan kembalikan ke default lama tanpa verdict Boss.

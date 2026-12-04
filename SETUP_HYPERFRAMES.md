# SETUP HYPERFRAMES — tuned supaya serapi Remotion

**Proyek trial:** `hf/` (Bugatti #12 rebuild) · **CLI:** hyperframes 0.10.10 (pin, sudah latest — `upgrade --check`: up to date) · **Chrome:** chrome-headless-shell 158.0.8127.88 · **Ditulis:** 3 Des 2026 (sesudah trial selesai; perintah Boss 12:57 WIB).

## 0. Ringkasan eksekutif

| | Sebelum (trial) | Sesudah (setup ini) | Remotion (Bugatti v1) |
|---|---|---|---|
| Capture | screenshot, 0,381 dtk/frame | **beginframe, 0,273 dtk/frame (−28%)** | 0,51 dtk/frame (total) |
| Render 5 dtk (300 frame) | 198 dtk | **159 dtk (−20%)** | — |
| Render klip penuh 2957 frame | 31 mnt 49 dtk | **18 mnt 31,5 dtk (−42%) — LEBIH CEPAT dari Remotion 25 mnt** | 25 mnt |
| Draft/iterasi 5 dtk | — | **108 dtk** (quality draft) | — |

**Kesimpulan:** dengan setup ini HyperFrames mencapai — bahkan melampaui — kecepatan render Remotion untuk klip ini (18,5 mnt vs 25 mnt). Selisih kecepatan trial sudah hilang; HyperFrames kini layak sebagai mesin utama dari sisi kecepatan render, bukan hanya cadangan. (Catatan jujur: ini perbandingan waktu *render*; total alur kerja end-to-end — probe, gerbang, loudnorm — belum diukur ulang dengan setup baru. Lihat §3.)

## 1. Perintah render yang direkomendasikan

```bash
cd hf/
npm run render -- --output ../out/klip.mp4        # final (quality high)
npm run render:draft -- --output ../out/klip.mp4  # iterasi (quality draft, encode 6× lebih cepat)
npm run render:slice -- --output ../work/bench/slice.mp4  # uji 5 dtk draft
```

Atau langsung wrappernya: `./render.sh --output ../out/klip.mp4 [--quality high|draft] [--start 0 --end 5]`.
`HF_WORK_DIR=/path/ke/work ./render.sh ...` untuk proyek lain (default `../work`).

**Yang dilakukan wrapper (`hf/render.sh`):**
- `TMPDIR=$WORK_DIR/tmp` + `HYPERFRAMES_EXTRACT_CACHE_DIR=$WORK_DIR/hf-cache` — disk workspace, bukan `/tmp` tmpfs 512 MB (tanpa ini render DITOLAK: "Low disk space, 0.5 GB free at /tmp").
- `PRODUCER_LOW_MEMORY_MODE=false` + `PRODUCER_FORCE_SCREENSHOT=false` — membuka jalur BeginFrame (lihat §4). Bentuk flag CLI yang setara: `--no-low-memory-mode` (ditemukan subagen riset skill dari `--help` 0.10.10; wrapper memakai env var karena itu yang teruji langsung di benchmark §3).
- `--workers 1 --fps 60 --frames-cache-dir …` — 1 worker TERUKUR tercepat di VM ini.
- `chmod -R go-w ~/.cache/hyperframes` — menjaga cache privat supaya doctor ✓ Chrome (lihat §2).
- Pre-check chrome-headless-shell bisa jalan; matikan preview workers sebelum/sesudah render.
- `npm run check` (lint+runtime+layout+motion+contrast) WAJIB lolos sebelum render — tidak diubah.

**Jangan:** upgrade CLI tanpa `upgrade --check` dulu; ubah pin 0.10.10 tanpa alasan terukur; pakai `--workers >1` di VM ini; pakai `--gpu` (tidak ada GPU); render tanpa `TMPDIR` workspace.

## 2. Diagnosis VM (terukur 3 Des 2026)

- **CPU:** 4 vCPU AMD EPYC, efektif ~1,5 shared CPU (runtime cell) — CPU-bound, raster di CPU.
- **RAM:** total 7.934 MB; bebas 1–2,3 GB saat kerja (berubah-ubah karena agen lain). Ambang low-memory CLI: 8.192 MB → VM ini SELALU masuk lowMemoryMode bila tidak di-override.
- **Disk:** workspace 75 GB bebas; `/tmp` tmpfs 512 MB (0,5 GB bebas — PENUH untuk frames-cache); `/dev/shm` 793 MB.
- **GPU:** TIDAK ADA (`/dev/dri` tidak ada, `nvidia-smi`/`vainfo` tidak ada). ffmpeg 8.1.2 mencantumkan nvenc/vaapi/qsv tapi tanpa device → tidak bisa dipakai. `--gpu` dan `--browser-gpu` tidak berguna di VM ini.
- **Chrome:** chrome-headless-shell 158.0.8127.88 di `~/.cache/hyperframes/chrome/…` — jalan normal (`--version` OK). Doctor sempat ✗ Chrome padahal binary benar: penyebabnya direktori group-writable (770) di bawah `~/.cache/hyperframes/history` + `node-compile-cache` (dibuat CLI sendiri) → check privasi cache menolak seluruh tree. Perbaikan terukur: `chmod -R go-w ~/.cache/hyperframes` → doctor ✓ Chrome (wrapper melakukannya tiap render; bisa kambuh bila CLI membuat dir 770 lagi — ulangi chmod bila doctor ✗ lagi).
- **Doctor sesudah perbaikan:** ✓ CLI 0.10.10 latest, Node 24.22.1, ffmpeg/ffprobe 8.1.2, Chrome ✓, Memory ✓ (2,3 GB available), Disk ✓. ✗ yang tersisa dan TIDAK relevan: Frames cache /tmp (diatasi wrapper), whisper/TTS/BGM (opsional), Docker (tidak ada).
- **Render lock:** satu render per akun pada satu waktu (`--wait` default). Render lain yang bersamaan membuat antrean — T1 sempat menunggu ~16 mnt di belakang render barbershop. Rencanakan render panjang di luar jam render agen lain bila memungkinkan.
- **Komposisi trial (`hf/index.html`):** 1080×1920 60fps, 49,27 dtk; 3 video (gameplay + facecam = 2 decode atas master.webm VP9 1280×720 yang sama + outro), 2 image, 1 teks subtitle (142 kata × 2 lapis gloss + blur), GSAP timeline paused, filter `saturate(1.05) contrast(1.03)` di gameplay-wrap (re-raster penuh tiap frame di software — kandidat optimasi komposisi berikutnya, belum diuji karena mengubah tampilan).

## 3. Benchmark before/after (irisan 0–5 dtk, 300 frame, komposisi sama)

| Tes | Konfigurasi | Wall | Capture | Encode | Capture/frame |
|---|---|---|---|---|---|
| T0 baseline (trial) | screenshot, w1, high | 198 dtk | 114,3 dtk | 65,9 dtk | 0,381 dtk |
| T1 | screenshot, w1, high, `PRODUCER_FORCE_SCREENSHOT=false` | 225 dtk* | 138,5 dtk | 78,8 dtk | 0,462 dtk |
| T2 | screenshot, w2, high | 275 dtk | 233,4 dtk | 24,1 dtk | 0,778 dtk |
| T1b | beginframe, w2 (auto), high | 254 dtk | 166,0 dtk | 35,3 dtk | 0,553 dtk |
| **T1c ✅ menang** | **beginframe, w1, high** | **159 dtk** | **81,8 dtk** | **63,2 dtk** | **0,273 dtk** |
| T3 draft | beginframe, w1, draft | 108 dtk | 85,9 dtk | 9,8 dtk | 0,286 dtk |

\* T1 wall total 1.187 dtk termasuk ~960 dtk menunggu render lock (barbershop); 225 dtk = waktu render aktual dari trace.
Log lengkap tiap tes: `work/bench/t0_baseline.log`, `t1_beginframe.log`, `t2_workers2.log`, `t1b_nolowmem.log`, `t1c_beginframe_w1.log`, `t3_draft_beginframe_w1.log`.

**Proyeksi klip penuh (2957 frame):** T1c ≈ (0,273 + 0,211) × 2957 + overhead ~25 dtk ≈ **~24 mnt** (trial 31 mnt 49 dtk; Remotion 25 mnt). Bila streaming-encode aktif di render panjang (seperti di trial, encode berjalan selama capture), bisa lebih cepat lagi.

### Verifikasi full render (konfigurasi menang, quality high, 2957 frame) — ✅ SELESAI

`work/bench/full_t1c.mp4` (202,5 MB; ffprobe: 2957 frame, 49,283 dtk, h264+AAC) — **wall 18 mnt 31,5 dtk (1.126 dtk)**, dirender 3 Des ~13:42–14:00 WIB.
Rincian: compile 6,6 dtk · extract 0,7 dtk · audio 11,4 dtk · probe 4,0 dtk · setup 0,0 dtk · **capture 18 mnt 21,3 dtk (0,372 dtk/frame)** · **encode (during capture) 18 mnt 21,3 dtk** (streaming encode aktif di render panjang — berjalan bersamaan dengan capture, bukan sesudahnya) · assemble 2,1 dtk. `captureMode: beginframe, workerCount: 1, forceScreenshot: false`. **Tidak ada OOM/crash** dengan `lowMemoryMode=false` di render penuh.
Catatan: capture/frame klip penuh (0,372) lebih tinggi dari irisan hook 0–5 dtk (0,273) — bagian klimaks (zoom facecam + subtitle padat) lebih berat. Tetap: **18,5 mnt vs trial 31,8 mnt (−42%) dan vs Remotion 25 mnt (−26%)**.

**Identitas frame (BeginFrame vs screenshot trial v1):** frame t=2 dtk dan t=40 dtk dari `full_t1c.mp4` vs `out/bugatti12_hf_final.mp4` — mean|diff| 1,42 / 1,53, hanya 0,150% piksel berbeda >10 → **setara piksel** (noise kuantisasi x264). Setup baru menghasilkan output yang SAMA, hanya lebih cepat.

**Uji wrapper end-to-end:** `npm run render:slice -- --output ../work/bench/wrapper_slice.mp4` → wall 87 dtk, beginframe capture, 300 frame / 5,0 dtk, 4,1 MB — wrapper bekerja.

## 4. Tuas yang diuji — verdict terukur

| Tuas | Cara | Efek terukur | Verdict |
|---|---|---|---|
| **BeginFrame (bukan screenshot)** | `PRODUCER_LOW_MEMORY_MODE=false` + `PRODUCER_FORCE_SCREENSHOT=false` | Capture 0,381 → 0,273 dtk/frame (−28%), wall −20% | ✅ PAKAI (inti setup ini) |
| **Workers = 1** | `--workers 1` (auto juga memilih 1 saat lowMemoryMode on) | w2: wall +39%, capture 2× lebih lambat | ✅ PAKAI 1; ❌ jangan >1 di VM ini |
| **Quality draft (iterasi)** | `--quality draft` | Encode 63,2 → 9,8 dtk (−84%); wall 159 → 108 dtk | ✅ PAKAI untuk iterasi/preview saja |
| **TMPDIR + frames-cache di disk workspace** | `TMPDIR=$WORK_DIR/tmp`, `--frames-cache-dir $WORK_DIR/hf-cache` | Tanpa ini render DITOLAK (/tmp 0,5 GB) | ✅ WAJIB |
| **Cache privat (chmod go-w)** | `chmod -R go-w ~/.cache/hyperframes` | Doctor Chrome ✗ → ✓ | ✅ PAKAI (di wrapper) |
| **Workers = 2** | `--workers 2` | Encode lebih cepat (24,1 dtk) tapi capture 2× lambat; net +39% wall | ❌ JANGAN |
| **`PRODUCER_FORCE_SCREENSHOT=false` saja** | Tanpa matikan lowMemoryMode | Tetap screenshot — CLI memaksa screenshot saat lowMemoryMode (baris 20266) | ❌ TIDAK CUKUP SENDIRI |
| **`--experimental-fast-capture`** (klaim ~2× via drawElementImage) | Belum diuji | Default ON hanya bila bisa engage (macOS + hardware GPU); di Linux tanpa GPU kemungkinan TIDAK engage | ⏳ BELUM DIUJI — murah untuk dites pada irisan; verifikasi via baris ringkasan + frame-match |
| **`--resume` + `HF_SEGMENTED_CAPTURE=true`** | Belum diuji | Satu-satunya mekanisme reuse segmen render sebelumnya (segmen di-re-validasi dulu sebelum di-skip); tanpa env var, `--resume` tidak berpengaruh | ⏳ BELUM DIUJI — berguna untuk resume render panjang yang terpotong, bukan untuk kecepatan |
| **--gpu / --browser-gpu** | — | Tidak ada GPU di VM | ❌ TIDAK BISA |
| **Hardware encoding (NVENC/VAAPI/QSV)** | ffmpeg `-encoders` mencantumkan, tapi tanpa device | Tidak bisa proof-encode tanpa `/dev/dri`/NVIDIA | ❌ TIDAK BISA di VM ini |

**Kenapa BeginFrame tidak jalan di trial (akar masalah, dari kode CLI 0.10.10):**
1. RAM total 7.934 MB < ambang `LOW_MEMORY_TOTAL_MB_THRESHOLD` 8.192 MB → `lowMemoryMode=true` otomatis (`resolveLowMemoryMode()`, bisa di-override `PRODUCER_LOW_MEMORY_MODE=false`).
2. `lowMemoryMode` memaksa screenshot (`if (cfg.lowMemoryMode || deviceScaleFactor !== 1) forceScreenshot = true`), software GPU, cache kecil, worker konservatif — TANPA PEDULI `PRODUCER_FORCE_SCREENSHOT=false` (opt-out itu hanya mematikan paksaan di config merge, bukan di probe/compile).
3. Probe BeginFrame sendiri TIDAK stall (`beginFrameStalled: false` di log T1) dan Chrome 158 MASIH mendukung `HeadlessExperimental.beginFrame` — begitu lowMemoryMode dimatikan, `captureMode: beginframe` langsung jalan (T1b/T1c).
4. Risiko mematikan lowMemoryMode: pengaman OOM nonaktif di mesin yang memang mepet RAM. Mitigasi: workers tetap 1, pantau `free -m` saat render panjang, jangan jalankan render bersamaan dengan pekerjaan berat lain. T1b/T1c/T3 + full render adalah bukti empiris kestabilannya di VM ini.

## 5. Checklist paritas vs Remotion (aturan RENCANA_KERJA_CEPAT)

| Aturan | Status di HyperFrames (setup ini) |
|---|---|
| 1. Ukur dulu, tulis sekali (probe geometri sebelum tulis komponen) | ✅ `npm run check` + `snapshot --at …` sebelum render; probe geo tetap di `work/geo/` |
| 2. Video sekali, audio berkali-kali (audio-only, video stream-copy) | ✅ SUDAH TERBUKTI di trial v2/v3 (~10–12 mnt vs render ulang 25–32 mnt); pola ini independen dari mesin render — tetap berlaku |
| 3. Ekstrak frame sekali (bulk, bukan per-frame seek) | ✅ Frames-cache di `work/hf-cache` (dipakai ulang antar render); gerbang pakai bulk `select` |
| 4. Gerbang paralel | ✅ Tidak berubah — 10 gerbang sama, `work/gate/` |
| 5. Cek layout dari render pertama | ✅ `render:slice` (5 dtk draft, ~108 dtk) untuk cek layout sebelum render penuh |
| Preview 480p LANGSUNG pas render selesai (Boss 11:22) | ✅ Tetap — preview dibuat dari final via ffmpeg downscale, bukan dari render |
| 10 gerbang + loudnorm −14 LUFS + kompensasi offset priming AAC | ✅ Tidak berubah (trial: offset final +0,0 ms, −14,04 LUFS) |
| Audio: video+suara satu file | ✅ `data-has-audio="true"` di `<video>` gameplay (terbukti di trial: audio terekstrak sekali, offset +0,0 ms, word audit 142/142). Skill 0329 menyarankan `<audio>` terpisah + video muted — untuk sumber 1-file kita, cara `<video>` TERBUKTI benar dan lebih sederhana; tidak ada beda kecepatan terukur (ekstraksi audio sekali jalan di kedua cara) |

## 6. Skill inventory + verdict (teliti)

**Dipakai:**
- `0329_hyperframes` — kontrak render (komposisi HTML + data-* + GSAP `window.__timelines` paused; preview harus dimatikan). Catatan: klaim "Chromium 147+ menghapus beginFrame" TIDAK TERBUKTI di VM ini — Chrome 158 + chrome-headless-shell MASIH menjalankan BeginFrame (T1b/T1c).
- `0026_hyperframes-cli` — flag render (`--workers`, `--gpu`, `--quality`, `--start/--end`, `--frames-cache-dir`), `doctor`, `browser`, `info`, `upgrade`.
- `3849_remotion-render` — pembanding (browser bawaan, single-pass, offset audio nol); TIDAK memuat opsi performa apa pun.
- `remotion_chunked_render` — chunked ≤640 frame + resep join concat (video copy, audio re-encode AAC 48k 192k — audio copy terbukti telat 90 ms) + TMPDIR absolut di disk + larangan concurrency >1 (TERBUKTI benar di HyperFrames: w2 +39% wall).
- `0553_ffmpeg-ops` — hardware encoding (terbukti tidak bisa di VM ini), preset x264 (hanya draft), loudnorm 2-pass, concat.

**Dilewati (dengan alasan):**
- `hyperframes-media`, `hyperframes-registry`, `remotion-to-hyperframes`, `reverse-any-video`, `style-sampling`, `media-use` — **TIDAK TERPASANG** di mana pun (`hyperframes skills check`: "No HyperFrames skills found"). Instalasi adalah langkah Boss (`npx hyperframes skills update <nama>`) — agen tidak menginstal. Tanpa registry, blok siap pakai tidak bisa dipakai (cek manual sebelum bikin komponen — tidak ada yang bisa dicek saat ini).
- `3838_remotion-best-practices` — murni router, tanpa konten performa.
- `3839_remotion-caption-pipeline` — khusus caption; eksplisit "jangan dipakai untuk merender".
- `3847_remotion-motion-graphics` — craft motion, bukan kecepatan render.
- `browser-automation-cdp` — generik (~30 baris); tidak membahas beginFrame/screenshot/flag headless.
- `0001_playwright-cli` — otomasi browser umum; bukan jalur render HyperFrames.
- `0319_brag` — stub katalog launch-video; butuh skill HeyGen lain yang tidak terpasang; bukan soal kecepatan.

## 7. Yang TETAP tidak bisa diperbaiki di VM ini + syaratnya

1. **Tidak ada GPU** → software GL (SwiftShader) selamanya di VM ini; `--gpu`/`--browser-gpu`/NVENC/VAAPI/QSV mustahil. Syarat: pindah ke mesin/cloud dengan GPU (keputusan + biaya Boss).
2. **RAM total 7,7 GB < ambang 8.192 MB CLI** → lowMemoryMode selalu on bila tidak di-override; mematikan override = risiko OOM (mitigasi §4). Syarat perbaikan permanen: RAM ≥ 16 GB (atau ≥ 8.192 MB agar keluar dari ambang).
3. **CPU efektif ~1,5 shared core** → workers >1 merugikan; kecepatan capture mentok di raster CPU. Syarat: lebih banyak core khusus (bukan shared) atau cloud render.
4. **`/tmp` tmpfs 512 MB** → frames-cache/tmp WAJIB dialihkan ke disk (sudah di wrapper). Syarat: tidak ada bila wrapper selalu dipakai.
5. **Render lock 1-per-akun** → render panjang memblokir render agen lain (dan sebaliknya). Syarat: jadwalkan render panjang; `HYPERFRAMES_RENDER_LOCK=off` TIDAK disarankan (render berdampingan saling mencekik CPU/RAM).
6. **Skill HyperFrames lanjutan tidak terpasang** (registry, media, remotion-to-hyperframes, dsb.) → instalasi langkah Boss.
7. **Doctor ✗ Frames cache /tmp** akan selalu muncul bila dijalankan tanpa env var — kosmetik (wrapper sudah mengalihkan); **whisper/TTS/BGM/Docker ✗** — opsional, tidak memengaruhi render.

## 8. Tuas yang belum diuji (untuk berikutnya)

- **Optimasi komposisi (angka docs `guides/performance.md`):** 25,0 dtk → 9,8 dtk (median 3 run, 1920×1080, 300 frame) hanya dengan SATU deklarasi CSS (menghilangkan/mengganti efek mahal), pixel-comparison membuktikan gambar tidak berubah. Yang mahal: banyak layer `backdrop-filter`/`filter: blur()`, animasi puluhan elemen berbayang sekaligus, mask/shadow besar, gambar sumber oversize, layout thrashing. Kandidat di komposisi kita: filter `saturate(1.05) contrast(1.03)` di gameplay-wrap (re-raster penuh tiap frame) + blur gloss subtitle. Cara ukur: ubah satu hal, render irisan, bandingkan dtk/frame + frame-match. Mengubah tampilan → perlu verdict Boss bila dipakai.
- **Chunked render HyperFrames** (`--start/--end` per ≤640 frame + concat video-copy/audio-AAC) — untuk ketahanan/resume render panjang (bukan kecepatan; total wall sekuensial sama). Resep join sudah ada di §6 (skill chunked render). Alternatif bawaan CLI: `--resume` + `HF_SEGMENTED_CAPTURE=true` (reuse segmen, belum diuji).
- **Dua decode VP9** (gameplay + facecam atas master yang sama) — extract phase hanya ~1 dtk, jadi bukan bottleneck saat ini; tidak dikejar.
- **Pin Chrome lebih lama (<147)** — TIDAK PERLU: BeginFrame sudah jalan di Chrome 158.
- **`--experimental-fast-capture` / page-side compositing** — page-side compositing tidak relevan: komposisi ini tanpa shader transitions (`usePageSideCompositing: false`, `hasShaderTransitions: false` di trace). `--experimental-fast-capture` (klaim ~2× via drawElementImage) belum diuji — kemungkinan tidak engage di Linux tanpa GPU; murah untuk dites pada irisan.
- **Alat ukur resmi:** `npx hyperframes benchmark . --runs N --json` (render preset fps/quality/worker lalu bandingkan) — belum dipakai; benchmark saya manual via irisan `--start/--end`. Benchmark tidak mengekspos start/end.
- **Version drift (temuan subagen riset skill):** skill lokal 0329/0026 sudah kedaluwarsa vs CLI 0.10.10 — `--workers` 1–24 (bukan 1–8), `--quality` default `looks` (CRF 16) dengan opsi `draft/looks/delivery/standard/high`, `--fps` 1–240. Flag baru yang tidak ada di skill lokal: `--start/--end`, `--resume/--keep-segments`, `--frames-cache-dir`, `--experimental-fast-capture`, `--page-side-compositing`, `--browser-gpu/--no-browser-gpu`, `--crf`, `--video-bitrate`, `--vp9-cpu-used`, `--chroma-subsampling`, `--max-concurrent-renders`, `--batch`, `--wait/--no-wait`, `--resolution`, `--format png-sequence/hls`, `--debug`, `--quiet`. Rujukan yang benar: `render --help` + `docs rendering` + `guides/performance.md`/`guides/rendering.md` (docs upstream), bukan skill lokal. Juga: docs mengklaim "4 workers sweet spot" — TERBANTAH di VM ini (w2 +39% wall); pengukuran lokal menang atas klaim docs.

## 9. File yang diubah/dibuat

- `hf/render.sh` (BARU) — wrapper render ter-tuning.
- `hf/package.json` — `render` → wrapper; tambah `render:draft`, `render:slice`, `render:raw`.
- `work/bench/` (BARU) — log + mp4 tiap tes (t0/t1/t2/t1b/t1c/t3 + full_t1c).
- `SETUP_HYPERFRAMES.md` (file ini).
- TIDAK diubah: `hf/index.html`, `hf/words.js`, file live Bugatti #12, `out/` final trial. TIDAK ada upload, TIDAK ada simpan Drive.

---

## 10. Rekonsiliasi audit Boss (3 Des 2026 — file `Audit-Perbaikan-Setup-HyperFrames-untuk-Muse-Agent-VPS-4-vCPU-77-GB-tanpa-GPU.md`)

Audit Boss bagus — tapi beberapa premisnya dicek langsung di VM ini dan
ternyata salah/tidak berlaku. Semua verdict di bawah dari pengukuran, bukan teori.

| # | Klaim audit | Hasil ukur | Tindakan |
|---|---|---|---|
| 1 | RAM bebas ~135 MB = blocker #1, render "paling mungkin OOM-kill" | BERLEBIHAN. Yang menentukan available (audit §1 sendiri bilang begitu): available 1,3–1,7 GB, PSI `some avg10` 0,36 (tidak thrashing), `oomKills: 0` di semua run. Render penuh 2957f SUDAH jalan 18 mnt 31 dtk tanpa OOM (lowMemoryMode=false). | Penjaga RAM di `render.sh`: exit 70 bila available < 800 MB, warning < 1500 MB. Gate 1500 MB audit DITOLAK sebagai gate keras (akan memblokir render yang terbukti bisa jalan). |
| 2 | Swap "kemungkinan 0" | SALAH. Swap 1 GB SUDAH ADA (`/dev/loop0`, 193 MB terpakai). | Tidak ada. |
| 3 | zram 50% + swapfile 8 GB + swappiness 100 | TIDAK BISA. zram: modul kernel tidak ada (`modprobe: FATAL: Module zram not found`). sysctl: `/proc/sys` read-only — swappiness TERKUNCI di 1. Swapfile tanpa swappiness tidak ada gunanya. | `scripts/apply-vm-tuning.sh` mendokumentasikan ini (jangan coba lagi). |
| 4 | earlyoom (bunuh Chrome duluan) | DILEWATI. Tidak pernah ada OOM; pola `--avoid` rapuh; tidak persisten. | Penjaga RAM pra-render (butir 1) mencakup mode gagalnya dengan lebih tepat. |
| 5 | `/dev/shm` ideal ≥ 1 GB (kita 794 MB) | Bukan masalah terukur: tidak pernah ada crash shm; render penuh lolos. | Tidak ada. |
| 6 | 1 worker; draft 720p; final 1080p; x264 veryfast; CRF 18–20 | 1 worker BENAR (terukur). 720p TIDAK ADA di CLI (`--resolution` tanpa opsi 720p) — usul tidak bisa dijalankan. Draft 24fps (`FPS=24`) BELUM TERUKUR: uji slice 3 Des dimatikan karena CPU diperebutkan build Nyolong + flag `--fps` ganda (perilaku CLI tidak pasti — JANGAN pass `--fps` di `$@`, pakai env `FPS`). | `render.sh`: override `FPS` via env. Ukur draft24 di jendela sepi. |
| 7 | systemd-run MemoryMax=3G | DILEWATI. systemd ADA (PID 1) tapi cap 3 GB berisiko membunuh render (puncak Chrome belum diukur); penjaga RAM lebih aman. | Tidak ada. |
| 8 | GSAP + font lokal (bukan CDN) | SUDAH BENAR. Komposisi trial: `gsap.min.js` lokal + `Kanit-Black.ttf` lokal; nol referensi CDN. Aturan AGENTS.md 6 (no network fetch) sudah melarang CDN. | Tidak ada. |
| 9 | Normalisasi footage ke H.264 GOP 15 | TIDAK BERLAKU untuk Motion Klip: re-encode master DILARANG (aturan Boss 3 Des 06:49). Master VP9 di-seek Chrome 0,27–0,38 dtk/frame (terukur) — bukan bottleneck. | Tidak ada. |
| 10 | `npm i -g hyperframes` | DITOLAK. Global install hilang saat VM diganti (preseden firebase-tools); npx + pin + cache `~/.npm` (durable) lebih benar di VM ini. | Tidak ada. |
| 11 | Lint sebelum render; cek 3–5 frame kunci | SUDAH ATURAN (AGENTS.md: `npm run check` + snapshot). | `--strict` SENGAJA TIDAK dipakai di wrapper: komposisi Nyolong yang sedang dibangun punya 18 lint error `video_nested_in_timed_element` (satu pola struktur di semua scene) — `--strict` akan memblokir rendernya. Lint tetap dijaga lewat `npm run check`. |
| 12 | Render lock satu antrean (flock, exit 75) | CLI SUDAH PUNYA render lock 1-per-akun. | `render.sh` kini pakai `--no-wait` (gagal cepat bila ada render lain; `HF_WAIT=1` untuk antre). |
| 13 | — (tidak ada di audit) REGRESI IZIN CACHE | `browser ensure` GAGAL 3 Des 14:57 ("Browser not available"): binary Chrome-nya bersih (755), yang ditolak adalah ancestor `/home/hatch` 2770 (group-writable). Runtime pernah mengembalikannya ke 2770 (mtime 13:24) setelah riset memperbaikinya. | `chmod go-w $HOME` — bekerja, browser ensure lolos lagi. `render.sh` kini self-healing (chmod tiap render) + `scripts/apply-vm-tuning.sh` untuk VM baru. |

### Tabel performa — estimasi audit DIGANTI angka terukur

| Skenario | Estimasi audit | Terukur di VM ini |
|---|---|---|
| 5 dtk, 1080×1920 60fps, high, 1 worker (T1c) | — | wall 159 dtk (capture 0,273 dtk/frame) |
| 5 dtk, draft 60fps (T3) | ~1–2 mnt (720p24) | wall 108 dtk (capture 0,286; encode 9,8 dtk) |
| Klip penuh 49,28 dtk, 2957f, high (full_t1c) | ~8–15 mnt (30 dtk 1080p30) | wall 18 mnt 31,5 dtk (capture 0,372 dtk/frame) |
| 5 dtk, draft 24fps | — | BELUM TERUKUR (uji 3 Des dimatikan karena kontensi CPU) |

### File yang diubah 3 Des 14:57–15:1x (audit review)

- `hf/render.sh` — tambah: `chmod go-w $HOME` tiap render, penjaga RAM (exit 70 < 800 MB / warning < 1500 MB), `--no-wait` (+ `HF_WAIT=1`), override `FPS` via env, larangan duplikat flag di `$@`.
- `hf/AGENTS.md` — tambah seksi "Batas mesin (VM ini)".
- `scripts/apply-vm-tuning.sh` (BARU) — terapkan ulang tuning per VM baru + daftar yang tidak bisa (zram/sysctl).
- `SETUP_HYPERFRAMES.md` — seksi ini (§10).
- TIDAK diubah: komposisi, file live, `out/` final trial. TIDAK ada upload, TIDAK ada simpan Drive.

---

## 11. Fase 1 — stabilitas + reproducibility (4 Des 2026, audit Boss §9)

Tujuan Fase 1 = output render tetap SAMA, perilaku render lebih dapat
diulang. Bukan kecepatan. Semua angka di bawah terukur di VM ini.

### Yang berubah

- `hf/package.json` — `hyperframes@0.10.10` kini dependency lokal exact
  (`devDependencies`) + `package-lock.json` (65 KB, `npm ci` reproducible).
  Semua script memakai binary lokal (`hyperframes` di `node_modules/.bin`,
  resolve otomatis npm script); TIDAK ADA lagi `npx --yes hyperframes`
  di proyek ini. `render:raw` pun memakai binary lokal.
- `hf/render.sh` — ditulis ulang (perilaku render yang terukur TIDAK berubah):
  - `trap cleanup EXIT/INT/TERM` — `preview --stop` + run report JSON
    selalu jalan, termasuk bila render gagal atau preflight menolak.
  - Fail-fast Chrome: binary ada tapi `--version` gagal = exit 70.
    Binary belum ter-cache = warning saja (browser ensure mengunduhnya).
  - FFmpeg + FFprobe wajib ada dan bisa jalan, bila tidak = exit 70.
  - Preflight disk: `df` WORK_DIR + direktori output; tolak bila free < 2 GB.
  - Validasi env: QUALITY ∈ {high, draft, standard, looks, delivery}
    (audit hanya menyebut tiga pertama; dua terakhir adalah nilai CLI
    yang sah — lihat `render --help`), FPS ∈ {15, 24, 30, 60}
    (15 ditambahkan untuk profil smoke; audit menyebut 24/30/60).
    PROFILE ∈ {smoke, preview, review, final}. Nilai lain = exit 64.
  - `--workers` / `--fps` / `--quality` di `"$@"` DITOLAK (exit 64) —
    sebelumnya hanya komentar.
  - Run report JSON per run di `work/runs/<run-id>/report.json`:
    run_id, wall time, exit code, profil, QUALITY/FPS/workers, versi
    CLI/Chrome/FFmpeg/FFprobe, RAM available awal, disk bebas, peak RSS
    (sampel pohon proses tiap 2 dtk — aproksimasi, bukan angka cgroup),
    nilai env PRODUCER_*, md5 aset, output md5/bytes/durasi.
    Log render lengkap di `work/runs/<run-id>/render.log`.
  - `chmod go-w "$HOME"` tiap render DIGANTI bersyarat (lihat eksperimen
    di bawah): hanya bila `$HOME` sedang group-writable; no-op bila
    sudah 750. `chmod -R go-w ~/.cache/hyperframes` (sempit,
    cache-privat) tetap ada.
  - Penjaga RAM tetap: exit 70 bila available < 800 MB, warning < 1500 MB.
  - `--strict` TETAP tidak dipakai di wrapper (alasan lama: komposisi
    Nyolong punya 18 lint error; lihat §10 butir 11).
- Profil render (audit §5.1, disesuaikan dengan CLI nyata):
  `smoke` = draft + FPS 15 + range 0–2 dtk; `preview` = draft + FPS 30 +
  range perubahan; `review` = standard + FPS 30 + full; `final` = high +
  FPS 60 + full. Profil dibedakan quality/fps/range, BUKAN resolusi —
  CLI 0.10.10 TIDAK punya preset 720p/540p (`--resolution` hanya
  landscape/portrait/4k/square). Komposisi tetap 1080×1920 di semua profil.
  Penyimpangan dari tabel audit §5.1 ini disengaja dan didokumentasikan.
- Script baru di `package.json`: `lint`, `snapshot:smoke`
  (`snapshot --at 1,20,40.2,48` — detik kunci: awal, tengah, klimaks zoom
  facecam f2410, outro), `benchmark:baseline`
  (`hyperframes benchmark . --runs 1 --json` → `work/bench/`; skrip
  tersedia, belum dijalankan — beberapa render penuh, pekerjaan berat
  terpisah), `render:smoke|preview|review|final`.
- TIDAK berubah: `index.html`, `words.js`, angka timing/marker, komposisi.

### Eksperimen `chmod go-w "$HOME"` (Fase 1)

- Hipotesis audit (§3.7.1): chmod tiap render adalah side effect terlalu luas.
- Uji tanpa chmod: slice 5 dtk draft dengan `render.sh` baru (versi tanpa
  chmod `$HOME`) LOLOS penuh — beginframe capture, 300 frame, exit 0,
  report JSON tertulis (run 20261204-012843-141908). TIDAK ADA
  "Browser not available". TAPI: `/home/hatch` saat itu 750 (bukan
  group-writable; chmod dari render lama masih bertahan) — jadi uji ini
  hanya membuktikan keadaan 750, bukan keadaan 2770.
- Keadaan 2770 sempat muncul lagi sesudah VM reboot 4 Des ~01:55 WIB,
  tapi sebelum sempat diuji, render proyek lain (Tawuran, wrapper lama
  yang masih punya chmod tiap render) mengembalikannya ke 750.
- Keputusan: chmod DIPERTAHANKAN dalam bentuk BERSYARAT (hanya bila
  `$HOME` sedang group-writable; tes logika `find -perm -g=w`
  terverifikasi: mendeteksi 2770, kosong di 750). Alasan: bukti 3 Des
  (§10 butir 13) — render 14:57 GAGAL "Browser not available" di 2770
  dan lolos lagi sesudah chmod — adalah pengukuran nyata dari proyek
  ini sendiri; menghapus permanen berdasarkan uji 750 saja tidak
  beralasan. Bentuk bersyarat menjawab keberatan audit (tidak ada side
  effect bila sudah 750) tanpa kehilangan self-healing.

### Verifikasi before/after (irisan 0–5 dtk, 300 frame, QUALITY=draft)

| | Sebelum (render.sh lama, npx) | Sesudah (render.sh Fase 1, binary lokal) |
|---|---|---|
| `npm run check` | 0 errors, 164 warnings (craft `line_unread`) + 6 layout + 1 lint; 96 dtk | 0 errors, 164 warnings + 6 layout + 1 lint — IDENTIK di semua seksi; 90 dtk |
| Slice 5 dtk wall (luar) | 91,4 dtk | 91 dtk (script) / 94 dtk (report; re-run sesudah perbaikan JSON — run pertama 86,7 dtk; dalam noise antar-run + npx startup hilang — BUKAN klaim percepatan) |
| Slice 5 dtk wall (CLI) | 75,5 dtk (capture 58,1 dtk beginframe, encode 8,8 dtk) | 75,0 dtk (run pertama) / ~78 dtk (re-run: capture 61,7 dtk, encode 10,6 dtk — mesin lebih sibuk saat itu) — sama |
| Output md5 | 84e4b4c15b9e1f86f58dcf144fc16b3e (4,1 MB, 5,000 dtk) | 79d1f1eb4a8bc637657eaf8057d1829d (run pertama) / 5a89e879fd57b5c98f29acd80c522ff1 (re-run; 4.271.290 B, 5,000 dtk) — md5 file BERBEDA tiap run, itu normal: dua render x264 konten identik berbeda byte-nya (noise kuantisasi); yang dibandingkan adalah frame |
| Frame sampel (10 frame, fps=2) | md5 + mean luma tercatat di `work/bench/fase1_baseline_frames.md5` | Run pertama: 3/10 PNG md5 identik, mean luma selisih MAKS 0,02. Re-run: 3/10 identik, selisih MAKS 0,03 (skala 0–255) — **setara piksel, noise kuantisasi x264**. Output visual SAMA. |

Kesimpulan: Fase 1 TIDAK mengubah output visual dan TIDAK mempercepat
render (bukan tujuannya). Yang berubah: reproducibility (binary lokal +
lockfile), ketahanan wrapper (trap, fail-fast, preflight, validasi), dan
keterlacakan (run report JSON per run). Sesuai target Fase 1.

### Uji profil smoke (FPS 15)

- `PROFILE=smoke` terverifikasi end-to-end 4 Des 02:23–02:37 WIB
  (dijalankan `HF_WAIT=1` karena render Tawuran memegang lock; wall
  833 dtk sebagian besar antre lock, render sendiri 90,7 dtk):
  `work/bench/fase1_smoke.mp4`, md5 4aace62021f1d0ce99859d94a03173e7,
  1.317.927 B, 1080×1920, **15 fps, durasi 2,000 dtk** (ffprobe),
  beginframe capture 31,0 dtk, encode 3,6 dtk. Report:
  `work/runs/20261204-022353-53577/report.json` (exit 0, peak RSS
  aproksimasi 1069 MB, RAM awal 1231 MB).
- Jadi CLI 0.10.10 MENERIMA FPS 15 (di luar daftar 24/25/30/50/60/120/240
  di `--help`, tapi dalam range 1–240) — profil smoke sah dipakai.
- Catatan: extract 40,1 dtk di run ini (biasanya 0,6–0,8 dtk) — frames-cache
  dingin pasca-reboot + kontensi; bukan efek Fase 1.
- Profil `preview`/`review` belum dijalankan end-to-end (hanya `smoke`
  + slice 5 dtk draft yang terverifikasi); pemetaan env-nya ditinjau
  dari kode, bukan dari render.

### Temuan `npm run check` proyek ini

- 0 errors di semua seksi (lint, runtime, layout, motion, contrast, craft,
  audio). Warnings: 164 `line_unread` (craft — baris caption tampil terlalu
  singkat untuk dibaca; bawaan dialog cepat Bugatti, bukan cacat komposisi),
  6 layout, 1 lint.
- Karena 0 lint error, proyek INI lolos `--strict` (fail on lint errors).
  Kandidat `--strict` di masa depan — TIDAK diaktifkan dulu: wrapper ini
  dipakai bersama proyek klip lain (Nyolong: 18 lint error), dan mengaktifkan
  `--strict` di wrapper akan memblokir render mereka. Bila wrapper dipisah
  per proyek, aktifkan `--strict` untuk proyek ini.
- `--strict-all` (fail on warnings) TIDAK akan lolos: 171 warnings.

### Bug yang ditemukan + diperbaiki selama Fase 1

- `report.json` sempat invalid JSON (extra `}`): `${ASSETS_JSON:-{}}`
  di heredoc — bash menutup ekspansi di `}` pertama, `}` kedua menjadi
  teks literal. Perbaikan: default `{}` dipindah ke inisialisasi
  `ASSETS_JSON="{}"` sebelum trap; heredoc memakai `$ASSETS_JSON`
  langsung. Terverifikasi valid di jalur preflight-gagal (exit 64) dan
  jalur render sukses (exit 0).

### Yang dilewati / tidak diuji di Fase 1

- `benchmark:baseline` belum dijalankan (beberapa render penuh — berat;
  jalankan di jendela sepi terpisah).
- Peak RSS hanya aproksimasi sampel pohon proses (interval 2 dtk);
  `/usr/bin/time` tidak ada di VM ini. Bukan angka cgroup.
- Disk preflight dan RAM guard tidak diuji dengan kondisi gagal buatan
  (tidak ada cara aman mengisi disk / menguras RAM di VM produksi) —
  logika kodenya ditinjau, bukan diuji live. Guard RAM < 800 MB sendiri
  sudah terbukti di setup lama (bukan bagian Fase 1).
- Validasi penolakan teruji live (5 kasus, semua exit 64 + report
  tertulis): QUALITY salah, FPS salah, PROFILE salah, `--workers`,
  `--quality` di argumen.
- Catatan reboot: VM restart 4 Des ~01:55 WIB di tengah Fase 1 —
  `/tmp` terhapus (draft di sana hilang; pelajaran: draft kerja di
  `~/workspace`, bukan `/tmp`), render Tawuran yang sedang jalan ikut
  tewas, dan `/home/hatch` kembali 2770 (lihat eksperimen chmod di atas).
  File proyek di disk persisten selamat semua.

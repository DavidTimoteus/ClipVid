# bench/ — Metodologi Benchmark ClipVid (tetap)

Metodologi ini menjalankan perbaikan audit ClipVid v2 §7.1 ("Benchmark satu run"):
noise VM bisa mencapai hampir 2x pada kode/spec/render yang sama, jadi angka
tunggal tidak boleh dipakai untuk klaim kecepatan maupun deteksi regresi.

## Aturan tetap

1. **3 run per engine, ambil median, laporkan min dan max.**
   Median adalah angka headline; min/max menunjukkan sebaran noise VM.
   Mean boleh dicatat sebagai pelengkap, bukan headline.
2. **Selang-seling antar-engine di hari yang sama** untuk perbandingan
   antar-engine: urutan ClipVid, HyperFrames, ClipVid, HyperFrames, …
   supaya noise VM terbagi rata dan tidak menguntungkan satu engine.
3. **Catat kondisi VM di awal setiap run:** `uptime` (load average 1/5/15 mnt)
   dan `free -m` (total/free/available). Simpan mentahnya di
   `bench/runs/<klip>_run<N>_env.txt`.
4. **Satu binary, satu spec, satu perintah** untuk semua run satu sesi:
   salin binary ke `bench/bin/clip` dulu (`cp target/release/clip
   bench/bin/clip`, verifikasi md5), lalu pakai salinan itu untuk semua run —
   supaya rebuild paralel agen lain tidak mengganggu render yang sedang jalan.
5. **Render berurutan, satu per satu — JANGAN serentak.** Jalankan via
   `setsid nohup … > bench/runs/<klip>_run<N>.log 2>&1 < /dev/null &`
   agar render selamat dari event sesi (pernah ada render mati kena SIGTERM
   saat sesi ter-compact).
6. **Dari tiap log ambil:** total wall detik (baris `wrote … in <X>s` /
   ringkasan `frames 0..N … in <X>s`) + frame count. Angka di
   `bench/results/` HARUS berasal dari log render yang benar-benar jalan —
   jangan karang angka.
7. **Simpan hasil sebagai `bench/results/<tanggal>.json`** (tanggal WIB hari
   run dimulai) dan commit ke repo.

## Kolom yang dicatat per run

| Kolom | Sumber |
|---|---|
| `wall_seconds` | baris ringkasan log render (`frames 0..N … in <X>s`) |
| `frames` | frame count dari log yang sama |
| `output_md5`, `output_bytes` | `md5sum` + `ls -l` file hasil |
| `started_at_wib`, `started_at_utc` | waktu mulai run |
| `loadavg_1m/5m/15m` | `uptime` di awal run |
| `mem_total_mb`, `mem_free_mb`, `mem_available_mb`, `swap_used_mb` | `free -m` di awal run |
| `log`, `output`, `env` | path file mentah di `bench/runs/` |

## Perintah standar (Nyolong)

```sh
cp target/release/clip bench/bin/clip   # verifikasi md5 sebelum render
./bench/bin/clip --spec crates/clipvid-spec/examples/nyolong/clip.json \
  --media-dir crates/clipvid-spec/examples/nyolong/media \
  render -o bench/runs/nyolong_run<N>.mp4
```

## Status sisi HyperFrames

Sisi HyperFrames BELUM diukur ulang di sesi 2026-12-06 (jalur lamanya belum
tentu jalan di VM ini; di luar scope sesi ini). Rujukan lama 2,5–3,3x
(ClipVid vs HyperFrames, dari `docs/history/STUDI-RUST.md` / catatan audit) dikutip sebagai
**pengukuran lama, BUKAN hasil baru** — jangan sajikan sebagai hasil sesi ini.
Perbandingan antar-engine yang sah menunggu pengukuran HyperFrames dengan
metodologi yang sama (3 run, median, selang-seling, hari yang sama).

## Hasil yang sudah ada

- `results/2026-12-06.json` — Nyolong, ClipVid 3 run (median 369,8 dtk).

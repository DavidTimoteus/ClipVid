# JSON Schema ClipVid (roadmap §6)

Schema di sini **dihasilkan dari tipe Rust** (crate `schemars`), bukan ditulis
manual — satu sumber kebenaran: struct di `crates/*/src/`. Editor (VS Code
dsb.) memakainya untuk autocomplete + menangkap salah nama field sebelum
`clip` dijalankan; CI dapat memvalidasi spec tanpa membangun fframes.

## File

| Schema | Sumber Rust | Dipakai untuk |
|---|---|---|
| `clip-spec.schema.json` | `clipvid-spec::ClipSpec` | `clip.json` (render) |
| `captions-file.schema.json` | `clipvid-spec::CaptionsFile` | word-track `*_words.captions.json` |
| `gates-spec.schema.json` | `clipvid-gates::gates::spec::GatesSpec` | spec audit (`clip gates --spec`) |
| `gates-report.schema.json` | `clipvid-gates::gates::report::GatesReport` | `gates_report.json` (output) |
| `thumbnail-spec.schema.json` | `clipvid-thumbnail::thumbnail_json::ThumbnailSpec` | `thumbnail.json` |

Setiap file membawa `$schema` (draft 2020-12), `$id` kanonis
(`raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/<file>`),
dan `title`. `$id` baru benar-benar ter-resolve setelah file ini ter-push
ke `main` — sebelum itu ia hanya pengenal kanonis, bukan link hidup.

## Regenerate

```bash
bash scripts/gen-schemas.sh
# atau per crate:
cargo test --release -p clipvid-spec --test gen_schemas
cargo test --release -p clipvid-gates --test gen_schemas
cargo test --release -p clipvid-thumbnail --test gen_schemas
```

Generatornya adalah test `gen_schemas` di tiap crate (menulis + mengunci
isi file; deterministik bila struct tidak berubah). Setelah regenerate,
cek `git diff schemas/` — harus kosong bila struct tak berubah. Validasi
spec nyata + kasus negatif:

```bash
python3 scripts/validate-schemas.py   # butuh pip package `jsonschema`
```

## Versi schema (`schema` + `$schema`)

Contoh (roadmap §6):

```json
{
  "$schema": "../../schemas/clip-spec.schema.json",
  "schema": 1,
  "clip": "nyolong"
}
```

- **`schema` (integer, opsional):** versi FORMAT file spec itu.
  **Versi saat ini = 2** untuk clip (konstanta `clipvid_spec::SCHEMA_VERSION`);
  gates-spec dan thumbnail masih v1.
  **Spec tanpa field `schema` dianggap v1** — semua spec produksi saat ini
  (Nyolong, Nenek, dst.) tidak punya field ini dan tetap valid.
  v2 hanya menambah `SegmentSpec.speed` (opsional, default 1.0) — spec v1
  me-render identik dengan hasil migrasinya.
- **`$schema` (string, opsional):** URI skema JSON file itu — dipakai
  editor untuk autocomplete; loader mengabaikannya. Isinya boleh path
  relatif (`../../schemas/clip-spec.schema.json`) atau `$id` kanonis di atas.
- **`version` di thumbnail.json BUKAN versi schema** — itu versi DESAIN
  thumbnail (mis. `"v4"`). Versi format file thumbnail adalah `schema`.

## Kebijakan versioning

| Perubahan | Tindakan |
|---|---|
| Field opsional baru (dengan default) | **Tidak bump** — spec lama tetap valid, tetap v1 |
| Deskripsi / dokumentasi schema saja | **Tidak bump** |
| Field wajib baru, field dihapus/di-rename, tipe field berubah, atau `deny_unknown_fields` baru menolak sesuatu yang dulu diterima | **Bump `schema` +1** (1 → 2 → …) dan catat di CHANGELOG/riwayat |
| Perubahan arti field yang sudah ada (tanpa ubah tipe) | **Bump** — itu perubahan pemecah juga |

Satu integer saja (tidak ada minor/patch terpisah): setiap bump berarti
"spec v(lama) tidak lagi dijamin berlaku". Bila nanti dibutuhkan evolusi
kompatibel yang tetap perlu dibedakan, tambah field `schema_minor` —
jangan menafsir ulang arti integer ini.

## Yang terjadi bila versi tak dikenal — STATUS: DIIMPLEMENTASIKAN (schema v2, 7 Des 2026)

**Loader MENOLAK `schema` yang tidak dikenal** (bukan 1, 2, atau tidak ada)
dengan pesan yang menyebut `clip migrate` — jangan render spec dari masa
depan dengan builder yang tidak paham field barunya.

`clip migrate <clip.json>` (roadmap §9.7):

```bash
clip migrate clip.json          # tampilkan diff, minta konfirmasi y/N
clip migrate clip.json --force  # tulis tanpa prompt (untuk skrip)
```

- Membaca versi lama (tidak ada = v1, atau 1) → menghasilkan v2
  (stamp `schema: 2`, `$schema` kanonis
  `https://raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/clip-spec.schema.json`).
- Menampilkan diff tingkat field sebelum menulis; TIDAK menimpa tanpa
  konfirmasi (`--force` atau jawab `y`).
- File yang sudah v2 dilaporkan tanpa perubahan; versi > 2 ditolak
  (butuh builder yang lebih baru, bukan migrate mundur).
- Output render tetap sama: file v1 tanpa `speed` ≡ hasil migrate v2
  (`speed` default 1.0) — migrate aman untuk spec produksi.

## Batas schema — aturan semantik tetap di validator Rust

JSON Schema hanya memeriksa **bentuk** (field ada, tipe benar, enum benar,
field tak dikenal ditolak di clip-spec). Yang TIDAK bisa ditangkap schema
dan tetap diperiksa `ClipSpec::validate` / validator gates / thumbnail:

- `end` < `start`, SFX di luar durasi, `voice_window` tumpang tindih,
  `total_frames` ≠ jumlah segmen + outro, file media tidak ada.
- `segments[].speed` di luar 0.25..=4.0, atau terlalu cepat untuk
  `clip_window`-nya (gameplay akan kosong di ekor segmen — semantik
  slow-mo: hanya gameplay yang diperlambat, facecam/voice/caption tetap
  1×, `frames`/`total_frames`/`scene_global_start` tidak berubah;
  lihat doc-comment `SegmentSpec.speed` di `crates/clipvid-spec/src/spec.rs`).
- VFX menutupi facecam/caption, `TODO_MEASURE` tersisa.
- Konsistensi lintas-file (cek `tools/check_spec_consistency.py`).

Schema yang hijau **bukan** pengganti `clip validate` / gerbang audit.

# JSON Schema (roadmap §6)

Satu kalimat: schema ClipVid **dihasilkan dari tipe Rust** (`schemars`),
bukan ditulis manual — lihat `schemas/README.md` (kanonis: daftar file,
cara regenerate, kebijakan versioning `schema`).

- **Generate:** `bash scripts/gen-schemas.sh` (test `gen_schemas` di
  `clipvid-spec`, `clipvid-gates`, `clipvid-thumbnail`).
- **Validasi spec nyata + negatif:** `python3 scripts/validate-schemas.py`.
- **Versi saat ini: 1** (spec tanpa field `schema` = v1). Loader saat ini
  mengabaikan `schema` — penolakan versi tak dikenal + `clip migrate`
  adalah pekerjaan terpisah (roadmap §9.7), belum diimplementasikan.
- **Batas:** schema hanya memeriksa bentuk. Aturan semantik (rentang,
  konsistensi, file media) tetap di validator Rust (`ClipSpec::validate`
  dkk.) — schema hijau bukan pengganti `clip validate` / gerbang audit.

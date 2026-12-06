//! `clip migrate` — naikkan clip.json v1 ke v2 (roadmap §9.7).
//!
//! v1 → v2 hanya men-stamp versi: field `speed` di `SegmentSpec` sudah
//! opsional-dengan-default, jadi spec v1 TANPA speed me-render IDENTIK
//! dengan hasil migrasinya (v2). Yang berubah di file: `schema: 2` +
//! `$schema` kanonis. TIDAK ada perubahan arti field lain.
//!
//! Prinsip: edit TEKS minimal (bukan re-serialize seluruh JSON) supaya
//! diff yang ditampilkan ke pengguna hanya 1–2 baris, bukan seluruh file
//! yang terformat ulang. Setelah edit, hasil di-parse ulang penuh
//! (`ClipSpec::load_str`) — bila parse gagal, migrasi dibatalkan.
//!
//! Versi yang bisa di-migrate: tidak ada (= v1) dan 1. Sudah v2 = no-op
//! (lapor, jangan tulis). Versi > 2 = tolak (butuh builder lebih baru,
//! bukan migrate mundur).

use crate::spec::{ClipSpec, SCHEMA_CANONICAL_URI, SCHEMA_VERSION};

/// Hasil migrasi satu file.
#[derive(Debug, Clone)]
pub struct Migration {
    /// Versi sebelum migrasi (1 bila field `schema` tidak ada).
    pub old_version: u32,
    /// Isi file baru (== isi lama bila `already_current`).
    pub new_text: String,
    /// Diff tingkat field untuk ditampilkan, mis. `schema: v1 -> 2`.
    pub diff: Vec<String>,
    /// True bila file sudah v2 — tidak ada yang diubah.
    pub already_current: bool,
}

/// Migrate teks clip.json ke v2. Tidak menyentuh filesystem.
pub fn migrate_spec_text(text: &str) -> Result<Migration, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("parse spec: {e}"))?;
    let obj = value
        .as_object()
        .ok_or("spec harus objek JSON tingkat atas (bukan array/nilai)")?;
    let old_version = match obj.get("schema") {
        None => 1,
        Some(serde_json::Value::Number(n)) => {
            let v = n
                .as_u64()
                .ok_or_else(|| format!("schema: {n} bukan integer yang valid"))?;
            u32::try_from(v).map_err(|_| format!("schema: {v} di luar rentang u32"))?
        }
        Some(other) => {
            return Err(format!(
                "schema: {other} bukan integer — perbaiki manual sebelum migrate"
            ));
        }
    };
    if old_version > SCHEMA_VERSION {
        return Err(format!(
            "schema: versi {old_version} lebih baru dari builder ini (v{SCHEMA_VERSION}) — \
             tidak bisa di-migrate mundur; pakai builder ClipVid yang lebih baru"
        ));
    }
    if old_version == SCHEMA_VERSION {
        return Ok(Migration {
            old_version,
            new_text: text.to_string(),
            diff: vec!["schema sudah 2 — tidak ada perubahan".to_string()],
            already_current: true,
        });
    }
    // old_version == 1: edit teks minimal untuk dua key tingkat atas.
    let old_schema_uri = obj
        .get("$schema")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let mut new_text = set_top_level_number(text, "schema", SCHEMA_VERSION)?;
    new_text = set_top_level_string(&new_text, "$schema", SCHEMA_CANONICAL_URI)?;
    // Verifikasi: hasil harus parse sebagai ClipSpec v2 yang valid.
    let spec = ClipSpec::load_str(&new_text, "hasil migrate")?;
    debug_assert_eq!(spec.schema, Some(SCHEMA_VERSION));
    let mut diff = vec![format!(
        "schema: {} -> {SCHEMA_VERSION}",
        if obj.contains_key("schema") {
            "1".to_string()
        } else {
            "(tidak ada / v1)".to_string()
        }
    )];
    diff.push(format!(
        "$schema: {} -> {SCHEMA_CANONICAL_URI}",
        old_schema_uri.as_deref().unwrap_or("(tidak ada)")
    ));
    Ok(Migration {
        old_version,
        new_text,
        diff,
        already_current: false,
    })
}

/// Cari key tingkat atas di teks JSON, kembalikan rentang nilai (byte
/// index) bila ada. Scanner kecil yang sadar string + kedalaman kurung —
/// cukup untuk objek tingkat atas clip.json (key `schema` / `$schema`
/// tidak pernah muncul di objek bersarang).
fn find_top_level_value(text: &str, key: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    // Posisi awal string key yang sedang dibaca (bila di depth 1).
    let mut str_start: Option<usize> = None;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
                if depth == 1
                    && let Some(s) = str_start
                {
                    let name = &text[s..i];
                    if name == key {
                        // Lewati spasi + ':' + spasi, lalu nilai.
                        let mut j = i + 1;
                        while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                            j += 1;
                        }
                        if j < bytes.len() && bytes[j] == b':' {
                            j += 1;
                            while j < bytes.len() && (bytes[j] as char).is_whitespace() {
                                j += 1;
                            }
                            let vstart = j;
                            // Nilai: string ("...") atau angka/bool/null.
                            let vend = if j < bytes.len() && bytes[j] == b'"' {
                                j += 1;
                                let mut esc = false;
                                while j < bytes.len() {
                                    if esc {
                                        esc = false;
                                    } else if bytes[j] == b'\\' {
                                        esc = true;
                                    } else if bytes[j] == b'"' {
                                        break;
                                    }
                                    j += 1;
                                }
                                j + 1 // sesudah '"' penutup
                            } else {
                                while j < bytes.len()
                                    && !(bytes[j] as char).is_whitespace()
                                    && bytes[j] != b','
                                    && bytes[j] != b'}'
                                {
                                    j += 1;
                                }
                                j
                            };
                            return Some((vstart, vend));
                        }
                    }
                }
                str_start = None;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                if depth == 1 {
                    str_start = Some(i + 1);
                }
            }
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Sisipkan `"key": <value>` tepat sesudah `{` pembuka objek tingkat atas.
/// Bila file pretty-printed (baris baru sesudah `{`), ikuti indent baris
/// pertama supaya hasilnya tetap rapi; bila satu baris, sisipkan inline.
fn insert_top_level_key(text: &str, key: &str, value_json: &str) -> Result<String, String> {
    let open = text
        .find('{')
        .ok_or("spec tidak punya '{' pembuka objek tingkat atas")?;
    let after = &text[open + 1..];
    let mut out = String::with_capacity(text.len() + key.len() + value_json.len() + 8);
    out.push_str(&text[..open + 1]);
    if let Some(rest) = after.strip_prefix('\n') {
        // Indent = whitespace awal baris pertama.
        let first_line = rest.lines().next().unwrap_or("");
        let indent: String = first_line
            .chars()
            .take_while(|c| *c == ' ' || *c == '\t')
            .collect();
        out.push('\n');
        out.push_str(&indent);
        out.push_str(&format!("\"{key}\": {value_json},"));
    } else {
        out.push_str(&format!("\"{key}\": {value_json}, "));
    }
    out.push_str(after);
    Ok(out)
}

fn set_top_level_number(text: &str, key: &str, n: u32) -> Result<String, String> {
    match find_top_level_value(text, key) {
        Some((s, e)) => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..s]);
            out.push_str(&n.to_string());
            out.push_str(&text[e..]);
            Ok(out)
        }
        None => insert_top_level_key(text, key, &n.to_string()),
    }
}

fn set_top_level_string(text: &str, key: &str, s: &str) -> Result<String, String> {
    let value_json = serde_json::to_string(s).map_err(|e| format!("encode {key}: {e}"))?;
    match find_top_level_value(text, key) {
        Some((vs, ve)) => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..vs]);
            out.push_str(&value_json);
            out.push_str(&text[ve..]);
            Ok(out)
        }
        None => insert_top_level_key(text, key, &value_json),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nyolong_text() -> String {
        let base =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/nyolong/clip.json");
        std::fs::read_to_string(base).expect("contoh Nyolong harus ada")
    }

    /// Migrate v1 (tanpa `schema`) -> v2: stamp + URI kanonis, diff tampil,
    /// dan isi lain TIDAK berubah (bandingkan Value tanpa schema/$schema).
    #[test]
    fn migrate_v1_stamps_v2_and_keeps_rest() {
        let old = nyolong_text();
        let m = migrate_spec_text(&old).expect("migrate v1 harus berhasil");
        assert_eq!(m.old_version, 1);
        assert!(!m.already_current);
        assert_eq!(m.diff.len(), 2);
        assert!(m.diff[0].contains("-> 2"));
        assert!(m.diff[1].contains(SCHEMA_CANONICAL_URI));
        // Isi lain identik (abaikan dua key yang memang diubah).
        let mut old_v: serde_json::Value = serde_json::from_str(&old).unwrap();
        let mut new_v: serde_json::Value = serde_json::from_str(&m.new_text).unwrap();
        for v in [&mut old_v, &mut new_v] {
            let o = v.as_object_mut().unwrap();
            o.remove("schema");
            o.remove("$schema");
        }
        assert_eq!(old_v, new_v, "migrate tidak boleh mengubah isi lain");
        // Hasil parse sebagai ClipSpec v2 + render-identik: tanpa speed di
        // v1, semua segmen default 1.0 — sama seperti sebelum migrate.
        let spec = ClipSpec::load_str(&m.new_text, "migrated").unwrap();
        assert_eq!(spec.schema, Some(2));
        assert!(spec.segments.iter().all(|s| s.speed == 1.0));
        assert_eq!(spec.total_frames, 1014);
    }

    /// Migrate file yang sudah punya `schema: 1` eksplisit.
    #[test]
    fn migrate_explicit_v1() {
        let old = nyolong_text().replacen(
            "\"clip\":\"nyolong\"",
            "\"schema\":1,\"clip\":\"nyolong\"",
            1,
        );
        let m = migrate_spec_text(&old).expect("migrate schema:1 harus berhasil");
        assert_eq!(m.old_version, 1);
        assert!(!m.already_current);
        assert!(m.new_text.contains("\"schema\": 2") || m.new_text.contains("\"schema\":2"));
    }

    /// File sudah v2 = no-op (jangan tulis ulang).
    #[test]
    fn migrate_v2_is_noop() {
        let old = nyolong_text().replacen(
            "\"clip\":\"nyolong\"",
            &format!("\"schema\":2,\"$schema\":\"{SCHEMA_CANONICAL_URI}\",\"clip\":\"nyolong\""),
            1,
        );
        let m = migrate_spec_text(&old).expect("migrate v2 harus berhasil");
        assert!(m.already_current);
        assert_eq!(m.new_text, old);
    }

    /// Versi masa depan (> 2) ditolak — migrate bukan jalan mundur.
    #[test]
    fn migrate_future_version_is_rejected() {
        let old = nyolong_text().replacen(
            "\"clip\":\"nyolong\"",
            "\"schema\":99,\"clip\":\"nyolong\"",
            1,
        );
        let err = migrate_spec_text(&old).expect_err("schema 99 harus ditolak");
        assert!(err.contains("99"), "pesan harus menyebut versinya: {err}");
    }

    /// File pretty-printed: insert mengikuti indent, hasil tetap valid.
    #[test]
    fn migrate_pretty_printed_file() {
        let value: serde_json::Value = serde_json::from_str(&nyolong_text()).unwrap();
        let pretty = serde_json::to_string_pretty(&value).unwrap();
        let m = migrate_spec_text(&pretty).expect("migrate pretty harus berhasil");
        let spec = ClipSpec::load_str(&m.new_text, "pretty migrated").unwrap();
        assert_eq!(spec.schema, Some(2));
        // Kedua key disisipkan sesudah `{` dengan indent 2 spasi
        // ($schema dulu karena disisipkan terakhir — urutan key tidak
        // berarti, yang penting rapi + valid).
        assert!(m.new_text.starts_with(
            "{\n  \"$schema\": \"https://raw.githubusercontent.com/DavidTimoteus/ClipVid/main/schemas/clip-spec.schema.json\",\n  \"schema\": 2,"
        ));
    }
}

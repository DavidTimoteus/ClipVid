//! Fase 5b — tipe laporan gerbang + pembulatan gaya Python.
//!
//! Struktur JSON laporan Rust MIRROR `gates_report.json` Python:
//! tiap gerbang = {id, name, status, summary, evidence, checks, notes}
//! (+ `elapsed_s` diisi runner); tiap check = {name, ok, + angka}.
//! Field `ok` boleh null (cek informatif) — karena itu `Option<bool>`.

use serde::Serialize;
use serde_json::{Value, json};

/// Satu cek di dalam gerbang: nama + ok + angka-angka (apa saja).
/// Dibangun sebagai `serde_json::Value` supaya urutan field + nama field
/// sama persis dengan dict Python (name, ok, lalu angka).
pub fn check(name: &str, ok: Option<bool>, extra: Vec<(&str, Value)>) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("name".to_string(), json!(name));
    m.insert(
        "ok".to_string(),
        match ok {
            Some(b) => json!(b),
            None => Value::Null,
        },
    );
    for (k, v) in extra {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

/// Hasil satu gerbang — mirror dict yang dikembalikan tiap `gate_*` Python.
#[derive(Debug, Clone, Serialize)]
pub struct GateResult {
    pub id: String,
    pub name: String,
    pub status: String,
    pub summary: String,
    pub evidence: Value,
    #[serde(default)]
    pub checks: Vec<Value>,
    #[serde(default)]
    pub notes: Vec<String>,
    /// Diisi runner (detik, 1 desimal — sama seperti run_gates.py).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_s: Option<f64>,
}

impl GateResult {
    pub fn new(
        id: &str,
        name: &str,
        status: &str,
        summary: String,
        evidence: Value,
        checks: Vec<Value>,
        notes: Vec<String>,
    ) -> Self {
        GateResult {
            id: id.to_string(),
            name: name.to_string(),
            status: status.to_string(),
            summary,
            evidence,
            checks,
            notes,
            elapsed_s: None,
        }
    }

    /// Serialisasi ke `serde_json::Value` (untuk merge laporan).
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("GateResult selalu bisa di-JSON-kan")
    }
}

/// Pembulatan gaya Python `round(x, nd)` = round-half-even (banker).
/// Rust `.round()` = half-away-from-zero — TIDAK sama (mis. round(2.5, 0):
/// Python 2, Rust 3; round(12.95, 1): Python 12.9, Rust 13.0).
///
/// Implementasi: format desimal Rust membulatkan nilai double yang sama
/// persis ke digit yang diminta (pembulatan benar ke terdekat, tie ke
/// genap — sama seperti `repr`/`round` CPython yang memakai dtoa yang
/// benar), lalu parse kembali. Diverifikasi unit test melawan nilai
/// `round()` Python yang diukur langsung (lihat tests di bawah).
pub fn py_round(x: f64, nd: u32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    // -0.0 -> 0.0 (Python round(-0.0, n) = -0.0; JSON menulis -0.0 juga,
    // tapi serde_json menulis -0.0 sama; biarkan apa adanya bila muncul).
    format!("{x:.prec$}", prec = nd as usize)
        .parse::<f64>()
        .unwrap_or(x)
}

/// Format float gaya Python untuk summary (`f"{x}"`): -14.3 -> "-14.3",
/// -14.0 -> "-14.0", None -> "None". Rust `{}` untuk f64 menulis "-14"
/// untuk -14.0 — TIDAK sama dengan Python. Dipakai di summary G3.
pub fn py_float_str(x: f64) -> String {
    if x == x.trunc() && x.is_finite() {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}

/// Format float gaya Python untuk f-string `{x:.2f}` (dipakai note G3).
pub fn py_fmt2(x: f64) -> String {
    format!("{x:.2}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_round_matches_python_measured_values() {
        // Nilai round() Python yang diukur langsung (python3, 5 Des 2026).
        // Kasus jebakan half-even: 12.95->12.9, 2.675->2.67, 0.125->0.12.
        let cases: &[(f64, u32, f64)] = &[
            (46.75, 1, 46.8),
            (12.95, 1, 12.9),
            (0.125, 1, 0.1),
            (0.125, 2, 0.12),
            (2.675, 1, 2.7),
            (2.675, 2, 2.67),
            (1.005, 2, 1.0),
            (0.145, 2, 0.14),
            (38.655, 2, 38.66),
            (70.05, 1, 70.0),
            (12.25, 1, 12.2),
            (-14.355, 2, -14.36),
            (-4.375, 2, -4.38),
            (0.045, 2, 0.04),
            (20.85, 1, 20.9),
            (0.2318, 3, 0.232),
        ];
        for (x, nd, want) in cases {
            assert_eq!(
                py_round(*x, *nd),
                *want,
                "py_round({x}, {nd}) harus {want} (Python)"
            );
        }
    }

    #[test]
    fn py_round_half_even_exact_ties() {
        // 2.5/3.5/0.5 persis di biner — tie ke genap.
        assert_eq!(py_round(2.5, 0), 2.0);
        assert_eq!(py_round(3.5, 0), 4.0);
        assert_eq!(py_round(0.5, 0), 0.0);
        assert_eq!(py_round(-2.5, 0), -2.0);
    }

    #[test]
    fn py_float_str_matches_python_fstring() {
        assert_eq!(py_float_str(-14.0), "-14.0");
        assert_eq!(py_float_str(-14.3), "-14.3");
        assert_eq!(py_float_str(-4.37), "-4.37");
        assert_eq!(py_float_str(0.5), "0.5");
    }
}

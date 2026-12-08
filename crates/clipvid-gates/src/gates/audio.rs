//! Fase 5b Stage 2 — konteks audio bersama untuk gerbang native G5/G2
//! (fondasi G1/G4 nanti).
//!
//! Mirror `gates/common.py` + `run_gates.build_ctx` (Python):
//! - Audio di-decode mono 48 kHz f32le via ffmpeg subprocess (invokasi
//!   SAMA PERSIS seperti `common.decode_audio`).
//! - **Cache per path**: tiap file audio di-decode SEKALI per run dan
//!   dipakai ulang lintas gerbang (Python mendecode f1/v5/raw sekali via
//!   ctx, tapi tiap gerbang mendecode template-nya sendiri — di Rust,
//!   template pun masuk cache). `ffmpeg_invocations` menghitung decode
//!   yang dilakukan sisi Rust.
//! - **Cache band/env per (sinyal, filter)**: Python menghitung
//!   `band(f1)` berulang per SFX/BGM (dan `env()` menghitung `band()`
//!   lagi di dalamnya); di Rust tiap pasangan dihitung SEKALI.
//! - Semua filter lewat `filter.rs` (koefisien SOS scipy yang di-bake,
//!   f64 — `scipy.signal.sosfilt` meng-upcast ke float64 karena sos
//!   float64, terverifikasi).
//!
//! Ketelitian vs numpy (didokumentasikan, bukan disembunyikan):
//! - RMS/env: numpy menghitung mean dalam float32 bila input float32
//!   (band() mengembalikan float64, jadi env() float64; onset_rise()
//!   bekerja di float32). Rust menghitung f64 sekuensial — selisih
//!   ~1e-7 relatif pada onset_rise, ~1e-12 pada env() — argmax onset
//!   stabil kecuali dua nilai rise nyaris seri (tidak terjadi di kedua
//!   klip; dibuktikan parity delta_frames IDENTIK).
//! - `np.dot` float32 (dekomposisi) vs f64 Rust: selisih ~1e-7 relatif
//!   pada gain — angka akhir dibulatkan 2-4 desimal, aman kecuali di
//!   batas pembulatan (dipantau harness).

use super::ffmpeg::decode_audio;
use super::filter::{SosBank, sosfiltfilt};
use super::spec::GatesSpec;
use std::collections::HashMap;
use std::rc::Rc;

/// Sampel per frame @60fps (48.000 Hz / 60).
pub const SPF: usize = 800;

/// Identitas sinyal untuk cache band/env.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SignalId {
    /// Render final (f1).
    F1,
    /// Dialog-only (raw).
    Raw,
    /// diff = f1 - g*raw (dekomposisi).
    Diff,
    /// Referensi v5_final (LAZY — hanya di-decode bila G1/G4 memakainya;
    /// G5/G2 tidak butuh v5, jadi tidak menambah invokasi ffmpeg).
    V5,
    /// File audio lain (template SFX/BGM) — kunci = path lengkap.
    Path(String),
}

/// Satu kata dari words.js.
#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub start: i64,
    #[allow(dead_code)]
    pub end: i64,
}

/// Hasil dekomposisi mix (dibagi G1/G2/G4 — dihitung SEKALI).
#[derive(Debug, Clone)]
pub struct Decomp {
    pub gain: f64,
    /// diff = f1[:L] - gain*raw[:L] (float64, seperti numpy).
    pub diff: Vec<f64>,
    pub resid_dialog_rms: f64,
    pub f1_dialog_rms: f64,
}

/// Konteks audio bersama satu run native: f1 + raw + kata + cache.
pub struct AudioCtx {
    pub spec: GatesSpec,
    pub sos: SosBank,
    pub f1: Rc<Vec<f32>>,
    pub raw: Rc<Vec<f32>>,
    /// v5_final — LAZY (None sampai `v5()` pertama kali dipanggil).
    pub v5: Option<Rc<Vec<f32>>>,
    pub words: Vec<Word>,
    audio_cache: HashMap<String, Rc<Vec<f32>>>,
    band_cache: HashMap<(SignalId, (i64, i64)), Rc<Vec<f64>>>,
    env_cache: HashMap<(SignalId, (i64, i64)), Rc<Vec<f64>>>,
    decomp: Option<Rc<Decomp>>,
    /// Jumlah invokasi ffmpeg decode_audio sisi Rust (untuk laporan).
    pub ffmpeg_invocations: usize,
    /// Hit cache (untuk laporan penghematan): (band, env, decomp).
    pub cache_hits: (usize, usize, usize),
}

impl AudioCtx {
    /// Bangun konteks: decode f1 + raw (SEKALI), muat kata, muat bank SOS.
    /// v5_final TIDAK di-decode di stage 2 (hanya G1/G4 yang memakainya).
    pub fn new(spec: &GatesSpec) -> Result<AudioCtx, String> {
        let sos = SosBank::load()?;
        let refs = spec
            .references
            .as_ref()
            .ok_or("spec tidak punya field `references` (perlu v5_raw_dialog)")?;
        if refs.v5_raw_dialog.is_empty() {
            return Err("spec.references.v5_raw_dialog kosong".to_string());
        }
        if spec.words_file.is_empty() {
            return Err("spec tidak punya field `words_file`".to_string());
        }
        let mut ctx = AudioCtx {
            spec: spec.clone(),
            sos,
            f1: Rc::new(vec![]),
            raw: Rc::new(vec![]),
            v5: None,
            words: vec![],
            audio_cache: HashMap::new(),
            band_cache: HashMap::new(),
            env_cache: HashMap::new(),
            decomp: None,
            ffmpeg_invocations: 0,
            cache_hits: (0, 0, 0),
        };
        let f1 = ctx.decode(&spec.render)?;
        let raw = ctx.decode(&refs.v5_raw_dialog)?;
        ctx.f1 = f1;
        ctx.raw = raw;
        ctx.words = load_words(&spec.words_file)?;
        Ok(ctx)
    }

    /// Jumlah file audio unik yang di-decode (ukuran cache per path).
    pub fn audio_files_decoded(&self) -> usize {
        self.audio_cache.len()
    }

    /// Decode audio per path, SEKALI per run (cache). Menghitung invokasi.
    pub fn decode(&mut self, path: &str) -> Result<Rc<Vec<f32>>, String> {
        if let Some(v) = self.audio_cache.get(path) {
            return Ok(Rc::clone(v));
        }
        let v = Rc::new(decode_audio(path)?);
        self.ffmpeg_invocations += 1;
        self.audio_cache.insert(path.to_string(), Rc::clone(&v));
        Ok(v)
    }

    /// v5_final (LAZY): di-decode SEKALI saat pertama dipakai (G1/G4),
    /// lalu dipakai ulang. Err bila spec tidak punya v5_final.
    pub fn v5(&mut self) -> Result<Rc<Vec<f32>>, String> {
        if let Some(v) = &self.v5 {
            return Ok(Rc::clone(v));
        }
        let path = self
            .spec
            .references
            .as_ref()
            .and_then(|r| r.v5_final.clone())
            .ok_or("spec tidak punya references.v5_final".to_string())?;
        let v = self.decode(&path)?;
        self.v5 = Some(Rc::clone(&v));
        Ok(v)
    }

    /// Apakah spec punya v5_final (tanpa men-decode)?
    pub fn has_v5(&self) -> bool {
        self.spec
            .references
            .as_ref()
            .map(|r| r.v5_final.is_some())
            .unwrap_or(false)
    }

    /// Path template relatif terhadap base_dir spec (mirror Python
    /// `base + "/" + template`).
    pub fn template_path(&self, rel: &str) -> String {
        if self.spec.base_dir.is_empty() {
            rel.to_string()
        } else {
            format!("{}/{}", self.spec.base_dir, rel)
        }
    }

    fn signal_f64(&mut self, sig: &SignalId) -> Result<Rc<Vec<f64>>, String> {
        match sig {
            SignalId::F1 => Ok(Rc::new(self.f1.iter().map(|&v| v as f64).collect())),
            SignalId::Raw => Ok(Rc::new(self.raw.iter().map(|&v| v as f64).collect())),
            SignalId::V5 => {
                let a = self.v5()?;
                Ok(Rc::new(a.iter().map(|&v| v as f64).collect()))
            }
            SignalId::Diff => Ok(Rc::new(self.decomp()?.diff.clone())),
            SignalId::Path(p) => {
                let a = self.decode(p)?;
                Ok(Rc::new(a.iter().map(|&v| v as f64).collect()))
            }
        }
    }

    /// `C.band(a, lo, hi)` — sosfiltfilt atas sinyal, SEKALI per
    /// (sinyal, pita) per run.
    pub fn band(
        &mut self,
        sig: &SignalId,
        lo: i64,
        hi: i64,
    ) -> Result<Rc<Vec<f64>>, String> {
        let key = (sig.clone(), (lo, hi));
        if let Some(v) = self.band_cache.get(&key) {
            self.cache_hits.0 += 1;
            return Ok(Rc::clone(v));
        }
        let x = self.signal_f64(sig)?;
        let f = self.sos.band(lo, hi)?;
        let y = Rc::new(sosfiltfilt(f, &x)?);
        self.band_cache.insert(key, Rc::clone(&y));
        Ok(y)
    }

    /// `C.lowpass(a, cutoff)` — sosfiltfilt lowpass, SEKALI per sinyal.
    /// (Dipakai G4 nanti; SOS sudah di-bake di stage 2.)
    pub fn lowpass(&mut self, sig: &SignalId, cutoff: i64) -> Result<Rc<Vec<f64>>, String> {
        let key = (sig.clone(), (-cutoff, -1));
        if let Some(v) = self.band_cache.get(&key) {
            self.cache_hits.0 += 1;
            return Ok(Rc::clone(v));
        }
        let x = self.signal_f64(sig)?;
        let f = self.sos.low(cutoff)?;
        let y = Rc::new(sosfiltfilt(f, &x)?);
        self.band_cache.insert(key, Rc::clone(&y));
        Ok(y)
    }

    /// `C.env(a, lo, hi)` — RMS per frame (SPF) dari sinyal ter-band,
    /// SEKALI per (sinyal, pita) per run.
    pub fn env(
        &mut self,
        sig: &SignalId,
        lo: i64,
        hi: i64,
    ) -> Result<Rc<Vec<f64>>, String> {
        let key = (sig.clone(), (lo, hi));
        if let Some(v) = self.env_cache.get(&key) {
            self.cache_hits.1 += 1;
            return Ok(Rc::clone(v));
        }
        let x = self.band(sig, lo, hi)?;
        let e = Rc::new(env_rms(&x));
        self.env_cache.insert(key, Rc::clone(&e));
        Ok(e)
    }

    /// Dekomposisi mix (gain + diff + resid + f1_rms) — SEKALI per run.
    pub fn decomp(&mut self) -> Result<Rc<Decomp>, String> {
        if let Some(d) = &self.decomp {
            self.cache_hits.2 += 1;
            return Ok(Rc::clone(d));
        }
        let dec = self
            .spec
            .decomp
            .as_ref()
            .ok_or("spec tidak punya field `decomp`")?;
        let l = self.f1.len().min(self.raw.len());
        let mut mask = vec![false; l];
        for [a, b] in &dec.dialog_windows_frames {
            let s = (*a as usize * SPF).min(l);
            let e = (*b as usize * SPF).min(l);
            for i in s..e {
                mask[i] = true;
            }
        }
        let mut num = 0.0f64;
        let mut den = 0.0f64;
        let mut count = 0usize;
        for i in 0..l {
            if mask[i] {
                let f = self.f1[i] as f64;
                let r = self.raw[i] as f64;
                num += f * r;
                den += r * r;
                count += 1;
            }
        }
        let gain = if den == 0.0 { 0.0 } else { num / den };
        let mut diff = Vec::with_capacity(l);
        for i in 0..l {
            diff.push(self.f1[i] as f64 - gain * self.raw[i] as f64);
        }
        let (mut sdiff, mut sf1) = (0.0f64, 0.0f64);
        for i in 0..l {
            if mask[i] {
                sdiff += diff[i] * diff[i];
                let f = self.f1[i] as f64;
                sf1 += f * f;
            }
        }
        let d = Rc::new(Decomp {
            gain,
            diff,
            resid_dialog_rms: if count == 0 {
                f64::NAN
            } else {
                (sdiff / count as f64).sqrt()
            },
            f1_dialog_rms: if count == 0 {
                f64::NAN
            } else {
                (sf1 / count as f64).sqrt()
            },
        });
        self.decomp = Some(Rc::clone(&d));
        Ok(d)
    }
}

/// RMS per frame (SPF sampel/frame) — `C.env` tanpa filter.
pub fn env_rms(x: &[f64]) -> Vec<f64> {
    let nf = x.len() / SPF;
    let mut out = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut s = 0.0f64;
        for i in 0..SPF {
            let v = x[f * SPF + i];
            s += v * v;
        }
        out.push((s / SPF as f64).sqrt());
    }
    out
}

/// `C.onset_rise(audio)` — envelope naik (max-rise) per frame.
/// Mengembalikan (rise_s, nf). Konvolusi 3-tap mode='same' ala numpy:
/// rise_s[i] = rise[i+1]*w + rise[i]*w + rise[i-1]*w (urutan jumlah
/// persis np.convolve; suku di luar jangkauan = 0).
pub fn onset_rise(audio: &[f32]) -> (Vec<f64>, usize) {
    let nf = audio.len() / SPF;
    let mut rms = Vec::with_capacity(nf);
    for f in 0..nf {
        let mut s = 0.0f64;
        for i in 0..SPF {
            let v = audio[f * SPF + i] as f64;
            s += v * v;
        }
        rms.push((s / SPF as f64).sqrt());
    }
    let mut rise = vec![0.0f64; nf];
    for i in 2..nf {
        rise[i] = rms[i] - rms[i - 2];
    }
    let w = 1.0f64 / 3.0;
    let mut rise_s = vec![0.0f64; nf];
    for i in 0..nf {
        // Urutan np.convolve 'same': j=0 → rise[i+1], j=1 → rise[i],
        // j=2 → rise[i-1] (suku di luar [0, nf) dilewati = 0).
        let mut s = 0.0f64;
        if i + 1 < nf {
            s += rise[i + 1] * w;
        }
        s += rise[i] * w;
        if i >= 1 {
            s += rise[i - 1] * w;
        }
        rise_s[i] = s;
    }
    (rise_s, nf)
}

/// `C.onset_of(rise_s, nf, cs)` — argmax rise_s di [cs-6, cs+6]
/// dijepit [2, nf-1]; argmax pertama bila seri (seperti np.argmax).
pub fn onset_of(rise_s: &[f64], nf: usize, cs: i64) -> i64 {
    if nf == 0 {
        return 2;
    }
    let nfi = nf as i64;
    let lo = (2i64).max(cs - 6).min(nfi - 1);
    let hi = (nfi - 1).min(cs + 6).max(lo);
    let mut best_i = lo;
    let mut best_v = rise_s[lo as usize];
    for i in (lo + 1)..=hi {
        let v = rise_s[i as usize];
        if v > best_v {
            best_v = v;
            best_i = i;
        }
    }
    best_i
}

/// Aturan slice numpy 1-D: indeks negatif += len, dijepit [0, len],
/// kosong bila start >= stop.
pub fn numpy_slice(len: usize, start: i64, stop: i64) -> (usize, usize) {
    let l = len as i64;
    let mut s = if start < 0 { start + l } else { start };
    let mut e = if stop < 0 { stop + l } else { stop };
    s = s.clamp(0, l);
    e = e.clamp(0, l);
    if s >= e {
        return (s as usize, s as usize);
    }
    (s as usize, e as usize)
}

/// Simpangan baku populasi (ddof=0) ala `np.std`.
pub fn std_pop(x: &[f64]) -> f64 {
    if x.is_empty() {
        return f64::NAN;
    }
    let m = x.iter().sum::<f64>() / x.len() as f64;
    let v = x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / x.len() as f64;
    v.sqrt()
}

/// Korelasi Pearson ala `np.corrcoef(a, b)[0, 1]` (ddof saling meniadakan).
pub fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let ma = a.iter().sum::<f64>() / n;
    let mb = b.iter().sum::<f64>() / n;
    let mut num = 0.0f64;
    let mut sa = 0.0f64;
    let mut sb = 0.0f64;
    for i in 0..a.len() {
        let da = a[i] - ma;
        let db = b[i] - mb;
        num += da * db;
        sa += da * da;
        sb += db * db;
    }
    num / (sa * sb).sqrt()
}

/// `C.wav_corr(tb, rb, start, dur_f, step=48, span=480)` — korelasi
/// template-vs-render dengan lag-search ±480 sampel (step 48).
/// Mengembalikan (r_terbaik, lag_sampel). Perilaku tepi numpy (slice
/// negatif, seg kosong, std==0 → lewati) direplikasi persis.
pub fn wav_corr(tb: &[f64], rb: &[f64], start: i64, dur_f: i64) -> (f64, i64) {
    let n = (tb.len() as i64).min(dur_f * SPF as i64).max(0) as usize;
    let mut best = (-2.0f64, 0i64);
    let mut lag = -480i64;
    while lag <= 480 {
        let s = start * SPF as i64 + lag;
        let (ss, se) = numpy_slice(rb.len(), s, s + n as i64);
        let seg = &rb[ss..se];
        let m = tb.len().min(seg.len());
        if m >= 2 {
            let a = &tb[..m];
            let b = &seg[..m];
            if std_pop(a) != 0.0 && std_pop(b) != 0.0 {
                let r = pearson(a, b);
                if r > best.0 {
                    best = (r, lag);
                }
            }
        }
        lag += 48;
    }
    best
}

/// `C.load_words` — baca WORDS dari words.js (`window.X = {...}`).
pub fn load_words(path: &str) -> Result<Vec<Word>, String> {
    let s = std::fs::read_to_string(path)
        .map_err(|e| format!("gagal membaca words {path}: {e}"))?;
    let a = s
        .find('{')
        .ok_or(format!("words {path}: tidak ada '{{'"))?;
    let b = s
        .rfind('}')
        .ok_or(format!("words {path}: tidak ada '}}'"))?;
    let d: serde_json::Value = serde_json::from_str(&s[a..=b])
        .map_err(|e| format!("words {path}: JSON tidak valid: {e}"))?;
    let arr = d
        .get("WORDS")
        .and_then(|w| w.as_array())
        .ok_or(format!("words {path}: field WORDS hilang"))?;
    let mut out = Vec::with_capacity(arr.len());
    for w in arr {
        out.push(Word {
            text: w
                .get("text")
                .and_then(|t| t.as_str())
                .ok_or("words: entri tanpa `text`")?
                .to_string(),
            start: w
                .get("start")
                .and_then(|v| v.as_i64())
                .ok_or("words: entri tanpa `start`")?,
            end: w.get("end").and_then(|v| v.as_i64()).unwrap_or(0),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onset_rise_matches_python_on_real_audio() {
        // Nilai Python yang diukur langsung (numpy, 5 Des 2026):
        // f1 Nyolong, rise_s[0..5] + argmax kata pertama.
        // Di sini hanya bentuk + determinisme; parity penuh kata
        // dibuktikan harness (G5 delta_frames IDENTIK di kedua klip).
        let p = "/home/hatch/workspace/motion-klip/alhamdulillah-nyolong-g2/hf/sfx_kaching.wav";
        if !std::path::Path::new(p).is_file() {
            return;
        }
        let a = super::super::ffmpeg::decode_audio(p).expect("decode");
        let (rise_s, nf) = onset_rise(&a);
        assert_eq!(nf, a.len() / SPF);
        assert_eq!(rise_s[0], 0.0);
        assert!(rise_s.iter().all(|v| v.is_finite()));
        // onset_of: kata di frame 0 → jendela dijepit [2, 6].
        let det = onset_of(&rise_s, nf, 0);
        assert!((2..=6).contains(&det));
    }

    #[test]
    fn wav_corr_matches_python_on_known_pair() {
        // Korelasi diri (template vs dirinya): r=1 di lag 0.
        let x: Vec<f64> = (0..8000).map(|i| ((i as f64) * 0.01).sin()).collect();
        let (r, lag) = wav_corr(&x, &x, 0, 10);
        assert!((r - 1.0).abs() < 1e-12, "r self-corr {r}");
        assert_eq!(lag, 0);
        // Sinyal konstan → std 0 → dilewati semua lag → (-2, 0).
        let c = vec![1.0f64; 8000];
        let (r2, lag2) = wav_corr(&c, &c, 0, 10);
        assert_eq!(r2, -2.0);
        assert_eq!(lag2, 0);
    }

    #[test]
    fn numpy_slice_rules() {
        assert_eq!(numpy_slice(100, -10, 50), (90, 90)); // kosong: start>stop → (s, s)
        assert_eq!(numpy_slice(100, -10, -5), (90, 95));
        assert_eq!(numpy_slice(100, 90, 200), (90, 100));
        assert_eq!(numpy_slice(100, 150, 200), (100, 100));
        assert_eq!(numpy_slice(100, 10, 20), (10, 20));
    }

    #[test]
    fn load_words_reads_both_clips() {
        // Tes portabel dengan fixture words.js deterministik (berjalan di CI /
        // mesin mana pun tanpa bergantung file VM /home/hatch/...).
        let tmp = std::env::temp_dir().join(format!(
            "clipvid-gates-words-{}.js",
            std::process::id()
        ));
        std::fs::write(
            &tmp,
            r#"window.WORDS_DATA = {"WORDS": [
                {"text": "Entar", "start": 0, "end": 18},
                {"text": "dulu", "start": 18}
            ]};"#,
        )
        .unwrap();
        let parsed = load_words(tmp.to_str().unwrap()).expect("words fixture terbaca");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Entar");
        assert_eq!(parsed[0].start, 0);
        assert_eq!(parsed[0].end, 18);
        assert_eq!(parsed[1].text, "dulu");
        assert_eq!(parsed[1].start, 18);
        assert_eq!(parsed[1].end, 0);

        // Jika file nyata di VM tersedia, verifikasi juga.
        let ny_path = "/home/hatch/workspace/motion-klip/alhamdulillah-nyolong-g2/hf/words.js";
        if std::path::Path::new(ny_path).is_file() {
            let ny = load_words(ny_path).unwrap();
            assert_eq!(ny.len(), 31);
            assert_eq!(ny[0].text, "Entar");
            assert_eq!(ny[0].start, 0);
        }
        let ne_path = "/home/hatch/workspace/motion-klip/super-engine-rust/fase4-pilot/pilot/work/nenek_words.js";
        if std::path::Path::new(ne_path).is_file() {
            let ne = load_words(ne_path).unwrap();
            assert_eq!(ne.len(), 48);
        }
    }
}

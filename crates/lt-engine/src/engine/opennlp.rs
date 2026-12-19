//! Port of the OpenNLP 1.5 maxent stack that LanguageTool's English chunker
//! uses (`TokenizerME`, `POSTaggerME`, `ChunkerME`, Apache OpenNLP,
//! Apache-2.0; LT uses opennlp-tools 1.9.5 against the 1.5-era models).
//!
//! The models are the `edu.washington.cs.knowitall` repackage of OpenNLP
//! 1.5.0: `pos.model`, `token.model`, `chunker.model` in the old raw
//! `BinaryGISModelReader` format, plus `tags.tagdict`. They are read here as
//! they are.
//!
//! Floating-point parity: Java's `StrictMath.exp` is the fdlibm `exp`
//! (JDK 17+), ported below as [`fdlibm_exp`]; `StrictMath.log` is native, as
//! is Rust's `f64::ln`, so both run the same glibc code.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// fdlibm exp (StrictMath.exp since JDK 15)
// ---------------------------------------------------------------------------

/// fdlibm `exp`, bit-compatible with Java's `StrictMath.exp`.
pub fn fdlibm_exp(x: f64) -> f64 {
    const HUGE: f64 = 1.0e+300;
    const TWOM1000: f64 = 9.33263618503218878990e-302; // 2^-1000
    const O_THRESHOLD: f64 = 7.09782712893383973096e+02;
    const U_THRESHOLD: f64 = -7.45133219101941108420e+02;
    const LN2_HI: f64 = 6.93147180369123816490e-01; // 0x1.62e42feep-1
    const LN2_LO: [f64; 2] = [1.90821492927058770002e-10, -1.90821492927058770002e-10];
    const INVLN2: f64 = 1.44269504088896338700e+00;
    const P1: f64 = 1.66666666666666019037e-01;
    const P2: f64 = -2.77777777770155933842e-03;
    const P3: f64 = 6.61375632143793436117e-05;
    const P4: f64 = -1.65339022054652515390e-06;
    const P5: f64 = 4.13813679705723846039e-08;

    let mut k: i32 = 0;
    let xsb: i32;
    let mut x = x;
    let hx_full = (x.to_bits() >> 32) as i32;
    xsb = (hx_full >> 31) & 1;
    let hx = hx_full & 0x7fff_ffff; // high word of |x|

    if hx >= 0x4086_2E42 {
        if hx >= 0x7ff0_0000 {
            if ((hx & 0xfffff) != 0) || ((x.to_bits() & 0xffff_ffff) != 0) {
                return x + x; // NaN
            }
            return if xsb == 0 { x } else { 0.0 };
        }
        if x > O_THRESHOLD {
            return HUGE * HUGE; // overflow
        }
        if x < U_THRESHOLD {
            return TWOM1000 * TWOM1000; // underflow
        }
    }

    let mut hi: f64 = 0.0;
    let mut lo: f64 = 0.0;
    if hx > 0x3fd6_2e42 {
        if hx < 0x3ff0_a2b2 {
            hi = x - LN2_HI * (1.0 - 2.0 * xsb as f64);
            lo = LN2_LO[xsb as usize];
            k = 1 - xsb - xsb;
        } else {
            let t = (INVLN2 * x + 0.5 * (1.0 - 2.0 * xsb as f64)) as i32;
            k = t;
            hi = x - t as f64 * LN2_HI;
            lo = t as f64 * LN2_LO[0];
        }
        x = hi - lo;
    } else if hx < 0x3e30_0000 {
        // when |x| < 2^-28
        return 1.0 + x;
    }

    let t = x * x;
    let c = x - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
    let mut y: f64;
    if k == 0 {
        return 1.0 - ((x * c) / (c - 2.0) - x);
    }
    y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);

    if k >= -1021 {
        set_exponent(&mut y, k << 20);
        y
    } else {
        set_exponent(&mut y, (k + 1000) << 20);
        y * TWOM1000
    }
}

/// Java's `__HI(y, __HI(y) + n)`: add `n` to the high 32 bits of `y`.
fn set_exponent(y: &mut f64, add: i32) {
    let bits = y.to_bits();
    let hi = ((bits >> 32) as i32).wrapping_add(add) as u32;
    *y = f64::from_bits((hi as u64) << 32 | (bits & 0xffff_ffff));
}

// ---------------------------------------------------------------------------
// fdlibm log (StrictMath.log in JDKs that translate it natively; HotSpot's
// native StrictMath.log is fdlibm)
// ---------------------------------------------------------------------------

/// fdlibm `log`, bit-compatible with Java's `StrictMath.log`.
pub fn fdlibm_log(x: f64) -> f64 {
    const LN2_HI: f64 = 6.93147180369123816490e-01; // 0x1.62e42feep-1
    const LN2_LO: f64 = 1.90821492927058770002e-10; // 0x1.a39ef35793c76p-33
    const LG1: f64 = 6.666666666666735130e-01;
    const LG2: f64 = 3.999999999940941908e-01;
    const LG3: f64 = 2.857142874366239149e-01;
    const LG4: f64 = 2.222219843214978396e-01;
    const LG5: f64 = 1.818357216161805012e-01;
    const LG6: f64 = 1.531383769920937332e-01;
    const LG7: f64 = 1.479819860511658591e-01;
    const TWO54: f64 = 1.80143985094819840000e+16; // 0x1.0p54

    let mut x = x;
    let mut k: i32 = 0;
    let mut hx = (x.to_bits() >> 32) as i32;
    let lx = (x.to_bits() & 0xffff_ffff) as i32;

    if hx < 0x0010_0000 {
        // x < 2**-1022
        if ((hx & 0x7fff_ffff) | lx) == 0 {
            return -TWO54 / 0.0; // log(+-0) = -inf
        }
        if hx < 0 {
            return (x - x) / 0.0; // log(-#) = NaN
        }
        k -= 54;
        x *= TWO54; // subnormal number, scale up x
        hx = (x.to_bits() >> 32) as i32;
    }
    if hx >= 0x7ff0_0000 {
        return x + x;
    }
    k += (hx >> 20) - 1023;
    hx &= 0x000f_ffff;
    let i = (hx + 0x9_5f64) & 0x10_0000;
    // normalize x or x/2
    x = f64::from_bits((((hx | (i ^ 0x3ff0_0000)) as u32 as u64) << 32)
        | (x.to_bits() & 0xffff_ffff));
    k += i >> 20;
    let f = x - 1.0;
    if (0x000f_ffff & (2 + hx)) < 3 {
        // |f| < 2**-20
        if f == 0.0 {
            if k == 0 {
                return 0.0;
            }
            let dk = k as f64;
            return dk * LN2_HI + dk * LN2_LO;
        }
        let r = f * f * (0.5 - 0.333_333_333_333_333_33 * f);
        if k == 0 {
            return f - r;
        }
        let dk = k as f64;
        return dk * LN2_HI - ((r - dk * LN2_LO) - f);
    }
    let s = f / (2.0 + f);
    let dk = k as f64;
    let z = s * s;
    let i = hx - 0x6_147a;
    let w = z * z;
    let j = 0x6b851 - hx;
    let t1 = w * (LG2 + w * (LG4 + w * LG6));
    let t2 = z * (LG1 + w * (LG3 + w * (LG5 + w * LG7)));
    let i = i | j;
    let r = t2 + t1;
    if i > 0 {
        let hfsq = 0.5 * f * f;
        if k == 0 {
            f - (hfsq - s * (hfsq + r))
        } else {
            dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f)
        }
    } else if k == 0 {
        f - s * (f - r)
    } else {
        dk * LN2_HI - ((s * (f - r) - dk * LN2_LO) - f)
    }
}

// ---------------------------------------------------------------------------
// Java modified UTF-8 and big-endian reads (DataInputStream)
// ---------------------------------------------------------------------------

fn read_u16be(r: &mut impl Read) -> Result<u16, String> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u16::from_be_bytes(b))
}

fn read_i32be(r: &mut impl Read) -> Result<i32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(i32::from_be_bytes(b))
}

fn read_f64be(r: &mut impl Read) -> Result<f64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(f64::from_be_bytes(b))
}

/// Java's `DataInputStream.readUTF`: a big-endian unsigned 16-bit length,
/// then modified UTF-8 (CESU-8 with a two-byte NUL).
fn read_java_utf(r: &mut impl Read) -> Result<String, String> {
    let len = read_u16be(r)? as usize;
    let mut bytes = vec![0u8; len];
    r.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let mut out: Vec<u16> = Vec::with_capacity(len);
    let mut i = 0;
    while i < bytes.len() {
        let a = bytes[i];
        if a & 0x80 == 0 {
            out.push(a as u16);
            i += 1;
        } else if a & 0xE0 == 0xC0 {
            if i + 1 >= bytes.len() {
                return Err("truncated modified UTF-8".into());
            }
            out.push((((a & 0x1F) as u16) << 6) | (bytes[i + 1] & 0x3F) as u16);
            i += 2;
        } else if a & 0xF0 == 0xE0 {
            if i + 2 >= bytes.len() {
                return Err("truncated modified UTF-8".into());
            }
            out.push(
                (((a & 0x0F) as u16) << 12)
                    | (((bytes[i + 1] & 0x3F) as u16) << 6)
                    | (bytes[i + 2] & 0x3F) as u16,
            );
            i += 3;
        } else {
            return Err("invalid modified UTF-8".into());
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

// ---------------------------------------------------------------------------
// GIS model (opennlp.maxent BinaryGISModelReader)
// ---------------------------------------------------------------------------

/// One predicate's parameters: the outcomes it is active for and their
/// weights.
pub struct GisContext {
    pub outcomes: Vec<u32>,
    pub parameters: Vec<f64>,
}

pub struct GisModel {
    /// Predicate text → its parameters.
    pmap: HashMap<String, u32>,
    pub contexts: Vec<GisContext>,
    pub outcome_names: Vec<String>,
}

impl GisModel {
    /// `BinaryGISModelReader` over the raw model bytes (magic `\0\3GIS`).
    pub fn read(bytes: &[u8]) -> Result<GisModel, String> {
        let mut r = bytes;
        let magic_bytes = [0u8, 3u8, b'G', b'I', b'S'];
        if r.len() < magic_bytes.len() || r[..magic_bytes.len()] != magic_bytes {
            return Err("not a GIS model (bad magic)".into());
        }
        r = &r[magic_bytes.len()..];
        // correction constant and correction parameter: read, not used
        let _correction_constant = read_i32be(&mut r)?;
        let _correction_param = read_f64be(&mut r)?;

        let num_outcomes = read_i32be(&mut r)?;
        let mut outcome_names = Vec::with_capacity(num_outcomes.max(0) as usize);
        for _ in 0..num_outcomes {
            outcome_names.push(read_java_utf(&mut r)?);
        }

        let num_oc_types = read_i32be(&mut r)?;
        let mut outcome_patterns = Vec::with_capacity(num_oc_types.max(0) as usize);
        for _ in 0..num_oc_types {
            let line = read_java_utf(&mut r)?;
            outcome_patterns.push(
                line.split(' ')
                    .filter(|s| !s.is_empty())
                    .map(str::parse::<i32>)
                    .collect::<Result<Vec<i32>, _>>()
                    .map_err(|e| e.to_string())?,
            );
        }

        let num_preds = read_i32be(&mut r)?;
        let mut pred_labels = Vec::with_capacity(num_preds.max(0) as usize);
        for _ in 0..num_preds {
            pred_labels.push(read_java_utf(&mut r)?);
        }

        let mut contexts = Vec::with_capacity(num_preds.max(0) as usize);
        for pattern in &outcome_patterns {
            let outcomes: Vec<u32> = pattern[1..].iter().map(|&o| o as u32).collect();
            for _ in 0..pattern[0] {
                let mut parameters = Vec::with_capacity(pattern.len() - 1);
                for _ in 1..pattern.len() {
                    parameters.push(read_f64be(&mut r)?);
                }
                contexts.push(GisContext {
                    outcomes: outcomes.clone(),
                    parameters,
                });
            }
        }
        if contexts.len() != pred_labels.len() {
            return Err(format!(
                "GIS model: {} contexts but {} predicates",
                contexts.len(),
                pred_labels.len()
            ));
        }

        let mut pmap = HashMap::with_capacity(pred_labels.len());
        for (i, label) in pred_labels.iter().enumerate() {
            pmap.insert(label.clone(), i as u32);
        }

        Ok(GisModel {
            pmap,
            contexts,
            outcome_names,
        })
    }

    pub fn num_outcomes(&self) -> usize {
        self.outcome_names.len()
    }

    pub fn outcome_names(&self) -> &[String] {
        &self.outcome_names
    }

    /// `GISModel.eval(context, null, outsums, evalParams)` with the
    /// `UniformPrior` (`StrictMath.log(1.0 / numOutcomes)`).
    pub fn eval(&self, context: &[String], outsums: &mut [f64]) {
        let r = fdlibm_log(1.0 / self.outcome_names.len() as f64);
        for v in outsums.iter_mut() {
            *v = r;
        }
        for pred in context {
            if let Some(&ci) = self.pmap.get(pred) {
                let c = &self.contexts[ci as usize];
                for (ai, &oid) in c.outcomes.iter().enumerate() {
                    outsums[oid as usize] += c.parameters[ai];
                }
            }
        }
        let mut normal = 0.0;
        for oid in 0..self.outcome_names.len() {
            outsums[oid] = fdlibm_exp(outsums[oid]);
            normal += outsums[oid];
        }
        for oid in 0..self.outcome_names.len() {
            outsums[oid] /= normal;
        }
    }

    /// `ArrayMath.argmax`: first index of the maximum.
    pub fn best_outcome_index(&self, probs: &[f64]) -> usize {
        let mut best = 0;
        for i in 1..probs.len() {
            if probs[best] < probs[i] {
                best = i;
            }
        }
        best
    }
}

// ---------------------------------------------------------------------------
// java.util.PriorityQueue (OpenJDK), with Sequence's reversed compareTo
// ---------------------------------------------------------------------------

/// A beam sequence: `opennlp.tools.util.Sequence`.
#[derive(Clone, Debug)]
pub struct Seq {
    pub outcomes: Vec<String>,
    pub probs: Vec<f64>,
    pub score: f64,
}

impl Seq {
    /// An empty sequence (score 0).
    pub fn empty() -> Seq {
        Seq::new()
    }

    fn new() -> Seq {
        Seq {
            outcomes: Vec::new(),
            probs: Vec::new(),
            score: 0.0,
        }
    }

    pub fn extend(&self, outcome: &str, p: f64) -> Seq {
        let mut s = self.clone();
        s.outcomes.push(outcome.to_string());
        s.probs.push(p);
        s.score += java_log(p);
        s
    }
}

/// Java's `StrictMath.log` (fdlibm).
fn java_log(p: f64) -> f64 {
    fdlibm_log(p)
}

/// `java.util.PriorityQueue` of [`Seq`], with `Sequence.compareTo`
/// (`Double.compare(other.score, this.score)`): the head is the highest
/// score. The heap layout follows OpenJDK exactly, so that equal scores pop
/// in the same order.
pub struct SeqQueue {
    a: Vec<Seq>,
}

impl SeqQueue {
    pub fn new() -> SeqQueue {
        SeqQueue { a: Vec::new() }
    }

    pub fn add(&mut self, s: Seq) {
        self.a.push(Seq::new());
        self.sift_up(self.a.len() - 1, s);
    }

    pub fn remove(&mut self) -> Option<Seq> {
        if self.a.is_empty() {
            return None;
        }
        let result = std::mem::replace(&mut self.a[0], Seq::new());
        let s = self.a.len() - 1;
        let x = std::mem::replace(&mut self.a[s], Seq::new());
        self.a.truncate(s);
        if s != 0 {
            self.sift_down(0, x);
        }
        Some(result)
    }

    pub fn len(&self) -> usize {
        self.a.len()
    }

    pub fn is_empty(&self) -> bool {
        self.a.is_empty()
    }

    /// `Sequence.compareTo(other) = Double.compare(other.score, this.score)`.
    #[inline]
    fn cmp(a: &Seq, b: &Seq) -> std::cmp::Ordering {
        // Double.compare(b.score, a.score) with a being the inserted element
        // in siftUp, and the moved-down element in siftDown.
        b.score
            .partial_cmp(&a.score)
            .unwrap_or_else(|| java_double_compare(b.score, a.score))
    }

    fn sift_up(&mut self, mut k: usize, x: Seq) {
        while k > 0 {
            let parent = (k - 1) >> 1;
            let e = &self.a[parent];
            if Self::cmp(&x, e) != std::cmp::Ordering::Less {
                break;
            }
            self.a[k] = e.clone();
            k = parent;
        }
        self.a[k] = x;
    }

    fn sift_down(&mut self, mut k: usize, x: Seq) {
        let half = self.a.len() >> 1;
        while k < half {
            let mut child = (k << 1) + 1;
            let mut c = self.a[child].clone();
            let right = child + 1;
            if right < self.a.len() && Self::cmp(&c, &self.a[right]) == std::cmp::Ordering::Greater
            {
                c = self.a[right].clone();
                child = right;
            }
            if Self::cmp(&x, &c) != std::cmp::Ordering::Greater {
                break;
            }
            self.a[k] = c;
            k = child;
        }
        self.a[k] = x;
    }
}

/// Java's `Double.compare` (total order, NaN largest, -0.0 < 0.0).
fn java_double_compare(a: f64, b: f64) -> std::cmp::Ordering {
    if a < b {
        std::cmp::Ordering::Less
    } else if a > b {
        std::cmp::Ordering::Greater
    } else if a == b {
        std::cmp::Ordering::Equal
    } else {
        // NaN handling
        match (a.is_nan(), b.is_nan()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            (false, false) => std::cmp::Ordering::Equal,
        }
    }
}

// ---------------------------------------------------------------------------
// BeamSearch (opennlp.tools.ml.BeamSearch)
// ---------------------------------------------------------------------------

const ZERO_LOG: f64 = -100_000.0;

/// `BeamSearch.bestSequences(numSequences, ...)`: one step per token.
pub fn beam_best_sequences(
    num_sequences: usize,
    size: usize,
    sequence_len: usize,
    model: &GisModel,
    context_at: &dyn Fn(usize, &[String]) -> Vec<String>,
    valid: &dyn Fn(usize, &[String], &str) -> bool,
) -> Vec<(f64, Vec<String>)> {
    let mut prev = SeqQueue::new();
    let mut next = SeqQueue::new();
    prev.add(Seq::new());
    let mut outsums = vec![0.0; model.num_outcomes()];
    for i in 0..sequence_len {
        let sz = size.min(prev.len());
        for _sc in 0..sz {
            let Some(top) = prev.remove() else { break };
            let contexts = context_at(i, &top.outcomes);
            model.eval(&contexts, &mut outsums);
            let scores: Vec<f64> = outsums.clone();
            let mut temp_scores = scores.clone();
            temp_scores.sort_by(|a, b| java_double_compare(*a, *b));
            let min = temp_scores[scores.len().saturating_sub(size)];
            for (p, &score) in scores.iter().enumerate() {
                if score >= min {
                    let out = &model.outcome_names[p];
                    if valid(i, &top.outcomes, out) {
                        let ns = top.extend(out, score);
                        if ns.score > ZERO_LOG {
                            next.add(ns);
                        }
                    }
                }
            }
            if next.is_empty() {
                for (p, &score) in scores.iter().enumerate() {
                    let out = &model.outcome_names[p];
                    if valid(i, &top.outcomes, out) {
                        let ns = top.extend(out, score);
                        if ns.score > ZERO_LOG {
                            next.add(ns);
                        }
                    }
                }
            }
        }
        std::mem::swap(&mut prev, &mut next);
        // Java reuses the old prev buffer, cleared.
        next = SeqQueue::new();
    }
    let num_seq = num_sequences.min(prev.len());
    let mut out = Vec::with_capacity(num_seq);
    for _ in 0..num_seq {
        if let Some(s) = prev.remove() {
            out.push((s.score, s.outcomes));
        }
    }
    out
}

/// `BeamSearch.bestSequences(1, ...)`.
pub fn beam_best_sequence(
    size: usize,
    sequence_len: usize,
    model: &GisModel,
    context_at: &dyn Fn(usize, &[String]) -> Vec<String>,
    valid: &dyn Fn(usize, &[String], &str) -> bool,
) -> Seq {
    let mut best = beam_best_sequences(1, size, sequence_len, model, context_at, valid);
    let (score, outcomes) = best.pop().unwrap_or_default();
    Seq {
        outcomes,
        probs: Vec::new(),
        score,
    }
}

// ---------------------------------------------------------------------------
// Tag dictionary (tags.tagdict, opennlp POSDictionary)
// ---------------------------------------------------------------------------

pub struct TagDictionary {
    map: HashMap<String, Vec<String>>,
}

impl TagDictionary {
    pub fn map_len(&self) -> usize {
        self.map.len()
    }

    /// `POSDictionary.create`: XML `<dictionary><entry tags="..."><token>...`.
    pub fn parse(xml: &str) -> Result<TagDictionary, String> {
        let mut map = HashMap::new();
        let mut in_entry = false;
        let mut tags: Option<String> = None;
        let mut token: Option<String> = None;
        for part in xml.split('<') {
            let (name, rest) = match part.split_once('>') {
                Some(x) => x,
                None => continue,
            };
            let (name, self_close) = match name.strip_suffix('/') {
                Some(n) => (n, true),
                None => (name, false),
            };
            let mut tag_parts = name.trim().splitn(2, char::is_whitespace);
            let tag = tag_parts.next().unwrap_or("");
            let attrs = tag_parts.next().unwrap_or("");
            match tag {
                "entry" => {
                    in_entry = !self_close;
                    tags = attr_value(attrs, "tags");
                }
                "token" => {
                    token = Some(rest.to_string());
                    if self_close {
                        finish_entry(in_entry, &tags, &token, &mut map);
                        token = None;
                    }
                }
                "/entry" => {
                    finish_entry(in_entry, &tags, &token, &mut map);
                    in_entry = false;
                    tags = None;
                    token = None;
                }
                _ => {}
            }
        }
        Ok(TagDictionary { map })
    }

    pub fn get_tags(&self, word: &str) -> Option<&Vec<String>> {
        self.map.get(word)
    }
}

fn finish_entry(in_entry: bool, tags: &Option<String>, token: &Option<String>, map: &mut HashMap<String, Vec<String>>) {
    if let (true, Some(tags), Some(token)) = (in_entry, tags, token) {
        let list = tags.split(' ').filter(|t| !t.is_empty()).map(str::to_string).collect();
        map.insert(unescape_xml(token), list);
    }
}

/// The five XML entities and numeric references, as `DictionaryEntryPersistor`
/// (a SAX parser) resolves them.
fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(semi) = rest.find(';') {
            let entity = &rest[1..semi];
            let replacement = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ => {
                    if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                        u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                    } else if let Some(dec) = entity.strip_prefix('#') {
                        dec.parse::<u32>().ok().and_then(char::from_u32)
                    } else {
                        None
                    }
                }
            };
            match replacement {
                Some(c) => {
                    out.push(c);
                    rest = &rest[semi + 1..];
                }
                None => {
                    out.push('&');
                    rest = &rest[1..];
                }
            }
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

fn attr_value(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let at = attrs.find(&needle)?;
    let rest = &attrs[at + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ---------------------------------------------------------------------------
// Java character classification used by the context generators
// ---------------------------------------------------------------------------

/// Java's `Character.isWhitespace`.
fn java_is_whitespace(c: char) -> bool {
    matches!(c, '\u{20}' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{1f}')
        || (matches!(c, '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{205f}' | '\u{3000}')
            || ('\u{2000}'..='\u{2006}').contains(&c)
            || ('\u{2008}'..='\u{200a}').contains(&c))
}

/// Java's `Character.isDigit` (Nd only).
fn java_is_digit(c: char) -> bool {
    c.is_ascii_digit() || crate::re::is_decimal_digit(c)
}

/// Java's `Character.isLetter` (Lu, Ll, Lt, Lm, Lo).
fn java_is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || crate::re::is_letter(c)
}

// ---------------------------------------------------------------------------
// POS tagger
// ---------------------------------------------------------------------------

pub struct PosTagger {
    model: Arc<GisModel>,
    beam_size: usize,
    tagdict: Option<TagDictionary>,
}

impl PosTagger {
    /// `POSTaggerME(POSModel)`: beam 3 unless the manifest says otherwise.
    pub fn model(&self) -> &GisModel {
        &self.model
    }

    pub fn tagdict(&self) -> Option<&TagDictionary> {
        self.tagdict.as_ref()
    }

    pub fn new(model: Arc<GisModel>, beam_size: usize, tagdict: Option<TagDictionary>) -> PosTagger {
        PosTagger {
            model,
            beam_size,
            tagdict,
        }
    }

    /// `POSTaggerME.tag`.
    pub fn tag(&self, tokens: &[String]) -> Vec<String> {
        beam_best_sequence(
            self.beam_size,
            tokens.len(),
            &self.model,
            &|i, prior| pos_context(i, tokens, prior),
            &|i, _prior, outcome| {
                match &self.tagdict {
                    None => true,
                    Some(dict) => match dict.get_tags(&tokens[i]) {
                        None => true,
                        Some(tags) => tags.iter().any(|t| t == outcome),
                    },
                }
            },
        )
        .outcomes
    }
}

/// `DefaultPOSContextGenerator.getContext` (`dict` is null for LT's models).
pub fn pos_context(index: usize, tokens: &[String], tags: &[String]) -> Vec<String> {
    const SE: &str = "*SE*";
    const SB: &str = "*SB*";
    let lex = &tokens[index];
    let (next, nextnext): (&str, Option<&str>) = if index + 1 < tokens.len() {
        if index + 2 < tokens.len() {
            (&tokens[index + 1], Some(&tokens[index + 2]))
        } else {
            (&tokens[index + 1], Some(SE))
        }
    } else {
        (SE, None)
    };
    let (prev, tagprev, prevprev, tagprevprev): (&str, Option<&str>, Option<&str>, Option<&str>) =
        if index >= 1 {
            (
                &tokens[index - 1],
                Some(tags[index - 1].as_str()),
                if index >= 2 {
                    Some(&tokens[index - 2])
                } else {
                    Some(SB)
                },
                if index >= 2 {
                    Some(tags[index - 2].as_str())
                } else {
                    None
                },
            )
        } else {
            (SB, None, None, None)
        };

    let mut e: Vec<String> = Vec::with_capacity(20);
    e.push("default".to_string());
    e.push(format!("w={lex}"));
    // (dict == null: suffix/prefix/special-character features always)
    for suff in get_suffixes(lex) {
        e.push(format!("suf={suff}"));
    }
    for pref in get_prefixes(lex) {
        e.push(format!("pre={pref}"));
    }
    if lex.contains('-') {
        e.push("h".to_string());
    }
    if lex.chars().any(|c| c.is_ascii_uppercase()) {
        e.push("c".to_string());
    }
    if lex.chars().any(|c| c.is_ascii_digit()) {
        e.push("d".to_string());
    }
    // prev is never null (it is SB at the sentence start); prevprev is
    // null at index 0, where Java adds no `pp=` at all
    e.push(format!("p={prev}"));
    if let Some(tp) = tagprev {
        e.push(format!("t={tp}"));
    }
    if let Some(pp) = prevprev {
        e.push(format!("pp={pp}"));
        if let (Some(tpp), Some(tp)) = (tagprevprev, tagprev) {
            e.push(format!("t2={tpp},{tp}"));
        }
    }
    e.push(format!("n={next}"));
    if let Some(nn) = nextnext {
        e.push(format!("nn={nn}"));
    }
    e
}

/// Java substring-based prefixes (up to 4 UTF-16 units).
fn get_prefixes(lex: &str) -> Vec<String> {
    let units = utf16_units(lex);
    (0..4)
        .map(|li| {
            let n = (li + 1).min(units.len());
            String::from_utf16_lossy(&units[..n])
        })
        .collect()
}

/// Java substring-based suffixes (up to 4 UTF-16 units).
fn get_suffixes(lex: &str) -> Vec<String> {
    let units = utf16_units(lex);
    (0..4)
        .map(|li| {
            let start = units.len().saturating_sub(li + 1);
            String::from_utf16_lossy(&units[start..])
        })
        .collect()
}

fn utf16_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

// ---------------------------------------------------------------------------
// Chunker
// ---------------------------------------------------------------------------

pub struct Chunker {
    model: Arc<GisModel>,
    beam_size: usize,
}

impl Chunker {
    pub fn model(&self) -> &GisModel {
        &self.model
    }
}

impl Chunker {
    /// `ChunkerME(ChunkerModel)`: beam 10 unless the manifest says otherwise.
    pub fn new(model: Arc<GisModel>, beam_size: usize) -> Chunker {
        Chunker { model, beam_size }
    }

    /// `ChunkerME.chunk(tokens, posTags)`.
    pub fn chunk(&self, tokens: &[String], pos_tags: &[String]) -> Vec<String> {
        beam_best_sequence(
            self.beam_size,
            tokens.len(),
            &self.model,
            &|i, prior| chunk_context(i, tokens, pos_tags, prior),
            &|_i, prior, outcome| chunk_valid_outcome(outcome, prior),
        )
        .outcomes
    }
}

/// `DefaultChunkerContextGenerator.getContext`.
pub fn chunk_context(i: usize, toks: &[String], tags: &[String], preds: &[String]) -> Vec<String> {
    let (w_2, t_2, p_2): (String, String, String) = if i < 2 {
        ("w_2=bos".into(), "t_2=bos".into(), "p_2=bos".into())
    } else {
        (
            format!("w_2={}", toks[i - 2]),
            format!("t_2={}", tags[i - 2]),
            // Java: "p_2" + tag, without '=' — the model's predicates say so
            format!("p_2{}", preds[i - 2]),
        )
    };
    let (w_1, t_1, p_1): (String, String, String) = if i < 1 {
        ("w_1=bos".into(), "t_1=bos".into(), "p_1=bos".into())
    } else {
        (
            format!("w_1={}", toks[i - 1]),
            format!("t_1={}", tags[i - 1]),
            format!("p_1={}", preds[i - 1]),
        )
    };
    let w0 = format!("w0={}", toks[i]);
    let t0 = format!("t0={}", tags[i]);
    let (w1, t1) = if i + 1 >= toks.len() {
        ("w1=eos".to_string(), "t1=eos".to_string())
    } else {
        (format!("w1={}", toks[i + 1]), format!("t1={}", tags[i + 1]))
    };
    let (w2, t2) = if i + 2 >= toks.len() {
        ("w2=eos".to_string(), "t2=eos".to_string())
    } else {
        (format!("w2={}", toks[i + 2]), format!("t2={}", tags[i + 2]))
    };
    vec![
        // word features
        w_2.clone(),
        w_1.clone(),
        w0.clone(),
        w1.clone(),
        w2.clone(),
        format!("{w_1}{w0}"),
        format!("{w0}{w1}"),
        // tag features
        t_2.clone(),
        t_1.clone(),
        t0.clone(),
        t1.clone(),
        t2.clone(),
        format!("{t_2}{t_1}"),
        format!("{t_1}{t0}"),
        format!("{t0}{t1}"),
        format!("{t1}{t2}"),
        format!("{t_2}{t_1}{t0}"),
        format!("{t_1}{t0}{t1}"),
        format!("{t0}{t1}{t2}"),
        // pred tags
        p_2.clone(),
        p_1.clone(),
        format!("{p_2}{p_1}"),
        // pred and tag
        format!("{p_1}{t_2}"),
        format!("{p_1}{t_1}"),
        format!("{p_1}{t0}"),
        format!("{p_1}{t1}"),
        format!("{p_1}{t2}"),
        format!("{p_1}{t_2}{t_1}"),
        format!("{p_1}{t_1}{t0}"),
        format!("{p_1}{t0}{t1}"),
        format!("{p_1}{t1}{t2}"),
        format!("{p_1}{t_2}{t_1}{t0}"),
        format!("{p_1}{t_1}{t0}{t1}"),
        format!("{p_1}{t0}{t1}{t2}"),
        // pred and word
        format!("{p_1}{w_2}"),
        format!("{p_1}{w_1}"),
        format!("{p_1}{w0}"),
        format!("{p_1}{w1}"),
        format!("{p_1}{w2}"),
        format!("{p_1}{w_1}{w0}"),
        format!("{p_1}{w0}{w1}"),
    ]
}

/// `DefaultChunkerSequenceValidator.validOutcome`: an `I-x` outcome may only
/// follow a `?-x` outcome that is not `O`.
pub fn chunk_valid_outcome(outcome: &str, sequence: &[String]) -> bool {
    if let Some(prev) = sequence.last() {
        if outcome.starts_with("I-") {
            if prev == "O" {
                return false;
            }
            return prev.chars().skip(2).collect::<String>()
                == outcome.chars().skip(2).collect::<String>();
        }
        true
    } else {
        !outcome.starts_with("I-")
    }
}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

pub struct TokenizerMe {
    model: Arc<GisModel>,
    /// `useAlphaNumericOptimization` (manifest: true for en-token).
    alpha_opt: bool,
}

/// A half-open span over UTF-16 units, as Java reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl TokenizerMe {
    pub fn new(model: Arc<GisModel>, alpha_opt: bool) -> TokenizerMe {
        TokenizerMe { model, alpha_opt }
    }

    /// `TokenizerME.tokenizePos`: whitespace spans, then model-guided
    /// splitting. `d` is the sentence; positions are UTF-16 units.
    pub fn tokenize_pos(&self, d: &str) -> Vec<Span> {
        let units: Vec<u16> = d.encode_utf16().collect();
        let ws = whitespace_token_spans(&units);
        let mut out: Vec<Span> = Vec::new();
        let mut outsums = vec![0.0; self.model.num_outcomes()];
        for s in ws {
            let tok_u16 = &units[s.start..s.end];
            let tok = String::from_utf16_lossy(tok_u16);
            let char_len = tok.chars().count();
            if char_len < 2 || (self.alpha_opt && is_alphanumeric_ascii(&tok)) {
                out.push(s);
            } else {
                let mut start = s.start;
                let mut token_prob = 1.0;
                // Java iterates char indices within the token (UTF-16 units)
                for j in (s.start + 1)..s.end {
                    let context = token_context(tok_u16, j - s.start);
                    self.model.eval(&context, &mut outsums);
                    let best = self.model.best_outcome_index(&outsums);
                    token_prob *= outsums[best];
                    if self.model.outcome_names[best] == "T" {
                        out.push(Span {
                            start,
                            end: j,
                        });
                        start = j;
                        token_prob = 1.0;
                    }
                }
                out.push(Span {
                    start,
                    end: s.end,
                });
            }
        }
        out
    }
}

/// `^[A-Za-z0-9]+$` (the default alphanumeric pattern).
fn is_alphanumeric_ascii(tok: &str) -> bool {
    !tok.is_empty() && tok.chars().all(|c| c.is_ascii_alphanumeric())
}

/// `WhitespaceTokenizer.tokenizePos`: spans of the non-whitespace runs.
fn whitespace_token_spans(units: &[u16]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    for (i, &u) in units.iter().enumerate() {
        let c = char::from_u32(u as u32).unwrap_or('\u{fffd}');
        if is_ws_for_tokenizer(c) {
            if let Some(st) = start.take() {
                spans.push(Span {
                    start: st,
                    end: i,
                });
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(st) = start {
        spans.push(Span {
            start: st,
            end: units.len(),
        });
    }
    spans
}

/// `Character.isWhitespace` per Java's spec (WhitespaceTokenizer delegates to
/// `Character.isWhitespace` via `WhitespaceTokenizer.isWhitespace`... it uses
/// `StringUtil.isWhitespace`, which is `Character.isWhitespace` for each
/// char).
fn is_ws_for_tokenizer(c: char) -> bool {
    java_is_whitespace(c)
}

/// `DefaultTokenContextGenerator.createContext` over the UTF-16 units of one
/// whitespace token, at an inner unit position.
fn token_context(tok: &[u16], index: usize) -> Vec<String> {
    let mut preds: Vec<String> = Vec::new();
    let unit_char = |u: u16| char::from_u32(u as u32).unwrap_or('\u{fffd}');
    let prefix: String = String::from_utf16_lossy(&tok[..index]);
    let suffix: String = String::from_utf16_lossy(&tok[index..]);
    preds.push(format!("p={prefix}"));
    preds.push(format!("s={suffix}"));
    let c0 = unit_char(tok[index]);
    if index > 0 {
        let c = unit_char(tok[index - 1]);
        add_char_preds("p1", c, &mut preds);
        if index > 1 {
            let c2 = unit_char(tok[index - 2]);
            add_char_preds("p2", c2, &mut preds);
            preds.push(format!("p21={c2}{c}"));
        } else {
            preds.push("p2=bok".to_string());
        }
        preds.push(format!("p1f1={c}{c0}"));
    } else {
        preds.push("p1=bok".to_string());
    }
    add_char_preds("f1", c0, &mut preds);
    if index + 1 < tok.len() {
        let c = unit_char(tok[index + 1]);
        add_char_preds("f2", c, &mut preds);
        preds.push(format!("f12={c0}{c}"));
    } else {
        preds.push("f2=bok".to_string());
    }
    // induced abbreviations are empty for this model; the character-code
    // feature needs a sentence that starts with '&' and ends with ';':
    if tok.first() == Some(&0x26) && tok.last() == Some(&0x3b) {
        preds.push("cc".to_string());
    }
    preds
}

/// `DefaultTokenContextGenerator.addCharPreds`.
fn add_char_preds(key: &str, c: char, preds: &mut Vec<String>) {
    preds.push(format!("{key}={c}"));
    if java_is_letter(c) {
        preds.push(format!("{key}_alpha"));
        if c.is_uppercase() {
            preds.push(format!("{key}_caps"));
        }
    } else if java_is_digit(c) {
        preds.push(format!("{key}_num"));
    } else if java_is_whitespace(c) {
        preds.push(format!("{key}_ws"));
    } else if c == '.' || c == '?' || c == '!' {
        preds.push(format!("{key}_eos"));
    } else if c == '`' || c == '"' || c == '\'' {
        preds.push(format!("{key}_quote"));
    } else if c == '[' || c == '{' || c == '(' {
        preds.push(format!("{key}_lp"));
    } else if c == ']' || c == '}' || c == ')' {
        preds.push(format!("{key}_rp"));
    }
}

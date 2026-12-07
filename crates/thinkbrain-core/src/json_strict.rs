//! Bounded, strict JSON parser that rejects duplicate object keys, excessive nesting,
//! and excessive node counts before AST compilation.

use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// Strict JSON value preserving integer vs. float vs. boolean types and deterministic key order.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonVal {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u64),
    Float(f64),
    Str(String),
    Arr(Vec<JsonVal>),
    Obj(JsonObj),
}

/// Compact JSON object: entries sorted by key (same iteration order as the `BTreeMap` it
/// replaces), one allocation for the entries instead of a ~630-byte B-tree leaf per object.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonObj {
    entries: Vec<(String, JsonVal)>,
}

impl JsonObj {
    fn find(&self, key: &str) -> Result<usize, usize> {
        self.entries.binary_search_by(|(k, _)| k.as_str().cmp(key))
    }
    pub fn get(&self, key: &str) -> Option<&JsonVal> {
        self.find(key).ok().map(|i| &self.entries[i].1)
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.find(key).is_ok()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.iter().map(|(k, _)| k)
    }
    pub fn values(&self) -> impl Iterator<Item = &JsonVal> {
        self.entries.iter().map(|(_, v)| v)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &JsonVal)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }
}

impl std::ops::Index<&str> for JsonObj {
    type Output = JsonVal;
    fn index(&self, key: &str) -> &JsonVal {
        self.get(key).expect("no entry found for key")
    }
}

impl<'a> IntoIterator for &'a JsonObj {
    type Item = (&'a String, &'a JsonVal);
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (String, JsonVal)>,
        fn(&'a (String, JsonVal)) -> (&'a String, &'a JsonVal),
    >;
    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter().map(|(k, v)| (k, v))
    }
}

impl JsonVal {
    pub fn as_obj(&self) -> Option<&JsonObj> {
        match self {
            Self::Obj(m) => Some(m),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[JsonVal]> {
        match self {
            Self::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Strict integer extractor (never coerces booleans or floats).
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            Self::Uint(u) => i64::try_from(*u).ok(),
            _ => None,
        }
    }

    /// Authoring-input signed 64-bit integer extractor: accepts either a strict JSON `i64`
    /// or a canonical `DecimalI64` string (for lossless JS/WASM authoring beyond `±(2^53 - 1)`).
    pub fn as_author_i64(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            Self::Uint(u) => i64::try_from(*u).ok(),
            Self::Str(s) => crate::rng::parse_canonical_i64(s).ok(),
            _ => None,
        }
    }
}

/// Errors produced during strict bounded JSON parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrictJsonError {
    TooLarge { bytes: usize, max_bytes: usize },
    InvalidUtf8,
    DuplicateKey(String),
    DepthExceeded(usize),
    NodesExceeded(usize),
    Syntax(String),
}

impl fmt::Display for StrictJsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes, max_bytes } => {
                write!(f, "JSON payload size {bytes} exceeds limit {max_bytes}")
            }
            Self::InvalidUtf8 => write!(f, "JSON payload is not valid UTF-8"),
            Self::DuplicateKey(k) => write!(f, "duplicate JSON object key {k:?}"),
            Self::DepthExceeded(max) => write!(f, "JSON nesting depth exceeds limit {max}"),
            Self::NodesExceeded(max) => write!(f, "JSON node count exceeds limit {max}"),
            Self::Syntax(msg) => write!(f, "JSON syntax error: {msg}"),
        }
    }
}

impl std::error::Error for StrictJsonError {}

struct ParseBudget {
    max_depth: usize,
    max_nodes: usize,
    nodes: usize,
    error: Option<StrictJsonError>,
}

impl ParseBudget {
    fn tick_node(&mut self) -> Result<(), String> {
        self.nodes += 1;
        if self.nodes > self.max_nodes {
            let err = StrictJsonError::NodesExceeded(self.max_nodes);
            let msg = err.to_string();
            self.error = Some(err);
            return Err(msg);
        }
        Ok(())
    }

    fn check_depth(&mut self, depth: usize) -> Result<(), String> {
        if depth > self.max_depth {
            let err = StrictJsonError::DepthExceeded(self.max_depth);
            let msg = err.to_string();
            self.error = Some(err);
            return Err(msg);
        }
        Ok(())
    }
}

struct StrictSeed<'a> {
    budget: &'a mut ParseBudget,
    depth: usize,
}

impl<'de> DeserializeSeed<'de> for StrictSeed<'_> {
    type Value = JsonVal;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        self.budget.tick_node().map_err(serde::de::Error::custom)?;
        self.budget
            .check_depth(self.depth)
            .map_err(serde::de::Error::custom)?;
        deserializer.deserialize_any(StrictVisitor {
            budget: self.budget,
            depth: self.depth,
        })
    }
}

struct StrictVisitor<'a> {
    budget: &'a mut ParseBudget,
    depth: usize,
}

impl<'de> Visitor<'de> for StrictVisitor<'_> {
    type Value = JsonVal;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any valid JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
        Ok(JsonVal::Bool(v))
    }

    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
        Ok(JsonVal::Int(v))
    }

    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
        if let Ok(i) = i64::try_from(v) {
            Ok(JsonVal::Int(i))
        } else {
            Ok(JsonVal::Uint(v))
        }
    }

    fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
        Ok(JsonVal::Float(v))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(JsonVal::Str(v.to_owned()))
    }

    fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
        Ok(JsonVal::Str(v))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(JsonVal::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::new();
        while let Some(elem) = seq.next_element_seed(StrictSeed {
            budget: self.budget,
            depth: self.depth + 1,
        })? {
            items.push(elem);
        }
        Ok(JsonVal::Arr(items))
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<Self::Value, A::Error> {
        // Duplicate keys are rejected exactly as the former B-tree implementation did: the first
        // key (in document order) that repeats an earlier key is reported, and that report takes
        // precedence over any depth/node/syntax error found later in the document.
        //  * The first LINEAR_SCAN_MAX keys are checked by linear scan as each key is read.
        //  * Beyond that, repeats are found by one sort of key positions (O(n log n), a 4-byte
        //    index per key, no hashing, no entropy, identical on every target), run when the
        //    object ends, and also before any error is propagated out of this object, so a
        //    repeat that precedes the error in the document still wins.
        let mut entries: Vec<(String, JsonVal)> = Vec::new();
        loop {
            let key = match map.next_key::<String>() {
                Ok(Some(key)) => key,
                Ok(None) => break,
                Err(e) => return Err(self.prefer_duplicate(&entries, e)),
            };
            if entries.len() < LINEAR_SCAN_MAX && entries.iter().any(|(k, _)| *k == key) {
                return Err(self.duplicate_error(key));
            }
            if object_key_count_unindexable(entries.len()) {
                let err = StrictJsonError::NodesExceeded(self.budget.max_nodes);
                let msg = err.to_string();
                self.budget.error = Some(err);
                return Err(serde::de::Error::custom(msg));
            }
            match map.next_value_seed(StrictSeed {
                budget: self.budget,
                depth: self.depth + 1,
            }) {
                Ok(val) => entries.push((key, val)),
                Err(e) => {
                    entries.push((key, JsonVal::Null)); // the key was read before its value failed
                    return Err(self.prefer_duplicate(&entries, e));
                }
            }
        }
        if let Some(key) = first_repeated_key(&entries) {
            return Err(self.duplicate_error(key));
        }
        entries.shrink_to_fit();
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Ok(JsonVal::Obj(JsonObj { entries }))
    }
}

/// Objects with at most this many keys are duplicate-checked as each key is read.
const LINEAR_SCAN_MAX: usize = 16;

/// Key positions are indexed as `u32`. The byte and node limits keep every defined profile far
/// below this, but a library caller may pass arbitrary limits, so an object that would need
/// more positions than a `u32` holds is refused as exceeding the node budget, never truncated.
/// Compared as `u64` so the check is exact and lint-clean where `usize` is 32 or 64 bits wide.
fn object_key_count_unindexable(keys_so_far: usize) -> bool {
    keys_so_far as u64 >= u64::from(u32::MAX)
}

/// `first_repeated_key` stores positions as `u32`. `visit_map` refuses to read a key when
/// `unindexable` holds for the count so far, so an object it returns can hold up to `u32::MAX`
/// entries (positions `0..u32::MAX`, which still fit). This is the exact bound, not `!unindexable`.
fn key_positions_fit_u32(len: usize) -> bool {
    len as u64 <= u64::from(u32::MAX)
}

impl StrictVisitor<'_> {
    fn duplicate_error<E: serde::de::Error>(&mut self, key: String) -> E {
        let err = StrictJsonError::DuplicateKey(key);
        let msg = err.to_string();
        self.budget.error = Some(err);
        E::custom(msg)
    }

    /// An error is about to leave this object: if an earlier key already repeated, that repeat
    /// (first in document order) is what the document is rejected for.
    fn prefer_duplicate<E: serde::de::Error>(&mut self, entries: &[(String, JsonVal)], e: E) -> E {
        match first_repeated_key(entries) {
            Some(key) => self.duplicate_error(key),
            None => e,
        }
    }
}

/// The key whose second occurrence comes first in document order, if any key repeats.
/// Sorts a `u32` position index by (key, position); never touches or reorders `entries`.
fn first_repeated_key(entries: &[(String, JsonVal)]) -> Option<String> {
    // The first `LINEAR_SCAN_MAX` keys were each compared with every earlier key as they were
    // read, so a run of at most that many entries is already duplicate-free: skip the sort.
    if entries.len() <= LINEAR_SCAN_MAX {
        return None;
    }
    // visit_map refuses objects that would not fit a u32 position index.
    debug_assert!(key_positions_fit_u32(entries.len()));
    let mut order: Vec<u32> = (0..entries.len() as u32).collect();
    order.sort_unstable_by(|&a, &b| {
        entries[a as usize]
            .0
            .cmp(&entries[b as usize].0)
            .then(a.cmp(&b))
    });
    let mut earliest_second: Option<u32> = None;
    for w in order.windows(2) {
        if entries[w[0] as usize].0 == entries[w[1] as usize].0 {
            // w[1] is a later occurrence of the same key; the first such pair in a run holds the
            // second occurrence, and later pairs in the run hold third and later ones.
            earliest_second = Some(earliest_second.map_or(w[1], |m| m.min(w[1])));
        }
    }
    earliest_second.map(|i| entries[i as usize].0.clone())
}

/// Parse raw UTF-8 JSON bytes with strict byte, depth, node, and duplicate-key enforcement.
pub fn parse_strict_json(
    raw: &[u8],
    max_bytes: usize,
    max_depth: usize,
    max_nodes: usize,
) -> Result<JsonVal, StrictJsonError> {
    if raw.len() > max_bytes {
        return Err(StrictJsonError::TooLarge {
            bytes: raw.len(),
            max_bytes,
        });
    }
    let text = std::str::from_utf8(raw).map_err(|_| StrictJsonError::InvalidUtf8)?;
    let mut budget = ParseBudget {
        max_depth,
        max_nodes,
        nodes: 0,
        error: None,
    };
    let mut de = serde_json::Deserializer::from_str(text);
    let result = StrictSeed {
        budget: &mut budget,
        depth: 0,
    }
    .deserialize(&mut de);

    match result {
        Ok(val) => {
            de.end()
                .map_err(|e| StrictJsonError::Syntax(e.to_string()))?;
            Ok(val)
        }
        Err(err) => {
            if let Some(strict_err) = budget.error {
                Err(strict_err)
            } else {
                Err(StrictJsonError::Syntax(err.to_string()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_keys_at_any_depth() {
        let dup_top = br#"{"a": 1, "a": 2}"#;
        assert_eq!(
            parse_strict_json(dup_top, 1024, 16, 100),
            Err(StrictJsonError::DuplicateKey("a".to_owned()))
        );
        let dup_nested = br#"{"outer": {"k": true, "k": false}}"#;
        assert_eq!(
            parse_strict_json(dup_nested, 1024, 16, 100),
            Err(StrictJsonError::DuplicateKey("k".to_owned()))
        );
    }

    #[test]
    fn enforces_byte_depth_and_node_limits() {
        assert!(matches!(
            parse_strict_json(b"{}", 1, 16, 100),
            Err(StrictJsonError::TooLarge { .. })
        ));
        assert_eq!(
            parse_strict_json(b"[[[[1]]]]", 1024, 2, 100),
            Err(StrictJsonError::DepthExceeded(2))
        );
        assert_eq!(
            parse_strict_json(b"[1,2,3,4,5]", 1024, 16, 3),
            Err(StrictJsonError::NodesExceeded(3))
        );
    }

    /// Reference semantics of the former B-tree parser: the first key (in document order)
    /// that already occurred is the reported duplicate; otherwise keys iterate sorted.
    #[test]
    fn compact_objects_match_reference_semantics_across_scan_threshold() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..1500 {
            let n = 1 + (next() % 140) as usize;
            let pool = 1 + (next() % 160) as usize; // small pools force duplicates
            let keys: Vec<String> = (0..n)
                .map(|_| format!("k{}", next() as usize % pool))
                .collect();
            let mut doc = String::from("{");
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    doc.push(',');
                }
                doc.push_str(&format!("\"{k}\":{i}"));
            }
            doc.push('}');
            let mut seen = std::collections::BTreeSet::new();
            let first_dup = keys.iter().find(|k| !seen.insert((*k).clone())).cloned();
            let got = parse_strict_json(doc.as_bytes(), 1 << 20, 8, 10_000);
            match first_dup {
                Some(k) => assert_eq!(
                    got,
                    Err(StrictJsonError::DuplicateKey(k)),
                    "round {round}: {doc}"
                ),
                None => {
                    let obj = got.expect("no duplicates");
                    let obj = obj.as_obj().unwrap();
                    let mut want: Vec<&String> = keys.iter().collect();
                    want.sort();
                    let have: Vec<&String> = obj.keys().collect();
                    assert_eq!(have, want, "round {round}");
                    for (i, k) in keys.iter().enumerate() {
                        assert_eq!(obj.get(k), Some(&JsonVal::Int(i as i64)));
                    }
                }
            }
        }
    }

    #[test]
    fn duplicate_is_reported_before_later_budget_errors() {
        // The duplicate key is read before the deeper value that would exceed depth.
        let doc = br#"{"a":1,"a":[[[[1]]]]}"#;
        assert_eq!(
            parse_strict_json(doc, 1024, 2, 100),
            Err(StrictJsonError::DuplicateKey("a".to_owned()))
        );
    }

    fn object_with_keys(n: usize) -> String {
        let body: Vec<String> = (0..n).map(|i| format!("\"k{i:03}\":0")).collect();
        format!("{{{}}}", body.join(","))
    }

    #[test]
    fn duplicate_on_17th_and_18th_key_is_detected_at_key_read() {
        // Keys 1..=16 are checked by the linear scan as they are read; the 17th and later keys are
        // only checked when the object ends (or an error leaves it) by `first_repeated_key`.
        for dup_at in [16usize, 17, 18, 40] {
            let mut keys: Vec<String> = (0..dup_at).map(|i| format!("k{i:03}")).collect();
            keys.push("k005".to_owned());
            let body: Vec<String> = keys.iter().map(|k| format!("\"{k}\":0")).collect();
            let doc = format!("{{{}}}", body.join(","));
            assert_eq!(
                parse_strict_json(doc.as_bytes(), 1 << 20, 8, 10_000),
                Err(StrictJsonError::DuplicateKey("k005".to_owned())),
                "duplicate after {dup_at} keys"
            );
        }
    }

    #[test]
    fn duplicate_beats_later_depth_and_node_errors_above_scan_threshold() {
        let mut body: Vec<String> = (0..20).map(|i| format!("\"k{i:03}\":0")).collect();
        body.push("\"k007\":[[[[1]]]]".to_owned()); // duplicate whose value would exceed depth
        let doc = format!("{{{}}}", body.join(","));
        assert_eq!(
            parse_strict_json(doc.as_bytes(), 1 << 20, 2, 10_000),
            Err(StrictJsonError::DuplicateKey("k007".to_owned()))
        );
    }

    #[test]
    fn node_limit_on_the_17th_keys_value_is_reported_as_nodes_exceeded() {
        // root object + 16 scalar values = 17 nodes; the 17th key's value is node 18.
        let doc = object_with_keys(17);
        assert_eq!(
            parse_strict_json(doc.as_bytes(), 1 << 20, 8, 17),
            Err(StrictJsonError::NodesExceeded(17))
        );
        assert!(parse_strict_json(doc.as_bytes(), 1 << 20, 8, 18).is_ok());
    }

    #[test]
    fn large_objects_stay_sorted_and_complete_in_adversarial_orders() {
        for order in 0..3 {
            let n = 5000usize;
            let mut ids: Vec<usize> = (0..n).collect();
            match order {
                0 => ids.reverse(),
                1 => {}                                   // ascending
                _ => ids.sort_by_key(|i| (i * 7919) % n), // scrambled
            }
            let body: Vec<String> = ids.iter().map(|i| format!("\"{i:05}\":{i}")).collect();
            let doc = format!("{{{}}}", body.join(","));
            let parsed = parse_strict_json(doc.as_bytes(), 1 << 22, 8, 100_000).unwrap();
            let obj = parsed.as_obj().unwrap();
            assert_eq!(obj.len(), n);
            let keys: Vec<&String> = obj.keys().collect();
            assert!(
                keys.windows(2).all(|w| w[0] < w[1]),
                "order {order} not sorted"
            );
            assert_eq!(obj.get("04999"), Some(&JsonVal::Int(4999)));
        }
    }

    // ---- differential test against the original at-read BTreeMap algorithm ----------------
    struct RefSeed<'a> {
        budget: &'a mut ParseBudget,
        depth: usize,
    }
    impl<'de> DeserializeSeed<'de> for RefSeed<'_> {
        type Value = JsonVal;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<JsonVal, D::Error> {
            self.budget.tick_node().map_err(serde::de::Error::custom)?;
            self.budget
                .check_depth(self.depth)
                .map_err(serde::de::Error::custom)?;
            d.deserialize_any(RefVisitor {
                budget: self.budget,
                depth: self.depth,
            })
        }
    }
    struct RefVisitor<'a> {
        budget: &'a mut ParseBudget,
        depth: usize,
    }
    impl<'de> Visitor<'de> for RefVisitor<'_> {
        type Value = JsonVal;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("any valid JSON value")
        }
        fn visit_bool<E>(self, v: bool) -> Result<JsonVal, E> {
            Ok(JsonVal::Bool(v))
        }
        fn visit_i64<E>(self, v: i64) -> Result<JsonVal, E> {
            Ok(JsonVal::Int(v))
        }
        fn visit_u64<E>(self, v: u64) -> Result<JsonVal, E> {
            Ok(i64::try_from(v).map_or(JsonVal::Uint(v), JsonVal::Int))
        }
        fn visit_f64<E>(self, v: f64) -> Result<JsonVal, E> {
            Ok(JsonVal::Float(v))
        }
        fn visit_str<E>(self, v: &str) -> Result<JsonVal, E> {
            Ok(JsonVal::Str(v.to_owned()))
        }
        fn visit_unit<E>(self) -> Result<JsonVal, E> {
            Ok(JsonVal::Null)
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<JsonVal, A::Error> {
            let mut items = Vec::new();
            while let Some(e) = seq.next_element_seed(RefSeed {
                budget: self.budget,
                depth: self.depth + 1,
            })? {
                items.push(e);
            }
            Ok(JsonVal::Arr(items))
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<JsonVal, A::Error> {
            let mut obj = std::collections::BTreeMap::new();
            while let Some(key) = map.next_key::<String>()? {
                if obj.contains_key(&key) {
                    let err = StrictJsonError::DuplicateKey(key);
                    let msg = err.to_string();
                    self.budget.error = Some(err);
                    return Err(serde::de::Error::custom(msg));
                }
                let val = map.next_value_seed(RefSeed {
                    budget: self.budget,
                    depth: self.depth + 1,
                })?;
                obj.insert(key, val);
            }
            Ok(JsonVal::Obj(JsonObj {
                entries: obj.into_iter().collect(),
            }))
        }
    }
    fn reference_parse(
        raw: &[u8],
        max_depth: usize,
        max_nodes: usize,
    ) -> Result<JsonVal, StrictJsonError> {
        let text = std::str::from_utf8(raw).map_err(|_| StrictJsonError::InvalidUtf8)?;
        let mut budget = ParseBudget {
            max_depth,
            max_nodes,
            nodes: 0,
            error: None,
        };
        let mut de = serde_json::Deserializer::from_str(text);
        let result = RefSeed {
            budget: &mut budget,
            depth: 0,
        }
        .deserialize(&mut de);
        match result {
            Ok(val) => {
                de.end()
                    .map_err(|e| StrictJsonError::Syntax(e.to_string()))?;
                Ok(val)
            }
            Err(err) => Err(budget
                .error
                .unwrap_or_else(|| StrictJsonError::Syntax(err.to_string()))),
        }
    }

    fn gen_value(next: &mut impl FnMut() -> u64, depth: usize, out: &mut String) {
        match (next() % 8, depth) {
            (0..=2, _) | (_, 5..) => out.push_str(&(next() % 100).to_string()),
            (3, _) => out.push_str("\"s\""),
            (4, _) => {
                out.push('[');
                for i in 0..(next() % 5) {
                    if i > 0 {
                        out.push(',');
                    }
                    gen_value(next, depth + 1, out);
                }
                out.push(']');
            }
            _ => {
                // objects of every size class, crossing the 16-key threshold, with repeats
                let n = match next() % 4 {
                    0 => (next() % 4) as usize,
                    1 => (next() % 18) as usize,
                    2 => 12 + (next() % 12) as usize,
                    _ => 15 + (next() % 40) as usize,
                };
                let pool = if next().is_multiple_of(3) {
                    3
                } else {
                    n.max(1) * 3 + 2
                };
                out.push('{');
                for i in 0..n {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!("\"k{}\":", next() as usize % pool));
                    gen_value(next, depth + 1, out);
                }
                out.push('}');
            }
        }
    }

    #[test]
    fn matches_original_algorithm_on_random_nested_documents_and_errors() {
        differential_against_original(3_000, 100);
    }

    /// Qualification run: `cargo test --release -p thinkbrain-core --lib -- --ignored`
    #[test]
    #[ignore = "slow: 40,000 random documents"]
    fn matches_original_algorithm_extended_qualification_run() {
        differential_against_original(40_000, 1_000);
    }

    fn differential_against_original(rounds: usize, min_each: usize) {
        let mut seed: u64 = 0xD1B5_4A32_D192_ED03;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut dup_errs, mut budget_errs, mut syntax_errs, mut oks) = (0, 0, 0, 0);
        for round in 0..rounds {
            let mut doc = String::new();
            gen_value(&mut next, 0, &mut doc);
            if next() % 4 == 0 {
                // corrupt: truncate or insert a stray byte at a random character boundary
                let cut = (next() as usize) % (doc.len() + 1);
                if doc.is_char_boundary(cut) {
                    if next() % 2 == 0 {
                        doc.truncate(cut);
                    } else {
                        doc.insert(cut, ['}', ']', ',', ':', '"', 'x'][(next() % 6) as usize]);
                    }
                }
            }
            if doc.len() > 1 << 16 {
                continue; // keep documents far below the byte cap; the reference has no size limit
            }
            let max_depth = 1 + (next() % 7) as usize;
            let max_nodes = 3 + (next() % 400) as usize;
            let want = reference_parse(doc.as_bytes(), max_depth, max_nodes);
            let got = parse_strict_json(doc.as_bytes(), 1 << 20, max_depth, max_nodes);
            assert_eq!(
                got, want,
                "round {round}: depth {max_depth} nodes {max_nodes}\n{doc}"
            );
            match &got {
                Ok(_) => oks += 1,
                Err(StrictJsonError::DuplicateKey(_)) => dup_errs += 1,
                Err(StrictJsonError::DepthExceeded(_) | StrictJsonError::NodesExceeded(_)) => {
                    budget_errs += 1
                }
                Err(_) => syntax_errs += 1,
            }
        }
        // the generator must actually exercise every outcome
        assert!(
            oks > min_each
                && dup_errs > min_each
                && budget_errs > min_each
                && syntax_errs > min_each / 2,
            "coverage: ok {oks} dup {dup_errs} budget {budget_errs} syntax {syntax_errs}"
        );
    }

    #[test]
    fn object_key_count_guard_refuses_exactly_at_the_u32_boundary() {
        assert!(!object_key_count_unindexable(0));
        assert!(!object_key_count_unindexable(u32::MAX as usize - 1));
        assert!(object_key_count_unindexable(u32::MAX as usize));
        // `u32::MAX as usize + 1` overflows where usize is 32 bits (wasm32), so only test it where it exists.
        if let Some(above) = (u32::MAX as usize).checked_add(1) {
            assert!(object_key_count_unindexable(above));
        }
        assert!(object_key_count_unindexable(usize::MAX));
    }

    /// GEM-021 M-09: the largest object `visit_map` can return (one key short of refusal) must
    /// satisfy the assertion `first_repeated_key` makes; the old `!unindexable(len)` form did not.
    #[test]
    fn largest_returnable_object_satisfies_the_position_assertion() {
        let largest_returnable = u32::MAX as usize;
        assert!(
            object_key_count_unindexable(largest_returnable),
            "the next key is refused"
        );
        assert!(
            key_positions_fit_u32(largest_returnable),
            "but this many entries still index"
        );
        assert!(key_positions_fit_u32(0));
        #[cfg(target_pointer_width = "64")]
        assert!(!key_positions_fit_u32(u32::MAX as usize + 1));
    }
}

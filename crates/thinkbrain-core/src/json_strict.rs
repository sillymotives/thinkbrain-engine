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
    /// Insert into an object known not to contain `key` (duplicate-checked by the caller).
    pub fn insert_new_sorted(&mut self, key: String, val: JsonVal) {
        match self.find(&key) {
            Ok(i) => self.entries[i].1 = val,
            Err(i) => self.entries.insert(i, (key, val)),
        }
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
    type IntoIter = std::iter::Map<std::slice::Iter<'a, (String, JsonVal)>, fn(&'a (String, JsonVal)) -> (&'a String, &'a JsonVal)>;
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

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        // Entries are collected in document order, then sorted once. Duplicate detection runs
        // when each key is read (before its value), exactly as the B-tree version did: a linear
        // scan while the object is small, and a transient hash-of-key set once it is large, so
        // a hostile object with many keys never costs quadratic time.
        const LINEAR_SCAN_MAX: usize = 16;
        let hasher = std::collections::hash_map::RandomState::new();
        let mut seen: Option<std::collections::HashSet<u64>> = None;
        let mut entries: Vec<(String, JsonVal)> = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            let dup = match &seen {
                None => entries.iter().any(|(k, _)| *k == key),
                Some(set) => {
                    set.contains(&std::hash::BuildHasher::hash_one(&hasher, &key))
                        && entries.iter().any(|(k, _)| *k == key)
                }
            };
            if dup {
                let err = StrictJsonError::DuplicateKey(key);
                let msg = err.to_string();
                self.budget.error = Some(err);
                return Err(serde::de::Error::custom(msg));
            }
            if let Some(set) = &mut seen {
                set.insert(std::hash::BuildHasher::hash_one(&hasher, &key));
            } else if entries.len() + 1 > LINEAR_SCAN_MAX {
                let mut set: std::collections::HashSet<u64> = entries
                    .iter()
                    .map(|(k, _)| std::hash::BuildHasher::hash_one(&hasher, k))
                    .collect();
                set.insert(std::hash::BuildHasher::hash_one(&hasher, &key));
                seen = Some(set);
            }
            let val = map.next_value_seed(StrictSeed {
                budget: self.budget,
                depth: self.depth + 1,
            })?;
            entries.push((key, val));
        }
        entries.shrink_to_fit();
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Ok(JsonVal::Obj(JsonObj { entries }))
    }
}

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
        for round in 0..400 {
            let n = 1 + (next() % 60) as usize;
            let pool = 1 + (next() % 70) as usize; // small pools force duplicates
            let keys: Vec<String> = (0..n).map(|_| format!("k{}", next() as usize % pool)).collect();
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
                Some(k) => assert_eq!(got, Err(StrictJsonError::DuplicateKey(k)), "round {round}: {doc}"),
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
}

//! Bounded, strict JSON parser that rejects duplicate object keys, excessive nesting,
//! and excessive node counts before AST compilation.

use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use std::collections::BTreeMap;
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
    Obj(BTreeMap<String, JsonVal>),
}

impl JsonVal {
    pub fn as_obj(&self) -> Option<&BTreeMap<String, JsonVal>> {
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
        let mut obj = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if obj.contains_key(&key) {
                let err = StrictJsonError::DuplicateKey(key);
                let msg = err.to_string();
                self.budget.error = Some(err);
                return Err(serde::de::Error::custom(msg));
            }
            let val = map.next_value_seed(StrictSeed {
                budget: self.budget,
                depth: self.depth + 1,
            })?;
            obj.insert(key, val);
        }
        Ok(JsonVal::Obj(obj))
    }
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
}

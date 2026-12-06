//! Deterministic 64-bit SplitMix64 RNG matching ThinkBrain's Python reference bit-for-bit.
//!
//! External JSON/FFI/WASM DTOs use [`DecimalU64`] to encode unsigned 64-bit integers as
//! decimal strings so JavaScript `Number` (`2^53 - 1`) never rounds seeds or RNG states.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// SplitMix64 Weyl increment constant.
pub const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
/// SplitMix64 first avalanche multiplier.
pub const MIX1: u64 = 0xBF58_476D_1CE4_E5B9;
/// SplitMix64 second avalanche multiplier.
pub const MIX2: u64 = 0x94D0_49BB_1331_11EB;

/// Exact `2^64` modulus used for unbiased `randbelow` rejection sampling.
pub const U64_MODULUS: u128 = 1u128 << 64;

/// Errors raised by deterministic RNG boundary checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RngError {
    /// `stop` must lie in `1..=2^64`.
    InvalidStop(u128),
    /// Cannot choose from an empty slice.
    EmptyChoices,
}

impl fmt::Display for RngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStop(stop) => {
                write!(f, "stop must be in the range 1..=2^64, got {stop}")
            }
            Self::EmptyChoices => write!(f, "cannot choose from an empty slice"),
        }
    }
}

impl std::error::Error for RngError {}

/// Lossless JSON wrapper encoding `u64` as a base-10 decimal string for JS/WASM safety.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DecimalU64(pub u64);

impl From<u64> for DecimalU64 {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<DecimalU64> for u64 {
    fn from(value: DecimalU64) -> Self {
        value.0
    }
}

impl Serialize for DecimalU64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

/// Strictly parse a canonical base-10 unsigned 64-bit decimal string.
///
/// Accepts `"0"` or `"[1-9][0-9]*"` within `u64`. Rejects the empty string, a leading `+` or `-`,
/// leading zeros (`"00"`, `"01"`), whitespace, non-ASCII digits and overflow, so one number has
/// exactly one spelling. The unsigned twin of [`parse_canonical_i64`].
pub fn parse_canonical_u64(s: &str) -> Result<u64, String> {
    if s.is_empty() {
        return Err("empty unsigned integer string".to_owned());
    }
    if s.len() > 1 && s.starts_with('0') {
        return Err(format!("leading zeros forbidden in integer string {s:?}"));
    }
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid unsigned integer string {s:?}"));
    }
    s.parse::<u64>()
        .map_err(|_| format!("unsigned u64 overflow for {s:?}"))
}

impl<'de> Deserialize<'de> for DecimalU64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = DecimalU64;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a decimal string or unsigned 64-bit integer")
            }

            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                Ok(DecimalU64(v))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_canonical_u64(v)
                    .map(DecimalU64)
                    .map_err(|e| E::custom(format!("invalid u64 decimal string: {e}")))
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

/// Lossless JSON wrapper encoding signed `i64` as a canonical base-10 decimal string
/// for JS/WASM safety (outside IEEE-754 `±(2^53 - 1)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DecimalI64(pub i64);

impl From<i64> for DecimalI64 {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<DecimalI64> for i64 {
    fn from(value: DecimalI64) -> Self {
        value.0
    }
}

/// Strictly parse a canonical base-10 signed 64-bit decimal string.
///
/// Accepts `"0"`, `"[1-9][0-9]*"`, or `"-[1-9][0-9]*"` within `[i64::MIN, i64::MAX]`.
/// Rejects leading `+`, leading zeros (`"00"`, `"01"`, `"-0"`, `"-01"`), whitespace, or overflow.
pub fn parse_canonical_i64(s: &str) -> Result<i64, String> {
    if s.is_empty() {
        return Err("empty signed integer string".to_owned());
    }
    let digits = if let Some(rest) = s.strip_prefix('-') {
        if rest.is_empty() || rest.starts_with('0') {
            return Err(format!("non-canonical negative integer string {s:?}"));
        }
        rest
    } else {
        if s.len() > 1 && s.starts_with('0') {
            return Err(format!("leading zeros forbidden in integer string {s:?}"));
        }
        s
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid signed integer string {s:?}"));
    }
    s.parse::<i64>()
        .map_err(|_| format!("signed i64 overflow for {s:?}"))
}

impl Serialize for DecimalI64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for DecimalI64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = DecimalI64;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a canonical signed decimal string or signed 64-bit integer")
            }

            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
                Ok(DecimalI64(v))
            }

            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
                i64::try_from(v)
                    .map(DecimalI64)
                    .map_err(|_| E::custom(format!("signed i64 overflow for {v}")))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_canonical_i64(v).map(DecimalI64).map_err(E::custom)
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

/// Normalise any signed/unsigned seed modulo `2^64` (two's-complement bit mask).
pub fn normalise_seed(seed: i128) -> u64 {
    (seed as u128 & (u64::MAX as u128)) as u64
}

/// Advance SplitMix64 by one step, returning `(next_state, output_u64)`.
pub fn next_u64(state: u64) -> (u64, u64) {
    let next_state = state.wrapping_add(GAMMA);
    let mut value = next_state;
    value = (value ^ (value >> 30)).wrapping_mul(MIX1);
    value = (value ^ (value >> 27)).wrapping_mul(MIX2);
    value ^= value >> 31;
    (next_state, value)
}

/// Draw a uniform `f64` in `[0.0, 1.0)` matching Python's `(value >> 11) * (1.0 / (1 << 53))`.
pub fn random_float(state: u64) -> (u64, f64) {
    let (next_state, value) = next_u64(state);
    let unit = ((value >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
    (next_state, unit)
}

/// Draw an unbiased integer in `0..stop` using rejection sampling over `u64`.
///
/// Supports the full Python contract `1 <= stop <= 2^64` without overflow or precision loss.
pub fn randbelow(state: u64, stop: u128) -> Result<(u64, u64), RngError> {
    let mut no_limit = || Ok::<(), ()>(());
    match randbelow_metered(state, stop, &mut no_limit) {
        Ok(v) => Ok(v),
        Err(MeteredRngError::Rng(e)) => Err(e),
        Err(MeteredRngError::Budget(())) => unreachable!("unbounded callback cannot fail"),
    }
}

/// Error returned by [`randbelow_metered`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeteredRngError<B> {
    Rng(RngError),
    Budget(B),
}

/// Draw an unbiased integer in `0..stop`, invoking `on_sample` for **every** SplitMix64
/// sample drawn—including every retry inside the rejection-sampling loop.
pub fn randbelow_metered<B, F>(
    mut state: u64,
    stop: u128,
    on_sample: &mut F,
) -> Result<(u64, u64), MeteredRngError<B>>
where
    F: FnMut() -> Result<(), B>,
{
    if stop == 0 || stop > U64_MODULUS {
        return Err(MeteredRngError::Rng(RngError::InvalidStop(stop)));
    }
    let limit = U64_MODULUS - (U64_MODULUS % stop);
    loop {
        on_sample().map_err(MeteredRngError::Budget)?;
        let (next_state, value) = next_u64(state);
        state = next_state;
        if (value as u128) < limit {
            return Ok((state, ((value as u128) % stop) as u64));
        }
    }
}

/// Deterministically select one item from a non-empty slice using [`randbelow`].
pub fn choose<T>(state: u64, values: &[T]) -> Result<(u64, &T), RngError> {
    if values.is_empty() {
        return Err(RngError::EmptyChoices);
    }
    let (next_state, idx) = randbelow(state, values.len() as u128)?;
    Ok((next_state, &values[idx as usize]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn canonical_u64_has_exactly_one_spelling() {
        use super::parse_canonical_u64 as p;
        assert_eq!(p("0"), Ok(0));
        assert_eq!(p("7"), Ok(7));
        assert_eq!(p("18446744073709551615"), Ok(u64::MAX));
        for bad in [
            "",
            "00",
            "01",
            "+1",
            "-0",
            "-1",
            " 1",
            "1 ",
            "1_0",
            "0x1",
            "１",
            "١",
            "1e3",
            "18446744073709551616",
            "99999999999999999999999",
        ] {
            assert!(p(bad).is_err(), "{bad:?} must be refused");
        }
    }

    #[test]
    fn decimal_u64_strings_are_strict_but_raw_integers_still_work() {
        let ok: DecimalU64 = serde_json::from_str("\"12\"").unwrap();
        assert_eq!(ok.0, 12);
        assert!(serde_json::from_str::<DecimalU64>("\"012\"").is_err());
        assert!(serde_json::from_str::<DecimalU64>("\"+12\"").is_err());
        let raw: DecimalU64 = serde_json::from_str("12").unwrap();
        assert_eq!(raw.0, 12);
    }

    use super::*;

    #[test]
    fn normalise_seed_handles_full_range_and_negatives() {
        assert_eq!(normalise_seed(0), 0);
        assert_eq!(normalise_seed(-1), u64::MAX);
        assert_eq!(normalise_seed(u64::MAX as i128), u64::MAX);
        assert_eq!(normalise_seed(U64_MODULUS as i128), 0);
        assert_eq!(normalise_seed((U64_MODULUS + 42) as i128), 42);
    }

    #[test]
    fn randbelow_bounds_include_two_to_the_64() {
        assert_eq!(randbelow(0, 0), Err(RngError::InvalidStop(0)));
        assert_eq!(
            randbelow(0, U64_MODULUS + 1),
            Err(RngError::InvalidStop(U64_MODULUS + 1))
        );

        // stop = 1 always returns 0 after exactly one SplitMix64 step
        let (s1, v1) = randbelow(42, 1).expect("stop=1 valid");
        assert_eq!(v1, 0);
        assert_eq!(s1, next_u64(42).0);

        // stop = 2^64 accepts every u64 on the first draw with zero rejection
        let (s_max, v_max) = randbelow(u64::MAX, U64_MODULUS).expect("stop=2^64 valid");
        let (exp_s, exp_v) = next_u64(u64::MAX);
        assert_eq!((s_max, v_max), (exp_s, exp_v));
    }

    #[test]
    fn decimal_u64_round_trips_above_js_safe_integer_limit() {
        let huge = DecimalU64(u64::MAX);
        let json = serde_json::to_string(&huge).expect("serialize DecimalU64");
        assert_eq!(json, "\"18446744073709551615\"");
        let parsed: DecimalU64 = serde_json::from_str(&json).expect("deserialize string");
        assert_eq!(parsed.0, u64::MAX);
        let parsed_raw: DecimalU64 =
            serde_json::from_str("18446744073709551615").expect("deserialize raw u64");
        assert_eq!(parsed_raw.0, u64::MAX);
    }

    #[test]
    fn decimal_i64_round_trips_full_signed_range_and_rejects_non_canonical() {
        for &n in &[
            i64::MIN,
            -(1i64 << 53) - 1,
            -(1i64 << 53),
            -1,
            0,
            1,
            1i64 << 53,
            (1i64 << 53) + 1,
            i64::MAX,
        ] {
            let d = DecimalI64(n);
            let json = serde_json::to_string(&d).expect("serialize DecimalI64");
            assert_eq!(json, format!("\"{n}\""));
            let back: DecimalI64 = serde_json::from_str(&json).expect("deserialize DecimalI64");
            assert_eq!(back.0, n);
            let raw_back: DecimalI64 =
                serde_json::from_str(&n.to_string()).expect("deserialize raw i64");
            assert_eq!(raw_back.0, n);
        }

        for bad in [
            "",
            "+0",
            "+1",
            "-0",
            "00",
            "01",
            "-01",
            " 1",
            "1 ",
            "-",
            "9223372036854775808",
            "-9223372036854775809",
            "1.0",
            "abc",
        ] {
            assert!(
                parse_canonical_i64(bad).is_err(),
                "expected parse_canonical_i64({bad:?}) to fail"
            );
            let quoted = serde_json::to_string(bad).unwrap();
            assert!(
                serde_json::from_str::<DecimalI64>(&quoted).is_err(),
                "expected DecimalI64 serde to reject {quoted}"
            );
        }
    }

    #[test]
    fn reference_corpus_rng_vectors_match_bit_for_bit() {
        #[derive(Deserialize)]
        struct Corpus {
            vectors: Vec<Vector>,
        }
        #[derive(Deserialize)]
        struct Vector {
            seed: u64,
            normalised_seed: u64,
            next_u64_steps: Vec<U64Step>,
            randbelow_samples: Vec<RandBelowSample>,
        }
        #[derive(Deserialize)]
        struct U64Step {
            next_state: u64,
            u64: u64,
        }
        #[derive(Deserialize)]
        struct RandBelowSample {
            stop: u128,
            value: u64,
            next_state: u64,
        }

        let raw = include_str!("../../../fixtures/reference_corpus_v1/rng_vectors.json");
        let corpus: Corpus = serde_json::from_str(raw).expect("parse frozen rng_vectors.json");
        assert_eq!(corpus.vectors.len(), 6);

        for vec in corpus.vectors {
            assert_eq!(normalise_seed(vec.seed as i128), vec.normalised_seed);
            let mut st = vec.normalised_seed;
            for step in vec.next_u64_steps {
                let (ns, val) = next_u64(st);
                assert_eq!(ns, step.next_state);
                assert_eq!(val, step.u64);
                st = ns;
            }
            let mut rb_st = vec.normalised_seed;
            for sample in vec.randbelow_samples {
                let (ns, pick) = randbelow(rb_st, sample.stop).expect("valid stop");
                assert_eq!(pick, sample.value);
                assert_eq!(ns, sample.next_state);
                rb_st = ns;
            }
        }
    }
}

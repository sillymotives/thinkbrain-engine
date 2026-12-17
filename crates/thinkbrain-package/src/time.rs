//! Minimal, deterministic ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SSZ`) timestamp parser.
//!
//! Zero external date/time dependencies and zero platform clock calls inside the
//! shared package crate.

/// Parse a strict `YYYY-MM-DDTHH:MM:SSZ` UTC timestamp into Unix epoch seconds.
pub(crate) fn parse_iso_utc(raw: &str) -> Result<i64, String> {
    let bytes = raw.as_bytes();
    if bytes.len() != 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
        || bytes[19] != b'Z'
    {
        return Err(format!(
            "timestamp must match YYYY-MM-DDTHH:MM:SSZ (got {raw:?})"
        ));
    }
    let year = parse_digits(&bytes[0..4])? as i64;
    let month = parse_digits(&bytes[5..7])?;
    let day = parse_digits(&bytes[8..10])?;
    let hour = parse_digits(&bytes[11..13])?;
    let minute = parse_digits(&bytes[14..16])?;
    let second = parse_digits(&bytes[17..19])?;

    if !(1970..=9999).contains(&year) {
        return Err(format!("timestamp year out of range: {year}"));
    }
    if !(1..=12).contains(&month) {
        return Err(format!("timestamp month out of range: {month}"));
    }
    let max_day = days_in_month(year, month);
    if !(1..=max_day).contains(&day) {
        return Err(format!(
            "timestamp day {day} out of range for {year:04}-{month:02}"
        ));
    }
    if hour > 23 || minute > 59 || second > 59 {
        return Err(format!("timestamp time component out of range in {raw:?}"));
    }

    let days = days_from_civil(year, month, day);
    Ok(days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second))
}

fn parse_digits(slice: &[u8]) -> Result<u32, String> {
    let mut acc = 0u32;
    for &b in slice {
        if !b.is_ascii_digit() {
            return Err("non-digit in ISO-8601 timestamp".to_owned());
        }
        acc = acc * 10 + u32::from(b - b'0');
    }
    Ok(acc)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Howard Hinnant's civil-from-days formula: days since 1970-01-01.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_utc_epochs_and_rejects_invalid_dates() {
        assert_eq!(parse_iso_utc("1970-01-01T00:00:00Z").unwrap(), 0);
        assert_eq!(
            parse_iso_utc("2026-12-17T00:00:00Z").unwrap(),
            1_797_465_600
        );
        assert_eq!(
            parse_iso_utc("2024-02-29T23:59:59Z").unwrap(),
            1_709_251_199
        );
        assert!(parse_iso_utc("2025-02-29T00:00:00Z").is_err());
        assert!(parse_iso_utc("2026-12-17T00:00:00+00:00").is_err());
        assert!(parse_iso_utc("2026-13-01T00:00:00Z").is_err());
        assert!(parse_iso_utc("2026-12-17T24:00:00Z").is_err());
    }
}

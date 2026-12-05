//! Time handling on `jiff`: stored timestamps (`created`, `materialized`) are RFC 3339 with an offset; user-given
//! `--since`/`--until` bounds may also be civil dates or datetimes, read in the system time zone (`TZ` honored).

use anyhow::{Result, anyhow, bail};
use jiff::civil::{Date, DateTime};
use jiff::fmt::temporal::Pieces;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan, ZonedDateTime};

/// Now, in the system time zone, as stored in `created`: `2026-12-04T11:29:00-06:00`.
pub(crate) fn now_iso() -> String {
    ZonedDateTime::now().strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// Now with milliseconds, for session ledger events (turn latency): `2026-12-04T11:29:00.123-06:00`.
pub(crate) fn now_iso_ms() -> String {
    ZonedDateTime::now().strftime("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string()
}

/// A stored timestamp with the offset it was recorded in, or None unless it is RFC 3339 with an offset.
pub(crate) fn parse_stored(text: &str) -> Option<ZonedDateTime> {
    let ts: Timestamp = text.parse().ok()?;
    let offset = Pieces::parse(text).ok()?.to_numeric_offset()?;
    Some(ts.to_zoned_datetime(TimeZone::fixed(offset)))
}

/// The instant of a stored timestamp.
pub(crate) fn instant(text: &str) -> Option<Timestamp> {
    parse_stored(text).map(|z| z.timestamp())
}

/// A --since/--until bound. A date or partial date (2026, 2026-12, 2026-12-04) is a period in local time:
/// --since takes its start, --until the start of the next period (exclusive). A timestamp is taken as is, a
/// datetime without an offset as local time; --until includes that instant.
pub(crate) fn time_bound(text: &str, end: bool) -> Result<Timestamp> {
    let text = text.trim();
    let parts: Vec<&str> = text.split('-').collect();
    let is_num =
        |s: &str, len: std::ops::RangeInclusive<usize>| len.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    if parts.len() <= 3 && is_num(parts[0], 4..=4) && parts[1..].iter().all(|p| is_num(p, 1..=2)) {
        let num = |k: usize| parts.get(k).map_or(Ok(1), |x| x.parse::<i8>());
        let start =
            Date::new(parts[0].parse()?, num(1)?, num(2)?).map_err(|e| anyhow!("'{text}' is not a valid date: {e}"))?;
        let period = match parts.len() {
            1 => 1.year(),
            2 => 1.month(),
            _ => 1.day(),
        };
        let date = if end { start.checked_add(period)? } else { start };
        return Ok(date.to_zoned_datetime(TimeZone::system())?.timestamp());
    }
    let ts = if let Ok(ts) = text.parse::<Timestamp>() {
        ts
    } else if let Ok(dt) = text.parse::<DateTime>() {
        dt.to_zoned_datetime(TimeZone::system())?.timestamp()
    } else {
        bail!("'{text}' is not a date (2026-12-04) or ISO 8601 timestamp");
    };
    Ok(if end { ts.checked_add(1.nanosecond())? } else { ts })
}

/// How an item's `created` is shown: a local date and time, or a date padded to the same width.
pub(crate) fn when(created: &str) -> String {
    if let Some(ts) = instant(created) {
        return ts.to_zoned_datetime(TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string();
    }
    match created.parse::<Date>() {
        Ok(d) if !created.contains('T') => format!("{d}      "),
        _ if created.is_empty() => "?".into(),
        _ => created.to_string(),
    }
}

/// A duration for people: `850ms`, `12.3s`, `4m05s`, `2h07m`.
pub(crate) fn duration(ms: i64) -> String {
    let ms = ms.max(0);
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else if ms < 3_600_000 {
        format!("{}m{:02}s", ms / 60_000, ms / 1000 % 60)
    } else {
        format!("{}h{:02}m", ms / 3_600_000, ms / 60_000 % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(s: &str) -> Timestamp {
        s.parse().unwrap()
    }

    #[test]
    fn stored_timestamps_need_an_offset() {
        let z = parse_stored("2026-12-04T10:52:45-06:00").unwrap();
        assert_eq!((z.year(), z.month(), z.day(), z.hour()), (2026, 12, 4, 10));
        assert_eq!(z.offset().seconds(), -21600);
        assert_eq!(parse_stored("2026-12-04T10:52:45Z").unwrap().offset().seconds(), 0);
        assert_eq!(instant("2026-12-04T10:52:45.5+05:30"), Some(ts("2026-12-04T05:22:45.5Z")));
        for bad in ["", "yesterday", "2026-12-04", "2026-12-04T10:52", "2026-13-01T00:00:00Z", "2026-02-30T00:00:00Z"] {
            assert_eq!(parse_stored(bad), None, "{bad}");
        }
    }

    #[test]
    fn instants_compare_across_offsets() {
        let a = instant("2026-12-04T23:30:00-06:00").unwrap(); // 05:30Z on the 5th
        let b = instant("2026-12-05T01:00:00+05:00").unwrap(); // 20:00Z on the 4th
        assert!(b < a);
        assert_eq!(a, ts("2026-12-05T05:30:00Z"));
    }

    #[test]
    fn time_bounds() {
        assert_eq!(time_bound("2026-12-04T21:00:00+00:00", false).unwrap(), ts("2026-12-04T21:00:00Z"));
        assert!(time_bound("2026-12-04T21:00:00+00:00", true).unwrap() > ts("2026-12-04T21:00:00Z"));
        // dates are periods in local time
        let day = time_bound("2026-12-04", false).unwrap();
        let next = time_bound("2026-12-04", true).unwrap();
        assert_eq!(next, time_bound("2026-12-05", false).unwrap());
        assert!(next > day);
        assert_eq!(time_bound("2026-12", false).unwrap(), time_bound("2026-12-01", false).unwrap());
        assert_eq!(time_bound("2026-12", true).unwrap(), time_bound("2027-01-01", false).unwrap());
        assert_eq!(time_bound("2026", true).unwrap(), time_bound("2027", false).unwrap());
        assert_eq!(time_bound("2026-2-3", false).unwrap(), time_bound("2026-02-03", false).unwrap());
        assert_eq!(
            time_bound("2026-12-04T10:00", false).unwrap(),
            "2026-12-04T10:00".parse::<DateTime>().unwrap().to_zoned_datetime(TimeZone::system()).unwrap().timestamp()
        );
        for bad in ["yesterday", "2026-13", "2026-02-30"] {
            assert!(time_bound(bad, false).is_err(), "{bad}");
        }
    }

    #[test]
    fn now_iso_is_a_stored_timestamp() {
        let s = now_iso();
        assert_eq!(s.len(), 25, "{s}");
        let t = instant(&s).unwrap();
        assert!(Timestamp::now().duration_since(t).as_secs().abs() < 5);
    }

    #[test]
    fn now_iso_ms_is_a_stored_timestamp_with_milliseconds() {
        let s = now_iso_ms();
        assert_eq!(s.len(), 29, "{s}");
        assert_eq!(&s[19..20], ".", "{s}");
        let t = instant(&s).unwrap();
        assert!(Timestamp::now().duration_since(t).as_secs().abs() < 5);
    }

    #[test]
    fn when_renders_dates_and_times() {
        assert_eq!(when("2026-12-04"), "2026-12-04      ");
        assert_eq!(when(""), "?");
        assert_eq!(when("garbage"), "garbage");
        let local = ts("2026-12-04T10:52:45Z").to_zoned_datetime(TimeZone::system());
        assert_eq!(when("2026-12-04T10:52:45Z"), local.strftime("%Y-%m-%d %H:%M").to_string());
    }

    #[test]
    fn durations_for_people() {
        let cases = [
            (-5, "0ms"),
            (850, "850ms"),
            (12_345, "12.3s"),
            (59_949, "59.9s"),
            (245_000, "4m05s"),
            (7_620_000, "2h07m"),
        ];
        for (ms, want) in cases {
            assert_eq!(duration(ms), want, "{ms}");
        }
    }
}

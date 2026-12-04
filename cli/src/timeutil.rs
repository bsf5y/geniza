//! Date and time handling equivalent to the Python `datetime` calls in `bin/recall`, using libc for the local
//! time zone (so `TZ` is honored exactly as Python honors it).

/// A datetime as `datetime.fromisoformat` returns it: wall-clock fields plus an optional UTC offset (seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub micro: u32,
    pub offset: Option<i32>,
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// (year, month, day) of a day count since 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
    }
}

fn digits(s: &[u8]) -> Option<u32> {
    if s.is_empty() || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    s.iter().try_fold(0u32, |acc, &c| acc.checked_mul(10)?.checked_add((c - b'0') as u32))
}

/// The date part: YYYY-MM-DD, YYYYMMDD, YYYY-Www-D, YYYYWwwD. Returns (y, m, d, bytes consumed).
fn parse_date(s: &[u8]) -> Option<(i64, u32, u32, usize)> {
    if s.len() < 7 {
        return None;
    }
    let y = digits(&s[..4])? as i64;
    let ext = s[4] == b'-';
    let p = if ext { 5 } else { 4 };
    if s.get(p) == Some(&b'W') {
        // ISO week date
        let w = digits(s.get(p + 1..p + 3)?)?;
        let (dpos, len) = if ext { (p + 4, p + 5) } else { (p + 3, p + 4) };
        let (d, used) = match s.get(dpos..len) {
            Some(x) if !ext || s.get(p + 3) == Some(&b'-') => (digits(x)?, len),
            _ => (1, p + 3),
        };
        if !(1..=53).contains(&w) || !(1..=7).contains(&d) {
            return None;
        }
        let jan4 = days_from_civil(y, 1, 4);
        let wd = (jan4 + 3).rem_euclid(7); // 0 = Monday
        let monday = jan4 - wd;
        let (yy, mm, dd) = civil_from_days(monday + (w as i64 - 1) * 7 + d as i64 - 1);
        return Some((yy, mm, dd, used));
    }
    let (m, d, used) = if ext {
        if s.len() < 10 || s[7] != b'-' {
            return None;
        }
        (digits(&s[5..7])?, digits(&s[8..10])?, 10)
    } else {
        if s.len() < 8 {
            return None;
        }
        (digits(&s[4..6])?, digits(&s[6..8])?, 8)
    };
    if !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) || y < 1 {
        return None;
    }
    Some((y, m, d, used))
}

/// HH[[:]MM[[:]SS[[.,]ffffff]]] → (h, m, s, us, bytes consumed).
fn parse_time(s: &[u8]) -> Option<(u32, u32, u32, u32, usize)> {
    let h = digits(s.get(..2)?)?;
    let mut i = 2;
    let mut parts = vec![h];
    let ext = s.get(2) == Some(&b':');
    while parts.len() < 3 {
        let j = if ext { if s.get(i) == Some(&b':') { i + 1 } else { break } } else { i };
        match s.get(j..j + 2).and_then(digits) {
            Some(v) => {
                parts.push(v);
                i = j + 2;
            }
            None => {
                if ext { return None; }
                break;
            }
        }
    }
    let mut us = 0;
    if parts.len() == 3 && matches!(s.get(i), Some(b'.') | Some(b',')) {
        let start = i + 1;
        let mut j = start;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
        }
        if j == start {
            return None;
        }
        let frac = &s[start..j.min(start + 6)];
        us = digits(frac)? * 10u32.pow(6 - frac.len() as u32);
        i = j;
    }
    let (m, sec) = (*parts.get(1).unwrap_or(&0), *parts.get(2).unwrap_or(&0));
    if h > 24 || m > 59 || sec > 59 || (h == 24 && (m, sec, us) != (0, 0, 0)) {
        return None;
    }
    Some((h, m, sec, us, i))
}

/// Z, ±HH, ±HHMM, ±HH:MM, ±HH:MM:SS[.ffffff] → offset in seconds (microseconds are dropped).
fn parse_offset(s: &[u8]) -> Option<i32> {
    if s == b"Z" {
        return Some(0);
    }
    let sign = match s.first()? { b'+' => 1, b'-' => -1, _ => return None };
    let (h, m, sec, _, used) = parse_time(&s[1..])?;
    if used != s.len() - 1 || h > 23 {
        return None;
    }
    Some(sign * (h * 3600 + m * 60 + sec) as i32)
}

/// `datetime.fromisoformat` (Python 3.11+): None if the text is not an ISO 8601 date or datetime.
pub fn parse_iso(text: &str) -> Option<DateTime> {
    let s = text.as_bytes();
    let (year, month, day, used) = parse_date(s)?;
    let mut d = DateTime { year, month, day, hour: 0, minute: 0, second: 0, micro: 0, offset: None };
    if used == s.len() {
        return Some(d);
    }
    // any single character separates the date and the time
    let sep_len = text[used..].chars().next()?.len_utf8();
    let rest = &s[used + sep_len..];
    let (h, m, sec, us, tused) = parse_time(rest)?;
    let mut tz = &rest[tused..];
    while tz.first() == Some(&b' ') {
        tz = &tz[1..];
    }
    if !tz.is_empty() {
        d.offset = Some(parse_offset(tz)?);
    }
    (d.hour, d.minute, d.second, d.micro) = (h, m, sec, us);
    if h == 24 {
        let (y2, m2, d2) = civil_from_days(days_from_civil(year, month, day) + 1);
        (d.year, d.month, d.day, d.hour) = (y2, m2, d2, 0);
    }
    Some(d)
}

impl DateTime {
    /// Microseconds since the epoch of the wall-clock fields read as UTC.
    fn wall_micros(&self) -> i64 {
        let days = days_from_civil(self.year, self.month, self.day);
        ((days * 86400 + (self.hour * 3600 + self.minute * 60 + self.second) as i64) * 1_000_000) + self.micro as i64
    }

    /// The instant (microseconds since the epoch); a naive datetime is local time, as `astimezone()` reads it.
    pub fn instant(&self) -> i64 {
        match self.offset {
            Some(off) => self.wall_micros() - off as i64 * 1_000_000,
            None => local_naive_to_instant(self),
        }
    }
}

extern "C" {
    fn tzset();
}

fn tm_of(secs: i64) -> libc::tm {
    let t: libc::time_t = secs as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        tzset();
        libc::localtime_r(&t, &mut tm);
    }
    tm
}

/// The local UTC offset (seconds) at an instant.
pub fn local_offset_at(secs: i64) -> i32 {
    tm_of(secs).tm_gmtoff as i32
}

/// The local wall-clock time of an instant, with its offset.
pub fn local_from_instant(micros: i64) -> DateTime {
    let secs = micros.div_euclid(1_000_000);
    let tm = tm_of(secs);
    DateTime {
        year: tm.tm_year as i64 + 1900,
        month: tm.tm_mon as u32 + 1,
        day: tm.tm_mday as u32,
        hour: tm.tm_hour as u32,
        minute: tm.tm_min as u32,
        second: tm.tm_sec as u32,
        micro: micros.rem_euclid(1_000_000) as u32,
        offset: Some(tm.tm_gmtoff as i32),
    }
}

/// The instant of a naive local wall-clock time: a port of Python's `datetime._mktime` with fold=0.
pub fn local_naive_to_instant(dt: &DateTime) -> i64 {
    let t = dt.wall_micros().div_euclid(1_000_000);
    let local = |u: i64| u + local_offset_at(u) as i64;
    let a = local(t) - t;
    let u1 = t - a;
    let t1 = local(u1);
    let b;
    if t1 == t {
        let u2 = u1 - 24 * 3600;
        let bb = local(u2) - u2;
        if a == bb {
            return u1 * 1_000_000 + dt.micro as i64;
        }
        b = bb;
    } else {
        b = t1 - u1;
    }
    let u2 = t - b;
    let t2 = local(u2);
    let u = if t2 == t {
        u2
    } else if t1 == t {
        u1
    } else {
        u1.max(u2) // in the gap
    };
    u * 1_000_000 + dt.micro as i64
}

pub fn now_micros() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as i64).unwrap_or(0)
}

/// `+HH:MM` (with `:SS` when needed), as Python's isoformat writes an offset.
pub fn fmt_offset(off: i32) -> String {
    let sign = if off < 0 { '-' } else { '+' };
    let a = off.abs();
    let (h, m, s) = (a / 3600, a % 3600 / 60, a % 60);
    if s != 0 { format!("{sign}{h:02}:{m:02}:{s:02}") } else { format!("{sign}{h:02}:{m:02}") }
}

/// `datetime.now().astimezone().isoformat(timespec="seconds")`.
pub fn now_iso() -> String {
    let d = local_from_instant(now_micros());
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}", d.year, d.month, d.day, d.hour, d.minute, d.second,
            fmt_offset(d.offset.unwrap_or(0)))
}

/// A --since/--until bound as an instant (microseconds). A date or partial date (2026, 2026-12, 2026-12-04) is a
/// period in local time: --since takes its start, --until the start of the next period (exclusive). A timestamp
/// without an offset is local time; --until includes that instant.
pub fn time_bound(text: &str, end: bool) -> Result<i64, String> {
    let text = crate::util::py_strip(text);
    let parts: Vec<&str> = text.split('-').collect();
    let is_num = |s: &str, lo: usize, hi: usize| s.len() >= lo && s.len() <= hi && s.bytes().all(|b| b.is_ascii_digit());
    let date_like = !parts.is_empty() && parts.len() <= 3 && is_num(parts[0], 4, 4)
        && parts[1..].iter().all(|p| is_num(p, 1, 2));
    if date_like {
        let y: i64 = parts[0].parse().unwrap();
        let mo: u32 = parts.get(1).map(|x| x.parse().unwrap()).unwrap_or(1);
        let d: u32 = parts.get(2).map(|x| x.parse().unwrap()).unwrap_or(1);
        if !(1..=12).contains(&mo) {
            return Err("month must be in 1..12".into());
        }
        if d < 1 || d > days_in_month(y, mo) {
            return Err("day is out of range for month".into());
        }
        let (y, mo, d) = if !end {
            (y, mo, d)
        } else if parts.len() == 3 {
            civil_from_days(days_from_civil(y, mo, d) + 1)
        } else if parts.len() == 2 {
            if mo == 12 { (y + 1, 1, 1) } else { (y, mo + 1, 1) }
        } else {
            (y + 1, 1, 1)
        };
        let naive = DateTime { year: y, month: mo, day: d, hour: 0, minute: 0, second: 0, micro: 0, offset: None };
        return Ok(naive.instant());
    }
    match parse_iso(text) {
        Some(t) => Ok(t.instant() + if end { 1 } else { 0 }),
        None => Err(format!("'{text}' is not a date (2026-12-04) or ISO 8601 timestamp")),
    }
}

/// How an item's `created` is shown: a local date and time, or a date padded to the same width.
pub fn when(created: &str) -> String {
    let d = match parse_iso(created) {
        Some(d) => d,
        None => return if created.is_empty() { "?".into() } else { created.to_string() },
    };
    if !created.contains('T') {
        return format!("{:04}-{:02}-{:02}      ", d.year, d.month, d.day);
    }
    let l = local_from_instant(d.instant());
    format!("{:04}-{:02}-{:02} {:02}:{:02}", l.year, l.month, l.day, l.hour, l.minute)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32, us: u32, off: Option<i32>) -> DateTime {
        DateTime { year: y, month: mo, day: d, hour: h, minute: mi, second: s, micro: us, offset: off }
    }

    #[test]
    fn civil_round_trip() {
        for z in [-800_000i64, -1, 0, 1, 365, 20_000, 20_791, 2_000_000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(days_from_civil(2026, 12, 4), 20_791);
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
    }

    #[test]
    fn parse_iso_formats() {
        assert_eq!(parse_iso("2026-12-04T10:52:45-06:00"), Some(dt(2026, 12, 4, 10, 52, 45, 0, Some(-21600))));
        assert_eq!(parse_iso("2026-12-04T10:52:45Z"), Some(dt(2026, 12, 4, 10, 52, 45, 0, Some(0))));
        assert_eq!(parse_iso("2026-12-04T10:52:45.5+05:30"), Some(dt(2026, 12, 4, 10, 52, 45, 500_000, Some(19800))));
        assert_eq!(parse_iso("2026-12-04"), Some(dt(2026, 12, 4, 0, 0, 0, 0, None)));
        assert_eq!(parse_iso("2026-12-04 10:52"), Some(dt(2026, 12, 4, 10, 52, 0, 0, None)));
        assert_eq!(parse_iso("20261204T105245"), Some(dt(2026, 12, 4, 10, 52, 45, 0, None)));
        assert_eq!(parse_iso("2026-12-04T10"), Some(dt(2026, 12, 4, 10, 0, 0, 0, None)));
        assert_eq!(parse_iso("2026-12-04T10:52:45+0100"), Some(dt(2026, 12, 4, 10, 52, 45, 0, Some(3600))));
        for bad in ["", "yesterday", "2026-13-01", "2026-02-30", "2026-12-04T25:00", "2026-12", "2026-12-04T10:61"] {
            assert_eq!(parse_iso(bad), None, "{bad}");
        }
    }

    #[test]
    fn instants_compare_across_offsets() {
        let a = parse_iso("2026-12-04T23:30:00-06:00").unwrap().instant(); // 05:30Z on the 5th
        let b = parse_iso("2026-12-05T01:00:00+05:00").unwrap().instant(); // 20:00Z on the 4th
        assert!(b < a);
        assert_eq!(a, parse_iso("2026-12-05T05:30:00Z").unwrap().instant());
    }

    #[test]
    fn time_bounds() {
        let t = |s: &str| parse_iso(s).unwrap().instant();
        assert_eq!(time_bound("2026-12-04T21:00:00+00:00", false).unwrap(), t("2026-12-04T21:00:00Z"));
        assert_eq!(time_bound("2026-12-04T21:00:00+00:00", true).unwrap(), t("2026-12-04T21:00:00Z") + 1);
        // dates are periods in local time
        let day = time_bound("2026-12-04", false).unwrap();
        assert_eq!(time_bound("2026-12-04", true).unwrap() - day, 86_400_000_000);
        assert_eq!(time_bound("2026-12", false).unwrap(), time_bound("2026-12-01", false).unwrap());
        assert_eq!(time_bound("2026-12", true).unwrap(), time_bound("2027-01-01", false).unwrap());
        assert_eq!(time_bound("2026", true).unwrap(), time_bound("2027", false).unwrap());
        assert_eq!(time_bound("2026-2-3", false).unwrap(), time_bound("2026-02-03", false).unwrap());
        assert!(time_bound("yesterday", false).is_err());
    }

    #[test]
    fn now_iso_is_parseable_with_offset() {
        let s = now_iso();
        let d = parse_iso(&s).unwrap();
        assert!(d.offset.is_some(), "{s}");
        assert_eq!(s.len(), 25, "{s}");
        assert!((d.instant() - now_micros()).abs() < 5_000_000);
    }

    #[test]
    fn when_renders_dates_and_times() {
        assert_eq!(when("2026-12-04"), "2026-12-04      ");
        assert_eq!(when(""), "?");
        assert_eq!(when("garbage"), "garbage");
        let local = local_from_instant(parse_iso("2026-12-04T10:52:45Z").unwrap().instant());
        assert_eq!(when("2026-12-04T10:52:45Z"),
                   format!("{:04}-{:02}-{:02} {:02}:{:02}", local.year, local.month, local.day, local.hour, local.minute));
    }
}

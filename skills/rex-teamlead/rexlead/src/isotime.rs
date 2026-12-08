//! Timestamps as `rexlead/team.py` reads and writes them: Python 3.13's
//! `datetime.fromisoformat`, `isoformat()`, aware and naive comparison, and
//! the `strftime` layouts the board prints.
//!
//! [`Stamp::parse`] ports `_pydatetime`'s `fromisoformat` (dates `YYYY-MM-DD`,
//! `YYYYMMDD` and ISO weeks, any one-character separator, times to the
//! microsecond with `.` or `,`, offsets `Z` or `±HH[[:]MM[[:]SS[.f]]]`).

use std::cmp::Ordering;

const MICROS_PER_DAY: i128 = 86_400_000_000;
/// The proleptic Gregorian ordinal of 1970-01-01 (0001-01-01 is 1).
const UNIX_EPOCH_ORDINAL: i64 = 719_163;

/// A Python `datetime`: local fields, and the UTC offset in microseconds when aware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub micro: u32,
    pub offset: Option<i64>,
}

/// Python raises TypeError when it orders a naive and an aware datetime.
#[derive(Debug, PartialEq)]
pub struct Incomparable;

impl Stamp {
    /// Python `datetime.fromisoformat(text)`, or None where it raises ValueError.
    pub fn parse(text: &str) -> Option<Stamp> {
        let chars: Vec<char> = text.chars().collect();
        if chars.len() < 7 {
            return None;
        }
        let split = separator(&chars)?;
        let (date, time) = (
            &chars[..split.min(chars.len())],
            chars.get(split + 1..).unwrap_or(&[]),
        );
        let (year, month, day) = parse_date(date)?;
        let (hour, minute, second, micro, offset) = if time.is_empty() {
            (0, 0, 0, 0, None)
        } else {
            parse_time(time)?
        };
        let valid = (1..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day)
            && hour < 24
            && minute < 60
            && second < 60
            && offset.is_none_or(|o| o.abs() < 86_400_000_000);
        valid.then_some(Stamp {
            year,
            month,
            day,
            hour,
            minute,
            second,
            micro,
            offset,
        })
    }

    /// An aware UTC stamp `micros` after the Unix epoch.
    pub fn from_unix_micros(micros: i64) -> Stamp {
        let days = micros.div_euclid(86_400_000_000);
        let rest = micros.rem_euclid(86_400_000_000);
        let (year, month, day) = from_ordinal(days + UNIX_EPOCH_ORDINAL);
        let seconds = rest / 1_000_000;
        Stamp {
            year,
            month,
            day,
            hour: (seconds / 3600) as u32,
            minute: (seconds / 60 % 60) as u32,
            second: (seconds % 60) as u32,
            micro: (rest % 1_000_000) as u32,
            offset: Some(0),
        }
    }

    /// The current time, as Python's `datetime.now(timezone.utc)`.
    pub fn now() -> Stamp {
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_micros()).unwrap_or(i64::MAX));
        Stamp::from_unix_micros(since)
    }

    /// Microseconds of the local fields since 0001-01-01T00:00.
    fn local_micros(&self) -> i128 {
        let days = i128::from(ordinal(self.year, self.month, self.day));
        let seconds = i128::from(self.hour * 3600 + self.minute * 60 + self.second);
        days * MICROS_PER_DAY + seconds * 1_000_000 + i128::from(self.micro)
    }

    /// Microseconds since the Unix epoch, for an aware stamp.
    pub fn unix_micros(&self) -> Option<i128> {
        let offset = self.offset?;
        Some(
            self.local_micros()
                - i128::from(UNIX_EPOCH_ORDINAL) * MICROS_PER_DAY
                - i128::from(offset),
        )
    }

    /// Python `a < b` and friends: naive against aware raises TypeError.
    pub fn compare(&self, other: &Stamp) -> Result<Ordering, Incomparable> {
        match (self.unix_micros(), other.unix_micros()) {
            (Some(a), Some(b)) => Ok(a.cmp(&b)),
            (None, None) => Ok(self.local_micros().cmp(&other.local_micros())),
            _ => Err(Incomparable),
        }
    }

    /// Python `a == b`: naive against aware is unequal, never an error.
    pub fn same_instant(&self, other: &Stamp) -> bool {
        self.compare(other) == Ok(Ordering::Equal)
    }

    /// Python `moment.astimezone(timezone.utc)` for an aware stamp.
    pub fn to_utc(&self) -> Option<Stamp> {
        let micros = self.unix_micros()?;
        Some(Stamp::from_unix_micros(i64::try_from(micros).ok()?))
    }

    /// Python `isoformat()`.
    pub fn isoformat(&self) -> String {
        let mut out = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        );
        if self.micro != 0 {
            out.push_str(&format!(".{:06}", self.micro));
        }
        if let Some(offset) = self.offset {
            let sign = if offset < 0 { '-' } else { '+' };
            let offset = offset.unsigned_abs();
            let (seconds, micro) = (offset / 1_000_000, offset % 1_000_000);
            out.push_str(&format!(
                "{sign}{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60
            ));
            if seconds % 60 != 0 || micro != 0 {
                out.push_str(&format!(":{:02}", seconds % 60));
                if micro != 0 {
                    out.push_str(&format!(".{micro:06}"));
                }
            }
        }
        out
    }

    /// `strftime("%m-%d %H:%MZ")`.
    pub fn short(&self) -> String {
        format!(
            "{:02}-{:02} {:02}:{:02}Z",
            self.month, self.day, self.hour, self.minute
        )
    }

    /// `strftime("%Y-%m-%d %H:%M:%SZ")`.
    pub fn long(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// `team.py` `utc_stamp`: an aware stamp at offset zero, written with a `T`.
    pub fn is_utc_text(text: &str) -> bool {
        text.contains('T') && Stamp::parse(text).is_some_and(|s| s.offset == Some(0))
    }
}

/// The latest of `stamps` as Python's `max()` finds it, or Incomparable when
/// it would order a naive stamp against an aware one.
pub fn latest<'a>(
    stamps: impl IntoIterator<Item = &'a Stamp>,
) -> Result<Option<Stamp>, Incomparable> {
    let mut best: Option<Stamp> = None;
    for stamp in stamps {
        best = match best {
            None => Some(*stamp),
            Some(current) => Some(if stamp.compare(&current)? == Ordering::Greater {
                *stamp
            } else {
                current
            }),
        };
    }
    Ok(best)
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Python `_ymd2ord`: 0001-01-01 is 1.
fn ordinal(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - 1;
    let before_year = y * 365 + y / 4 - y / 100 + y / 400;
    let before_month: i64 = (1..month).map(|m| i64::from(days_in_month(year, m))).sum();
    before_year + before_month + i64::from(day)
}

/// Python `_ord2ymd`.
fn from_ordinal(n: i64) -> (i32, u32, u32) {
    // Days since 0000-03-01 in the proleptic calendar (Howard Hinnant's civil_from_days).
    let z = n - 1 - 719_162 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year as i32, month, day)
}

fn digits(chars: &[char], n: usize) -> Option<u32> {
    if chars.len() != n || !chars.iter().all(char::is_ascii_digit) {
        return None;
    }
    chars.iter().collect::<String>().parse().ok()
}

/// `_find_isoformat_datetime_separator`.
fn separator(s: &[char]) -> Option<usize> {
    let len = s.len();
    if len == 7 {
        return Some(7);
    }
    let digit = |i: usize| s.get(i).is_some_and(char::is_ascii_digit);
    if s[4] == '-' {
        if s[5] == 'W' {
            if len > 8 && s[8] == '-' {
                if len == 9 {
                    return None;
                }
                if len > 10 && digit(10) {
                    return Some(8);
                }
                return Some(10);
            }
            return Some(8);
        }
        return Some(10);
    }
    if s[4] == 'W' {
        let mut idx = 7;
        while idx < len && digit(idx) {
            idx += 1;
        }
        if idx < 9 {
            return Some(idx);
        }
        return Some(if idx % 2 == 0 { 7 } else { 8 });
    }
    Some(8)
}

/// `_parse_isoformat_date`.
fn parse_date(s: &[char]) -> Option<(i32, u32, u32)> {
    if !matches!(s.len(), 7 | 8 | 10) || !s.iter().all(char::is_ascii) {
        return None;
    }
    let year = digits(&s[0..4], 4)? as i32;
    let has_sep = s[4] == '-';
    let mut pos = 4 + usize::from(has_sep);
    let slice = |from: usize, n: usize| &s[from.min(s.len())..(from + n).min(s.len())];
    if slice(pos, 1) == ['W'] {
        pos += 1;
        let week = digits(slice(pos, 2), 2)?;
        pos += 2;
        let mut day = 1;
        if s.len() > pos {
            if (slice(pos, 1) == ['-']) != has_sep {
                return None;
            }
            pos += usize::from(has_sep);
            day = digits(slice(pos, 1), 1)?;
        }
        return iso_week(year, week, day);
    }
    let month = digits(slice(pos, 2), 2)?;
    pos += 2;
    if (slice(pos, 1) == ['-']) != has_sep {
        return None;
    }
    pos += usize::from(has_sep);
    let day = digits(slice(pos, 2), 2)?;
    Some((year, month, day))
}

/// `_isoweek_to_gregorian`.
fn iso_week(year: i32, week: u32, day: u32) -> Option<(i32, u32, u32)> {
    if !(1..=9999).contains(&year) {
        return None;
    }
    if !(1..53).contains(&week) {
        let first_weekday = ordinal(year, 1, 1) % 7;
        if !(week == 53 && (first_weekday == 4 || (first_weekday == 3 && is_leap(year)))) {
            return None;
        }
    }
    if !(1..8).contains(&day) {
        return None;
    }
    let first = ordinal(year, 1, 1);
    let first_weekday = (first + 6) % 7;
    let mut monday = first - first_weekday;
    if first_weekday > 3 {
        monday += 7;
    }
    Some(from_ordinal(monday + i64::from((week - 1) * 7 + (day - 1))))
}

/// `_parse_hh_mm_ss_ff`: hour, minute, second, microsecond.
fn hh_mm_ss_ff(s: &[char]) -> Option<[u32; 4]> {
    let mut comps = [0u32; 4];
    let mut pos = 0;
    let mut has_sep = false;
    for (comp, slot) in comps.iter_mut().take(3).enumerate() {
        *slot = digits(&s[pos.min(s.len())..(pos + 2).min(s.len())], 2)?;
        pos += 2;
        let next = s.get(pos);
        if comp == 0 {
            has_sep = next == Some(&':');
        }
        if next.is_none() || comp >= 2 {
            break;
        }
        if has_sep && next != Some(&':') {
            return None;
        }
        pos += usize::from(has_sep);
    }
    if pos < s.len() {
        if !matches!(s[pos], '.' | ',') {
            return None;
        }
        pos += 1;
        let rest = &s[pos..];
        if rest.is_empty() || !rest.iter().all(char::is_ascii_digit) {
            return None;
        }
        let take = rest.len().min(6);
        let value: u32 = rest[..take].iter().collect::<String>().parse().ok()?;
        comps[3] = value * 10u32.pow((6 - take) as u32);
    }
    Some(comps)
}

/// `_parse_isoformat_time`: the time and its offset in microseconds.
fn parse_time(s: &[char]) -> Option<(u32, u32, u32, u32, Option<i64>)> {
    if s.len() < 2 || !s.iter().all(char::is_ascii) {
        return None;
    }
    let find = |c: char| s.iter().position(|&x| x == c).map(|i| i + 1);
    let tz_pos = find('-')
        .or_else(|| find('+'))
        .or_else(|| find('Z'))
        .unwrap_or(0);
    let time = if tz_pos > 0 { &s[..tz_pos - 1] } else { s };
    let [hour, minute, second, micro] = hh_mm_ss_ff(time)?;
    let offset = if tz_pos == s.len() && s[s.len() - 1] == 'Z' {
        Some(0)
    } else if tz_pos > 0 {
        let zone = &s[tz_pos..];
        if matches!(zone.len(), 0 | 1 | 3) {
            return None;
        }
        let [h, m, sec, us] = hh_mm_ss_ff(zone)?;
        let magnitude =
            ((i64::from(h) * 60 + i64::from(m)) * 60 + i64::from(sec)) * 1_000_000 + i64::from(us);
        Some(if s[tz_pos - 1] == '-' {
            -magnitude
        } else {
            magnitude
        })
    } else {
        None
    };
    Some((hour, minute, second, micro, offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_python_parses() {
        // datetime.fromisoformat(s).isoformat() for each s, Python 3.13.
        let cases = [
            ("2026-11-07T12:00:00+00:00", "2026-11-07T12:00:00+00:00"),
            ("2026-11-07T12:00:00Z", "2026-11-07T12:00:00+00:00"),
            (
                "2026-11-07T12:00:00.1234567+00:00",
                "2026-11-07T12:00:00.123456+00:00",
            ),
            ("20261107T120000Z", "2026-11-07T12:00:00+00:00"),
            ("2026-W45-6T12:00Z", "2026-11-07T12:00:00+00:00"),
            ("2026-11-07T12+00", "2026-11-07T12:00:00+00:00"),
            (
                "2026-11-07T12:00:00,5+00:00",
                "2026-11-07T12:00:00.500000+00:00",
            ),
            ("2026-11-07X12:00:00+00:00", "2026-11-07T12:00:00+00:00"),
            ("2026-11-07T12:00:00-00:00", "2026-11-07T12:00:00+00:00"),
            (
                "2026-11-07T12:00:00+00:00:00.000001",
                "2026-11-07T12:00:00+00:00:00.000001",
            ),
            (
                "2026-11-07T07:00:05.250117-05:00",
                "2026-11-07T07:00:05.250117-05:00",
            ),
            ("2026-11-07", "2026-11-07T00:00:00"),
        ];
        for (text, iso) in cases {
            assert_eq!(
                Stamp::parse(text).map(|s| s.isoformat()).as_deref(),
                Some(iso),
                "{text}"
            );
        }
        for text in [
            "2026-11-07T24:00:00+00:00",
            "yesterday",
            "2026-13-01",
            "2026-02-29",
            "2026-11-07T12:00:00+24:00",
            "",
        ] {
            assert_eq!(Stamp::parse(text), None, "{text}");
        }
    }

    #[test]
    fn utc_text_needs_offset_zero_and_a_t() {
        // team.py utc_stamp for each text.
        assert!(Stamp::is_utc_text("2026-11-07T12:00:00+00:00"));
        assert!(Stamp::is_utc_text("2026-11-07T12:00:00Z"));
        assert!(!Stamp::is_utc_text("2026-11-07T12:00:00"));
        assert!(!Stamp::is_utc_text("2026-11-07"));
        assert!(!Stamp::is_utc_text("2026-11-07T07:00:00-05:00"));
        assert!(!Stamp::is_utc_text("2026-11-07 12:00:00+00:00"));
    }

    #[test]
    fn naive_and_aware_order_as_python_does() {
        let aware = Stamp::parse("2026-11-07T12:00:00+00:00").expect("aware");
        let shifted = Stamp::parse("2026-11-07T07:00:00-05:00").expect("aware");
        let naive = Stamp::parse("2026-11-07T12:00:00").expect("naive");
        assert_eq!(aware.compare(&shifted), Ok(Ordering::Equal));
        assert_eq!(aware.compare(&naive), Err(Incomparable));
        assert!(!aware.same_instant(&naive));
        assert_eq!(latest([&aware, &naive]), Err(Incomparable));
    }

    #[test]
    fn unix_micros_round_trip() {
        // datetime(2026, 11, 7, 12, 0, 0, 5, tzinfo=timezone.utc).timestamp() * 1e6
        let stamp = Stamp::from_unix_micros(1_794_052_800_000_005);
        assert_eq!(stamp.isoformat(), "2026-11-07T12:00:00.000005+00:00");
        assert_eq!(stamp.unix_micros(), Some(1_794_052_800_000_005));
    }
}

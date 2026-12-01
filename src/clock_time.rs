use chrono::{NaiveDateTime, NaiveTime, ParseError};

use crate::{fuzzy_to_datetime_string, DateOptions};

/// Which ways of writing a time of day are read, beyond the ISO-style `hh:mm:ss` with
/// trailing parts missing that the core functions take. The default reads only that
/// (with or without leading zeros); each option adds one more way of writing a time.
///
/// ```
/// use fuzzy_datetime::{fuzzy_to_time_string, TimeOptions};
///
/// assert_eq!(fuzzy_to_time_string("9:5", TimeOptions::default()), Some("09:05:00".to_string()));
/// assert_eq!(fuzzy_to_time_string("11.47", TimeOptions::default()), None);
/// assert_eq!(fuzzy_to_time_string("11.47", TimeOptions::clock()), Some("11:47:00".to_string()));
/// assert_eq!(fuzzy_to_time_string("5:45 PM", TimeOptions::clock()), Some("17:45:00".to_string()));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimeOptions {
  /// Dots between the parts where there are no colons: `11.47`, `11.47.30`
  pub dots: bool,
  /// A twelve-hour time with AM or PM after it: `3pm`, `5:45 PM`, `12.30 a.m.`. AM or
  /// PM after a twenty-four-hour time it agrees with (`14:00pm`) is passed over.
  pub meridiem: bool,
}

impl TimeOptions {
  /// Colon-parted twenty-four-hour times only, the same as the default
  pub fn iso() -> Self {
    Self::default()
  }

  /// Every way of writing a time of day this crate reads
  pub fn clock() -> Self {
    TimeOptions { dots: true, meridiem: true }
  }

  /// Read dots as the separator where a time has no colons
  pub fn dots(mut self, on: bool) -> Self {
    self.dots = on;
    self
  }

  /// Read twelve-hour times ending in AM or PM
  pub fn meridiem(mut self, on: bool) -> Self {
    self.meridiem = on;
    self
  }
}

/// A time of day as read: hours (0-23), minutes, seconds, and the digits of any
/// fraction of a second as they were written
type ClockParts = (u8, u8, u8, String);

/// Takes AM or PM (in any case, with or without dots) off the end of a time, giving
/// what is left and whether it was PM
fn split_meridiem(text: &str) -> (&str, Option<bool>) {
  let lower = text.to_ascii_lowercase();
  for (ending, is_pm) in [("a.m.", false), ("p.m.", true), ("a.m", false), ("p.m", true), ("am", false), ("pm", true)] {
    if lower.ends_with(ending) {
      return (text[..text.len() - ending.len()].trim_end(), Some(is_pm));
    }
  }
  (text, None)
}

fn part_to_u8(part: &str) -> Option<u8> {
  if part.is_empty() || part.len() > 2 || !part.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  part.parse::<u8>().ok()
}

fn read_clock(time: &str, opts: TimeOptions) -> Option<ClockParts> {
  let (body, is_pm) = split_meridiem(time.trim());
  if is_pm.is_some() && !opts.meridiem {
    return None;
  }
  if !body.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.') {
    return None;
  }
  let (parts, fraction): (Vec<&str>, &str) = if body.contains(':') {
    // a colon-parted time may end in a fraction of a second, so its dot is not a separator
    let (clock, fraction) = match body.split_once('.') {
      Some((clock, fraction)) if !fraction.is_empty() => (clock, fraction),
      Some(_) => return None,
      None => (body, ""),
    };
    (clock.split(':').collect(), fraction)
  } else if body.contains('.') {
    if !opts.dots {
      return None;
    }
    let mut parts: Vec<&str> = body.split('.').collect();
    // a fourth part can only be a fraction of a second
    let fraction = if parts.len() == 4 { parts.pop().filter(|f| !f.is_empty())? } else { "" };
    (parts, fraction)
  } else {
    // digits alone: the hour, or hhmm / hhmmss run together
    match body.len() {
      1 | 2 => (vec![body], ""),
      4 => (vec![&body[..2], &body[2..]], ""),
      6 => (vec![&body[..2], &body[2..4], &body[4..]], ""),
      _ => return None,
    }
  };
  if parts.len() > 3 || (!fraction.is_empty() && parts.len() < 3) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  let mut numbers = [0u8; 3];
  for (index, part) in parts.iter().enumerate() {
    numbers[index] = part_to_u8(part)?;
  }
  let [written_hour, minutes, seconds] = numbers;
  let hours = match is_pm {
    // the twelve-hour clock runs from 12 through 1 to 11: 12am is midnight, 12pm noon
    Some(is_pm) if (1..=12).contains(&written_hour) => written_hour % 12 + if is_pm { 12 } else { 0 },
    // AM or PM added out of habit to a twenty-four-hour time (`14:00pm`, `0:30am`),
    // as spreadsheets often have it, changes nothing; one that contradicts the hour
    // (`14:00am`, `0:30pm`) is not a time
    Some(is_pm) => {
      if is_pm != (written_hour >= 12) {
        return None;
      }
      written_hour
    }
    None => written_hour,
  };
  if hours > 23 || minutes > 59 || seconds > 59 {
    return None;
  }
  Some((hours, minutes, seconds, fraction.to_string()))
}

/// Reads a time of day on its own and writes it as `hh:mm:ss`, followed by a fraction
/// of a second if one was written (`17:45:30.5`). Missing minutes and seconds are zero
/// and leading zeros are not needed (`9:5` is `09:05:00`). `opts` says which other ways
/// of writing a time are read -- see `TimeOptions`. A string that is not a time of day
/// in one of those forms, or is out of range (`25:00`, `17:60`), gives `None`.
pub fn fuzzy_to_time_string(time: &str, opts: TimeOptions) -> Option<String> {
  let (hours, minutes, seconds, fraction) = read_clock(time, opts)?;
  let dot = if fraction.is_empty() { "" } else { "." };
  Some(format!("{:02}:{:02}:{:02}{}{}", hours, minutes, seconds, dot, fraction))
}

/// Reads a time of day on its own as a `NaiveTime` -- see `fuzzy_to_time_string`
pub fn fuzzy_to_time(time: &str, opts: TimeOptions) -> Option<NaiveTime> {
  let formatted = fuzzy_to_time_string(time, opts)?;
  NaiveTime::parse_from_str(&formatted, "%H:%M:%S%.f").ok()
}

/// `fuzzy_to_datetime_string` for a date followed by a time of day written in any of
/// the ways `time_opts` allows: `19/07/2026 5:45 PM`, `2026-07-19 11.47`. The date is
/// everything up to the first space or `T`, and is read just as the core function reads
/// it (guessing its order when `date_opts` is `None`); a date with no time is midnight.
/// The result is the same full ISO 8601 string, e.g. `2026-07-19T17:45:00.000Z`.
pub fn fuzzy_to_datetime_string_with_time_opts(dt: &str, date_opts: Option<DateOptions>, time_opts: TimeOptions) -> Option<String> {
  let trimmed = dt.trim();
  let Some((date, time)) = trimmed.split_once(|c: char| c.is_whitespace() || c == 'T') else {
    return fuzzy_to_datetime_string(trimmed, date_opts, Some(':'));
  };
  // a trailing Z says UTC, as in the output; it is not part of the time of day
  let time = time.trim();
  let time = time.strip_suffix(['Z', 'z']).unwrap_or(time).trim_end();
  if time.is_empty() {
    return fuzzy_to_datetime_string(date, date_opts, Some(':'));
  }
  let (hours, minutes, seconds, fraction) = read_clock(time, time_opts)?;
  // the core reader takes milliseconds: three digits after the seconds
  let millis: String = fraction.chars().chain("000".chars()).take(3).collect();
  let joined = format!("{} {:02}:{:02}:{:02}.{}", date, hours, minutes, seconds, millis);
  fuzzy_to_datetime_string(&joined, date_opts, Some(':'))
}

/// `fuzzy_to_datetime` for a date followed by a time of day written in any of the ways
/// `time_opts` allows -- see `fuzzy_to_datetime_string_with_time_opts`
pub fn fuzzy_to_datetime_with_time_opts(dt: &str, date_opts: Option<DateOptions>, time_opts: TimeOptions) -> Result<NaiveDateTime, ParseError> {
  let formatted = fuzzy_to_datetime_string_with_time_opts(dt, date_opts, time_opts).unwrap_or_default();
  NaiveDateTime::parse_from_str(&formatted, "%Y-%m-%dT%H:%M:%S%.3fZ")
}

#[cfg(test)]
mod tests {
  use super::*;

  fn clock(time: &str) -> Option<String> {
    fuzzy_to_time_string(time, TimeOptions::clock())
  }

  fn iso(time: &str) -> Option<String> {
    fuzzy_to_time_string(time, TimeOptions::iso())
  }

  #[test]
  fn test_iso_style_times_fill_in_missing_parts_and_leading_zeros() {
    for (time, expected) in [
      ("17:45:30", "17:45:30"),
      ("17:45", "17:45:00"),
      ("17", "17:00:00"),
      ("9:5", "09:05:00"),
      ("9:05:7", "09:05:07"),
      ("0:00", "00:00:00"),
      (" 23:59:59 ", "23:59:59"),
      ("17:45:30.5", "17:45:30.5"),
      ("17:45:30.678", "17:45:30.678"),
      ("0930", "09:30:00"),
      ("093015", "09:30:15"),
    ] {
      assert_eq!(iso(time).as_deref(), Some(expected), "{time:?}");
      assert_eq!(clock(time).as_deref(), Some(expected), "{time:?} with every option on");
    }
  }

  #[test]
  fn test_dots_and_meridiem_are_not_read_unless_asked_for() {
    for time in ["11.47", "11.47.30", "3pm", "5:45 PM", "12.30 a.m."] {
      assert_eq!(iso(time), None, "{time:?}");
    }
    let dots_only = TimeOptions::iso().dots(true);
    assert_eq!(fuzzy_to_time_string("11.47", dots_only).as_deref(), Some("11:47:00"));
    assert_eq!(fuzzy_to_time_string("5:45 PM", dots_only), None);
    let meridiem_only = TimeOptions::iso().meridiem(true);
    assert_eq!(fuzzy_to_time_string("5:45 PM", meridiem_only).as_deref(), Some("17:45:00"));
    assert_eq!(fuzzy_to_time_string("5.45 PM", meridiem_only), None);
  }

  #[test]
  fn test_dot_notation() {
    for (time, expected) in [
      ("11.47", "11:47:00"),
      ("9.5", "09:05:00"),
      ("11.47.30", "11:47:30"),
      ("7.5.9", "07:05:09"),
      ("11.47.30.25", "11:47:30.25"),
    ] {
      assert_eq!(clock(time).as_deref(), Some(expected), "{time:?}");
    }
    // the dot parts hours from minutes; it is never a decimal point, so minutes past
    // 59 are not a time of day
    assert_eq!(clock("11.77"), None);
  }

  #[test]
  fn test_twelve_hour_times() {
    for (time, expected) in [
      ("2am", "02:00:00"),
      ("3pm", "15:00:00"),
      ("3 PM", "15:00:00"),
      ("5:45 PM", "17:45:00"),
      ("5:45pm", "17:45:00"),
      ("05:45 Pm", "17:45:00"),
      ("12:00am", "00:00:00"),
      ("12am", "00:00:00"),
      ("12pm", "12:00:00"),
      ("12.30 p.m.", "12:30:00"),
      ("12.30 a.m.", "00:30:00"),
      ("9.15 a.m", "09:15:00"),
      ("11:23:19 pm", "23:23:19"),
      ("11:23:19.5 PM", "23:23:19.5"),
      // AM or PM that only repeats what a twenty-four-hour time already says
      ("14:00pm", "14:00:00"),
      ("23.15 PM", "23:15:00"),
      ("0:30 am", "00:30:00"),
    ] {
      assert_eq!(clock(time).as_deref(), Some(expected), "{time:?}");
    }
  }

  #[test]
  fn test_what_is_not_a_time_of_day() {
    for time in [
      "", " ", "am", "pm", "noon", "24:00", "25:00", "17:60", "17:45:60", "13am", "0pm", "0:30 pm", "24pm",
      "17:", ":45", "17::45", "17:45:", "1:2:3:4", "123", "12345", "1234567", "17:45.5", "17:45:30.",
      "17:45:30.x", "11.47.30.25.1", "11..47", "-5:00", "5:45 PMs", "5h45", "2026-07-19", "19/07/2026",
    ] {
      assert_eq!(clock(time), None, "{time:?}");
    }
  }

  #[test]
  fn test_fuzzy_to_time_gives_a_naive_time() {
    assert_eq!(fuzzy_to_time("5:45 PM", TimeOptions::clock()), NaiveTime::from_hms_opt(17, 45, 0));
    assert_eq!(fuzzy_to_time("17:45:30.5", TimeOptions::iso()), NaiveTime::from_hms_milli_opt(17, 45, 30, 500));
    assert_eq!(fuzzy_to_time("5:45 PM", TimeOptions::iso()), None);
  }

  #[test]
  fn test_datetimes_with_clock_times() {
    let read = |dt: &str| fuzzy_to_datetime_string_with_time_opts(dt, None, TimeOptions::clock());
    for (dt, expected) in [
      ("2026-07-19 5:45 PM", "2026-07-19T17:45:00.000Z"),
      ("2026-07-19 11.47", "2026-07-19T11:47:00.000Z"),
      ("19/07/2026 12.30 a.m.", "2026-07-19T00:30:00.000Z"),
      ("19.07.2026 11.47.30", "2026-07-19T11:47:30.000Z"),
      ("19.07.2026 3pm", "2026-07-19T15:00:00.000Z"),
      ("2026-7-19T9:5", "2026-07-19T09:05:00.000Z"),
      ("2026-07-19 17:45:30.5", "2026-07-19T17:45:30.500Z"),
      ("2026-07-19 11:23:19.25 pm", "2026-07-19T23:23:19.250Z"),
      // what the core function reads comes out the same
      ("2023-08-29T19:34:39.678Z", "2023-08-29T19:34:39.678Z"),
      ("2023-8-29 19:34:39", "2023-08-29T19:34:39.000Z"),
      ("2023-11-15T17", "2023-11-15T17:00:00.000Z"),
      ("2023-11-15", "2023-11-15T00:00:00.000Z"),
      ("2023-11", "2023-11-01T00:00:00.000Z"),
    ] {
      assert_eq!(read(dt).as_deref(), Some(expected), "{dt:?}");
    }
    for dt in ["2026-07-19 25:00", "2026-07-19 13am", "2026-07-19 soon", "5:45 PM", "2001-apple", ""] {
      assert_eq!(read(dt), None, "{dt:?}");
    }
  }

  #[test]
  fn test_datetimes_follow_the_date_and_time_options_given() {
    let dmy = || Some(DateOptions::dmy('/'));
    assert_eq!(
      fuzzy_to_datetime_string_with_time_opts("03/04/1999 5:45 PM", dmy(), TimeOptions::clock()).as_deref(),
      Some("1999-04-03T17:45:00.000Z")
    );
    assert_eq!(
      fuzzy_to_datetime_string_with_time_opts("03/04/1999 5:45 PM", Some(DateOptions::mdy('/')), TimeOptions::clock()).as_deref(),
      Some("1999-03-04T17:45:00.000Z")
    );
    // without the options, only the ISO-style time is read
    assert_eq!(fuzzy_to_datetime_string_with_time_opts("03/04/1999 5:45 PM", dmy(), TimeOptions::iso()), None);
    assert_eq!(fuzzy_to_datetime_string_with_time_opts("03/04/1999 11.47", dmy(), TimeOptions::iso()), None);
    let read = fuzzy_to_datetime_with_time_opts("03/04/1999 5:45 PM", dmy(), TimeOptions::clock());
    assert_eq!(read.ok(), NaiveDate::from_ymd_opt(1999, 4, 3).and_then(|d| d.and_hms_opt(17, 45, 0)));
    assert!(fuzzy_to_datetime_with_time_opts("03/04/1999 25:00", dmy(), TimeOptions::clock()).is_err());
  }

  use chrono::NaiveDate;
}

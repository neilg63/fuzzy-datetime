[![mirror](https://img.shields.io/badge/mirror-github-blue)](https://github.com/neilg63/fuzzy-datetime)
[![crates.io](https://img.shields.io/crates/v/fuzzy-datetime.svg)](https://crates.io/crates/fuzzy-datetime)
[![docs.rs](https://docs.rs/fuzzy-datetime/badge.svg)](https://docs.rs/fuzzy-datetime)


# Fuzzy DateTime

This library crate provides functions to detect, normalize, and complete date and datetime strings for bulk conversion to ISO 8601 compatible formats. It can fill in missing time, day, and month components if the year and other longer units are detected.

In all cases, dates must come first and may be separated from the optional time component by a space or the letter 'T'.

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
fuzzy-datetime = "0.1.5"
```

## Core Functions

### `fuzzy_to_datetime(dt: &str, date_opts: Option<DateOptions>, time_separator: Option<char>) -> Result<NaiveDateTime, ParseError>`

This is the most versatile function. If the last two arguments are None, the function will attempt to guess the format, which might lead to ambiguity between `m/d/Y` and `d/m/Y`. For processing large arrays of date-like strings, it's recommended to use format detection functions first.

```rust
let date_opts = DateOptions::dmy('/');

if let Ok(sample_chrono_datetime) = fuzzy_to_datetime("09/11/2019 17:30:45", Some(date_opts), Some(':')) {
    let unix_time = sample_chrono_datetime.timestamp();
    println!("Unix timestamp: {}", unix_time);
}
```


#### `fuzzy_to_datetime_string(dt: &str, date_opts: Option<DateOptions>, time_separator: Option<char>) -> Option<String>`

If you only need a normalized ISO 8601 compatible string for direct output or database storage, this function bypasses the chrono crate:

```rust
let date_opts = DateOptions::dmy('/');

if let Some(sample_chrono_datetime_string) = fuzzy_to_datetime_string("09/11/2019 17:30:45", Some(date_opts), Some(':')) {
    println!("ISO 8601 string: {}", sample_chrono_datetime_string); // should be "2019-11-09T17:30:45.000Z"
}

```

#### `iso_fuzzy_string_to_datetime(dt: &str) -> Result<NaiveDateTime, ParsedError>`

This assumes a *Y-m-d* date order and is fully compatible with the original function used with the [julian day- converter](https://crates.io/crates/julian_day_converter) crate.

```rust
if let Ok(sample_chrono_datetime) = iso_fuzzy_string_to_datetime("2019-11-09 17") {
    println!("{}", sample_chrono_datetime); // should be 2019-11-09 17:00:00
}
```

#### `detect_date_format_from_generic_list(date_list: &[&str]) -> DateOptions` and `detect_date_format_from_generic_list<T, F>(date_list: &[T], extract_date: F) -> DateOption`

These functions identify the correct format by analyzing as many sample dates as necessary. They help determine the date format so you can apply the correct date order and separator options before converting large datasets.

In the following example, the function iterates lazily over a vector of objects, stopping at the second date which can only be interpreted as m/d/Y. The returned DateOptions can then be used with fuzzy_to_datetime() to convert all date strings in the list, skipping entries that do not match the detected format.

```rust
struct SpecialDay {
    name: String,
    date: String,
}

let rows: Vec<SpecialDay> = vec![
    SpecialDay {
        name: "Independence Day".to_string(),
        date: "07/04/1776".to_string(),
    },
    SpecialDay {
        name: "Christmas Day".to_string(),
        date: "12/25/2021".to_string(),
    },
    SpecialDay {
        name: "New Year's Day".to_string(),
        date: "01/01/2022".to_string(),
    },
];

let date_opts_special = detect_date_format_from_generic_list(&rows, |x| Some(x.date.clone()));
assert_eq!(date_opts_special.order(), DateOrder::MDY);
```

### Simple ISO date-time to naive dateTime conversion
```rust

let datetime_str = "1876-9-25 15:45"; // incomplete without zero-padding

if let Some(dt) = NaiveDateTime::from_fuzzy_iso_string(datetime_str) {
    println!("ISO datetime: {}", dt.to_string());
    // should print "1876-09-25 15:45:00"
}
```

### Dates before 1000 CE and BCE years

Years with fewer than four digits are accepted and zero-padded to four digits, as ISO 8601 requires. Negative years (BCE) are written with a leading minus sign and use astronomical year numbering, where year `0` is 1 BCE, `-1` is 2 BCE, and so on. This matches chrono, so you can round-trip these dates through `NaiveDate` and `NaiveDateTime`.

```rust
assert_eq!(iso_fuzzy_to_date_string("900-7-25"), Some("0900-07-25".to_string()));
assert_eq!(iso_fuzzy_to_date_string("-500-3-15"), Some("-0500-03-15".to_string()));

// a negative year may also come last with other date orders, if the order is given explicitly
let date_opts = DateOptions::dmy('/');
assert_eq!(fuzzy_to_date_string("15/03/-500", Some(date_opts)), Some("-0500-03-15".to_string()));

if let Some(dt) = NaiveDateTime::from_fuzzy_iso_string("900-7-25 15:45") {
    println!("{}", dt); // prints "0900-07-25 15:45:00"
}
```

A year must be written with at least three digits (e.g. `900`, `0900` or `-500`) unless it is a two-digit year in a full three-part date such as `21-06-23`. Two-digit years like that are expanded to a nearby century (2021 here), using a sliding pivot 20 years ahead of the current year. Short values such as `12.30` or bare times such as `10:10:10` are therefore never misread as dates.

## Changes in 0.1.5

- Dates before 1000 CE are now supported and zero-padded to four digits (previously rejected).
- Negative (BCE) years are supported using ISO 8601 astronomical year numbering.
- An empty date string is now rejected instead of falling back to `0000-01-01`.

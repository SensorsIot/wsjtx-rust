//! The calendar of the shack log's dates and times, all in UTC.

/// Milliseconds of a day.
pub(crate) const MS_PER_DAY: i64 = 86_400_000;
/// The Julian day number of the day of the Unix epoch; QDate in the WSJT-X UDP protocol is a
/// Julian day number.
const JULIAN_DAY_OF_UNIX_EPOCH: i64 = 2_440_588;
/// The first year a date of a log import may have: that of the data type Date of ADIF 3.1.8.
const FIRST_IMPORT_YEAR: i64 = 1930;

/// The year, month and day of the day `days` counted from the Unix epoch.
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    // Both lie within their ranges by the arithmetic above.
    (year, month as u32, day as u32)
}

/// The day counted from the Unix epoch of a date of the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let month = i64::from(month);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// The number of the ASCII digits `text`, which holds only such digits.
fn digits(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The day counted from the Unix epoch of a date YYYYMMDD of the calendar.
pub(crate) fn parse_date(text: &str) -> Option<i64> {
    if text.len() != 8 {
        return None;
    }
    let year = digits(text.get(0..4)?)?;
    let month = u32::try_from(digits(text.get(4..6)?)?).ok()?;
    let day = u32::try_from(digits(text.get(6..8)?)?).ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Whether `text` is a date YYYYMMDD of the calendar from FIRST_IMPORT_YEAR on.
pub(crate) fn is_import_date(text: &str) -> bool {
    parse_date(text).is_some_and(|days| civil_from_days(days).0 >= FIRST_IMPORT_YEAR)
}

/// The milliseconds since midnight of a time HHMM or HHMMSS; one without seconds starts at
/// second 0.
pub(crate) fn parse_time(text: &str) -> Option<i64> {
    if text.len() != 4 && text.len() != 6 {
        return None;
    }
    let hours = digits(text.get(0..2)?)?;
    let minutes = digits(text.get(2..4)?)?;
    let seconds = match text.get(4..6) {
        Some(s) if !s.is_empty() => digits(s)?,
        _ => 0,
    };
    if hours > 23 || minutes > 59 || seconds > 59 {
        return None;
    }
    Some(((hours * 60 + minutes) * 60 + seconds) * 1000)
}

/// The moment in ms since the Unix epoch of a date YYYYMMDD and a time HHMM or HHMMSS.
pub(crate) fn moment_ms(date: &str, time: &str) -> Option<i64> {
    Some(parse_date(date)? * MS_PER_DAY + parse_time(time)?)
}

/// The moment of a time YYYY-MM-DDTHH:MM:SSZ, as SettingsPort::contestSelectedAt writes it.
pub(crate) fn parse_selected_at(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let form = bytes.len() == 20
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'Z';
    if !form {
        return None;
    }
    let date = format!("{}{}{}", text.get(0..4)?, text.get(5..7)?, text.get(8..10)?);
    let time = format!(
        "{}{}{}",
        text.get(11..13)?,
        text.get(14..16)?,
        text.get(17..19)?
    );
    moment_ms(&date, &time)
}

/// The date YYYYMMDD of a Unix time in ms.
pub(crate) fn date_of_ms(ms: i64) -> String {
    let (year, month, day) = civil_from_days(ms.div_euclid(MS_PER_DAY));
    format!("{year:04}{month:02}{day:02}")
}

/// The time HHMMSS of a Unix time in ms, the milliseconds cut off.
pub(crate) fn time_of_ms(ms: i64) -> String {
    let seconds = ms.rem_euclid(MS_PER_DAY) / 1000;
    format!(
        "{:02}{:02}{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// The Julian day number of the day `days` counted from the Unix epoch.
pub(crate) fn julian_day(days: i64) -> i64 {
    days + JULIAN_DAY_OF_UNIX_EPOCH
}

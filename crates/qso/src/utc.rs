//! Times of the shack time written in UTC, the milliseconds cut off.

const DAY_MS: i64 = 86_400_000;

/// YYYYMMDD.
pub fn date(time_ms: i64) -> String {
    let (year, month, day) = civil_date(time_ms);
    format!("{year:04}{month:02}{day:02}")
}

/// HHMMSS.
pub fn time(time_ms: i64) -> String {
    let (hour, minute, second) = time_of_day(time_ms);
    format!("{hour:02}{minute:02}{second:02}")
}

/// The date of one time and the time of day of another, written YYYY-MM-DDThh:mm:ssZ.
pub fn date_and_time(date_ms: i64, time_ms: i64) -> String {
    let (year, month, day) = civil_date(date_ms);
    let (hour, minute, second) = time_of_day(time_ms);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn time_of_day(time_ms: i64) -> (i64, i64, i64) {
    let seconds = time_ms.rem_euclid(DAY_MS) / 1000;
    (seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// The date of the Gregorian calendar. The days are counted from 1 March of the year 0, so that a
/// leap day ends its year, and in eras of 400 years, which all have the same length.
fn civil_date(time_ms: i64) -> (i64, i64, i64) {
    let days = time_ms.div_euclid(DAY_MS) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leap_day_and_the_turns_around_it_are_written_right() {
        assert_eq!(date(0), "19700101");
        assert_eq!(date(1_709_164_799_999), "20240228");
        assert_eq!(date(1_709_164_800_000), "20240229");
        assert_eq!(date(1_709_251_200_000), "20240301");
        assert_eq!(time(1_709_164_799_999), "235959");
        assert_eq!(
            date_and_time(1_709_251_200_000, 1_709_251_185_000),
            "2024-03-01T23:59:45Z"
        );
    }
}

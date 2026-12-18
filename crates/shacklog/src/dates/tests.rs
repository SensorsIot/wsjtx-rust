use super::*;

#[test]
fn a_date_and_its_day_count_agree_both_ways() {
    for days in [-25_567, -1, 0, 1, 11_016, 19_782, 20_000, 2_932_896] {
        let (year, month, day) = civil_from_days(days);
        assert_eq!(days_from_civil(year, month, day), days);
    }
    assert_eq!(parse_date("19700101"), Some(0));
    assert_eq!(date_of_ms(0), "19700101");
}

#[test]
fn a_date_outside_the_calendar_is_none() {
    assert_eq!(
        parse_date("20240229").map(date_of_day),
        Some("20240229".into())
    );
    assert_eq!(parse_date("20230229"), None);
    assert_eq!(parse_date("20241301"), None);
    assert_eq!(parse_date("20240100"), None);
    assert_eq!(parse_date("2024011"), None);
    assert_eq!(parse_date("2024-1-1"), None);
}

fn date_of_day(days: i64) -> String {
    date_of_ms(days * MS_PER_DAY)
}

#[test]
fn an_import_date_begins_in_1930() {
    assert!(is_import_date("19300101"));
    assert!(!is_import_date("19291231"));
}

#[test]
fn a_time_has_four_or_six_digits_within_the_day() {
    assert_eq!(parse_time("0000"), Some(0));
    assert_eq!(parse_time("2359"), Some(86_340_000));
    assert_eq!(parse_time("235959"), Some(86_399_000));
    assert_eq!(parse_time("2400"), None);
    assert_eq!(parse_time("1260"), None);
    assert_eq!(parse_time("123"), None);
    assert_eq!(parse_time("12345"), None);
}

#[test]
fn a_selection_moment_reads_as_the_record_moment_of_the_same_time() {
    assert_eq!(
        parse_selected_at("2024-11-23T00:00:00Z"),
        moment_ms("20241123", "0000")
    );
    assert_eq!(parse_selected_at("2024-11-23 00:00:00Z"), None);
}

#[test]
fn a_moment_gives_its_date_its_time_and_its_julian_day() {
    let ms = moment_ms("20240315", "123456").unwrap() + 789;
    assert_eq!(date_of_ms(ms), "20240315");
    assert_eq!(time_of_ms(ms), "123456");
    // QDate's Julian day of the first day of the year 2000.
    assert_eq!(julian_day(parse_date("20000101").unwrap()), 2_451_545);
}

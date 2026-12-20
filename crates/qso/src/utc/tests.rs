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

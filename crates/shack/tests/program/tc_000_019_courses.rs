//! TC-000-019 'Periods only received, ranked and reported to PSK Reporter': its course, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! course, `common::course` checks at each step. PSK Reporter's collector is a socket of the test.

use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_settings::OperatingMode;

use crate::common::course::{Course, Other};
use crate::common::ipfix::Collector;
use crate::common::program::{period_ms, RadioSetup, Start, DIAL_20M_FT4};
use crate::common::TestFolder;

// Proves: TC-000-019
#[test]
fn what_is_heard_is_reported_while_the_operator_allows_it_and_what_waits_goes_at_the_switch_off() {
    const FIRST: Other = Other::new("W9XYZ", "EN37", 700.0);
    const SECOND: Other = Other::new("N5KO", "EM12", 1200.0);
    const WAITS: Other = Other::new("K6ABC", "CM87", 1700.0);
    const AFTER: Other = Other::new("W3ABC", "FM19", 2300.0);

    let folder = TestFolder::new();
    let collector = Collector::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.collector = Some(collector.address());
    let course = Course::start(&start, OperatingMode::Ft4);
    let sending = SEND_SECONDS * 1000 + period_ms(OperatingMode::Ft4);

    course.sets_reports(true);
    course.hears_ranked(&FIRST);
    course.hears_ranked(&SECOND);
    course.run_until("the report", sending, |_| collector.reported().len() == 2);
    for (heard, other) in collector.reported().iter().zip([FIRST, SECOND]) {
        assert_eq!(heard.callsign, other.callsign);
        assert_eq!(heard.grid, other.grid);
        assert_eq!(heard.mode, "FT4");
        let off = heard.frequency_hz as f64 - (DIAL_20M_FT4 + other.hz);
        assert!(off.abs() <= 3.0, "{heard:?} is {off} Hz off");
    }

    course.hears_ranked(&WAITS);
    assert_eq!(collector.reported().len(), 2, "the next report waits");
    course.sets_reports(false);
    let at_once = period_ms(OperatingMode::Ft4);
    course.run_until("what waited", at_once, |_| collector.reported().len() == 3);
    course.hears_ranked(&AFTER);
    course.run(sending);
    let all = [FIRST, SECOND, WAITS].map(|other| other.callsign);
    assert_eq!(collector.callsigns(), all, "each once, and none after it");
    course.ends();
}

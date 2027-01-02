//! TC-000-019 'Periods only received, ranked and reported to PSK Reporter': its course, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. What holds in every
//! course, `common::course` checks at each step. PSK Reporter's collector is a socket of the test.

use wsjt_rust_bandpicture::reception_report_limits::{REPEAT_SECONDS, SEND_SECONDS};
use wsjt_rust_settings::OperatingMode;

use crate::common::course::{Course, Other};
use crate::common::ipfix::Collector;
use crate::common::program::{period_ms, RadioSetup, Start, DIAL_20M_FT4};
use crate::common::TestFolder;

/// PSK Reporter gets each OtherStation the shack hears while the operator allows it, and an
/// OtherStation heard again and again only once within REPEAT_SECONDS: more would flood PSK
/// Reporter, and never again would let the OtherStation vanish from its map.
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
    let now = || course.program.clock.now();
    course.hears_ranked(&FIRST);
    let first_heard = now();
    course.hears_ranked(&SECOND);
    let second_heard = now();
    course.run_until("the report", sending, |_| collector.reported().len() == 2);
    for (heard, other) in collector.reported().iter().zip([FIRST, SECOND]) {
        assert_eq!(heard.callsign, other.callsign);
        assert_eq!(heard.grid, other.grid);
        assert_eq!(heard.mode, "FT4");
        let off = heard.frequency_hz as f64 - (DIAL_20M_FT4 + other.hz);
        assert!(off.abs() <= 3.0, "{heard:?} is {off} Hz off");
    }

    // Both again within REPEAT_SECONDS: SECOND early, which must not start them anew, and FIRST as
    // late as fits, four periods before their end.
    let repeat = REPEAT_SECONDS * 1000;
    let waits_for_the_last = repeat - 4 * period_ms(OperatingMode::Ft4);
    course.hears_ranked(&SECOND);
    course.run(first_heard + waits_for_the_last - now());
    course.hears_ranked(&FIRST);
    assert!(now() - first_heard <= repeat, "inconclusive: too late");
    // SECOND once more, in the first period after them.
    course.run(second_heard + repeat - now());
    let again = "an OtherStation heard again within REPEAT_SECONDS is not reported again";
    assert_eq!(collector.reported().len(), 2, "{again}");
    course.hears_ranked(&SECOND);
    course.run_until("the report of SECOND again", sending, |_| {
        collector.reported().len() > 2
    });
    let reported = [FIRST, SECOND, SECOND].map(|other| other.callsign);
    assert_eq!(
        collector.callsigns(),
        reported,
        "{again}, and after them it is"
    );

    course.hears_ranked(&WAITS);
    assert_eq!(collector.reported().len(), 3, "the next report waits");
    course.sets_reports(false);
    let at_once = period_ms(OperatingMode::Ft4);
    course.run_until("what waited", at_once, |_| collector.reported().len() == 4);
    course.hears_ranked(&AFTER);
    course.run(sending);
    let all = [FIRST, SECOND, SECOND, WAITS].map(|other| other.callsign);
    assert_eq!(collector.callsigns(), all, "what waited, and none after it");
    course.ends();
}

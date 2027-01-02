//! TC-000-025: the attenuator of the radio switched from the page, by hand and during a QSO of Auto
//! ('CL-008-23'): its course, on the assembled program with TestFakes at the OutsideThings and the
//! test's clock. What holds in every course, `common::course` checks at each step.

use wsjt_rust_radiocontroller::HamlibExchange;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;

use crate::common::course::Course;
use crate::common::program::{is_release, taken, Happened, RadioSetup, Start, OTHER};
use crate::common::TestFolder;

/// The longest a change of the attenuator takes to show.
const FOLLOWS_MS: i64 = 5000;

/// The operator presses the button of the attenuator, and the act is taken.
#[track_caller]
fn presses(course: &Course, on: bool) {
    let answer = course.program.set_attenuator(A, on);
    assert!(taken(&answer), "the attenuator on {on}: {answer:?}");
}

/// The radio has its attenuator at so many dB, and the page shows it.
#[track_caller]
fn is_switched_to(course: &Course, db: i64) {
    let what = format!("{db} dB at the radio and on the page");
    course.run_until(&what, FOLLOWS_MS, |p| {
        p.cat.get(|c| c.attenuator_db) == db && p.attenuator_shown(A) == Some(db)
    });
}

fn is_about_the_attenuator(happened: &Happened) -> bool {
    matches!(
        happened,
        Happened::Exchange(HamlibExchange::ReadAttenuator | HamlibExchange::SetAttenuator(_))
    )
}

// The operator takes strong signals down with one press, also while Auto works an OtherStation. The
// press must neither disturb the transmission on the air nor cost Auto its QSO.
// Proves: TC-000-025
#[test]
fn the_attenuator_is_switched_by_hand_and_in_a_qso_of_auto_which_goes_on() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    is_switched_to(&course, 0);
    presses(&course, true);
    is_switched_to(&course, 20);
    presses(&course, false);
    is_switched_to(&course, 0);

    course.sets_auto(true);
    let cq = "CQ W9XYZ EN37";
    course.hears(cq);
    course.begins("W9XYZ K1ABC FN42");
    course.run(1000);
    let pressed = course.program.record.len();
    presses(&course, true);
    course.run(1000);
    // The button still shows off, so that he presses it again: the same is asked twice.
    assert_eq!(course.program.attenuator_shown(A), Some(0), "not yet on");
    presses(&course, true);
    course.transmission_ends();
    is_switched_to(&course, 20);
    let record = &course.program.record;
    let released = record.first_from(pressed, is_release).expect("a release");
    let confirmed = record
        .first_from(released, |h| {
            *h == Happened::Exchange(HamlibExchange::ReadTransmitting)
        })
        .expect("the reading that confirms the release");
    let first = record
        .first_from(pressed, is_about_the_attenuator)
        .expect("the attenuator switched");
    assert!(
        first > confirmed,
        "nothing about the attenuator before the confirmed release: {:?}",
        &record.all()[pressed..=first]
    );

    // He switches it off again while the OtherStation is heard.
    presses(&course, false);
    is_switched_to(&course, 0);
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for(cq);
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
    course.sends("W9XYZ K1ABC 73");
    assert!(course.program.auto_on(A), "Auto stays on");
    assert_eq!(course.program.halt_cause(A), None);
    course.sets_auto(false);
    course.ends();
}

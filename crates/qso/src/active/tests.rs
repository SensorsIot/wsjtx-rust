use super::*;

#[test]
fn a_counted_message_goes_to_the_state_that_answers_it() {
    use Step::*;
    let states = [Replying, SignalReport, RogerSignalReport, Rogers, Signoff];
    for state in states {
        assert_eq!(state.after(Class::Other), Next::Stay);
        assert_eq!(state.after(Class::Grid), Next::Go(SignalReport));
        assert_eq!(state.after(Class::Report), Next::Go(RogerSignalReport));
        assert_eq!(state.after(Class::RogerReport), Next::Go(Rogers));
        assert_eq!(state.after(Class::Rogers), Next::Go(Signoff));
    }
    assert_eq!(
        states.map(|state| state.after(Class::Signoff)),
        [
            Next::Stay,
            Next::Stay,
            Next::Go(Signoff),
            Next::Complete,
            Next::Stay
        ]
    );
}

#[test]
fn a_start_gives_the_message_that_answers_the_received_one() {
    let report = Said::Report {
        roger: false,
        report_db: 3,
    };
    let start = Step::of_start;
    assert_eq!(start(Activity::None, None), Step::Replying);
    assert_eq!(start(Activity::WwDigi, None), Step::SignalReport);
    assert_eq!(
        start(Activity::None, Some(&Said::Nothing)),
        Step::SignalReport
    );
    assert_eq!(
        start(Activity::None, Some(&Said::SeventyThree)),
        Step::Signoff
    );
    assert_eq!(
        start(Activity::Hound, Some(&report)),
        Step::RogerSignalReport
    );
    assert_eq!(
        start(Activity::Hound, Some(&Said::Rogers { rr73: true })),
        Step::Replying
    );
}

#[test]
fn a_locator_is_valid_in_its_ranges_only() {
    let valid = |grid: &str| {
        valid_grid(&Said::Grid {
            roger: false,
            grid: grid.to_string(),
        })
        .is_some()
    };
    assert!(valid("JN47") && valid("RR99XX"));
    assert!(!valid("SS00") && !valid("JN4") && !valid("JN47YY"));
}

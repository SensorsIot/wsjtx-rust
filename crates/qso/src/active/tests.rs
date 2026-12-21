use super::*;

#[test]
fn a_counted_message_goes_to_the_state_that_answers_it() {
    use Step::*;
    let states = [Replying, SignalReport, RogerSignalReport, Rogers, Signoff];
    for state in states {
        assert_eq!(state.after(Class::Other, true), Next::Stay);
        assert_eq!(state.after(Class::Grid, true), Next::Go(SignalReport));
        assert_eq!(
            state.after(Class::Report, true),
            Next::Go(RogerSignalReport)
        );
        assert_eq!(state.after(Class::RogerReport, true), Next::Go(Rogers));
        assert_eq!(state.after(Class::Rogers, true), Next::Go(Signoff));
    }
    assert_eq!(
        states.map(|state| state.after(Class::Signoff, true)),
        [
            Next::Stay,
            Next::Stay,
            Next::Go(Signoff),
            Next::Complete,
            Next::Stay
        ]
    );
    // His 73 before the Tx4 went on the air takes the QSO to its own 73.
    assert_eq!(Rogers.after(Class::Signoff, false), Next::Go(Signoff));
}

#[test]
fn the_furthest_step_of_a_period_counts() {
    use Step::*;
    let own = Own {
        callsign: "HB9BLA".into(),
        grid_locator: "JN47".into(),
    };
    let basis = Basis {
        activity: Activity::None,
        qso_exchange: None,
        contest_serial: 1,
        report_db: 0,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    };
    let mut active = Active::new(RogerSignalReport, own, basis, Vec::new(), 0);
    let take = |active: &mut Active, period, class| {
        let next = active.furthest_of_period(period, |from| from.after(class, false));
        if let Next::Go(step) = next {
            active.step = step;
        }
        next
    };
    assert_eq!(take(&mut active, 15, Class::Rogers), Next::Go(Signoff));
    assert_eq!(take(&mut active, 15, Class::Report), Next::Go(Signoff));
    assert_eq!(
        take(&mut active, 45, Class::Report),
        Next::Go(RogerSignalReport)
    );
    assert_eq!(
        take(&mut active, 75, Class::Report),
        Next::Go(RogerSignalReport)
    );
    assert_eq!(take(&mut active, 75, Class::Rogers), Next::Go(Signoff));
}

#[test]
fn a_message_to_the_shack_in_a_period_leaves_him_not_busy() {
    let own = Own {
        callsign: "HB9BLA".into(),
        grid_locator: "JN47".into(),
    };
    let basis = Basis {
        activity: Activity::None,
        qso_exchange: None,
        contest_serial: 1,
        report_db: 0,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    };
    let mut active = Active::new(Step::SignalReport, own, basis, Vec::new(), 0);
    active.other = Some(OtherStation {
        callsign: "K1ABC".into(),
        grid: None,
        signal_hz: 1000,
        signals_hz: vec![1000],
        newest_period_ms: 0,
    });
    let to = |to: &str| Reading {
        from: Party::Station {
            callsign: "K1ABC".into(),
            hashed: false,
        },
        to: vec![(
            Party::Station {
                callsign: to.into(),
                hashed: false,
            },
            Said::Report {
                roger: false,
                report_db: -5,
            },
        )],
        multi_message: false,
    };
    let message = |period_start_ms, hz| DecodedMessage {
        content: String::new(),
        frequency_hz: hz,
        period_start_ms,
        snr_db: 0,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: 0,
        for_rx_frequency: false,
    };
    active.follow_busy(&message(15, 1000.0), &to("DA1HF"));
    assert_eq!(active.busy_with, None, "only its PeriodDecoded settles it");
    active.follow_busy(&message(15, 750.0), &to("HB9BLA"));
    active.settle_busy(15);
    assert_eq!(active.busy_with, None);
    assert_eq!(
        active.other.as_ref().map(|o| o.signals_hz.clone()),
        Some(vec![1000, 750])
    );
    active.follow_busy(&message(45, 1000.0), &to("DA1HF"));
    active.settle_busy(45);
    assert_eq!(active.busy_with.as_deref(), Some("DA1HF"));
    assert_eq!(
        active.other.as_ref().map(|o| o.signals_hz.clone()),
        Some(vec![1000])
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

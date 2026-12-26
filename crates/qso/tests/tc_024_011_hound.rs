//! TC-024-011 "A Hound works the Fox". Base run: hound is in force before the start; the QSO is
//! called on the Fox's CQ, with its Tx offset at or above 999 Hz, and the Fox sends one signal report
//! from above 600 Hz. HIS is the Fox.

mod common;

use common::*;

/// A Hound that calls the Fox.
fn calling() -> Bench {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    assert_eq!(b.step(), State::Replying.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    b.take();
    b
}

/// A Hound that has the Fox's report.
fn reported() -> Bench {
    let mut b = calling();
    b.hear(to_me("-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    b.take();
    b
}

#[track_caller]
fn assert_logged(b: &mut Bench) {
    let calls = b.take();
    let records = completed(&calls);
    assert_eq!(records.len(), 1, "{calls:?}");
    assert_eq!(records[0].call, HIS);
    assert_eq!(ended(&calls), [true]);
    b.assert_not_started();
}

// Proves: TC-024-011-P
#[test]
fn the_fox_s_report_gives_tx3_with_his_snr_on_his_frequency() {
    let mut b = calling();
    assert_eq!(b.values.borrow().own_parity, Odd);
    b.to(b.next_period(Odd));
    assert_eq!(tx_offsets(&b.take()), [0.0; 0], "its Tx offset may stay");
    b.hear(to_me("-12").snr(3).hz(740.0));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R+03"));
    assert_eq!(tx_offsets(&b.take()), [740.0]);
}

// Factor: fox=foxSignalReport; a report inside a multi-message, from the requirement
// Proves: TC-024-011-P
#[test]
fn a_report_inside_a_multi_message_counts_alike() {
    let mut b = calling();
    b.hear(fox(OTHER, OWN, HIS, -8).snr(3).hz(740.0));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R+03"));
    assert_eq!(b.qso.qso_exchange_rcvd(), Some(&report(-8)));
    assert_eq!(tx_offsets(&b.take()), [740.0]);
}

// Factor: fox=foxRr73
// Proves: TC-024-011-P
#[test]
fn the_fox_s_rr73_completes_the_qso() {
    let mut b = reported();
    b.hear(to_me("RR73"));
    assert_logged(&mut b);
    let mut b = reported();
    b.hear(fox(OWN, OTHER, HIS, -8));
    assert_logged(&mut b);
}

// Factor: fox=foxRr73InReplying
// Proves: TC-024-011-P
#[test]
fn the_fox_s_rr73_completes_the_qso_in_replying_too() {
    let mut b = calling();
    b.hear(to_me("RR73"));
    assert_logged(&mut b);
    let mut b = calling();
    b.hear(fox(OWN, OTHER, HIS, -8));
    assert_logged(&mut b);
}

// Factor: fox=otherStationsRr73
// Proves: TC-024-011-N
#[test]
fn an_rr73_to_another_hound_changes_nothing() {
    for message in [
        standard(OTHER, HIS, "RR73"),
        fox(OTHER, "G4ABC", HIS, -8),
        standard(OWN, OTHER, "RR73"),
    ] {
        let text = message.content.clone();
        let mut b = reported();
        b.hear(message);
        assert_eq!(b.take(), [], "{text}");
        assert_eq!(b.step(), State::RogerSignalReport.step(), "{text}");
    }
}

/// Standard alone: a multi-message has no place for an RRR, it rogers with RR73 only.
// Factor: fox=foxRrr
// Proves: TC-024-011-N
#[test]
fn the_fox_s_rrr_neither_moves_nor_logs_the_qso_and_his_rr73_after_it_does() {
    for start in [calling, reported] {
        let mut b = start();
        let before = (b.step(), b.text());
        b.hear(to_me("RRR"));
        assert_eq!((b.step(), b.text()), before);
        assert!(b.active());
        assert_eq!(b.take(), [], "nothing is logged");
        b.hear(to_me("RR73"));
        assert_logged(&mut b);
    }
}

// Factor: fox=foxSignalReport; the counted messages that move no Hound, from the requirement
// Proves: TC-024-011-N
#[test]
fn his_grid_r_and_report_and_73_move_no_hound() {
    for start in [calling, reported] {
        for tail in ["FN42", "R-12", "73", ""] {
            let mut b = start();
            let before = (b.step(), b.text());
            b.hear(to_me(tail));
            assert_eq!((b.step(), b.text()), before, "{tail}");
            assert_eq!(b.take(), [], "{tail}");
        }
    }
}

/// The Tx offsets a Hound whose Tx offset is this one asks for before its first transmission.
fn before_tx1(tx_offset_hz: f64, random_seed: u64) -> Vec<f64> {
    let mut b = Bench::with(|s| {
        s.values.activity = Activity::Hound;
        s.values.tx_offset_hz = tx_offset_hz;
        s.random_seed = random_seed;
    });
    b.call(his_cq());
    b.transmit();
    tx_offsets(&b.take())
}

// Factor: txLow=below999
// Proves: TC-024-011-E
#[test]
fn tx1_below_999_hz_moves_to_a_random_whole_offset_from_1000_to_2998_hz() {
    assert_eq!(before_tx1(999.0, 1), [0.0; 0]);
    let mut drawn: Vec<i64> = Vec::new();
    for seed in 0..400 {
        let asked = before_tx1(998.0, seed);
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].fract(), 0.0);
        drawn.push(asked[0] as i64);
    }
    let (low, high) = (drawn.iter().min().unwrap(), drawn.iter().max().unwrap());
    assert!(*low >= 1000 && *high <= 2998, "{low} to {high}");
    // 400 draws of equal likelihood leave neither 100 Hz at an end empty.
    assert!(*low < 1100 && *high > 2898, "{low} to {high}");
}

// Factor: txLow=below999; moved low again during the calls, from the requirement
// Proves: TC-024-011-P
#[test]
fn a_tx_offset_set_low_during_the_calls_moves_before_the_next_tx1() {
    let mut b = calling();
    b.transmit();
    assert_eq!(tx_offsets(&b.take()), [0.0; 0]);
    b.values.borrow_mut().tx_offset_hz = 500.0;
    b.transmit();
    assert_eq!(tx_offsets(&b.take()).len(), 1);
}

/// The Tx offsets asked for at three reports of a Fox at this frequency.
fn at_three_reports(fox_hz: f64) -> Vec<f64> {
    let mut b = calling();
    for _ in 0..3 {
        b.hear(to_me("-12").hz(fox_hz));
        b.transmit();
    }
    tx_offsets(&b.take())
}

// Factor: repeat=signalReportAgain
// Proves: TC-024-011-P
#[test]
fn a_repeated_report_moves_300_hz_below_the_fox_and_the_next_one_back() {
    assert_eq!(at_three_reports(740.0), [740.0, 440.0, 740.0]);
}

// Factor: foxHz=atOrBelow600
// Factor: foxHz=atOrBelow600, repeat=signalReportAgain; the edge of 600 Hz, from the requirement
// Proves: TC-024-011-E
#[test]
fn a_fox_at_or_below_600_hz_moves_the_hound_300_hz_above_him() {
    assert_eq!(at_three_reports(600.0), [600.0, 900.0, 600.0]);
    assert_eq!(at_three_reports(601.0), [601.0, 301.0, 601.0]);
}

// Factor: houndStart=becomesActive
// Proves: TC-024-011-P
#[test]
fn a_qso_becomes_a_hound_s_in_replying_and_in_the_odd_parity() {
    for state in [
        State::Replying,
        State::SignalReport,
        State::Rogers,
        State::Signoff,
    ] {
        let mut b = Bench::new();
        let period = b.next_period(Odd);
        b.call_of(state.start_message(), period);
        assert_eq!(
            (b.step(), b.values.borrow().own_parity),
            (state.step(), Even)
        );
        b.take();
        b.set_activity(Activity::Hound);
        assert_eq!(b.step(), State::Replying.step(), "{state:?}");
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
        assert_eq!(b.values.borrow().own_parity, Odd);
        assert_eq!(ended(&b.take()), [false; 0]);
        b.hear(to_me("-12"));
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    }
}

// Factor: houndStart=becomesActiveTx3Due
// Proves: TC-024-011-P
#[test]
fn a_qso_whose_tx3_is_due_stays_there_when_hound_comes_into_force() {
    let mut b = Bench::in_state(State::RogerSignalReport);
    b.set_activity(Activity::Hound);
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    b.hear(to_me("RR73"));
    assert_logged(&mut b);
}

// Factor: houndStart=becomesActiveDuringCQ
// Proves: TC-024-011-P
#[test]
fn a_cq_ends_unlogged_when_hound_comes_into_force() {
    let mut b = Bench::in_state(State::Calling);
    b.set_activity(Activity::Hound);
    b.assert_not_started();
    let calls = b.take();
    assert_eq!(ended(&calls), [false]);
    assert_eq!(completed(&calls), []);
}

// Factor: calledOn=signalReportToShack
// Proves: TC-024-011-P
#[test]
fn a_call_on_a_report_to_the_shack_gives_tx3_on_his_frequency_as_his_first_report() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12").hz(740.0));
    assert_eq!(b.step(), State::RogerSignalReport.step());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    assert_eq!(tx_offsets(&b.take()), [740.0], "the Fox's frequency");
    b.transmit();
    b.hear(to_me("-12").hz(740.0));
    let asked = tx_offsets(&b.take());
    assert_eq!(asked, [440.0], "his second report, 300 Hz below him");
}

// Factor: calledOn=otherToShack
// Proves: TC-024-011-P
#[test]
fn a_call_on_every_other_message_to_the_shack_gives_tx1() {
    for tail in ["FN42", "RR73", "73", ""] {
        let mut b = Bench::under(Activity::Hound);
        b.call(to_me(tail));
        assert_eq!(b.step(), State::Replying.step(), "{tail}");
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"), "{tail}");
    }
}

// Factor: calledOn=foxCQ; the messages that start no Hound, from the requirement
// Proves: TC-024-011-N
#[test]
fn a_message_of_the_hounds_periods_another_hound_s_report_and_a_multi_message_start_nothing() {
    for (message, second) in [
        (his_cq(), 15),
        (his_cq(), 45),
        (to_me("R-12"), 0),
        (standard(OTHER, HIS, "R-12"), 0),
        (fox(OTHER, OWN, HIS, -8), 0),
    ] {
        let text = message.content.clone();
        let mut b = Bench::under(Activity::Hound);
        b.call_of(message, second * 1000);
        assert_eq!(b.text(), None, "{text} at :{second}");
        assert!(!b.active(), "{text} at :{second}");
    }
    let mut b = Bench::under(Activity::Hound);
    b.call_of(his_cq(), 30_000);
    assert!(b.active(), "a CQ at :30");
}

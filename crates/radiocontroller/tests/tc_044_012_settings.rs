//! TC-044-012: a value is changed only where it differs, and confirmed by its readback
//! ('CL-044-09').

mod common;

use common::radio::{
    set_radio_mode, set_second_vfo_radio_mode, width_of, Does, LSB, OWN_WIDTH_HZ, USB_DATA, X,
};
use common::{power, Event, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8, STEP_MS};
use wsjt_rust_radiocontroller::radio_mode_limits::RADIO_PASSBAND_HZ;
use wsjt_rust_radiocontroller::{
    cat_link, keying_limits, ExchangeFailure, HaltCause, HamlibAnswer, HamlibExchange,
    RadioNotReady, SetTxPower, SplitOperation,
};
use wsjt_rust_transmit::TransmitterUse;

const REJECTED: Does = Does::Fails(ExchangeFailure::Rejected);
const POWER: [X; 2] = [X::ReadOutputPower, X::SetOutputPower];

fn set_power(w: &mut World, power_pct: i64) {
    let band = "20m".into();
    w.rc.set_tx_power(SetTxPower { band, power_pct });
    w.pump();
}

#[track_caller]
fn until_dial(w: &mut World, hz: f64) {
    w.until("the dial read back", 3000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(hz)
    });
}

#[track_caller]
fn until_power(w: &mut World, pct: i64) {
    w.until("the power read back", 3000, |w| {
        w.twin().actual_power_pct == Some(pct)
    });
}

/// The fault of a value that cannot be set back began once, and the link is there.
#[track_caller]
fn not_set_back(w: &World, mark: usize) {
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert_eq!(w.rc.retry_after_ms(), None);
    assert!(!w.not_ready().contains(&RadioNotReady::LinkMissing));
}

// Proves: TC-044-012-P
#[test]
fn a_dial_that_differs_is_read_set_and_read_back() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(50);
    let exchanges = w.exchanges(mark);
    let set = HamlibExchange::SetFrequency(DIAL_40M_FT8);
    let at = exchanges.iter().position(|e| *e == set).expect("the set");
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert_eq!(w.count(mark, X::SetRadioMode), 0);
    assert!(exchanges[..at].contains(&HamlibExchange::ReadFrequency));
    assert_eq!(exchanges[at + 1], HamlibExchange::ReadFrequency);
    let end = &exchanges[at + 2..];
    assert!(end.contains(&HamlibExchange::ReadRadioMode), "{end:?}");
    assert!(end.contains(&HamlibExchange::ReadFrequency), "{end:?}");
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: differs=false
// Proves: TC-044-012-P
#[test]
fn a_value_that_is_the_desired_one_is_not_set() {
    let mut w = World::linked(Setup::cat());
    w.radio.set(|r| r.dial_hz = DIAL_40M_FT8);
    let mark = w.mark();
    w.choose_band(A, "40m");
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::SetFrequency), 0);
    assert!(!w.slice(A).value_not_set_back);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-P
#[test]
fn the_output_power_is_read_set_and_read_back() {
    let mut w = World::linked(Setup::cat());
    for pct in [50, 1, 100] {
        let mark = w.mark();
        set_power(&mut w, pct);
        until_power(&mut w, pct);
        w.run_ms(50);
        let course = w.kinds_of(mark, &POWER);
        let read = X::ReadOutputPower;
        assert_eq!(course, [read, X::SetOutputPower, read], "{pct}");
        let set = HamlibExchange::SetOutputPower(pct as f64 / 100.0);
        assert!(w.exchanges(mark).contains(&set), "{pct}");
        assert_eq!(w.halt_causes(mark), []);
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-E
#[test]
fn a_power_that_rounds_to_the_desired_one_confirms_it() {
    let mut w = World::linked(Setup::cat());
    w.radio
        .once(X::ReadOutputPower, Does::Says(HamlibAnswer::Level(1.0)));
    w.radio
        .once(X::ReadOutputPower, Does::Says(HamlibAnswer::Level(0.5019)));
    let mark = w.mark();
    set_power(&mut w, 50);
    until_power(&mut w, 50);
    w.run_ms(keying_limits::SWITCH_MAX_MS + 500);
    assert_eq!(w.count(mark, X::SetOutputPower), 1);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: readback=showsDesiredLater
// Proves: TC-044-012-P
#[test]
fn a_readback_that_shows_it_later_confirms_it() {
    let mut w = World::linked(Setup::cat());
    let later = keying_limits::SWITCH_SETTLE_MS / 2;
    w.radio.once(X::SetFrequency, Does::ShowsAfter(later));
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    let set = w.mark();
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(50);
    let readbacks = w.times_of(set, X::ReadFrequency);
    let wait = readbacks[1] - readbacks[0];
    assert!(wait >= keying_limits::SWITCH_SETTLE_MS, "{wait}");
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=outputPower readback=unavailable
// Proves: TC-044-012-P
#[test]
fn a_value_that_cannot_be_read_is_set_at_the_link_and_at_each_new_desired_value_only() {
    let mut w = World::new(Setup::cat().with(|s| {
        s.kept_tx_powers = vec![power("20m", 50)];
    }));
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    w.radio.always(X::ReadOutputPower, unavailable);
    let mark = w.mark();
    w.link();
    w.run_ms(40_000);
    let sets = |w: &World| {
        let mut all = w.exchanges(mark);
        all.retain(|e| matches!(e, HamlibExchange::SetOutputPower(_)));
        all
    };
    assert_eq!(sets(&w), [HamlibExchange::SetOutputPower(0.5)]);
    set_power(&mut w, 60);
    w.run_ms(40_000);
    let both = [0.5, 0.6].map(HamlibExchange::SetOutputPower);
    assert_eq!(sets(&w), both);
    assert!(w.count(mark, X::ReadOutputPower) <= 1);
    assert_eq!(w.twin().actual_power_pct, None);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_refused_reading_ends_the_setting_also_where_the_value_is_the_desired_one() {
    for pct in [50, 100] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::ReadOutputPower, REJECTED);
        let mark = w.mark();
        set_power(&mut w, pct);
        w.run_ms(3000);
        assert_eq!(w.count(mark, X::SetOutputPower), 0, "{pct}");
        assert!(w.not_ready().contains(&RadioNotReady::ValueNotSetBack));
        not_set_back(&w, mark);
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_refused_set_ends_the_setting() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetOutputPower, REJECTED);
    let mark = w.mark();
    set_power(&mut w, 50);
    w.run_ms(3000);
    let course = w.kinds_of(mark, &POWER);
    assert_eq!(course, [X::ReadOutputPower, X::SetOutputPower]);
    assert!(w.not_ready().contains(&RadioNotReady::ValueNotSetBack));
    not_set_back(&w, mark);
}

// Factor: base; from the requirement
// Proves: TC-044-012-N
#[test]
fn a_readback_that_stays_wrong_ends_the_setting_after_its_time_and_not_before() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetFrequency, Does::TakesOnly);
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the fault", 5000, |w| w.slice(A).value_not_set_back);
    let set = w.times_of(mark, X::SetFrequency);
    let gone = w.clock.passed_ms() - set[0];
    let due = keying_limits::SWITCH_MAX_MS;
    assert!((due..due + 200).contains(&gone), "{gone}");
    assert_eq!(set.len(), 1);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    not_set_back(&w, mark);
}

/// The link has gone missing without a fault.
#[track_caller]
fn missing_without_a_fault(w: &World, mark: usize) {
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-N
#[test]
fn a_refused_readback_ends_the_link_at_once_and_is_no_fault() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadOutputPower, Does::AnswersAfter(5));
    w.radio.once(X::ReadOutputPower, REJECTED);
    let mark = w.mark();
    set_power(&mut w, 50);
    w.until("the link missing", 1000, |w| w.link_missing());
    let course = w.kinds_of(mark, &POWER);
    let read = X::ReadOutputPower;
    assert_eq!(course, [read, X::SetOutputPower, read]);
    missing_without_a_fault(&w, mark);
}

/// The setting of the 40 m dial, up to its set command; the readings after it are still to come.
#[track_caller]
fn until_dial_set(w: &mut World) -> usize {
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    w.mark()
}

/// The new reading comes after keyingLimits::switchSettleMs, also when switchMaxMs has passed.
// Factor: readback=unansweredOnce
// Proves: TC-044-012-P
#[test]
fn a_readback_without_an_answer_is_made_again_and_confirms_the_value_set_once() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    let set = until_dial_set(&mut w);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    until_dial(&mut w, DIAL_40M_FT8);
    let (failed, end) = w.ends_of(set, X::ReadFrequency)[0].clone();
    assert!(end.is_err());
    let set_at = w.times_of(mark, X::SetFrequency)[0];
    assert!(failed - set_at >= keying_limits::SWITCH_MAX_MS);
    let again = w.times_of(set, X::ReadFrequency)[1] - failed;
    let settle = keying_limits::SWITCH_SETTLE_MS;
    assert!((settle..=settle + 3 * STEP_MS).contains(&again), "{again}");
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    assert_eq!(w.kinds_of(mark, &[X::Close, X::Open]), []);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: readback=unansweredThreeTimes
// Proves: TC-044-012-P
#[test]
fn a_readback_without_an_answer_three_times_in_a_row_ends_the_link_and_is_no_fault() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    let set = until_dial_set(&mut w);
    w.radio.always(X::ReadFrequency, Does::NoAnswer);
    let last = cat_link::FAILED_READINGS as usize;
    w.until("the last failed readback", 10_000, |w| {
        let failed = w.ends_of(set, X::ReadFrequency).len();
        assert_eq!(w.link_missing(), failed == last, "{failed}");
        failed == last
    });
    assert_eq!(w.count(mark, X::SetFrequency), 1);
    missing_without_a_fault(&w, mark);
}

/// The reading before the set (step 1), and each of the two at the setting's end; one that is not
/// understood is made again like one without an answer.
// Factor: readback=unansweredOnce; from the requirement
// Proves: TC-044-012-E
#[test]
fn a_failed_reading_before_the_set_or_at_the_end_of_the_setting_is_made_again() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    for does in [Does::NoAnswer, not_understood] {
        // Step 1.
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::ReadOutputPower, does.clone());
        let mark = w.mark();
        set_power(&mut w, 50);
        until_power(&mut w, 50);
        let read = X::ReadOutputPower;
        let course = w.kinds_of(mark, &POWER);
        assert_eq!(course, [read, read, X::SetOutputPower, read], "{does:?}");
        assert_eq!(w.halt_causes(mark), [], "{does:?}");
        // The end: after the readback both values are read once more.
        for at_end in [X::ReadRadioMode, X::ReadFrequency] {
            let mut w = World::linked(Setup::cat());
            let mark = w.mark();
            let set = until_dial_set(&mut w);
            w.until("the readback", 1000, |w| {
                w.ends_of(set, X::ReadFrequency).len() == 1
            });
            w.radio.once(at_end, does.clone());
            w.run_ms(4000);
            let ends = w.ends_of(set, at_end);
            let failed = ends.iter().filter(|(_, end)| end.is_err()).count();
            assert_eq!(failed, 1, "{does:?} {at_end:?}");
            let dial = w.slice(A).actual_dial_frequency_hz;
            assert_eq!(dial, Some(DIAL_40M_FT8), "{does:?} {at_end:?}");
            assert_eq!(w.count(mark, X::SetFrequency), 1, "{does:?} {at_end:?}");
            assert_eq!(w.count(mark, X::Close), 0, "{does:?} {at_end:?}");
            assert!(!w.slice(A).value_not_set_back, "{does:?} {at_end:?}");
            assert_eq!(w.halt_causes(mark), [], "{does:?} {at_end:?}");
        }
    }
}

/// A reading of the poll fails, and then those of the setting that began meanwhile.
// Factor: readback=unansweredThreeTimes; from the requirement
// Proves: TC-044-012-E
#[test]
fn failed_readings_of_a_poll_and_of_a_setting_count_in_one_row() {
    let last = cat_link::FAILED_READINGS as usize;
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the reading of the poll", 1000, |w| {
        w.radio.in_work(X::ReadFrequency)
    });
    // The setting begins with its reading, before the poll's reading is made again.
    w.radio.always(X::ReadOutputPower, Does::NoAnswer);
    set_power(&mut w, 50);
    w.until("the link missing", 10_000, |w| w.link_missing());
    let polled = w.count(mark, X::ReadFrequency);
    let read = w.count(mark, X::ReadOutputPower);
    assert!(polled >= 1 && read >= 1, "both failed: {polled}, {read}");
    let answered = w.since(mark, |_, e| match e {
        Event::ExchangeEnd(_, end) => Some(end.is_ok()),
        _ => None,
    });
    let row = &answered[answered.len() - last..];
    assert!(row.iter().all(|ok| !ok), "{answered:?}");
    assert_eq!(w.logged(mark).len(), last);
    assert_eq!(w.count(mark, X::SetOutputPower), 0);
    missing_without_a_fault(&w, mark);
}

/// A set command is made once: the first without an answer or not understood ends the link.
// Factor: base; from the requirement
// Proves: TC-044-012-N
#[test]
fn a_set_command_that_gets_no_answer_ends_the_link_at_its_first_failure() {
    let not_understood = Does::Fails(ExchangeFailure::Protocol);
    for does in [Does::NoAnswer, not_understood] {
        let mut w = World::linked(Setup::cat());
        w.radio.once(X::SetFrequency, does.clone());
        let mark = w.mark();
        w.choose_band(A, "40m");
        w.until("the link missing", 3000, |w| w.link_missing());
        assert_eq!(w.count(mark, X::SetFrequency), 1, "{does:?}");
        assert_eq!(w.logged(mark).len(), 1, "{does:?}");
        missing_without_a_fault(&w, mark);
    }
}

// Factor: changedValue=outputPower
// Proves: TC-044-012-E
#[test]
fn while_the_radio_transmits_nothing_is_set_before_the_confirmed_release() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    let mark = w.mark();
    set_power(&mut w, 40);
    w.until("the set", 20_000, |w| w.count(mark, X::SetOutputPower) == 1);
    let set = w.times_of(mark, X::SetOutputPower)[0];
    let release = w.times_of(mark, X::Release)[0];
    let confirmed = w
        .times_of(mark, X::ReadTransmitting)
        .into_iter()
        .find(|at| *at > release);
    assert!(confirmed.expect("the reading of the release") < set);
    until_power(&mut w, 40);
}

// ---------------------------------------------------------------------------------------------
// The RadioMode and its passband width (changedValue radioMode, secondVFORadioMode; widthEnd).

/// The RadioMode at the radio is changed, and the next poll begins its setting back.
fn radio_mode_changed_at_the_radio(w: &mut World) {
    w.radio.set(|r| r.radio_mode = LSB);
}

#[track_caller]
fn until_radio_mode_set_back(w: &mut World) {
    w.until("the RadioMode read back", 5000, |w| {
        w.radio.state.borrow().radio_mode == USB_DATA
            && w.slice(A).actual_radio_mode == Some(USB_DATA)
    });
}

/// The width of each RadioMode set of the slice.
fn slice_widths(w: &World, mark: usize) -> Vec<Option<i64>> {
    let mut sets = w.exchanges(mark);
    sets.retain(|e| matches!(e, HamlibExchange::SetRadioMode { .. }));
    sets.iter().filter_map(width_of).collect()
}

/// The width of each RadioMode set of the second VFO.
fn second_vfo_widths(w: &World, mark: usize) -> Vec<Option<i64>> {
    let mut sets = w.exchanges(mark);
    sets.retain(|e| matches!(e, HamlibExchange::SetSecondVfoRadioMode { .. }));
    sets.iter().filter_map(width_of).collect()
}

fn width_hz(w: &World) -> i64 {
    w.radio.state.borrow().width_hz
}

/// The width the radio did not take is no fault: the RadioMode is confirmed and nothing halts.
#[track_caller]
fn width_not_taken_is_no_fault(failure: ExchangeFailure) {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetRadioModeWithWidth, Does::Fails(failure));
    let mark = w.mark();
    radio_mode_changed_at_the_radio(&mut w);
    until_radio_mode_set_back(&mut w);
    w.run_ms(50);
    let with = set_radio_mode(USB_DATA, Some(RADIO_PASSBAND_HZ));
    let without = set_radio_mode(USB_DATA, None);
    let exchanges = w.exchanges(mark);
    let at = exchanges
        .iter()
        .position(|e| *e == with)
        .expect("the set with the width");
    assert_eq!(
        exchanges[at + 1],
        without,
        "{failure:?}: the same setting, without a width"
    );
    assert_eq!(
        exchanges[at + 2],
        HamlibExchange::ReadRadioMode,
        "{failure:?}: its readback"
    );
    assert_eq!(
        slice_widths(&w, mark),
        [Some(RADIO_PASSBAND_HZ), None],
        "{failure:?}"
    );
    assert_eq!(
        width_hz(&w),
        OWN_WIDTH_HZ,
        "{failure:?}: the radio keeps its width"
    );
    assert!(!w.slice(A).value_not_set_back, "{failure:?}");
    assert_eq!(w.halt_causes(mark), [], "{failure:?}");
    assert_eq!(w.not_ready(), [], "{failure:?}");
    // Nothing is kept of it: the next setting tries with the width again, and the radio takes it.
    let next = w.mark();
    radio_mode_changed_at_the_radio(&mut w);
    until_radio_mode_set_back(&mut w);
    assert_eq!(
        slice_widths(&w, next),
        [Some(RADIO_PASSBAND_HZ)],
        "{failure:?}"
    );
    assert_eq!(width_hz(&w), RADIO_PASSBAND_HZ, "{failure:?}");
}

fn split_rig() -> World {
    let setup = Setup::cat()
        .with(|s| s.split = SplitOperation::Rig)
        .direct();
    World::linked(setup)
}

/// A Tx offset away from the dial's centre, so that the split shifts the second VFO.
fn ask_for_the_transmitter(w: &mut World) {
    w.request_at(A, TransmitterUse::ForMessage, 2400.0);
}

// Factor: changedValue=radioMode
// Proves: TC-044-012-P
#[test]
fn a_radio_mode_set_goes_with_the_passband_width_in_one_exchange() {
    let mut w = World::linked(Setup::cat());
    assert_eq!(width_hz(&w), OWN_WIDTH_HZ);
    let mark = w.mark();
    radio_mode_changed_at_the_radio(&mut w);
    until_radio_mode_set_back(&mut w);
    w.run_ms(50);
    let exchanges = w.exchanges(mark);
    let set = set_radio_mode(USB_DATA, Some(RADIO_PASSBAND_HZ));
    let at = exchanges.iter().position(|e| *e == set).expect("the set");
    assert!(exchanges[..at].contains(&HamlibExchange::ReadRadioMode));
    assert_eq!(exchanges[at + 1], HamlibExchange::ReadRadioMode);
    assert_eq!(slice_widths(&w, mark), [Some(RADIO_PASSBAND_HZ)]);
    assert_eq!(width_hz(&w), RADIO_PASSBAND_HZ);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=secondVFORadioMode
// Proves: TC-044-012-P
#[test]
fn the_second_vfo_radio_mode_goes_with_the_passband_width_in_one_exchange() {
    let mut w = split_rig();
    let mark = w.mark();
    ask_for_the_transmitter(&mut w);
    w.until_keyed();
    let set = set_second_vfo_radio_mode(USB_DATA, Some(RADIO_PASSBAND_HZ));
    let kinds = w.kinds(mark);
    let at = w.exchanges(mark).iter().position(|e| *e == set);
    let key = kinds.iter().position(|x| *x == X::Key);
    assert!(at.expect("the set") < key.expect("the key"), "{kinds:?}");
    assert_eq!(second_vfo_widths(&w, mark), [Some(RADIO_PASSBAND_HZ)]);
    let radio = w.radio.state.borrow();
    assert_eq!(radio.second_radio_mode, Some(USB_DATA));
    assert_eq!(radio.second_width_hz, Some(RADIO_PASSBAND_HZ));
}

// Factor: changedValue=radioMode, widthEnd=refused
// Proves: TC-044-012-P
#[test]
fn a_width_the_radio_refuses_is_set_again_without_it_and_is_no_fault() {
    width_not_taken_is_no_fault(ExchangeFailure::Rejected);
}

// Factor: changedValue=radioMode, widthEnd=unavailable
// Proves: TC-044-012-P
#[test]
fn a_width_hamlib_cannot_set_is_set_again_without_it_and_is_no_fault() {
    width_not_taken_is_no_fault(ExchangeFailure::Unavailable);
}

// Factor: changedValue=radioMode, widthEnd=bothRefused
// Proves: TC-044-012-N
#[test]
fn a_radio_mode_refused_also_without_the_width_ends_the_setting_rejected() {
    let mut w = World::linked(Setup::cat());
    w.radio.times(X::SetRadioMode, REJECTED, 2);
    let mark = w.mark();
    radio_mode_changed_at_the_radio(&mut w);
    w.until("the fault", 5000, |w| w.slice(A).value_not_set_back);
    w.run_ms(3000);
    assert_eq!(slice_widths(&w, mark), [Some(RADIO_PASSBAND_HZ), None]);
    assert_eq!(w.radio.state.borrow().radio_mode, LSB);
    // The radio mode is the slice twin's: its fault, not the transmitter twin's (CL-009-09).
    assert!(w.slice(A).value_not_set_back);
    assert!(!w.not_ready().contains(&RadioNotReady::ValueNotSetBack));
    not_set_back(&w, mark);
}

// Factor: changedValue=radioMode
// Proves: TC-044-012-N
#[test]
fn a_width_exchange_not_answered_ends_the_link_and_is_not_made_again_without_a_width() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetRadioModeWithWidth, Does::NoAnswer);
    let mark = w.mark();
    radio_mode_changed_at_the_radio(&mut w);
    w.until("the link missing", 5000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(slice_widths(&w, mark), [Some(RADIO_PASSBAND_HZ)]);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: changedValue=secondVFORadioMode, widthEnd=refusedOnSecondVFO
// Proves: TC-044-012-P
#[test]
fn a_width_the_second_vfo_refuses_is_set_again_without_it_and_the_key_goes_out() {
    let mut w = split_rig();
    w.radio.once(X::SetSecondVfoRadioModeWithWidth, REJECTED);
    let mark = w.mark();
    ask_for_the_transmitter(&mut w);
    w.until_keyed();
    assert_eq!(second_vfo_widths(&w, mark), [Some(RADIO_PASSBAND_HZ), None]);
    assert_eq!(w.count(mark, X::Key), 1);
    assert_eq!(w.approvals(mark, A).len(), 1);
    let radio = w.radio.state.borrow();
    assert_eq!(radio.second_radio_mode, Some(USB_DATA));
    assert_eq!(radio.second_width_hz, None, "the radio keeps its width");
    drop(radio);
    assert_eq!(w.halt_causes(mark), []);
    assert_eq!(w.not_ready(), []);
}

// Factor: changedValue=secondVFORadioMode, widthEnd=bothRefusedOnSecondVFO
// Proves: TC-044-012-N
#[test]
fn a_second_vfo_radio_mode_refused_also_without_the_width_keys_nothing() {
    let mut w = split_rig();
    w.radio.times(X::SetSecondVfoRadioMode, REJECTED, 2);
    let mark = w.mark();
    ask_for_the_transmitter(&mut w);
    w.run_ms(3000);
    assert_eq!(second_vfo_widths(&w, mark), [Some(RADIO_PASSBAND_HZ), None]);
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.not_ready(), [RadioNotReady::KeyNotConfirmed]);
}

// Factor: changedValue=radioMode, differs=false, widthEnd=modeIsDesired
// Proves: TC-044-012-P
#[test]
fn a_radio_mode_that_is_the_desired_one_is_not_set_and_the_width_stays() {
    let mut w = World::new(Setup::cat());
    let mark = w.mark();
    w.link();
    w.choose_band(A, "40m");
    until_dial(&mut w, DIAL_40M_FT8);
    w.run_ms(1000);
    assert!(w.count(mark, X::ReadRadioMode) > 0);
    assert_eq!(w.count(mark, X::SetRadioMode), 0);
    assert_eq!(slice_widths(&w, mark), []);
    assert_eq!(width_hz(&w), OWN_WIDTH_HZ);
    assert_eq!(w.slice(A).actual_radio_mode, Some(USB_DATA));
    assert_eq!(w.halt_causes(mark), []);
}

// Proves: TC-044-012-E
#[test]
fn a_radio_mode_lost_in_the_setting_of_the_dial_is_seen_at_its_end() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the set", 2000, |w| w.count(mark, X::SetFrequency) == 1);
    w.step();
    w.radio.set(|r| r.radio_mode = LSB);
    w.until("the fault", 3000, |w| w.slice(A).value_not_set_back);
    assert_eq!(w.slice(A).actual_radio_mode, Some(LSB));
    assert_eq!(w.count(mark, X::SetRadioMode), 0, "nothing is set twice");
    not_set_back(&w, mark);
}

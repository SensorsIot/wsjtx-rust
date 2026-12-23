//! TC-044-009: the values the twins keep on the radio ('CL-044-10').

mod common;

use common::radio::{kind, set_radio_mode, width_of, Does, LSB, USB_DATA, X};
use common::{power, Setup, World, A, DIAL_20M_FT8, DIAL_40M_FT8, DIAL_80M_FT8, FT8_PERIOD_MS};
use wsjt_rust_radiocontroller::radio_mode_limits::RADIO_PASSBAND_HZ;
use wsjt_rust_radiocontroller::{
    link_times, ExchangeFailure, HaltCause, HamlibExchange, RadioAbility, RadioNotReady,
    SplitOperation,
};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_transmit::TransmitterRefusal;

const UNAVAILABLE: Does = Does::Fails(ExchangeFailure::Unavailable);
const SETS: [X; 5] = [
    X::SetRadioMode,
    X::SetFrequency,
    X::SetSplit,
    X::SetVox,
    X::SetOutputPower,
];

/// The station's slice has a value it could not set back: the halt names it, nothing more is set,
/// and a message of the station is refused.
#[track_caller]
fn cannot_be_set_back(w: &mut World, mark: usize, of: X) {
    w.until("the fault", 5000, |w| w.slice(A).value_not_set_back);
    let sets = w.count(mark, of);
    let halted = w.mark();
    w.send(A);
    w.until("the refusal", 32_000, |w| !w.refusals(halted, A).is_empty());
    let refusals = w.refusals(halted, A);
    assert_eq!(refusals[0], TransmitterRefusal::RadioNotReady);
    assert_eq!(w.count(mark, of), sets, "nothing is set while it lasts");
    assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers]);
    assert!(w.rc.retry_after_ms().is_none(), "the link stays");
}

// Proves: TC-044-009-P
#[test]
fn a_new_desired_dial_counts_at_once_and_comes_to_the_radio() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.choose_band(A, "40m");
    let slice = w.slice(A);
    assert_eq!(slice.desired_dial_frequency_hz, Some(DIAL_40M_FT8));
    w.run_ms(link_times::POLL_MS);
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_40M_FT8);
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_40M_FT8));
    assert_eq!(w.halt_causes(mark), []);
    assert_eq!(w.not_ready(), []);
}

// Factor: bandChosen=false
// Proves: TC-044-009-P
#[test]
fn without_a_band_the_dial_is_not_kept_and_the_radio_mode_is() {
    let mut w = World::new(Setup::cat().with(|s| s.working_frequencies.clear()));
    w.radio.set(|r| {
        r.radio_mode = LSB;
        r.dial_hz = 14_200_000.0;
    });
    let mark = w.mark();
    w.link();
    w.run_ms(5000);
    assert_eq!(w.slice(A).desired_dial_frequency_hz, None);
    assert_eq!(w.radio.state.borrow().dial_hz, 14_200_000.0);
    assert_eq!(w.count(mark, X::SetFrequency), 0);
    assert_eq!(w.slice(A).actual_radio_mode, Some(USB_DATA));
    assert_eq!(w.not_ready(), []);
}

// Factor: trigger=differenceRead
// Proves: TC-044-009-P
#[test]
fn what_is_changed_at_the_radio_is_set_back_after_its_next_reading() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.radio.set(|r| r.radio_mode = LSB);
    w.run_ms(2 * link_times::POLL_MS);
    assert_eq!(w.radio.state.borrow().radio_mode, USB_DATA);
    w.radio.set(|r| {
        r.vox = true;
        r.split = true;
    });
    w.run_ms(FT8_PERIOD_MS + 2 * link_times::POLL_MS);
    let (vox, split) = {
        let radio = w.radio.state.borrow();
        (radio.vox, radio.split)
    };
    assert!(!vox && !split);
    assert_eq!(w.count(mark, X::SetRadioMode), 1);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: trigger=dialDifferenceRead
// Proves: TC-044-009-P
#[test]
fn a_dial_turned_at_the_radio_is_set_back_to_the_desired_dial_after_its_next_reading() {
    let mut w = World::linked(Setup::cat());
    assert_eq!(w.slice(A).desired_dial_frequency_hz, Some(DIAL_20M_FT8));
    let mark = w.mark();
    w.radio.set(|r| r.dial_hz = DIAL_40M_FT8);
    w.until("the dial set back", 20_000, |w| {
        w.count(mark, X::SetFrequency) > 0 && w.radio.state.borrow().dial_hz == DIAL_20M_FT8
    });
    let course = w.kinds_of(mark, &[X::ReadFrequency, X::SetFrequency]);
    assert_eq!(
        course.first(),
        Some(&X::ReadFrequency),
        "read, then set back"
    );
    w.run_ms(2 * link_times::POLL_MS);
    let sets: Vec<_> = w
        .exchanges(mark)
        .into_iter()
        .filter(|e| kind(e) == X::SetFrequency)
        .collect();
    assert_eq!(sets, [HamlibExchange::SetFrequency(DIAL_20M_FT8)]);
    let slice = w.slice(A);
    assert_eq!(
        slice.desired_dial_frequency_hz,
        Some(DIAL_20M_FT8),
        "never taken"
    );
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_20M_FT8));
    assert!(!slice.value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
    assert_eq!(w.not_ready(), []);
}

// Factor: trigger=newLink
// Proves: TC-044-009-P
#[test]
fn a_new_link_sets_every_value_back_in_their_order() {
    let mut w = World::linked(Setup::cat().with(|s| {
        s.kept_tx_powers = vec![power("20m", 50)];
    }));
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link missing", 3000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    w.radio.set(|r| {
        r.radio_mode = LSB;
        r.dial_hz = 14_200_000.0;
        r.split = true;
        r.vox = true;
        r.output_power = 0.1;
    });
    let mark = w.mark();
    w.until("every value set", 10_000, |w| {
        w.count(mark, X::SetOutputPower) == 1
    });
    w.run_ms(1000);
    assert_eq!(w.kinds_of(mark, &SETS), SETS);
    let radio = w.radio.state.borrow();
    assert_eq!((radio.radio_mode, radio.dial_hz), (USB_DATA, DIAL_20M_FT8));
    assert_eq!((radio.split, radio.vox), (false, false));
    assert_eq!(radio.output_power, 0.5);
    drop(radio);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: keyDuring=true
// Proves: TC-044-009-P
#[test]
fn a_key_due_in_a_setting_back_waits_for_its_readbacks() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetFrequency, Does::ShowsAfter(400));
    let mark = w.mark();
    w.send(A);
    let to_start = FT8_PERIOD_MS - w.clock.pc_ms() % FT8_PERIOD_MS;
    w.run_ms(to_start - 100);
    w.choose_band(A, "40m");
    while w.count(mark, X::Key) == 0 {
        assert_eq!(w.not_ready(), []);
        assert!(w.clock.pc_ms() % FT8_PERIOD_MS != 5000, "no key");
        w.step();
    }
    let slice = w.slice(A);
    assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_40M_FT8));
    assert_eq!(w.approvals(mark, A), [0]);
    assert_eq!(w.refusals(mark, A), []);
}

// Factor: settingBack=notSetBack
// Proves: TC-044-009-P
#[test]
fn a_dial_the_radio_refuses_is_a_fault_and_is_not_set_again() {
    let mut w = World::linked(Setup::cat());
    let rejected = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::SetFrequency, rejected);
    let mark = w.mark();
    w.choose_band(A, "40m");
    cannot_be_set_back(&mut w, mark, X::SetFrequency);
    w.nothing_to_send(A);
    w.choose_band(A, "80m");
    w.run_ms(5000);
    let slice = w.slice(A);
    assert_eq!(slice.desired_dial_frequency_hz, Some(DIAL_80M_FT8));
    assert_eq!(w.count(mark, X::SetFrequency), 1);
}

// Factor: settingBack=linkMissing
// Proves: TC-044-009-P
#[test]
fn a_setting_back_the_link_ends_is_no_fault_and_is_made_on_the_next_link() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::SetFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.choose_band(A, "40m");
    w.until("the link missing", 3000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    w.until("the dial set", 10_000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_40M_FT8)
    });
    assert_eq!(w.count(mark, X::SetFrequency), 2);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: settingBack=cannotBeSet
// Proves: TC-044-009-P
#[test]
fn a_vox_that_cannot_be_set_is_not_kept_on_this_link() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.vox = true);
    w.radio.always(X::SetVox, UNAVAILABLE);
    let mark = w.mark();
    w.link();
    w.run_ms(3 * FT8_PERIOD_MS);
    let set = w.times_of(mark, X::SetVox);
    assert_eq!(set.len(), 1);
    let reads = w.times_of(mark, X::ReadVox);
    assert!(
        !reads.is_empty() && reads.iter().all(|at| *at < set[0]),
        "{reads:?} {set:?}"
    );
    assert_eq!(w.not_ready(), []);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: settingBack=dialCannotBeSet
// Proves: TC-044-009-P
#[test]
fn a_dial_that_cannot_be_set_is_a_fault() {
    let mut w = World::linked(Setup::cat());
    w.radio.always(X::SetFrequency, UNAVAILABLE);
    let mark = w.mark();
    w.choose_band(A, "40m");
    cannot_be_set_back(&mut w, mark, X::SetFrequency);
}

// Factor: settingBack=splitOnCannotBeSet
// Proves: TC-044-009-P
#[test]
fn a_split_on_that_cannot_be_set_is_a_fault() {
    let mut w = World::linked(Setup::cat());
    w.radio.always(X::SetSplit, UNAVAILABLE);
    let mark = w.mark();
    w.change(|s| s.split = SplitOperation::Rig);
    cannot_be_set_back(&mut w, mark, X::SetSplit);
}

// Factor: settingBack=splitOnCannotBeSet
// Proves: TC-044-009-E
#[test]
fn a_split_on_the_radio_has_no_ability_for_is_a_fault() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| {
        let abilities = &mut r.capabilities.abilities;
        abilities.retain(|a| *a != RadioAbility::Split);
    });
    w.link();
    let mark = w.mark();
    w.change(|s| s.split = SplitOperation::Rig);
    cannot_be_set_back(&mut w, mark, X::SetSplit);
    assert_eq!(w.count(mark, X::SetSplit), 0);
}

// Factor: settingBack=cannotBeSet
// Proves: TC-044-009-N
#[test]
fn a_split_off_or_a_radio_mode_that_cannot_be_set_is_no_fault() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| {
        r.split = true;
        r.radio_mode = LSB;
    });
    w.radio.always(X::SetSplit, UNAVAILABLE);
    w.radio.always(X::SetRadioMode, UNAVAILABLE);
    let mark = w.mark();
    w.link();
    w.run_ms(2 * FT8_PERIOD_MS);
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.count(mark, X::SetSplit), 1);
    // One setting on this link: the RadioMode with the width, then once more without one
    // ('CL-044-09'), and no setting after it.
    let widths: Vec<_> = w.exchanges(mark).iter().filter_map(width_of).collect();
    assert_eq!(widths, [Some(RADIO_PASSBAND_HZ), None]);
    assert_eq!(w.halt_causes(mark), []);
    assert_eq!(w.not_ready(), []);
}

// Proves: TC-044-009-E
#[test]
fn the_other_values_are_read_once_in_each_period_of_the_operating_mode() {
    let periods = 6;
    for (mode, period_ms) in [(OperatingMode::Ft8, 15_000), (OperatingMode::Ft4, 7500)] {
        let mut setup = Setup::cat();
        setup.operating_mode = mode;
        let mut w = World::linked(setup);
        let mark = w.mark();
        w.run_ms(periods * period_ms);
        for read in [X::ReadVox, X::ReadSplit] {
            let times = w.times_of(mark, read);
            let made = times.len() as i64;
            assert!(
                (periods - 1..=periods).contains(&made),
                "{mode:?} {times:?}"
            );
            let apart = times.windows(2).map(|t| t[1] - t[0]).min();
            assert!(apart >= Some(period_ms), "{mode:?} {times:?}");
        }
    }
}

// Factor: trigger=differenceRead
// Proves: TC-044-009-E
#[test]
fn a_difference_that_arose_while_keyed_is_set_back_after_the_release() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    w.nothing_to_send(A);
    let mark = w.mark();
    w.radio.set(|r| r.radio_mode = LSB);
    // The radio takes a command at the end of its exchange, not at its begin: wait for the radio.
    w.until("the radio mode set back", 20_000, |w| {
        w.radio.state.borrow().radio_mode == USB_DATA
    });
    let course = w.kinds_of(mark, &[X::Release, X::SetRadioMode]);
    assert_eq!(course, [X::Release, X::SetRadioMode]);
    let set = set_radio_mode(USB_DATA, Some(RADIO_PASSBAND_HZ));
    assert!(w.exchanges(mark).contains(&set));
}

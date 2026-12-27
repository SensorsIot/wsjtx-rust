//! TC-009-008: the band of a station, taken up at the shack's start, chosen and held ('CL-008-11').

mod common;

use common::radio::{kind, range, Does, Radio, LSB, USB_DATA, X};
use common::{
    level, power, working_frequency, Setup, World, A, DIAL_20M_FT4, DIAL_20M_FT8,
    DIAL_20M_FT8_OTHER, DIAL_40M_FT8, DIAL_80M_FT8, FT8_PERIOD_MS,
};
use wsjt_rust_radiocontroller::{
    link_times, BandOffer, BandRefusal, ExchangeFailure, FrequencyRange, HamlibExchange,
    SliceLostAnswer, SliceTwinValues,
};
use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};
use wsjt_rust_settings::{builtin_operating_strategies, Activity, StationRecord, WorkingFrequency};
use wsjt_rust_transmit::TransmitterUse::ForMessage;

fn record(letter: &str, band: Option<&str>) -> StationRecord {
    StationRecord {
        station_letter: letter.into(),
        band: band.map(str::to_owned),
        operating_mode: Ft8,
        selected_strategy_name: builtin_operating_strategies::DEFAULT_NAME.into(),
        special_activity: Activity::None,
        qso_exchange: None,
        rx_offset_hz: None,
        tx_offset_hz: None,
        tx_power: None,
        propagation_mode: None,
    }
}

fn with_frequencies(frequencies: Vec<WorkingFrequency>) -> Setup {
    Setup::cat().with(|s| s.working_frequencies = frequencies)
}

/// A radio of these properties, linked.
#[track_caller]
fn linked_to(setup: Setup, radio: impl FnOnce(&mut Radio)) -> World {
    let mut w = World::new(setup);
    w.radio.set(radio);
    w.link();
    w
}

#[track_caller]
fn has(w: &World, band: Option<&str>, dial_hz: Option<f64>) {
    let slice = w.slice(A);
    assert_eq!(slice.band.as_deref(), band);
    assert_eq!(slice.desired_dial_frequency_hz, dial_hz);
}

#[track_caller]
fn dial_becomes(w: &mut World, dial_hz: f64) {
    w.until("the dial at the radio", 20_000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(dial_hz)
    });
    assert_eq!(w.radio.state.borrow().dial_hz, dial_hz);
}

fn offers(w: &World) -> Vec<BandOffer> {
    w.slice(A).band_offers
}

/// An offer inside the radio's ranges that is not the desired one.
fn offer(band: &str, dial_hz: f64) -> BandOffer {
    BandOffer {
        band: band.into(),
        dial_frequency_hz: dial_hz as i64,
        outside_radio: false,
        desired: false,
    }
}

fn outside(offer: BandOffer) -> BandOffer {
    BandOffer {
        outside_radio: true,
        ..offer
    }
}

fn desired(offer: BandOffer) -> BandOffer {
    BandOffer {
        desired: true,
        ..offer
    }
}

/// Two working frequencies of FT8 on 20 m, the one marked preferred the later, and two on 40 m.
fn two_on_a_band() -> Vec<WorkingFrequency> {
    vec![
        working_frequency(Ft8, "20m", DIAL_20M_FT8_OTHER),
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft4, "20m", DIAL_20M_FT4),
        working_frequency(Ft8, "40m", DIAL_40M_FT8_UNMARKED),
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
    ]
}

/// A radio linked to a station that chose the other working frequency of 20 m.
#[track_caller]
fn on_the_other_of_20_m(setup: Setup) -> World {
    let mut w = World::linked(setup.with(|s| s.working_frequencies = two_on_a_band()));
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
    w.until("the frequency chosen at the radio", 20_000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_20M_FT8_OTHER)
    });
    w
}

// Proves: TC-009-008-P
#[test]
fn a_band_chosen_is_the_stations_at_once_and_the_radio_follows() {
    let mut w = World::linked(Setup::cat());
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    assert_eq!(w.slice(A).band_refusal, None);
    dial_becomes(&mut w, DIAL_40M_FT8);
}

// Factor: source=kept
// Proves: TC-009-008-P
#[test]
fn the_band_of_the_stations_record_is_taken_up() {
    let records = vec![record("B", Some("80m")), record("A", Some("40m"))];
    let mut w = World::new(Setup::cat().with(|s| s.station_records = records));
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    w.link();
    dial_becomes(&mut w, DIAL_40M_FT8);
}

// Factor: source=noRecord
// Proves: TC-009-008-P
#[test]
fn without_a_record_the_band_is_20_m() {
    let frequencies = vec![
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
    ];
    let w = World::new(with_frequencies(frequencies));
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
}

// Factor: source=keptWithoutFrequency
// Proves: TC-009-008-P
#[test]
fn a_kept_band_without_a_frequency_gives_the_first_band_offered() {
    let frequencies = vec![
        working_frequency(Ft4, "20m", DIAL_20M_FT4),
        working_frequency(Ft8, "80m", DIAL_80M_FT8),
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
    ];
    for records in [vec![record("A", Some("6m"))], Vec::new()] {
        let setup = with_frequencies(frequencies.clone());
        let w = World::new(setup.with(|s| s.station_records = records));
        has(&w, Some("80m"), Some(DIAL_80M_FT8));
    }
}

// Factor: source=noneOffered
// Proves: TC-009-008-P
#[test]
fn while_no_band_is_offered_the_station_has_none() {
    let frequencies = vec![working_frequency(Ft4, "20m", DIAL_20M_FT4)];
    let w = World::new(with_frequencies(frequencies));
    has(&w, None, None);
    assert_eq!(offers(&w), []);
}

/// WSJT-X's default_frequency_list (models/FrequencyList.cpp at the behaviour baseline) has two
/// rows of FT8 on 40 m: 7 056 000 (DXpedition), not marked preferred, before 7 074 000
/// (DIAL_40M_FT8), marked preferred.
const DIAL_40M_FT8_UNMARKED: f64 = 7_056_000.0;
/// A dial of FT8 on 40 m that no row of default_frequency_list has.
const DIAL_40M_FT8_OWN: f64 = 7_080_000.0;
/// A dial outside every band of ADIF 3.1.8 (40 m ends at 7.3 MHz, 30 m begins at 10.1 MHz), that
/// the IC-7300 of the tests receives.
const DIAL_OUTSIDE_BANDS: f64 = 7_400_000.0;

// Factor: dialRow=preferredLater
// Proves: TC-009-008-P
#[test]
fn the_working_frequency_marked_preferred_is_the_dial_of_its_band() {
    let frequencies = vec![
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft8, "40m", DIAL_40M_FT8_UNMARKED),
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
    ];
    let mut w = World::linked(with_frequencies(frequencies));
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    dial_becomes(&mut w, DIAL_40M_FT8);
}

// Factor: dialRow=nonePreferred
// Proves: TC-009-008-P
#[test]
fn without_a_frequency_marked_preferred_the_first_is_the_dial_of_its_band() {
    let frequencies = vec![
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft8, "40m", DIAL_40M_FT8_OWN),
        working_frequency(Ft8, "40m", DIAL_40M_FT8_UNMARKED),
    ];
    let mut w = World::linked(with_frequencies(frequencies));
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8_OWN));
    dial_becomes(&mut w, DIAL_40M_FT8_OWN);
}

/// The dial is turned away to the band's own dial frequency, the one a twin that forgets the choice
/// would keep.
// Factor: dialRow=otherChosen
// Proves: TC-009-008-P
#[test]
fn another_frequency_chosen_is_set_at_the_radio_and_a_dial_turned_away_is_set_back() {
    let mut w = World::linked(with_frequencies(two_on_a_band()));
    let of_20_m = [offer("20m", DIAL_20M_FT8), offer("20m", DIAL_20M_FT8_OTHER)];
    let (own, other) = (
        offer("40m", DIAL_40M_FT8),
        offer("40m", DIAL_40M_FT8_UNMARKED),
    );
    w.choose_frequency(A, "40m", DIAL_40M_FT8_UNMARKED);
    has(&w, Some("40m"), Some(DIAL_40M_FT8_UNMARKED));
    assert_eq!(w.slice(A).band_refusal, None);
    let expected = [&of_20_m[..], &[own, desired(other)][..]].concat();
    assert_eq!(offers(&w), expected, "at once");
    dial_becomes(&mut w, DIAL_40M_FT8_UNMARKED);
    // The setting ends with its last readback; a dial turned before that is one the radio reports
    // with another value ('CL-044-10').
    w.run_ms(2 * link_times::POLL_MS);
    assert!(!w.slice(A).value_not_set_back);
    let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
    set_back(&mut w, mark, &before);
    has(&w, Some("40m"), Some(DIAL_40M_FT8_UNMARKED));
}

/// The StationRecord itself is the station's (WsjtRustShack): it is updated at a change of the
/// band the slice twin gives. Here the band stays, and nothing goes to the settings.
// Factor: dialRow=otherChosen
// Proves: TC-009-008-N
#[test]
fn a_second_frequency_of_the_band_changes_nothing_kept_per_band() {
    let setup = with_frequencies(two_on_a_band()).with(|s| {
        s.kept_tx_powers = vec![power("20m", 50)];
        s.kept_audio_drives = vec![level("20m", -17)];
    });
    let mut w = World::linked(setup);
    w.until("the output power of 20 m", 2 * FT8_PERIOD_MS, |w| {
        w.radio.state.borrow().output_power == 0.5
    });
    let kept = |w: &World| (w.twin().audio_drives, w.twin().tx_powers);
    let (mark, before) = (w.mark(), kept(&w));
    assert!(before.0.contains(&level("20m", -17)), "{before:?}");
    assert!(before.1.contains(&power("20m", 50)), "{before:?}");
    w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
    dial_becomes(&mut w, DIAL_20M_FT8_OTHER);
    w.run_ms(2 * FT8_PERIOD_MS);
    assert_eq!(kept(&w), before);
    assert_eq!(w.radio.state.borrow().output_power, 0.5);
    assert_eq!(w.count(mark, X::SetOutputPower), 0);
    assert_eq!(w.saved(mark), [], "nothing for the settings");
    // The band chosen alone is the choice of its own dial frequency.
    w.choose_band(A, "20m");
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
}

// Factor: dialRow=otherChosen
// Proves: TC-009-008-P
#[test]
fn a_frequency_chosen_stays_when_the_slice_is_gone_and_attached_again() {
    let mut w = on_the_other_of_20_m(Setup::flex(1));
    w.flex.slice_goes('A');
    w.until("the slice lost", 1000, |w| w.rc.slices_lost() == [A]);
    let open_new = true;
    w.rc.slice_lost_answer(SliceLostAnswer {
        letter: A,
        open_new,
    });
    w.pump();
    w.until("the slice attached and live", 60_000, |w| {
        w.rc.attached_letters() == [A] && w.slice(A).slice_live
    });
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
    w.run_ms(1000);
    let dial_hz = w.flex.slice('A').map(|s| s.dial_hz);
    assert_eq!(dial_hz, Some(DIAL_20M_FT8_OTHER));
}

/// The dial of the radio is turned while no link is there.
// Factor: dialRow=otherChosen
// Proves: TC-009-008-P
#[test]
fn a_frequency_chosen_stays_when_the_link_comes_back() {
    let mut w = on_the_other_of_20_m(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link missing", 5000, |w| {
        w.rc.link_closed() && w.rc.retry_after_ms().is_some()
    });
    w.radio.set(|r| r.dial_hz = DIAL_20M_FT8);
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
    w.until("the frequency chosen at the radio again", 60_000, |w| {
        w.radio.state.borrow().dial_hz == DIAL_20M_FT8_OTHER
    });
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
}

/// What the station has before the dial is turned at the radio: its band, its desired dial
/// frequency and bandRefusal.
type Held = (Option<String>, Option<f64>, Option<BandRefusal>);

fn held(w: &World) -> Held {
    let slice = w.slice(A);
    (
        slice.band,
        slice.desired_dial_frequency_hz,
        slice.band_refusal,
    )
}

/// The dial is turned at the radio to a dial of another band, or of none.
fn dial_turned(w: &mut World, dial_hz: f64) -> (usize, Held) {
    let before = held(w);
    assert_ne!(before.1, Some(dial_hz), "the dial turned differs");
    let mark = w.mark();
    w.radio.set(|r| r.dial_hz = dial_hz);
    (mark, before)
}

/// The dial turned at the radio is read and set back to desiredDialFrequency, once, with no fault;
/// the band, desiredDialFrequency and bandRefusal stay as they were all the while.
#[track_caller]
fn set_back(w: &mut World, mark: usize, before: &Held) {
    let desired = before.1.expect("a desired dial");
    w.until("the dial set back", 20_000, |w| {
        assert_eq!(&held(w), before, "the band, its dial and bandRefusal stay");
        w.count(mark, X::SetFrequency) > 0 && w.radio.state.borrow().dial_hz == desired
    });
    let course = w.kinds_of(mark, &[X::ReadFrequency, X::SetFrequency]);
    assert_eq!(
        course.first(),
        Some(&X::ReadFrequency),
        "read, then set back"
    );
    w.run_ms(2 * link_times::POLL_MS);
    assert_eq!(&held(w), before);
    let sets: Vec<_> = w
        .exchanges(mark)
        .into_iter()
        .filter(|e| kind(e) == X::SetFrequency)
        .collect();
    assert_eq!(
        sets,
        [HamlibExchange::SetFrequency(desired)],
        "set back once"
    );
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(desired));
    assert!(!w.slice(A).value_not_set_back);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: source=dialSetBack
// Proves: TC-009-008-P
#[test]
fn a_dial_turned_at_the_radio_while_auto_is_on_and_the_qso_active_is_set_back() {
    let mut w = World::linked(Setup::cat());
    w.station_changes(A, |s| {
        s.auto_on = true;
        s.qso_active = true;
    });
    let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
    assert_eq!(before, (Some("20m".into()), Some(DIAL_20M_FT8), None));
    set_back(&mut w, mark, &before);
}

// Factor: source=dialSetBack
// Proves: TC-009-008-P
#[test]
fn a_dial_turned_at_the_radio_is_set_back_whatever_the_station_does() {
    let doing: [fn(&mut wsjt_rust_radiocontroller::StationValues); 3] =
        [|_| (), |s| s.auto_on = true, |s| s.qso_active = true];
    for change in doing {
        let mut w = World::linked(Setup::cat());
        w.station_changes(A, change);
        let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
        set_back(&mut w, mark, &before);
    }
}

// Factor: source=dialSetBack
// Proves: TC-009-008-P
#[test]
fn a_dial_turned_at_the_radio_leaves_the_band_refusal_and_the_radio_mode_is_set_back_too() {
    let mut w = World::linked(Setup::cat());
    w.choose_band(A, NO_FREQUENCY);
    assert_eq!(
        w.slice(A).band_refusal,
        Some(BandRefusal::NoWorkingFrequency)
    );
    let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
    w.radio.set(|r| r.radio_mode = LSB);
    set_back(&mut w, mark, &before);
    assert_eq!(w.radio.state.borrow().radio_mode, USB_DATA);
    assert_eq!(w.count(mark, X::SetRadioMode), 1);
}

// Factor: source=dialSetBack
// Proves: TC-009-008-N
#[test]
fn the_transmitter_keeps_the_band_of_the_station_when_the_dial_is_turned_at_the_radio() {
    let mut w = World::linked(Setup::cat().with(|s| {
        s.kept_tx_powers = vec![power("20m", 50), power("40m", 20)];
    }));
    w.until("the output power of 20 m", 2 * FT8_PERIOD_MS, |w| {
        w.radio.state.borrow().output_power == 0.5
    });
    let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
    set_back(&mut w, mark, &before);
    w.run_ms(2 * FT8_PERIOD_MS);
    assert_eq!(w.radio.state.borrow().output_power, 0.5);
    assert_eq!(
        w.count(mark, X::SetOutputPower),
        0,
        "the power of 40 m never set"
    );
}

// Factor: source=dialSetBack
// Proves: TC-009-008-E
#[test]
fn a_dial_turned_while_keyed_is_set_back_after_the_release() {
    let mut w = World::linked(Setup::cat());
    w.on_the_air(A);
    w.nothing_to_send(A);
    let (mark, before) = dial_turned(&mut w, DIAL_40M_FT8);
    while w.count(mark, X::Release) == 0 {
        assert_eq!(held(&w), before);
        assert!(w.clock.passed_ms() < 1_100_000, "a release");
        w.step();
    }
    set_back(&mut w, mark, &before);
    let course = w.kinds_of(mark, &[X::Release, X::ReadFrequency, X::SetFrequency]);
    assert_eq!(
        course.first(),
        Some(&X::Release),
        "nothing read or set while keyed"
    );
}

// Factor: source=dialSetBack
// Proves: TC-009-008-P
#[test]
fn a_dial_turned_at_the_radio_outside_every_band_is_set_back() {
    let mut w = World::linked(Setup::cat());
    let (mark, before) = dial_turned(&mut w, DIAL_OUTSIDE_BANDS);
    set_back(&mut w, mark, &before);
}

// Factor: trigger=operatingModeChanged
// Proves: TC-009-008-P
#[test]
fn another_operating_mode_moves_the_dial_on_the_band() {
    let mut w = World::linked(Setup::cat());
    w.station_changes(A, |s| s.operating_mode = Ft4);
    has(&w, Some("20m"), Some(DIAL_20M_FT4));
    assert_eq!(offers(&w), [desired(offer("20m", DIAL_20M_FT4))]);
    dial_becomes(&mut w, DIAL_20M_FT4);
}

/// The frequency chosen is a working frequency of the new OperatingMode too, and still the dial
/// goes to the band's own.
// Factor: dialRow=otherChosen, trigger=operatingModeChanged
// Proves: TC-009-008-P
#[test]
fn another_operating_mode_after_a_frequency_chosen_takes_the_dial_of_the_band() {
    let mut frequencies = two_on_a_band();
    frequencies.push(working_frequency(Ft4, "20m", DIAL_20M_FT8_OTHER));
    let mut w = World::linked(with_frequencies(frequencies));
    w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
    w.station_changes(A, |s| s.operating_mode = Ft4);
    has(&w, Some("20m"), Some(DIAL_20M_FT4));
    dial_becomes(&mut w, DIAL_20M_FT4);
    w.station_changes(A, |s| s.operating_mode = Ft8);
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    dial_becomes(&mut w, DIAL_20M_FT8);
}

// Factor: source=kept, dialRow=otherChosen
// Proves: TC-009-008-N
#[test]
fn a_frequency_chosen_is_not_kept_over_a_new_start() {
    let before = on_the_other_of_20_m(Setup::cat());
    let kept = record("A", before.slice(A).band.as_deref());
    let setup = with_frequencies(two_on_a_band());
    let w = World::new(setup.with(|s| s.station_records = vec![kept]));
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
}

// Factor: trigger=operatingModeChanged
// Proves: TC-009-008-N
#[test]
fn without_a_frequency_of_the_new_mode_the_dial_stays() {
    let mut w = World::linked(Setup::cat());
    w.choose_band(A, "40m");
    w.station_changes(A, |s| s.operating_mode = Ft4);
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    assert_eq!(
        offers(&w),
        [offer("20m", DIAL_20M_FT4)],
        "none of them is desired"
    );
}

// Factor: trigger=workingFrequenciesEdited
// Proves: TC-009-008-P
#[test]
fn an_edit_of_the_working_frequencies_counts_at_the_next_choice() {
    let mut w = World::linked(Setup::cat());
    let edited = DIAL_20M_FT8 + 16_000.0;
    let frequencies = vec![
        working_frequency(Ft8, "80m", DIAL_80M_FT8),
        working_frequency(Ft8, "20m", edited),
    ];
    w.change(|s| s.working_frequencies = frequencies);
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    assert_eq!(
        offers(&w),
        [offer("80m", DIAL_80M_FT8), offer("20m", edited)],
        "none is desired until the next choice"
    );
    let mark = w.mark();
    w.run_ms(2000);
    assert_eq!(w.count(mark, X::SetFrequency), 0);
    w.choose_band(A, "20m");
    has(&w, Some("20m"), Some(edited));
    assert_eq!(
        offers(&w),
        [offer("80m", DIAL_80M_FT8), desired(offer("20m", edited))]
    );
    dial_becomes(&mut w, edited);
}

// Factor: dialRow=otherChosen, trigger=workingFrequenciesEdited
// Proves: TC-009-008-E
#[test]
fn no_offer_is_desired_once_an_edit_removes_the_frequency_chosen() {
    let mut w = on_the_other_of_20_m(Setup::cat());
    let chosen = DIAL_20M_FT8_OTHER as i64;
    w.change(|s| {
        s.working_frequencies
            .retain(|f| f.dial_frequency_hz != chosen);
    });
    has(&w, Some("20m"), Some(DIAL_20M_FT8_OTHER));
    let of_40_m = [
        offer("40m", DIAL_40M_FT8),
        offer("40m", DIAL_40M_FT8_UNMARKED),
    ];
    let left = |own: BandOffer| [vec![own], of_40_m.to_vec()].concat();
    assert_eq!(offers(&w), left(offer("20m", DIAL_20M_FT8)));
    // The removed frequency is refused as no working frequency, and the band can be chosen.
    w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
    let refusal = w.slice(A).band_refusal;
    assert_eq!(refusal, Some(BandRefusal::NoWorkingFrequency));
    w.choose_band(A, "20m");
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    assert_eq!(offers(&w), left(desired(offer("20m", DIAL_20M_FT8))));
}

// Factor: chosenAt=linkMissing
// Proves: TC-009-008-P
#[test]
fn a_band_chosen_without_a_link_is_set_when_the_link_is_back() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.until("the link missing", 5000, |w| {
        w.rc.link_closed() && w.rc.retry_after_ms().is_some()
    });
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    assert_eq!(w.slice(A).band_refusal, None);
    dial_becomes(&mut w, DIAL_40M_FT8);
}

/// Why a choice is refused: what the station does, and the band, or the working frequency of it, it
/// asks for.
#[derive(Debug, Clone, Copy)]
struct Asked {
    auto_on: bool,
    qso_active: bool,
    on_air: bool,
    band: &'static str,
    dial_hz: Option<f64>,
}

const FREE: Asked = Asked {
    auto_on: false,
    qso_active: false,
    on_air: false,
    band: "40m",
    dial_hz: None,
};
const NO_FREQUENCY: &str = "6m";
/// The IC-7300 of the tests neither receives nor transmits there.
const OUTSIDE: &str = "2m";

#[track_caller]
fn is_refused(asked: Asked, refusal: BandRefusal) {
    let other = working_frequency(Ft8, "20m", DIAL_20M_FT8_OTHER);
    let setup = Setup::cat().with(|s| s.working_frequencies.push(other));
    let mut w = World::linked(setup.direct());
    if asked.on_air {
        w.keyed_for(A, ForMessage);
    }
    if asked.auto_on {
        w.station_changes(A, |s| s.auto_on = true);
    }
    if asked.qso_active {
        w.station_changes(A, |s| s.qso_active = true);
    }
    w.choose(A, asked.band, asked.dial_hz);
    assert_eq!(w.slice(A).band_refusal, Some(refusal), "{asked:?}");
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    let mark = w.mark();
    w.run_ms(1000);
    assert_eq!(w.count(mark, X::SetFrequency), 0, "{asked:?}");
}

/// A refusal alone, and with each one that comes after it.
#[track_caller]
fn refuses_before(asked: Asked, refusal: BandRefusal, later: &[Asked]) {
    is_refused(asked, refusal);
    for other in later {
        let band = if other.band == FREE.band {
            asked.band
        } else {
            other.band
        };
        let both = Asked {
            auto_on: asked.auto_on || other.auto_on,
            qso_active: asked.qso_active || other.qso_active,
            on_air: asked.on_air || other.on_air,
            band,
            dial_hz: None,
        };
        is_refused(both, refusal);
    }
}

const QSO_ACTIVE: Asked = Asked {
    qso_active: true,
    ..FREE
};
const ON_AIR: Asked = Asked {
    on_air: true,
    ..FREE
};
const WITHOUT_FREQUENCY: Asked = Asked {
    band: NO_FREQUENCY,
    ..FREE
};
const OUTSIDE_RADIO: Asked = Asked {
    band: OUTSIDE,
    ..FREE
};

const AUTO_ON: Asked = Asked {
    auto_on: true,
    ..FREE
};

// Factor: refusal=autoOn
// Proves: TC-009-008-N
#[test]
fn a_choice_is_refused_while_auto_is_on_before_every_other_refusal() {
    let later = [QSO_ACTIVE, ON_AIR, WITHOUT_FREQUENCY, OUTSIDE_RADIO];
    refuses_before(AUTO_ON, BandRefusal::AutoOn, &later);
}

/// The choice of the other working frequency of the band the station has, and of one that is none.
#[track_caller]
fn refuses_a_frequency_of_the_own_band(asked: Asked, refusal: BandRefusal) {
    for dial_hz in [DIAL_20M_FT8_OTHER, DIAL_20M_FT8_OTHER + 1.0] {
        let named = Asked {
            band: "20m",
            dial_hz: Some(dial_hz),
            ..asked
        };
        is_refused(named, refusal);
    }
}

// Factor: dialRow=otherChosen, refusal=autoOn
// Proves: TC-009-008-N
#[test]
fn a_frequency_of_the_own_band_is_refused_while_auto_is_on() {
    refuses_a_frequency_of_the_own_band(AUTO_ON, BandRefusal::AutoOn);
}

// Factor: dialRow=otherChosen, refusal=qsoActive
// Proves: TC-009-008-N
#[test]
fn a_frequency_of_the_own_band_is_refused_while_the_qso_is_active() {
    refuses_a_frequency_of_the_own_band(QSO_ACTIVE, BandRefusal::QsoActive);
}

// Factor: dialRow=otherChosen, refusal=onAir
// Proves: TC-009-008-N
#[test]
fn a_frequency_of_the_own_band_is_refused_while_the_radio_is_keyed() {
    refuses_a_frequency_of_the_own_band(ON_AIR, BandRefusal::OnAir);
}

// Factor: refusal=qsoActive
// Proves: TC-009-008-N
#[test]
fn a_choice_is_refused_while_the_qso_is_active_before_the_later_refusals() {
    let later = [ON_AIR, WITHOUT_FREQUENCY, OUTSIDE_RADIO];
    refuses_before(QSO_ACTIVE, BandRefusal::QsoActive, &later);
}

// Factor: refusal=onAir
// Proves: TC-009-008-N
#[test]
fn a_choice_is_refused_while_the_radio_is_keyed_before_the_later_refusals() {
    let later = [WITHOUT_FREQUENCY, OUTSIDE_RADIO];
    refuses_before(ON_AIR, BandRefusal::OnAir, &later);
}

// Factor: refusal=onAirBeforeKey
// Proves: TC-009-008-N
#[test]
fn a_choice_is_refused_from_the_request_taken_before_the_key_goes_out() {
    let mut w = World::linked(Setup::cat().direct());
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(300));
    w.until("the reading in work", 2000, |w| {
        w.radio.in_work(X::ReadFrequency)
    });
    let mark = w.mark();
    w.request(A, ForMessage);
    w.run_ms(50);
    assert_eq!(w.count(mark, X::Key), 0, "the key has not gone out");
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band_refusal, Some(BandRefusal::OnAir));
    has(&w, Some("20m"), Some(DIAL_20M_FT8));
    assert_eq!(w.count(mark, X::Key), 0);
}

// Factor: refusal=noWorkingFrequency
// Proves: TC-009-008-N
#[test]
fn a_band_without_a_working_frequency_is_refused() {
    is_refused(WITHOUT_FREQUENCY, BandRefusal::NoWorkingFrequency);
}

/// The choice is refused so, and nothing changes but bandRefusal, neither then nor at the radio.
#[track_caller]
fn changes_only_the_refusal(w: &mut World, band: &str, dial_hz: Option<f64>, refusal: BandRefusal) {
    let before = w.slice(A);
    let mark = w.mark();
    w.choose(A, band, dial_hz);
    let expected = SliceTwinValues {
        band_refusal: Some(refusal),
        ..before
    };
    assert_eq!(w.slice(A), expected, "{band} {dial_hz:?}");
    w.run_ms(1000);
    assert_eq!(w.slice(A), expected, "{band} {dial_hz:?}");
    assert_eq!(w.count(mark, X::SetFrequency), 0, "{band} {dial_hz:?}");
}

// Factor: dialRow=otherChosen, refusal=noWorkingFrequency
// Proves: TC-009-008-N, TC-009-008-E
#[test]
fn a_frequency_that_is_none_of_the_band_and_mode_is_refused() {
    let rows = [
        (
            "20m",
            DIAL_20M_FT8 - 1.0,
            "one Hz below a working frequency",
        ),
        ("20m", DIAL_20M_FT8 + 1.0, "one Hz above it"),
        ("20m", DIAL_40M_FT8, "one of another band"),
        (
            "40m",
            DIAL_20M_FT8,
            "one of the station's band, for another",
        ),
        ("20m", DIAL_20M_FT4, "one of the other OperatingMode"),
        (NO_FREQUENCY, DIAL_20M_FT8, "a band without any"),
    ];
    for (band, dial_hz, what) in rows {
        eprintln!("{what}");
        let mut w = on_the_other_of_20_m(Setup::cat());
        let refusal = BandRefusal::NoWorkingFrequency;
        changes_only_the_refusal(&mut w, band, Some(dial_hz), refusal);
    }
}

/// A radio that transmits on 40 m only from `low_hz` to `high_hz`, and on all of 20 m.
#[track_caller]
fn transmits_on_40_m(low_hz: i64, high_hz: i64) -> World {
    linked_to(with_frequencies(two_on_a_band()), |r| {
        let on_20_m = range(14_000_000, 14_350_000);
        r.capabilities.tx_range_lists = [vec![range(low_hz, high_hz), on_20_m], Vec::new()];
    })
}

// Factor: dialRow=otherChosen, refusal=outsideRadio
// Proves: TC-009-008-N
#[test]
fn a_frequency_outside_the_radio_is_refused_though_the_dial_of_its_band_is_inside() {
    let mut w = transmits_on_40_m(7_060_000, 7_300_000);
    let outside = Some(DIAL_40M_FT8_UNMARKED);
    changes_only_the_refusal(&mut w, "40m", outside, BandRefusal::OutsideRadio);
    w.choose_frequency(A, "40m", DIAL_40M_FT8);
    assert_eq!(w.slice(A).band_refusal, None);
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
}

// Factor: dialRow=otherChosen, offered=outsideRadio
// Proves: TC-009-008-P
#[test]
fn a_frequency_inside_the_radio_is_taken_though_the_dial_of_its_band_is_outside() {
    let mut w = transmits_on_40_m(7_000_000, 7_060_000);
    let of_40_m = [
        outside(offer("40m", DIAL_40M_FT8)),
        offer("40m", DIAL_40M_FT8_UNMARKED),
    ];
    assert_eq!(offers(&w)[2..], of_40_m);
    changes_only_the_refusal(&mut w, "40m", None, BandRefusal::OutsideRadio);
    w.choose_frequency(A, "40m", DIAL_40M_FT8_UNMARKED);
    assert_eq!(w.slice(A).band_refusal, None);
    has(&w, Some("40m"), Some(DIAL_40M_FT8_UNMARKED));
    dial_becomes(&mut w, DIAL_40M_FT8_UNMARKED);
}

// Factor: refusal=outsideRadio
// Proves: TC-009-008-N
#[test]
fn a_band_outside_the_radio_is_refused_and_the_next_choice_tells_its_own_end() {
    is_refused(OUTSIDE_RADIO, BandRefusal::OutsideRadio);
    let mut w = World::linked(Setup::cat());
    w.choose_band(A, OUTSIDE);
    w.choose_band(A, NO_FREQUENCY);
    let refusal = w.slice(A).band_refusal;
    assert_eq!(refusal, Some(BandRefusal::NoWorkingFrequency));
    w.choose_band(A, "40m");
    assert_eq!(w.slice(A).band_refusal, None);
}

// Factor: offered=outsideRadio
// Proves: TC-009-008-P
#[test]
fn the_offers_of_a_band_stand_together_in_the_order_of_its_first_frequency() {
    let frequencies = vec![
        working_frequency(Ft8, "2m", 144_174_000.0),
        working_frequency(Ft4, "15m", 21_140_000.0),
        working_frequency(Ft8, "40m", DIAL_40M_FT8),
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft8, "40m", DIAL_40M_FT8 + 2000.0),
        working_frequency(Ft8, "17m", 18_100_000.0),
    ];
    let mut w = World::linked(with_frequencies(frequencies));
    assert_eq!(
        offers(&w),
        [
            outside(offer("2m", 144_174_000.0)),
            offer("40m", DIAL_40M_FT8),
            offer("40m", DIAL_40M_FT8 + 2000.0),
            desired(offer("20m", DIAL_20M_FT8)),
            outside(offer("17m", 18_100_000.0)),
        ]
    );
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
}

// Factor: dialRow=preferredLater, offered=severalOffers
// Proves: TC-009-008-P
#[test]
fn of_two_offers_the_preferred_stands_first_and_each_is_judged_by_its_own_frequency() {
    let mut w = transmits_on_40_m(7_060_000, 7_300_000);
    w.choose_band(A, "40m");
    has(&w, Some("40m"), Some(DIAL_40M_FT8));
    assert_eq!(
        offers(&w),
        [
            offer("20m", DIAL_20M_FT8),
            offer("20m", DIAL_20M_FT8_OTHER),
            desired(offer("40m", DIAL_40M_FT8)),
            outside(offer("40m", DIAL_40M_FT8_UNMARKED)),
        ]
    );
}

// Factor: dialRow=nonePreferred
// Proves: TC-009-008-E
#[test]
fn the_offers_of_a_band_after_its_first_keep_the_order_of_the_working_frequencies() {
    let frequencies = vec![
        working_frequency(Ft8, "20m", DIAL_20M_FT8 + 9000.0),
        working_frequency(Ft8, "20m", DIAL_20M_FT8 + 3000.0),
        working_frequency(Ft8, "20m", DIAL_20M_FT8),
        working_frequency(Ft8, "20m", DIAL_20M_FT8 + 6000.0),
    ];
    let w = World::linked(with_frequencies(frequencies));
    assert_eq!(
        offers(&w),
        [
            desired(offer("20m", DIAL_20M_FT8)),
            offer("20m", DIAL_20M_FT8 + 9000.0),
            offer("20m", DIAL_20M_FT8 + 3000.0),
            offer("20m", DIAL_20M_FT8 + 6000.0),
        ]
    );
}

// Factor: offered=noRanges
// Proves: TC-009-008-P
#[test]
fn a_radio_that_names_no_range_has_every_band() {
    let mut w = linked_to(Setup::cat(), |r| {
        r.capabilities.rx_range_lists = [Vec::new(), Vec::new()];
        r.capabilities.tx_range_lists = [Vec::new(), Vec::new()];
    });
    assert_eq!(w.rc.dial_range(), None);
    assert!(offers(&w).iter().all(|o| !o.outside_radio));
    w.choose_band(A, OUTSIDE);
    assert_eq!(w.slice(A).band_refusal, None);
    has(&w, Some(OUTSIDE), Some(144_174_000.0));
}

// Factor: offered=outsideRadio
// Proves: TC-009-008-E
#[test]
fn a_dial_frequency_at_the_end_of_a_range_is_inside() {
    const DIAL_HZ: i64 = 7_100_000;
    let wide = range(100_000, 60_000_000);
    let ends_at: [(FrequencyRange, bool); 4] = [
        (range(DIAL_HZ, DIAL_HZ + 1000), false),
        (range(DIAL_HZ + 1, DIAL_HZ + 1000), true),
        (range(DIAL_HZ - 1000, DIAL_HZ), false),
        (range(DIAL_HZ - 1000, DIAL_HZ - 1), true),
    ];
    for (ends, is_outside) in ends_at {
        for transmit in [false, true] {
            let frequencies = vec![working_frequency(Ft8, "40m", DIAL_HZ as f64)];
            let mut w = World::new(with_frequencies(frequencies));
            w.radio.set(|r| {
                let (rx, tx) = if transmit { (wide, ends) } else { (ends, wide) };
                r.capabilities.rx_range_lists = [vec![rx], Vec::new()];
                r.capabilities.tx_range_lists = [vec![tx], Vec::new()];
            });
            w.link();
            let offer = BandOffer {
                outside_radio: is_outside,
                ..desired(offer("40m", DIAL_HZ as f64))
            };
            assert_eq!(offers(&w), [offer], "{ends:?}");
        }
    }
}

// Factor: chosenAt=linkMissing refusal=outsideRadio
// Proves: TC-009-008-N
#[test]
fn the_ranges_of_the_radio_found_count_also_without_a_link() {
    let mut w = World::linked(Setup::cat());
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    w.radio.always(X::Open, port_failed);
    w.run_ms(5000);
    w.choose_band(A, OUTSIDE);
    let refusal = w.slice(A).band_refusal;
    assert_eq!(refusal, Some(BandRefusal::OutsideRadio));
}

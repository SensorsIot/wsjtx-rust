//! TC-044-026: the level of a band found with the Tune tone, and how the finding ended
//! ('CL-044-23').

mod common;

use common::radio::{Does, X};
use common::sound::Opens;
use common::{Event, Setup, World, A, B, IN};
use wsjt_rust_radiocontroller::{
    audio_drive, level_finding, level_monitor, AudioInputEvent, ExchangeFailure, HaltCause,
    LevelResult, LevelWarning, RadioControllerSettings, RadioNotReady,
};
use wsjt_rust_settings::{OperatingMode, StationLetter};
use wsjt_rust_transmit::TransmitterRefusal::{
    self, BandUnknown, FindingEnded, NotAutomatic, RadioNotReady as NotReady, SwrFaultLasts,
};
use wsjt_rust_transmit::TransmitterUse::ForLevelFinding;

const KEPT_DB: i64 = -10;
const START_DB: i64 = level_finding::START_DB;
const STEP_DB: i64 = audio_drive::STEP_DB;
const FAULT_SWR: f64 = level_finding::SWR_FAULT_X10 as f64 / 10.0;
/// The ALC limit, and the power target of a band at 100 % or without a power, on Hamlib's scale.
const ALC_LIMIT: f64 = level_monitor::ALC_LIMIT_PCT as f64 / 100.0;
const TARGET: f64 = level_monitor::TARGET_PCT as f64 / 100.0;
/// An output power below the target of every band in these tests.
const PO_LOW: f64 = 0.3;

/// A radio without ALC and with an output power below the target for now, without a power of
/// the band.
fn linked_without_power(change: impl FnOnce(&mut RadioControllerSettings)) -> World {
    let w = World::linked(Setup::cat().with(change).direct());
    w.radio.set(|r| (r.alc, r.po) = (Some(0.0), Some(PO_LOW)));
    w
}

/// As linked_without_power, with the band's output power at 100 %.
fn linked_with(change: impl FnOnce(&mut RadioControllerSettings)) -> World {
    let mut w = linked_without_power(change);
    w.set_power("20m", 100);
    w.run_ms(500);
    w
}

/// A radio without ALC and below the target for now, and the tone of a finding.
#[track_caller]
fn finding() -> World {
    let mut w = linked_with(|_| ());
    w.tone_for(A, ForLevelFinding);
    w
}

/// The finding has gone up so many steps from its start.
#[track_caller]
fn until_steps(w: &mut World, steps: i64) -> i64 {
    let at = START_DB + steps * STEP_DB;
    w.until("the steps", 30_000, |w| w.twin().tone_level == Some(at));
    at
}

fn power_not_reached(w: &World) -> bool {
    w.twin().warnings.contains(&LevelWarning::PowerNotReached)
}

/// The finding ends so, and the radio is released.
#[track_caller]
fn ends(w: &mut World, result: LevelResult) {
    w.until("the end of the finding", 30_000, |w| !w.twin().finding);
    assert_eq!(w.twin().result, Some(result));
    w.until_released();
    assert!(!w.radio.transmitting());
    assert_eq!(w.twin().tone_level, None);
}

/// The finding ended and no level was found.
#[track_caller]
fn finds_none(w: &mut World, result: LevelResult) {
    ends(w, result);
    assert_eq!(w.twin().common_audio_drive, KEPT_DB);
}

#[track_caller]
fn asked_is_refused(w: &mut World, reason: TransmitterRefusal) {
    let mark = w.mark();
    w.request(A, ForLevelFinding);
    w.until("the refusal", 10_000, |w| !w.refusals(mark, A).is_empty());
    assert_eq!(w.refusals(mark, A), [reason]);
    assert_eq!(w.count(mark, X::Key), 0);
    assert!(!w.twin().finding);
}

// Proves: TC-044-026-P
#[test]
fn the_level_that_reaches_the_target_below_the_alc_limit_is_found_and_set() {
    let mut w = linked_with(|_| ());
    let mark = w.mark();
    w.tone_for(A, ForLevelFinding);
    let started = w.clock.passed_ms();
    let twin = w.twin();
    assert_eq!(twin.tone_level, Some(START_DB));
    assert_eq!((twin.finding, twin.result), (true, None));
    let reached = until_steps(&mut w, 4);
    w.radio
        .set(|r| (r.alc, r.po) = (Some(ALC_LIMIT - 0.01), Some(TARGET)));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, reached);
    assert_eq!(w.refusals(mark, A), [FindingEnded]);
    assert_eq!(w.halt_causes(mark), []);
    assert!(!power_not_reached(&w));

    let reads = w.times_of(mark, X::ReadMeter);
    let begun: Vec<i64> = reads.iter().step_by(3).copied().collect();
    assert_eq!(begun.len(), 5, "one reading at each level");
    let settle = level_finding::SETTLE_MS;
    assert!((settle - 10..settle + 50).contains(&(begun[0] - started)));
    for pair in begun.windows(2) {
        let gap = pair[1] - pair[0];
        assert!((settle..settle + 100).contains(&gap), "{gap}");
    }
}

// Factor: alcCourse=targetNotReachedAtTop
// Proves: TC-044-026-P
#[test]
fn neither_the_target_nor_the_alc_limit_up_to_the_top_finds_the_top() {
    let mut w = finding();
    w.radio.set(|r| r.alc = Some(ALC_LIMIT));
    ends(&mut w, LevelResult::MaxWithoutAlc);
    assert_eq!(w.twin().common_audio_drive, audio_drive::LEVEL_MAX_DB);
    assert!(!power_not_reached(&w));
}

// Factor: alcCourse=alcAboveLimitFirst
// Proves: TC-044-026-P
#[test]
fn an_alc_above_the_limit_before_the_target_finds_one_step_below_and_warns() {
    let mut w = finding();
    let reached = until_steps(&mut w, 4);
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    assert_eq!(w.twin().common_audio_drive, reached - STEP_DB);
    assert!(power_not_reached(&w));

    w.radio.set(|r| r.alc = Some(0.0));
    w.run_ms(1000);
    assert!(power_not_reached(&w), "until the next finding starts");
    w.tone_for(A, ForLevelFinding);
    let twin = w.twin();
    assert_eq!((twin.finding, twin.result), (true, None));
    assert!(!power_not_reached(&w));
}

// Factor: alcCourse=alcAboveLimitFirst
// Proves: TC-044-026-E
#[test]
fn an_alc_at_the_limit_goes_on_and_one_above_it_ends_the_finding() {
    let mut w = finding();
    w.radio.set(|r| r.alc = Some(ALC_LIMIT));
    let at_limit = until_steps(&mut w, 2);
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    assert_eq!(w.twin().common_audio_drive, at_limit - STEP_DB);
}

// Factor: alcCourse=alcAboveLimitFirst
// Proves: TC-044-026-N
#[test]
fn an_alc_above_the_limit_goes_before_a_power_above_the_bands() {
    let mut w = linked_with(|_| ());
    w.set_power("20m", 50);
    w.run_ms(500);
    w.tone_for(A, ForLevelFinding);
    let reached = until_steps(&mut w, 2);
    w.radio
        .set(|r| (r.alc, r.po) = (Some(ALC_LIMIT + 0.01), Some(0.51)));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    assert_eq!(w.twin().common_audio_drive, reached - STEP_DB);
}

// Proves: TC-044-026-N
#[test]
fn power_not_reached_lasts_in_manual_and_ends_at_a_level_set() {
    let mut w = finding();
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    w.becomes_manual();
    assert_eq!(w.twin().result, Some(LevelResult::AlcBeforeTarget));
    assert!(power_not_reached(&w), "in both LevelModes");
    w.set_level("20m", -20);
    assert_eq!(w.twin().result, None);
    assert!(!power_not_reached(&w));
}

// Factor: alcCourse=poAboveBandPower
// Proves: TC-044-026-P
#[test]
fn a_power_above_the_bands_finds_one_step_below() {
    let mut w = linked_with(|_| ());
    w.set_power("20m", 50);
    w.run_ms(500);
    w.tone_for(A, ForLevelFinding);
    let reached = until_steps(&mut w, 3);
    w.radio.set(|r| r.po = Some(0.51));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, reached - STEP_DB);
    assert!(!power_not_reached(&w));
}

// Factor: alcCourse=poAboveBandPower
// Proves: TC-044-026-E
#[test]
fn at_the_bands_power_the_present_level_is_found_and_above_it_the_one_below() {
    for (po, below) in [(0.5, 0), (0.51, STEP_DB)] {
        let mut w = linked_with(|_| ());
        w.set_power("20m", 50);
        w.run_ms(500);
        w.tone_for(A, ForLevelFinding);
        let reached = until_steps(&mut w, 3);
        w.radio.set(|r| r.po = Some(po));
        ends(&mut w, LevelResult::LevelSet);
        assert_eq!(w.twin().common_audio_drive, reached - below, "{po}");
    }
}

// Proves: TC-044-026-E
#[test]
fn the_level_rises_below_the_target_and_stops_at_it() {
    let mut w = linked_with(|_| ());
    w.set_power("20m", 50);
    w.run_ms(500);
    let target = (50 * level_monitor::TARGET_PCT) as f64 / 10_000.0;
    w.tone_for(A, ForLevelFinding);
    w.radio.set(|r| r.po = Some(target - 0.01));
    let risen = until_steps(&mut w, 2);
    w.radio.set(|r| r.po = Some(target));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, risen);
}

// Proves: TC-044-026-N
#[test]
fn at_the_top_a_reached_target_goes_before_the_top() {
    let mut w = finding();
    let top = audio_drive::LEVEL_MAX_DB;
    w.until("the top", 30_000, |w| w.twin().tone_level == Some(top));
    w.radio.set(|r| r.po = Some(TARGET));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, top);
}

// Factor: powerEntry=false
// Proves: TC-044-026-P
#[test]
fn without_a_power_of_the_band_the_target_is_that_of_the_radios_maximum() {
    let mut w = linked_without_power(|_| ());
    assert_eq!(w.twin().tx_powers, []);
    w.tone_for(A, ForLevelFinding);
    w.radio.set(|r| r.po = Some(TARGET - 0.01));
    let risen = until_steps(&mut w, 2);
    w.radio.set(|r| r.po = Some(TARGET));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, risen);
}

// Factor: alcCourse=alcValueAbsent
// Proves: TC-044-026-P
#[test]
fn a_radio_without_an_alc_value_ends_the_finding() {
    let mut w = linked_with(|_| ());
    w.radio.set(|r| r.alc = None);
    let mark = w.mark();
    w.tone_for(A, ForLevelFinding);
    finds_none(&mut w, LevelResult::NoAlc);
    assert_eq!(w.refusals(mark, A), [FindingEnded]);
}

// Factor: alcCourse=swrAtFault
// Proves: TC-044-026-P
#[test]
fn a_fault_level_swr_ends_the_finding_and_halts() {
    let mut w = finding();
    w.radio.set(|r| r.swr = Some(FAULT_SWR));
    let mark = w.mark();
    finds_none(&mut w, LevelResult::HighSwr);
    assert_eq!(w.halt_causes(mark), [HaltCause::SwrFault]);
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
    assert!(w.twin().warnings.contains(&LevelWarning::SwrFault));
}

// Factor: alcCourse=readingFails
// Proves: TC-044-026-P
#[test]
fn a_reading_that_fails_ends_the_finding() {
    let mut w = finding();
    w.radio.once(X::ReadMeter, Does::NoAnswer);
    let mark = w.mark();
    finds_none(&mut w, LevelResult::MetersNotRead);
    assert_eq!(w.refusals(mark, A), [FindingEnded]);
}

// Factor: bandChange=bandChangedAfterEnd
// Proves: TC-044-026-P
#[test]
fn a_band_changed_after_the_end_leaves_the_result() {
    let mut w = finding();
    w.radio.set(|r| r.po = Some(TARGET));
    ends(&mut w, LevelResult::LevelSet);
    w.choose_band(A, "40m");
    w.run_ms(1000);
    assert_eq!(w.slice(A).band.as_deref(), Some("40m"));
    assert_eq!(w.twin().result, Some(LevelResult::LevelSet));
}

// Proves: TC-044-026-N
#[test]
fn a_finding_goes_on_to_its_level_when_the_input_goes_missing() {
    let mut w = finding();
    let mark = w.mark();
    until_steps(&mut w, 2);
    w.input.opens(IN, Opens::Missing);
    w.input.gives(AudioInputEvent::Missing);
    let reached = until_steps(&mut w, 4);
    assert_eq!(w.not_ready(), [RadioNotReady::AudioInputMissing]);
    assert_eq!(w.refusals(mark, A), []);
    w.radio.set(|r| r.po = Some(TARGET));
    ends(&mut w, LevelResult::LevelSet);
    assert_eq!(w.twin().common_audio_drive, reached);
    assert_eq!(w.refusals(mark, A), [FindingEnded]);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: toneEnded=endedByHalt
// Proves: TC-044-026-P
#[test]
fn a_halt_interrupts_the_finding() {
    let mut w = finding();
    let mark = w.mark();
    w.halt_transmitter();
    finds_none(&mut w, LevelResult::Interrupted);
    assert_eq!(w.refusals(mark, A), [NotReady]);
}

// Factor: toneEnded=endedByHalt
// Proves: TC-044-026-N
#[test]
fn every_other_end_of_its_tone_interrupts_the_finding() {
    let mut w = finding();
    w.tone_off(A);
    finds_none(&mut w, LevelResult::Interrupted);

    let mut w = linked_with(|_| ());
    let refused = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::ReadVox, refused);
    w.request(A, ForLevelFinding);
    w.run_ms(3000);
    finds_none(&mut w, LevelResult::Interrupted);

    let mut w = finding();
    let port_failed = Does::Fails(ExchangeFailure::PortFailed);
    w.radio.once(X::ReadMeter, port_failed);
    w.until("the link missing", 5000, |w| w.twin().result.is_some());
    assert_eq!(w.twin().common_audio_drive, KEPT_DB);
}

/// The next Tune check fails: the radio answers the reading of its VOX with an error.
fn next_check_fails(w: &World) {
    let refused = Does::Fails(ExchangeFailure::Rejected);
    w.radio.once(X::ReadVox, refused);
}

/// A finding begins with the check of its request, so one that fails ends it.
// Factor: toneEnded=tuneCheckFails, alcCourse=alcAboveLimitFirst
// Proves: TC-044-026-P
#[test]
fn a_check_that_fails_takes_the_last_finding_s_result_and_its_warning() {
    let mut w = finding();
    until_steps(&mut w, 4);
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    w.radio.set(|r| r.alc = Some(0.0));
    let found = w.twin().common_audio_drive;
    assert_ne!(found, KEPT_DB, "the level is the finding's");
    assert!(power_not_reached(&w));

    next_check_fails(&w);
    let mark = w.mark();
    w.request(A, ForLevelFinding);
    let twin = w.twin();
    assert_eq!(
        (twin.finding, twin.result),
        (true, None),
        "it begins with its check"
    );
    w.until("the refusal", 10_000, |w| !w.refusals(mark, A).is_empty());
    w.run_ms(3000);
    assert_eq!(w.refusals(mark, A), [NotReady]);
    let twin = w.twin();
    assert_eq!(
        (twin.finding, twin.result),
        (false, Some(LevelResult::Interrupted))
    );
    assert!(!power_not_reached(&w));
    assert_eq!(twin.common_audio_drive, found, "the level stays");
    assert!(w.approvals(mark, A).is_empty());
    assert_eq!(w.count(mark, X::Key), 0);
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 0, "no tone");
}

/// The station asks, and the Tune check of its request fails: the last result, its warning and the
/// level stay, and no finding begins.
#[track_caller]
fn a_failed_check_changes_nothing(w: &mut World, letter: StationLetter) {
    let before = w.twin();
    let warned = power_not_reached(w);
    let mark = w.mark();
    w.request(letter, ForLevelFinding);
    w.until("the refusal", 10_000, |w| {
        let twin = w.twin();
        assert_eq!((twin.finding, twin.result), (false, before.result));
        !w.refusals(mark, letter).is_empty()
    });
    w.run_ms(3000);
    assert_eq!(w.refusals(mark, letter), [NotReady]);
    let after = w.twin();
    assert_eq!((after.finding, after.result), (false, before.result));
    assert_eq!(after.common_audio_drive, before.common_audio_drive);
    assert_eq!(after.audio_drives, before.audio_drives);
    assert_eq!(power_not_reached(w), warned);
}

// Factor: toneEnded=tuneCheckFails, from the requirement: in manual
// Proves: TC-044-026-N
#[test]
fn a_check_that_fails_in_manual_leaves_the_last_result() {
    let mut w = finding();
    until_steps(&mut w, 4);
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    w.becomes_manual();
    asked_is_refused(&mut w, NotAutomatic);
    assert_eq!(w.twin().result, Some(LevelResult::AlcBeforeTarget));
    next_check_fails(&w);
    a_failed_check_changes_nothing(&mut w, A);
}

/// First the one station of a radio, without a result yet. Then one beside the station of the last
/// result: it has no band, since no working frequency is of its OperatingMode, and its check fails
/// since it has no slice.
// Factor: toneEnded=tuneCheckFails, from the requirement: without a known band
// Proves: TC-044-026-N
#[test]
fn a_check_that_fails_without_a_band_leaves_the_last_result() {
    let mut w = linked_with(|s| s.working_frequencies = Vec::new());
    asked_is_refused(&mut w, BandUnknown);
    let mut w = linked_with(|s| s.working_frequencies = Vec::new());
    assert_eq!(w.twin().result, None);
    next_check_fails(&w);
    a_failed_check_changes_nothing(&mut w, A);

    let mut setup = Setup::cat().direct();
    setup.stations = vec![A, B];
    let all = std::mem::take(&mut setup.settings.working_frequencies);
    let mut w = World::linked(setup);
    w.station_changes(A, |v| v.operating_mode = OperatingMode::Ft4);
    w.change(|s| {
        s.working_frequencies = all;
        s.working_frequencies
            .retain(|f| f.operating_mode == OperatingMode::Ft4);
    });
    w.radio
        .set(|r| (r.alc, r.po) = (Some(ALC_LIMIT + 0.01), Some(PO_LOW)));
    w.run_ms(1000);
    assert_eq!(w.slice(A).band.as_deref(), Some("20m"));
    assert_eq!(w.slice(B).band, None);
    w.tone_for(A, ForLevelFinding);
    ends(&mut w, LevelResult::AlcBeforeTarget);
    assert!(!w.slice(B).attached);
    a_failed_check_changes_nothing(&mut w, B);
    assert_eq!(w.twin().result, Some(LevelResult::AlcBeforeTarget));
}

// Proves: TC-044-026-N
#[test]
fn a_finding_is_refused_in_manual_and_without_a_band_the_first_before_the_second() {
    let mut w = linked_with(|_| ());
    w.becomes_manual();
    asked_is_refused(&mut w, NotAutomatic);

    let mut w = linked_with(|s| s.working_frequencies = Vec::new());
    asked_is_refused(&mut w, BandUnknown);
    w.becomes_manual();
    asked_is_refused(&mut w, NotAutomatic);
    w.halt_transmitter();
    asked_is_refused(&mut w, NotReady);
}

// Factor: alcCourse=alcValueAbsent
// Proves: TC-044-026-N
#[test]
fn a_missing_alc_value_is_named_before_a_fault_that_holds_all_the_same() {
    let mut w = finding();
    w.radio.set(|r| {
        r.alc = None;
        r.swr = Some(FAULT_SWR);
    });
    let mark = w.mark();
    finds_none(&mut w, LevelResult::NoAlc);
    assert_eq!(w.halt_causes(mark), [HaltCause::SwrFault]);
    assert_eq!(w.refusals(mark, A), [SwrFaultLasts]);
}

// Factor: alcCourse=swrAtFault
// Proves: TC-044-026-E
#[test]
fn an_swr_just_below_the_fault_ends_no_finding_and_one_at_it_goes_before_the_alc() {
    let mut w = finding();
    w.radio.set(|r| r.swr = Some(FAULT_SWR - 0.1));
    w.run_ms(1000);
    assert!(w.twin().finding);
    w.radio.set(|r| {
        r.alc = Some(0.5);
        r.swr = Some(FAULT_SWR);
    });
    finds_none(&mut w, LevelResult::HighSwr);
}

// Factor: alcCourse=alcAboveLimitFirst
// Proves: TC-044-026-E
#[test]
fn an_alc_above_the_limit_at_the_top_is_found_one_step_below_it() {
    let mut w = finding();
    let top = audio_drive::LEVEL_MAX_DB;
    w.until("the top", 30_000, |w| w.twin().tone_level == Some(top));
    w.radio.set(|r| r.alc = Some(ALC_LIMIT + 0.01));
    ends(&mut w, LevelResult::AlcBeforeTarget);
    assert_eq!(w.twin().common_audio_drive, top - STEP_DB);
}

// Proves: TC-044-026-N
#[test]
fn a_refused_finding_changes_nothing() {
    let mut w = finding();
    w.radio.set(|r| r.po = Some(TARGET));
    ends(&mut w, LevelResult::LevelSet);
    let before = w.twin();
    w.radio.set(|r| r.alc = None);
    w.becomes_manual();
    asked_is_refused(&mut w, NotAutomatic);
    assert_eq!(w.twin().result, before.result);
    assert_eq!(w.twin().common_audio_drive, before.common_audio_drive);
}

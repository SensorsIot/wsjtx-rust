//! TC-009-003: the radio link and the shack's slices kept by themselves ('CL-008-04'), and the radio
//! found ('CL-044-15').

mod common;

use common::flex::{flex_choice, FlexDoes};
use common::radio::{capabilities, every_ability, kind, range, rig, Does, COM4, X};
use common::sound::port;
use common::{cat_choice, Event, Setup, World, A, B, C, DIAL_20M_FT8, DIAL_80M_FT8, STEP_MS};
use wsjt_rust_radiocontroller::{
    keying_limits, link_times, ExchangeFailure, FlexCommand, FlexCommandFailure, HaltCause,
    HamlibExchange, PcSerialPort, RadioAbility, RadioNotReady, SessionEnd, SliceLostAnswer,
};
use wsjt_rust_settings::{CatPlace, SettingChange, StationLetter, SERIAL_RATES};
use wsjt_rust_transmit::TransmitterRefusal;

const FIRST_WAIT_MS: i64 = link_times::FIRST_RETRY_SECONDS * 1000;
const LONGEST_WAIT_MS: i64 = link_times::MAX_RETRY_SECONDS * 1000;
/// The steps the radio controller may need to see a thing and to act on it.
const SOON_MS: i64 = 5 * STEP_MS;

/// The wait after the n-th failure in a row, counted from 0.
fn wait_ms(failure: u32) -> i64 {
    (FIRST_WAIT_MS << failure).min(LONGEST_WAIT_MS)
}

fn attempts(w: &World, mark: usize) -> Vec<i64> {
    w.since(mark, |at, e| {
        matches!(e, Event::FlexAttempt(_)).then_some(at)
    })
}

fn searches(w: &World, mark: usize) -> usize {
    w.since(mark, |_, e| matches!(e, Event::FlexSearch(_)).then_some(()))
        .len()
}

fn opened(w: &World, mark: usize) -> usize {
    w.flex_count(mark, |c| *c == FlexCommand::OpenSlice)
}

fn closed_slices(w: &World, mark: usize) -> Vec<char> {
    let commands = w.flex_commands(mark).into_iter();
    commands
        .filter_map(|c| match c {
            FlexCommand::CloseSlice(letter) => Some(letter),
            _ => None,
        })
        .collect()
}

/// The serial port and the rate of each Open.
fn opens(w: &World, mark: usize) -> Vec<(String, i64)> {
    let exchanges = w.exchanges(mark).into_iter();
    exchanges
        .filter_map(|e| match e {
            HamlibExchange::Open {
                serial_port,
                serial_rate,
                ..
            } => Some((serial_port, serial_rate)),
            _ => None,
        })
        .collect()
}

#[track_caller]
fn until_attached(w: &mut World, letters: &[StationLetter]) {
    let letters = letters.to_vec();
    w.until("the slices attached", 60_000, |w| {
        w.rc.attached_letters() == letters
    });
}

/// Until the slice of A is live: after the first poll of the link has set its values
/// ('CL-005-15', CL-044-10), which may be after the radio is ready.
#[track_caller]
fn until_live(w: &mut World) {
    w.until("the slice live", 10_000, |w| w.slice(A).slice_live);
}

fn answer(w: &mut World, letter: StationLetter, open_new: bool) {
    w.rc.slice_lost_answer(SliceLostAnswer { letter, open_new });
    w.pump();
}

/// The CatPlace of a port as the PC gives it, at this rate.
fn place_of(port: &PcSerialPort, serial_rate: i64) -> CatPlace {
    CatPlace {
        container: port.container.clone(),
        usb_parent: port.usb_parent.clone(),
        serial_port: port.name.clone(),
        serial_rate,
    }
}

/// The CatPlace of a port of common::sound, as the PC gives it at first.
fn kept_at(name: &str, serial_rate: i64) -> CatPlace {
    place_of(&port(name), serial_rate)
}

/// A port of this name at this place.
fn port_at(name: &str, container: Option<&str>, usb_parent: Option<&str>) -> PcSerialPort {
    PcSerialPort {
        container: container.map(str::to_owned),
        usb_parent: usb_parent.map(str::to_owned),
        ..port(name)
    }
}

/// The serial ports the PC gives from now on.
fn ports_are(w: &World, ports: Vec<PcSerialPort>) {
    *w.ports.list.borrow_mut() = Ok(ports);
}

/// The radio can be opened on these ports, and answers at this port and rate.
fn radio_at(w: &World, opens_on: &[&str], answers_at: Option<(&str, i64)>) {
    w.radio.set(|r| {
        r.ports_that_open = opens_on.iter().map(|p| p.to_string()).collect();
        r.answers_at = answers_at.map(|(p, rate)| (p.to_owned(), rate));
    });
}

/// The serial rates of CL-044-15 within the range Hamlib gives the IC-7300 of the setup, from
/// the highest down.
fn model_rates(setup: &Setup) -> Vec<i64> {
    let rig = &setup.rigs[0];
    let within = rig.lowest_serial_rate..=rig.highest_serial_rate;
    let mut rates: Vec<i64> = SERIAL_RATES
        .iter()
        .copied()
        .filter(|r| within.contains(r))
        .collect();
    rates.sort_unstable_by(|a, b| b.cmp(a));
    assert!(rates.len() > 2, "a search of several rates: {rates:?}");
    rates
}

/// Each rate of the model on this port, from the highest down, but the one left out.
fn port_rates(setup: &Setup, port: &str, left_out: Option<i64>) -> Vec<(String, i64)> {
    let rates = model_rates(setup).into_iter();
    rates
        .filter(|r| Some(*r) != left_out)
        .map(|r| (port.to_owned(), r))
        .collect()
}

fn ports_read(w: &World, mark: usize) -> usize {
    w.happened(mark, &Event::PortsRead)
}

/// The places the radio controller asked the settings to keep since the mark (SaveShack of
/// catPlace).
#[track_caller]
fn kept_places(w: &World, mark: usize) -> Vec<Option<CatPlace>> {
    let saved = w.saved(mark).into_iter();
    saved
        .filter_map(|c| match c {
            SettingChange::CatPlace(place) => Some(place),
            _ => None,
        })
        .collect()
}

// Proves: TC-009-003-P
#[test]
fn the_radio_is_found_and_linked_with_the_slices_of_the_count() {
    let mut w = World::new(Setup::flex(2));
    let mark = w.mark();
    w.in_service();
    until_attached(&mut w, &[A, B]);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 1));
    assert_eq!(opened(&w, mark), 2);
    assert_eq!(w.rc.radio_found(), Some(&flex_choice()));
    assert!(!w.rc.link_closed() && !w.rc.radio_differs() && !w.rc.no_radio());
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.rc.slices_offered(), flex_choice().slices_offered);
    assert!(w.slice(A).attached && w.slice(A).slice_live);
    assert!(!w.slice(C).attached);
}

// Proves: TC-009-003-E
#[test]
fn nothing_is_searched_before_the_shack_is_in_service() {
    let mut w = World::new(Setup::flex(1));
    let mark = w.mark();
    w.run_ms(3000);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (0, 0));
    assert!(w.rc.link_closed());
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
}

// Factor: linkEvent=attemptFails
// Proves: TC-009-003-P
#[test]
fn a_failed_attempt_is_made_again_with_growing_waits_without_end() {
    let mut w = World::new(Setup::flex(1));
    w.flex
        .set(|f| f.attempt_fails = Some(SessionEnd::TransportLost));
    let mark = w.mark();
    w.in_service();
    for failure in 0..6 {
        let n = failure as usize + 1;
        w.until("the next attempt", LONGEST_WAIT_MS + 1000, |w| {
            attempts(w, mark).len() == n
        });
        w.until("its failure", 1000, |w| w.rc.retry_after_ms().is_some());
        assert_eq!(w.rc.retry_after_ms(), Some(wait_ms(failure)));
        assert!(w.rc.link_closed());
        w.run_ms(wait_ms(failure) / 2);
        assert_eq!(w.rc.retry_after_ms(), Some(wait_ms(failure)));
    }
    let at = attempts(&w, mark);
    let attempt_ms = w.flex.state.borrow().attempt_ms;
    for (failure, pair) in at.windows(2).enumerate() {
        let wait = pair[1] - pair[0] - attempt_ms;
        let due = wait_ms(failure as u32);
        assert!((due..=due + SOON_MS).contains(&wait), "{wait} of {due}");
    }
    assert_eq!(searches(&w, mark), 1);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: linkEvent=linkMissing
// Proves: TC-009-003-P
#[test]
fn a_link_that_goes_missing_comes_back_with_the_same_slices() {
    let mut w = World::linked(Setup::flex(2));
    assert!(w.audio_ready(A));
    for _ in 0..2 {
        let mark = w.mark();
        w.flex.ends(SessionEnd::TransportLost);
        w.run_ms(SOON_MS);
        assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
        assert!(w.rc.link_closed());
        assert!(w.slice(A).slice_live && w.slice(B).slice_live);
        assert!(!w.audio_ready(A) && !w.audio_ready(B));
        assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
        assert_eq!(w.rc.slices_lost(), []);
        w.until_ready();
        let before = w.since(mark, |_, e| match e {
            Event::FlexAttempt(setup) => Some(setup.slices_before.clone()),
            _ => None,
        });
        assert_eq!(before, [['A', 'B']]);
        assert_eq!(w.rc.attached_letters(), [A, B]);
        assert_eq!(opened(&w, mark), 0);
        assert!(w.audio_ready(A) && w.audio_ready(B));
        assert_eq!(w.halt_causes(mark), []);
    }
}

// Factor: linkEvent=linkError
// Proves: TC-009-003-P
#[test]
fn an_error_that_trying_again_cannot_cure_ends_the_attempts() {
    for end in [SessionEnd::IncompatibleApi, SessionEnd::ProtocolError] {
        let mut w = World::linked(Setup::flex(1));
        let mark = w.mark();
        w.flex.ends(end);
        w.run_ms(60_000);
        let reasons = w.not_ready();
        assert!(reasons.contains(&RadioNotReady::LinkError), "{reasons:?}");
        assert_eq!(w.halt_causes(mark), [HaltCause::RadioError], "{end:?}");
        assert_eq!(attempts(&w, mark).len(), 0, "{end:?}");
    }
}

// Factor: linkEvent=shackEnds
// Proves: TC-009-003-P
#[test]
fn at_the_shacks_end_the_slices_are_closed_and_then_the_link() {
    let mut w = World::linked(Setup::flex(2));
    w.flex.set(|f| f.close_ms = 200);
    let mark = w.mark();
    w.shack_ends();
    w.until("the close of the link", 1000, |w| {
        w.happened(mark, &Event::FlexClose) == 1
    });
    let mut closed = closed_slices(&w, mark);
    closed.sort_unstable();
    assert_eq!(closed, ['A', 'B']);
    w.run_ms(100);
    assert!(!w.rc.link_closed(), "the close has not ended");
    w.until("the link closed", 1000, |w| w.rc.link_closed());
    w.run_ms(30_000);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (0, 0));
    assert!(w.rc.link_closed());
}

// Factor: linkEvent=closeDoesNotEnd radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_close_that_does_not_end_takes_the_slice_away_until_a_new_link() {
    let mut w = World::linked(Setup::cat());
    assert!(w.audio_ready(A));
    w.radio.once(X::Close, Does::CallHangs);
    let mark = w.mark();
    w.port_fails();
    w.until("the close", 100, |w| w.count(mark, X::Close) == 1);
    w.run_ms(link_times::CONNECT_MAX_MS - SOON_MS);
    assert!(w.slice(A).slice_live, "the close is in its time");
    w.run_ms(2 * SOON_MS);
    assert!(!w.slice(A).slice_live);
    assert_eq!(w.rc.attached_letters(), []);
    assert!(!w.audio_ready(A));
    w.until("the longest wait", 60_000, |w| {
        w.rc.retry_after_ms() == Some(LONGEST_WAIT_MS)
    });
    assert!(!w.rc.link_closed(), "the close has not ended");
    assert_eq!(w.count(mark, X::Open), 0);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert_eq!(w.halt_causes(mark), []);
    w.radio.call_returns();
    w.until_ready();
    until_live(&mut w);
    assert!(w.audio_ready(A));
    assert_eq!(w.rc.attached_letters(), [A]);
}

// Factor: linkEvent=closeReturnsError radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_close_that_ends_with_an_error_has_closed_the_link() {
    let mut w = World::linked(Setup::cat());
    let failure = Does::Fails(ExchangeFailure::Protocol);
    w.radio.once(X::Close, failure);
    let mark = w.mark();
    w.port_fails();
    w.until("the link closed", 100, |w| w.rc.link_closed());
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
    w.until_ready();
    let around = w.kinds_of(mark, &[X::Close, X::Open]);
    assert_eq!(around, [X::Close, X::Open]);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: linkEvent=shackEndsDuringClose radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_shack_that_ends_in_the_close_waits_for_the_release_and_the_close() {
    let mut w = World::linked(Setup::cat());
    w.radio.once(X::Key, Does::NoAnswer);
    let slow = Does::AnswersAfter(keying_limits::CLOSING_RELEASE_MAX_MS - 50);
    w.radio.once(X::Release, slow.clone());
    w.radio.once(X::Close, slow);
    let mark = w.mark();
    w.send(A);
    w.until("the release", 35_000, |w| w.count(mark, X::Release) == 1);
    w.shack_ends();
    while w.count(mark, X::Close) == 0 {
        assert!(!w.rc.link_closed());
        w.step();
    }
    w.run_ms(100);
    assert!(!w.rc.link_closed(), "the close has not ended");
    w.until("the link closed", 1000, |w| w.rc.link_closed());
    let course = w.kinds_of(mark, &[X::Key, X::Release, X::Close, X::Open]);
    assert_eq!(course, [X::Key, X::Release, X::Close]);
}

// Factor: moment=connecting
// Proves: TC-009-003-P
#[test]
fn while_an_attempt_is_in_work_the_link_is_neither_closed_nor_there() {
    let mut w = World::new(Setup::flex(1));
    w.flex.set(|f| f.attempt_ms = 1000);
    let mark = w.mark();
    w.in_service();
    w.until("the attempt", 1000, |w| attempts(w, mark).len() == 1);
    w.run_ms(500);
    assert!(!w.rc.link_closed());
    assert_eq!(w.rc.retry_after_ms(), None);
    assert_eq!(w.rc.attached_letters(), []);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
}

// Factor: moment=waiting
// Proves: TC-009-003-P
#[test]
fn while_it_waits_the_link_is_closed_and_the_wait_is_given() {
    let mut w = World::linked(Setup::flex(1));
    w.flex.ends(SessionEnd::Timeout);
    w.run_ms(FIRST_WAIT_MS / 2);
    assert!(w.rc.link_closed());
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    w.until_ready();
    assert_eq!(w.rc.retry_after_ms(), None);
}

// Factor: moment=waiting checkWhileWaiting=true
// Proves: TC-009-003-P
#[test]
fn a_tune_check_makes_the_attempt_that_waits_at_once() {
    let mut w = World::linked(Setup::flex(1));
    w.flex
        .set(|f| f.attempt_fails = Some(SessionEnd::RadioNotFound));
    w.flex.ends(SessionEnd::TransportLost);
    w.until("the longest wait", 30_000, |w| {
        w.rc.retry_after_ms() == Some(LONGEST_WAIT_MS)
    });
    w.flex.set(|f| f.attempt_fails = None);
    let mark = w.mark();
    w.tune(A, true);
    w.run_ms(SOON_MS);
    assert_eq!(attempts(&w, mark).len(), 1);
    w.until("the check passed", 5000, |w| w.approved(A));
}

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_through_cat_is_linked_with_its_one_slice() {
    let mut w = World::new(Setup::cat());
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    until_live(&mut w);
    assert_eq!(w.rc.attached_letters(), [A]);
    assert_eq!(w.rc.radio_found(), Some(&cat_choice("IC-7300")));
    assert_eq!(w.rc.slices_offered(), 1);
    assert_eq!(w.radio.open_at(), Some((COM4.into(), 115_200)));
    assert_eq!(w.flex_commands(mark), []);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (0, 0));
}

/// The reading of the dial fails in the first poll at the program's start.
// Factor: radioKind=cat; from the requirement
// Proves: TC-009-003-E
#[test]
fn a_slice_is_not_live_before_a_first_poll_with_a_failed_dial_reading_has_ended() {
    let mut w = World::new(Setup::cat());
    // The search and the attempt read the dial once each, and then the first poll does.
    w.radio.times(X::ReadFrequency, Does::AnswersAfter(5), 2);
    w.radio.once(X::ReadFrequency, Does::NoAnswer);
    let mark = w.mark();
    w.in_service();
    w.until("the failed reading", 10_000, |w| {
        w.ends_of(mark, X::ReadFrequency).len() == 3
    });
    let failed = w.mark();
    assert!(w.not_ready().is_empty(), "the link is there");
    let first_poll = [X::ReadFrequency, X::ReadRadioMode, X::ReadSplit, X::ReadVox];
    w.until("the readings of the first poll", 5000, |w| {
        let ended = first_poll.iter().all(|x| !w.ends_of(failed, *x).is_empty());
        assert!(ended || !w.slice(A).slice_live, "live before its end");
        ended
    });
    assert_eq!(w.kinds(failed)[0], X::ReadFrequency, "the failed one first");
    w.until("the slice live", 200, |w| w.slice(A).slice_live);
    assert_eq!(w.count(mark, X::Open), 2, "a search, one attempt");
}

/// The first reading of whether the radio transmits, with nothing owed from an earlier link.
// Factor: radioKind=cat; from the requirement
// Proves: TC-009-003-E
#[test]
fn a_first_reading_that_fails_leaves_the_new_link_and_is_made_again_without_a_release() {
    let mut w = World::new(Setup::cat());
    w.radio.once(X::ReadTransmitting, Does::NoAnswer);
    let mark = w.mark();
    w.in_service();
    w.until("the failed reading", 10_000, |w| {
        w.ends_of(mark, X::ReadTransmitting).len() == 1
    });
    let failed = w.mark();
    until_live(&mut w);
    assert_eq!(w.kinds(failed)[0], X::ReadTransmitting, "made again first");
    assert_eq!(w.not_ready(), []);
    w.run_ms(5000);
    assert_eq!(w.count(mark, X::Release), 0);
    assert_eq!(w.count(mark, X::Open), 2, "a search, one attempt");
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: sliceEvent=countRaised
// Proves: TC-009-003-P
#[test]
fn a_higher_slice_count_opens_one_more() {
    let mut w = World::linked(Setup::flex(1));
    let mark = w.mark();
    w.change(|s| s.slice_count = 2);
    until_attached(&mut w, &[A, B]);
    w.run_ms(5000);
    assert_eq!(opened(&w, mark), 1);
    assert_eq!(w.happened(mark, &Event::FlexClose), 0);
    assert!(w.slice(B).slice_live);
}

/// The setting of B's dial.
fn tunes_b(command: &FlexCommand) -> bool {
    matches!(
        command,
        FlexCommand::TuneSlice {
            letter: 'B',
            dial_frequency_hz: Some(_),
            ..
        }
    )
}

/// The slice's own setting decides, taken by the radio or not.
// Factor: sliceEvent=countRaised, from the requirement: a dial the radio takes, and one it does not
// Proves: TC-009-003-E
#[test]
fn a_slice_opened_later_is_live_only_once_the_setting_of_its_dial_has_ended() {
    let not_taken = FlexDoes::Fails(FlexCommandFailure::ReadbackMismatch);
    for does in [None, Some(not_taken)] {
        let mut w = World::linked(Setup::flex(1));
        let command_ms = 500;
        w.flex.set(|f| f.command_ms = command_ms);
        if let Some(does) = does {
            w.flex.always(tunes_b, does);
        }
        let mark = w.mark();
        w.change(|s| s.slice_count = 2);
        w.until("the slice attached", 10_000, |w| w.slice(B).attached);
        w.until("the setting of its dial", 10_000, |w| {
            assert!(!w.slice(B).slice_live, "{does:?}: before its setting");
            w.flex_count(mark, tunes_b) > 0
        });
        w.run_ms(command_ms - SOON_MS);
        assert!(!w.slice(B).slice_live, "{does:?}: in its setting");
        assert!(w.slice(A).slice_live, "{does:?}: the other slice stays");
        w.run_ms(2 * SOON_MS);
        assert!(w.slice(B).slice_live, "{does:?}: after its setting");
    }
}

// Factor: sliceEvent=countLowered
// Proves: TC-009-003-P
#[test]
fn a_lower_slice_count_closes_the_highest_letter() {
    let mut w = World::linked(Setup::flex(3));
    assert_eq!(w.rc.attached_letters(), [A, B, C]);
    let mark = w.mark();
    w.change(|s| s.slice_count = 2);
    until_attached(&mut w, &[A, B]);
    w.run_ms(5000);
    assert_eq!(closed_slices(&w, mark), ['C']);
    assert_eq!(w.rc.slices_lost(), []);
}

// Factor: sliceEvent=lostAnsweredYes
// Proves: TC-009-003-P
#[test]
fn a_slice_lost_is_opened_again_only_after_the_operators_yes() {
    let mut w = World::linked(Setup::flex(2));
    let mark = w.mark();
    w.flex.slice_goes('B');
    w.run_ms(10_000);
    assert_eq!(w.rc.slices_lost(), [B]);
    assert_eq!(w.rc.attached_letters(), [A]);
    assert!(!w.slice(B).attached);
    assert_eq!(opened(&w, mark), 0);
    answer(&mut w, B, true);
    until_attached(&mut w, &[A, B]);
    w.run_ms(5000);
    assert_eq!(opened(&w, mark), 1);
    assert_eq!(w.rc.slices_lost(), []);
    assert_eq!(w.saved(mark), []);
}

// Factor: sliceEvent=lostAnsweredNo
// Proves: TC-009-003-P
#[test]
fn the_operators_no_lowers_the_slice_count_by_one() {
    let mut w = World::linked(Setup::flex(2));
    let mark = w.mark();
    w.flex.slice_goes('B');
    w.until("the slice lost", 1000, |w| w.rc.slices_lost() == [B]);
    answer(&mut w, B, false);
    w.run_ms(10_000);
    assert_eq!(w.saved(mark), [SettingChange::SliceCount(1)]);
    assert_eq!(opened(&w, mark), 0);
    assert_eq!(w.rc.slices_lost(), []);
    assert_eq!(w.rc.attached_letters(), [A]);
}

// Factor: sliceEvent=letterWithoutStation
// Proves: TC-009-003-P
#[test]
fn a_new_slice_whose_letter_no_station_has_is_closed_again() {
    let mut setup = Setup::flex(2);
    setup.stations = vec![A, B];
    let mut w = World::new(setup);
    w.flex.set(|f| f.next_letters = ['A', 'F'].into());
    let mark = w.mark();
    w.link();
    w.run_ms(20_000);
    assert_eq!(closed_slices(&w, mark), ['F']);
    assert_eq!(opened(&w, mark), 2, "none opened again by itself");
    assert_eq!(w.rc.attached_letters(), [A]);
    assert_eq!(w.rc.slices_lost(), []);
    w.flex.slice_comes('G');
    w.run_ms(1000);
    w.flex.slice_goes('G');
    until_attached(&mut w, &[A, B]);
    assert_eq!(opened(&w, mark), 3);
}

// Factor: sliceEvent=noSliceFree
// Proves: TC-009-003-P
#[test]
fn a_slice_the_radio_does_not_open_is_tried_again_after_one_closed() {
    let mut w = World::new(Setup::flex(2));
    w.flex.set(|f| {
        f.slices_max = 2;
        f.slices.insert('C', f.new_slice);
    });
    let mark = w.mark();
    w.link();
    w.run_ms(20_000);
    assert_eq!(opened(&w, mark), 2);
    assert_eq!(w.rc.attached_letters(), [A]);
    assert_eq!(w.happened(mark, &Event::FlexClose), 0);
    w.flex.slice_goes('C');
    until_attached(&mut w, &[A, B]);
    assert_eq!(opened(&w, mark), 3);
    assert_eq!(w.rc.slices_lost(), []);
}

// Factor: sliceEvent=noSliceFree
// Proves: TC-009-003-E
#[test]
fn a_slice_the_radio_does_not_open_is_tried_again_on_a_new_link() {
    let mut w = World::new(Setup::flex(2));
    w.flex.set(|f| f.slices_max = 1);
    w.link();
    assert_eq!(w.rc.attached_letters(), [A]);
    let mark = w.mark();
    w.flex.ends(SessionEnd::TransportLost);
    w.flex.set(|f| f.slices_max = 2);
    until_attached(&mut w, &[A, B]);
    assert_eq!(opened(&w, mark), 1);
}

// Factor: otherClientSlice=true
// Proves: TC-009-003-P
#[test]
fn a_slice_of_another_client_is_left_as_it_is() {
    let mut w = World::new(Setup::flex(1));
    w.flex.set(|f| {
        f.slices.insert('A', f.new_slice);
    });
    let others = w.flex.slice('A');
    w.link();
    assert_eq!(w.rc.attached_letters(), [B]);
    assert!(!w.slice(A).attached);
    let mark = w.mark();
    w.shack_ends();
    w.until("the link closed", 1000, |w| w.rc.link_closed());
    assert_eq!(closed_slices(&w, mark), ['B']);
    assert_eq!(w.flex.slice('A'), others);
}

// Factor: searchOutcome=noneNamedFound
// Proves: TC-009-003-P
#[test]
fn the_radio_found_is_named_where_none_is() {
    let mut w = World::new(Setup::flex(1).with(|s| s.radio = None));
    let mark = w.mark();
    w.link();
    w.run_ms(10_000);
    let named = SettingChange::Radio(Some(flex_choice()));
    assert_eq!(w.saved(mark), [named]);
    assert!(!w.rc.no_radio() && !w.rc.radio_differs());
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 1));
    assert_eq!(w.happened(mark, &Event::FlexClose), 0);
}

// Factor: searchOutcome=otherFound
// Proves: TC-009-003-P
#[test]
fn another_radio_than_the_one_named_is_shown_and_the_setting_stays() {
    let mut w = World::new(Setup::flex(1));
    let mut other = flex_choice();
    other.model = "FLEX-8400".into();
    other.slices_offered = 2;
    w.flex.set(|f| f.found = Ok(other.clone()));
    let mark = w.mark();
    w.in_service();
    w.run_ms(10_000);
    assert!(w.rc.radio_differs());
    assert_eq!(w.rc.radio_found(), Some(&other));
    assert_eq!(w.rc.slices_offered(), other.slices_offered);
    assert_eq!(w.saved(mark), []);
}

// Factor: searchOutcome=namedNotFound
// Proves: TC-009-003-P
#[test]
fn a_radio_named_and_not_found_is_a_link_that_is_missing() {
    let mut w = World::new(Setup::flex(1));
    w.flex.set(|f| {
        f.found = Err(SessionEnd::RadioNotFound);
        f.attempt_fails = Some(SessionEnd::RadioNotFound);
    });
    let mark = w.mark();
    w.in_service();
    w.run_ms(20_000);
    assert_eq!(w.rc.radio_found(), None);
    assert!(!w.rc.no_radio() && !w.rc.radio_differs());
    assert_eq!(w.rc.slices_offered(), flex_choice().slices_offered);
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    assert!(attempts(&w, mark).len() >= 3, "the attempts go on");
}

// Factor: searchOutcome=noneNamedNoneFound
// Proves: TC-009-003-P
#[test]
fn without_a_radio_nothing_is_tried_until_the_operator_names_one() {
    let mut w = World::new(Setup::flex(1).with(|s| s.radio = None));
    w.flex.set(|f| f.found = Err(SessionEnd::RadioNotFound));
    let mark = w.mark();
    w.in_service();
    w.run_ms(60_000);
    assert!(w.rc.no_radio());
    assert_eq!(w.rc.radio_found(), None);
    assert_eq!(w.rc.slices_offered(), 1);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 0));
    assert_eq!(w.saved(mark), []);
    w.flex.set(|f| f.found = Ok(flex_choice()));
    let mark = w.mark();
    w.name_radio(Some(flex_choice()));
    w.until_ready();
    assert!(!w.rc.no_radio());
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 1));
}

// Factor: searchOutcome=namedFoundAtLowerRate radioKind=cat
// Proves: TC-009-003-P
#[test]
fn the_search_goes_from_the_highest_rate_down_until_the_radio_answers() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 9600)));
    let mark = w.mark();
    w.in_service();
    w.until("the radio found", 30_000, |w| w.rc.radio_found().is_some());
    let asked: Vec<i64> = opens(&w, mark).into_iter().map(|(_, rate)| rate).collect();
    assert_eq!(asked[..5], [115_200, 57_600, 38_400, 19_200, 9600]);
    let mut kinds = w.kinds(mark);
    kinds.retain(|x| ![X::Open, X::ReadFrequency, X::Close].contains(x));
    assert_eq!(kinds, [], "a search keys and sets nothing");
    w.until_ready();
    assert_eq!(w.radio.open_at(), Some((COM4.into(), 9600)));
}

// Factor: searchOutcome=namedNotFound radioKind=cat
// Proves: TC-009-003-E
#[test]
fn the_search_asks_at_the_rates_of_the_model_and_at_no_other() {
    let mut setup = Setup::cat();
    setup.rigs[0].lowest_serial_rate = 4800;
    setup.rigs[0].highest_serial_rate = 38_400;
    let mut w = World::new(setup);
    w.radio.set(|r| r.answers_at = None);
    let mark = w.mark();
    w.in_service();
    w.until("the end of the search", 30_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    let mut asked: Vec<i64> = opens(&w, mark).into_iter().map(|(_, rate)| rate).collect();
    asked.truncate(4);
    assert_eq!(asked, [38_400, 19_200, 9600, 4800]);
    let every = opens(&w, mark);
    assert!(every.iter().all(|(_, rate)| asked.contains(rate)));
}

// Factor: searchOutcome=namedAnswersLater radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_that_answers_later_is_found_by_a_later_attempt() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.answers_at = None);
    w.in_service();
    w.until("the first failure", 30_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(w.rc.radio_found(), None);
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 57_600)));
    w.until_ready();
    assert_eq!(w.rc.radio_found(), Some(&cat_choice("IC-7300")));
    assert_eq!(w.radio.open_at(), Some((COM4.into(), 57_600)));
    let kept = Some(kept_at(COM4, 57_600));
    assert_eq!(
        kept_places(&w, 0),
        [kept],
        "kept where it answered in an attempt"
    );
}

// Factor: searchOutcome=namedOnOtherPort radioKind=cat linkEvent=linkMissing
// Proves: TC-009-003-P
#[test]
fn a_radio_that_moved_is_asked_where_it_was_and_then_found_on_its_new_port() {
    let mut setup = Setup::cat();
    setup.serial_ports = vec![COM4, "COM5"];
    let mut w = World::new(setup);
    w.radio.set(|r| {
        r.ports_that_open.insert("COM5".into());
    });
    w.link();
    w.radio
        .set(|r| r.answers_at = Some(("COM5".into(), 115_200)));
    let mark = w.mark();
    w.until("the next link", 60_000, |w| {
        w.radio.open_at() == Some(("COM5".into(), 115_200)) && w.not_ready().is_empty()
    });
    assert_eq!(opens(&w, mark)[0], (COM4.into(), 115_200));
    assert_eq!(w.halt_causes(mark), []);
    let kept = Some(kept_at("COM5", 115_200));
    assert_eq!(kept_places(&w, mark), [kept], "kept with its new port");
}

// Factor: searchOutcome=namedWithoutReceiveRange radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_that_names_no_receive_range_has_no_dial_range() {
    let mut w = World::new(Setup::cat());
    w.radio
        .set(|r| r.capabilities.rx_range_lists = [Vec::new(), Vec::new()]);
    w.link();
    assert_eq!(w.rc.dial_range(), None);
    assert_eq!(w.rc.attached_letters(), [A]);
}

// Factor: searchAt=radioSettingsChanged
// Proves: TC-009-003-P
#[test]
fn a_change_of_the_radio_settings_closes_the_link_and_connects_anew() {
    let mut w = World::linked(Setup::flex(2));
    let mark = w.mark();
    w.change(|s| s.flex_radio_address = Some("192.0.2.7".into()));
    not_live(&w, mark, A);
    not_live(&w, mark, B);
    w.until("the search", 2000, |w| searches(w, mark) == 1);
    let mut closed = closed_slices(&w, mark);
    closed.sort_unstable();
    assert_eq!(closed, ['A', 'B']);
    assert_eq!(w.happened(mark, &Event::FlexClose), 1);
    assert!(w.rc.link_closed(), "a search is no link");
    w.until_ready();
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 1));
    assert_eq!(w.rc.attached_letters(), [A, B]);
    let places = w.since(mark, |_, e| match e {
        Event::FlexSearch(place) => Some(place.flex_radio_address.clone()),
        _ => None,
    });
    assert_eq!(places, [Some("192.0.2.7".to_owned())]);
}

// Factor: searchAt=radioSettingsChanged
// Proves: TC-009-003-E
#[test]
fn a_change_of_the_radio_settings_begins_the_row_of_failures_anew() {
    let mut w = World::new(Setup::flex(1));
    w.flex
        .set(|f| f.attempt_fails = Some(SessionEnd::RadioNotFound));
    w.in_service();
    w.until("a longer wait", 30_000, |w| {
        w.rc.retry_after_ms() == Some(wait_ms(2))
    });
    let mark = w.mark();
    w.change_radio_settings();
    w.until("the next attempt", 1000, |w| attempts(w, mark).len() == 1);
    w.until("its failure", 1000, |w| w.rc.retry_after_ms().is_some());
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
    assert_eq!(searches(&w, mark), 1);
}

// Factor: searchAt=changedDuringSearch
// Proves: TC-009-003-P
#[test]
fn a_change_in_the_first_search_begins_the_search_of_the_new_settings() {
    let mut w = World::new(Setup::flex(1));
    w.flex.set(|f| f.search_ms = 1000);
    let mark = w.mark();
    w.in_service();
    w.run_ms(500);
    w.change(|s| s.flex_radio_address = Some("192.0.2.7".into()));
    w.run_ms(800);
    let made = attempts(&w, mark).len();
    assert_eq!(made, 0, "the first search counts for nothing");
    w.until_ready();
    let places = w.since(mark, |_, e| match e {
        Event::FlexSearch(place) => Some(place.flex_radio_address.clone()),
        _ => None,
    });
    assert_eq!(places, [None, Some("192.0.2.7".to_owned())]);
    assert_eq!(attempts(&w, mark).len(), 1);
}

// Factor: searchAt=sameRadioNamedAgain
// Proves: TC-009-003-P
#[test]
fn the_same_radio_named_again_leaves_the_link() {
    let mut w = World::linked(Setup::flex(1));
    let mark = w.mark();
    w.name_radio(Some(flex_choice()));
    w.run_ms(10_000);
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (0, 0));
    assert_eq!(w.happened(mark, &Event::FlexClose), 0);
    assert_eq!(closed_slices(&w, mark), []);
}

/// The link of a radio through CAT has gone missing and the radio is off, until several attempts in
/// a row have failed.
#[track_caller]
fn missing_after_several_failures() -> World {
    let mut w = World::linked(Setup::cat());
    until_live(&mut w);
    let mark = w.mark();
    w.radio.set(|r| r.answers_at = None);
    w.until("a longer wait", 60_000, |w| {
        w.rc.retry_after_ms() == Some(wait_ms(2))
    });
    assert!(w.rc.link_closed(), "the close has ended");
    assert_eq!(w.halt_causes(mark), []);
    stays_live(&w, mark);
    w
}

/// The slice of A is live, and since the mark receive was told nothing else.
#[track_caller]
fn stays_live(w: &World, mark: usize) {
    assert!(w.slice(A).slice_live);
    let given = live_given(w, mark, A);
    assert!(given.iter().all(|live| *live), "{given:?}");
}

/// Each sliceLive the station's receive was given since the mark.
fn live_given(w: &World, mark: usize, letter: StationLetter) -> Vec<bool> {
    w.since(mark, |_, e| match e {
        Event::SliceAudio(l, values) if *l == letter => Some(values.slice_live),
        _ => None,
    })
}

/// The slice, live at the mark, is not live, and receive was told so and nothing else since.
#[track_caller]
fn not_live(w: &World, mark: usize, letter: StationLetter) {
    assert!(!w.slice(letter).slice_live, "{letter:?}");
    let given = live_given(w, mark, letter);
    assert!(!given.is_empty(), "{letter:?}: receive is told");
    assert!(given.iter().all(|live| !live), "{letter:?}: {given:?}");
}

/// Until the slice of A becomes live for the first time since the mark, and stops there.
#[track_caller]
fn until_live_again(w: &mut World, mark: usize) {
    w.until("the slice live again", 30_000, |w| {
        live_given(w, mark, A).contains(&true)
    });
    assert!(w.slice(A).slice_live);
}

/// The radio through CAT stands on another band from now on, and its exchanges take long enough
/// for each to be seen.
fn on_another_band_and_slow(w: &World) {
    w.radio.set(|r| {
        r.dial_hz = DIAL_80M_FT8;
        r.exchange_ms = 100;
    });
}

/// The slice of A becomes live when the first poll of the new link and its settings back have
/// ended: not before, and nothing holds it back after ('CL-008-04', 'CL-005-15').
#[track_caller]
fn live_once_the_first_poll_has_ended(w: &mut World, mark: usize) {
    until_live_again(w, mark);
    // Each exchange ended on the last link opened.
    let ended = w.since(mark, |at, e| match e {
        Event::Exchange(HamlibExchange::Open { .. }, _) => Some(None),
        Event::ExchangeEnd(exchange, _) => Some(Some((at, kind(exchange)))),
        _ => None,
    });
    let opened = ended.iter().rposition(Option::is_none).expect("a new link");
    let ended: Vec<(i64, X)> = ended[opened + 1..].iter().copied().flatten().collect();
    // Every value kept is read; no output power is, since the band has no entry ('CL-044-12').
    for of in [
        X::ReadFrequency,
        X::ReadRadioMode,
        X::ReadSplit,
        X::ReadVox,
        X::SetFrequency,
    ] {
        let has_ended = ended.iter().any(|(_, x)| *x == of);
        assert!(has_ended, "live before the end of {of:?}: {ended:?}");
    }
    let (last, _) = ended[ended.len() - 1];
    let held_back = w.clock.passed_ms() - last;
    assert!(held_back <= SOON_MS, "live {held_back} ms after the poll");
}

/// The same, and the radio then has the dial of its station.
#[track_caller]
fn live_with_the_wanted_dial(w: &mut World, mark: usize) {
    live_once_the_first_poll_has_ended(w, mark);
    assert_eq!(w.radio.state.borrow().dial_hz, DIAL_20M_FT8);
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(DIAL_20M_FT8));
}

/// The rule for a loss alone: until the first poll of the new link has ended, and after it.
// Factor: linkEvent=linkMissing radioKind=cat; the settings not changed, from the requirement
// Proves: TC-009-003-N
#[test]
fn a_link_lost_and_made_again_without_a_change_of_the_settings_stays_live() {
    let mut w = missing_after_several_failures();
    on_another_band_and_slow(&w);
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 115_200)));
    let mark = w.mark();
    w.until("the first poll", 30_000, |w| {
        stays_live(w, mark);
        w.not_ready().is_empty() && w.radio.state.borrow().dial_hz == DIAL_20M_FT8
    });
    w.run_ms(5000);
    stays_live(&w, mark);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: searchAt=radioSettingsChanged radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_change_of_the_settings_of_a_linked_radio_over_cat_is_live_after_the_new_first_poll() {
    let mut w = World::linked(Setup::cat());
    until_live(&mut w);
    let mark = w.mark();
    w.change_radio_settings();
    not_live(&w, mark, A);
    on_another_band_and_slow(&w);
    live_with_the_wanted_dial(&mut w, mark);
    let course = w.kinds_of(mark, &[X::Open, X::Close]);
    assert_eq!(course[0], X::Close, "the link that was there is closed");
    assert_eq!(w.halt_causes(mark), []);
}

/// The link was lost, and the slice stayed live: the change comes in the opening of the next link,
/// and in its first poll.
// Factor: searchAt=radioSettingsChanged radioKind=cat linkEvent=linkMissing moment=connecting; from the requirement
// Proves: TC-009-003-E
#[test]
fn a_change_of_the_settings_while_a_link_over_cat_is_being_made_is_live_after_the_new_first_poll() {
    for in_work in [X::Open, X::ReadVox] {
        let mut w = World::linked(Setup::cat());
        until_live(&mut w);
        let lost = w.mark();
        w.radio.once(X::ReadFrequency, Does::NoAnswer);
        w.until("the link missing", 3000, |w| {
            w.rc.retry_after_ms().is_some()
        });
        on_another_band_and_slow(&w);
        w.until("the link being made", 10_000, |w| {
            w.count(lost, X::Open) == 1 && w.radio.in_work(in_work)
        });
        stays_live(&w, lost);
        let mark = w.mark();
        w.change_radio_settings();
        not_live(&w, mark, A);
        live_with_the_wanted_dial(&mut w, mark);
        assert!(w.count(mark, X::Open) >= 1, "{in_work:?}: a new link");
        assert_eq!(w.halt_causes(lost), [], "{in_work:?}");
    }
}

/// Refused, or taken without effect.
// Factor: searchAt=changedWhileLinkMissing radioKind=cat linkEvent=linkMissing; a dial not taken, from the requirement
// Proves: TC-009-003-N
#[test]
fn a_radio_over_cat_that_does_not_take_its_dial_is_live_after_the_first_poll_and_refused() {
    for does in [Does::Fails(ExchangeFailure::Rejected), Does::TakesOnly] {
        let mut w = missing_after_several_failures();
        on_another_band_and_slow(&w);
        w.radio.set(|r| r.answers_at = Some((COM4.into(), 115_200)));
        w.radio.always(X::SetFrequency, does.clone());
        let mark = w.mark();
        w.change_radio_settings();
        not_live(&w, mark, A);
        live_once_the_first_poll_has_ended(&mut w, mark);
        let slice = w.slice(A);
        assert_eq!(slice.actual_dial_frequency_hz, Some(DIAL_80M_FT8));
        assert!(slice.value_not_set_back, "{does:?}");
        assert_eq!(w.halt_causes(mark), [HaltCause::RadioDiffers], "{does:?}");
        w.until_ready();
        let asked = w.mark();
        w.send(A);
        w.until("the refusal", 32_000, |w| !w.refusals(asked, A).is_empty());
        assert_eq!(w.refusals(asked, A)[0], TransmitterRefusal::RadioNotReady);
        assert_eq!(w.count(mark, X::Key), 0, "{does:?}");
        assert!(w.slice(A).slice_live, "{does:?}: it stays live");
    }
}

/// The time of each setting of a dial on a FlexRadio.
fn dials_set(w: &World, mark: usize) -> Vec<i64> {
    w.since(mark, |at, e| match e {
        Event::Flex(FlexCommand::TuneSlice {
            dial_frequency_hz: Some(_),
            ..
        }) => Some(at),
        _ => None,
    })
}

// Factor: searchAt=changedWhileLinkMissing linkEvent=linkMissing; on a FlexRadio, from the requirement
// Proves: TC-009-003-P
#[test]
fn a_change_of_the_settings_while_a_flex_radio_is_missing_is_live_after_the_new_setup() {
    let mut w = World::linked(Setup::flex(2));
    let lost = w.mark();
    w.flex.ends(SessionEnd::TransportLost);
    w.run_ms(SOON_MS);
    assert!(w.rc.link_closed());
    for letter in [A, B] {
        assert!(w.slice(letter).slice_live, "{letter:?}: a loss alone");
    }
    let command_ms = 100;
    w.flex.set(|f| {
        f.command_ms = command_ms;
        f.slices.values_mut().for_each(|s| s.dial_hz = DIAL_80M_FT8);
    });
    let mark = w.mark();
    w.change_radio_settings();
    not_live(&w, mark, A);
    not_live(&w, mark, B);
    until_live_again(&mut w, mark);
    let set = dials_set(&w, mark);
    assert_eq!(set.len(), 2, "each slice has its dial set");
    let since_last = w.clock.passed_ms() - set[1];
    assert!(since_last >= command_ms, "live {since_last} ms after it");
    assert_eq!(live_given(&w, mark, B).last(), Some(&true));
    assert_eq!((searches(&w, mark), attempts(&w, mark).len()), (1, 1));
    assert_eq!(w.rc.attached_letters(), [A, B]);
    assert_eq!(w.halt_causes(lost), []);
}

/// The settings change while the setup reads its last slice, which the radio loses meanwhile: that
/// setup ends well, and its link is not the new one.
// Factor: searchAt=radioSettingsChanged linkEvent=linkMissing moment=connecting; from the requirement
// Proves: TC-009-003-E
#[test]
fn a_change_of_the_settings_at_the_end_of_a_setup_leaves_no_slice_live_on_that_link() {
    let mut w = World::linked(Setup::flex(2));
    w.flex.set(|f| f.command_ms = 500);
    let lost = w.mark();
    w.flex.ends(SessionEnd::TransportLost);
    w.until("the reading of the last slice", 20_000, |w| {
        w.flex_count(lost, |c| *c == FlexCommand::ReadSlice('B')) == 1
    });
    stays_live(&w, lost);
    let mark = w.mark();
    w.flex.slice_goes('B');
    w.change_radio_settings();
    w.until("the attempt of the new settings", 20_000, |w| {
        not_live(w, mark, A);
        attempts(w, mark).len() == 1
    });
    until_live_again(&mut w, mark);
    assert_eq!(w.halt_causes(lost), []);
}

// Factor: searchAt=changedWhileLinkMissing radioKind=cat linkEvent=linkMissing
// Proves: TC-009-003-P
#[test]
fn a_change_of_the_radio_settings_while_the_link_is_missing_connects_at_once_and_is_live_after_the_first_poll(
) {
    let mut w = missing_after_several_failures();
    // The first poll of the new link takes long enough to be seen.
    on_another_band_and_slow(&w);
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 115_200)));
    let mark = w.mark();
    let changed_at = w.clock.passed_ms();
    w.change_radio_settings();
    not_live(&w, mark, A);
    w.step();
    w.until("the new link", 5000, |w| {
        assert_eq!(w.rc.retry_after_ms(), None, "the attempt does not fail");
        not_live(w, mark, A);
        !w.not_ready().contains(&RadioNotReady::LinkMissing)
    });
    let at_kept = (COM4.to_owned(), 115_200);
    let asked = opens(&w, mark);
    assert_eq!(asked, [at_kept.clone(), at_kept], "a search, one attempt");
    assert!(w.times_of(mark, X::Open)[0] - changed_at <= SOON_MS);
    live_with_the_wanted_dial(&mut w, mark);
    let live = w.mark();
    w.run_ms(5000);
    stays_live(&w, live);
    assert!(w.not_ready().is_empty());
    assert_eq!(w.count(mark, X::Open), 2, "one attempt");
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: searchAt=changedWhileLinkMissing radioKind=cat linkEvent=linkMissing
// Proves: TC-009-003-E
#[test]
fn a_change_while_the_link_is_missing_begins_the_row_of_failures_anew() {
    let mut w = missing_after_several_failures();
    let mark = w.mark();
    w.change_radio_settings();
    w.run_ms(SOON_MS);
    assert_eq!(w.rc.retry_after_ms(), None, "at once");
    w.until("the failure of its attempt", 30_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
    let mut asked = port_rates(&Setup::cat(), COM4, None);
    asked.push((COM4.to_owned(), 115_200));
    assert_eq!(opens(&w, mark), asked, "a search, one attempt");
    not_live(&w, mark, A);
    assert_eq!(w.halt_causes(mark), []);
}

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn the_radio_is_polled_and_while_keyed_only_its_meters_are_read() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    let polls = 20;
    w.run_ms(polls * link_times::POLL_MS);
    for read in [X::ReadFrequency, X::ReadRadioMode, X::ReadTransmitting] {
        let made = w.count(mark, read) as i64;
        assert!((polls - 1..=polls + 1).contains(&made), "{read:?}: {made}");
    }
    w.on_the_air(A);
    w.run_ms(keying_limits::SWITCH_MAX_MS);
    let mark = w.mark();
    w.until("the end of the audio", 15_000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
    let kinds = w.kinds(mark);
    assert!(!kinds.is_empty());
    let others = kinds.iter().filter(|x| **x != X::ReadMeter).count();
    let release = kinds.iter().filter(|x| **x == X::Release).count();
    assert_eq!(others, release, "{kinds:?}");
}

// Proves: TC-009-003-E
#[test]
fn at_most_six_slices_offered_are_counted() {
    for (offered, counted) in [(5, 5), (6, 6), (8, 6)] {
        let mut radio = flex_choice();
        radio.slices_offered = offered;
        let mut w = World::new(Setup::flex(1).with(|s| s.radio = Some(radio.clone())));
        w.flex.set(|f| f.found = Ok(radio));
        assert_eq!(w.rc.slices_offered(), counted, "named");
        w.link();
        assert_eq!(w.rc.slices_offered(), counted, "found");
    }
}

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn every_rig_of_hamlib_is_given_in_its_order() {
    let mut setup = Setup::cat();
    setup.rigs = vec![
        rig(9, "Z", 1000),
        rig(1, "A", 1000),
        rig(3073, "IC-7300", 1000),
    ];
    setup.rigs[0].rig.on_serial_port = false;
    let given: Vec<_> = setup.rigs.iter().map(|r| r.rig.clone()).collect();
    let w = World::new(setup);
    assert_eq!(w.rc.hamlib_rigs(), given);
}

// Factor: radioKind=cat
// Proves: TC-009-003-N
#[test]
fn a_radio_has_the_data_radio_mode_only_where_both_its_lists_name_it() {
    for (in_ranges, in_filters) in [(true, true), (true, false), (false, true)] {
        let mut w = World::new(Setup::cat());
        w.radio.set(|r| {
            r.capabilities.data_mode_in_ranges = in_ranges;
            r.capabilities.data_mode_in_filters = in_filters;
        });
        w.link();
        let has = w.rc.abilities().contains(&RadioAbility::DataRadioMode);
        assert_eq!(has, in_ranges && in_filters, "{in_ranges} {in_filters}");
        assert!(w.rc.abilities().contains(&RadioAbility::KeyOverLink));
    }
}

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn the_ranges_of_both_lists_count_once() {
    let (low, high) = (range(1_800_000, 2_000_000), range(50_000_000, 54_000_000));
    let both = range(7_000_000, 7_300_000);
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| {
        r.capabilities = capabilities();
        r.capabilities.rx_range_lists = [vec![high, both], vec![both, low]];
        r.capabilities.tx_range_lists = [vec![both, high], vec![low, both]];
    });
    w.link();
    let dial_range = Some(range(low.low_hz, high.high_hz));
    assert_eq!(w.rc.dial_range(), dial_range);
    let mut tx: Vec<(i64, i64)> =
        w.rc.tx_ranges()
            .iter()
            .map(|r| (r.low_hz, r.high_hz))
            .collect();
    tx.sort_unstable();
    let once = [low, both, high].map(|r| (r.low_hz, r.high_hz));
    assert_eq!(tx, once);
}

// Factor: radioKind=cat
// Proves: TC-009-003-E
#[test]
fn a_dial_that_is_not_read_leaves_the_radio_not_found() {
    let unavailable = Does::Fails(ExchangeFailure::Unavailable);
    let mut w = World::new(Setup::cat());
    w.radio.always(X::ReadFrequency, unavailable);
    w.in_service();
    w.until("the end of the search", 60_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(w.rc.radio_found(), None);
    assert_eq!(w.rc.attached_letters(), []);
}

// ---------------------------------------------------------------------------------------------
// keptPlace: the place where the radio through CAT last answered (catPlace).

// Factor: radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_through_cat_found_is_kept_where_it_answered() {
    let mut w = World::new(Setup::cat());
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 9600)));
    w.link();
    let kept = kept_at(COM4, 9600);
    assert_eq!(kept_places(&w, 0), [Some(kept.clone())]);
    assert_eq!(w.settings.cat_place, Some(kept));
}

// Factor: radioKind=cat
// Proves: TC-009-003-N
#[test]
fn a_change_of_the_cat_place_connects_nothing_anew() {
    let mut w = World::linked(Setup::cat());
    let mark = w.mark();
    w.change(|s| s.cat_place = Some(kept_at("COM5", 9600)));
    w.run_ms(10_000);
    assert_eq!(w.kinds_of(mark, &[X::Open, X::Close]), []);
    assert_eq!(ports_read(&w, mark), 0, "no search");
    assert!(w.not_ready().is_empty());
    assert_eq!(w.rc.attached_letters(), [A]);
}

// Factor: keptPlace=answersAtKeptPlace radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_that_answers_at_the_kept_place_is_asked_there_only() {
    let setup = Setup::cat();
    let kept_rate = model_rates(&setup)[2];
    let mut w = World::new(setup.with(|s| s.cat_place = Some(kept_at("COM5", kept_rate))));
    ports_are(&w, vec![port(COM4), port("COM5")]);
    radio_at(&w, &[COM4, "COM5"], Some(("COM5", kept_rate)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    w.run_ms(1000);
    let asked = opens(&w, mark);
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|at| *at == ("COM5".to_owned(), kept_rate)),
        "{asked:?}"
    );
    assert_eq!(kept_places(&w, mark), [], "the place is kept as it is");
}

// Factor: keptPlace=keptPortRenamed radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_kept_port_with_a_new_name_is_found_at_its_container_and_kept_with_its_name() {
    let (container, parent) = (
        Some("{radio's container}"),
        Some("USB\\VID_0C26&PID_0036\\1"),
    );
    let kept = CatPlace {
        serial_port: COM4.into(),
        ..place_of(&port_at("COM9", container, parent), 115_200)
    };
    let mut w = World::new(Setup::cat().with(|s| s.cat_place = Some(kept)));
    let renamed = port_at("COM9", container, parent);
    // COM4 is now a port of another device.
    ports_are(&w, vec![port(COM4), renamed.clone()]);
    radio_at(&w, &[COM4, "COM9"], Some(("COM9", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    assert_eq!(opens(&w, mark)[0], ("COM9".to_owned(), 115_200));
    let new = place_of(&renamed, 115_200);
    assert_eq!(kept_places(&w, mark), [Some(new.clone())]);
    assert_eq!(w.settings.cat_place, Some(new));
}

// Factor: keptPlace=keptPortRenamed radioKind=cat
// Proves: TC-009-003-E
#[test]
fn a_kept_usb_parent_is_compared_without_regard_to_case() {
    let read = port_at(
        "COM8",
        Some("{another container}"),
        Some("USB\\VID_10C4&PID_EA60\\R1"),
    );
    let kept = CatPlace {
        container: None,
        usb_parent: Some("usb\\vid_10c4&pid_ea60\\r1".into()),
        serial_port: COM4.into(),
        serial_rate: 115_200,
    };
    let mut w = World::new(Setup::cat().with(|s| s.cat_place = Some(kept)));
    ports_are(&w, vec![port(COM4), read.clone()]);
    radio_at(&w, &[COM4, "COM8"], Some(("COM8", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    assert_eq!(opens(&w, mark)[0], ("COM8".to_owned(), 115_200));
    let new = place_of(&read, 115_200);
    assert_eq!(
        kept_places(&w, mark),
        [Some(new)],
        "kept with the value read"
    );
}

// Factor: keptPlace=keptPortRenamed radioKind=cat
// Proves: TC-009-003-E
#[test]
fn a_kept_usb_parent_that_names_a_root_hub_finds_no_port_and_the_name_decides() {
    let hub = "USB\\ROOT_HUB30\\4&2B7F2A9C&0&0";
    let kept = CatPlace {
        container: None,
        usb_parent: Some(hub.into()),
        serial_port: "COM6".into(),
        serial_rate: 115_200,
    };
    let mut w = World::new(Setup::cat().with(|s| s.cat_place = Some(kept)));
    let at_hub = port_at(
        COM4,
        Some("{container of COM4}"),
        Some(hub.to_lowercase().as_str()),
    );
    ports_are(&w, vec![at_hub, port("COM6")]);
    radio_at(&w, &[COM4, "COM6"], Some(("COM6", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    assert_eq!(opens(&w, mark)[0], ("COM6".to_owned(), 115_200));
}

// Factor: keptPlace=twoPortsAtPlace radioKind=cat
// Proves: TC-009-003-P
#[test]
fn of_two_ports_at_the_kept_place_the_one_of_its_name_is_asked_first() {
    let (container, parent) = (
        Some("{radio's container}"),
        Some("USB\\VID_10C4&PID_EA70\\2"),
    );
    let (first, second) = (
        port_at("COM5", container, parent),
        port_at("COM6", container, parent),
    );
    let kept = place_of(&second, 115_200);
    let mut w = World::new(Setup::cat().with(|s| s.cat_place = Some(kept)));
    ports_are(&w, vec![port(COM4), first, second]);
    radio_at(&w, &[COM4, "COM5", "COM6"], Some(("COM6", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    assert_eq!(opens(&w, mark)[0], ("COM6".to_owned(), 115_200));
    assert_eq!(kept_places(&w, mark), [], "the place is kept as it is");
}

// Factor: keptPlace=keptByNameOnly radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_place_kept_by_its_name_alone_asks_the_port_of_that_name_first() {
    let kept = CatPlace {
        container: None,
        usb_parent: None,
        serial_port: "COM6".into(),
        serial_rate: 115_200,
    };
    let mut w = World::new(Setup::cat().with(|s| s.cat_place = Some(kept)));
    ports_are(&w, vec![port(COM4), port("COM5"), port("COM6")]);
    radio_at(&w, &[COM4, "COM5", "COM6"], Some(("COM6", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    assert_eq!(opens(&w, mark)[0], ("COM6".to_owned(), 115_200));
    let read = Some(kept_at("COM6", 115_200));
    assert_eq!(kept_places(&w, mark), [read], "kept with the place read");
}

// Factor: keptPlace=noAnswerAtKeptPlace radioKind=cat
// Proves: TC-009-003-P
#[test]
fn a_radio_not_at_the_kept_place_is_searched_without_asking_there_again() {
    let setup = Setup::cat();
    let kept_rate = model_rates(&setup)[2];
    let mut expected = vec![(COM4.to_owned(), kept_rate)];
    expected.extend(port_rates(&setup, COM4, Some(kept_rate)));
    expected.push(("COM5".to_owned(), 115_200));
    let mut w = World::new(setup.with(|s| s.cat_place = Some(kept_at(COM4, kept_rate))));
    ports_are(&w, vec![port(COM4), port("COM5")]);
    radio_at(&w, &[COM4, "COM5"], Some(("COM5", 115_200)));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    let asked = opens(&w, mark);
    assert_eq!(asked[..expected.len()], expected[..], "the search");
    let after = &asked[expected.len()..];
    assert!(
        after.iter().all(|at| *at == ("COM5".to_owned(), 115_200)),
        "the attempt asks where the search found it: {after:?}"
    );
    let new = kept_at("COM5", 115_200);
    assert_eq!(kept_places(&w, mark), [Some(new.clone())]);
    assert_eq!(w.settings.cat_place, Some(new));
}

// Factor: radioKind=cat
// Proves: TC-009-003-E
#[test]
fn a_kept_place_without_a_port_leaves_the_search_in_its_order() {
    let setup = Setup::cat();
    let expected = port_rates(&setup, COM4, None);
    let mut w = World::new(setup.with(|s| s.cat_place = Some(kept_at("COM7", 115_200))));
    let mark = w.mark();
    w.in_service();
    w.until_ready();
    let asked = opens(&w, mark);
    assert_eq!(asked[0], expected[0], "{asked:?}");
    let found = Some(kept_at(COM4, expected[0].1));
    assert_eq!(kept_places(&w, mark), [found], "kept where it answered");
}

// Factor: keptPlace=afterSearchFoundNone radioKind=cat searchOutcome=namedNotFound
// Proves: TC-009-003-P
#[test]
fn a_radio_switched_on_after_a_search_that_found_none_is_linked_at_the_kept_place() {
    let setup = Setup::cat();
    let search = port_rates(&setup, COM4, None);
    let mut w = World::new(setup.with(|s| s.cat_place = Some(kept_at(COM4, 115_200))));
    w.radio.set(|r| r.answers_at = None);
    let mark = w.mark();
    w.in_service();
    w.until("the search's last open", 30_000, |w| {
        opens(w, mark).len() == search.len()
    });
    assert_eq!(
        opens(&w, mark),
        search,
        "the kept place first, then the others"
    );
    let searched = w.mark();
    assert_eq!(w.rc.dial_range(), None, "no radio has answered yet");
    // Switched on while the search asks its last rate.
    w.radio.set(|r| r.answers_at = Some((COM4.into(), 115_200)));
    w.until("the link", 30_000, |w| {
        assert_eq!(w.rc.retry_after_ms(), None, "the attempt does not fail");
        w.rc.attached_letters() == [A]
    });
    assert_eq!(
        opens(&w, searched),
        [(COM4.to_owned(), 115_200)],
        "no search"
    );
    assert_eq!(ports_read(&w, searched), 1, "the attempt reads the ports");
    let mut abilities = every_ability();
    abilities.push(RadioAbility::DataRadioMode);
    assert_eq!(w.rc.abilities(), abilities, "of the radio linked");
    let received = capabilities().rx_range_lists[0][0];
    assert_eq!(w.rc.dial_range(), Some(received));
}

// Factor: keptPlace=afterSearchFoundNone radioKind=cat searchOutcome=namedNotFound
// Proves: TC-009-003-E
#[test]
fn after_a_search_that_found_none_a_kept_place_without_a_port_fails_at_once() {
    let setup = Setup::cat();
    let search = port_rates(&setup, COM4, None);
    let mut w = World::new(setup.with(|s| s.cat_place = Some(kept_at("COM7", 115_200))));
    w.radio.set(|r| r.answers_at = None);
    let mark = w.mark();
    w.in_service();
    w.until("the first failure", 30_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    assert_eq!(opens(&w, mark), search, "the search alone asks");
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
}

// Factor: keptPlace=noneKeptAfterSearchFoundNone radioKind=cat searchOutcome=namedNotFound
// Proves: TC-009-003-P
#[test]
fn without_a_kept_place_the_attempt_after_a_search_that_found_none_fails_at_once() {
    let setup = Setup::cat();
    let search = port_rates(&setup, COM4, None);
    let mut w = World::new(setup);
    w.radio.set(|r| r.answers_at = None);
    let mark = w.mark();
    w.in_service();
    w.until("the first failure", 30_000, |w| {
        w.rc.retry_after_ms().is_some()
    });
    let failed_at = w.clock.passed_ms();
    assert_eq!(opens(&w, mark), search, "the attempt asks nowhere");
    assert_eq!(w.rc.retry_after_ms(), Some(FIRST_WAIT_MS));
    let last_close = *w
        .times_of(mark, X::Close)
        .last()
        .expect("the search's close");
    assert!(
        failed_at - last_close <= SOON_MS,
        "at once: {} ms after the search",
        failed_at - last_close
    );
    w.until("the next attempt", FIRST_WAIT_MS + 1000, |w| {
        opens(w, mark).len() > search.len()
    });
    let next = w.times_of(mark, X::Open)[search.len()];
    let wait = next - failed_at;
    assert!(
        (FIRST_WAIT_MS - STEP_MS..=FIRST_WAIT_MS + SOON_MS).contains(&wait),
        "{wait} ms of {FIRST_WAIT_MS}"
    );
    assert_eq!(kept_places(&w, mark), []);
}

// Factor: keptPlace=attemptAtKeptPlace radioKind=cat linkEvent=linkMissing
// Proves: TC-009-003-P
#[test]
fn a_link_that_goes_missing_is_made_again_at_the_kept_place_without_a_search() {
    let mut w = World::new(Setup::cat());
    ports_are(&w, vec![port(COM4), port("COM5")]);
    radio_at(&w, &[COM4, "COM5"], Some(("COM5", 115_200)));
    w.link();
    assert_eq!(w.settings.cat_place, Some(kept_at("COM5", 115_200)));
    let mark = w.mark();
    w.port_fails();
    w.until_ready();
    assert_eq!(opens(&w, mark), [("COM5".to_owned(), 115_200)]);
    assert_eq!(ports_read(&w, mark), 1, "the attempt reads the ports");
    assert_eq!(kept_places(&w, mark), [], "the place is kept as it is");
    assert_eq!(w.halt_causes(mark), []);
}

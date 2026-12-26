//! TC-009-019: the exchanges through the linked Hamlib with the radio ('CL-008-06').
//!
//! The radio is the IC-7300 simulator. These tests run only in the suite hamlib-simulator, one
//! after the other, while the tester holds the reservation of the simulator. Needed:
//! 1. a com0com pair whose end named in `WSJT_RUST_TEST_SIMULATOR_PORT` is free: no station and no
//!    other program has it open;
//! 2. the IC-7300 simulator, set to 115200 baud and CI-V address 94, with its RF power at the
//!    lowest. Its transport on the pair's other end is started (`transport_start`) when the test
//!    says so: a deployed simulator can lose its transport when the tests' end is closed, so it is
//!    asked for again at each opening;
//! 3. what a test asks for in a line `TESTER:` on the error stream, done within TESTER_MS.
//!
//! Each test asks the radio itself over CI-V before and after the product (common::civ) and leaves
//! it released on 14.074 MHz. Without the port before the product starts, without an answer of the
//! simulator, or where the test's own look shows that a step was not done, it ends as inconclusive.
//!
//! On the real IC-7300 (common::real), at the rate of `WSJT_RUST_TEST_RADIO_BAUD`, the tests of the readings, the dial set, the key and the
//! release, the meters and the search run, each under the guard of common::civ that sets the
//! radio back; those that need a fault of the simulator or a dial turned by the tester skip.

mod common;

use std::time::{Duration, Instant};

use common::real::{baud, port, skips_on_the_real_radio, tester, wake_the_radio, TESTER_MS};
use common::shack::radio::{kind, X};
use common::shack::{
    working_frequency, Setup, World, A, DIAL_20M_FT8, DIAL_20M_FT8_OTHER, DIAL_40M_FT8,
};
use common::{civ, comes, ends, ends_beside_a_silent_radio, linked, steps, Log};

/// Why a test of a fault of the simulator skips on the real radio.
const NEEDS_A_FAULT: &str = "needs a fault of the IC-7300 simulator";
use wsjt_rust_radiocontroller::{
    cat_link, keying_limits, link_times, HaltCause, HamlibAnswer, HamlibExchange, Meter,
    RadioAbility, RadioNotReady,
};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_transmit::TransmitterRefusal::RadioNotReady as NotReady;
use wsjt_rust_transmit::TransmitterUse::ForMessage;

const DIAL_HZ: u64 = 14_074_000;

fn frequencies(log: &Log, mark: usize) -> Vec<f64> {
    let answers = log.answers(mark, X::ReadFrequency);
    let hz = answers.iter().map(|a| match a {
        HamlibAnswer::Frequency(hz) => *hz,
        other => panic!("no frequency: {other:?}"),
    });
    hz.collect()
}

#[track_caller]
fn none_failed(log: &Log) {
    let failed = log.failed(0);
    // Before the simulator's transport runs, an attempt finds nobody.
    let linked = log.since(0).iter().rposition(|e| {
        let open = matches!(e.exchange, HamlibExchange::Open { .. });
        open && e.answer().is_some()
    });
    let since = log.since(linked.expect("a port opened"));
    let failed_since = since.iter().filter(|e| matches!(&e.end, Some((_, Err(_)))));
    assert_eq!(failed_since.count(), 0, "{failed:#?}");
}

/// The tests' own way to the port. A port keeps the rate the last program left there, and a com0com
/// pair may carry data between two rates, so the rate is read back from Windows.
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn a_port_left_at_another_rate_is_opened_at_the_rate_given() {
    let _radio = civ::kept();
    let given = u32::try_from(baud()).expect("a rate in baud");
    let left = if given == 19_200 { 4_800 } else { 19_200 };
    civ::set_line(&civ::open_port(), left);
    let as_left = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\.\{}", port()))
        .expect("the port");
    assert_eq!(civ::line_of(&as_left).baud, left, "the port keeps its rate");
    drop(as_left);
    let opened = civ::open_port();
    let line = civ::line_of(&opened);
    let read_back = (line.baud, line.data_bits, line.parity, line.stop_bits);
    assert_eq!(read_back, (given, 8, 0, 0));
    drop(opened);
    civ::set_dial_hz(DIAL_HZ);
    assert_eq!(civ::dial_hz(), DIAL_HZ as f64, "the radio answers");
}

// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn a_poll_reads_the_dial_the_radio_has() {
    let _radio = civ::kept();
    let before_hz = DIAL_HZ + 300;
    civ::set_dial_hz(before_hz);
    let (mut w, log) = linked(Setup::cat(), None);
    let read = frequencies(&log, 0);
    assert_eq!(read[0], before_hz as f64, "the first answer of the radio");
    let mark = log.mark();
    w.run_ms(10 * link_times::POLL_MS);
    let polled = frequencies(&log, mark);
    assert!(polled.len() >= 8, "{polled:?}");
    let actual = w.slice(A).actual_dial_frequency_hz;
    assert_eq!(actual, polled.last().copied());
    assert!(!w.twin().transmitting.expect("read"));
    none_failed(&log);
    ends(w);
    assert_eq!(Some(civ::dial_hz()), actual);
    civ::set_dial_hz(DIAL_HZ);
}

// Factor: exchange=setting
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn a_dial_that_is_set_is_the_radios() {
    let _radio = civ::kept();
    civ::set_dial_hz(DIAL_HZ);
    let (mut w, log) = linked(Setup::cat(), None);
    let mark = log.mark();
    w.choose_band(A, "40m");
    w.until("the dial on 40 m", 5000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_40M_FT8)
    });
    let set = log.of(mark, X::SetFrequency);
    assert_eq!(set.len(), 1);
    assert_eq!(set[0].exchange, HamlibExchange::SetFrequency(DIAL_40M_FT8));
    assert_eq!(set[0].answer(), Some(&HamlibAnswer::Done));
    none_failed(&log);
    ends(w);
    assert_eq!(civ::dial_hz(), DIAL_40M_FT8);
    civ::set_dial_hz(DIAL_HZ);
}

/// The station goes from 14.074 to 14.090 MHz, both working frequencies of FT8 on 20 m.
// Factor: exchange=setting
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn another_working_frequency_chosen_on_the_band_is_the_radios_dial() {
    let _radio = civ::kept();
    civ::set_dial_hz(DIAL_HZ);
    let other = working_frequency(Ft8, "20m", DIAL_20M_FT8_OTHER);
    let setup = Setup::cat().with(|s| s.working_frequencies.push(other));
    let (mut w, log) = linked(setup, None);
    let mark = log.mark();
    w.choose_frequency(A, "20m", DIAL_20M_FT8_OTHER);
    w.until("the dial on 14.090 MHz", 5000, |w| {
        w.slice(A).actual_dial_frequency_hz == Some(DIAL_20M_FT8_OTHER)
    });
    let set = log.of(mark, X::SetFrequency);
    assert_eq!(set.len(), 1);
    let expected = HamlibExchange::SetFrequency(DIAL_20M_FT8_OTHER);
    assert_eq!(set[0].exchange, expected);
    assert_eq!(set[0].answer(), Some(&HamlibAnswer::Done));
    none_failed(&log);
    ends(w);
    assert_eq!(civ::dial_hz(), DIAL_20M_FT8_OTHER);
    civ::set_dial_hz(DIAL_HZ);
}

// Factor: exchange=keyAndRelease
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn the_radio_is_keyed_and_released_and_read_so() {
    let _radio = civ::keying();
    let (mut w, log) = linked(Setup::cat().direct(), None);
    let (mark, events) = (log.mark(), w.mark());
    w.keyed_for(A, ForMessage);
    w.run_ms(500);
    w.release(A, false);
    w.until_released();
    let after_key = log.since(mark);
    let at = |x: X| {
        let is = |e: &common::Exchanged| common::shack::radio::kind(&e.exchange) == x;
        after_key.iter().position(is).expect("the command")
    };
    let keyed = &after_key[at(X::Key)..at(X::Release)];
    let on = keyed
        .iter()
        .filter(|e| e.answer() == Some(&HamlibAnswer::Switch(true)));
    assert!(on.count() >= 1, "{keyed:#?}");
    let last = log.answers(mark, X::ReadTransmitting);
    assert_eq!(last.last(), Some(&HamlibAnswer::Switch(false)));
    assert_eq!(w.halt_causes(events), []);
    none_failed(&log);
    ends(w);
    assert!(!civ::transmitting());
}

// Factor: exchange=meterRead
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn the_meters_of_a_transmission_are_the_radios() {
    let _radio = civ::keying();
    let (mut w, log) = linked(Setup::cat().direct(), None);
    let mark = log.mark();
    w.transmission(A);
    let read = log.of(mark, X::ReadMeter);
    let level = |meter| {
        let of = read
            .iter()
            .find(|e| e.exchange == HamlibExchange::ReadMeter(meter));
        match of.expect("the meter is read").answer() {
            Some(HamlibAnswer::Level(level)) => *level,
            other => panic!("{meter:?}: {other:?}"),
        }
    };
    let (alc, po, swr) = (level(Meter::Alc), level(Meter::Po), level(Meter::Swr));
    assert!((0.0..=1.0).contains(&alc), "ALC {alc}");
    assert!((0.0..=1.0).contains(&po), "Po {po}");
    assert!(swr >= 1.0, "SWR {swr}");
    let meters = w.twin().meters.expect("the reading");
    assert_eq!(meters.alc, Some((alc * 100.0).round() as i64));
    assert_eq!(meters.po_pct, Some((po * 100.0).round() as i64));
    assert_eq!(meters.swr_times_ten, Some((swr * 10.0).round() as i64));
    assert!(!w.twin().meter_read_failed);
    ends(w);
    assert!(!civ::transmitting());
}

// Factor: exchange=search
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator or the real IC-7300; see common::real"]
fn the_search_finds_the_radio_named_by_its_dial() {
    let _radio = civ::kept();
    let (w, log) = linked(Setup::cat(), None);
    assert_eq!(w.rc.radio_found(), w.settings.radio.as_ref());
    assert!(!w.rc.radio_differs());
    let opened = log.of(0, X::Open);
    let last = opened.last().expect("a port opened");
    let HamlibExchange::Open {
        serial_port,
        serial_rate,
        ..
    } = &last.exchange
    else {
        panic!("{last:?}");
    };
    assert_eq!((serial_port.as_str(), *serial_rate), (port(), baud()));
    for ability in [
        RadioAbility::KeyOverLink,
        RadioAbility::SetPower,
        RadioAbility::Split,
        RadioAbility::DataRadioMode,
        RadioAbility::ReadAlc,
        RadioAbility::ReadPower,
        RadioAbility::ReadSwr,
    ] {
        assert!(w.rc.abilities().contains(&ability), "{ability:?}");
    }
    let dials = w.rc.dial_range().expect("its receive ranges");
    assert!((dials.low_hz..=dials.high_hz).contains(&(DIAL_20M_FT8 as i64)));
    ends(w);
}

/// Needed beside the above: when the test says so, the simulator takes the key command and does
/// not transmit, and reads as not transmitting; when it says so again, that fault is cleared.
// Factor: exchange=keyAndRelease radioDoes=keyNotCarriedOut
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator; runs in the suite hamlib-simulator"]
fn a_key_the_radio_does_not_carry_out_is_read_as_not_transmitting() {
    if skips_on_the_real_radio(NEEDS_A_FAULT) {
        return;
    }
    civ::the_simulator_answers_before_the_start();
    tester("fault_inject: the simulator takes the key command (1C 00 01) and stays in receive");
    until_a_key_gives(false);
    let (mut w, log) = linked(Setup::cat().direct(), None);
    let (mark, events) = (log.mark(), w.mark());
    w.request(A, ForMessage);
    let max_ms = 5 * keying_limits::SWITCH_MAX_MS;
    w.until("the refusal", max_ms, |w| !w.refusals(events, A).is_empty());
    w.run_ms(2 * keying_limits::SWITCH_MAX_MS);
    assert_eq!(log.answers(mark, X::Key)[0], HamlibAnswer::Done);
    let read = log.answers(mark, X::ReadTransmitting);
    assert!(!read.is_empty());
    let on = read.iter().filter(|a| **a == HamlibAnswer::Switch(true));
    assert_eq!(on.count(), 0, "read as not transmitting from the first on");
    assert_eq!(w.refusals(events, A), [NotReady]);
    assert_eq!(w.halt_causes(events), [HaltCause::RadioError]);
    assert!(w.not_ready().contains(&RadioNotReady::KeyNotConfirmed));
    ends(w);
    tester("fault_clear: the simulator transmits again at a key");
    until_a_key_gives(true);
}

/// Until the radio, keyed by the test itself, transmits or not. It is released after it.
#[track_caller]
fn until_a_key_gives(transmitting: bool) {
    let hangs = Instant::now() + Duration::from_millis(TESTER_MS as u64);
    loop {
        civ::key(true);
        let given = civ::transmitting();
        civ::key(false);
        if given == transmitting {
            return;
        }
        assert!(
            Instant::now() < hangs,
            "inconclusive: the simulator did not change: a key gives transmitting = {given}"
        );
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Needed beside the above: when the test says so, the dial of the simulator is turned to
/// 14.076500 MHz at the simulator, not over CAT.
// Factor: radioDoes=dialChangedAtRadio
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator; runs in the suite hamlib-simulator"]
fn a_dial_changed_at_the_radio_is_in_the_next_reading() {
    if skips_on_the_real_radio("needs the dial of the IC-7300 simulator turned by the tester") {
        return;
    }
    let changed_hz = 14_076_500.0;
    civ::the_simulator_answers_before_the_start();
    civ::set_dial_hz(DIAL_HZ);
    let (mut w, log) = linked(Setup::cat(), None);
    let mark = log.mark();
    tester("turn the dial of the simulator to 14.076500 MHz, at the simulator itself");
    let read = comes(&mut w, TESTER_MS, |_| {
        frequencies(&log, mark).contains(&changed_hz)
    });
    if !read {
        ends_beside_a_silent_radio(w);
        let of_set = |e: &common::Exchanged| kind(&e.exchange) == X::SetFrequency;
        let set = log.since(mark).iter().any(of_set);
        let why = steps::dial_not_read(changed_hz, civ::dial_hz(), set);
        panic!("{why}; since the request {}", last_exchanges(&log, mark));
    }
    let read = frequencies(&log, mark);
    let (last, before) = read.split_last().expect("readings");
    assert_eq!(*last, changed_hz);
    assert!(before.iter().all(|hz| *hz == DIAL_20M_FT8), "{before:?}");
    none_failed(&log);
    ends(w);
    civ::set_dial_hz(DIAL_HZ);
}

/// Has the tester make the simulator answer again when it is dropped, unless that was asked
/// already: a test that fails while the simulator is silent leaves it answering for the next.
struct AnswersAgain {
    asked: bool,
}

impl AnswersAgain {
    fn ask(&mut self) {
        tester("the simulator answers again");
        self.asked = true;
    }
}

impl Drop for AnswersAgain {
    fn drop(&mut self) {
        if !self.asked {
            self.ask();
        }
    }
}

/// What a time the test measures in the PC's own time may be late by: the steps of the test.
const SLACK: Duration = Duration::from_millis(100);

/// The exchanges since `mark` that failed, up to the close.
fn failed_before_the_close(log: &Log, mark: usize) -> Vec<common::Exchanged> {
    let mut failed = log.failed(mark);
    failed.retain(|e| kind(&e.exchange) != X::Close);
    failed
}

fn is_reading(exchange: &HamlibExchange) -> bool {
    matches!(
        kind(exchange),
        X::ReadFrequency
            | X::ReadRadioMode
            | X::ReadSplit
            | X::ReadSecondVfo
            | X::ReadTransmitting
            | X::ReadVox
            | X::ReadOutputPower
            | X::ReadMeter
    )
}

/// Until two readings of the dial with nothing set between them: the radio has every value of the
/// station. A set command without an answer would end the link at its first failure ('CL-008-06').
#[track_caller]
fn until_only_read(w: &mut World, log: &Log) {
    let mark = log.mark();
    w.until("a poll that sets nothing", TESTER_MS, |_| {
        let mut all = log.since(mark);
        all.retain(|e| e.answer().is_some());
        let last_set = all.iter().rposition(|e| !is_reading(&e.exchange));
        let since = &all[last_set.map_or(0, |at| at + 1)..];
        let dials = since
            .iter()
            .filter(|e| kind(&e.exchange) == X::ReadFrequency);
        dials.count() >= 2
    });
}

/// The radio stops answering under a link, with this time of the model for one answer. One call
/// of Hamlib can send several commands, each waiting the model's time, so it can last after the
/// exchange has ended with timeout; the next exchange, and the close, goes out when it has returned
/// ('CL-008-06'). The link goes missing at the last failed reading of the row, or before it when a
/// call has not returned connectMaxMs after its exchange has ended.
#[track_caller]
fn stops_answering(model_ms: Option<i64>) {
    civ::the_simulator_answers_before_the_start();
    let (mut w, log) = linked(Setup::cat(), model_ms);
    until_only_read(&mut w, &log);
    let (mark, events) = (in_work_or_mark(&log), w.mark());
    tester("the simulator answers nothing more, its transport still open");
    let mut silent = AnswersAgain { asked: false };
    let missing = comes(&mut w, TESTER_MS, |w| {
        log.look();
        w.not_ready().contains(&RadioNotReady::LinkMissing)
    });
    if !missing {
        ends_beside_a_silent_radio(w);
        let why = steps::link_not_missing(civ::answers_the_short_question());
        panic!("{why}; since the request {}", last_exchanges(&log, mark));
    }
    let connect_max = Duration::from_millis(link_times::CONNECT_MAX_MS as u64);
    until_closed_after(&mut w, &log, mark);
    let failed = failed_before_the_close(&log, mark);
    for exchange in &failed {
        assert!(is_reading(&exchange.exchange), "{exchange:?}");
        assert!(exchange.timed_out(), "{exchange:?}");
        assert!(exchange.took() <= connect_max + SLACK, "{exchange:?}");
    }
    let last = failed.last().expect("an exchange that failed");
    let last_ended = last.end.as_ref().expect("its end").0;
    let returned = last.returned.expect("its call returned before the close");
    let row = usize::try_from(cat_link::FAILED_READINGS).expect("a number of readings");
    let held = returned - last_ended >= connect_max - SLACK;
    assert!(
        failed.len() == row || failed.len() < row && held,
        "{row} failed readings, or a call that did not return: {failed:#?}"
    );
    let after = log.since(mark);
    let close = after
        .iter()
        .find(|e| e.begun >= returned && kind(&e.exchange) == X::Close)
        .expect("a close");
    let closing_max = keying_limits::CLOSING_RELEASE_MAX_MS;
    assert!(close.times.answer_max_ms <= closing_max, "{close:?}");
    assert!(close.begun - returned <= SLACK, "at once: {close:?}");
    let closed = close.end.as_ref().expect("its end").0;
    assert!(closed - returned <= connect_max, "{close:?}");
    if !held {
        // Asked for when the last reading had failed: its latest end counts from then.
        let lasted = closed - last_ended;
        assert!(lasted <= connect_max + SLACK, "{lasted:?}: {close:?}");
    }
    assert_eq!(w.halt_causes(events), [], "no fault");
    assert_eq!(w.not_ready(), [RadioNotReady::LinkMissing]);
    silent.ask();
    let again = log.mark();
    w.run_ms(1000);
    wake_the_radio();
    if !comes(&mut w, TESTER_MS, |w| w.not_ready().is_empty()) {
        ends_beside_a_silent_radio(w);
        let why = steps::link_not_back(civ::answers_the_short_question());
        panic!("{why}; since the request {}", last_exchanges(&log, again));
    }
    w.run_ms(1000);
    ends(w);
}

/// The last exchanges since `mark`, for a test that fails.
fn last_exchanges(log: &Log, mark: usize) -> String {
    let all = log.since(mark);
    let last = &all[all.len().saturating_sub(6)..];
    format!("{} exchanges, the last {last:#?}", all.len())
}

/// The mark of the log, or of the exchange still in work at it: the radio may fall silent while
/// that one waits for its answer, and it is the exchange that ends with timeout then.
fn in_work_or_mark(log: &Log) -> usize {
    let mark = log.mark();
    let last = log.since(mark.saturating_sub(1));
    let in_work = last.first().is_some_and(|e| e.end.is_none());
    mark - usize::from(in_work)
}

/// Until the link is closed. A call that outlasts its exchange can send several commands, each
/// waiting up to connectMaxMs (12.7 s were measured for one call on the IC-7300), and the close
/// comes only after it.
#[track_caller]
fn until_closed_after(w: &mut World, log: &Log, mark: usize) {
    let max_ms = 8 * link_times::CONNECT_MAX_MS;
    w.until("the link closed", max_ms, |_| {
        log.look();
        !log.of(mark, X::Close).is_empty()
    });
}

/// Needed beside the above: when the test says so, the simulator answers nothing more with its
/// port still open, and later answers again.
// Factor: radioDoes=noAnswer
// Proves: TC-009-019-P
#[test]
#[ignore = "needs the IC-7300 simulator; runs in the suite hamlib-simulator"]
fn a_radio_that_stops_answering_ends_each_exchange_and_then_the_link_is_closed() {
    if skips_on_the_real_radio(NEEDS_A_FAULT) {
        return;
    }
    stops_answering(None);
}

/// Needed as the test above.
// Factor: radioDoes=noAnswer
// Proves: TC-009-019-E
#[test]
#[ignore = "needs the IC-7300 simulator; runs in the suite hamlib-simulator"]
fn a_model_with_a_time_above_half_of_the_longest_is_closed_in_time_too() {
    if skips_on_the_real_radio(NEEDS_A_FAULT) {
        return;
    }
    stops_answering(Some(link_times::CONNECT_MAX_MS / 2 + 500));
}

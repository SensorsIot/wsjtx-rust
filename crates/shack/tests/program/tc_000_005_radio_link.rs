//! TC-000-005 'The radio connected, lost and connected again' (FR-030), on the assembled program in
//! the PC's own time, with the IC-7300 simulator over CAT and the FT-8 Band Simulator (the frame
//! in `simulators`).
//!
//! What the simulator does wrong is ordered in the lines `TESTER:` that `ic7300_simulator.py`
//! follows; `SetBack` takes each order back, also when the test fails. radioLink flexApi stays
//! outstanding until the FlexRadio's real link is there.

use std::fs;
use std::ops::RangeInclusive;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{
    link_times, radio_link_log, ExchangeFailure, HaltCause, HamlibAnswer, HamlibExchange,
    RadioLinkLine, RadioNotReady,
};
use wsjt_rust_settings::OperatingMode::Ft8;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::{UiAct, UiChange};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_transmit::TransmitterRefusal;
use wsjt_rust_ui::{
    ShackValue, ShackValueName, StationAct, StationItem, StationValue, StationValueName,
};

use crate::common::program::{taken, HamlibEnd, DIAL_20M_FT8, USB_DATA};
use crate::simulators::{
    ic_7300_before_the_start, pc_now_ms, simulator_answers, simulator_transmits, tester,
    OnSimulators, OwnEnd, STEP_MAX,
};

const SILENT: &str = "the simulator answers nothing more, its transport on COM5 still open";
const ANSWERS_AGAIN: &str = "the simulator answers again";
const DIAL_TURNED: &str =
    "turn the dial of the simulator to 14.076500 MHz, at the simulator itself";
const DIAL_BACK: &str = "turn the dial of the simulator to 14.074000 MHz, at the simulator itself";
const KEY_NOT_FOLLOWED: &str =
    "fault_inject: the simulator takes the key command (1C 00 01) and stays in receive";
const KEY_FOLLOWED: &str = "fault_clear: the simulator transmits again at a key";

const TURNED_HZ: f64 = 14_076_500.0;

/// A station's own periods of FT8 begin 30 s apart. This is longer, so that one of them begins
/// within it and a message to send is due at least once.
const AN_OWN_PERIOD: Duration = Duration::from_secs(40);

/// The orders that set the simulator back, given when it is dropped. One given already changes
/// nothing.
struct SetBack(&'static [&'static str]);

impl Drop for SetBack {
    fn drop(&mut self) {
        for order in self.0 {
            tester(order);
        }
    }
}

fn not_ready(run: &OnSimulators) -> Vec<RadioNotReady> {
    match run.shown.last_shack_value(ShackValueName::RadioNotReady) {
        Some(ShackValue::RadioNotReady(reasons)) => reasons,
        other => panic!("radioNotReady: {other:?}"),
    }
}

fn halt_cause(run: &OnSimulators) -> Option<HaltCause> {
    match run
        .shown
        .last_station_value(StationValueName::EmergencyHaltCause)
    {
        Some(StationValue::EmergencyHaltCause(cause)) => cause,
        _ => None,
    }
}

/// Every cause of an emergency halt station A has shown.
fn halts(run: &OnSimulators) -> Vec<HaltCause> {
    run.shown.all_from(0, |c| match c {
        UiChange::StationValue(A, StationValue::EmergencyHaltCause(cause)) => *cause,
        _ => None,
    })
}

/// The key commands sent to the radio.
fn keys(run: &OnSimulators) -> usize {
    let is_key = |x: &HamlibExchange| matches!(x, HamlibExchange::Key { .. });
    run.exchanges().iter().filter(|(x, _)| is_key(x)).count()
}

/// The transmissions station A has started.
fn sent(run: &OnSimulators) -> usize {
    let messages = run.shown.all_from(0, |c| match c {
        UiChange::StationItem(A, sourced) => {
            matches!(sourced.item, StationItem::SentMessage(_)).then_some(())
        }
        _ => None,
    });
    messages.len()
}

#[track_caller]
fn start_cq(run: &OnSimulators) {
    let answer = run.act(UiAct::Station(A, StationAct::StartCq(StartCQ)));
    assert!(taken(&answer), "StartCQ: {answer:?}");
}

/// The link up and ready, station A receiving on its dial.
#[track_caller]
fn connected() -> OnSimulators {
    let run = OnSimulators::start(Ft8);
    run.until("the radio ready", STEP_MAX, || not_ready(&run).is_empty());
    run.until("the station's dial at the radio", STEP_MAX, || {
        run.shown
            .last_station_value(StationValueName::ActualDialFrequency)
            == Some(StationValue::ActualDialFrequency(Some(DIAL_20M_FT8)))
    });
    run
}

/// The simulator answers nothing more, and the ShackUI shows the link missing.
#[track_caller]
fn loses_the_link(run: &OnSimulators) {
    tester(SILENT);
    run.until("linkMissing shown", STEP_MAX, || {
        not_ready(run) == [RadioNotReady::LinkMissing]
    });
}

/// The simulator answers again, and the link is there without an act of the operator.
#[track_caller]
fn gets_the_link_back(run: &OnSimulators) {
    tester(ANSWERS_AGAIN);
    run.until("the link back", STEP_MAX, || not_ready(run).is_empty());
}

/// Keys the simulator over CI-V at the test's own end, reads whether it transmits, and releases it.
#[track_caller]
fn transmits_at_a_key(port: &mut OwnEnd) -> bool {
    let taken = simulator_answers(port, &[0x1C, 0x00, 0x01]);
    let transmits = simulator_transmits(port);
    let released = simulator_answers(port, &[0x1C, 0x00, 0x00]);
    assert_eq!((taken, released), (vec![], vec![]));
    transmits
}

/// The exchanges that failed, each with its end; one that is unavailable is no failure
/// ('CL-008-06').
fn failed(exchanges: &[HamlibEnd]) -> Vec<(HamlibExchange, ExchangeFailure)> {
    let failures = exchanges.iter().filter_map(|(asked, end)| match end {
        Err(ended) if *ended != ExchangeFailure::Unavailable => Some((asked.clone(), *ended)),
        _ => None,
    });
    failures.collect()
}

/// Whether this is the line of the exchange that failed so, at a time of day within these ms: the
/// form of the text is left open, so the product's own text for each ms is compared.
fn is_line_of(
    line: &str,
    (asked, ended): &(HamlibExchange, ExchangeFailure),
    mut within: RangeInclusive<i64>,
) -> bool {
    within.any(|ms| {
        let (at, asked) = (TimeOfDayMs(ms), asked.clone());
        let ended = *ended;
        RadioLinkLine { at, asked, ended }.text() == line
    })
}

/// The waits are those of linkTimes: firstRetrySeconds, then twice as long ('CL-008-04'). The
/// readings that failed until the link was missing stand in the radio link log ('CL-008-21').
// Proves: TC-000-005
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn a_lost_link_is_shown_with_the_wait_and_a_start_transmits_nothing_without_a_halt() {
    let mut run = connected();
    let _back = SetBack(&[ANSWERS_AGAIN]);
    let mark = run.shown.mark();
    let (silent_ms, silent) = (pc_now_ms(), run.exchanges().len());
    loses_the_link(&run);
    let exchanges = run.exchanges();
    let (before, since) = exchanges.split_at(silent);
    let (earlier, lost) = (failed(before).len(), failed(since));
    assert!(!lost.is_empty(), "readings that failed: {since:?}");

    start_cq(&run);
    run.until("the transmitter refused to the start", STEP_MAX, || {
        run.shown
            .last_station_value(StationValueName::TransmitterRefusal)
            == Some(StationValue::TransmitterRefusal(Some(
                TransmitterRefusal::RadioNotReady,
            )))
    });
    let waits = || {
        run.shown.all_from(mark, |c| match c {
            UiChange::ShackValue(ShackValue::RetryAfterMs(wait)) => *wait,
            _ => None,
        })
    };
    run.until("a second wait shown", STEP_MAX, || waits().len() >= 2);
    let first = link_times::FIRST_RETRY_SECONDS * 1000;
    assert_eq!(waits()[..2], [first, 2 * first]);
    assert_eq!(not_ready(&run), [RadioNotReady::LinkMissing]);
    assert_eq!((keys(&run), sent(&run)), (0, 0), "nothing transmitted");
    assert_eq!(halts(&run), [], "no emergency halt");

    tester(ANSWERS_AGAIN);
    run.close();

    // The log has a line for each exchange that failed since the start, in their order.
    let log = run.data_directory.join("Logs");
    let log = fs::read_to_string(log.join(radio_link_log::FILE_NAME)).expect("the radio link log");
    let lines: Vec<&str> = log.lines().skip(earlier).take(lost.len()).collect();
    assert_eq!(lines.len(), lost.len(), "the lines of {lost:?}: {log}");
    let ended_ms = pc_now_ms();
    for (line, failure) in lines.into_iter().zip(&lost) {
        assert!(
            is_line_of(line, failure, silent_ms..=ended_ms),
            "the line of {failure:?} since the silence: {line}"
        );
    }
}

/// The dial is turned at the simulator during the silence: it is the station's again only when the
/// radio controller sets it back with the new link ('CL-044-10').
// Factor: linkEvent=linkBack
// Proves: TC-000-005-P
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn a_link_that_is_back_has_the_stations_dial_and_radio_mode_without_an_act() {
    let mut run = connected();
    let _back = SetBack(&[ANSWERS_AGAIN, DIAL_BACK]);
    loses_the_link(&run);
    tester(DIAL_TURNED);
    let silent = run.exchanges().len();
    gets_the_link_back(&run);

    let since = || run.exchanges().split_off(silent);
    let read = |hz| {
        since().iter().position(|(x, a)| {
            *x == HamlibExchange::ReadFrequency && *a == Ok(HamlibAnswer::Frequency(hz))
        })
    };
    run.until("the turned dial read, then the station's", STEP_MAX, || {
        matches!((read(TURNED_HZ), read(DIAL_20M_FT8)), (Some(turned), Some(own)) if turned < own)
    });
    let set = (
        HamlibExchange::SetFrequency(DIAL_20M_FT8),
        Ok(HamlibAnswer::Done),
    );
    assert!(since().contains(&set), "set back: {:?}", since());
    run.until("the station's dial shown", STEP_MAX, || {
        run.shown
            .last_station_value(StationValueName::ActualDialFrequency)
            == Some(StationValue::ActualDialFrequency(Some(DIAL_20M_FT8)))
    });
    run.until("the RadioMode read", STEP_MAX, || {
        let modes = since();
        let mode = modes
            .iter()
            .rfind(|(x, a)| *x == HamlibExchange::ReadRadioMode && a.is_ok());
        mode.is_some_and(|(_, a)| *a == Ok(HamlibAnswer::RadioMode(USB_DATA)))
    });

    // The station is active: its slice is live, and it decodes the band anew.
    let mark = run.shown.mark();
    run.until("a message decoded over the new link", STEP_MAX, || {
        run.decoded_since(mark)
    });
    assert!(run.slice_live());
    assert_eq!(not_ready(&run), []);
    assert_eq!(halts(&run), [], "no emergency halt");

    // The simulator itself: 14.074000 MHz, lowest digits first, and USB with data.
    let mut port = run.close();
    let dial = simulator_answers(&mut port, &[0x03]);
    assert_eq!(dial, [0x00, 0x40, 0x07, 0x14, 0x00]);
    let mode = simulator_answers(&mut port, &[0x26, 0x00]);
    assert_eq!(mode[..2], [0x01, 0x01], "USB, data on");
}

/// The simulator takes the key command and stays in receive: the key is not confirmed ('CL-008-09'),
/// a fault that lasts until a Tune check clears it, also when its cause is gone ('CL-009-09').
// Factor: linkEvent=errorNotCured
// Proves: TC-000-005-P
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn a_key_not_confirmed_halts_the_station_and_stays_when_the_radio_would_transmit_again() {
    let mut port = ic_7300_before_the_start(Ft8);
    let _back = SetBack(&[KEY_FOLLOWED]);
    tester(KEY_NOT_FOLLOWED);
    let hangs = Instant::now() + STEP_MAX;
    while transmits_at_a_key(&mut port) {
        assert!(
            Instant::now() < hangs,
            "inconclusive: the simulator did not change: it still follows a key"
        );
        thread::sleep(Duration::from_secs(1));
    }
    drop(port);
    let mut run = connected();
    assert_eq!(keys(&run), 0);

    start_cq(&run);
    run.until("the emergency halt with radioError", STEP_MAX, || {
        halt_cause(&run) == Some(HaltCause::RadioError)
    });
    run.until("keyNotConfirmed shown", STEP_MAX, || {
        not_ready(&run) == [RadioNotReady::KeyNotConfirmed]
    });
    assert_eq!(keys(&run), 1);
    thread::sleep(AN_OWN_PERIOD);
    assert_eq!(keys(&run), 1, "nothing keyed again by itself");
    assert_eq!(halt_cause(&run), Some(HaltCause::RadioError));

    // The simulator would transmit again, and the operator starts anew.
    let to_send = || {
        let value = run
            .shown
            .last_station_value(StationValueName::MessageToSend);
        matches!(value, Some(StationValue::MessageToSend(Some(_))))
    };
    assert!(!to_send(), "the halt ended the CQ");
    tester(KEY_FOLLOWED);
    start_cq(&run);
    run.until("a message to send again", STEP_MAX, to_send);
    thread::sleep(AN_OWN_PERIOD);
    assert_eq!(not_ready(&run), [RadioNotReady::KeyNotConfirmed]);
    assert_eq!((keys(&run), sent(&run)), (1, 0), "nothing more keyed");

    let mut port = run.close();
    assert!(transmits_at_a_key(&mut port), "its cause was gone");
}

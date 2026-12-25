//! TC-010-026 'A press of Free in the StationUI moves the Tx offset' ('CL-010-35'), on the assembled
//! program: the real receive judges the free slots from the audio of the test's band, the real QSO
//! chooses, and the real transmit takes the offset. The band is still, so that once a period has
//! counted every offset is quiet; before that no offset is free.

use wsjt_rust_qso::{Message, MoveToFreeSlot, NoFreeSlot};
use wsjt_rust_receive::free_slot_limits::FT8_SIGNAL_HZ;
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::UiChange;
use wsjt_rust_transmit::start_window::FT8_AUDIO_DELAY_MS;
use wsjt_rust_ui::{
    ActAnswer, AnswerItem, StationAct, StationItem, StationValue, StationValueName,
};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, PERIOD_MS, STEP_MS};
use crate::common::TestFolder;

/// The 79 symbols of 160 ms of an FT8 transmission (docs/sysml/shared/Protocol.md 2.6).
const FT8_WAVEFORM_MS: i64 = 79 * 160;

fn tx_offset(program: &TestProgram) -> f64 {
    match program.station_value(A, StationValueName::TxOffset) {
        Some(StationValue::TxOffset(hz)) => hz,
        other => panic!("txOffset given: {other:?}"),
    }
}

fn free_slots(program: &TestProgram) -> Option<FreeSlotStatus> {
    match program.station_value(A, StationValueName::FreeSlotStatus) {
        Some(StationValue::FreeSlotStatus(status)) => status,
        _ => None,
    }
}

fn press_free(program: &TestProgram) -> ActAnswer {
    program.station_act(A, StationAct::MoveToFreeSlot(MoveToFreeSlot))
}

fn slots_there(program: &TestProgram) -> bool {
    free_slots(program).is_some_and(|status| !status.slots.is_empty())
}

/// The station with a counted period of each parity, before a press. Without a QSO the judged
/// parity changes at each period start ('CL-065-01'), so the first free slots alone may be gone
/// at the next one. Two period starts later the period after the first counted one has ended too,
/// and a period that has ended counts however late its decoding is complete.
fn with_free_slots(folder: &TestFolder) -> TestProgram {
    let program = TestProgram::start_active(&Start::in_folder(folder, RadioSetup::Cat));
    program.run_until("the first free slots", slots_there);
    program.to_next_period();
    program.to_next_period();
    program.run_until("free slots", slots_there);
    program
}

/// A press is answered by nothing more than Given, and the Tx offset the StationUI shows becomes
/// one whose signal lies in one free slot and does not overlap the signal before.
#[track_caller]
fn free_moves(program: &TestProgram) {
    let before = tx_offset(program);
    let slots = free_slots(program).expect("the free slots").slots;
    assert_eq!(press_free(program), ActAnswer::Given);
    program.run_until("the Tx offset moved", |p| tx_offset(p) != before);
    let after = tx_offset(program);
    let width = FT8_SIGNAL_HZ as f64;
    assert!(
        (after - before).abs() >= width,
        "{before} Hz to {after} Hz: the signals do not overlap"
    );
    let inside = slots
        .iter()
        .any(|s| s.lo_hz as f64 <= after && after + width <= s.hi_hz as f64);
    assert!(inside, "{after} Hz in one of {slots:?}");
}

// Proves: TC-010-026-P
#[test]
fn a_press_of_free_moves_the_tx_offset_into_a_free_slot() {
    let folder = TestFolder::new();
    let program = with_free_slots(&folder);
    free_moves(&program);
    assert_eq!(program.message_to_send(A), None, "nothing is started");
}

// Proves: TC-010-026-N
// Factor: freeSlotThere=false
#[test]
fn a_press_with_no_free_slot_brings_no_free_slot_back_and_the_tx_offset_stays() {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    let none = |p: &TestProgram| free_slots(p).is_none_or(|status| status.slots.is_empty());
    assert!(none(&program), "inconclusive: a period has counted already");
    let before = tx_offset(&program);
    let answer = press_free(&program);
    assert!(none(&program), "inconclusive: a period counted meanwhile");
    let refused = NoFreeSlot {
        move_to_free_slot: MoveToFreeSlot,
    };
    let expected = ActAnswer::Item(Box::new(AnswerItem::NoFreeSlot(refused)));
    assert_eq!(answer, expected);
    program.run(PERIOD_MS);
    assert_eq!(tx_offset(&program), before);
}

// Proves: TC-010-026-P
// Factor: freeSlotThere=true; during a Tune, from the requirement, on either side of a period
// start, where the judged parity changes ('CL-065-01')
#[test]
fn a_press_of_free_during_a_tune_moves_the_tx_offset_and_the_tune_runs_on() {
    let folder = TestFolder::new();
    let program = with_free_slots(&folder);
    assert!(taken(&program.tune(A, true)));
    program.run_until("the Tune on the air", |p| p.tune_on(A) && p.on_air(A));

    let next_start = program.period_start() + PERIOD_MS;
    program.run(next_start - STEP_MS - program.clock.now());
    free_moves(&program);
    assert!(program.tune_on(A) && program.on_air(A), "the Tune runs on");

    program.run_until("the period start", |p| p.clock.now() >= next_start);
    free_moves(&program);
    assert!(program.tune_on(A) && program.on_air(A), "the Tune runs on");
}

/// The sentMessage of the last transmission that has started.
#[track_caller]
fn last_sent(program: &TestProgram) -> Message {
    let shown = program.shown();
    let last = shown.iter().rev().find_map(|change| match &**change {
        UiChange::StationItem(at, sourced) if *at == A => match &sourced.item {
            StationItem::SentMessage(message) => Some(message.clone()),
            _ => None,
        },
        _ => None,
    });
    last.expect("a sentMessage")
}

/// What sounds of the samples, without the silence before and after it.
#[track_caller]
fn sounding(samples: &[f32]) -> &[f32] {
    let first = samples.iter().position(|&s| s != 0.0).expect("a signal");
    let last = samples.iter().rposition(|&s| s != 0.0).expect("a signal");
    &samples[first..=last]
}

/// Each whole second of the signal, at 48000 Hz, is an FT8 signal with its lowest tone at this
/// offset. Its cycles in a second are its mean frequency: from the lowest tone to the highest, 7
/// of its 8 tone spacings above, give or take 2 for the cycles cut. A signal that does not overlap
/// this one has none of these.
#[track_caller]
fn sounds_at(signal: &[f32], tx_offset_hz: f64) {
    let highest = tx_offset_hz + FT8_SIGNAL_HZ as f64 * 7.0 / 8.0;
    let (seconds, _) = signal.as_chunks::<48_000>();
    assert!(
        !seconds.is_empty(),
        "inconclusive: less than a second heard"
    );
    for (n, second) in seconds.iter().enumerate() {
        let cycles = second.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0);
        let hz = cycles.count() as f64;
        assert!(
            tx_offset_hz - 2.0 <= hz && hz <= highest + 2.0,
            "second {n}: {hz} Hz, expected {tx_offset_hz} to {highest} Hz"
        );
    }
}

// Proves: TC-010-026-P
// Factor: freeSlotThere=true; during a transmission of a CQ, from the requirement and 'CL-009-03'
#[test]
fn a_press_of_free_during_a_cq_leaves_the_one_on_the_air_and_the_next_goes_out_at_the_new_offset() {
    let folder = TestFolder::new();
    let program = with_free_slots(&folder);
    program.calls_cq_on_air(A);
    let on_the_air = last_sent(&program);
    let before = tx_offset(&program);
    assert_eq!(on_the_air.frequency_hz, before);
    program.run(2000);

    program.audio.listen();
    let left_ms =
        on_the_air.period_start_ms + FT8_AUDIO_DELAY_MS + FT8_WAVEFORM_MS - program.clock.now();
    free_moves(&program);
    let after = tx_offset(&program);
    assert!(program.on_air(A), "the CQ goes on");
    program.run_until("the end of the CQ", |p| !p.on_air(A));
    assert_eq!(last_sent(&program), on_the_air, "no other transmission");
    let heard = program.audio.heard();
    let rest = sounding(&heard);
    sounds_at(rest, before);
    let rest_ms = rest.len() as i64 / 48;
    assert!(
        (rest_ms - left_ms).abs() <= 2 * STEP_MS,
        "to its end: {rest_ms} ms heard of {left_ms} ms"
    );

    program.audio.listen();
    program.run_until("the next CQ on the air", |p| last_sent(p) != on_the_air);
    let next = Message {
        frequency_hz: after,
        period_start_ms: on_the_air.period_start_ms + 2 * PERIOD_MS,
        ..on_the_air
    };
    assert_eq!(last_sent(&program), next);
    program.run(3000);
    sounds_at(sounding(&program.audio.heard()), after);
}

//! TC-004-001: what each DecoderRun gives, and what ends it early (CL-007-03).
//!
//! The messages expected are the texts transmitted. After a withdrawal receive drops what the
//! decoder still gives, so the tests see by the decoder's steps that it gives nothing more.

mod common;

use std::sync::OnceLock;

use common::signal::*;
use common::*;
use common::{corpus, reference};
use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::DecoderPoint::{self, BeforeEnd, Begun, HaltPoint, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{self, Final, First, Second};
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{Activity, DecodeDepth, PeriodDecoded, TimingEvidence};

const P: i64 = 15_000;

/// How often the decoder was at this point in the DecoderRuns of this kind.
fn reached(b: &Bench, run: Option<FT8DecoderRun>, point: DecoderPoint) -> usize {
    let steps = b.pace.steps().into_iter();
    steps
        .filter(|s| (s.ft8_decoder_run, s.point) == (run, point))
        .count()
}

/// Eight OtherStations, one of them in the half of another's signal, and one calling on two
/// frequencies.
fn busy_band(mode: OperatingMode) -> Vec<Signal> {
    let mut signals = cqs(8);
    let tones = match mode {
        Ft8 => 8.0,
        Ft4 => 4.0,
    };
    signals[1].hz = signals[0].hz + tones / 2.0 * tone_spacing_hz(mode);
    signals.push(Signal {
        hz: 2450.0,
        ..signals[4].clone()
    });
    signals
}

/// Decodes a period of a busy band: each text transmitted is given once, and no other.
#[track_caller]
fn assert_each_once(mode: OperatingMode, set: impl FnOnce(&mut World)) -> Bench {
    let mut b = Bench::at_t0(|w| {
        w.mode = mode;
        set(w);
    });
    let signals = busy_band(mode);
    b.feed(&period(mode, &signals, 80));
    assert_eq!(sorted(b.texts()), said(&signals[..8]));
    assert_eq!(b.periods(), [received(T0, 0, 8)]);
    b
}

// Duplicate FT8 decodes would make an OtherStation appear twice in one period.
// Proves: TC-004-001
#[test]
fn ft8_period_gives_each_message_once_over_its_decoder_runs() {
    let b = assert_each_once(Ft8, |_| ());
    for run in [First, Second, Final] {
        assert_eq!(reached(&b, Some(run), BeforeEnd), 1, "one end of {run:?}");
    }
    assert_eq!(reached(&b, Some(Second), MessageGiven), 0);
}

// A busy FT4 period must deliver each caller once so the QSO has a complete choice.
// Proves: TC-004-001
#[test]
fn ft4_decoder_run_gives_each_message_once() {
    let b = assert_each_once(Ft4, |_| ());
    assert_eq!(reached(&b, None, BeforeEnd), 1);
}

// Normal depth must deliver early calls while there is still time to answer.
// Proves: TC-004-001
#[test]
fn decode_depth_normal_decodes_in_all_three_runs() {
    let b = assert_each_once(Ft8, |w| w.decode_depth = DecodeDepth::Normal);
    assert!(reached(&b, Some(First), MessageGiven) > 0);
}

// Fast depth must save the early work without losing the final list of callers.
// Proves: TC-004-001
#[test]
fn decode_depth_fast_decodes_in_the_final_run_alone() {
    let mut b = Bench::at_t0(|w| w.decode_depth = DecodeDepth::Fast);
    b.feed(&period(Ft8, &cqs(8), 81));
    assert_eq!(sorted(b.texts()), said(&cqs(8)));
    for run in [First, Second] {
        assert_eq!(reached(&b, Some(run), MessageGiven), 0, "{run:?}");
    }
}

// Reading contest traffic as a normal exchange could advance the wrong QSO.
// Proves: TC-004-001
#[test]
fn contest_message_is_given_under_a_contest_activity_alone() {
    let rover = signal("K1ABC/R W9XYZ EN37", 1000.0);
    for (activity, given) in [(Activity::NaVhf, true), (Activity::None, false)] {
        let mut b = Bench::at_t0(|w| w.activity = activity);
        b.feed(&period(Ft8, &[cq(0), rover.clone()], 82));
        let mut expected = vec![cq(0)];
        if given {
            expected.push(rover.clone());
        }
        assert_eq!(sorted(b.texts()), said(&expected), "{activity:?}");
    }
}

// A Hound must hear low-frequency callers in either parity without following callers above its range.
// Proves: TC-004-001
#[test]
fn hound_decodes_ft8_up_to_1000_hz_in_even_and_odd_periods() {
    let below = cqs(2);
    let above = signal("CQ PA3XYZ JO22", 1100.0);
    let signals = [&below[..], &[above]].concat();
    for start in [T0, T0 + P] {
        let mut b = Bench::with(|w| w.activity = Activity::Hound);
        b.start_audio_at(start);
        b.feed(&period(Ft8, &signals, 83));
        assert_eq!(sorted(b.texts()), said(&below));
        assert_eq!(b.periods(), [received(start, 0, 2)]);
    }
}

// Cutting the first pass short must not lose the call in progress or duplicate it later.
// Proves: TC-004-001
#[test]
fn first_run_at_its_time_limit_gives_the_candidate_in_work_and_ends_as_usual() {
    let signals = cqs(5);
    let audio = period(Ft8, &signals, 84);
    let mut whole = Bench::at_t0(|_| ());
    whole.feed(&audio);

    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, MessageGiven).after(1));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.wait_until(T0 + schedule::FT8_FIRST_LIMIT_MS);
    b.release();
    assert_eq!(b.texts(), whole.texts()[..2], "the same up to there");
    b.feed(&audio[samples_of_ms(12_000)..]);
    assert_eq!(sorted(b.texts()), said(&signals));
    assert_eq!(b.periods(), [received(T0, 0, 5)]);
}

// A slow second pass must give way so the final pass can still recover callers.
// Proves: TC-004-001
#[test]
fn second_run_ends_before_its_next_subtraction() {
    let signals = cqs(5);
    let audio = period(Ft8, &signals, 85);
    let until_second = place(Second).div_ceil(BLOCK) * BLOCK;
    for withdrawn in [false, true] {
        let mut b = Bench::at_t0(|_| ());
        b.pace.hold(hold(Second, HaltPoint).after(1));
        b.feed(&audio[..until_second]);
        b.assert_held();
        if withdrawn {
            b.lose_audio();
        } else {
            b.wait_until(T0 + schedule::FT8_SECOND_LIMIT_MS);
        }
        b.release();
        assert!(!b.receive.decoder_run_in_work());
        assert_eq!(reached(&b, Some(Second), HaltPoint), 2);
        if !withdrawn {
            b.feed(&audio[until_second..]);
            assert_eq!(reached(&b, Some(Final), Begun), 1, "made at its place");
            assert_eq!(sorted(b.texts()), said(&signals));
            assert_eq!(b.periods(), [received(T0, 0, 5)]);
        }
    }
}

/// The DecoderRun held is withdrawn, and the decoder gives nothing more of it.
#[track_caller]
fn assert_withdrawn(b: &mut Bench, run: Option<FT8DecoderRun>) {
    b.assert_held();
    let given = reached(b, run, MessageGiven);
    b.lose_audio();
    b.release();
    assert!(!b.receive.decoder_run_in_work());
    assert_eq!(reached(b, run, MessageGiven), given);
}

/// A new start at T0 + 4 P is decoded whole.
#[track_caller]
fn assert_decodes_again(b: &mut Bench, mode: OperatingMode) {
    b.start_audio_at(T0 + 4 * P);
    b.take();
    b.feed(&period(mode, &cqs(3), 86));
    assert_eq!(sorted(b.texts()), said(&cqs(3)));
    assert_eq!(b.periods(), [received(T0 + 4 * P, 0, 3)]);
}

// After audio loss a stale decode must not reach a new QSO.
// Proves: TC-004-001
#[test]
fn withdrawn_run_gives_nothing_after_its_next_halt_point() {
    for (mode, point) in [(Ft8, MessageGiven), (Ft4, MessageGiven), (Ft8, Begun)] {
        let mut b = Bench::at_t0(|w| w.mode = mode);
        b.pace.hold(hold_any(point));
        let (run, until) = match mode {
            Ft8 => (Some(First), place(First)),
            Ft4 => (None, last_place(Ft4)),
        };
        b.feed(&period(mode, &cqs(5), 87)[..until]);
        b.assert_held();
        if point == Begun {
            // Up to its first halt point the decoder gives at most one message, which is dropped.
            b.lose_audio();
            b.release();
            assert!(reached(&b, run, MessageGiven) <= 1);
            assert_eq!(b.texts(), Vec::<String>::new());
        } else {
            assert_withdrawn(&mut b, run);
        }
        assert_decodes_again(&mut b, mode);
    }
}

// Even the final FT8 pass must release the old source when audio is lost.
// Proves: TC-004-001
#[test]
fn withdrawn_final_run_gives_nothing_after_its_next_halt_point() {
    let mut b = Bench::at_t0(|_| ());
    // So that the final DecoderRun has messages of its own: the first is ended by its time
    // limit, and the second is not made.
    b.pace.hold(hold(First, Begun));
    b.pace.hold(hold(Final, MessageGiven));
    let audio = period(Ft8, &cqs(5), 88);
    b.feed(&audio[..samples_of_ms(13_700)]);
    b.release();
    b.feed(&audio[samples_of_ms(13_700)..]);
    assert_withdrawn(&mut b, Some(Final));
    assert_decodes_again(&mut b, Ft8);
}

// Losing idle audio must withdraw readiness and clock evidence before reception resumes.
// Proves: TC-004-001
#[test]
fn audio_lost_while_no_run_is_in_work_ends_the_source_and_nothing_else() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &cqs(2), 89)[..samples_of_ms(13_000)]);
    assert!(!b.receive.decoder_run_in_work());
    b.take();
    b.lose_audio();
    b.wait(1000);
    // The two go to two neighbours, in no promised order.
    let told = b.take();
    for event in [
        Event::ReadyChanged(false),
        Event::Timing(TimingEvidence::NoEvidence),
    ] {
        assert!(told.contains(&event), "{event:?} in {told:?}");
    }
    assert_eq!(told.len(), 2, "{told:?}");
    assert_decodes_again(&mut b, Ft8);
}

/// A Bench in which one period is decoded and the first DecoderRun of the next is held at this
/// point; from then on its stall time is the short one.
fn held_in_the_second_period(point: DecoderPoint) -> Bench {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &[], 90));
    b.pace.hold(hold(First, point));
    b.feed(&period(Ft8, &cqs(5), 91));
    b.assert_held();
    b
}

// A stuck decoder must warn of the incomplete period and recover for later calls.
// Proves: TC-004-001
#[test]
fn restart_ends_the_run_at_once_and_the_decoder_starts_afresh() {
    for (point, written) in [(MessageGiven, 1), (Begun, 0)] {
        let mut b = held_in_the_second_period(point);
        // The decoder never leaves the step it is held at.
        b.wait(schedule::FT8_STALL_MS);
        assert!(!b.receive.decoder_run_in_work());
        assert!(b.pace.is_held());
        assert_eq!(b.messages().len(), written);
        let ended = PeriodDecoded {
            complete: false,
            decoded_late: true,
            ..received(T0 + P, 0, written as u32)
        };
        assert_eq!(b.periods().last(), Some(&ended));
        b.pace.release();
        assert_decodes_again(&mut b, Ft8);
    }
}

// A worker stuck after audio loss must not keep the OwnStation from decoding again.
// Proves: TC-004-001
#[test]
fn restart_ends_a_withdrawn_run_that_does_not_reach_a_halt_point() {
    let mut b = held_in_the_second_period(MessageGiven);
    b.lose_audio();
    b.take();
    b.wait(schedule::FT8_STALL_MS);
    assert!(!b.receive.decoder_run_in_work());
    assert_eq!(b.texts(), Vec::<String>::new());
    assert_eq!(b.periods(), []);
    b.pace.release();
    assert_decodes_again(&mut b, Ft8);
}

// A cancelled pass must not shorten the next startup allowance before a pass has finished.
// Proves: TC-004-001
#[test]
fn withdrawn_run_past_its_last_halt_point_ends_as_usual() {
    // Only an end as usual shortens the stall time of the next DecoderRun.
    for (point, stall_ms) in [
        (BeforeEnd, schedule::FT8_STALL_MS),
        (MessageGiven, schedule::FIRST_STALL_MS),
    ] {
        let mut b = Bench::at_t0(|_| ());
        b.pace.hold(hold(First, point));
        b.feed(&period(Ft8, &cqs(3), 92)[..place(First)]);
        b.assert_held();
        b.lose_audio();
        b.release();
        assert_next_run_stalls_after(&mut b, stall_ms, &format!("{point:?}"));
    }
}

/// The first DecoderRun of a new start at T0 + 2 P, held as it begins, is restarted when this
/// much time has passed, and not 1 ms before.
#[track_caller]
fn assert_next_run_stalls_after(b: &mut Bench, stall_ms: i64, case: &str) {
    b.start_audio_at(T0 + 2 * P);
    b.pace.hold(hold(First, Begun));
    b.feed(&period(Ft8, &[], 93)[..samples_of_ms(11_900)]);
    b.assert_held();
    b.wait(stall_ms - 1);
    assert!(b.receive.decoder_run_in_work(), "{case}");
    b.wait(1);
    assert!(!b.receive.decoder_run_in_work(), "{case}");
}

// Audio loss at a deadline must still cancel the pass so a slow restart gets its full allowance.
// Proves: TC-004-001
#[test]
fn run_with_a_time_limit_and_a_withdrawal_by_one_halt_point_ends_withdrawn() {
    for limit_first in [true, false] {
        let mut b = Bench::at_t0(|_| ());
        b.pace.hold(hold(First, MessageGiven));
        b.feed(&period(Ft8, &cqs(3), 95)[..place(First)]);
        b.assert_held();
        if !limit_first {
            b.lose_audio();
        }
        b.wait_until(T0 + schedule::FT8_FIRST_LIMIT_MS);
        if limit_first {
            b.lose_audio();
        }
        assert!(b.receive.decoder_run_in_work(), "no halt point yet");
        b.release();
        assert!(!b.receive.decoder_run_in_work());
        assert_eq!(reached(&b, Some(First), MessageGiven), 1);
        // Only an end as usual shortens the stall time of the next DecoderRun.
        let case = format!("the time limit first: {limit_first}");
        assert_next_run_stalls_after(&mut b, schedule::FIRST_STALL_MS, &case);
    }
}

// Setting the clock back must let the operator hear the calls of a time that has already passed once.
// Proves: TC-004-001
#[test]
fn period_decoded_again_after_a_set_back_gives_its_messages_again() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &cqs(3), 94);
    b.feed(&audio);
    b.feed_silence(samples_of_ms(2000));
    b.take();
    b.move_pc_clock(-P - 3000);
    // The last second of the period before, which is joined before its last place.
    b.feed_silence(samples_of_ms(1000));
    b.feed(&audio);
    assert_eq!(sorted(b.texts()), said(&cqs(3)));
    assert_eq!(b.periods(), [received(T0 - P, 0, 0), received(T0, 0, 3)]);
}

/// A recorded FT8 period: its name, the texts given, and those jt9 printed for the same samples
/// and knowledge.
struct Recorded {
    name: String,
    given: Vec<String>,
    written: Vec<String>,
    messages: Vec<wsjt_rust_receive::DecodedMessage>,
    expected: Vec<reference::Expected>,
}

/// Every FT8 recording, decoded once.
fn recorded() -> &'static Vec<Recorded> {
    static RECORDED: OnceLock<Vec<Recorded>> = OnceLock::new();
    RECORDED.get_or_init(|| {
        corpus::on_all_processors(&corpus::ft8_recordings(), |name| {
            let audio = corpus::recording_audio(Ft8, name);
            let given = corpus::decode(Ft8, &audio, corpus::as_jt9);
            let written = reference::jt9(&format!("recordings/jt9/{name}.txt"));
            assert!(!written.is_empty(), "{name}");
            Recorded {
                name: name.clone(),
                given: given.iter().map(|m| m.content.clone()).collect(),
                written: written.iter().map(|e| e.text.clone()).collect(),
                messages: given,
                expected: written,
            }
        })
    })
}

// WSJT-X message order matters when the QSO chooses between simultaneous replies.
// Proves: TC-004-001
#[test]
fn messages_come_in_the_order_in_which_wsjtx_writes_them() {
    let mut other_order = Vec::new();
    for r in recorded() {
        let both = |texts: &[String], others: &[String]| -> Vec<String> {
            let texts = texts.iter().filter(|t| others.contains(t));
            texts.cloned().collect()
        };
        let (given, written) = (both(&r.given, &r.written), both(&r.written, &r.given));
        if given != written {
            other_order.push((&r.name, given, written));
        }
    }
    assert!(other_order.is_empty(), "given, written: {other_order:#?}");
}

// An extra decode can make the OwnStation answer a caller that was never there.
// Proves: TC-004-001
#[test]
fn recorded_periods_give_no_message_wsjtx_does_not_decode() {
    let extra: Vec<(&String, &String)> = recorded()
        .iter()
        .flat_map(|r| {
            let others = r.given.iter().filter(|t| !r.written.contains(t));
            others.map(move |t| (&r.name, t))
        })
        .collect();
    assert!(extra.is_empty(), "{extra:?}");
}

// Losing most calls or reporting them on the wrong frequency would leave the operator unable to reply.
// Proves: TC-007-020
#[test]
fn callers_in_the_recordings_match_jt9_in_text_frequency_and_snr() {
    let mut misses = Vec::new();
    let mut total = 0;
    let mut compare = |name: &str,
                       messages: &[wsjt_rust_receive::DecodedMessage],
                       expected: &[reference::Expected]| {
        assert!(!expected.is_empty(), "{name}");
        total += expected.len();
        for e in expected {
            if !messages.iter().any(|m| {
                m.content == e.text
                    && (m.frequency_hz - e.hz).abs() <= 5.0
                    && (m.snr_db - e.snr_db).abs() <= 1
            }) {
                misses.push((name.to_owned(), e.text.clone()));
            }
        }
    };
    for r in recorded() {
        compare(&r.name, &r.messages, &r.expected);
    }
    let name = corpus::FT4_SAMPLE;
    let audio = corpus::recording_audio(Ft4, name);
    let messages = corpus::decode(Ft4, &audio, corpus::as_jt9);
    let expected = reference::jt9(&format!("recordings/jt9/{name}.txt"));
    compare(name, &messages, &expected);
    assert!(
        misses.len() * 100 <= 2 * total,
        "missed {} of {total}: {misses:?}",
        misses.len()
    );
    assert_eq!(
        messages.iter().map(|m| &m.content).collect::<Vec<_>>(),
        expected.iter().map(|e| &e.text).collect::<Vec<_>>(),
        "FT4 sample"
    );
}

// A doubtful AP decode must stay marked so it cannot be reported as a reliable reception.
// Proves: TC-007-021
#[test]
fn questionable_calls_keep_the_wsjtx_warning() {
    let mut marked = 0;
    for r in recorded() {
        for e in r.expected.iter().filter(|e| e.doubtful) {
            let m = r
                .messages
                .iter()
                .find(|m| m.content == e.text)
                .unwrap_or_else(|| panic!("{} missing {}", r.name, e.text));
            assert_eq!(m.a_priori, Some(1), "{}", e.text);
            assert!(m.low_confidence, "{} {}", r.name, e.text);
            marked += 1;
        }
    }
    assert!(marked > 0, "no doubtful reference in the recordings");
}

// Replaying identical audio must not change which caller comes first or the report sent back.
// Proves: TC-007-022
#[test]
fn replaying_a_sample_keeps_the_order_and_signal_measurements() {
    for (mode, name, tolerance_hz) in [
        (Ft8, corpus::FT8_SAMPLE, 0.2),
        (Ft4, corpus::FT4_SAMPLE, 0.5),
    ] {
        let audio = corpus::recording_audio(mode, name);
        let first = corpus::decode(mode, &audio, corpus::as_jt9);
        let again = corpus::decode(mode, &audio, corpus::as_jt9);
        assert!(!first.is_empty(), "{name}");
        assert_eq!(first.len(), again.len());
        for (a, b) in first.iter().zip(again) {
            assert_eq!(a.content, b.content);
            assert_eq!(a.fields, b.fields);
            assert_eq!(a.snr_db, b.snr_db);
            assert!((a.dt_s - b.dt_s).abs() <= 0.0001);
            assert!((a.frequency_hz - b.frequency_hz).abs() <= tolerance_hz);
        }
    }
}

//! TC-007-012: the periods on the shack time, the source, the numbers of the decoded messages and
//! the PeriodDecoded (CL-007-01).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::model::quality;
use common::signal::*;
use common::*;
use wsjt_rust_receive::reception_report_limits as dial_taken;
use wsjt_rust_receive::DecoderPoint::{BeforeEnd, Begun, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{Final, First, Second};
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{Activity, DecodedMessage, PeriodDecoded};

const P: i64 = 15_000;

/// The PeriodDecoded of a period whose last decoder run was not made, or whose context changed.
fn incomplete(period: PeriodDecoded, late: bool) -> PeriodDecoded {
    PeriodDecoded {
        complete: false,
        decoded_late: late,
        ..period
    }
}

/// These messages are the signals of one period, each at its time in the period, numbered on from
/// `first`.
#[track_caller]
fn assert_heard(
    mode: OperatingMode,
    messages: &[DecodedMessage],
    period_start_ms: i64,
    first: u32,
    signals: &[Signal],
) {
    let texts = messages.iter().map(|m| m.content.clone()).collect();
    assert_eq!(sorted(texts), said(signals));
    let tolerance = match mode {
        Ft8 => quality("ft8DTToleranceS"),
        Ft4 => quality("ft4DTToleranceS"),
    };
    for (number, m) in (first..).zip(messages) {
        assert_eq!(m.message_number, number);
        assert_eq!(m.period_start_ms, period_start_ms, "{}", m.content);
        let sent = signals.iter().find(|s| s.text == m.content).unwrap();
        assert!(
            (m.dt_s - sent.dt).abs() <= tolerance,
            "{}: {} for {}",
            m.content,
            m.dt_s,
            sent.dt
        );
    }
}

/// Two stations, one early and one late.
fn early_and_late() -> Vec<Signal> {
    vec![cq(0).dt(-0.3), cq(1).dt(0.6)]
}

/// A Bench whose slice audio starts at T0, the shack running long enough before it for the period
/// to have taken the dial frequency.
fn settled(mode: OperatingMode) -> Bench {
    Bench::at_t0(|w| {
        w.mode = mode;
        w.pc_ms -= 20_000.0;
    })
}

/// How many messages the first FT8 decoder runs decoded, written or not.
fn given_in_first(b: &Bench) -> usize {
    let steps = b.pace.steps().into_iter();
    steps
        .filter(|s| (s.ft8_decoder_run, s.point) == (Some(First), MessageGiven))
        .count()
}

// Proves: TC-007-012-P
#[test]
fn each_period_gives_its_messages_numbered_on_and_then_its_period_decoded() {
    let mut b = Bench::at_t0(|_| ());
    let (one, two) = (early_and_late(), cqs(3));
    b.feed(&period(Ft8, &one, 1));
    b.feed(&period(Ft8, &two, 2));

    let messages = b.messages();
    assert_eq!(messages.len(), 5, "{:?}", b.texts());
    assert_heard(Ft8, &messages[..2], T0, 0, &one);
    assert_heard(Ft8, &messages[2..], T0 + P, 2, &two);
    assert_eq!(b.periods(), [received(T0, 0, 2), received(T0 + P, 2, 5)]);

    // In their order: the source, each decoder run with its messages inside, and the PeriodDecoded
    // after the messages it spans.
    let mut in_work = false;
    let mut written = 0;
    let mut sources = 0;
    for event in b.events() {
        match event {
            Event::NewSource => {
                assert_eq!(written, 0, "the source comes before its messages");
                sources += 1;
            }
            Event::InWork(now) => {
                assert_ne!(now, in_work);
                in_work = now;
            }
            Event::Message(_) => {
                assert_eq!((sources, in_work), (1, true));
                written += 1;
            }
            Event::PeriodDecoded(p) => assert_eq!(written, p.next_number),
            _ => (),
        }
    }
    assert_eq!(sources, 1);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-007-012-P
#[test]
fn ft4_period_is_decoded_on_its_own_period_length() {
    let mut b = Bench::at_t0(|w| w.mode = Ft4);
    let (one, two) = (early_and_late(), cqs(3));
    b.feed(&period(Ft4, &one, 1));
    b.feed(&period(Ft4, &two, 2));
    let messages = b.messages();
    assert_eq!(messages.len(), 5, "{:?}", b.texts());
    let next = T0 + period_ms(Ft4);
    assert_heard(Ft4, &messages[..2], T0, 0, &one);
    assert_heard(Ft4, &messages[2..], next, 2, &two);
    assert_eq!(b.periods(), [received(T0, 0, 2), received(next, 2, 5)]);
}

// Factor: audioStart=startBeforeFirstRun
// Proves: TC-007-012-P
#[test]
fn audio_that_starts_in_a_period_lies_at_its_time_in_it() {
    let mut b = Bench::new();
    b.start_audio_at(T0 + 2000);
    let signals = early_and_late();
    b.feed(&period(Ft8, &signals, 3)[samples_of_ms(2000)..]);
    assert_heard(Ft8, &b.messages(), T0, 0, &signals);
    assert_eq!(b.periods(), [received(T0, 0, 2)]);
}

// Factor: audioStart=startBeforeFirstRun, the first sample between two whole samples; from the
// requirement
// Proves: TC-007-012-E
#[test]
fn first_sample_lies_at_its_time_rounded_down_to_whole_samples() {
    // A sample is 0.0833 ms long.
    for (ms_after, place_of_first) in [(0.05, 24_000), (0.10, 24_001)] {
        let mut b = Bench::new();
        b.wait_until(T0 + 2000);
        b.set(|w| w.pc_ms += ms_after);
        b.start_audio();
        let silence = vec![0.0; place(First) - place_of_first];
        b.feed(&silence[1..]);
        assert_eq!(b.pace.runs(), [], "{ms_after} ms");
        b.feed(&silence[..1]);
        assert_eq!(b.pace.runs(), [(T0, Some(First))], "{ms_after} ms");
    }
}

// Factor: audioStart=startAfterLastRun
// Proves: TC-007-012-N
#[test]
fn period_joined_after_its_last_run_is_never_done() {
    let mut b = Bench::new();
    b.start_audio_at(T0 + 14_500);
    b.feed_silence(samples_of_ms(500));
    let signals = cqs(2);
    b.feed(&period(Ft8, &signals, 4));
    assert_heard(Ft8, &b.messages(), T0 + P, 0, &signals);
    assert_eq!(b.periods(), [received(T0 + P, 0, 2)]);
}

// Factor: audioStart=laterStartAfterFirstRun
// Proves: TC-007-012-P
#[test]
fn new_start_begins_a_new_source_and_leaves_its_period_undone() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &cqs(2), 5);
    b.feed(&audio[..samples_of_ms(12_500)]);
    assert_eq!(b.messages().len(), 2, "{:?}", b.texts());
    b.take();
    b.begin_new_start();
    b.feed(&audio[samples_of_ms(12_500)..]);
    let signals = cqs(3);
    b.feed(&period(Ft8, &signals, 6));
    assert_eq!(b.sources(), 1);
    assert_heard(Ft8, &b.messages(), T0 + P, 0, &signals);
    assert_eq!(b.periods(), [received(T0 + P, 0, 3)]);
}

// Factor: audioGap=gapInPeriod
// Proves: TC-007-012-P
#[test]
fn gap_keeps_the_places_of_the_samples_after_it_and_leaves_the_period_incomplete() {
    let mut b = Bench::at_t0(|_| ());
    let signals = early_and_late();
    let audio = period(Ft8, &signals, 7);
    b.feed(&audio[..samples_of_ms(5000)]);
    b.miss(samples_of_ms(1000));
    b.feed(&audio[samples_of_ms(6000)..]);
    b.feed(&period(Ft8, &cqs(1), 8));
    let messages = b.messages();
    assert_heard(Ft8, &messages[..2], T0, 0, &signals);
    assert_heard(Ft8, &messages[2..], T0 + P, 2, &cqs(1));
    let gap = incomplete(received(T0, 0, 2), false);
    assert_eq!(b.periods(), [gap, received(T0 + P, 2, 3)]);
    assert_eq!(b.sources(), 1, "a gap keeps the source");
}

// Factor: audioGap=gapInPeriod, over every place of the period; from the requirement
// Proves: TC-007-012-E
#[test]
fn runs_one_sample_brings_come_due_in_the_order_of_their_places() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold_any(Begun));
    b.feed_silence(samples_of_ms(5000));
    b.miss(samples_of_ms(9500));
    b.feed_silence(1);
    b.assert_held();
    // The first is made, and the others are due while it is in work.
    assert_eq!(b.pace.runs(), [(T0, Some(First))]);
    b.release();
    b.feed_silence(samples_of_ms(1000));
    assert_eq!(b.pace.runs(), [(T0, Some(First))]);
    assert_eq!(b.periods(), [incomplete(received(T0, 0, 0), true)]);
}

// Factor: audioGap=gapAcrossPeriodStart
// Proves: TC-007-012-N
#[test]
fn gap_across_a_period_start_ends_the_period_whose_last_run_does_not_come_due() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &cqs(2), 9)[..samples_of_ms(14_000)]);
    b.miss(samples_of_ms(2000));
    let signals = cqs(3);
    b.feed(&period(Ft8, &signals, 10)[samples_of_ms(1000)..]);
    assert_heard(Ft8, &b.messages()[2..], T0 + P, 2, &signals);
    // The gap covers places of both periods, and both are decoded in time.
    let expected = [
        incomplete(received(T0, 0, 2), false),
        incomplete(received(T0 + P, 2, 5), false),
    ];
    assert_eq!(b.periods(), expected);
    assert_eq!(b.sources(), 1);
}

// Factor: audioGap=gapInPeriod, up to the period start and from it on; from the requirement
// Proves: TC-007-012-E
#[test]
fn gap_that_touches_a_period_start_is_a_gap_of_one_period_only() {
    for (from_ms, to_ms, first, second) in
        [(14_500, 15_000, false, true), (15_000, 15_500, true, false)]
    {
        let mut b = Bench::at_t0(|_| ());
        let audio = [period(Ft8, &cqs(2), 35), period(Ft8, &cqs(3), 36)].concat();
        // The gap is known when the decoding of the first period is done.
        b.pace.hold(hold(Final, BeforeEnd));
        b.feed(&audio[..samples_of_ms(from_ms)]);
        b.assert_held();
        b.miss(samples_of_ms(to_ms - from_ms));
        b.feed(&audio[samples_of_ms(to_ms)..samples_of_ms(16_000)]);
        b.release();
        b.feed(&audio[samples_of_ms(16_000)..]);
        let complete = |p: PeriodDecoded, complete| PeriodDecoded { complete, ..p };
        let expected = [
            complete(received(T0, 0, 2), first),
            complete(received(T0 + P, 2, 5), second),
        ];
        assert_eq!(b.periods(), expected, "from {from_ms} to {to_ms} ms");
    }
}

/// The decoder run is held after its first message, the source ends by `end`, and nothing more of
/// it comes; the Bench stands on at that moment, its events taken.
#[track_caller]
fn end_source(b: &mut Bench, end: impl FnOnce(&mut Bench)) {
    b.assert_held();
    b.take();
    end(b);
    b.release();
    assert_eq!(b.texts(), Vec::<String>::new());
    assert_eq!(b.periods(), []);
}

// Factor: modeChangeWhileDecoding=true
// Proves: TC-007-012-N
#[test]
fn change_of_the_mode_during_a_run_begins_a_new_source_and_ends_the_period() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&period(Ft8, &cqs(4), 11)[..samples_of_ms(12_000)]);
    end_source(&mut b, |b| b.mode(Ft4));
    assert_eq!(b.sources(), 1);
    b.feed_silence(samples_of_ms(3000));
    let signals = cqs(2);
    b.feed(&period(Ft4, &signals, 12));
    assert_heard(Ft4, &b.messages(), T0 + P, 0, &signals);
    // The first sample after the change lies 4.5 s into an FT4 period.
    let joined = received(T0 + period_ms(Ft4), 0, 0);
    assert_eq!(b.periods(), [joined, received(T0 + P, 0, 2)]);
    assert_eq!(b.sources(), 1);
}

// Factor: audioLostWhileDecoding=true
// Proves: TC-007-012-N
#[test]
fn audio_lost_during_a_run_ends_the_source_and_the_next_start_begins_one() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&period(Ft8, &cqs(4), 13)[..samples_of_ms(12_000)]);
    end_source(&mut b, Bench::lose_audio);
    assert_eq!(b.sources(), 0);
    b.start_audio_at(T0 + P);
    let signals = cqs(2);
    b.feed(&period(Ft8, &signals, 14));
    assert_eq!(b.sources(), 1);
    assert_heard(Ft8, &b.messages(), T0 + P, 0, &signals);
    assert_eq!(b.periods(), [received(T0 + P, 0, 2)]);
}

// Factor: timeMove=movedForward
// Proves: TC-007-012-P
#[test]
fn shack_time_moved_forward_ends_the_period_early_and_keeps_its_samples() {
    let mut b = Bench::at_t0(|_| ());
    let (one, two) = (early_and_late(), cqs(3));
    let audio = period(Ft8, &one, 15);
    b.feed(&audio[..samples_of_ms(5000)]);
    // The first decoder run still comes before its time limit.
    b.set_clock_correction(1000);
    b.feed(&audio[samples_of_ms(5000)..samples_of_ms(14_000)]);
    b.feed(&period(Ft8, &two, 16));
    let messages = b.messages();
    assert_heard(Ft8, &messages[..2], T0, 0, &one);
    assert_heard(Ft8, &messages[2..], T0 + P, 2, &two);
    let cut = incomplete(received(T0, 0, 2), false);
    assert_eq!(b.periods(), [cut, received(T0 + P, 2, 5)]);
    assert_eq!(b.sources(), 1);
}

// Factor: timeMove=movedBack
// Proves: TC-007-012-P
#[test]
fn shack_time_moved_back_a_little_leaves_the_period_in_work_longer() {
    let mut b = Bench::at_t0(|_| ());
    let (one, two) = (early_and_late(), cqs(3));
    let audio = period(Ft8, &one, 17);
    b.feed(&audio[..samples_of_ms(5000)]);
    b.set_clock_correction(-1000);
    b.feed(&audio[samples_of_ms(5000)..]);
    b.feed_silence(samples_of_ms(1000));
    b.feed(&period(Ft8, &two, 18));
    let messages = b.messages();
    assert_heard(Ft8, &messages[..2], T0, 0, &one);
    assert_heard(Ft8, &messages[2..], T0 + P, 2, &two);
    assert_eq!(b.periods(), [received(T0, 0, 2), received(T0 + P, 2, 5)]);
    assert_eq!(b.sources(), 1);
}

// Factor: timeMove=pcClockSetBack
// Factor: timeMove=pcClockSetBack, audioStart=laterStartAfterFirstRun
// Proves: TC-007-012-E
#[test]
fn pc_clock_set_back_begins_one_source_whose_periods_are_decoded_again() {
    for new_start in [false, true] {
        let mut b = Bench::at_t0(|_| ());
        b.feed(&period(Ft8, &cqs(2), 19));
        b.feed(&period(Ft8, &cqs(2), 20)[..samples_of_ms(12_500)]);
        b.take();
        b.move_pc_clock(-30_000);
        if new_start {
            b.begin_new_start();
        }
        b.feed_silence(samples_of_ms(2500));
        let (one, two) = (early_and_late(), cqs(3));
        b.feed(&period(Ft8, &one, 21));
        b.feed(&period(Ft8, &two, 22));
        assert_eq!(b.sources(), 1, "a new start: {new_start}");
        let messages = b.messages();
        assert_heard(Ft8, &messages[..2], T0, 0, &one);
        assert_heard(Ft8, &messages[2..], T0 + P, 2, &two);
        // The first is joined 2.5 s before its end, before its last place.
        let expected = [
            received(T0 - P, 0, 0),
            received(T0, 0, 2),
            received(T0 + P, 2, 5),
        ];
        assert_eq!(b.periods(), expected, "a new start: {new_start}");
    }
}

// Factor: modeChangeWhileDecoding=true, timeMove=pcClockSetBack; from the requirement
// Proves: TC-007-012-E
#[test]
fn set_back_at_a_change_of_the_mode_is_judged_by_the_new_period_length() {
    // The latest FT8 period in work starts at T0 + 15 s. The next sample lies before it by more
    // than an FT4 period, and by less.
    for (before_ms, sources) in [(8000, 3), (7000, 2)] {
        let mut b = Bench::at_t0(|_| ());
        b.feed_silence(samples_of_ms(20_000));
        b.mode(Ft4);
        b.move_pc_clock(-5000 - before_ms);
        b.feed_silence(samples_of_ms(100));
        assert_eq!(b.sources(), sources, "{before_ms} ms before it");
    }
}

// Factor: earlierRun=earlierInWorkAtLastRun
// Proves: TC-007-012-N
#[test]
fn earlier_run_still_in_work_at_the_last_place_leaves_its_period_without_period_decoded() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&period(Ft8, &cqs(4), 23));
    b.feed(&period(Ft8, &cqs(4), 24)[..samples_of_ms(14_300)]);
    assert_eq!(b.periods(), []);
    b.feed_silence(samples_of_ms(700));
    // Every decoder run of the second period came due while the first run was in work.
    b.assert_held();
    let second = incomplete(received(T0 + P, 1, 1), true);
    assert_eq!(b.periods(), [second]);
    b.release();
    let written = b.messages().len() as u32;
    let signals = cqs(2);
    b.feed(&period(Ft8, &signals, 25));
    let third = received(T0 + 2 * P, written, written + 2);
    assert_eq!(b.periods(), [second, third]);
}

// Factor: earlierRun=earlierInWorkAtSourceEnd, audioLostWhileDecoding=true
// Factor: earlierRun=earlierInWorkAtSourceEnd, modeChangeWhileDecoding=true
// Proves: TC-007-012-N
#[test]
fn run_of_the_period_before_in_work_at_the_end_of_the_source_gives_nothing_more() {
    let ends: [fn(&mut Bench); 2] = [Bench::lose_audio, |b| b.mode(Ft4)];
    for end in ends {
        let mut b = Bench::at_t0(|_| ());
        // So that the final decoder run has messages of its own: the first is ended by its time
        // limit, and the second is not made.
        b.pace.hold(hold(First, Begun));
        b.pace.hold(hold(Final, MessageGiven));
        let audio = period(Ft8, &cqs(5), 26);
        b.feed(&audio[..samples_of_ms(13_700)]);
        b.assert_held();
        b.release();
        b.feed(&audio[samples_of_ms(13_700)..]);
        b.feed_silence(samples_of_ms(2000));
        end_source(&mut b, end);
    }
}

// Factor: contextChange=dialChangedInRun
// Factor: contextChange=activityChangedInRun
// Factor: contextChange=callsignChangedInRun
// Proves: TC-007-012-N
#[test]
fn change_of_the_context_during_a_run_drops_its_later_messages() {
    let changes: [fn(&mut Bench); 3] = [
        |b| b.dial(Some(DIAL_2)),
        |b| b.set(|w| w.activity = Activity::FieldDay),
        |b| b.set(|w| w.callsign = "W9XYZ".into()),
    ];
    for (n, change) in changes.into_iter().enumerate() {
        let mut b = Bench::at_t0(|_| ());
        let audio = period(Ft8, &cqs(4), 27);
        b.pace.hold(hold(First, MessageGiven));
        b.feed(&audio[..samples_of_ms(12_000)]);
        b.assert_held();
        change(&mut b);
        b.release();
        assert_eq!(given_in_first(&b), 4, "change {n}");
        b.feed(&audio[samples_of_ms(12_000)..]);
        // The decoder has given the others, so no later decoder run gives them again.
        assert_eq!(b.messages().len(), 1, "change {n}: {:?}", b.texts());
        assert_eq!(b.periods(), [incomplete(received(T0, 0, 1), false)]);

        b.feed(&period(Ft8, &cqs(2), 28));
        let next = received(T0 + P, 1, 3);
        assert_eq!(b.periods().last(), Some(&next), "change {n}");
    }
}

// Factor: contextChange=dialChangedJustBefore
// Proves: TC-007-012-N
#[test]
fn messages_of_a_run_made_soon_after_a_change_of_the_dial_frequency_are_dropped() {
    let mut b = settled(Ft8);
    let audio = period(Ft8, &cqs(3), 29);
    b.feed(&audio[..samples_of_ms(5000)]);
    b.dial(Some(DIAL_2));
    b.feed(&audio[samples_of_ms(5000)..]);
    assert_eq!(given_in_first(&b), 3);
    assert_eq!(b.texts(), Vec::<String>::new());
    assert_eq!(b.periods(), [incomplete(received(T0, 0, 0), false)]);
}

// Factor: contextChange=dialChangedLongBefore
// Proves: TC-007-012-P
#[test]
fn messages_of_runs_made_long_after_a_change_of_the_dial_frequency_are_written() {
    let mut b = settled(Ft8);
    let audio = period(Ft8, &cqs(3), 30);
    b.feed(&audio[..samples_of_ms(1500)]);
    b.dial(Some(DIAL_2));
    b.feed(&audio[samples_of_ms(1500)..]);
    assert_eq!(sorted(b.texts()), said(&cqs(3)));
    assert_eq!(b.periods(), [received(T0, 0, 3)]);
}

// Factor: contextChange=dialChangedLongBefore, exactly at the moment the period takes the dial
// frequency; from the requirement
// Factor: contextChange=dialChangedLongBefore, stationOperatingMode=ft4, at that moment; from the
// requirement
// Factor: contextChange=dialChangedJustBefore, 1 ms after it, in both OperatingModes; from the
// requirement
// Proves: TC-007-012-E
#[test]
fn period_takes_the_dial_frequency_its_time_after_the_change() {
    let rows = [
        (Ft8, place(First), dial_taken::DIAL_TAKEN_FT8_MS),
        (Ft4, last_place(Ft4), dial_taken::DIAL_TAKEN_FT4_MS),
    ];
    for (mode, first_place, taken_after_ms) in rows {
        let block_end = first_place.div_ceil(BLOCK) * BLOCK;
        let made = T0 + ms_of_samples(block_end as i64) + LATENCY_MS as i64;
        for (late_ms, written) in [(0, 2), (1, 0)] {
            let mut b = settled(mode);
            let audio = period(mode, &cqs(2), 31);
            let changed = made - taken_after_ms;
            let given = samples_of_ms(changed - T0 - LATENCY_MS as i64);
            b.feed(&audio[..given]);
            assert_eq!(b.shack_time_ms(), changed);
            b.wait(late_ms);
            b.dial(Some(DIAL_2));
            b.feed(&audio[given..block_end]);
            assert_eq!(b.pace.runs().len(), 1);
            assert_eq!(b.messages().len(), written, "{mode:?}, {late_ms} ms late");
        }
    }
}

// Factor: contextChange=dialChangedInRun, the dial frequency goes or comes; from the requirement
// Proves: TC-007-012-E
#[test]
fn absent_dial_frequency_is_no_other_one() {
    for (at_start, in_run) in [(None, None), (Some(DIAL), None), (None, Some(DIAL))] {
        let mut b = Bench::at_t0(|w| w.dial = at_start);
        let audio = period(Ft8, &cqs(3), 32);
        b.pace.hold(hold(First, MessageGiven));
        b.feed(&audio[..samples_of_ms(12_000)]);
        b.assert_held();
        b.dial(in_run);
        b.release();
        b.feed(&audio[samples_of_ms(12_000)..]);
        assert_eq!(sorted(b.texts()), said(&cqs(3)), "{at_start:?}, {in_run:?}");
        assert_eq!(b.periods(), [received(T0, 0, 3)]);
    }
}

// Factor: base run, the slice audio cut into other blocks; from the requirement
// Proves: TC-007-012-E
#[test]
fn result_is_the_same_however_the_audio_is_cut_into_blocks() {
    let audio = [period(Ft8, &early_and_late(), 33), period(Ft8, &cqs(3), 34)].concat();
    let given = |block: usize| {
        let mut b = Bench::at_t0(|_| ());
        b.block = block;
        b.feed(&audio);
        (b.messages(), b.periods(), b.pace.runs())
    };
    let expected = given(BLOCK);
    assert_eq!(expected.0.len(), 5);
    let all = [First, Second, Final];
    let runs: Vec<_> = [T0, T0 + P]
        .into_iter()
        .flat_map(|start| all.map(|run| (start, Some(run))))
        .collect();
    assert_eq!(expected.2, runs);
    // The longest spans a period start, and no two places.
    for block in [160, 4096, 9973] {
        assert_eq!(given(block), expected, "blocks of {block} samples");
    }
}

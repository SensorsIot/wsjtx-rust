//! The sound of a message, sample by sample, at the output AudioEndpoint: the real controller with a
//! controlled clock, radio and audio endpoints.
mod common;

use std::f64::consts::PI;

use common::radio::{Does, X};
use common::sound::scale;
use common::{Event, Setup, World, A, STEP_MS};
use wsjt_rust_transmit::TransmitterUse::ForMessage;

/// The samples of a ms.
const PER_MS: usize = 48;
/// How long a late message rises: the rise of FT4.
const RISE_MS: usize = 48;
/// The steepest step of the rise of FT8, half a cosine in 20 ms: no late message starts harder.
const STEEPEST: f64 = PI / 2.0 / (20 * PER_MS) as f64;
/// From the last sample until the PTT goes off.
const TAIL_MS: i64 = 200;
/// What the order to release takes: its exchange with the radio, and that of a reading in work.
const RELEASE_TAKES_MS: i64 = 50;

/// How long the radio takes to answer the key, and how long after that its key is confirmed.
const KEY_TAKES_MS: i64 = 400;
const CONFIRMED_AFTER_MS: i64 = 110;

/// The key is confirmed this many ms after the message is given, whose first `skip_ms` have passed
/// already.
#[track_caller]
fn a_late_message_rises_and_keeps_its_time(late_ms: usize, skip_ms: usize) {
    let what = format!("{late_ms} ms late, begun {skip_ms} ms after its start");
    let mut w = World::linked(Setup::cat().direct());
    let mark = w.mark();
    w.radio.once(X::Key, Does::AnswersAfter(KEY_TAKES_MS));
    w.request(A, ForMessage);
    w.until("the key command", 1000, |w| w.radio.in_work(X::Key));
    w.run_ms(KEY_TAKES_MS + CONFIRMED_AFTER_MS - late_ms as i64);
    let (given, starved) = w.output.last(|s| (s.heard(0).len(), s.starved));
    let samples = w.waveform(A, 1500, skip_ms * PER_MS);
    w.until("the start of the message", 1000, |w| {
        w.happened(mark, &Event::AudioStarted(A)) == 1
    });
    let starved = w.output.last(|s| s.starved) - starved;
    assert_eq!(starved, 0, "inconclusive: the time is counted in frames");
    w.until("the end of the message", 2500, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });

    let heard = w.output.last(|s| s.heard(0)).split_off(given);
    let first = heard.iter().position(|x| *x != 0.0).expect("a sound");
    let was_late = first / PER_MS;
    assert!(
        was_late.abs_diff(late_ms) <= STEP_MS as usize,
        "inconclusive, {what}: the key came {was_late} ms late"
    );
    // The sample that sounds this many samples after the message was given.
    let due = |at: usize| samples[skip_ms * PER_MS + at] * scale(-10);
    let end = samples.len() - skip_ms * PER_MS;
    let gain: Vec<f64> = (first..first + RISE_MS * PER_MS)
        .map(|at| f64::from(heard[at]) / f64::from(due(at)))
        .collect();
    assert!(
        gain[0] <= STEEPEST,
        "{what}: a click, it starts at {} of its strength",
        gain[0]
    );
    for (at, step) in gain.windows(2).map(|g| g[1] - g[0]).enumerate() {
        assert!(
            (-1e-5..=STEEPEST + 1e-5).contains(&step),
            "{what}: a jump in the rise, by {step} of its strength at sample {at}"
        );
    }
    let risen = first + RISE_MS * PER_MS;
    for (at, sample) in (risen..).zip(&heard[risen..end]) {
        assert!(
            (sample - due(at)).abs() <= 1e-6,
            "{what}: sample {at} after the message was given is {sample}, not {}: it is not at the \
             time it has in a message that starts in time",
            due(at)
        );
    }
    assert!(
        heard[end..].iter().all(|x| *x == 0.0),
        "{what}: silence after the last sample"
    );
}

// Where the radio confirms the PTT late, a start at full strength is a click over the whole band, and
// a message moved in time is not decoded. The same holds for a message begun late in its period.
// Proves: TC-009-030
#[test]
fn a_late_message_rises_softly_and_plays_each_later_sample_at_its_time() {
    a_late_message_rises_and_keeps_its_time(30, 0);
    a_late_message_rises_and_keeps_its_time(400, 0);
    a_late_message_rises_and_keeps_its_time(30, 500);
}

// The thread that serves the radio waits for it at times: a message that waits with it breaks on the
// air.
// Proves: TC-009-028
#[test]
fn a_message_sounds_whole_while_the_radio_thread_is_held_up_for_300_ms() {
    let mut w = World::linked(Setup::cat().direct());
    w.keyed_for(A, ForMessage);
    let mark = w.mark();
    let samples = w.waveform(A, 2000, 0);
    assert_eq!(w.happened(mark, &Event::AudioStarted(A)), 1);
    let sounding = |w: &World| {
        let mut heard = w.output.last(|s| s.heard(0));
        heard.retain(|x| *x != 0.0);
        heard
    };
    let starved = w.output.last(|s| s.starved);

    w.run_ms(1000);
    // The time goes on for the output, and the controller does not come round.
    w.clock.goes_on(300);
    w.output.plays(300);
    w.until("the last sample", 1500, |w| {
        sounding(w).len() >= samples.len()
    });

    let silent = w.output.last(|s| s.starved) - starved;
    assert_eq!(silent, 0, "samples of silence in the message");
    let expected: Vec<f32> = samples.iter().map(|x| x * scale(-10)).collect();
    let heard = sounding(&w);
    assert_eq!(heard.len(), expected.len(), "each sample once");
    let wrong = (0..heard.len()).find(|n| (heard[*n] - expected[*n]).abs() > 1e-6);
    assert_eq!(
        wrong, None,
        "the first sample out of its order or its level"
    );
    w.until("the end told", 1000, |w| {
        w.happened(mark, &Event::AudioEnded(A)) == 1
    });
}

/// A message of the OwnStation plays to its last sample; the time of that sample, and at most a
/// step after it.
#[track_caller]
fn plays_to_its_last_sample(w: &mut World) -> i64 {
    w.on_the_air(A);
    // Shorter than the message, whose samples are not looked at one by one until then.
    w.run_ms(12_000);
    let last = |w: &World| {
        w.output
            .last(|s| s.heard(0))
            .iter()
            .rposition(|x| *x != 0.0)
    };
    let mut before = last(w);
    loop {
        w.step();
        let now = last(w);
        if now == before {
            return w.clock.passed_ms() - STEP_MS;
        }
        before = now;
    }
}

// The last sound is still on its way through the PC and the radio when Windows has played it: with the
// PTT off by then, the end of the signal is cut off with a click. A halt does not wait for it.
// Proves: TC-009-031
#[test]
fn the_ptt_goes_off_200_ms_after_the_last_sample_and_at_a_halt_meanwhile_at_once() {
    let mut w = World::linked(Setup::cat());
    let last = plays_to_its_last_sample(&mut w);
    while w.clock.passed_ms() < last + TAIL_MS {
        let since = w.clock.passed_ms() - last;
        assert!(
            w.radio.transmitting(),
            "off {since} ms after the last sample"
        );
        w.step();
    }
    w.until("the PTT off after the 200 ms", RELEASE_TAKES_MS, |w| {
        !w.radio.transmitting()
    });

    let mut w = World::linked(Setup::cat());
    let last = plays_to_its_last_sample(&mut w);
    while w.clock.passed_ms() < last + TAIL_MS / 2 {
        w.step();
    }
    assert!(w.radio.transmitting(), "on until the halt");
    w.emergency_halt();
    w.until("the PTT off at the halt", RELEASE_TAKES_MS, |w| {
        !w.radio.transmitting()
    });
}

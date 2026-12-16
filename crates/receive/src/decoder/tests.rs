use std::sync::{Condvar, Mutex};
use std::time::Duration;

use super::*;
use crate::decoder_run::Knowledge;
use crate::neighbours::{Activity, DecodeDepth};
use crate::port::FT8DecoderRun;

/// Holds the decoder at each step until it is let go on, and keeps the steps.
#[derive(Default)]
struct Pace {
    steps: Mutex<(Vec<DecoderPoint>, usize)>,
    moved: Condvar,
}

impl DecoderPaceSeam for Pace {
    fn reached(&self, step: DecoderStep) {
        let mut steps = self.steps.lock().unwrap();
        steps.0.push(step.point);
        self.moved.notify_all();
        let reached = steps.0.len();
        let _held = self
            .moved
            .wait_while(steps, |(_, let_go)| *let_go < reached)
            .unwrap();
    }
}

impl Pace {
    fn let_go(&self, steps: usize) {
        self.steps.lock().unwrap().1 += steps;
        self.moved.notify_all();
    }

    /// Waits until the decoder has reached so many steps.
    fn reached(&self, steps: usize) -> Vec<DecoderPoint> {
        let guard = self.steps.lock().unwrap();
        let (guard, _) = self
            .moved
            .wait_timeout_while(guard, Duration::from_secs(60), |(points, _)| {
                points.len() < steps
            })
            .unwrap();
        guard.0.clone()
    }
}

fn silent_run(which: FT8DecoderRun) -> DecoderRun {
    DecoderRun {
        period_start_ms: 15_000,
        source: 1,
        kind: RunKind::Ft8(which),
        samples: vec![0; 1000],
        knowledge: Knowledge {
            own_callsign: "K1ABC".to_string(),
            other_callsign: String::new(),
            other_grid: String::new(),
            step: 0,
            rx_offset_hz: 1500.0,
            tx_offset_hz: 1500.0,
            enable_ap: true,
            depth: DecodeDepth::Deep,
            activity: Activity::None,
            cq_only: false,
        },
    }
}

/// Takes what the decoder gives until its end.
fn until_end(decoder: &mut Decoder) -> Given {
    loop {
        if let Some(given) = decoder.take() {
            return given;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_run_without_audio_ends_as_usual_and_teaches_nothing() {
    let pace = Arc::new(Pace::default());
    let mut decoder = Decoder::new(pace.clone());
    decoder.make(silent_run(FT8DecoderRun::Final));
    assert_eq!(pace.reached(1), [DecoderPoint::Begun]);
    assert_eq!(decoder.take(), None);
    pace.let_go(1);
    assert_eq!(
        pace.reached(2),
        [DecoderPoint::Begun, DecoderPoint::BeforeEnd]
    );
    assert_eq!(decoder.take(), None);
    pace.let_go(1);
    assert_eq!(pace.reached(3)[2], DecoderPoint::EndGiven);
    // The end is there as soon as the decoder says so, while it is still held.
    assert_eq!(decoder.take(), Some(Given::End { withdrawn: false }));
    assert!(decoder.hashed_callsigns().hashed_callsigns.is_empty());
}

#[test]
fn a_restart_leaves_the_held_run_behind_and_keeps_the_callsigns() {
    let pace = Arc::new(Pace::default());
    let mut decoder = Decoder::new(pace.clone());
    decoder.learn_packed("CQ W9XYZ EN37", "K1ABC");
    decoder.make(silent_run(FT8DecoderRun::First));
    pace.reached(1);
    decoder.restart();
    pace.let_go(2);
    pace.reached(2);
    decoder.make(silent_run(FT8DecoderRun::Second));
    pace.let_go(2);
    // Only the end of the run made after the restart comes.
    assert_eq!(until_end(&mut decoder), Given::End { withdrawn: false });
    pace.reached(4);
    thread::sleep(Duration::from_millis(20));
    assert_eq!(decoder.take(), None);
    let table = decoder.hashed_callsigns().hashed_callsigns;
    assert!(table.iter().any(|entry| entry.callsign == "W9XYZ"));
}

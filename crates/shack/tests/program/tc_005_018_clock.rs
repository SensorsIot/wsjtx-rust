//! TC-005-018 "Invented courses with faults from outside leave the messages of a QSO and their times
//! alone": the clock on which the courses run. A busy PC gives a decoder's thread its turn late; here
//! the test holds that thread up itself, and `TestPace` is told nothing of it.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use wsjt_rust_receive::{DecoderPaceSeam, DecoderPoint, DecoderStep};
use wsjt_rust_shack::ShackLife;

use crate::common::program::{RadioSetup, Start, TestPace, TestProgram, PERIOD_MS, STEP_MS};
use crate::common::{HangGuard, TestFolder, HANGS};

/// How long a step of the clock is given to end while the decoder run is held up. A step that waits
/// for the run takes all of it, and a slow PC changes nothing in that.
const STEP_GIVEN: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    /// The first decoder run of the period that starts then is to be held up; none yet.
    Expected(Option<i64>),
    HeldUp,
    LetGo,
    EndGiven,
}

/// Holds one decoder run up on its thread.
struct HoldUp {
    /// Begun: before `TestPace` hears that the run has begun. BeforeEnd: after it has heard that the
    /// run is over, and before the end is given.
    at: DecoderPoint,
    run: Mutex<Run>,
    changed: Condvar,
}

impl HoldUp {
    fn run(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn comes(&self, step: DecoderStep) {
        let mut run = self.run();
        if *run != Run::Expected(Some(step.period_start_ms)) {
            return;
        }
        *run = Run::HeldUp;
        while *run == Run::HeldUp {
            run = self.changed.wait(run).unwrap_or_else(|p| p.into_inner());
        }
    }

    fn let_go(&self) {
        *self.run() = Run::LetGo;
        self.changed.notify_all();
    }
}

/// Lets the run go when the test ends, also by a failure, so that the program can close.
struct LetsGo<'a>(&'a HoldUp);

impl Drop for LetsGo<'_> {
    fn drop(&mut self) {
        self.0.let_go();
    }
}

/// The TestPace of the program behind the HoldUp.
struct HeldUpPace {
    pace: Arc<TestPace>,
    hold_up: Arc<HoldUp>,
}

impl DecoderPaceSeam for HeldUpPace {
    fn reached(&self, step: DecoderStep) {
        let is_at = |point| step.point == point && self.hold_up.at == point;
        if is_at(DecoderPoint::Begun) {
            self.hold_up.comes(step);
        }
        if step.point == DecoderPoint::EndGiven {
            let mut run = self.hold_up.run();
            if *run == Run::LetGo {
                *run = Run::EndGiven;
            }
        }
        self.pace.reached(step);
        if is_at(DecoderPoint::BeforeEnd) {
            self.hold_up.comes(step);
        }
    }
}

/// A decoder run is held up at this point: a step of the clock does not end before the run is let go
/// and its end is given.
#[track_caller]
fn the_clock_waits_for_a_run_held_up(at: DecoderPoint) {
    let folder = TestFolder::new();
    let hold_up = Arc::new(HoldUp {
        at,
        run: Mutex::new(Run::Expected(None)),
        changed: Condvar::new(),
    });
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let of_program = Arc::clone(&hold_up);
    start.put_in = Some(Box::new(move |seams, _, pace| {
        seams.decoder_pace = Arc::new(HeldUpPace {
            pace: Arc::clone(pace),
            hold_up: Arc::clone(&of_program),
        });
    }));
    let program = TestProgram::start_active(&start);
    // Dropped before the program, which closes only once its decoder goes on.
    let _lets_go = LetsGo(&hold_up);
    let over = || program.life() == ShackLife::Ended;
    let follow = |ms: i64| {
        let step = || program.clock.step(ms);
        program.pace.try_follow(ms, step, over, STEP_GIVEN)
    };

    let period = program.period_start() + PERIOD_MS;
    *hold_up.run() = Run::Expected(Some(period));
    let mut guard = HangGuard::new(HANGS);
    let mut followed = Ok(());
    while *hold_up.run() != Run::HeldUp {
        assert!(
            !guard.is_over(),
            "inconclusive: no decoder run of the period came to {at:?}: {followed:?}"
        );
        // A step that has not ended on a slow PC is waited for again.
        followed = follow(if followed.is_ok() { STEP_MS } else { 0 });
    }

    let followed = follow(STEP_MS);
    let of_period = format!("of the period {period}");
    let waits_for_run = |missing: &Vec<String>| {
        let mut ends = missing.iter();
        ends.any(|end| end.contains("the decoder run") && end.contains(&of_period))
    };
    assert!(
        followed.as_ref().is_err_and(waits_for_run),
        "the clock of the tests goes on without a decoder run held up at {at:?}, so on a busy PC a \
         message is missing by chance; the step waited for: {followed:?}"
    );

    hold_up.let_go();
    program.pace.follow(0, || {}, over);
    assert_eq!(
        *hold_up.run(),
        Run::EndGiven,
        "the step of the clock ended before the end of the decoder run was given"
    );
}

// A busy PC may start the decoder late. Were the test clock to go on meanwhile, a message of a QSO
// would be missing by chance, and a real fault that loses one would be taken for chance too.
// Proves: TC-005-018
#[test]
fn the_test_clock_waits_for_a_decoder_run_that_is_ordered_and_begins_late() {
    the_clock_waits_for_a_run_held_up(DecoderPoint::Begun);
}

// A busy PC may also stop the decoder between its last message and its end, on which the next message
// of a QSO is decided: were the test clock to go on, that message would be late or missing by chance.
// Proves: TC-005-018
#[test]
fn the_test_clock_waits_for_a_decoder_run_that_has_decoded_and_gives_its_end_late() {
    the_clock_waits_for_a_run_held_up(DecoderPoint::BeforeEnd);
}

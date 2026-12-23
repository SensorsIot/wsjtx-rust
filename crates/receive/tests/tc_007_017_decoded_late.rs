//! TC-007-017: whether a period was decoded too late to act on (CL-007-14).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::signal::*;
use common::*;
use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::DecoderPoint::{Begun, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{Final, First};
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::PeriodDecoded;

/// The moment the start window of the period after the first closes.
fn window_closes(b: &Bench, mode: OperatingMode) -> i64 {
    let period = period_ms(mode);
    T0 + period + period * b.world.borrow().latest_start_pct / 100
}

fn only_period(b: &Bench) -> PeriodDecoded {
    let periods = b.periods();
    assert_eq!(periods.len(), 1, "{periods:?}");
    periods[0]
}

// Proves: TC-007-017-P
#[test]
fn period_decoded_before_the_next_begins_is_in_time() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &cqs(2), 1));
    assert_eq!(only_period(&b), received(T0, 0, 2));
}

// Factor: cause=lastRunNotMade
// Proves: TC-007-017-P
#[test]
fn period_whose_last_run_is_not_made_is_late() {
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, Begun));
    b.feed(&period(Ft8, &cqs(2), 1)[..samples_of_ms(14_700)]);
    b.assert_held();
    assert_eq!(b.periods(), []);
    // The decoder run in work comes to its time limit, which passed long ago.
    b.release();
    let written = b.messages().len() as u32;
    assert_eq!(
        only_period(&b),
        PeriodDecoded {
            complete: false,
            decoded_late: true,
            ..received(T0, 0, written)
        }
    );
}

// Factor: cause=runWithdrawn
// Proves: TC-007-017-P
#[test]
fn period_with_a_run_withdrawn_for_lack_of_progress_is_late_in_the_window_too() {
    // The window closes after the stall time of the final decoder run.
    let mut b = Bench::at_t0(|w| w.latest_start_pct = 90);
    let signals = cqs(2);
    b.pace.hold(hold(Final, Begun));
    b.feed(&period(Ft8, &signals, 1));
    b.assert_held();
    let written = b.messages().len() as u32;
    let made = T0 + ms_of_samples(place(Final) as i64) + LATENCY_MS as i64;
    b.wait_until(made + schedule::FT8_STALL_MS);
    assert!(b.shack_time_ms() < window_closes(&b, Ft8));
    assert_eq!(
        only_period(&b),
        PeriodDecoded {
            complete: false,
            decoded_late: true,
            ..received(T0, 0, written)
        }
    );
}

// Factor: cause=doneAfterStartWindow
// Factor: cause=doneAfterStartWindow, just before and just after the window closes, in FT8 and in
// FT4; from the requirement
// Proves: TC-007-017-E
#[test]
fn period_done_after_the_start_window_has_closed_is_late() {
    for mode in [Ft8, Ft4] {
        for (past_closing, late) in [(-1, false), (1, true)] {
            let mut b = Bench::at_t0(|w| w.mode = mode);
            let point = match mode {
                Ft8 => hold(Final, Begun),
                Ft4 => hold_any(MessageGiven),
            };
            b.pace.hold(point);
            b.feed(&period(mode, &cqs(2), 1));
            b.assert_held();
            let moment = window_closes(&b, mode) + past_closing;
            b.wait_until(moment);
            assert_eq!(b.periods(), []);
            b.release();
            assert_eq!(
                only_period(&b),
                PeriodDecoded {
                    decoded_late: late,
                    ..received(T0, 0, 2)
                },
                "{mode:?} {past_closing} ms"
            );
        }
    }
}

// Factor: cause=afterTransmitPeriod
// Proves: TC-007-017-N
#[test]
fn transmit_period_is_never_late() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &cqs(2), 1);
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.feed(&audio[samples_of_ms(12_000)..]);
    b.on_air(false);
    b.feed_silence(samples_of_ms(1000));
    b.wait_until(window_closes(&b, Ft8) + 1);
    assert_eq!(b.periods(), []);
    b.release();
    let written = b.messages().len() as u32;
    assert!(written > 0);
    assert_eq!(
        only_period(&b),
        PeriodDecoded {
            complete: false,
            transmit_period: true,
            decoded_late: false,
            ..received(T0, written, written)
        }
    );
}

//! TC-003-004: a message on the air becomes its DecodedMessage in the band picture (CL-003-11,
//! CL-003-15).
//!
//! The stations transmit the strong level of DecodeQuality, period after period, on the live
//! slice audio. Its samples come 100 ms before the period starts of the shack time, and the clock
//! correction is not 0, so that the true DT is the DT transmitted less 0.1 s.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::corpus::{level, of_mode};
use common::model::quality;
use common::signal::*;
use common::*;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};

const EARLY_MS: i64 = 100;

#[track_caller]
fn assert_written_as_transmitted(mode: OperatingMode) {
    let p = period_ms(mode);
    let periods = level(of_mode(mode, "{mode}StrongSnrDb"), 20_000);
    let mut b = Bench::with(|w| {
        w.mode = mode;
        w.clock_correction_ms = 300;
        // The shack starts before the slice audio, which starts a period before T0.
        w.pc_ms = (T0 - p - 2000) as f64;
    });
    let lead = samples_of_ms(p - 2 * EARLY_MS);
    b.start_audio_at(T0 - p + EARLY_MS);
    b.feed(&noise(lead, 20_100));
    for period in &periods {
        b.feed(&period.audio(mode));
    }
    b.feed(&noise(samples_of_ms(p), 20_101));

    let decoded = b.periods();
    let mut written = 0;
    for (n, period) in periods.iter().enumerate() {
        let start = T0 + n as i64 * p;
        let found = decoded.iter().find(|d| d.period_start_ms == start);
        let found = found.unwrap_or_else(|| panic!("the PeriodDecoded of {start}"));
        assert!(found.complete && !found.transmit_period, "{found:?}");
        let signal = &period.signals[0];
        let true_dt = signal.dt - EARLY_MS as f64 / 1000.0;
        let messages = b.messages();
        let message = messages.iter().find(|m| m.period_start_ms == start);
        if let Some(m) = message {
            let numbers = found.first_number..found.next_number;
            assert!(numbers.contains(&m.message_number), "{m:?} {found:?}");
            let dt_ok = (m.dt_s - true_dt).abs() <= of_mode(mode, "{mode}DTToleranceS");
            written += usize::from(m.content == signal.text && dt_ok);
        }
    }
    let pct = written as f64 * 100.0 / periods.len() as f64;
    assert!(pct >= quality("strongDecodedPct"), "{pct} %");
}

// Proves: TC-003-004-P
#[test]
fn ft8_messages_on_the_air_are_written_with_their_text_period_and_dt() {
    assert_written_as_transmitted(Ft8);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-003-004-P
#[test]
fn ft4_messages_on_the_air_are_written_with_their_text_period_and_dt() {
    assert_written_as_transmitted(Ft4);
}

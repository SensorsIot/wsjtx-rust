//! TC-006-001 "A start planned for its period". Base run: FT8, the message is there before its
//! period, and the approval comes before the audio delay.

mod common;

use common::*;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_transmit::*;

const OFFSET: f64 = STORED_HZ as f64;

/// The request comes with the period start and the whole waveform with the audio delay, neither a
/// ms earlier.
fn starts_on_time(mode: OperatingMode) {
    let mut b = Bench::sending(mode);
    b.to(-1);
    assert_eq!(b.take_course(), [], "before the period start");
    b.to(0);
    assert_eq!(b.take_course(), [request(OFFSET)], "at the period start");
    b.approve(0);
    b.to(audio_delay_ms(mode) - 1);
    assert_eq!(b.take_course(), [], "before the audio delay");
    b.to(audio_delay_ms(mode));
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples: 0 }]);
}

// An early FT8 request must wait for our turn so the listener hears the first sample on time.
// Proves: TC-006-001
#[test]
fn a_message_before_its_period_starts_at_the_period_start_and_sounds_at_the_audio_delay() {
    starts_on_time(Ft8);
}

// FT4 must use its own delay so the listener hears the start of the frame.
// Proves: TC-006-001
#[test]
fn an_ft4_message_before_its_period_starts_by_the_figures_of_ft4() {
    starts_on_time(Ft4);
}

// A late reply must skip missed samples so it ends before the OtherStation answers.
// Proves: TC-006-001
#[test]
fn a_message_due_inside_the_window_is_asked_for_at_once_and_leaves_out_what_has_passed() {
    let mut b = Bench::new(Ft8);
    let late_ms = audio_delay_ms(Ft8) + 2345;
    b.to(late_ms);
    b.message(TEXT);
    let mut calls = b.take_course();
    calls.retain(|c| !matches!(c, Call::Need(_)));
    assert_eq!(calls, [request(OFFSET)], "at once");
    b.approve(0);
    let skip_samples = (2345 * SAMPLES_PER_MS) as usize;
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples }]);
}

/// A message that comes `at` ms after T0 waits for the next own period.
fn waits_for_the_next_own_period(mode: OperatingMode, at: i64) {
    let next = 2 * period_ms(mode);
    let mut b = Bench::new(mode);
    b.to(at);
    b.message(TEXT);
    b.to(next - 1);
    let calls = b.take_course();
    assert_eq!(calls, [Call::Need(Some(TransmitterNeed::ForQso))]);
    b.to(next);
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// Even with the window open an empty FT4 frame must wait to avoid keying into silence.
// Proves: TC-006-001
#[test]
fn an_ft4_message_due_from_the_waveform_s_end_waits_though_the_window_is_open() {
    let end = audio_delay_ms(Ft4) + waveform_ms(Ft4);
    assert!(end < window_end_ms(Ft4), "the window is open then");
    waits_for_the_next_own_period(Ft4, end);
}

// The final millisecond of FT4 must still go out while there are samples left to send.
// Proves: TC-006-001
#[test]
fn an_ft4_message_due_1_ms_before_the_waveform_s_end_starts_with_what_is_left() {
    let mut b = Bench::new(Ft4);
    b.to(audio_delay_ms(Ft4) + waveform_ms(Ft4) - 1);
    b.message(TEXT);
    b.approve(0);
    let skip_samples = ((waveform_ms(Ft4) - 1) * SAMPLES_PER_MS) as usize;
    let last = b.take_course().pop();
    assert_eq!(last, Some(Call::Waveform { skip_samples }));
}

// The OwnStation must listen through the OtherStation's turn so their signals do not overlap.
// Proves: TC-006-001
#[test]
fn a_message_due_in_a_period_of_the_other_parity_waits_for_the_own_one() {
    waits_for_the_next_own_period(Ft8, period_ms(Ft8) + 100);
}

// A message at the cutoff must wait for our next turn to avoid an excessively late start.
// Proves: TC-006-001
#[test]
fn a_message_due_when_the_window_closes_waits_for_the_next_own_period() {
    waits_for_the_next_own_period(Ft8, window_end_ms(Ft8));
}

// A reply just inside the cutoff must still get this turn so the OtherStation need not wait.
// Proves: TC-006-001
#[test]
fn a_message_due_1_ms_before_the_window_closes_is_asked_for_at_once() {
    let mut b = Bench::new(Ft8);
    b.to(window_end_ms(Ft8) - 1);
    b.message(TEXT);
    assert_eq!(b.take_course().last(), Some(&request(OFFSET)));
}

// Permission restored after a halt must not send a second message in a period already used.
// Proves: TC-006-001
#[test]
fn a_period_in_which_a_transmission_started_takes_no_second_one() {
    let mut b = Bench::on_the_air(Ft8);
    b.to(1000);
    b.tell(|t| t.transmit_allowed_changed(false));
    b.take();
    b.tell(|t| t.transmit_allowed_changed(true));
    b.to(2 * period_ms(Ft8) - 1);
    assert_eq!(b.take_course(), []);
    b.to(2 * period_ms(Ft8));
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// A slow approval must skip exactly the elapsed audio to keep the frame in its period.
// Proves: TC-006-001
#[test]
fn an_approval_after_the_audio_delay_starts_the_audio_at_the_sample_of_that_moment() {
    let mut b = Bench::sending(Ft8);
    b.to(audio_delay_ms(Ft8) + 777);
    assert_eq!(b.take_course(), [request(OFFSET)]);
    b.approve(0);
    let skip_samples = (777 * SAMPLES_PER_MS) as usize;
    assert_eq!(b.take_course(), [Call::Waveform { skip_samples }]);
}

/// An approval `at` ms after the period start gives no audio: the transmitter goes back, and the
/// message starts in the next own period.
fn approved_too_late(mode: OperatingMode, at: i64) {
    let mut b = Bench::sending(mode);
    b.to(at);
    b.take();
    b.approve(0);
    assert_eq!(b.take_course(), [RELEASE]);
    assert!(!b.transmit.on_air());
    b.to(2 * period_ms(mode));
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// Approval after the final FT4 sample must free the transmitter for another OwnStation.
// Proves: TC-006-001
#[test]
fn an_ft4_approval_at_the_waveform_s_end_gives_the_transmitter_back() {
    approved_too_late(Ft4, audio_delay_ms(Ft4) + waveform_ms(Ft4));
}

// Approval at the cutoff must release the transmitter without sending a late fragment.
// Proves: TC-006-001
#[test]
fn an_approval_when_the_window_closes_gives_the_transmitter_back() {
    approved_too_late(Ft8, window_end_ms(Ft8));
}

// Approval just before the cutoff must preserve the remaining audio for this turn.
// Proves: TC-006-001
#[test]
fn an_approval_1_ms_before_the_window_closes_gives_the_audio() {
    let mut b = Bench::sending(Ft8);
    b.to(window_end_ms(Ft8) - 1);
    b.approve(0);
    let passed_ms = window_end_ms(Ft8) - 1 - audio_delay_ms(Ft8);
    let skip_samples = (passed_ms * SAMPLES_PER_MS) as usize;
    let last = b.take_course().pop();
    assert_eq!(last, Some(Call::Waveform { skip_samples }));
}

// Changing sides of the exchange must move the next request to the new turn to avoid a collision.
// Proves: TC-006-001
#[test]
fn a_changed_own_parity_moves_the_start_to_the_periods_of_that_parity() {
    let mut b = Bench::sending(Ft8);
    b.tell(|t| t.own_parity_changed(wsjt_rust_qso::PeriodParity::Odd));
    b.to(period_ms(Ft8) - 1);
    assert_eq!(b.take_course(), []);
    b.to(period_ms(Ft8));
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// Switching to FT4 must follow its shorter periods so the first call goes out on our turn.
// Proves: TC-006-001
#[test]
fn a_changed_operating_mode_moves_the_start_to_the_periods_of_that_mode() {
    let mut b = Bench::new(Ft8);
    b.tell(|t| t.operating_mode_changed(Ft4));
    b.to(1);
    b.tell(|t| t.transmit_allowed_changed(false));
    b.message(TEXT);
    b.to(period_ms(Ft4));
    b.tell(|t| t.transmit_allowed_changed(true));
    b.take();
    b.to(2 * period_ms(Ft4) - 1);
    assert_eq!(b.take_course(), []);
    b.to(2 * period_ms(Ft4));
    assert_eq!(b.take_course(), [request(OFFSET)]);
}

// Rounding down keeps the display from telling the operator the cutoff came early.
// Proves: TC-006-001
#[test]
fn the_part_of_the_period_gone_by_is_in_whole_percent_rounded_down() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::new(mode);
        for (at, pct) in [(0, 0), (period_ms(mode) / 2, 50)] {
            b.to(at);
            assert_eq!(b.transmit.period_gone_pct(), pct, "{mode:?} at {at} ms");
        }
        let latest = transmit::LATEST_START_PCT;
        b.to(window_end_ms(mode) - 1);
        assert_eq!(b.transmit.period_gone_pct(), latest - 1);
        b.to(window_end_ms(mode));
        assert_eq!(b.transmit.period_gone_pct(), latest);
        b.to(period_ms(mode) - 1);
        assert_eq!(b.transmit.period_gone_pct(), 99);
        b.to(period_ms(mode));
        assert_eq!(b.transmit.period_gone_pct(), 0);
    }
}

// An unsynchronized OwnStation must stay silent to avoid calling across an OtherStation's turn.
// Proves: TC-006-001
#[test]
fn nothing_starts_while_the_shack_time_is_unsynchronized() {
    let mut b = Bench::sending(Ft8);
    b.unsynchronize();
    b.to(window_end_ms(Ft8));
    let calls = b.take_course();
    assert!(
        !calls.iter().any(|c| matches!(c, Call::Waveform { .. })),
        "{calls:?}"
    );
    assert_eq!(
        b.transmit.refusal(),
        Some(TransmissionRefusal::ShackTimeNotSynchronized)
    );
}

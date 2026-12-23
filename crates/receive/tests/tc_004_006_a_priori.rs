//! TC-004-006: the expected messages the decoder tries (CL-007-10), against what WSJT-X's own
//! programs give for the same audio (common/apriori.rs; fixtures/decoder/reference/apriori).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::apriori::{reference, Reference, TX_HZ};
use common::signal::*;
use common::*;
use wsjt_rust_receive::decoder_run_schedule::FT8_STALL_MS;
use wsjt_rust_receive::DecoderPoint::{BeforeEnd, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{Final, First};
use wsjt_rust_receive::OperatingMode::Ft4;
use wsjt_rust_receive::{APrioriContext, Activity, DecodedMessage, SetRxOffset};

const P: i64 = 15_000;

/// What befalls the earlier period of the same parity.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Earlier {
    Decoded,
    /// The decoder is restarted during its final decoder run, after its messages.
    Restarted,
    /// An FT4 decoder run is made between it and the period compared.
    Ft4Between,
    /// The source ends after its messages, while its first decoder run is in work.
    Withdrawn,
}

/// The Bench with the station's knowledge that the reference program was given, or, where jt9
/// cannot be told it, what the reference is made for.
fn bench(r: &Reference, set: impl FnOnce(&mut World)) -> Bench {
    let mut b = Bench::with(|w| {
        w.mode = r.mode;
        w.enable_ap = !r.ap_off;
        // A station that never was allowed to transmit expects only CQ (CL-010-26).
        w.transmit_allowed = !r.cq_only;
        w.callsign = r.own.into();
        w.activity = r.activity;
        w.tx_offset_hz = TX_HZ;
        w.context = APrioriContext {
            other_callsign: r.other.map(|(callsign, _)| callsign.into()),
            other_grid: r.other.and_then(|(_, grid)| grid).map(Into::into),
            step: r.step,
            qso_active: r.other.is_some(),
        };
        set(w);
    });
    b.receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: r.rx_hz(),
    });
    b
}

/// Decodes the reference's audio, the earlier period first, and gives the messages of the period
/// compared.
fn decode(r: &Reference, earlier: Earlier, set: impl FnOnce(&mut World)) -> Vec<DecodedMessage> {
    let mut b = bench(r, set);
    b.start_audio_at(T0);
    if r.earlier || earlier != Earlier::Decoded {
        let audio = r.earlier_audio();
        match earlier {
            Earlier::Decoded => {
                b.feed(&audio);
                b.feed_silence(samples_of_ms(P));
            }
            Earlier::Restarted => {
                b.pace.hold(hold(Final, BeforeEnd));
                b.feed(&audio);
                b.assert_held();
                b.wait(FT8_STALL_MS);
                assert!(!b.receive.decoder_run_in_work());
                b.pace.release();
                b.start_audio_at(T0 + 2 * P);
            }
            Earlier::Ft4Between => {
                b.feed(&audio);
                b.mode(Ft4);
                b.feed(&period(Ft4, &cqs(2), 902));
                b.mode(r.mode);
                b.feed_silence(samples_of_ms(P / 2));
                assert!(b.pace.runs().iter().any(|(_, run)| run.is_none()));
            }
            Earlier::Withdrawn => {
                b.pace.hold(hold(First, MessageGiven).after(2));
                b.feed(&audio[..samples_of_ms(12_000)]);
                b.assert_held();
                assert_eq!(b.messages().len(), 3);
                b.lose_audio();
                b.release();
                b.start_audio_at(T0 + 2 * P);
            }
        }
        b.take();
    }
    b.feed(&r.audio());
    b.messages()
}

/// The decoder gives what the reference program gave.
#[track_caller]
fn assert_as(name: &str) {
    let r = reference(name);
    r.assert_decoded(&decode(&r, Earlier::Decoded, |_| ()));
}

// Proves: TC-004-006-P
#[test]
fn cq_calls_to_the_shack_and_stations_heard_before_are_expected() {
    assert_as("ft8");
}

// Factor: stationOperatingMode=ft4
// Proves: TC-004-006-P
#[test]
fn ft4_expects_cq_and_calls_to_the_shack() {
    assert_as("ft4");
}

// Factor: contextStep=step1or2, callsigns=bothWithGrid, signalAt=atRxOffset
// Factor: contextStep=step3or4, callsigns=bothWithGrid, signalAt=atRxOffset
// Factor: contextStep=step5, callsigns=bothWithGrid, signalAt=atRxOffset
// Factor: the other step of step1or2 and of step3or4; from the requirement
// Proves: TC-004-006-P
#[test]
fn each_step_of_the_qso_expects_its_messages() {
    for (name, step) in [
        ("ft8-step2", 1),
        ("ft8-step2", 2),
        ("ft8-step3", 3),
        ("ft8-step3", 4),
        ("ft8-step3-rrr", 3),
        ("ft8-step5", 5),
    ] {
        let r = Reference {
            step,
            ..reference(name)
        };
        r.assert_decoded(&decode(&r, Earlier::Decoded, |_| ()));
    }
}

// Factor: callsigns=bothWithGrid, contextStep=step3or4
// Proves: TC-004-006-N
#[test]
fn other_stations_messages_are_not_expected_away_from_both_offsets() {
    assert_as("ft8-step3-away");
}

// Factor: callsigns=bothWithoutGrid, signalAt=atRxOffset
// Proves: TC-004-006-N
#[test]
fn no_a8_is_tried_without_the_grid_locator() {
    assert_as("ft8-no-grid");
}

// Factor: callsigns=ownCompoundCallsign
// Proves: TC-004-006-P
#[test]
fn calls_to_a_compound_shack_callsign_are_expected_by_its_hash() {
    assert_as("ft8-compound");
}

// Factor: callsigns=noCallsigns
// Proves: TC-004-006-N
#[test]
fn without_callsigns_only_cq_and_stations_heard_before_are_expected() {
    assert_as("ft8-no-callsigns");
}

// Factor: typesTried=onlyCQ
// Factor: typesTried=onlyCQ, contextStep=step3or4, callsigns=bothWithGrid, signalAt=atRxOffset
// Proves: TC-004-006-N
#[test]
fn station_that_has_not_transmitted_expects_only_cq() {
    for name in ["ft8-cq-only", "ft8-step3-cq-only"] {
        assert_as(name);
    }
}

// Factor: typesTried=onlyCQ, stationOperatingMode=ft4, contextStep=step1or2,
// callsigns=bothWithGrid, signalAt=atRxOffset
// Proves: TC-004-006-N
#[test]
fn station_that_has_not_transmitted_expects_only_cq_in_ft4_too() {
    assert_as("ft4-step2-cq-only");
}

// Factor: apSetting=apOff
// Proves: TC-004-006-N
#[test]
fn nothing_is_expected_in_ft8_with_enable_ap_off() {
    assert_as("ft8-ap-off");
}

// Factor: apSetting=apOff, stationOperatingMode=ft4
// Factor: apSetting=apOff, activity=hound, contextStep=step3or4, callsigns=bothWithGrid,
// signalAt=atRxOffset
// Proves: TC-004-006-P
#[test]
fn ft4_and_the_hound_expect_messages_with_enable_ap_off_too() {
    for name in ["ft4", "ft8-hound"] {
        let r = reference(name);
        let messages = decode(&r, Earlier::Decoded, |w| w.enable_ap = false);
        r.assert_decoded(&messages);
    }
}

// Factor: activity=naVHFOrDigi
// Factor: activity=euVHF
// Factor: activity=fieldDay
// Factor: activity=rtty
// Proves: TC-004-006-P
#[test]
fn each_activity_expects_its_own_cq() {
    for (name, activity) in [
        ("ft8-na-vhf", Activity::NaVhf),
        ("ft8-na-vhf", Activity::WwDigi),
        ("ft8-na-vhf", Activity::ArrlDigi),
        ("ft8-eu-vhf", Activity::EuVhf),
        ("ft8-field-day", Activity::FieldDay),
        ("ft8-rtty", Activity::Rtty),
    ] {
        let r = Reference {
            activity,
            ..reference(name)
        };
        r.assert_decoded(&decode(&r, Earlier::Decoded, |_| ()));
    }
}

// Factor: activity=hound, contextStep=step3or4, callsigns=bothWithGrid, signalAt=atRxOffset
// Proves: TC-004-006-P
#[test]
fn hound_expects_the_messages_of_the_fox() {
    assert_as("ft8-hound");
}

// Factor: signalAt=atRxOffset, callsigns=bothWithGrid
// Proves: TC-004-006-P
#[test]
fn message_of_the_other_station_at_the_rx_offset_is_found_by_a8() {
    assert_as("ft8-a8");
}

// Factor: signalAt=atTxOffset, contextStep=step3or4, callsigns=bothWithGrid
// Factor: signalAt=atTxOffset, stationOperatingMode=ft4, contextStep=step3or4,
// callsigns=bothWithGrid
// Proves: TC-004-006-P
#[test]
fn other_stations_messages_are_expected_at_the_tx_offset_in_ft8_alone() {
    for name in ["ft8-tx", "ft4-tx"] {
        assert_as(name);
    }
}

// Factor: signalAt=atTxOffset, contextStep=step3or4, callsigns=bothWithGrid, his CQ; from the
// requirement
// Proves: TC-004-006-N
#[test]
fn no_a8_is_tried_at_the_tx_offset() {
    assert_as("ft8-a8-at-tx");
}

// Factor: earlier=noEarlier
// Factor: earlier=restartedAfter
// Proves: TC-004-006-N
#[test]
fn without_an_earlier_period_held_no_a7_is_tried() {
    let r = reference("ft8-no-earlier");
    r.assert_decoded(&decode(&r, Earlier::Decoded, |_| ()));
    r.assert_decoded(&decode(&r, Earlier::Restarted, |_| ()));
}

// Factor: earlier=ft4Between
// Factor: earlier=earlierWithdrawn
// Proves: TC-004-006-P
#[test]
fn stations_heard_before_are_held_over_an_ft4_run_and_a_withdrawal() {
    let r = reference("ft8");
    for earlier in [Earlier::Ft4Between, Earlier::Withdrawn] {
        r.assert_decoded(&decode(&r, earlier, |_| ()));
    }
}

//! TC-010-012: the a-priori knowledge each decoder run is given (CL-010-26).
//!
//! No value of receive shows the knowledge itself. The tests see it by its effects: the callsigns
//! of the knowledge stand in the table of hashed callsigns after a decoder run (CL-024-01), and
//! the a-priori types the decoder tries follow the step and cqOnly (CL-007-10). The signals are
//! those of common/apriori.rs, a few dB around the level at which a decoder without the knowledge
//! loses them.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::apriori::{reference, GRID, OTHER, TX_HZ};
use common::signal::*;
use common::*;
use wsjt_rust_receive::cq_only_rule::AFTER_S;
use wsjt_rust_receive::DecoderPoint::Begun;
use wsjt_rust_receive::FT8DecoderRun::{Final, First};
use wsjt_rust_receive::{APrioriContext, SetRxOffset};

const P: i64 = 15_000;

/// The a-priori types of one FT8 period with weak messages of every kind, the other station's at
/// the Rx offset.
fn types_tried(b: &mut Bench) -> Vec<u8> {
    let audio = reference("ft8-step3");
    b.set(|w| w.tx_offset_hz = TX_HZ);
    b.receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: audio.rx_hz(),
    });
    b.take();
    b.feed(&audio.audio());
    let mut types: Vec<u8> = b.messages().iter().filter_map(|m| m.a_priori).collect();
    types.sort_unstable();
    types.dedup();
    types
}

/// A type that names the shack's callsign and is tried for single signals.
fn excluded_by_cq_only(types: &[u8]) -> bool {
    types.iter().any(|t| (2..=6).contains(t))
}

fn in_step(step: u8) -> APrioriContext {
    qso_with(OTHER, Some(GRID), step)
}

// Proves: TC-010-012-P
#[test]
fn without_a_qso_the_step_is_0_and_there_is_no_other_callsign() {
    let mut b = Bench::at_t0(|_| ());
    let types = types_tried(&mut b);
    assert!(types.contains(&1) && types.contains(&2), "{types:?}");
    assert!(types.iter().all(|t| *t <= 2), "{types:?}");
}

// Factor: qsoContext=activeQSO
// Factor: qsoContext=activeQSO, each other step; from the requirement
// Proves: TC-010-012-P
#[test]
fn active_qso_gives_its_other_callsign_grid_locator_and_step() {
    for (step, tried) in [
        (0, &[1, 2, 8][..]),
        (1, &[2, 3, 8]),
        (2, &[2, 3, 8]),
        (3, &[3, 4, 5, 6, 8]),
        (4, &[3, 4, 5, 6, 8]),
    ] {
        let mut b = Bench::at_t0(|w| w.context = in_step(step));
        let types = types_tried(&mut b);
        assert!(
            types.iter().all(|t| tried.contains(t)),
            "step {step}: {types:?}"
        );
        let needs_the_callsign = types.iter().any(|t| *t >= 3);
        assert!(needs_the_callsign, "step {step}: {types:?}");
    }
}

// Factor: qsoContext=loggedQSO
// Proves: TC-010-012-P
#[test]
fn logged_qso_has_the_step_5() {
    let mut b = Bench::at_t0(|w| {
        w.context = APrioriContext {
            qso_active: false,
            ..in_step(5)
        }
    });
    let types = types_tried(&mut b);
    assert!(
        types.contains(&1) && types.contains(&3),
        "CQ and his messages: {types:?}"
    );
    assert!(types.iter().all(|t| [1, 2, 3, 8].contains(t)), "{types:?}");
}

// Factor: knowledgeTaken=qsoStartsInRun
// Proves: TC-010-012-P
#[test]
fn qso_that_starts_during_a_run_is_known_to_the_next_one() {
    let mut b = Bench::at_t0(|_| ());
    let noise = noise(samples_of_ms(P), 70);
    b.pace.hold(hold(First, Begun));
    b.feed(&noise[..samples_of_ms(12_000)]);
    b.assert_held();
    b.context(in_step(1));
    b.release();
    assert_eq!(b.pace.runs(), [(T0, Some(First))]);
    assert_eq!(b.learned(OTHER), Vec::<u32>::new());
    b.feed(&noise[samples_of_ms(12_000)..samples_of_ms(13_600)]);
    assert_eq!(b.pace.runs().len(), 2);
    assert!(!b.learned(OTHER).is_empty());
}

/// The decoder run whose a-priori types show cqOnly, the final one of the period at T0, is made
/// this long after the station was last allowed to transmit.
fn types_after(
    since_ms: i64,
    set: impl FnOnce(&mut World),
    end: impl FnOnce(&mut Bench),
) -> Vec<u8> {
    let last_block = place(Final).div_ceil(BLOCK) * BLOCK;
    let made = T0 + ms_of_samples(last_block as i64) + LATENCY_MS as i64;
    let ended = made - since_ms;
    let mut b = Bench::with(|w| {
        w.pc_ms = (ended - 5000) as f64;
        set(w);
    });
    b.wait_until(ended);
    end(&mut b);
    b.start_audio_at(T0);
    types_tried(&mut b)
}

// Factor: sinceTransmission=beyondAfterS
// Factor: sinceTransmission=beyondAfterS, around the time, with transmitAllowed and with onAir
// Factor: qsoContext=activeQSO, sinceTransmission=beyondAfterS; from the requirement
// Proves: TC-010-012-E
#[test]
fn only_cq_is_expected_once_the_station_has_not_transmitted_for_the_time() {
    const AFTER_MS: i64 = AFTER_S * 1000;
    for (since_ms, cq_only) in [(AFTER_MS, false), (AFTER_MS + 1, true)] {
        let allowed = types_after(since_ms, |_| (), |b| b.transmit_allowed(false));
        assert_eq!(!excluded_by_cq_only(&allowed), cq_only, "{allowed:?}");

        let on_air = types_after(
            since_ms,
            |w| {
                w.transmit_allowed = false;
                w.on_air = true;
                w.context = in_step(3);
            },
            |b| b.on_air(false),
        );
        assert_eq!(!excluded_by_cq_only(&on_air), cq_only, "{on_air:?}");
    }
}

// Factor: sinceTransmission=beyondAfterS, neither has happened since the shack's start; from the
// requirement
// Proves: TC-010-012-E
#[test]
fn only_cq_is_expected_while_the_station_never_was_allowed_to_transmit() {
    let mut b = Bench::at_t0(|w| w.transmit_allowed = false);
    let types = types_tried(&mut b);
    assert!(types.contains(&1), "{types:?}");
    assert!(!excluded_by_cq_only(&types), "{types:?}");
}

// Factor: sinceTransmission=beyondAfterS, the PC sleeps, or its clock is moved; from the
// requirement
// Proves: TC-010-012-E
#[test]
fn time_since_the_last_transmission_counts_a_sleep_and_no_move_of_the_pc_clock() {
    const JUMP_MS: i64 = 600_000;
    let mut slept = Bench::new();
    slept.transmit_allowed(false);
    slept.sleep(JUMP_MS);
    slept.start_audio_at(T0 + JUMP_MS);
    assert!(!excluded_by_cq_only(&types_tried(&mut slept)));

    let mut moved = Bench::new();
    moved.transmit_allowed(false);
    moved.move_pc_clock(JUMP_MS);
    moved.start_audio_at(T0 + JUMP_MS);
    let types = types_tried(&mut moved);
    assert!(excluded_by_cq_only(&types), "{types:?}");
}

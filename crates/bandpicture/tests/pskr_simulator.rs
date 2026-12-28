//! TC-039-052 'The session with a broker' (CL-039-27) with the PSK Reporter simulator, the PSK
//! Reporter mock of the FT-8 Band Simulator.
//!
//! The simulator speaks MQTT without TLS, so a TLS front of the tests stands before it and
//! carries the bytes unchanged. These tests run only in the suite bandpicture-simulator, inside
//! `project-settings/tools/pskr_simulator.py`, which starts the simulator, does the steps the
//! tests ask for in their lines `TESTER:` and ends it:
//! 1. `pskr_start`: the simulator runs, also after a test that stopped it;
//! 2. `pskr_spot`: it publishes the spot HB9BLA JN37VL heard by K1ABC FN42, 14075500 Hz, -12 dB,
//!    FT8, 20m, again and again until `spot seen`;
//! 3. `pskr_stop`: it stops.
//!
//! The address of the simulator is given in `WSJT_RUST_TEST_PSKREPORTER_ADDRESS`, and is
//! 127.0.0.1:1883 where it is not set.
//!
//! A witness, a plain MQTT subscriber of the tests at the simulator itself, tells whether the
//! simulator did a step: a spot it published, or its stop, which ends the witness's session.
//! A session the witness does not get, or a step the simulator did not do, within TESTER_HANGS
//! makes the run INCONCLUSIVE (exit 77); a step it did that the product does not follow fails.
//! Without the simulator the suite does not start its tests: the VerificationCase is
//! inconclusive then.

mod common;

use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{thread, time::Duration};

use common::broker::{
    ask_simulator, inconclusive, simulator_address_given, tls_front_of, topic_and_payload,
    wait_for_simulators_stop, TestRoots, Witness, TESTER_HANGS,
};
use common::*;
use wsjt_rust_bandpicture::feed_session::BROKER_HOST;
use wsjt_rust_bandpicture::*;

/// The topics of the spot the simulator is asked to publish.
const ASKED_SPOT: &str = "pskr/filter/v2/20m/FT8/HB9BLA/K1ABC/#";

/// Runs, both clocks going with the PC's, until `done`. `did` tells whether the simulator did
/// the step `done` follows: not within TESTER_HANGS, the run is inconclusive; done, the product
/// has TESTER_HANGS more, a protection against hanging, and fails after it.
fn until_live(b: &mut Bench, what: &str, did: impl Fn() -> bool, done: impl Fn(&Bench) -> bool) {
    let begun = Instant::now();
    let mut since: Option<Instant> = None;
    let mut gone_ms = 0;
    while !done(b) {
        if since.is_none() && did() {
            since = Some(Instant::now());
        }
        match since {
            Some(at) => assert!(
                at.elapsed() < TESTER_HANGS,
                "never came: {what}, though the simulator did its step"
            ),
            None if begun.elapsed() >= TESTER_HANGS => inconclusive(&format!(
                "the simulator did not do its step for {what} within {TESTER_HANGS:?}"
            )),
            None => {}
        }
        thread::sleep(Duration::from_millis(10));
        let now_ms = begun.elapsed().as_millis() as i64;
        b.advance(now_ms - gone_ms);
        gone_ms = now_ms;
    }
    println!("{what}: after {:?}", begun.elapsed());
}

/// The SNRs of the spots the witness holds.
fn reports(witness: &Witness) -> Vec<Option<i32>> {
    witness
        .published()
        .iter()
        .map(|(_, body)| {
            let (_, payload) = topic_and_payload(body);
            let spot: serde_json::Value = serde_json::from_slice(&payload).expect("a JSON spot");
            spot["rp"].as_i64().map(|rp| rp as i32)
        })
        .collect()
}

/// The operator sees who heard him, and where that receiver is, only if the product reads the feed as
/// PSK Reporter sends it.
// Proves: TC-039-052
#[test]
#[ignore = "works with the PSK Reporter simulator; runs in the suite bandpicture-simulator"]
fn spot_of_the_simulator_says_heard_and_its_end_ends_the_session() {
    let simulator = simulator_address_given();
    ask_simulator("pskr_start");
    let witness = Witness::subscribe(simulator, "wsjt-rust-session-witness", ASKED_SPOT);
    let front = tls_front_of(simulator);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("now");
    let setup = Setup {
        start_ms: now.as_millis() as i64,
        ..Setup::default()
    };
    let mut b = Bench::filled(setup, |seams, names| {
        names.set(BROKER_HOST, Resolved::To(vec![front.address]));
        seams.psk_spots = Box::new(PSKSpotLink::new(names.clone(), Box::new(TestRoots)));
    });
    // The simulator granted the witness its session: this one is the product's alone.
    until_live(
        &mut b,
        "the session",
        || true,
        |b| b.bp.feed_condition() == FeedCondition::Connected,
    );
    ask_simulator("pskr_spot");
    let published = || !witness.published().is_empty();
    until_live(&mut b, "the spot", published, |b| {
        b.heard_by() == names(&[OTHER])
    });
    ask_simulator("spot seen");
    let hearing = b.bp.other_station_hearing().expect("an other station");
    assert_eq!(hearing.condition, HearingCondition::Heard);
    // The witness is a subscriber of its own: the spot may reach it after the product.
    let heard = Instant::now();
    while !reports(&witness).contains(&hearing.snr_db) && heard.elapsed() < HANGS {
        thread::sleep(Duration::from_millis(10));
    }
    let reports = reports(&witness);
    assert!(
        reports.contains(&hearing.snr_db),
        "{:?} of the spots {reports:?}",
        hearing.snr_db
    );
    let squares: Vec<_> =
        b.bp.heard_by_receivers()
            .into_iter()
            .map(|receiver| (receiver.callsign, receiver.grid_square))
            .collect();
    assert_eq!(
        squares,
        [(OTHER.to_owned(), Some("FN42".to_owned()))],
        "the receiver comes with the square the feed names, or no region is ever marked"
    );
    ask_simulator("pskr_stop");
    until_live(
        &mut b,
        "the end of the session",
        || witness.ended(),
        |b| b.bp.feed_condition() != FeedCondition::Connected,
    );
    assert_eq!(b.heard_by(), names(&[OTHER]), "the spots stay");
    wait_for_simulators_stop(simulator);
}

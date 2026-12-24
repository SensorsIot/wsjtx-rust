//! TC-039-052 'The session with a broker' (CL-039-27) with the PSK Reporter simulator, the PSK
//! Reporter mock of the FT-8 Band Simulator.
//!
//! The simulator speaks MQTT without TLS, so a TLS front of the tests stands before it and
//! carries the bytes unchanged. These tests run only in the suite bandpicture-simulator, inside
//! `project-settings/tools/band_simulator.py pskr`, which starts the simulator on port 1883 and
//! does over its MCP what a test asks for in a line `TESTER:` on the error stream:
//! 1. `pskr_start`: the simulator runs, and no spot is published;
//! 2. `pskr_spot`: the spot of sender HB9BLA JN37VL, receiver K1ABC FN42, 14075500 Hz, -12 dB,
//!    mode FT8, band 20m, again and again until the next line;
//! 3. `pskr_stop`: the simulator stops.
//!
//! A witness, a plain MQTT subscriber of the tests at the simulator itself, tells whether the
//! simulator did a step: a spot it published, or its stop, which ends the witness's session.
//! A session the witness does not get, or a step the simulator did not do, within TESTER_HANGS
//! makes the run INCONCLUSIVE (exit 77); a step it did that the product does not follow fails.
//! Without the simulator the suite does not start its tests, and the run is INCONCLUSIVE too.

mod common;

use std::net::SocketAddr;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{thread, time::Duration};

use common::broker::{
    inconclusive, tester, tls_front_of, topic_and_payload, TestRoots, Witness, TESTER_HANGS,
};
use common::*;
use wsjt_rust_bandpicture::feed_session::BROKER_HOST;
use wsjt_rust_bandpicture::*;

const SIMULATOR: &str = "127.0.0.1:1883";
/// The topics of the spot the tester is asked to publish.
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

// Proves: TC-039-052-P
#[test]
#[ignore = "works with the PSK Reporter simulator; runs in the suite bandpicture-simulator"]
fn spot_of_the_simulator_says_heard_and_its_end_ends_the_session() {
    let simulator: SocketAddr = SIMULATOR.parse().expect("an address");
    // The test before may have stopped it.
    tester("pskr_start");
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
    tester("pskr_spot");
    let published = || !witness.published().is_empty();
    until_live(&mut b, "the spot", published, |b| {
        b.heard_by() == names(&[OTHER])
    });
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
    tester("pskr_stop");
    until_live(
        &mut b,
        "the end of the session",
        || witness.ended(),
        |b| b.bp.feed_condition() != FeedCondition::Connected,
    );
    assert_eq!(b.heard_by(), names(&[OTHER]), "the spots stay");
}

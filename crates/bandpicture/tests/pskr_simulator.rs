//! TC-039-052 'The session with a broker' (CL-039-27) with the PSK Reporter simulator, the PSK
//! Reporter mock of the FT-8 Band Simulator.
//!
//! The simulator speaks MQTT without TLS, so a TLS front of the tests stands before it and
//! carries the bytes unchanged. These tests run only in the suite bandpicture-simulator, while
//! the simulator is started and the tester works it over its MCP:
//! 1. `pskr_start` (port 1883) before the run;
//! 2. once the test says so, `pskr_spot` with sender HB9BLA JN37VL, receiver K1ABC FN42,
//!    14075500 Hz, -12 dB, mode FT8, band 20m, again and again until the test goes on;
//! 3. `pskr_stop`.
//!
//! Without the simulator they fail: the VerificationCase is inconclusive then.

mod common;

use std::net::SocketAddr;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use std::{thread, time::Duration};

use common::broker::{tls_front_of, TestRoots};
use common::*;
use wstx_bandpicture::feed_session::BROKER_HOST;
use wstx_bandpicture::*;

const SIMULATOR: &str = "127.0.0.1:1883";
/// The longest the tester takes for one step: a protection against hanging.
const TESTER_HANGS: Duration = Duration::from_secs(180);

/// Runs, both clocks going with the PC's, until `done`.
fn until_live(b: &mut Bench, what: &str, done: impl Fn(&Bench) -> bool) {
    let begun = Instant::now();
    let mut gone_ms = 0;
    while !done(b) {
        assert!(begun.elapsed() < TESTER_HANGS, "never came: {what}");
        thread::sleep(Duration::from_millis(10));
        let now_ms = begun.elapsed().as_millis() as i64;
        b.advance(now_ms - gone_ms);
        gone_ms = now_ms;
    }
    println!("{what}: after {:?}", begun.elapsed());
}

// Proves: TC-039-052-P
#[test]
#[ignore = "works with the PSK Reporter simulator; runs in the suite bandpicture-simulator"]
fn spot_of_the_simulator_says_heard_and_its_end_ends_the_session() {
    let simulator: SocketAddr = SIMULATOR.parse().expect("an address");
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
    until_live(&mut b, "the session", |b| {
        b.bp.feed_condition() == FeedCondition::Connected
    });
    println!("now pskr_spot, until the spot comes");
    until_live(&mut b, "the spot", |b| b.heard_by() == names(&[OTHER]));
    let hearing = b.bp.other_station_hearing().expect("an other station");
    assert_eq!(hearing.condition, HearingCondition::Heard);
    assert_eq!(hearing.snr_db, Some(-12));
    println!("now pskr_stop");
    until_live(&mut b, "the end of the session", |b| {
        b.bp.feed_condition() != FeedCondition::Connected
    });
    assert_eq!(b.heard_by(), names(&[OTHER]), "the spots stay");
}

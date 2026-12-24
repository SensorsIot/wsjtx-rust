//! Which radio a TestRun of the tests with a radio reaches: the IC-7300 simulator behind COM4, or
//! the principal's real IC-7300. Each test opens the one serial port given here and no other.
//!
//! **On the simulator** nothing is set in the environment; the port is COM4, and the suite
//! hamlib-simulator runs as its `run:` says.
//!
//! **On the real IC-7300**, only while the principal is present and nobody else operates the radio
//! (the official WSJT-X beside it with Rig=None does not count), and with the reservation
//! IC-7300 held by the run:
//! - the radio on, at its USB port COM3 with the USB Audio CODEC; CI-V address 94, at the rate
//!   `WSJT_RUST_TEST_RADIO_BAUD` gives (115200 when unset; the principal's IC-7300 answers at
//!   9600); USB SEND and USB Keying (CW and RTTY) OFF, so that a port opened does not key it; a
//!   dummy load or an antenna with an SWR near 1 on it;
//! - its USB MOD input taken from USB in the data mode, for the level finding;
//! - no simulator and no virtual cable: the tests that need them skip with a line `SKIPPED`.
//!
//! The command, from the worktree, in PowerShell (`WSJT_RUST_TEST_IC7300_PLAY` is the id of the
//! CODEC's render AudioEndpoint, "Speakers", as for TC-005-008 of crates/shack):
//!
//! ```text
//! $env:WSJT_RUST_TEST_RADIO_PORT = 'COM3'
//! $env:WSJT_RUST_TEST_RADIO_BAUD = '9600'
//! $env:WSJT_RUST_TEST_IC7300_PLAY = '{0.0.0.00000000}.{6af6d44e-2898-4a56-b799-1f1ecdcc6631}'
//! python $HARNESS_PATH/core/tools/reserve.py run IC-7300 --by tester -- cargo test --locked -p wsjt-rust-hamlib -- --ignored --show-output --test-threads=1
//! ```
//!
//! On the real radio a test that keys does so only after RF POWER (CI-V `14 0A`) is `0003` by
//! read-back, and only on 10, 15, 20 or 40 m; every test that opens it sets back the dial, the
//! mode, the data mode, split, VOX and RF POWER it found, also when it fails (`civ::kept` and
//! `civ::keying`). A setting that could not be set back is named in a line `SAFETY:`.

// The tests of Transmit on a radio use a part of it.
#![allow(dead_code)]

use std::io::{stderr, Write};
use std::sync::OnceLock;

/// The port of the IC-7300 simulator, through the com0com pair COM4/COM5.
pub const SIMULATOR_PORT: &str = "COM4";
/// The name of the environment variable that gives the real radio's port.
pub const PORT_VARIABLE: &str = "WSJT_RUST_TEST_RADIO_PORT";
/// The name of the one that gives the real radio's CI-V rate in baud.
pub const BAUD_VARIABLE: &str = "WSJT_RUST_TEST_RADIO_BAUD";
/// The CI-V rate where `BAUD_VARIABLE` is unset: the simulator's.
pub const DEFAULT_BAUD: i64 = 115_200;
/// The name of the one that gives the id of the real radio's render AudioEndpoint.
pub const PLAY_VARIABLE: &str = "WSJT_RUST_TEST_IC7300_PLAY";

/// The lowest and the highest dial in Hz of 40, 20, 15 and 10 m, the bands a test may key on.
pub const BANDS_HZ: [(f64, f64); 4] = [
    (7_000_000.0, 7_200_000.0),
    (14_000_000.0, 14_350_000.0),
    (21_000_000.0, 21_450_000.0),
    (28_000_000.0, 29_700_000.0),
];

/// The one serial port the tests open.
pub fn port() -> &'static str {
    static PORT: OnceLock<String> = OnceLock::new();
    PORT.get_or_init(|| std::env::var(PORT_VARIABLE).unwrap_or_else(|_| SIMULATOR_PORT.into()))
}

/// The CI-V rate in baud the radio answers at.
pub fn baud() -> i64 {
    static BAUD: OnceLock<i64> = OnceLock::new();
    *BAUD.get_or_init(|| match std::env::var(BAUD_VARIABLE) {
        Ok(rate) => rate
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("inconclusive: {BAUD_VARIABLE} = {rate:?}, no rate")),
        Err(_) => DEFAULT_BAUD,
    })
}

/// Whether the radio is the real IC-7300: any port but the simulator's.
pub fn on_the_real_radio() -> bool {
    port() != SIMULATOR_PORT
}

/// The longest the tester takes for one step: a protection against hanging.
pub const TESTER_MS: i64 = 180_000;

/// What the tester does now. The text goes past the capture of the test's output.
pub fn tester(does: &str) {
    let _ = writeln!(stderr(), "TESTER: {does}");
}

/// What the tester does, or the principal at the real radio, when the radio does not answer.
pub fn wake_the_radio() {
    if on_the_real_radio() {
        let (port, baud) = (port(), baud());
        tester(&format!(
            "the real IC-7300 on {port}: on, CI-V {baud} baud, address 94"
        ));
    } else {
        tester("transport_start of the IC-7300 simulator on COM5, if it does not run");
    }
}

/// Whether a dial is inside a band a test may key on.
pub fn keying_allowed_at(hz: f64) -> bool {
    BANDS_HZ
        .iter()
        .any(|(low, high)| (*low..=*high).contains(&hz))
}

/// The id of the real radio's render AudioEndpoint.
#[track_caller]
pub fn play_endpoint() -> String {
    std::env::var(PLAY_VARIABLE).unwrap_or_else(|_| panic!("inconclusive: {PLAY_VARIABLE} unset"))
}

/// True where the test cannot run on the real radio, for the reason given, with a line on the
/// error stream past its capture; the test returns at once then.
pub fn skips_on_the_real_radio(why: &str) -> bool {
    let skips = on_the_real_radio();
    if skips {
        let _ = writeln!(stderr(), "SKIPPED on the real IC-7300 at {}: {why}", port());
    }
    skips
}

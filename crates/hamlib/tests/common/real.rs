//! Which radio a TestRun of the tests with a radio reaches: the IC-7300 simulator, or the
//! principal's real IC-7300. Each test opens the one serial port given here and no other. One of
//! two variables names it, and with it the radio; with both or neither a test with a radio stops.
//!
//! **On the simulator** the port is in `WSJT_RUST_TEST_SIMULATOR_PORT`, and the suite
//! hamlib-simulator runs as its `run:` says. Only `project-settings/tools/ic7300_simulator.py` sets
//! this variable, never a person: it turns every safety check below off, and with the real radio's
//! port in it a test started without that tool cannot notice so.
//!
//! **On the real IC-7300**, with the reservation IC-7300 held by the run and inside ic7300_radio.py,
//! which ends the installed program for it and starts it again. No test makes a QSO or calls CQ:
//! - the radio on, at its USB port COM3 with the USB Audio CODEC; CI-V address 94, at the rate
//!   `WSJT_RUST_TEST_RADIO_BAUD` gives (115200 when unset; the principal's IC-7300 answers at
//!   9600); USB SEND and USB Keying (CW and RTTY) OFF, so that a port opened does not key it; a
//!   dummy load or an antenna with an SWR near 1 on it;
//! - its USB MOD input taken from USB in the data mode, for the level finding;
//! - no simulator: the tests that need one skip with a line `SKIPPED`.
//!
//! The tests of the product's Windows sound run there alone, in the suite hamlib-ic7300. The
//! command for the others, from the worktree, in PowerShell:
//!
//! ```text
//! $env:HARNESS_DEVICE = 'IC-7300'
//! python $env:HARNESS_PATH/core/tools/reserve.py run IC-7300 --by tester --minutes 30 -- python project-settings/tools/ic7300_radio.py -- cargo test --locked -p wsjt-rust-hamlib --test tc_009_019_exchanges --test tc_044_025_ports_read --test tc_044_028_level_found -- --ignored --show-output --test-threads=1
//! ```
//!
//! On the real radio a test that keys does so only after RF POWER (CI-V `14 0A`) is `0003` by
//! read-back, or `0012` (4.7 %) in windows_output.rs, and only on 10, 15, 20 or 40 m; the settings
//! it gives the product hold the whole percent within that for each band
//! (`civ::permitted_pct`), as the product sets 100 percent where nothing is entered; every test that
//! opens it sets back the dial, the mode, the data mode, split, VOX and RF POWER it found, also
//! when it fails (`civ::kept` and `civ::keying`). A setting that could not be set back is named in
//! a line `SAFETY:`.

#![allow(
    dead_code,
    reason = "the tests of Transmit on a radio use a part of it"
)]

use std::io::{stderr, Write};
use std::sync::OnceLock;

/// The name of the environment variable that gives the port of the IC-7300 simulator.
pub const SIMULATOR_PORT_VARIABLE: &str = "WSJT_RUST_TEST_SIMULATOR_PORT";
/// The name of the environment variable that gives the real radio's port.
pub const PORT_VARIABLE: &str = "WSJT_RUST_TEST_RADIO_PORT";
/// The name of the one that gives the real radio's CI-V rate in baud.
pub const BAUD_VARIABLE: &str = "WSJT_RUST_TEST_RADIO_BAUD";
/// The CI-V rate where `BAUD_VARIABLE` is unset: the simulator's.
pub const DEFAULT_BAUD: i64 = 115_200;

/// The lowest and the highest dial in Hz of 40, 20, 15 and 10 m, the bands a test may key on.
pub const BANDS_HZ: [(f64, f64); 4] = [
    (7_000_000.0, 7_200_000.0),
    (14_000_000.0, 14_350_000.0),
    (21_000_000.0, 21_450_000.0),
    (28_000_000.0, 29_700_000.0),
];

/// The radio of the TestRun, by its serial port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Radio {
    Simulator(String),
    /// The real IC-7300, whatever its port is called: every safety check applies.
    Real(String),
}

/// The radio that the values of SIMULATOR_PORT_VARIABLE and PORT_VARIABLE name, else why a test
/// with a radio stops. An empty value counts as not set.
pub fn chosen(simulator: Option<&str>, radio: Option<&str>) -> Result<Radio, String> {
    let set = |value: &&str| !value.is_empty();
    let how_many = match (simulator.filter(set), radio.filter(set)) {
        (Some(port), None) => return Ok(Radio::Simulator(port.to_owned())),
        (None, Some(port)) => return Ok(Radio::Real(port.to_owned())),
        (Some(_), Some(_)) => "both are set",
        (None, None) => "neither is set",
    };
    Err(format!(
        "inconclusive: {SIMULATOR_PORT_VARIABLE} names the port of the IC-7300 simulator and \
         {PORT_VARIABLE} that of the real IC-7300, and {how_many}"
    ))
}

/// The radio the environment names; the test stops here where it names none or two.
#[track_caller]
fn radio() -> &'static Radio {
    static RADIO: OnceLock<Result<Radio, String>> = OnceLock::new();
    let named = RADIO.get_or_init(|| {
        let read = |name| std::env::var(name).ok();
        let (simulator, radio) = (read(SIMULATOR_PORT_VARIABLE), read(PORT_VARIABLE));
        chosen(simulator.as_deref(), radio.as_deref())
    });
    named.as_ref().unwrap_or_else(|why| panic!("{why}"))
}

/// The one serial port the tests open.
#[track_caller]
pub fn port() -> &'static str {
    match radio() {
        Radio::Simulator(port) | Radio::Real(port) => port,
    }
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

/// Whether the radio is the real IC-7300.
#[track_caller]
pub fn on_the_real_radio() -> bool {
    matches!(radio(), Radio::Real(_))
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
        tester("transport_start of the IC-7300 simulator, if it does not run");
    }
}

/// Whether a dial is inside a band a test may key on.
pub fn keying_allowed_at(hz: f64) -> bool {
    BANDS_HZ
        .iter()
        .any(|(low, high)| (*low..=*high).contains(&hz))
}

/// True where the test cannot run on the real radio, for the reason given, with a line on the
/// error stream past its capture; the test returns at once then.
#[track_caller]
pub fn skips_on_the_real_radio(why: &str) -> bool {
    let skips = on_the_real_radio();
    if skips {
        let _ = writeln!(stderr(), "SKIPPED on the real IC-7300 at {}: {why}", port());
    }
    skips
}

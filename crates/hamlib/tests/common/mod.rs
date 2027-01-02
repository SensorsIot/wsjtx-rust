//! The real RadioController, as crates/radiocontroller/tests/common connects it, with the real
//! Hamlib or the PC's real AudioEndpoints at its CodeSeams, in the PC's own time.
//!
//! Every test that opens a serial port gets a list of serial ports that holds the one port of
//! `real::port` alone, and `Watched` lets no other port through to Hamlib. How a TestRun on the
//! real IC-7300 is started stands in `real`.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod civ;
pub mod heard;
pub mod keying;
pub mod real;
pub mod recorded;
#[path = "../../../radiocontroller/tests/common/mod.rs"]
pub mod shack;
pub mod steps;
pub mod windows_ports;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use real::{wake_the_radio, TESTER_MS};
use shack::radio::{kind, COM4, X};
use shack::{Setup, World};
use wsjt_rust_hamlib::LinkedHamlib;
use wsjt_rust_radiocontroller::{
    link_times, ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam,
    RadioControllerSeams, RegisteredRig,
};
use wsjt_rust_settings::{BandPower, WorkingFrequency};

/// One exchange with the radio through Hamlib.
#[derive(Debug, Clone)]
pub struct Exchanged {
    pub exchange: HamlibExchange,
    pub times: ExchangeTimes,
    pub begun: Instant,
    pub end: Option<(Instant, Result<HamlibAnswer, ExchangeFailure>)>,
    /// When Hamlib's call of the exchange was first seen returned (`ready` true after its end).
    /// A call can return after the exchange has ended with timeout ('CL-008-06').
    pub returned: Option<Instant>,
}

impl Exchanged {
    pub fn answer(&self) -> Option<&HamlibAnswer> {
        self.end.as_ref()?.1.as_ref().ok()
    }

    pub fn took(&self) -> Duration {
        self.end.as_ref().expect("its end").0 - self.begun
    }

    pub fn timed_out(&self) -> bool {
        let timeout = Err(ExchangeFailure::Timeout);
        self.end.as_ref().is_some_and(|(_, end)| *end == timeout)
    }
}

/// Every exchange, in order, and the product's Hamlib, so that the test sees each call return.
#[derive(Clone)]
pub struct Log {
    exchanges: Rc<RefCell<Vec<Exchanged>>>,
    hamlib: Rc<RefCell<LinkedHamlib>>,
}

impl Log {
    pub fn mark(&self) -> usize {
        self.exchanges.borrow().len()
    }

    pub fn since(&self, mark: usize) -> Vec<Exchanged> {
        self.exchanges.borrow()[mark..].to_vec()
    }

    /// Looks whether Hamlib's call of the last exchange has returned, and writes down when it was
    /// first seen so. A test calls it at every step of a wait: the radio controller may look
    /// later than the call returns.
    pub fn look(&self) {
        let ready = self.hamlib.borrow().ready();
        self.seen(ready);
    }

    fn seen(&self, ready: bool) {
        if !ready {
            return;
        }
        let mut exchanges = self.exchanges.borrow_mut();
        if let Some(last) = exchanges.last_mut() {
            if last.end.is_some() && last.returned.is_none() {
                last.returned = Some(Instant::now());
            }
        }
    }

    /// Those of the kind that have ended.
    pub fn of(&self, mark: usize, of: X) -> Vec<Exchanged> {
        let mut all = self.since(mark);
        all.retain(|e| kind(&e.exchange) == of && e.end.is_some());
        all
    }

    /// What each exchange of the kind was answered.
    pub fn answers(&self, mark: usize, of: X) -> Vec<HamlibAnswer> {
        let ended = self.of(mark, of);
        ended.iter().filter_map(|e| e.answer().cloned()).collect()
    }

    /// Those that failed.
    pub fn failed(&self, mark: usize) -> Vec<Exchanged> {
        let mut all = self.since(mark);
        all.retain(|e| e.end.as_ref().is_some_and(|(_, end)| end.is_err()));
        all
    }
}

/// The product's Hamlib, with every exchange written down.
struct Watched {
    log: Log,
    /// The time Hamlib gives every model for one answer, in place of its own.
    model_ms: Option<i64>,
}

impl HamlibSeam for Watched {
    fn rigs(&self) -> Vec<RegisteredRig> {
        let mut rigs = self.log.hamlib.borrow().rigs();
        for rig in &mut rigs {
            rig.timeout_ms = self.model_ms.unwrap_or(rig.timeout_ms);
        }
        rigs
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        if let HamlibExchange::Open { serial_port, .. } = &exchange {
            assert_eq!(serial_port, real::port(), "the one port given alone");
        }
        if real::on_the_real_radio() {
            within_the_safety_limit(&exchange);
        }
        self.log.exchanges.borrow_mut().push(Exchanged {
            exchange: exchange.clone(),
            times,
            begun: Instant::now(),
            end: None,
            returned: None,
        });
        self.log.hamlib.borrow_mut().begin(exchange, times);
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let end = self.log.hamlib.borrow_mut().ended()?;
        {
            let mut log = self.log.exchanges.borrow_mut();
            let last = log.last_mut().expect("an exchange begun");
            assert!(last.end.is_none(), "two ends of {:?}", last.exchange);
            last.end = Some((Instant::now(), end.clone()));
        }
        self.log.look();
        Some(end)
    }

    fn ready(&self) -> bool {
        let ready = self.log.hamlib.borrow().ready();
        self.log.seen(ready);
        ready
    }
}

/// On the real radio no exchange reaches Hamlib that could break its SafetyLimit: a key only
/// under `civ::keying`, a dial only on 10, 15, 20 or 40 m, RF POWER `0003` at the most, `0012`
/// under `civ::keying_for_the_sound`. The test fails at such an exchange; `civ::Kept` then sets
/// the radio back.
#[track_caller]
fn within_the_safety_limit(exchange: &HamlibExchange) {
    match exchange {
        HamlibExchange::Key { .. } => {
            assert!(civ::keying_armed(), "SAFETY: a key without civ::keying");
        }
        HamlibExchange::SetFrequency(hz) | HamlibExchange::SetSecondVfo(hz) => {
            assert!(real::keying_allowed_at(*hz), "SAFETY: a dial of {hz} Hz");
        }
        HamlibExchange::SetOutputPower(part) => {
            let highest = civ::highest_power();
            assert!(*part <= highest + 1e-6, "SAFETY: RF POWER {part}");
        }
        // VOX keys the radio at any audio.
        HamlibExchange::SetVox(on) => assert!(!on, "SAFETY: VOX on"),
        _ => {}
    }
}

/// `civ::permitted_pct` for the bands a test may key on and those of these dials.
fn permitted_powers(dials: &[WorkingFrequency]) -> Vec<BandPower> {
    let mut bands: Vec<String> = ["40m", "20m", "15m", "10m"].map(String::from).to_vec();
    bands.extend(dials.iter().map(|d| d.band.clone()));
    bands.sort();
    bands.dedup();
    let permitted = |band| BandPower {
        band,
        power_pct: civ::permitted_pct(),
    };
    bands.into_iter().map(permitted).collect()
}

/// A shack whose radio is the one behind `real::port`, before it is in service. The time
/// Hamlib gives the model is `model_ms` where given; `fill` puts in the other CodeSeams that are
/// not TestFakes. On the real radio every band has the OutputPower the test may use.
pub fn on_the_radio(
    setup: Setup,
    model_ms: Option<i64>,
    fill: impl FnOnce(&mut RadioControllerSeams),
) -> (World, Log) {
    assert_eq!(setup.serial_ports, [COM4]);
    let mut setup = Setup {
        serial_ports: vec![real::port()],
        ..setup
    };
    if real::on_the_real_radio() {
        setup.settings.kept_tx_powers = permitted_powers(&setup.settings.working_frequencies);
    }
    let log = Log {
        exchanges: Rc::default(),
        hamlib: Rc::new(RefCell::new(LinkedHamlib::new())),
    };
    let watched = Watched {
        log: log.clone(),
        model_ms,
    };
    let setup = Setup {
        real_time: true,
        ..setup
    };
    let world = World::filled(setup, |seams| {
        seams.hamlib = Box::new(watched);
        fill(seams);
    });
    (world, log)
}

/// The shack in service with the radio linked and at rest.
#[track_caller]
pub fn linked(setup: Setup, model_ms: Option<i64>) -> (World, Log) {
    let (mut w, log) = on_the_radio(setup, model_ms, |_| ());
    w.in_service();
    until_linked(&mut w);
    (w, log)
}

/// Until the radio is ready (radioNotReady empty), and a second on. The slice may not be live yet:
/// a test that goes through Transmit waits for that too (`until_slice_live`).
#[track_caller]
pub fn until_linked(w: &mut World) {
    w.run_ms(1000);
    wake_the_radio();
    w.until("the radio link", TESTER_MS, |w| w.not_ready().is_empty());
    w.run_ms(1000);
}

/// Until the OwnStation's transmit has been told its slice is live: what Transmit needs before it
/// takes a SetTune or a FindLevel ('CL-111-06'). A linked radio is not enough; the slice goes live
/// only after the first poll.
#[track_caller]
pub fn until_slice_live(w: &mut World, letter: wsjt_rust_settings::StationLetter) {
    let max_ms = 2 * link_times::CONNECT_MAX_MS;
    w.until("the slice live", max_ms, |w| {
        w.slice_audio(letter).is_some_and(|v| v.slice_live)
    });
}

/// Runs until it is so; false when it was not within `max_ms`. For a wait whose running out the
/// test judges by a look at the simulator (`steps`).
pub fn comes(w: &mut World, max_ms: i64, so: impl Fn(&World) -> bool) -> bool {
    let end = w.clock.passed_ms() + max_ms;
    while !so(w) {
        if w.clock.passed_ms() >= end {
            return false;
        }
        w.step();
    }
    true
}

/// The shack ends and closes the port, so that the test can ask the radio itself.
#[track_caller]
pub fn ends(w: World) {
    ends_within(w, 2 * link_times::CONNECT_MAX_MS);
}

/// As `ends`, where the simulator may be silent: the close waits for Hamlib's running call, which
/// can send several commands, each waiting up to link_times::CONNECT_MAX_MS.
#[track_caller]
pub fn ends_beside_a_silent_radio(w: World) {
    ends_within(w, 8 * link_times::CONNECT_MAX_MS);
}

#[track_caller]
fn ends_within(mut w: World, max_ms: i64) {
    w.shack_ends();
    w.until("the port closed", max_ms, |w| w.rc.link_closed());
}

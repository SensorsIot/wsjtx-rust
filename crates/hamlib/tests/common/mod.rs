//! The real RadioController, as crates/radiocontroller/tests/common connects it, with the real
//! Hamlib or the PC's real AudioEndpoints at its CodeSeams, in the PC's own time.
//!
//! Every test that opens a serial port gets a list of serial ports that holds COM4 alone, and
//! `Watched` lets no other port through to Hamlib.

#![allow(dead_code)]

pub mod cables;
pub mod civ;
#[path = "../../../radiocontroller/tests/common/mod.rs"]
pub mod shack;

use std::cell::RefCell;
use std::io::{stderr, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use shack::radio::{kind, COM4, X};
use shack::{Setup, World};
use wstx_hamlib::LinkedHamlib;
use wstx_radiocontroller::{
    link_times, ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam,
    RadioControllerSeams, RegisteredRig,
};

/// The longest the tester takes for one step: a protection against hanging.
pub const TESTER_MS: i64 = 180_000;

/// What the tester does now. The text goes past the capture of the test's output.
pub fn tester(does: &str) {
    let _ = writeln!(stderr(), "TESTER: {does}");
}

/// One exchange with the radio through Hamlib.
#[derive(Debug, Clone)]
pub struct Exchanged {
    pub exchange: HamlibExchange,
    pub times: ExchangeTimes,
    pub begun: Instant,
    pub end: Option<(Instant, Result<HamlibAnswer, ExchangeFailure>)>,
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

/// Every exchange, in order.
#[derive(Clone, Default)]
pub struct Log(Rc<RefCell<Vec<Exchanged>>>);

impl Log {
    pub fn mark(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn since(&self, mark: usize) -> Vec<Exchanged> {
        self.0.borrow()[mark..].to_vec()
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
    hamlib: LinkedHamlib,
    log: Log,
    /// The time Hamlib gives every model for one answer, in place of its own.
    model_ms: Option<i64>,
}

impl HamlibSeam for Watched {
    fn rigs(&self) -> Vec<RegisteredRig> {
        let mut rigs = self.hamlib.rigs();
        for rig in &mut rigs {
            rig.timeout_ms = self.model_ms.unwrap_or(rig.timeout_ms);
        }
        rigs
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        if let HamlibExchange::Open { serial_port, .. } = &exchange {
            assert_eq!(serial_port, COM4, "the port of the simulator alone");
        }
        self.log.0.borrow_mut().push(Exchanged {
            exchange: exchange.clone(),
            times,
            begun: Instant::now(),
            end: None,
        });
        self.hamlib.begin(exchange, times);
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let end = self.hamlib.ended()?;
        let mut log = self.log.0.borrow_mut();
        let last = log.last_mut().expect("an exchange begun");
        assert!(last.end.is_none(), "two ends of {:?}", last.exchange);
        last.end = Some((Instant::now(), end.clone()));
        Some(end)
    }

    fn ready(&self) -> bool {
        self.hamlib.ready()
    }
}

/// A shack whose radio is the IC-7300 simulator behind COM4, before it is in service. The time
/// Hamlib gives the model is `model_ms` where given; `fill` puts in the other CodeSeams that are
/// not TestFakes.
pub fn on_com4(
    setup: Setup,
    model_ms: Option<i64>,
    fill: impl FnOnce(&mut RadioControllerSeams),
) -> (World, Log) {
    assert_eq!(setup.serial_ports, [COM4]);
    let log = Log::default();
    let watched = Watched {
        hamlib: LinkedHamlib::new(),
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

/// The shack in service with the simulator linked and at rest.
#[track_caller]
pub fn linked(setup: Setup, model_ms: Option<i64>) -> (World, Log) {
    let (mut w, log) = on_com4(setup, model_ms, |_| ());
    w.in_service();
    until_linked(&mut w);
    (w, log)
}

/// Until the radio is ready (radioNotReady empty), and a second on. The slice may not be live yet:
/// a test that goes through Transmit waits for that too (`until_slice_live`).
#[track_caller]
pub fn until_linked(w: &mut World) {
    w.run_ms(1000);
    tester("transport_start of the IC-7300 simulator on COM5, if it does not run");
    w.until("the radio link", TESTER_MS, |w| w.not_ready().is_empty());
    w.run_ms(1000);
}

/// Until the station's transmit has been told its slice is live: what Transmit needs before it
/// takes a SetTune or a FindLevel ('CL-111-06'). A linked radio is not enough; the slice goes live
/// only after the first poll.
#[track_caller]
pub fn until_slice_live(w: &mut World, letter: wstx_settings::StationLetter) {
    let max_ms = 2 * link_times::CONNECT_MAX_MS;
    w.until("the slice live", max_ms, |w| {
        w.slice_audio(letter).is_some_and(|v| v.slice_live)
    });
}

/// The shack ends and closes COM4, so that the test can ask the radio itself.
#[track_caller]
pub fn ends(mut w: World) {
    w.shack_ends();
    let max_ms = 2 * link_times::CONNECT_MAX_MS;
    w.until("the port closed", max_ms, |w| w.rc.link_closed());
}

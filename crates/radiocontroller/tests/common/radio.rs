//! A radio through CAT at HamlibSeam, whose answers a test writes. It panics when the radio
//! controller breaks what HamlibSeam asks of its caller.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use wsjt_rust_radiocontroller::{
    ExchangeFailure, ExchangeTimes, FrequencyRange, HamlibAnswer, HamlibExchange, HamlibRig,
    HamlibSeam, Meter, RadioAbility, RadioMode, RegisteredRig, RigCapabilities, RigModel, Sideband,
};

use super::{Clock, Event, Events};

pub const COM4: &str = "COM4";
pub const USB_DATA: RadioMode = RadioMode {
    sideband: Some(Sideband::Usb),
    data: true,
};
pub const LSB: RadioMode = RadioMode {
    sideband: Some(Sideband::Lsb),
    data: false,
};
/// The passband width the radio has at first, of the test alone: another than the one a twin
/// gives, so that a test sees whether a width came.
pub const OWN_WIDTH_HZ: i64 = 2400;

/// An exchange by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X {
    Open,
    Close,
    ReadFrequency,
    SetFrequency,
    ReadRadioMode,
    /// Every RadioMode set of the slice, with a width or without one.
    SetRadioMode,
    /// In a script only: a RadioMode set of the slice with a width.
    SetRadioModeWithWidth,
    ReadSplit,
    SetSplit,
    ReadSecondVfo,
    SetSecondVfo,
    /// Every RadioMode set of the second VFO, with a width or without one.
    SetSecondVfoRadioMode,
    /// In a script only: a RadioMode set of the second VFO with a width.
    SetSecondVfoRadioModeWithWidth,
    ReadTransmitting,
    Key,
    Release,
    ReadVox,
    SetVox,
    ReadOutputPower,
    SetOutputPower,
    ReadMeter,
}

pub fn kind(exchange: &HamlibExchange) -> X {
    match exchange {
        HamlibExchange::Open { .. } => X::Open,
        HamlibExchange::Close => X::Close,
        HamlibExchange::ReadFrequency => X::ReadFrequency,
        HamlibExchange::SetFrequency(_) => X::SetFrequency,
        HamlibExchange::ReadRadioMode => X::ReadRadioMode,
        HamlibExchange::SetRadioMode { .. } => X::SetRadioMode,
        HamlibExchange::ReadSplit => X::ReadSplit,
        HamlibExchange::SetSplit(_) => X::SetSplit,
        HamlibExchange::ReadSecondVfo => X::ReadSecondVfo,
        HamlibExchange::SetSecondVfo(_) => X::SetSecondVfo,
        HamlibExchange::SetSecondVfoRadioMode { .. } => X::SetSecondVfoRadioMode,
        HamlibExchange::ReadTransmitting => X::ReadTransmitting,
        HamlibExchange::Key { .. } => X::Key,
        HamlibExchange::Release => X::Release,
        HamlibExchange::ReadVox => X::ReadVox,
        HamlibExchange::SetVox(_) => X::SetVox,
        HamlibExchange::ReadOutputPower => X::ReadOutputPower,
        HamlibExchange::SetOutputPower(_) => X::SetOutputPower,
        HamlibExchange::ReadMeter(_) => X::ReadMeter,
    }
}

/// Whether a script on `on` applies to the exchange: a script on a kind applies to each exchange
/// of it, one on a kind with a width only to a RadioMode set with a width.
pub fn applies(on: X, exchange: &HamlibExchange) -> bool {
    match (on, exchange) {
        (X::SetRadioModeWithWidth, HamlibExchange::SetRadioMode { passband_hz, .. }) => {
            passband_hz.is_some()
        }
        (
            X::SetSecondVfoRadioModeWithWidth,
            HamlibExchange::SetSecondVfoRadioMode { passband_hz, .. },
        ) => passband_hz.is_some(),
        _ => on == kind(exchange),
    }
}

/// The width of a RadioMode set, of the slice or of the second VFO: none for an exchange that is no
/// RadioMode set, Some(None) for one without a width.
pub fn width_of(exchange: &HamlibExchange) -> Option<Option<i64>> {
    match exchange {
        HamlibExchange::SetRadioMode { passband_hz, .. }
        | HamlibExchange::SetSecondVfoRadioMode { passband_hz, .. } => Some(*passband_hz),
        _ => None,
    }
}

/// A RadioMode set of the slice.
pub fn set_radio_mode(mode: RadioMode, passband_hz: Option<i64>) -> HamlibExchange {
    HamlibExchange::SetRadioMode { mode, passband_hz }
}

/// A RadioMode set of the second VFO.
pub fn set_second_vfo_radio_mode(mode: RadioMode, passband_hz: Option<i64>) -> HamlibExchange {
    HamlibExchange::SetSecondVfoRadioMode { mode, passband_hz }
}

/// What the radio does with an exchange in place of answering it at once.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    /// The exchange fails so, and has no effect.
    Fails(ExchangeFailure),
    /// It answers after this time, or not at all when the bound of one answer comes first.
    AnswersAfter(i64),
    /// No answer comes: the bound of one answer ends the exchange and Hamlib's call with it.
    NoAnswer,
    /// Hamlib's call does not return: the latest end ends the exchange, and nothing can begin
    /// before the test lets the call return.
    CallHangs,
    /// It takes the command, and nothing changes.
    TakesOnly,
    /// It takes the command, and the change shows after this time.
    ShowsAfter(i64),
    /// It answers this.
    Says(HamlibAnswer),
}

struct Script {
    on: X,
    does: Does,
    /// How often it still applies; none: always.
    times: Option<usize>,
}

struct InWork {
    exchange: HamlibExchange,
    does: Does,
    /// When its end is given, and whether it is the end of a bound.
    ends_at: i64,
    timeout: bool,
    given: bool,
    /// Hamlib's call runs on.
    hangs: bool,
}

pub struct Radio {
    /// The serial ports it can be opened on.
    pub ports_that_open: BTreeSet<String>,
    /// Where it answers: serial port and rate.
    pub answers_at: Option<(String, i64)>,
    pub capabilities: RigCapabilities,
    pub dial_hz: f64,
    pub radio_mode: RadioMode,
    /// The passband width of the slice, which a RadioMode set with a width changes.
    pub width_hz: i64,
    pub split: bool,
    pub second_vfo_hz: f64,
    pub second_radio_mode: Option<RadioMode>,
    /// The passband width of the second VFO; none before one is set.
    pub second_width_hz: Option<i64>,
    pub vox: bool,
    pub output_power: f64,
    pub transmitting: bool,
    /// The meters on Hamlib's scale; none: the radio refuses to give it.
    pub alc: Option<f64>,
    pub po: Option<f64>,
    pub swr: Option<f64>,
    /// The time of an exchange.
    pub exchange_ms: i64,
    open: Option<(String, i64)>,
    rigs: Vec<RegisteredRig>,
    scripts: Vec<Script>,
    in_work: Option<InWork>,
    later: Vec<(i64, HamlibExchange)>,
}

#[derive(Clone)]
pub struct FakeRadio {
    pub state: Rc<RefCell<Radio>>,
    clock: Clock,
    events: Events,
}

/// A rig as the IC-7300 of Hamlib, by its model name.
pub fn rig(number: u32, model_name: &str, timeout_ms: i64) -> RegisteredRig {
    RegisteredRig {
        model: RigModel(number),
        rig: HamlibRig {
            manufacturer: "Icom".into(),
            model_name: model_name.into(),
            on_serial_port: true,
        },
        lowest_serial_rate: 4800,
        highest_serial_rate: 115_200,
        timeout_ms,
    }
}

pub fn every_ability() -> Vec<RadioAbility> {
    vec![
        RadioAbility::KeyOverLink,
        RadioAbility::SetPower,
        RadioAbility::Split,
        RadioAbility::ReadAlc,
        RadioAbility::ReadPower,
        RadioAbility::ReadSwr,
    ]
}

pub fn range(low_hz: i64, high_hz: i64) -> FrequencyRange {
    FrequencyRange { low_hz, high_hz }
}

pub fn capabilities() -> RigCapabilities {
    let rx = vec![range(30_000, 74_800_000)];
    let tx = vec![
        range(3_500_000, 4_000_000),
        range(7_000_000, 7_300_000),
        range(14_000_000, 14_350_000),
    ];
    RigCapabilities {
        abilities: every_ability(),
        data_mode_in_ranges: true,
        data_mode_in_filters: true,
        rx_range_lists: [rx, Vec::new()],
        tx_range_lists: [tx, Vec::new()],
        ptt_mic_and_data: true,
    }
}

impl FakeRadio {
    /// A radio that answers on COM4 at 115200 baud and has every value a station on 20 m keeps.
    pub fn new(clock: Clock, events: Events, rigs: Vec<RegisteredRig>) -> FakeRadio {
        let radio = Radio {
            ports_that_open: BTreeSet::from([COM4.to_owned()]),
            answers_at: Some((COM4.into(), 115_200)),
            capabilities: capabilities(),
            dial_hz: super::DIAL_20M_FT8,
            radio_mode: USB_DATA,
            width_hz: OWN_WIDTH_HZ,
            split: false,
            second_vfo_hz: 7_000_000.0,
            second_radio_mode: None,
            second_width_hz: None,
            vox: false,
            output_power: 1.0,
            transmitting: false,
            // Below the ALC limit and at the power target of a band at 100 %: a transmission
            // moves no level.
            alc: Some(0.01),
            po: Some(0.9),
            swr: Some(1.1),
            exchange_ms: 5,
            open: None,
            rigs,
            scripts: Vec::new(),
            in_work: None,
            later: Vec::new(),
        };
        FakeRadio {
            state: Rc::new(RefCell::new(radio)),
            clock,
            events,
        }
    }

    pub fn set(&self, change: impl FnOnce(&mut Radio)) {
        change(&mut self.state.borrow_mut());
    }

    /// The next exchange of the kind goes so.
    pub fn once(&self, on: X, does: Does) {
        self.times(on, does, 1);
    }

    /// The next `times` exchanges of the kind go so.
    pub fn times(&self, on: X, does: Does, times: usize) {
        let times = Some(times);
        self.set(|r| r.scripts.push(Script { on, does, times }));
    }

    /// Every exchange of the kind goes so until `cure`.
    pub fn always(&self, on: X, does: Does) {
        let times = None;
        self.set(|r| r.scripts.push(Script { on, does, times }));
    }

    /// The radio answers every exchange from now on.
    pub fn cure(&self) {
        self.set(|r| r.scripts.clear());
    }

    /// The call of Hamlib that hangs returns.
    pub fn call_returns(&self) {
        let mut radio = self.state.borrow_mut();
        let in_work = radio.in_work.as_mut().expect("a call that hangs");
        assert!(in_work.hangs, "the call hangs: {:?}", in_work.exchange);
        in_work.hangs = false;
    }

    /// An exchange of the kind is in work.
    pub fn in_work(&self, of: X) -> bool {
        let radio = self.state.borrow();
        let is = |w: &InWork| !w.given && kind(&w.exchange) == of;
        radio.in_work.as_ref().is_some_and(is)
    }

    pub fn transmitting(&self) -> bool {
        self.state.borrow().transmitting
    }

    /// The serial port and the rate at which it is open.
    pub fn open_at(&self) -> Option<(String, i64)> {
        self.state.borrow().open.clone()
    }
}

impl Radio {
    fn settle(&mut self, now: i64) {
        let (due, later) = self.later.drain(..).partition(|(at, _)| *at <= now);
        self.later = later;
        let due: Vec<(i64, HamlibExchange)> = due;
        for (_, exchange) in due {
            self.take(&exchange);
        }
    }

    fn script_of(&mut self, exchange: &HamlibExchange) -> Option<Does> {
        let at = self.scripts.iter().position(|s| applies(s.on, exchange))?;
        let does = self.scripts[at].does.clone();
        if let Some(times) = &mut self.scripts[at].times {
            *times -= 1;
            if *times == 0 {
                self.scripts.remove(at);
            }
        }
        Some(does)
    }

    /// What it does with no script: nothing where it is not asked at its port and rate.
    fn by_itself(&self, exchange: &HamlibExchange) -> Does {
        match exchange {
            HamlibExchange::Open { serial_port, .. } => {
                if self.ports_that_open.contains(serial_port) {
                    Does::AnswersAfter(self.exchange_ms)
                } else {
                    Does::Fails(ExchangeFailure::PortFailed)
                }
            }
            HamlibExchange::Close => Does::AnswersAfter(self.exchange_ms),
            _ if self.open == self.answers_at => Does::AnswersAfter(self.exchange_ms),
            _ => Does::NoAnswer,
        }
    }

    /// The effect of a command.
    fn take(&mut self, exchange: &HamlibExchange) {
        match exchange {
            HamlibExchange::SetFrequency(hz) => self.dial_hz = *hz,
            HamlibExchange::SetRadioMode { mode, passband_hz } => {
                self.radio_mode = *mode;
                if let Some(width) = passband_hz {
                    self.width_hz = *width;
                }
            }
            HamlibExchange::SetSplit(split) => self.split = *split,
            HamlibExchange::SetSecondVfo(hz) => self.second_vfo_hz = *hz,
            HamlibExchange::SetSecondVfoRadioMode { mode, passband_hz } => {
                self.second_radio_mode = Some(*mode);
                if passband_hz.is_some() {
                    self.second_width_hz = *passband_hz;
                }
            }
            HamlibExchange::Key { .. } => self.transmitting = true,
            HamlibExchange::Release => self.transmitting = false,
            HamlibExchange::SetVox(vox) => self.vox = *vox,
            HamlibExchange::SetOutputPower(power) => self.output_power = *power,
            _ => {}
        }
    }

    fn answer(&self, exchange: &HamlibExchange) -> Result<HamlibAnswer, ExchangeFailure> {
        let level = |level: Option<f64>| match level {
            Some(level) => Ok(HamlibAnswer::Level(level)),
            None => Err(ExchangeFailure::Rejected),
        };
        match exchange {
            HamlibExchange::Open { .. } => Ok(HamlibAnswer::Opened(self.capabilities.clone())),
            HamlibExchange::ReadFrequency => Ok(HamlibAnswer::Frequency(self.dial_hz)),
            HamlibExchange::ReadSecondVfo => Ok(HamlibAnswer::Frequency(self.second_vfo_hz)),
            HamlibExchange::ReadRadioMode => Ok(HamlibAnswer::RadioMode(self.radio_mode)),
            HamlibExchange::ReadSplit => Ok(HamlibAnswer::Switch(self.split)),
            HamlibExchange::ReadTransmitting => Ok(HamlibAnswer::Switch(self.transmitting)),
            HamlibExchange::ReadVox => Ok(HamlibAnswer::Switch(self.vox)),
            HamlibExchange::ReadOutputPower => Ok(HamlibAnswer::Level(self.output_power)),
            HamlibExchange::ReadMeter(Meter::Alc) => level(self.alc),
            HamlibExchange::ReadMeter(Meter::Po) => level(self.po),
            HamlibExchange::ReadMeter(Meter::Swr) => level(self.swr),
            _ => Ok(HamlibAnswer::Done),
        }
    }
}

impl HamlibSeam for FakeRadio {
    fn rigs(&self) -> Vec<RegisteredRig> {
        self.state.borrow().rigs.clone()
    }

    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        assert!(self.ready(), "{exchange:?} begun while not ready");
        assert!(
            times.answer_max_ms <= times.exchange_max_ms,
            "{exchange:?}: one answer has longer than the exchange: {times:?}"
        );
        assert!(times.exchange_max_ms > 0, "{exchange:?} has no time");
        let now = self.clock.passed_ms();
        self.events.push(Event::Exchange(exchange.clone(), times));
        let mut radio = self.state.borrow_mut();
        radio.settle(now);
        let opens = matches!(exchange, HamlibExchange::Open { .. });
        assert_eq!(
            radio.open.is_none(),
            opens,
            "{exchange:?} with the port {:?}",
            radio.open
        );
        let does = match radio.script_of(&exchange) {
            Some(does) => does,
            None => radio.by_itself(&exchange),
        };
        let by_bound = times.answer_max_ms.min(times.exchange_max_ms);
        let (after, timeout) = match &does {
            Does::AnswersAfter(ms) if *ms >= by_bound => (by_bound, true),
            Does::AnswersAfter(ms) => (*ms, false),
            Does::NoAnswer => (by_bound, true),
            Does::CallHangs => (times.exchange_max_ms, true),
            _ => (radio.exchange_ms, false),
        };
        match &exchange {
            HamlibExchange::Open {
                serial_port,
                serial_rate,
                ..
            } => radio.open = Some((serial_port.clone(), *serial_rate)),
            HamlibExchange::Close => radio.open = None,
            _ => {}
        }
        let hangs = does == Does::CallHangs;
        radio.in_work = Some(InWork {
            exchange,
            does,
            ends_at: now + after,
            timeout,
            given: false,
            hangs,
        });
    }

    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let now = self.clock.passed_ms();
        let mut radio = self.state.borrow_mut();
        radio.settle(now);
        let in_work = radio.in_work.as_mut()?;
        if in_work.given || now < in_work.ends_at {
            return None;
        }
        in_work.given = true;
        let (exchange, does) = (in_work.exchange.clone(), in_work.does.clone());
        let end = if in_work.timeout {
            Err(ExchangeFailure::Timeout)
        } else {
            match does {
                Does::Fails(failure) => Err(failure),
                Does::Says(answer) => Ok(answer),
                Does::TakesOnly => Ok(HamlibAnswer::Done),
                Does::ShowsAfter(ms) => {
                    radio.later.push((now + ms, exchange.clone()));
                    Ok(HamlibAnswer::Done)
                }
                _ => {
                    radio.take(&exchange);
                    radio.answer(&exchange)
                }
            }
        };
        self.events.push(Event::ExchangeEnd(exchange, end.clone()));
        Some(end)
    }

    fn ready(&self) -> bool {
        let radio = self.state.borrow();
        let runs = |w: &InWork| !w.given || w.hangs;
        !radio.in_work.as_ref().is_some_and(runs)
    }
}

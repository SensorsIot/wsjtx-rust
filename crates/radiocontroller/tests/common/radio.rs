//! A radio through CAT at HamlibSeam, whose answers a test writes. It panics when the radio
//! controller breaks what HamlibSeam asks of its caller.

use std::cell::RefCell;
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
/// The time of an exchange.
const EXCHANGE_MS: i64 = 5;
/// With `opens_as_measured`: the time of an Open where the radio answers. With the dial answer after
/// it, that is 0.9 s, as measured with the product's own Hamlib, the IC-7300 model and a pair of
/// virtual serial ports (com0com).
const MEASURED_OPEN_MS: i64 = 890;

/// With `opens_as_measured`: how long Hamlib's call of an Open runs where no radio answers.
/// Measured in the same way, it is 9.6 s with 1000 ms for an answer and 5.6 s with 500 ms.
fn measured_silent_open_ms(answer_max_ms: i64) -> i64 {
    8 * answer_max_ms + 1600
}

/// An exchange by its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X {
    Open,
    Close,
    ReadFrequency,
    SetFrequency,
    ReadRadioMode,
    SetRadioMode,
    ReadSplit,
    SetSplit,
    ReadSecondVfo,
    SetSecondVfo,
    SetSecondVfoRadioMode,
    ReadTransmitting,
    Key,
    Release,
    ReadVox,
    SetVox,
    ReadOutputPower,
    SetOutputPower,
    ReadMeter,
    ReadAttenuator,
    SetAttenuator,
    ReadPreamp,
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
        HamlibExchange::ReadAttenuator => X::ReadAttenuator,
        HamlibExchange::SetAttenuator(_) => X::SetAttenuator,
        HamlibExchange::ReadPreamp => X::ReadPreamp,
    }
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
    /// When the bound of one answer ends it.
    bound_at: i64,
    given: bool,
    /// Hamlib's call runs on.
    hangs: bool,
    /// Until when Hamlib's call runs at the least, also after its end was given.
    returns_at: i64,
}

pub struct Radio {
    pub capabilities: RigCapabilities,
    pub dial_hz: f64,
    pub radio_mode: RadioMode,
    pub split: bool,
    pub second_vfo_hz: f64,
    pub vox: bool,
    pub output_power: f64,
    pub transmitting: bool,
    /// The meter of the ALC on Hamlib's scale; none: the radio refuses to give it.
    pub alc: Option<f64>,
    /// The meter of the SWR on Hamlib's scale; none: the radio refuses to give it.
    pub swr: Option<f64>,
    /// The attenuator in dB and the number of the preamp the radio has; 0 is off.
    pub attenuator_db: i64,
    pub preamp: i64,
    /// The serial ports that cannot be opened, though the PC may list them.
    pub fails_to_open: Vec<String>,
    /// Where the radio answers: serial port and rate.
    pub answers_at: (String, i64),
    /// An Open takes the time measured with Hamlib, and where no radio answers it ends as Timeout.
    /// The radio's state when the Open goes out decides.
    pub opens_as_measured: bool,
    /// It is switched off, by `switch`.
    off: bool,
    open: Option<(String, i64)>,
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
        smallest_attenuator_db: Some(20),
    }
}

impl FakeRadio {
    /// A radio that answers on COM4 at 115200 baud and has every value an OwnStation on 20 m keeps.
    pub fn new(clock: Clock, events: Events) -> FakeRadio {
        let radio = Radio {
            capabilities: capabilities(),
            dial_hz: super::DIAL_20M_FT8,
            radio_mode: USB_DATA,
            split: false,
            second_vfo_hz: 7_000_000.0,
            vox: false,
            output_power: 1.0,
            transmitting: false,
            // Below the ALC limit, and the output power at the PowerTarget of a band at 100 %: a
            // transmission moves no level.
            alc: Some(0.01),
            swr: Some(1.1),
            attenuator_db: 0,
            preamp: 0,
            fails_to_open: Vec::new(),
            answers_at: (COM4.into(), 115_200),
            opens_as_measured: false,
            off: false,
            open: None,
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

    /// Whether it transmits now, also by a command whose change shows late.
    pub fn transmitting(&self) -> bool {
        let mut radio = self.state.borrow_mut();
        radio.settle(self.clock.passed_ms());
        radio.transmitting
    }

    /// The operator switches the radio on or off. While it is off its serial port stays with the PC
    /// and can be opened, but the radio answers nothing, takes no command and does not transmit. It
    /// comes on receiving, with its other values as they were.
    pub fn switch(&self, on: bool) {
        self.set(|r| {
            r.off = !on;
            if on {
                return;
            }
            r.transmitting = false;
            r.later.clear();
            if let Some(in_work) = r.in_work.as_mut().filter(|w| !w.given) {
                if needs_the_radio(&in_work.exchange) && !in_work.timeout {
                    in_work.does = Does::NoAnswer;
                    in_work.timeout = true;
                    in_work.ends_at = in_work.bound_at;
                }
            }
        });
    }

    /// Its serial port is open.
    pub fn port_open(&self) -> bool {
        self.state.borrow().open.is_some()
    }
}

/// Open and Close are the PC's own; every other exchange is with the radio.
fn needs_the_radio(exchange: &HamlibExchange) -> bool {
    !matches!(
        exchange,
        HamlibExchange::Open { .. } | HamlibExchange::Close
    )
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
        let at = self.scripts.iter().position(|s| s.on == kind(exchange))?;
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
        if let HamlibExchange::Open { serial_port, .. } = exchange {
            if self.fails_to_open.contains(serial_port) {
                return Does::Fails(ExchangeFailure::PortFailed);
            }
        }
        let answers = match (exchange, &self.open) {
            (HamlibExchange::Open { .. } | HamlibExchange::Close, _) => true,
            (_, Some(place)) => *place == self.answers_at,
            (_, None) => false,
        };
        if answers {
            Does::AnswersAfter(EXCHANGE_MS)
        } else {
            Does::NoAnswer
        }
    }

    /// With `opens_as_measured`, an Open of a port that can be opened: whether the radio answers
    /// there now.
    fn measured_open(&self, exchange: &HamlibExchange) -> Option<bool> {
        let HamlibExchange::Open {
            serial_port,
            serial_rate,
            ..
        } = exchange
        else {
            return None;
        };
        let opens = self.opens_as_measured && !self.fails_to_open.contains(serial_port);
        let (port, rate) = &self.answers_at;
        opens.then_some(!self.off && serial_port == port && serial_rate == rate)
    }

    /// The effect of a command.
    fn take(&mut self, exchange: &HamlibExchange) {
        match exchange {
            HamlibExchange::SetFrequency(hz) => self.dial_hz = *hz,
            HamlibExchange::SetRadioMode { mode, .. } => self.radio_mode = *mode,
            HamlibExchange::SetSplit(split) => self.split = *split,
            HamlibExchange::SetSecondVfo(hz) => self.second_vfo_hz = *hz,
            HamlibExchange::Key { .. } => self.transmitting = true,
            HamlibExchange::Release => self.transmitting = false,
            HamlibExchange::SetVox(vox) => self.vox = *vox,
            HamlibExchange::SetOutputPower(power) => self.output_power = *power,
            HamlibExchange::SetAttenuator(db) => self.attenuator_db = *db,
            _ => {}
        }
    }

    fn answer(&self, exchange: &HamlibExchange) -> Result<HamlibAnswer, ExchangeFailure> {
        match exchange {
            HamlibExchange::Open { .. } => Ok(HamlibAnswer::Opened(self.capabilities.clone())),
            HamlibExchange::ReadFrequency => Ok(HamlibAnswer::Frequency(self.dial_hz)),
            HamlibExchange::ReadSecondVfo => Ok(HamlibAnswer::Frequency(self.second_vfo_hz)),
            HamlibExchange::ReadRadioMode => Ok(HamlibAnswer::RadioMode(self.radio_mode)),
            HamlibExchange::ReadSplit => Ok(HamlibAnswer::Switch(self.split)),
            HamlibExchange::ReadTransmitting => Ok(HamlibAnswer::Switch(self.transmitting)),
            HamlibExchange::ReadVox => Ok(HamlibAnswer::Switch(self.vox)),
            HamlibExchange::ReadOutputPower => Ok(HamlibAnswer::Level(self.output_power)),
            HamlibExchange::ReadMeter(Meter::Alc) => self
                .alc
                .map(HamlibAnswer::Level)
                .ok_or(ExchangeFailure::Rejected),
            HamlibExchange::ReadMeter(Meter::Po) => Ok(HamlibAnswer::Level(0.9)),
            HamlibExchange::ReadMeter(Meter::Swr) => self
                .swr
                .map(HamlibAnswer::Level)
                .ok_or(ExchangeFailure::Rejected),
            HamlibExchange::ReadAttenuator => Ok(HamlibAnswer::Number(self.attenuator_db)),
            HamlibExchange::ReadPreamp => Ok(HamlibAnswer::Number(self.preamp)),
            _ => Ok(HamlibAnswer::Done),
        }
    }
}

impl HamlibSeam for FakeRadio {
    fn rigs(&self) -> Vec<RegisteredRig> {
        vec![rig(3073, "IC-7300", 1000), rig(3085, "IC-705", 1000)]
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
        let does = if radio.off && needs_the_radio(&exchange) {
            Does::NoAnswer
        } else {
            match radio.script_of(&exchange) {
                Some(does) => does,
                None => radio.by_itself(&exchange),
            }
        };
        let by_bound = times.answer_max_ms.min(times.exchange_max_ms);
        let (after, timeout) = match &does {
            Does::AnswersAfter(ms) if *ms >= by_bound => (by_bound, true),
            Does::AnswersAfter(ms) => (*ms, false),
            Does::NoAnswer => (by_bound, true),
            Does::CallHangs => (times.exchange_max_ms, true),
            _ => (EXCHANGE_MS, false),
        };
        let (after, timeout, call_ms) = match radio.measured_open(&exchange) {
            None => (after, timeout, after),
            Some(true) => (MEASURED_OPEN_MS, false, MEASURED_OPEN_MS),
            Some(false) => {
                let call_ms = measured_silent_open_ms(times.answer_max_ms);
                (call_ms.min(times.exchange_max_ms), true, call_ms)
            }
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
            bound_at: now + by_bound,
            given: false,
            hangs,
            returns_at: now + call_ms,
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
        let now = self.clock.passed_ms();
        let radio = self.state.borrow();
        let runs = |w: &InWork| !w.given || w.hangs || now < w.returns_at;
        !radio.in_work.as_ref().is_some_and(runs)
    }
}

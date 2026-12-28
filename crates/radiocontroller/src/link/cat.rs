//! A radio through CAT: one exchange at a time through Hamlib ('CL-008-06'), its search on the
//! serial ports ('CL-044-15', 'CL-044-22') and its values.

use wsjt_rust_settings::{at_same_place, CatPlace, RadioPlace, StationLetter, SERIAL_RATES};

use super::{again, stopped, By, Fail, Kept, Link, Stop, Until, Value, OTHER};
use crate::core::{Core, Port};
use crate::hamlib::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, Meter, RegisteredRig,
};
use crate::limits::{cat_link, keying_limits, link_times, radio_mode_limits};
use crate::seams::RadioLinkLine;
use crate::serial_ports::{entries, SerialPortEntry};
use crate::values::{MeterReadings, RadioAbility};

/// The one slice of a radio through CAT.
const SLICE: StationLetter = StationLetter::A;

/// Where the radio answered.
pub(super) struct FoundAt {
    pub(super) place: RadioPlace,
    dial_hz: f64,
}

/// How the radio was asked for on a serial port at a rate.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asked {
    Answers {
        dial_hz: f64,
    },
    NotHere,
    /// The serial port cannot be opened or failed.
    PortFails,
    /// Hamlib cannot read the model's dial frequency: it is found nowhere.
    Nowhere,
}

fn percent(level: f64) -> i64 {
    (level * 100.0).round() as i64
}

/// What a poll reads besides whether the radio transmits.
const READ_IN_POLLS: [Kept; 5] = [
    Kept::Dial,
    Kept::RadioMode,
    Kept::Split,
    Kept::Vox,
    Kept::Power,
];

/// What the twins keep.
const KEPT: [Kept; 6] = [
    Kept::RadioMode,
    Kept::Dial,
    Kept::Split,
    Kept::Vox,
    Kept::Power,
    Kept::SecondVfo,
];

fn reading_of(kept: Kept) -> HamlibExchange {
    match kept {
        Kept::RadioMode => HamlibExchange::ReadRadioMode,
        Kept::Dial => HamlibExchange::ReadFrequency,
        Kept::Split => HamlibExchange::ReadSplit,
        Kept::Vox => HamlibExchange::ReadVox,
        Kept::Power => HamlibExchange::ReadOutputPower,
        Kept::SecondVfo => HamlibExchange::ReadSecondVfo,
    }
}

fn setting_of(kept: Kept, value: Value) -> Option<HamlibExchange> {
    match (kept, value) {
        (Kept::RadioMode, Value::RadioMode(mode)) => Some(HamlibExchange::SetRadioMode {
            mode,
            passband_hz: Some(radio_mode_limits::RADIO_PASSBAND_HZ),
        }),
        (Kept::Dial, Value::Hz(hz)) => Some(HamlibExchange::SetFrequency(hz)),
        (Kept::Split, Value::Switch(on)) => Some(HamlibExchange::SetSplit(on)),
        (Kept::Vox, Value::Switch(on)) => Some(HamlibExchange::SetVox(on)),
        (Kept::Power, Value::Percent(pct)) => {
            Some(HamlibExchange::SetOutputPower(pct as f64 / 100.0))
        }
        (Kept::SecondVfo, Value::Hz(hz)) => Some(HamlibExchange::SetSecondVfo(hz)),
        _ => None,
    }
}

impl Core {
    pub(super) fn is_unreadable(&self, kept: Kept) -> bool {
        self.cat.unreadable.contains(&reading_of(kept))
    }

    pub(super) fn transmitting_unreadable(&self) -> bool {
        let unreadable = &self.cat.unreadable;
        !self.flex.linked && unreadable.contains(&HamlibExchange::ReadTransmitting)
    }

    /// Gives the radio link log its line ('CL-008-21'). A cancelled exchange, one in work when the
    /// closing began, has one only where the serial port failed.
    fn log_failure(&mut self, asked: &HamlibExchange, ended: ExchangeFailure, cancelled: bool) {
        let logged = match ended {
            ExchangeFailure::PortFailed => true,
            ExchangeFailure::Unavailable => false,
            ExchangeFailure::Rejected | ExchangeFailure::Protocol | ExchangeFailure::Timeout => {
                !cancelled
            }
        };
        if logged {
            let at = self.seams.slice_twin_time.time_of_day();
            let asked = asked.clone();
            self.seams
                .radio_link_log
                .line(RadioLinkLine { at, asked, ended });
        }
    }

    /// Counts a reading that failed in the link's row ('CL-008-06'); true where that ends the link.
    fn row_is_full(&mut self) -> bool {
        self.cat.failed_readings += 1;
        self.cat.failed_readings >= cat_link::FAILED_READINGS
    }

    /// The next reading of the poll in work: the one that failed last, then whether the radio
    /// transmits, the dial frequency and the RadioMode, and the others where they are kept, once in
    /// a period.
    fn next_poll_reading(&self) -> Option<HamlibExchange> {
        let cat = &self.cat;
        let to_make = |reading: &HamlibExchange| {
            !cat.poll_made.contains(reading) && !cat.unreadable.contains(reading)
        };
        let failed = cat.failed_reading.clone().filter(to_make);
        let transmitting = Some(HamlibExchange::ReadTransmitting).filter(to_make);
        failed.or(transmitting).or_else(|| {
            let due = READ_IN_POLLS.into_iter().filter(|k| self.is_due(*k));
            due.map(reading_of).find(to_make)
        })
    }

    fn is_due(&self, kept: Kept) -> bool {
        if matches!(kept, Kept::Dial | Kept::RadioMode) {
            return true;
        }
        let last = self.cat.read_at.iter().find(|(k, _)| *k == kept);
        let period = self.reading_period_ms();
        self.desired(kept, SLICE).is_some() && last.is_none_or(|(_, at)| self.now() - at >= period)
    }

    /// The radio's report of a value ('CL-008-05'). A dial that is shifted is not the slice's.
    fn reported(&mut self, reading: &HamlibExchange, answer: &HamlibAnswer) {
        if !self.linked() {
            return;
        }
        match (reading, answer) {
            (HamlibExchange::ReadFrequency, HamlibAnswer::Frequency(hz)) => {
                if self.transmitter.shifted.is_none() {
                    self.slice(SLICE).actual_dial_hz = Some(*hz);
                }
            }
            (HamlibExchange::ReadRadioMode, HamlibAnswer::RadioMode(mode)) => {
                self.slice(SLICE).actual_radio_mode = Some(*mode);
            }
            (HamlibExchange::ReadSplit, HamlibAnswer::Switch(on)) => {
                self.slice(SLICE).actual_split = Some(*on);
            }
            (HamlibExchange::ReadVox, HamlibAnswer::Switch(on)) => {
                self.transmitter.actual_vox = Some(*on);
            }
            (HamlibExchange::ReadOutputPower, HamlibAnswer::Level(level)) => {
                self.transmitter.actual_power_pct = Some(percent(*level));
            }
            (HamlibExchange::ReadTransmitting, HamlibAnswer::Switch(on)) => {
                self.transmitting_reported(*on);
            }
            _ => {}
        }
    }
}

impl Link {
    // The exchanges.

    /// Sends one exchange once the call before has returned, and waits for its end.
    async fn exchange(&self, exchange: HamlibExchange, until: Until) -> Result<HamlibAnswer, Fail> {
        self.until(|core| core.seams.hamlib.ready().then_some(()))
            .await;
        let closing = keying_limits::CLOSING_RELEASE_MAX_MS;
        let goes_out = self.with(|core| {
            let exchange_max_ms = match until {
                Until::Within(ms) => ms,
                Until::At(at) => at - core.now(),
                Until::Closing => closing,
            };
            if exchange_max_ms <= 0 {
                return false;
            }
            let mut answer_max_ms = core.cat.timeout_ms.min(exchange_max_ms);
            if until == Until::Closing || exchange == HamlibExchange::Close {
                answer_max_ms = answer_max_ms.min(closing);
            }
            core.seams.hamlib.begin(
                exchange.clone(),
                ExchangeTimes {
                    answer_max_ms,
                    exchange_max_ms,
                },
            );
            true
        });
        if !goes_out {
            return Err(Fail::NoAnswer);
        }
        let begun_in_closing = self.with(|core| core.closing());
        let end = self.until(|core| core.seams.hamlib.ended()).await;
        self.with(|core| {
            core.cat.exchange_ended_ms = core.now();
            match &end {
                Err(failure) => {
                    let cancelled = core.closing() && !begun_in_closing;
                    core.log_failure(&exchange, *failure, cancelled);
                    core.cat.gone |= *failure == ExchangeFailure::PortFailed;
                }
                // In closing the outcome counts for nothing.
                Ok(_) if core.closing() => {}
                Ok(answer) => core.reported(&exchange, answer),
            }
        });
        end.map_err(Fail::from)
    }

    pub(super) async fn command(&self, exchange: HamlibExchange, until: Until) -> Result<(), Fail> {
        self.exchange(exchange, until).await.map(|_| ())
    }

    /// Sets a value. A RadioMode the radio does not take with its passband width is set once more
    /// without one, and that end alone counts: a width it cannot have is no fault ('CL-044-09').
    /// Gives the end with the time the exchange that counts began, from which the readback's
    /// switchMaxMs runs.
    async fn set_command(
        &self,
        setting: HamlibExchange,
        by: By,
    ) -> Result<(Result<(), Fail>, i64), Stop> {
        let begun = self.now();
        let end = self.judged(by, self.command(setting.clone(), OTHER).await)?;
        let without_width = match setting {
            HamlibExchange::SetRadioMode {
                mode,
                passband_hz: Some(_),
            } => HamlibExchange::SetRadioMode {
                mode,
                passband_hz: None,
            },
            HamlibExchange::SetSecondVfoRadioMode {
                mode,
                passband_hz: Some(_),
            } => HamlibExchange::SetSecondVfoRadioMode {
                mode,
                passband_hz: None,
            },
            _ => return Ok((end, begun)),
        };
        match end {
            Err(Fail::Refused | Fail::Unavailable) => {
                let begun = self.now();
                let end = self.judged(by, self.command(without_width, OTHER).await)?;
                Ok((end, begun))
            }
            end => Ok((end, begun)),
        }
    }

    /// Reads a value. One that is unavailable is not read again on this link. Each reading of a kept
    /// value counts as its reading of the period, also one of a setting ('CL-044-10').
    pub(super) async fn read(&self, reading: HamlibExchange, until: Until) -> Result<Value, Fail> {
        if self.with(|core| core.cat.unreadable.contains(&reading)) {
            return Err(Fail::Unavailable);
        }
        let at = self.now();
        let read = self.exchange(reading.clone(), until).await;
        let kept = KEPT.into_iter().find(|k| reading_of(*k) == reading);
        if let (Ok(_), Some(kept)) = (&read, kept) {
            self.with(|core| {
                core.cat.read_at.retain(|(k, _)| *k != kept);
                core.cat.read_at.push((kept, at));
            });
        }
        match read {
            Ok(HamlibAnswer::Frequency(hz)) => Ok(Value::Hz(hz)),
            Ok(HamlibAnswer::RadioMode(mode)) => Ok(Value::RadioMode(mode)),
            Ok(HamlibAnswer::Switch(on)) => Ok(Value::Switch(on)),
            Ok(HamlibAnswer::Level(level)) => Ok(Value::Percent(percent(level))),
            Ok(HamlibAnswer::Opened(_) | HamlibAnswer::Done) => Err(Fail::NoAnswer),
            Err(fail) => {
                if fail == Fail::Unavailable {
                    self.with(|core| core.cat.unreadable.push(reading));
                }
                Err(fail)
            }
        }
    }

    /// Closes the serial port where a Close is owed; true once it is closed. `over` ends the wait
    /// for it, and the port stays to be closed. The Close's latest end counts from when it was
    /// first asked for; once that has passed, it still goes out when the call before has
    /// returned, with closingReleaseMaxMs for its answer ('CL-008-06').
    pub(super) async fn close_port(&self, over: impl Fn(&Core) -> bool) -> bool {
        let asked = self.with(|core| *core.cat.close_asked_ms.get_or_insert(core.now()));
        loop {
            let port = self
                .until(|core| {
                    if core.cat.port == Port::CloseCalled && core.seams.hamlib.ready() {
                        core.cat.port = Port::Closed;
                    }
                    let goes_on = core.cat.port == Port::Closed
                        || (core.cat.port == Port::Open && core.seams.hamlib.ready());
                    (goes_on || over(core)).then_some(core.cat.port)
                })
                .await;
            match port {
                Port::Closed => return true,
                Port::CloseCalled => return false,
                Port::Open if self.with(|core| !core.seams.hamlib.ready()) => return false,
                Port::Open => {
                    let left = asked + link_times::CONNECT_MAX_MS - self.now();
                    let until = if left > 0 {
                        Until::Within(left)
                    } else {
                        Until::Closing
                    };
                    self.with(|core| core.cat.port = Port::CloseCalled);
                    // Whatever it returns, the port is closed once its call has returned.
                    let _ = self.command(HamlibExchange::Close, until).await;
                }
            }
        }
    }

    // The search and the attempt.

    /// Asks for the radio on one serial port at one rate. The port stays open where it answers.
    async fn ask(&self, rig: &RegisteredRig, port: &str, serial_rate: i64, until: Until) -> Asked {
        self.with(|core| {
            core.cat.timeout_ms = rig.timeout_ms;
            core.cat.gone = false;
            core.cat.port = Port::Open;
            core.cat.close_asked_ms = None;
        });
        let open = HamlibExchange::Open {
            model: rig.model,
            serial_port: port.to_owned(),
            serial_rate,
        };
        let asked = match self.exchange(open, until).await {
            Ok(HamlibAnswer::Opened(capabilities)) if !self.with(|core| core.closing()) => {
                let dial = self.exchange(HamlibExchange::ReadFrequency, until).await;
                match dial {
                    Ok(HamlibAnswer::Frequency(hz)) => {
                        self.with(|core| core.take_capabilities(&capabilities));
                        Asked::Answers { dial_hz: hz }
                    }
                    Ok(_) => Asked::NotHere,
                    Err(Fail::Gone) => Asked::PortFails,
                    Err(Fail::Unavailable) => Asked::Nowhere,
                    Err(_) => Asked::NotHere,
                }
            }
            Err(Fail::Gone) => Asked::PortFails,
            _ => Asked::NotHere,
        };
        let answers = matches!(asked, Asked::Answers { .. });
        if !answers || self.with(|core| core.closing()) {
            self.with(|core| core.failed_at_ms = core.now());
            let asked_at = self.now();
            self.close_port(move |core| {
                !core.ending && core.now() >= asked_at + link_times::CONNECT_MAX_MS
            })
            .await;
            return if answers { Asked::NotHere } else { asked };
        }
        asked
    }

    async fn read_serial_ports(&self) -> Vec<SerialPortEntry> {
        self.with(|core| core.seams.serial_ports.begin_reading());
        let reading = self.until(|core| core.seams.serial_ports.reading()).await;
        let ports = reading.map(entries).unwrap_or_default();
        self.with(|core| core.serial_ports.clone_from(&ports));
        ports
    }

    /// Searches for the radio the settings name on the serial ports: first at the kept place
    /// (catPlace) unless `kept_asked`, then on every port at every rate without the kept port at
    /// the kept rate. The port where it answers stays open for the link of an attempt.
    pub(super) async fn search_ports(&self, for_link: bool, kept_asked: bool) -> Option<FoundAt> {
        self.with(|core| core.cat.found = None);
        let ports = self.read_serial_ports().await;
        let rig = self.with(|core| core.named_rig())?;
        let model = self.with(|core| core.settings.radio.as_ref().map(|r| r.model.clone()));
        let kept = self.with(|core| core.settings.cat_place.clone());
        let kept = kept.and_then(|k| Some((kept_port(&ports, &k)?.clone(), k.serial_rate)));
        let rates = SERIAL_RATES
            .into_iter()
            .filter(|r| (rig.lowest_serial_rate..=rig.highest_serial_rate).contains(r));
        let is_kept = |port: &SerialPortEntry, rate: i64| {
            kept.as_ref()
                .is_some_and(|(k, kept_rate)| k.name == port.name && *kept_rate == rate)
        };
        let first = kept.clone().filter(|_| !kept_asked);
        let in_order = ports
            .iter()
            .flat_map(|port| rates.clone().map(move |rate| (port.clone(), rate)))
            .filter(|(port, rate)| !is_kept(port, *rate));
        let mut failed: Vec<String> = Vec::new();
        for (port, rate) in first.into_iter().chain(in_order) {
            if failed.contains(&port.name) {
                continue;
            }
            if self.with(|core| core.closing()) || !self.port_is_free().await {
                return None;
            }
            match self.ask(&rig, &port.name, rate, OTHER).await {
                Asked::NotHere => {}
                Asked::PortFails => failed.push(port.name),
                Asked::Nowhere => return None,
                Asked::Answers { dial_hz } => {
                    if !for_link {
                        let asked = self.now();
                        let over = move |core: &Core| {
                            !core.ending && core.now() >= asked + link_times::CONNECT_MAX_MS
                        };
                        self.close_port(over).await;
                    }
                    self.with(|core| {
                        let place = cat_place(&port, rate);
                        core.cat.found = Some(place.clone());
                        core.answered_at(place);
                    });
                    let place = RadioPlace {
                        container: port.container,
                        usb_parent: port.usb_parent,
                        model,
                    };
                    return Some(FoundAt { place, dial_hz });
                }
            }
        }
        None
    }

    /// Waits in a search until a port closed before is closed; false where the link is to be
    /// closed first.
    async fn port_is_free(&self) -> bool {
        self.close_port(Core::closing).await
    }

    /// One attempt ('CL-008-04'). After a search: where that search found the radio, else at the
    /// kept place (catPlace), and no search. Else first at the kept place, then by one search.
    /// `searched` comes in true after a search, and goes out true where this attempt failed after a
    /// search of its own.
    pub(super) async fn attempt_cat(&self, searched: &mut bool) -> bool {
        let after_search = std::mem::replace(searched, false);
        let deadline = self.now() + link_times::CONNECT_MAX_MS;
        let late = move |core: &Core| core.closing() || core.now() >= deadline;
        let free = self.close_port(late).await;
        self.with(|core| core.failed_at_ms = core.now());
        if !free {
            return false;
        }
        let Some(rig) = self.with(|core| core.named_rig()) else {
            return false;
        };
        let until = Until::At(deadline);
        let found = self.with(|core| core.cat.found.clone().filter(|_| after_search));
        if let Some(found) = found {
            let asked = self.ask(&rig, &found.serial_port, found.serial_rate, until);
            return match asked.await {
                Asked::Answers { dial_hz } => self.cat_linked(dial_hz),
                _ => false,
            };
        }
        // After a search that found none, only the kept place is asked.
        let mut kept_asked = false;
        if let Some(kept) = self.with(|core| core.settings.cat_place.clone()) {
            let ports = self.read_serial_ports().await;
            if let Some(port) = kept_port(&ports, &kept) {
                kept_asked = true;
                let rate = kept.serial_rate;
                if let Asked::Answers { dial_hz } = self.ask(&rig, &port.name, rate, until).await {
                    self.with(|core| core.answered_at(cat_place(port, rate)));
                    return self.cat_linked(dial_hz);
                }
            }
        }
        if after_search || self.with(|core| core.closing()) {
            return false;
        }
        let found = self.search_ports(true, kept_asked).await;
        self.with(|core| core.failed_at_ms = core.now());
        let Some(found) = found else {
            *searched = true;
            return false;
        };
        self.with(|core| {
            let radio = core.settings.radio.clone();
            core.search_ended(radio, Some(found.place));
        });
        self.cat_linked(found.dial_hz)
    }

    fn cat_linked(&self, dial_hz: f64) -> bool {
        self.with(|core| {
            core.forget_reports();
            core.slice(SLICE).attached = true;
            core.slice(SLICE).actual_dial_hz = Some(dial_hz);
            core.current_slice = Some(SLICE);
        });
        true
    }

    // The values.

    /// Makes the readings of a poll that are left. One that fails ends the poll, and the link where
    /// the row of failed readings is full ('CL-008-06').
    pub(super) async fn poll_cat(&self, by: By) -> Result<(), Stop> {
        while let Some(reading) = self.with(|core| core.next_poll_reading()) {
            self.read_in_poll(reading, by).await?;
        }
        Ok(())
    }

    /// Makes one reading of a poll; true where it was answered, false where it is unavailable. The
    /// next poll makes one that failed first.
    pub(super) async fn read_in_poll(&self, reading: HamlibExchange, by: By) -> Result<bool, Stop> {
        let read = self.read(reading.clone(), OTHER).await;
        self.with(|core| {
            if core.closing() {
                return Err(Stop::Closing);
            }
            match read {
                Ok(_) => {
                    core.cat.failed_readings = 0;
                    core.cat.poll_made.push(reading);
                }
                Err(Fail::Unavailable) => {}
                Err(Fail::Gone) => return Err(Stop::Lost),
                Err(Fail::Refused | Fail::Mismatch | Fail::NoAnswer) => {
                    core.cat.failed_reading = Some(reading);
                    let full = core.row_is_full();
                    return Err(if full {
                        Stop::Lost
                    } else {
                        Stop::ReadingFailed
                    });
                }
            }
            core.cat.failed_reading = None;
            Ok(())
        })?;
        self.judged(by, read).map(|read| read.is_ok())
    }

    /// Makes a reading of a setting. Where the radio gives no answer, it is made again after
    /// switchSettleMs until the row of failed readings is full ('CL-008-06'); in the shift before a
    /// key it is not, and nothing counts in that row.
    async fn read_in_setting(&self, kept: Kept, by: By) -> Result<Result<Value, Fail>, Stop> {
        let before_key = matches!(by, By::Approval(_));
        loop {
            let read = self.read(reading_of(kept), OTHER).await;
            if before_key {
                return self.judged(by, read);
            }
            let again = self.with(|core| {
                if read.is_ok() {
                    core.cat.failed_readings = 0;
                }
                read == Err(Fail::NoAnswer) && !core.row_is_full()
            });
            if !again {
                return self.judged(by, read);
            }
            self.wait(keying_limits::SWITCH_SETTLE_MS, by).await?;
            self.radio_free().await?;
            // What fell due while Hamlib's call ran on goes out before the new reading.
            if let Some(stop) = self.with(|core| stopped(core, by)) {
                return Err(stop);
            }
        }
    }

    /// Reads for a check the dial frequency and the RadioMode, and the others where they are kept.
    pub(super) async fn read_values(&self, by: By) -> Result<(), Stop> {
        for kept in READ_IN_POLLS {
            let is_read = self.with(|core| {
                let always = matches!(kept, Kept::Dial | Kept::RadioMode);
                !core.is_unreadable(kept) && (always || core.desired(kept, SLICE).is_some())
            });
            if !is_read {
                continue;
            }
            match self.judged(by, self.read(reading_of(kept), OTHER).await)? {
                Ok(_) | Err(Fail::Unavailable) => {}
                Err(Fail::Refused | Fail::Mismatch) => return Err(Stop::NotSet),
                Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            }
        }
        Ok(())
    }

    /// Sets one value by the five steps of 'CL-044-09'; true where it was set.
    pub(super) async fn set_value(&self, kept: Kept, desired: Value, by: By) -> Result<bool, Stop> {
        let mut readable = !self.with(|core| core.is_unreadable(kept));
        if readable {
            match self.read_in_setting(kept, by).await? {
                Ok(has) if has.is(desired) => return Ok(false),
                Ok(_) => {}
                Err(Fail::Unavailable) => readable = false,
                Err(Fail::Refused | Fail::Mismatch) => return Err(Stop::NotSet),
                Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            }
        }
        let Some(setting) = setting_of(kept, desired) else {
            return Err(Stop::NotSet);
        };
        // Split on that the radio cannot make by its abilities counts as rejected ('CL-044-10').
        if kept == Kept::Split && !self.with(|core| core.can(RadioAbility::Split)) {
            return Err(Stop::NotSet);
        }
        let (end, begun) = self.set_command(setting, by).await?;
        match end {
            Ok(()) => {}
            Err(Fail::Unavailable) if !must_be_set(kept, desired) => {
                self.with(|core| core.cat.unsettable.push(kept));
                return Ok(false);
            }
            Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            Err(_) => return Err(Stop::NotSet),
        }
        if !readable {
            self.with(|core| {
                core.cat.taken.retain(|(k, _)| *k != kept);
                core.cat.taken.push((kept, desired));
            });
            return Ok(true);
        }
        self.read_back(kept, desired, begun, by).await?;
        Ok(true)
    }

    async fn read_back(&self, kept: Kept, desired: Value, begun: i64, by: By) -> Result<(), Stop> {
        loop {
            // No answer and a refused reading alike leave open what the radio has.
            let Ok(has) = self.read_in_setting(kept, by).await? else {
                return Err(Stop::Lost);
            };
            if has.is(desired) {
                return Ok(());
            }
            let Some(wait) = again(self.now(), begun) else {
                // Only once switchMaxMs has passed since the value was set ('CL-044-09').
                let left = begun + keying_limits::SWITCH_MAX_MS - self.now();
                self.wait(left, by).await?;
                return Err(Stop::NotSet);
            };
            self.wait(wait, by).await?;
        }
    }

    /// Sets the RadioMode and then the dial frequency of the slice. When one of them was set, both
    /// are read once more at the end.
    pub(super) async fn set_slice(&self, letter: StationLetter, by: By) -> Result<(), Stop> {
        let values: Vec<(Kept, Value)> = self.with(|core| {
            [Kept::RadioMode, Kept::Dial]
                .into_iter()
                .filter_map(|kept| Some((kept, core.desired(kept, letter)?)))
                .collect()
        });
        let mut was_set = false;
        for (kept, desired) in &values {
            let taken = self.with(|core| core.is_unreadable(*kept) && !core.differs(*kept, letter));
            if !taken {
                was_set |= self.set_value(*kept, *desired, by).await?;
            }
        }
        if !was_set {
            return Ok(());
        }
        let begun = self.now();
        for (kept, desired) in values {
            if self.with(|core| core.is_unreadable(kept)) {
                continue;
            }
            match self.read_in_setting(kept, by).await? {
                Ok(has) if has.is(desired) => {}
                Ok(_) => {
                    self.wait(keying_limits::SWITCH_SETTLE_MS, by).await?;
                    self.read_back(kept, desired, begun, by).await?;
                }
                Err(Fail::Refused | Fail::Unavailable | Fail::Mismatch) => {
                    return Err(Stop::NotSet);
                }
                Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            }
        }
        Ok(())
    }

    /// Sets the second VFO, with the RadioMode where the radio can take it over its link.
    pub(super) async fn set_second_vfo(&self, hz: f64, by: By) -> Result<(), Stop> {
        let was_set = self.set_value(Kept::SecondVfo, Value::Hz(hz), by).await?;
        let sets_mode = self.with(|core| {
            core.desired(Kept::RadioMode, SLICE).is_some()
                && (was_set || !core.cat.second_vfo_mode_set)
        });
        if !sets_mode {
            return Ok(());
        }
        let mode = HamlibExchange::SetSecondVfoRadioMode {
            mode: crate::core::DESIRED_RADIO_MODE,
            passband_hz: Some(radio_mode_limits::RADIO_PASSBAND_HZ),
        };
        match self.set_command(mode, by).await?.0 {
            Ok(()) => {
                self.with(|core| core.cat.second_vfo_mode_set = true);
                Ok(())
            }
            Err(Fail::NoAnswer | Fail::Gone) => Err(Stop::Lost),
            Err(_) => Err(Stop::NotSet),
        }
    }

    /// Moves the dial by a fakeIt shift, or back.
    pub(super) async fn shift_cat_dial(&self, hz: f64, by: By) -> Result<(), Stop> {
        let before = self.with(|core| core.slice_of(SLICE).actual_dial_hz);
        // From here on what the radio reports may be the shifted dial. Where nothing is set, the
        // dial has not moved.
        let shifting = self.with(|core| {
            let shifting = core.transmitter.shifted.is_none();
            if let (true, Some(before)) = (shifting, before) {
                core.transmitter.shifted = Some((SLICE, before));
            }
            shifting
        });
        let was_set = self.set_value(Kept::Dial, Value::Hz(hz), by).await;
        if shifting && was_set == Ok(false) {
            self.with(|core| core.transmitter.shifted = None);
        }
        was_set.map(|_| ())
    }

    // The meters.

    /// Reads the meters in the order of MeterReadings; one the radio refuses is left out.
    pub(super) async fn ask_meters(&self, until: Until) -> Result<MeterReadings, Stop> {
        let mut values = [None; 3];
        let meters = [Meter::Alc, Meter::Po, Meter::Swr];
        if !self.on_cat() {
            return Err(Stop::NotSet);
        }
        for (value, meter) in values.iter_mut().zip(meters) {
            let reading = HamlibExchange::ReadMeter(meter);
            if self.with(|core| core.cat.unreadable.contains(&reading)) {
                continue;
            }
            let answer = self.exchange(reading.clone(), until).await;
            match self.judged(By::Key, answer)? {
                Ok(HamlibAnswer::Level(level)) => {
                    let scale = if meter == Meter::Swr { 10.0 } else { 100.0 };
                    *value = Some((level * scale).round() as i64);
                }
                Ok(_) | Err(Fail::Refused | Fail::Mismatch) => {}
                Err(Fail::Unavailable) => {
                    self.with(|core| core.cat.unreadable.push(reading));
                }
                Err(Fail::NoAnswer) => return Err(Stop::NotSet),
                Err(Fail::Gone) => return Err(Stop::Lost),
            }
        }
        let [alc, po_pct, swr_times_ten] = values;
        Ok(MeterReadings {
            alc,
            po_pct,
            swr_times_ten,
        })
    }
}

/// A setting that is unavailable counts as rejected for the dial frequency, split on and the shift
/// before a key; any other is then not kept.
fn must_be_set(kept: Kept, desired: Value) -> bool {
    match kept {
        Kept::Dial | Kept::SecondVfo => true,
        Kept::Split => desired == Value::Switch(true),
        Kept::RadioMode | Kept::Vox | Kept::Power => false,
    }
}

/// The serial port read at the kept place ('CL-044-15'): the one at its place by the comparison of
/// 'CL-044-07'; of several there the one of its name; with none there the one of its name.
fn kept_port<'a>(ports: &'a [SerialPortEntry], kept: &CatPlace) -> Option<&'a SerialPortEntry> {
    let kept_at = (&kept.container, &kept.usb_parent);
    let at_place: Vec<&SerialPortEntry> = ports
        .iter()
        .filter(|port| at_same_place((&port.container, &port.usb_parent), kept_at))
        .collect();
    let named = |port: &&SerialPortEntry| port.name == kept.serial_port;
    match at_place[..] {
        [only] => Some(only),
        [] => ports.iter().find(named),
        _ => at_place.into_iter().find(named),
    }
}

/// The CatPlace of a serial port read and a rate.
fn cat_place(port: &SerialPortEntry, serial_rate: i64) -> CatPlace {
    CatPlace {
        container: port.container.clone(),
        usb_parent: port.usb_parent.clone(),
        serial_port: port.name.clone(),
        serial_rate,
    }
}

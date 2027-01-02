//! A radio through CAT: one exchange at a time through Hamlib ('CL-008-06'), its search on the
//! serial ports ('CL-044-15', 'CL-044-22') and its values.

use std::collections::VecDeque;

use wsjt_rust_settings::{at_same_place, CatPlace, StationLetter, SERIAL_RATES};

use super::{again, stopped, By, Fail, Kept, Link, Stop, Until, Value, OTHER};
use crate::core::{Core, Port};
use crate::hamlib::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, Meter, RegisteredRig,
};
use crate::limits::{cat_link, keying_limits, link_times, port_search, radio_mode_limits};
use crate::seams::RadioLinkLine;
use crate::serial_ports::{entries, SerialPortEntry};
use crate::values::{AttenuatorRefusal, MeterReadings, RadioAbility};

/// The one slice of a radio through CAT.
const SLICE: StationLetter = StationLetter::A;

/// How the radio was asked for on a serial port at a rate.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Asked {
    Answers {
        dial_hz: f64,
    },
    NotHere,
    /// The serial port cannot be opened or failed.
    PortFails,
    /// Hamlib cannot read the model's DialFrequency: it is found nowhere.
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

/// What is asked for beside the polls. The twins keep no desired value of it ('CL-008-22').
pub(super) const ASKED_BESIDE_POLLS: [HamlibExchange; 2] =
    [HamlibExchange::ReadAttenuator, HamlibExchange::ReadPreamp];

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

    /// Gives the RadioLinkLog its line ('CL-008-21'). A cancelled exchange, one in work when the
    /// closing began, has one only where the serial port failed. So has a reading of
    /// ASKED_BESIDE_POLLS: a radio that does not know the value would fill the log.
    fn log_failure(&mut self, asked: &HamlibExchange, ended: ExchangeFailure, cancelled: bool) {
        let logged = match ended {
            ExchangeFailure::PortFailed => true,
            ExchangeFailure::Unavailable => false,
            ExchangeFailure::Rejected | ExchangeFailure::Protocol | ExchangeFailure::Timeout => {
                !cancelled && !ASKED_BESIDE_POLLS.contains(asked)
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
    /// transmits, the DialFrequency and the RadioMode, and the others where they are kept, once in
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

    /// The value of ASKED_BESIDE_POLLS that is to be asked for now, by its place there. None while the radio
    /// transmits, and none after a failed reading or question until a poll was answered: only a poll
    /// finds out that the radio is gone, and unanswered questions would keep it from going out.
    pub(super) fn next_question(&self) -> Option<usize> {
        let transmits = self.transmitter.transmitting == Some(true);
        let poll_first = self.cat.failed_reading.is_some() || self.cat.question_failed;
        if self.flex.linked || transmits || poll_first {
            return None;
        }
        let asked = ASKED_BESIDE_POLLS.iter().zip(&self.cat.questions);
        asked.into_iter().position(|(reading, questions)| {
            let tells = questions.told || questions.failed < cat_link::FAILED_QUESTIONS;
            let due = |last: i64| self.now() - last >= cat_link::QUESTION_MS;
            tells && !self.cat.unreadable.contains(reading) && questions.last_ms.is_none_or(due)
        })
    }

    /// A SetAttenuator waits and the radio does not transmit, also not keyed by hand.
    pub(super) fn attenuator_due(&self) -> bool {
        let own_station = self.slice_of(SLICE).own_station.as_ref();
        self.transmitter.transmitting != Some(true)
            && own_station.is_some_and(|s| s.attenuator_request.is_some())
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
            (HamlibExchange::ReadAttenuator, HamlibAnswer::Number(db)) => {
                self.slice(SLICE).actual_attenuator_db = Some(*db);
            }
            (HamlibExchange::ReadPreamp, HamlibAnswer::Number(number)) => {
                self.slice(SLICE).actual_preamp = Some(*number);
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

    /// Some rigs accept the mode but reject a filter width. The fallback uses the same
    /// RIG_PASSBAND_NOCHANGE as WSJT-X's HamlibTransceiver::do_mode, so those rigs still
    /// get the data mode. Its own start time sets the confirmation deadline.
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
    /// value counts as its reading of the period, including a readback.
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
            Ok(HamlibAnswer::Opened(_) | HamlibAnswer::Done | HamlibAnswer::Number(_)) => {
                Err(Fail::NoAnswer)
            }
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
    /// returned, with keying_limits::CLOSING_RELEASE_MAX_MS for its answer.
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

    /// Asks for the radio on one serial port at one rate, with the model's own time for each answer.
    /// The port stays open where it answers.
    async fn ask(&self, rig: &RegisteredRig, port: &str, serial_rate: i64, until: Until) -> Asked {
        self.ask_within(rig, rig.timeout_ms, port, serial_rate, until)
            .await
    }

    /// As `ask`, with this time for each answer. A link that follows has the model's own time.
    async fn ask_within(
        &self,
        rig: &RegisteredRig,
        answer_max_ms: i64,
        port: &str,
        serial_rate: i64,
        until: Until,
    ) -> Asked {
        self.with(|core| {
            core.cat.timeout_ms = answer_max_ms;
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
                        self.with(|core| {
                            core.cat.timeout_ms = rig.timeout_ms;
                            core.take_capabilities(&capabilities);
                        });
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

    /// The serial ports there now; none where they could not be read.
    async fn read_serial_ports(&self) -> Option<Vec<SerialPortEntry>> {
        self.with(|core| core.seams.serial_ports.begin_reading());
        let reading = self.until(|core| core.seams.serial_ports.reading()).await;
        let ports = reading.map(entries).ok();
        self.with(|core| core.serial_ports = ports.clone().unwrap_or_default());
        ports
    }

    /// Searches for the radio the settings name on the serial ports, in the order of PortSearch,
    /// and gives its DialFrequency. `kept_asked`: the kept place was just asked with the model's own
    /// time. The port where the radio answers stays open for the link of an attempt.
    pub(super) async fn search_ports(&self, for_link: bool, kept_asked: bool) -> Option<f64> {
        self.with(|core| core.cat.found = None);
        let ports = self.read_serial_ports().await?;
        let rig = self.with(|core| core.named_rig())?;
        let kept = self.with(|core| core.settings.cat_place.clone());
        let before = self.with(|core| core.cat.searched_ports.replace(ports.clone()));
        let rates = SERIAL_RATES
            .into_iter()
            .filter(|r| (rig.lowest_serial_rate..=rig.highest_serial_rate).contains(r))
            .collect();
        let mut search = PortSearch::new(ports, before.as_deref(), kept, rates, kept_asked);
        while let Some(Question { port, rate, asks }) = search.next_question() {
            if self.with(|core| core.closing()) || !self.port_is_free().await {
                return None;
            }
            let answer_max_ms = match asks {
                Asks::KeptAgain => rig.timeout_ms / port_search::KEPT_AGAIN_DIVISOR,
                Asks::Kept | Asks::Other => rig.timeout_ms,
            };
            let asked = self.ask_within(&rig, answer_max_ms, &port.name, rate, OTHER);
            match asked.await {
                Asked::NotHere => {}
                Asked::PortFails => {
                    // The kept place is asked again anyway, so its port is not waited for here.
                    if asks != Asks::KeptAgain && search.port_failed(port, rate) {
                        let waited = self.wait(port_search::REOPEN_MS, By::Nothing).await;
                        waited.ok()?;
                    }
                }
                Asked::Nowhere => return None,
                Asked::Answers { dial_hz } => {
                    self.with(|core| {
                        let place = cat_place(&port, rate);
                        core.cat.found = Some(place.clone());
                        core.answered_at(place);
                    });
                    if !for_link {
                        let asked = self.now();
                        let over = move |core: &Core| {
                            !core.ending && core.now() >= asked + link_times::CONNECT_MAX_MS
                        };
                        self.close_port(over).await;
                    }
                    return Some(dial_hz);
                }
            }
            if self.with(|core| core.closing()) {
                return None;
            }
            // One question can take seconds, and a search of every port minutes: a port that comes
            // meanwhile is most likely the radio's. A reading takes some two seconds itself: a second
            // one between two questions to the kept place would find the radio there too late.
            if asks == Asks::Other {
                if let Some(ports) = self.read_serial_ports().await {
                    search.ports_now(ports);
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
            let ports = self.read_serial_ports().await.unwrap_or_default();
            if let Some(port) = kept_port(&ports, &kept) {
                let rate = kept.serial_rate;
                match self.ask(&rig, &port.name, rate, until).await {
                    Asked::Answers { dial_hz } => {
                        self.with(|core| core.answered_at(cat_place(port, rate)));
                        return self.cat_linked(dial_hz);
                    }
                    // The radio itself was not asked: the search opens the port again.
                    Asked::PortFails => {}
                    Asked::NotHere | Asked::Nowhere => kept_asked = true,
                }
            }
        }
        if after_search || self.with(|core| core.closing()) {
            return false;
        }
        let found = self.search_ports(true, kept_asked).await;
        self.with(|core| core.failed_at_ms = core.now());
        let Some(dial_hz) = found else {
            *searched = true;
            return false;
        };
        self.with(|core| {
            let radio = core.settings.radio.clone();
            core.search_ended(radio);
        });
        self.cat_linked(dial_hz)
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
                    core.cat.question_failed = false;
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

    /// Asks for a value of ASKED_BESIDE_POLLS. An answer that is missing, refused or not understood counts for
    /// this question alone and not in the link's row ('CL-008-06').
    pub(super) async fn ask_beside_polls(&self, place: usize) -> Result<(), Stop> {
        let reading = ASKED_BESIDE_POLLS[place].clone();
        let begun = self.now();
        let answer = self.exchange(reading.clone(), OTHER).await;
        self.with(|core| {
            if core.closing() {
                return Err(Stop::Closing);
            }
            let questions = &mut core.cat.questions[place];
            questions.last_ms = Some(begun);
            match answer {
                Ok(HamlibAnswer::Number(_)) => questions.told = true,
                Err(Fail::Gone) => return Err(Stop::Lost),
                Err(Fail::Unavailable) => core.cat.unreadable.push(reading),
                Ok(_) | Err(Fail::Refused | Fail::Mismatch | Fail::NoAnswer) => {
                    questions.failed += 1;
                    core.cat.question_failed = true;
                }
            }
            Ok(())
        })
    }

    /// Carries out the SetAttenuator that waits ('CL-008-23'). One that a key, a release or the end
    /// of the link stops waits again: the radio may not have it yet, and asking anew does no harm.
    pub(super) async fn switch_attenuator(&self) -> Result<(), Stop> {
        let taken = self.with(|core| {
            let own_station = core.slice(SLICE).own_station.as_mut()?;
            let asked = own_station.attenuator_request.take()?;
            let step = core.cat.smallest_attenuator_db;
            Some((asked, if asked.on { step } else { Some(0) }))
        });
        let Some((asked, db)) = taken else {
            return Ok(());
        };
        let end = match db {
            Some(db) => self.set_attenuator_to(db).await,
            None => Err(Stop::NotSet),
        };
        self.with(|core| {
            let own_station = core.slice(SLICE).own_station.as_mut();
            // What came of a request that a later one has replaced counts for nothing.
            let Some(own_station) = own_station.filter(|s| s.attenuator_request.is_none()) else {
                return;
            };
            match end {
                Ok(()) => {}
                Err(Stop::NotSet) => {
                    own_station.attenuator_refusal = Some(AttenuatorRefusal::NotTaken)
                }
                Err(_) => own_station.attenuator_request = Some(asked),
            }
        });
        end
    }

    /// Sets the attenuator where it differs and reads it back. Unlike another set command, one
    /// without an answer leaves the link: a press at the attenuator must not cost a QSO
    /// ('CL-008-06').
    async fn set_attenuator_to(&self, db: i64) -> Result<(), Stop> {
        let has = self.read_attenuator().await?;
        if has == Ok(db) {
            return Ok(());
        }
        self.goes_on(By::Key).await?;
        let begun = self.now();
        let set = self.command(HamlibExchange::SetAttenuator(db), OTHER).await;
        match self.judged(By::Nothing, set)? {
            Ok(()) => {}
            Err(Fail::Gone) => return Err(Stop::Lost),
            Err(fail) => {
                self.with(|core| core.cat.question_failed |= fail == Fail::NoAnswer);
                return Err(Stop::NotSet);
            }
        }
        // One that cannot be read counts as set once the radio has taken it ('CL-044-09').
        if has == Err(Fail::Unavailable) {
            return Ok(());
        }
        loop {
            self.goes_on(By::Key).await?;
            if self.read_attenuator().await? == Ok(db) {
                return Ok(());
            }
            let Some(wait) = again(self.now(), begun) else {
                return Err(Stop::NotSet);
            };
            self.wait(wait, By::Key).await?;
        }
    }

    /// Reads the attenuator for a request. An answer that is missing holds the questions back, as
    /// that to a question does (next_question).
    async fn read_attenuator(&self) -> Result<Result<i64, Fail>, Stop> {
        let reading = HamlibExchange::ReadAttenuator;
        if self.with(|core| core.cat.unreadable.contains(&reading)) {
            return Ok(Err(Fail::Unavailable));
        }
        let answer = self.exchange(reading.clone(), OTHER).await;
        match self.judged(By::Nothing, answer)? {
            Ok(HamlibAnswer::Number(db)) => Ok(Ok(db)),
            Ok(_) => Ok(Err(Fail::NoAnswer)),
            Err(Fail::Gone) => Err(Stop::Lost),
            Err(fail) => {
                self.with(|core| match fail {
                    Fail::Unavailable => core.cat.unreadable.push(reading),
                    _ => core.cat.question_failed = true,
                });
                Ok(Err(fail))
            }
        }
    }

    /// Waits until the radio takes the next command of a step, unless something stops the step.
    async fn goes_on(&self, by: By) -> Result<(), Stop> {
        self.radio_free().await?;
        self.with(|core| stopped(core, by)).map_or(Ok(()), Err)
    }

    /// Retrying a missed read can save a link without repeating the write. A shift before
    /// PTT needs a definite answer now, so it gets no such retry.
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
            // What fell due while Hamlib's call ran on goes out before the new reading.
            self.goes_on(by).await?;
        }
    }

    /// Reads for a check the DialFrequency and the RadioMode, and the others where they are kept.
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

    /// Returns true if the radio took a setting ('CL-044-09').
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
                // Give a slow radio the rest of the confirmation window.
                let left = begun + keying_limits::SWITCH_MAX_MS - self.now();
                self.wait(left, by).await?;
                return Err(Stop::NotSet);
            };
            self.wait(wait, by).await?;
        }
    }

    /// Sets the RadioMode and then the DialFrequency of the slice. When one of them was set, both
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
        // A missing answer need not mean the dial stayed put. Remember the old frequency
        // before the write so even a cancelled or failed key can undo the shift.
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

/// A setting that is unavailable counts as rejected for the DialFrequency, split on and the shift
/// before a key; any other is then not kept.
fn must_be_set(kept: Kept, desired: Value) -> bool {
    match kept {
        Kept::Dial | Kept::SecondVfo => true,
        Kept::Split => desired == Value::Switch(true),
        Kept::RadioMode | Kept::Vox | Kept::Power => false,
    }
}

/// Which place a question of a search goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// The kept place, with the model's own time for each answer.
    Kept,
    /// The kept place again, with a shorter time: the radio may be switched on at any moment.
    KeptAgain,
    Other,
}

struct Question {
    port: SerialPortEntry,
    rate: i64,
    asks: Asks,
}

/// What a search still asks: each serial port at each rate. The kept place comes first, then the
/// ports that were not there when the search before began, then the others. A port that comes during
/// the search goes before all that are left, also one that was asked before it went. While the kept
/// port is there, the kept place is asked again after its first question and after each question to
/// another place, also after the last ('CL-044-15').
struct PortSearch {
    /// The serial ports there at the last reading.
    ports: Vec<SerialPortEntry>,
    kept: Option<CatPlace>,
    rates: Vec<i64>,
    /// The questions with the model's own time that are left.
    next: VecDeque<(SerialPortEntry, i64)>,
    /// The next question goes to the kept place, where its port is there.
    kept_due: bool,
    /// The names of the kept port and of the new ones, once for each time one is opened again after
    /// its opening failed.
    reopenings: Vec<String>,
}

impl PortSearch {
    fn new(
        ports: Vec<SerialPortEntry>,
        before: Option<&[SerialPortEntry]>,
        kept: Option<CatPlace>,
        rates: Vec<i64>,
        kept_asked: bool,
    ) -> Self {
        let mut search = PortSearch {
            ports,
            kept,
            rates,
            next: VecDeque::new(),
            kept_due: true,
            reopenings: Vec::new(),
        };
        // In the first search of a run no port is new.
        let (old, new): (Vec<_>, Vec<_>) = search
            .ports
            .iter()
            .cloned()
            .partition(|port| before.is_none_or(|before| before.contains(port)));
        search.next = search.questions(old).into();
        search.ask_next(new);
        if let Some(kept) = search.kept_place() {
            search.next.retain(|question| *question != kept);
            if !kept_asked {
                search.reopens(&kept.0.name);
                search.next.push_front(kept);
            }
        }
        search
    }

    fn next_question(&mut self) -> Option<Question> {
        if std::mem::take(&mut self.kept_due) {
            if let Some(kept) = self.kept_place() {
                let asks = match self.next.iter().position(|question| *question == kept) {
                    Some(at) => {
                        self.next.remove(at);
                        self.kept_due = true;
                        Asks::Kept
                    }
                    None => Asks::KeptAgain,
                };
                let (port, rate) = kept;
                return Some(Question { port, rate, asks });
            }
        }
        let (port, rate) = self.next.pop_front()?;
        self.kept_due = true;
        let asks = Asks::Other;
        Some(Question { port, rate, asks })
    }

    /// The kept port as it is there now, with its rate.
    fn kept_place(&self) -> Option<(SerialPortEntry, i64)> {
        let kept = self.kept.as_ref()?;
        Some((kept_port(&self.ports, kept)?.clone(), kept.serial_rate))
    }

    /// These ports, each at every rate.
    fn questions(&self, ports: Vec<SerialPortEntry>) -> Vec<(SerialPortEntry, i64)> {
        let at_rates = |port: SerialPortEntry| self.rates.iter().map(move |r| (port.clone(), *r));
        ports.into_iter().flat_map(at_rates).collect()
    }

    /// Asks these ports before all that are left, the kept port first.
    fn ask_next(&mut self, new: Vec<SerialPortEntry>) {
        for port in &new {
            self.reopens(&port.name);
        }
        let kept = self.kept_place().map(|(port, _)| port);
        let mut questions = self.questions(new);
        questions.sort_by_key(|(port, _)| Some(port) != kept.as_ref());
        for question in questions.into_iter().rev() {
            self.next.push_front(question);
        }
    }

    fn reopens(&mut self, name: &str) {
        self.reopenings.retain(|n| n != name);
        let again = port_search::OPENINGS_MAX - 1;
        self.reopenings
            .extend(std::iter::repeat_n(name.to_owned(), again));
    }

    /// The port could not be opened or failed: true where it is to be opened again after a wait,
    /// else nothing more of it is asked.
    fn port_failed(&mut self, port: SerialPortEntry, rate: i64) -> bool {
        let again = self.reopenings.iter().position(|n| *n == port.name);
        match again {
            Some(at) => {
                self.reopenings.remove(at);
                self.next.push_front((port, rate));
            }
            None => self.next.retain(|(p, _)| p.name != port.name),
        }
        again.is_some()
    }

    /// A new reading: a port that went is asked no more, and one that came is asked next.
    fn ports_now(&mut self, ports: Vec<SerialPortEntry>) {
        self.next.retain(|(port, _)| ports.contains(port));
        let before = std::mem::replace(&mut self.ports, ports);
        let new = self.ports.iter().filter(|p| !before.contains(p));
        let new = new.cloned().collect();
        self.ask_next(new);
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

//! The course of the radio link ('CL-008-04'): the search, the attempts with their waits, the link
//! and its close. It is one procedure that waits for the radio at many places, so it is written as
//! a future. Each `run` of the radio controller polls it once; nothing else wakes it.
//!
//! The state is borrowed only between two waits, never across one.

use std::cell::RefCell;
use std::future::{poll_fn, Future};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use wsjt_rust_settings::{SplitOperation, StationLetter};

use crate::core::{index, Core, Fault, Life, LinkPart, Port, LETTERS};
use crate::flex_session::{FlexCommandFailure, SessionEnd};
use crate::hamlib::{ExchangeFailure, HamlibExchange};
use crate::limits::{keying_limits, link_times};
use crate::values::{RadioAbility, RadioMode};

mod cat;
mod flex;
mod linked;

/// A value a twin keeps on the radio, in the order of RadioValue, and the second VFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kept {
    RadioMode,
    Dial,
    Split,
    Vox,
    Power,
    SecondVfo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Value {
    RadioMode(RadioMode),
    Hz(f64),
    Switch(bool),
    Percent(i64),
}

impl Value {
    /// The same value; a frequency to the nearest Hz, in which the working frequencies are given.
    fn is(self, other: Value) -> bool {
        match (self, other) {
            (Value::Hz(a), Value::Hz(b)) => (a - b).abs() < 0.5,
            (a, b) => a == b,
        }
    }
}

/// How a command to the radio or a reading failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fail {
    /// The radio or Hamlib refused it.
    Refused,
    /// No way to ask for it or to set it: nothing went to the radio.
    Unavailable,
    /// The radio did not come to the value asked.
    Mismatch,
    /// No answer, or one that was not understood.
    NoAnswer,
    /// The serial port has failed, or the session has ended.
    Gone,
}

impl From<ExchangeFailure> for Fail {
    fn from(failure: ExchangeFailure) -> Self {
        match failure {
            ExchangeFailure::Rejected => Fail::Refused,
            ExchangeFailure::Unavailable => Fail::Unavailable,
            ExchangeFailure::Protocol | ExchangeFailure::Timeout => Fail::NoAnswer,
            ExchangeFailure::PortFailed => Fail::Gone,
        }
    }
}

impl From<FlexCommandFailure> for Fail {
    fn from(failure: FlexCommandFailure) -> Self {
        match failure {
            FlexCommandFailure::Rejected => Fail::Refused,
            FlexCommandFailure::ReadbackMismatch => Fail::Mismatch,
            FlexCommandFailure::Timeout => Fail::NoAnswer,
        }
    }
}

/// Why a step on the link does not go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// The link is to be closed: what was in work counts for nothing.
    Closing,
    /// The link is missing.
    Lost,
    /// Something that goes before it is due.
    Interrupted,
    /// The radio refuses the value or shows another one.
    NotSet,
    /// A reading of a poll failed and the link stays: the next poll makes it anew.
    ReadingFailed,
}

/// What interrupts a step, besides the closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Nothing,
    /// A release that is due.
    Release,
    /// A key that is due, too.
    Key,
    /// The end of the Tune check, too.
    Check,
    /// The end of this approval, too.
    Approval(u64),
}

/// The latest end of an exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// So long after it has begun.
    Within(i64),
    /// This passed time.
    At(i64),
    /// keying_limits::CLOSING_RELEASE_MAX_MS for the command and for each answer.
    Closing,
}

/// The bound of an exchange without a narrower deadline.
const OTHER: Until = Until::Within(link_times::CONNECT_MAX_MS);

/// How a search has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Searched {
    Done,
    /// The link is to be closed, or the settings have changed.
    Stopped,
}

/// The procedure's own view of the radio controller.
pub(crate) struct Link {
    core: Rc<RefCell<Core>>,
}

/// The procedure under way.
pub(crate) struct LinkCourse(Pin<Box<dyn Future<Output = ()>>>);

impl LinkCourse {
    pub(crate) fn new(core: Rc<RefCell<Core>>) -> Self {
        LinkCourse(Box::pin(Link { core }.course()))
    }

    /// Takes it on as far as it goes now.
    pub(crate) fn run(&mut self) {
        // It never ends: it waits for nothing more once the shack's end has closed the link.
        let _: Poll<()> = self
            .0
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
    }
}

impl Link {
    fn with<T>(&self, f: impl FnOnce(&mut Core) -> T) -> T {
        f(&mut self.core.borrow_mut())
    }

    fn now(&self) -> i64 {
        self.core.borrow().now()
    }

    /// Waits until `f` gives something. Each look first takes in what a FlexRadio has reported.
    async fn until<T>(&self, mut f: impl FnMut(&mut Core) -> Option<T>) -> T {
        poll_fn(|_| {
            let core = &mut self.core.borrow_mut();
            core.take_flex_reports();
            match f(core) {
                Some(value) => Poll::Ready(value),
                None => Poll::Pending,
            }
        })
        .await
    }

    async fn next_run(&self) {
        let mut again = false;
        self.until(|_| std::mem::replace(&mut again, true).then_some(()))
            .await;
    }

    /// Waits so long, unless something stops the step before.
    async fn wait(&self, ms: i64, by: By) -> Result<(), Stop> {
        let end = self.now() + ms;
        self.until(|core| match stopped(core, by) {
            Some(stop) => Some(Err(stop)),
            None => (core.now() >= end).then_some(Ok(())),
        })
        .await
    }

    /// What a step does after an answer. One that did not come, and a link that is gone, go before
    /// an interruption.
    fn judged<T>(&self, by: By, result: Result<T, Fail>) -> Result<Result<T, Fail>, Stop> {
        let stop = self.with(|core| stopped(core, by));
        match (stop, &result) {
            (Some(Stop::Closing), _) => Err(Stop::Closing),
            (_, Err(Fail::NoAnswer | Fail::Gone)) | (None, _) => Ok(result),
            (Some(stop), _) => Err(stop),
        }
    }

    async fn course(self) {
        loop {
            self.until_closed(|core| {
                core.life = Life::Idle;
                (core.ending || core.relink).then_some(())
            })
            .await;
            if self.with(|core| core.ending) {
                self.ends().await;
            }
            self.with(|core| {
                core.relink = false;
                core.failures = 0;
                core.retry_after_ms = None;
                core.life = Life::Searching;
            });
            if self.search().await == Searched::Stopped || self.with(|core| core.no_radio()) {
                continue;
            }
            self.attempts().await;
        }
    }

    /// Nothing follows but the close of what is still open, for as long as it takes.
    async fn ends(&self) {
        if self.with(|core| core.flex.open) {
            self.close_flex(|_| false).await;
        }
        // A link whose close had not ended still owes its release.
        let owed = self.with(|core| {
            core.transmitter.unconfirmed
                && core.cat.port == Port::Open
                && !core.cat.gone
                && core.can(RadioAbility::KeyOverLink)
        });
        if owed && !self.with(|core| core.flex.linked) {
            let _ = self.send_release().await;
        }
        self.close_port(|_| false).await;
        self.with(|core| core.link_closed = true);
        self.until(|_| None::<()>).await;
    }

    async fn search(&self) -> Searched {
        if self.with(|core| core.on_cat_by_settings()) {
            let found = self.search_ports(false, false).await;
            if self.with(|core| core.closing()) {
                return Searched::Stopped;
            }
            self.with(|core| {
                let place = found.as_ref().map(|at| at.place.clone());
                let radio = core.settings.radio.clone().filter(|_| found.is_some());
                core.search_ended(radio, place);
            });
        } else {
            let found = self.search_flex().await;
            if self.with(|core| core.closing()) {
                return Searched::Stopped;
            }
            self.with(|core| core.search_ended(found, None));
        }
        Searched::Done
    }

    /// One attempt after the other, until the settings change or the shack ends.
    async fn attempts(&self) {
        let mut after_search = true;
        while !self.with(|core| core.closing()) {
            self.with(Core::attempt_begins);
            let linked = if self.with(|core| core.on_cat()) {
                // The attempt that follows a search makes none.
                self.attempt_cat(&mut after_search).await
            } else {
                after_search = false;
                self.attempt_flex().await
            };
            if linked {
                let missing = self.linked().await == Stop::Lost;
                self.close_link(missing).await;
            } else {
                self.with(|core| {
                    core.link_closed = core.cat.port == Port::Closed && !core.flex.open;
                    if !core.closing() {
                        core.wait_begins(core.failed_at_ms);
                        core.attempt_failed();
                    }
                });
            }
            self.retry_is_due().await;
        }
    }

    /// Waits until `f` gives something. Meanwhile a Close still owed goes out as soon as the call
    /// of Hamlib before it has returned, and not only with the next attempt ('CL-008-06').
    async fn until_closed<T>(&self, mut f: impl FnMut(&mut Core) -> Option<T>) -> T {
        loop {
            let given = self
                .until(|core| {
                    if core.cat.port == Port::CloseCalled && core.seams.hamlib.ready() {
                        core.cat.port = Port::Closed;
                        core.link_closed = true;
                    }
                    match f(core) {
                        Some(value) => Some(Some(value)),
                        None => (core.cat.port == Port::Open && core.seams.hamlib.ready())
                            .then_some(None),
                    }
                })
                .await;
            if let Some(value) = given {
                return value;
            }
            // It waits for the Close's own end and not for its call.
            if self.close_port(|_| true).await {
                self.with(|core| core.link_closed = true);
            }
        }
    }

    async fn retry_is_due(&self) {
        self.until_closed(|core| {
            let session_error = core.flex.ended.is_some_and(cannot_be_cured)
                && core.transmitter.link_errors[LinkPart::Session as usize].is_some();
            if session_error {
                core.retry_after_ms = None;
            }
            let wait = core.retry_after_ms.unwrap_or(i64::MAX / 2);
            let due = core.now() >= core.failed_at_ms + wait;
            (core.closing() || core.attempt_now || due).then_some(())
        })
        .await;
    }

    /// The session or the attempt on a FlexRadio has ended by itself.
    fn session_ended(&self) {
        self.with(|core| {
            if core.flex.ended.is_some_and(cannot_be_cured) {
                core.fault_begins(Fault::LinkError(LinkPart::Session));
            }
        });
    }

    /// Closes the link: the release first, where one is due, then a shifted dial and the slices,
    /// then the link itself ('CL-008-09').
    /// WSJT-X ignores a release that fails at the close of its rig. Here it is shown, since the
    /// radio may still be on the air.
    async fn close_link(&self, missing: bool) {
        let asked = self.now();
        let none_is_due = self.with(|core| {
            if missing {
                core.wait_begins(asked);
                core.attempt_failed();
            } else {
                core.life = Life::Idle;
            }
            core.follow_approval();
            core.settle();
            let transmitter = &mut core.transmitter;
            transmitter.meter_reading = None;
            !core.can(RadioAbility::KeyOverLink)
                || !(core.transmitter.may_be_keyed
                    || core.transmitter.unconfirmed
                    || core.transmitter.release_wanted)
        });
        if missing && !self.on_cat() {
            self.session_ended();
        }
        // At the shack's end the shack's own bound counts and not this one.
        let over =
            move |core: &Core| !core.ending && core.now() >= asked + link_times::CONNECT_MAX_MS;

        let taken =
            none_is_due || (self.radio_ready(over).await && self.send_release().await.is_ok());
        // Moving the dial before the radio takes the release could move a live signal.
        // After a lost link the next connection has to establish the dial from scratch.
        if taken && !missing {
            let shifted = self.with(|core| core.transmitter.shifted);
            if let Some((letter, before)) = shifted {
                if self.radio_ready(over).await {
                    self.set_dial_in_closing(letter, before).await;
                }
            }
        }
        if !missing {
            self.close_slices(over).await;
        }
        let closed = if self.on_cat() {
            self.close_port(over).await
        } else {
            self.close_flex(over).await
        };

        self.with(|core| {
            core.link_closed = closed;
            core.transmitter.may_be_keyed = false;
            core.transmitter.release_wanted = false;
            core.transmitter.shifted = None;
            core.transmitter.unconfirmed = !taken;
            if !missing {
                for letter in LETTERS {
                    core.slice_closed(letter);
                }
                core.current_slice = None;
            }
            if !closed {
                for slice in &mut core.slices {
                    slice.live = false;
                }
            }
            // A running shack can demand a Tune check before the next transmission.
            if !taken && !core.ending {
                core.key_fails();
            }
            core.settle();
        });
    }

    fn on_cat(&self) -> bool {
        self.with(|core| !core.flex.linked)
    }

    /// Waits until the radio takes the next command; false where it is gone or `over` applies.
    async fn radio_ready(&self, over: impl Fn(&Core) -> bool) -> bool {
        self.until(|core| {
            if core.radio_gone() || over(core) {
                Some(false)
            } else {
                core.radio_ready().then_some(true)
            }
        })
        .await
    }

    async fn send_key(&self, until: Until) -> Result<(), Fail> {
        if self.on_cat() {
            // WSJT-X's HamlibTransceiver::do_ptt follows the selected audio source.
            // Here the station feeds the data input, so keying the microphone would send
            // room sound instead of the station's signal.
            let data_input = self.with(|core| core.cat.ptt_mic_and_data);
            self.command(HamlibExchange::Key { data_input }, until)
                .await
        } else {
            self.flex_key(until).await
        }
    }

    /// The release before the close of the link.
    async fn send_release(&self) -> Result<(), Fail> {
        self.release_command(Until::Closing).await
    }

    async fn release_command(&self, until: Until) -> Result<(), Fail> {
        if self.on_cat() {
            self.command(HamlibExchange::Release, until).await
        } else {
            self.flex_release(until).await
        }
    }

    /// Asks whether the radio transmits; the report is taken in.
    async fn ask_transmitting(&self, until: Until) -> Result<bool, Fail> {
        if self.on_cat() {
            let answer = self.read(HamlibExchange::ReadTransmitting, until).await?;
            let Value::Switch(transmitting) = answer else {
                return Err(Fail::NoAnswer);
            };
            Ok(transmitting)
        } else {
            self.flex_transmitting(until).await
        }
    }
}

fn cannot_be_cured(end: SessionEnd) -> bool {
    matches!(end, SessionEnd::IncompatibleApi | SessionEnd::ProtocolError)
}

fn stopped(core: &Core, by: By) -> Option<Stop> {
    if core.closing() {
        return Some(Stop::Closing);
    }
    let transmitter = &core.transmitter;
    let approval = transmitter.approval.as_ref().map(|a| a.number);
    let interrupted = match by {
        By::Nothing => false,
        By::Release => transmitter.release_wanted,
        By::Key => transmitter.release_wanted || transmitter.key_due(),
        By::Check => transmitter.release_wanted || transmitter.check.is_none(),
        By::Approval(number) => transmitter.release_wanted || approval != Some(number),
    };
    interrupted.then_some(Stop::Interrupted)
}

impl Core {
    fn on_cat_by_settings(&self) -> bool {
        self.settings.radio.is_some() && self.on_cat()
    }

    fn radio_gone(&self) -> bool {
        self.cat.gone || (self.flex.linked && self.flex.ended.is_some())
    }

    /// The radio takes a command now.
    fn radio_ready(&self) -> bool {
        if self.flex.linked {
            !self.flex.busy
        } else {
            self.seams.hamlib.ready()
        }
    }

    /// The desired value of what a twin keeps; none where it keeps none: there is no desired
    /// one, or the radio cannot be set so and it is no fault ('CL-044-10').
    fn desired(&self, kept: Kept, letter: StationLetter) -> Option<Value> {
        if self.cat.unsettable.contains(&kept) {
            return None;
        }
        let slice = &self.slices[index(letter)];
        match kept {
            Kept::RadioMode => (self.flex.linked || self.can(RadioAbility::DataRadioMode))
                .then_some(Value::RadioMode(crate::core::DESIRED_RADIO_MODE)),
            Kept::Dial => slice.desired_dial_hz().map(Value::Hz),
            Kept::Split => {
                let on = self.settings.split == SplitOperation::Rig;
                let keeps = !self.flex.linked && (on || self.can(RadioAbility::Split));
                keeps.then_some(Value::Switch(on))
            }
            Kept::Vox => (!self.flex.linked).then_some(Value::Switch(false)),
            Kept::Power => {
                let band = self.current_slice.and_then(|l| self.slice_of(l).band());
                let keeps = !self.flex.linked && self.can(RadioAbility::SetPower);
                let band = band.filter(|_| keeps);
                band.map(|band| Value::Percent(self.levels.power_pct(band)))
            }
            Kept::SecondVfo => None,
        }
    }

    /// What the radio last reported of it.
    fn actual(&self, kept: Kept, letter: StationLetter) -> Option<Value> {
        let slice = &self.slices[index(letter)];
        match kept {
            Kept::RadioMode => slice.actual_radio_mode.map(Value::RadioMode),
            Kept::Dial => slice.actual_dial_hz.map(Value::Hz),
            Kept::Split => slice.actual_split.map(Value::Switch),
            Kept::Vox => self.transmitter.actual_vox.map(Value::Switch),
            Kept::Power => self.transmitter.actual_power_pct.map(Value::Percent),
            Kept::SecondVfo => None,
        }
    }

    /// The fault of the twin that keeps it lasts.
    fn fault_of(&self, kept: Kept, letter: StationLetter) -> bool {
        match kept {
            Kept::Vox | Kept::Power => self.transmitter.value_not_set_back.is_some(),
            _ => self.slices[index(letter)].fault.is_some(),
        }
    }

    /// It is to be set: the radio reported another value or, where it cannot be asked, has not
    /// taken this one on this link.
    fn differs(&self, kept: Kept, letter: StationLetter) -> bool {
        let Some(desired) = self.desired(kept, letter) else {
            return false;
        };
        let has = if self.is_unreadable(kept) {
            let taken = self.cat.taken.iter().find(|(k, _)| *k == kept);
            taken.map(|(_, value)| *value)
        } else {
            self.actual(kept, letter)
        };
        !has.is_some_and(|has| has.is(desired))
    }

    /// WSJT-X takes over what is changed at the radio. Here it is set back, since automatic
    /// operation needs the dial, split and power it has chosen. VOX is kept off, since room sound
    /// could key the radio.
    /// A change of mode can move the dial, so one correction covers both values.
    fn next_setting(&self) -> Option<(Kept, StationLetter)> {
        if self.transmitter.transmitting == Some(true) {
            return None;
        }
        let due = |kept: Kept, letter: StationLetter| {
            self.differs(kept, letter) && !self.fault_of(kept, letter)
        };
        for letter in self.attached() {
            if due(Kept::RadioMode, letter) || due(Kept::Dial, letter) {
                return Some((Kept::Dial, letter));
            }
            if due(Kept::Split, letter) {
                return Some((Kept::Split, letter));
            }
        }
        let letter = self.current_slice.unwrap_or(StationLetter::A);
        [Kept::Vox, Kept::Power]
            .into_iter()
            .find(|kept| due(*kept, letter))
            .map(|kept| (kept, letter))
    }
}

/// The wait to the next reading of a switch or a readback; none once its bound has passed.
fn again(now: i64, begun: i64) -> Option<i64> {
    let wait = keying_limits::SWITCH_SETTLE_MS;
    (now + wait < begun + keying_limits::SWITCH_MAX_MS).then_some(wait)
}

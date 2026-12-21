//! What the radio controller does while the link is there: one thing after the other, the most
//! urgent first.

use wstx_settings::{SplitOperation, StationLetter};

use super::{again, By, Fail, Kept, Link, Stop, Until, OTHER};
use crate::core::{Core, Fault};
use crate::limits::{keying_limits, link_times, tx_level};
use crate::transmitter::{MeterReading, ReadingOf};
use crate::values::RadioAbility;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Release,
    SetShiftBack,
    /// The first reading whether the radio transmits, the first poll, and what it finds set back.
    FirstPoll,
    Set(Kept, StationLetter),
    Key(u64),
    Meters,
    Check,
    Slices,
    Poll,
}

impl Core {
    fn next_job(&self) -> Option<Job> {
        let transmitter = &self.transmitter;
        let can_key = self.can(RadioAbility::KeyOverLink);
        let without_approval = transmitter.may_be_keyed && transmitter.approval.is_none();
        let checks = transmitter.check.as_ref().is_some_and(|c| c.link_checked);
        if can_key && (transmitter.release_wanted || without_approval) {
            // The release of a check that is due serves every release that waits; a shifted dial
            // is set back before the check reads anything.
            let served = checks && transmitter.shifted.is_none();
            return Some(if served { Job::Check } else { Job::Release });
        }
        if transmitter.may_be_keyed {
            return self.meter_reading_due().then_some(Job::Meters);
        }
        let poll_due = self.now() >= self.next_poll_ms;
        if transmitter.shifted.is_some() {
            return Some(Job::SetShiftBack);
        }
        if !self.first_poll_done {
            return poll_due.then_some(Job::FirstPoll);
        }
        if let Some((kept, letter)) = self.next_setting() {
            return Some(Job::Set(kept, letter));
        }
        if let Some(approval) = transmitter.approval.as_ref().filter(|a| !a.keyed) {
            return Some(Job::Key(approval.number));
        }
        if checks {
            return Some(Job::Check);
        }
        if self.slices_to_keep() {
            return Some(Job::Slices);
        }
        poll_due.then_some(Job::Poll)
    }
}

impl Link {
    /// Keeps the link until it is to be closed or goes missing.
    pub(super) async fn linked(&self) -> Stop {
        self.with(Core::link_there);
        loop {
            let since = self.now();
            let waits =
                |core: &Core| core.closing() || core.now() >= since + link_times::CONNECT_MAX_MS;
            if !self.radio_ready(waits).await {
                let closing = self.with(|core| core.closing());
                return if closing { Stop::Closing } else { Stop::Lost };
            }
            if self.with(|core| core.closing()) {
                return Stop::Closing;
            }
            self.with(Core::settle);
            let job = self.with(|core| core.next_job());
            let end = match job {
                None => Ok(()),
                Some(Job::Release) => self.release().await,
                Some(Job::SetShiftBack) => self.set_shift_back().await,
                Some(Job::FirstPoll) => self.first_poll().await,
                Some(Job::Set(kept, letter)) => self.set_back(kept, letter, By::Release).await,
                Some(Job::Key(number)) => self.key(number).await,
                Some(Job::Meters) => self.read_meters().await,
                Some(Job::Check) => self.check().await,
                Some(Job::Slices) => self.keep_slices().await,
                Some(Job::Poll) => self.poll(By::Key).await,
            };
            if let Err(stop @ (Stop::Closing | Stop::Lost)) = end {
                return stop;
            }
            self.next_run().await;
        }
    }

    // The key and the release.

    /// Reads whether the radio transmits until it reports `on`; false where it does not in time.
    async fn confirm(&self, on: bool, begun: i64, by: By) -> Result<bool, Stop> {
        let mut wait = keying_limits::SWITCH_SETTLE_MS;
        loop {
            if self.with(|core| core.transmitting_unreadable()) {
                return Ok(true);
            }
            self.wait(wait, by).await?;
            let until = Until::At(begun + keying_limits::SWITCH_MAX_MS);
            match self.judged(by, self.ask_transmitting(until).await)? {
                Ok(transmitting) if transmitting == on => return Ok(true),
                Ok(_) => {}
                Err(Fail::Unavailable) => return Ok(true),
                Err(_) => return Err(Stop::Lost),
            }
            match again(self.now(), begun) {
                Some(next) => wait = next,
                None => {
                    let left = begun + keying_limits::SWITCH_MAX_MS - self.now();
                    self.wait(left, by).await?;
                    return Ok(false);
                }
            }
        }
    }

    /// Releases the radio and confirms it. A release not confirmed is the fault keyNotConfirmed.
    async fn release(&self) -> Result<(), Stop> {
        self.with(|core| {
            core.transmitter.release_wanted = false;
            core.transmitter.release_in_work = true;
        });
        let begun = self.now();
        let sent = self
            .release_command(Until::At(begun + keying_limits::SWITCH_MAX_MS))
            .await;
        let confirmed = match self.judged(By::Nothing, sent) {
            Err(stop) => Err(stop),
            Ok(Ok(())) => self.confirm(false, begun, By::Nothing).await,
            Ok(Err(Fail::Refused | Fail::Unavailable | Fail::Mismatch)) => Ok(false),
            Ok(Err(Fail::NoAnswer | Fail::Gone)) => Err(Stop::Lost),
        };
        self.with(|core| {
            core.transmitter.release_in_work = false;
            match confirmed {
                Ok(true) => {
                    core.transmitter.released();
                    Ok(())
                }
                Err(Stop::Closing) => {
                    // The one before the close goes out all the same.
                    core.transmitter.unconfirmed = true;
                    Err(Stop::Closing)
                }
                Ok(false) | Err(_) => {
                    core.transmitter.unconfirmed = true;
                    core.transmitter.release_wanted = true;
                    core.key_fails();
                    Err(confirmed.err().unwrap_or(Stop::NotSet))
                }
            }
        })
    }

    async fn key(&self, number: u64) -> Result<(), Stop> {
        let by = By::Approval(number);
        let end = match self.prepare_key(by).await {
            Ok(()) => self.key_command(by).await,
            Err(stop) => Err(stop),
        };
        self.with(|core| {
            let approval = core.transmitter.approval.as_mut();
            let approval = approval.filter(|a| a.number == number);
            match (end, approval) {
                (Ok(()), Some(approval)) => {
                    approval.keyed = true;
                    core.audio_keyed();
                }
                // One whose approval has ended does not itself count as not confirmed.
                (Err(Stop::NotSet | Stop::Lost), Some(_)) => core.key_fails(),
                _ => {}
            }
        });
        end
    }

    async fn key_command(&self, by: By) -> Result<(), Stop> {
        let begun = self.now();
        self.with(|core| core.transmitter.may_be_keyed = true);
        let sent = self
            .send_key(Until::At(begun + keying_limits::SWITCH_MAX_MS))
            .await;
        match self.judged(by, sent)? {
            Ok(()) => {}
            Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            Err(_) => return Err(Stop::NotSet),
        }
        if self.confirm(true, begun, by).await? {
            Ok(())
        } else {
            Err(Stop::NotSet)
        }
    }

    /// Gives the transmitter to the slice and sets the shift of the split operation.
    async fn prepare_key(&self, by: By) -> Result<(), Stop> {
        let approval = self.with(|core| {
            let approval = core.transmitter.approval.as_ref();
            approval.map(|a| (a.letter, a.split, a.shift_hz))
        });
        let Some((letter, split, shift_hz)) = approval else {
            return Err(Stop::Interrupted);
        };
        self.move_transmitter(letter, by).await?;
        let dial = self.with(|core| core.slice_of(letter).actual_dial_hz);
        let Some(dial) = dial.filter(|_| split != SplitOperation::NoSplit) else {
            return Ok(());
        };
        let shifted = dial + shift_hz as f64;
        if split == SplitOperation::Rig {
            self.set_second_vfo(shifted, by).await
        } else {
            self.shift_dial(letter, shifted, by).await
        }
    }

    /// Sets the dial of a fakeIt shift back to the desired one as it now stands.
    async fn set_shift_back(&self) -> Result<(), Stop> {
        let Some((letter, before)) = self.with(|core| core.transmitter.shifted) else {
            return Ok(());
        };
        let desired = self.with(|core| core.slice_of(letter).desired_dial_hz());
        let end = self
            .shift_dial(letter, desired.unwrap_or(before), By::Release)
            .await;
        self.with(|core| match end {
            Ok(()) | Err(Stop::NotSet) => {
                core.transmitter.shifted = None;
                if end.is_ok() {
                    core.slice(letter).actual_dial_hz = Some(desired.unwrap_or(before));
                } else {
                    core.fault_begins(Fault::SliceValue(letter));
                }
            }
            Err(_) => {}
        });
        end
    }

    // The readings and the settings back.

    /// The first reading of the link, which counts the radio released, and its first poll with
    /// what that finds set back. Then the slices are live.
    async fn first_poll(&self) -> Result<(), Stop> {
        let by = By::Release;
        if !self.with(|core| core.transmitter.released_on_link) {
            let unreadable = match self.judged(by, self.ask_transmitting(OTHER).await)? {
                Ok(_) => false,
                Err(Fail::Unavailable) => true,
                Err(_) => return Err(Stop::Lost),
            };
            if unreadable {
                if self.with(|core| core.can(RadioAbility::KeyOverLink)) {
                    self.release().await?;
                } else {
                    self.with(|core| core.transmitter.released());
                }
            }
        }
        self.poll(by).await?;
        while let Some((kept, letter)) = self.with(|core| core.next_setting()) {
            match self.set_back(kept, letter, by).await {
                Ok(()) | Err(Stop::NotSet) => {}
                Err(stop) => return Err(stop),
            }
        }
        self.with(|core| {
            // While an operator keys it by hand nothing can be set yet.
            if core.transmitter.transmitting != Some(true) {
                core.first_poll_done = true;
                for letter in core.attached() {
                    core.slice(letter).live = true;
                }
                core.settle();
            }
        });
        Ok(())
    }

    async fn poll(&self, by: By) -> Result<(), Stop> {
        let begun = self.now();
        self.read_kept(false, by).await.map_err(|stop| match stop {
            // A reading of a poll that is refused ends the link too.
            Stop::NotSet => Stop::Lost,
            stop => stop,
        })?;
        self.with(|core| core.next_poll_ms = begun + link_times::POLL_MS);
        Ok(())
    }

    /// Reads whether the radio transmits and what the twins keep: in a poll the dial frequency and
    /// the RadioMode, the others once in a period; `every` of them in a check.
    async fn read_kept(&self, every: bool, by: By) -> Result<(), Stop> {
        if !self.with(|core| core.transmitting_unreadable()) {
            match self.judged(by, self.ask_transmitting(OTHER).await)? {
                Ok(_) | Err(Fail::Unavailable) => {}
                Err(Fail::Refused | Fail::Mismatch) => return Err(Stop::NotSet),
                Err(Fail::NoAnswer | Fail::Gone) => return Err(Stop::Lost),
            }
        }
        let slices = self.with(|core| core.attached());
        if self.on_cat() {
            self.read_values(every, by).await
        } else {
            for letter in slices {
                self.read_slice(letter, by).await?;
            }
            Ok(())
        }
    }

    /// Sets one value back. One the radio does not take is the fault valueNotSetBack.
    pub(super) async fn set_back(
        &self,
        kept: Kept,
        letter: StationLetter,
        by: By,
    ) -> Result<(), Stop> {
        // DebugAid: the value found and the one set back, with the end of the setting.
        let (found, desired) = self.with(|core| {
            let found = (
                core.actual(kept, letter),
                core.actual(Kept::RadioMode, letter),
            );
            let desired = (
                core.desired(kept, letter),
                core.desired(Kept::RadioMode, letter),
            );
            (found, desired)
        });
        self.with(|core| core.setting_in_work = true);
        let end = match kept {
            Kept::Dial | Kept::RadioMode if !self.on_cat() => self.tune_slice(letter, by).await,
            Kept::Dial | Kept::RadioMode => self.set_slice(letter, by).await,
            kept => match self.with(|core| core.desired(kept, letter)) {
                Some(desired) => self.set_value(kept, desired, by).await.map(|_| ()),
                None => Ok(()),
            },
        };
        self.with(|core| core.setting_in_work = false);
        let (found, desired) = match kept {
            Kept::Dial => (format!("{found:?}"), format!("{desired:?}")),
            _ => (format!("{:?}", found.0), format!("{:?}", desired.0)),
        };
        wstx_eventlog::as_station(crate::core::letter_char(letter), || {
            wstx_eventlog::event!("set back {kept:?}: found {found}, set {desired}, end {end:?}");
        });
        if end == Err(Stop::NotSet) {
            self.with(|core| {
                core.fault_begins(match kept {
                    Kept::Vox | Kept::Power => Fault::TransmitterValue,
                    _ => Fault::SliceValue(letter),
                });
            });
        }
        end
    }

    // The meters.

    async fn read_meters(&self) -> Result<(), Stop> {
        let due: Option<MeterReading> = self.with(|core| core.transmitter.meter_reading.take());
        let Some(mut reading) = due else {
            return Ok(());
        };
        // The readings of a tone that fell due before this one could be made are this one
        // ('CL-044-21').
        if reading.of == ReadingOf::Tone {
            let now = self.now();
            while reading.due_ms + tx_level::TUNE_READ_MS <= now {
                reading.due_ms += tx_level::TUNE_READ_MS;
            }
        }
        let until = Until::At(self.now() + tx_level::METER_READ_MAX_MS);
        let meters = self.ask_meters(until).await;
        self.with(|core| {
            if meters == Err(Stop::Closing) {
                return;
            }
            core.meters_read(reading, meters.ok());
            core.settle();
        });
        match meters {
            // A reading that fails leaves the link, but where the radio is gone.
            Ok(_) | Err(Stop::Interrupted | Stop::NotSet) => Ok(()),
            Err(stop) => Err(stop),
        }
    }

    // The Tune check.

    /// Steps 2 to 4 of the check ('CL-009-11').
    async fn check(&self) -> Result<(), Stop> {
        let end = self.check_steps().await;
        self.with(|core| {
            match end {
                Ok(()) => core.check_passed(),
                Err(Stop::Closing | Stop::Interrupted) => {}
                Err(Stop::NotSet | Stop::Lost) => {
                    core.check_fails(wstx_transmit::TransmitterRefusal::RadioNotReady);
                }
            }
            core.settle();
        });
        end
    }

    async fn check_steps(&self) -> Result<(), Stop> {
        let by = By::Check;
        self.release().await?;
        let Some(letter) = self.with(|core| {
            core.transmitter.key_not_confirmed = false;
            core.cat.taken.clear();
            core.transmitter.check.as_ref().map(|c| c.letter)
        }) else {
            return Err(Stop::Interrupted);
        };
        match self.read_kept(true, by).await {
            Err(Stop::NotSet) => {
                self.with(|core| core.fault_begins(Fault::SliceValue(letter)));
                return Err(Stop::NotSet);
            }
            end => end?,
        }
        if self.with(|core| core.transmitter.transmitting) == Some(true) {
            self.release().await?;
        }
        let kept = [Kept::Dial, Kept::Split, Kept::Vox, Kept::Power];
        for kept in kept {
            let differs = self.with(|core| {
                core.differs(kept, letter)
                    || (kept == Kept::Dial && core.differs(Kept::RadioMode, letter))
            });
            if differs {
                self.set_back(kept, letter, by).await?;
            }
        }
        self.with(|core| {
            core.slice(letter).fault = None;
            core.transmitter.value_not_set_back = None;
        });
        Ok(())
    }
}

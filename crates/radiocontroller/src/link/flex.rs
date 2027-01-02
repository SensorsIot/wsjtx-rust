//! A FlexRadio: its session through FlexSessionSeam ('CL-013-01', 'CL-013-02'), the shack's slices
//! on it ('CL-008-04', 'CL-013-04') and their tuning ('CL-013-07').

use wsjt_rust_settings::{RadioChoice, StationLetter};

use super::{By, Fail, Link, Stop, Until, OTHER};
use crate::core::{index, letter_char, letter_of, Core, DESIRED_RADIO_MODE, LETTERS};
use crate::flex_session::{FlexCommand, FlexPlace, FlexReport, FlexSetup};
use crate::input::Stream;
use crate::limits::{keying_limits, link_times};

impl Core {
    fn flex_place(&self) -> FlexPlace {
        FlexPlace {
            flex_radio_address: self.settings.flex_radio_address.clone(),
            flex_discovery_address: self.settings.flex_discovery_address.clone(),
        }
    }

    /// The OwnStation of the shack with the letter of a slice, where the shack has one.
    fn station_of(&self, letter: char) -> Option<StationLetter> {
        let offered = usize::try_from(self.slices_offered()).unwrap_or(1);
        letter_of(letter).filter(|l| index(*l) < offered)
    }

    fn attached_by(&self, letter: char) -> Option<StationLetter> {
        letter_of(letter).filter(|l| self.slice_of(*l).attached)
    }

    /// Takes in what the radio and its session have reported, in order.
    pub(super) fn take_flex_reports(&mut self) {
        if !self.flex.open {
            return;
        }
        for report in self.seams.flex_session.reports() {
            self.take_flex_report(report);
        }
        self.follow_transmitter_slice();
    }

    /// currentSlice is a slice of the shack, or none.
    fn follow_transmitter_slice(&mut self) {
        if self.flex.linked && self.flex.session_opened {
            let letter = self.flex.transmitter_slice;
            self.current_slice = letter.and_then(|l| self.attached_by(l));
        }
    }

    fn take_flex_report(&mut self, report: FlexReport) {
        match report {
            FlexReport::RadioFound(radio) => {
                self.flex.found = Some(radio);
                self.flex.open = false;
            }
            FlexReport::SliceThere(letter) | FlexReport::SliceOpened(letter) => {
                if matches!(report, FlexReport::SliceOpened(_)) {
                    self.flex.opened_slice = Some(letter);
                }
                if !self.flex.there.contains(&letter) {
                    self.flex.there.push(letter);
                }
            }
            FlexReport::SliceGone(letter) => {
                self.flex.there.retain(|l| *l != letter);
                let own = self.flex.closing_slice == Some(letter);
                // The close of a slice without an OwnStation does not let another be opened again.
                self.flex.opens_none &= own;
                match self.attached_by(letter) {
                    Some(letter) if own => self.slice_closed(letter),
                    Some(letter) => self.slice_lost(letter),
                    None => {}
                }
            }
            FlexReport::SessionOpened {
                abilities,
                dial_range,
                tx_ranges,
            } => {
                self.forget_reports();
                self.abilities = abilities;
                self.dial_range = dial_range;
                self.tx_ranges = tx_ranges;
                self.flex.session_opened = true;
            }
            FlexReport::AudioStream { letter, there } => {
                if let Some(letter) = letter_of(letter) {
                    self.slice(letter).stream = if there { Stream::There } else { Stream::None };
                }
            }
            FlexReport::DialFrequency {
                letter,
                dial_frequency_hz,
            } => {
                if let Some(letter) = self.attached_by(letter) {
                    let shifted = self.transmitter.shifted.map(|(l, _)| l) == Some(letter);
                    if !shifted {
                        self.slice(letter).actual_dial_hz = Some(dial_frequency_hz);
                    }
                }
            }
            FlexReport::RadioMode { letter, radio_mode } => {
                if let Some(letter) = self.attached_by(letter) {
                    self.slice(letter).actual_radio_mode = Some(radio_mode);
                }
            }
            FlexReport::TransmitterSlice(letter) => {
                self.flex.transmitter_slice = letter;
            }
            FlexReport::Transmitting(transmitting) => self.transmitting_reported(transmitting),
            FlexReport::CommandEnded(end) => {
                self.flex.busy = false;
                self.flex.command_end = Some(end);
            }
            FlexReport::Ended(end) => {
                self.flex.ended = Some(end);
                self.flex.busy = false;
                self.flex.open = false;
                self.stream_ends();
            }
            FlexReport::Closed => {
                self.flex.closed = true;
                self.flex.busy = false;
                self.flex.open = false;
                self.stream_ends();
            }
        }
    }

    fn stream_ends(&mut self) {
        for slice in &mut self.slices {
            slice.stream = Stream::None;
        }
    }

    fn session_begins(&mut self) {
        self.flex.open = true;
        self.flex.busy = false;
        self.flex.found = None;
        self.flex.session_opened = false;
        self.flex.command_end = None;
        self.flex.ended = None;
        self.flex.closed = false;
        self.flex.closing_slice = None;
        self.flex.transmitter_slice = None;
    }

    /// The count of slices that stand for the shack's: open, or lost and not answered yet.
    fn slices_held(&self) -> usize {
        self.attached().len() + self.slices_lost.len()
    }

    /// A slice is to be opened or closed.
    pub(super) fn slices_to_keep(&self) -> bool {
        let wanted = self.slices_wanted();
        self.flex.linked
            && ((self.slices_held() < wanted && !self.flex.opens_none)
                || self.attached().len() > wanted)
    }
}

impl Link {
    /// Sends one command once the one before has ended, and waits for its end.
    async fn flex_command(&self, command: FlexCommand, until: Until) -> Result<(), Fail> {
        let ready = self
            .until(|core| {
                if core.flex.ended.is_some() {
                    Some(false)
                } else {
                    (!core.flex.busy).then_some(true)
                }
            })
            .await;
        if !ready {
            return Err(Fail::Gone);
        }
        let deadline = match until {
            Until::Within(ms) => self.now() + ms,
            Until::At(at) => at,
            Until::Closing => self.now() + keying_limits::CLOSING_RELEASE_MAX_MS,
        };
        self.with(|core| {
            core.flex.command_end = None;
            core.flex.busy = true;
            core.seams.flex_session.begin_command(command);
        });
        self.until(|core| {
            if let Some(end) = core.flex.command_end.take() {
                return Some(end.map_err(Fail::from));
            }
            if core.flex.ended.is_some() {
                return Some(Err(Fail::Gone));
            }
            (core.now() >= deadline).then_some(Err(Fail::NoAnswer))
        })
        .await
    }

    /// Closes the search, the attempt or the session; true once it is closed.
    pub(super) async fn close_flex(&self, over: impl Fn(&Core) -> bool) -> bool {
        if self.with(|core| core.flex.open) {
            self.with(|core| core.seams.flex_session.close());
        }
        self.until(|core| {
            if core.flex.open {
                over(core).then_some(false)
            } else {
                Some(true)
            }
        })
        .await
    }

    async fn close_flex_in_time(&self) {
        let asked = self.now();
        self.close_flex(move |core| {
            !core.ending && core.now() >= asked + link_times::CONNECT_MAX_MS
        })
        .await;
    }

    pub(super) async fn search_flex(&self) -> Option<RadioChoice> {
        self.close_flex_in_time().await;
        self.with(|core| {
            core.session_begins();
            let place = core.flex_place();
            core.seams.flex_session.begin_search(place);
        });
        self.until(|core| (!core.flex.open || core.closing()).then_some(()))
            .await;
        self.close_flex_in_time().await;
        self.with(|core| core.flex.found.take())
    }

    /// One attempt to establish the session ('CL-013-02').
    pub(super) async fn attempt_flex(&self) -> bool {
        self.close_flex_in_time().await;
        let deadline = self.now() + link_times::CONNECT_MAX_MS;
        let set_up = self.set_up_session(deadline).await;
        self.with(|core| core.failed_at_ms = core.now());
        if set_up.is_err() {
            self.session_ended();
            self.close_flex_in_time().await;
            return false;
        }
        self.with(|core| {
            // The settings may have changed while the last slice was lost.
            let live = !core.closing();
            for letter in core.attached() {
                core.slice(letter).live = live;
            }
        });
        true
    }

    async fn set_up_session(&self, deadline: i64) -> Result<(), Stop> {
        self.with(|core| {
            core.session_begins();
            core.flex.there.clear();
            core.flex.opens_none = false;
            let slices_before = core.attached().into_iter().map(letter_char).collect();
            let setup = FlexSetup {
                place: core.flex_place(),
                flex_register_port: core.settings.flex_register_port,
                gui_client: core.settings.gui_client.clone(),
                slices_before,
            };
            core.seams.flex_session.begin_attempt(setup);
        });
        self.until(|core| {
            if core.closing() {
                Some(Err(Stop::Closing))
            } else if core.flex.ended.is_some() || core.now() >= deadline {
                Some(Err(Stop::Lost))
            } else {
                core.flex.session_opened.then_some(Ok(()))
            }
        })
        .await?;
        self.with(|core| {
            for letter in core.attached() {
                if !core.flex.there.contains(&letter_char(letter)) {
                    core.slice_lost(letter);
                }
            }
        });
        let until = Until::At(deadline);
        while self.with(|core| core.slices_held() < core.slices_wanted() && !core.flex.opens_none) {
            self.open_slice(until).await?;
        }
        self.open_streams(until).await?;
        for letter in self.with(|core| core.attached()) {
            // In a setup each failure ends the attempt, also a value the radio does not take.
            self.tune(letter, until, By::Nothing).await?;
        }
        Ok(())
    }

    /// Opens one slice and attaches it to the OwnStation of its letter. One without an OwnStation
    /// is closed again.
    async fn open_slice(&self, until: Until) -> Result<(), Stop> {
        self.with(|core| core.flex.opened_slice = None);
        let opened = self.flex_command(FlexCommand::OpenSlice, until).await;
        if self.judged(By::Nothing, opened)? == Err(Fail::Gone) {
            return Err(Stop::Lost);
        }
        let letter = self.with(|core| core.flex.opened_slice.take());
        let own_station = self.with(|core| {
            let own_station = letter.and_then(|l| core.station_of(l));
            let own_station = own_station.filter(|l| opened.is_ok() && !core.slice_of(*l).attached);
            match own_station {
                Some(own_station) => core.slice(own_station).attached = true,
                None => core.flex.opens_none = true,
            }
            core.follow_transmitter_slice();
            own_station
        });
        if let (Some(letter), None) = (letter, own_station) {
            self.close_slice(letter, until).await?;
        }
        Ok(())
    }

    async fn close_slice(&self, letter: char, until: Until) -> Result<(), Stop> {
        self.with(|core| core.flex.closing_slice = Some(letter));
        let closed = self
            .flex_command(FlexCommand::CloseSlice(letter), until)
            .await;
        self.with(|core| core.flex.closing_slice = None);
        match closed {
            Err(Fail::Gone) => Err(Stop::Lost),
            _ => Ok(()),
        }
    }

    async fn open_streams(&self, until: Until) -> Result<(), Stop> {
        self.with(|core| {
            for letter in core.attached() {
                let slice = core.slice(letter);
                if slice.stream == Stream::None {
                    slice.stream = Stream::Opening;
                }
            }
        });
        let opened = self
            .flex_command(FlexCommand::OpenAudioStreams, until)
            .await;
        self.with(|core| {
            for slice in &mut core.slices {
                if slice.stream == Stream::Opening {
                    slice.stream = Stream::None;
                }
            }
        });
        match self.judged(By::Nothing, opened)? {
            Err(Fail::Gone | Fail::NoAnswer) => Err(Stop::Lost),
            // A refused one leaves the slices without audio.
            _ => Ok(()),
        }
    }

    /// Brings a slice to what its twin keeps: asks for it, and sets only what differs.
    async fn tune(&self, letter: StationLetter, until: Until, by: By) -> Result<(), Stop> {
        self.ask_slice(letter, until, by).await?;
        let dial = self.with(|core| {
            let slice = core.slice_of(letter);
            let mode = slice.actual_radio_mode == Some(DESIRED_RADIO_MODE);
            let desired = slice.desired_dial_hz();
            let differs = desired.filter(|hz| {
                !slice
                    .actual_dial_hz
                    .is_some_and(|has| (has - hz).abs() < 0.5)
            });
            (differs.is_some() || !mode).then_some(differs)
        });
        match dial {
            None => Ok(()),
            Some(dial) => self.set_tuning(letter, dial, until, by).await,
        }
    }

    async fn set_tuning(
        &self,
        letter: StationLetter,
        dial_frequency_hz: Option<f64>,
        until: Until,
        by: By,
    ) -> Result<(), Stop> {
        let command = FlexCommand::TuneSlice {
            letter: letter_char(letter),
            dial_frequency_hz,
            radio_mode: DESIRED_RADIO_MODE,
        };
        match self.judged(by, self.flex_command(command, until).await)? {
            Ok(()) => Ok(()),
            Err(Fail::NoAnswer | Fail::Gone) => Err(Stop::Lost),
            Err(_) => Err(Stop::NotSet),
        }
    }

    async fn ask_slice(&self, letter: StationLetter, until: Until, by: By) -> Result<(), Stop> {
        let command = FlexCommand::ReadSlice(letter_char(letter));
        let end = self.flex_command(command, until).await;
        if !self.with(|core| core.slice_of(letter).attached) {
            // It was lost meanwhile.
            return Ok(());
        }
        match self.judged(by, end)? {
            Ok(()) => Ok(()),
            Err(Fail::NoAnswer | Fail::Gone) => Err(Stop::Lost),
            Err(_) => Err(Stop::NotSet),
        }
    }

    pub(super) async fn read_slice(&self, letter: StationLetter, by: By) -> Result<(), Stop> {
        self.ask_slice(letter, OTHER, by).await
    }

    pub(super) async fn tune_slice(&self, letter: StationLetter, by: By) -> Result<(), Stop> {
        self.tune(letter, OTHER, by).await
    }

    /// Opens the next slice that is missing, or closes the one too many with the highest letter.
    pub(super) async fn keep_slices(&self) -> Result<(), Stop> {
        let too_many = self.with(|core| {
            let attached = core.attached();
            let last = attached.last().copied();
            last.filter(|_| attached.len() > core.slices_wanted())
        });
        if let Some(letter) = too_many {
            self.close_slice(letter_char(letter), OTHER).await?;
            self.with(|core| core.slice_closed(letter));
            return Ok(());
        }
        let before = self.with(|core| core.attached());
        self.open_slice(OTHER).await?;
        let new = self.with(|core| {
            let mut attached = core.attached().into_iter();
            attached.find(|l| !before.contains(l))
        });
        let Some(letter) = new else { return Ok(()) };
        self.open_streams(OTHER).await?;
        match self.set_back(super::Kept::Dial, letter, By::Nothing).await {
            Ok(()) | Err(Stop::NotSet) => {}
            Err(stop) => return Err(stop),
        }
        self.with(|core| {
            if core.slice_of(letter).attached {
                core.slice(letter).live = true;
            }
            core.settle();
        });
        Ok(())
    }

    /// Closes the shack's slices before the link.
    pub(super) async fn close_slices(&self, over: impl Fn(&Core) -> bool) {
        if self.on_cat() {
            return;
        }
        for letter in LETTERS {
            let attached = self.with(|core| core.slice_of(letter).attached);
            if attached && self.radio_ready(&over).await {
                // One that does not close is the radio's to remove with the session.
                let _ = self.close_slice(letter_char(letter), OTHER).await;
            }
        }
    }

    // The transmitter.

    /// Has the radio give the transmitter to the slice and report it there. On a radio through CAT
    /// it belongs to the one slice.
    pub(super) async fn move_transmitter(&self, letter: StationLetter, by: By) -> Result<(), Stop> {
        if self.with(|core| core.current_slice) == Some(letter) {
            return Ok(());
        }
        if self.on_cat() {
            return Err(Stop::NotSet);
        }
        let command = FlexCommand::MoveTransmitter(letter_char(letter));
        match self.judged(by, self.flex_command(command, OTHER).await)? {
            Ok(()) if self.with(|core| core.current_slice) == Some(letter) => Ok(()),
            Ok(()) => Err(Stop::NotSet),
            Err(Fail::NoAnswer | Fail::Gone) => Err(Stop::Lost),
            Err(_) => Err(Stop::NotSet),
        }
    }

    pub(super) async fn flex_key(&self, until: Until) -> Result<(), Fail> {
        self.flex_command(FlexCommand::Key, until).await
    }

    pub(super) async fn flex_release(&self, until: Until) -> Result<(), Fail> {
        self.flex_command(FlexCommand::Release, until).await
    }

    pub(super) async fn flex_transmitting(&self, until: Until) -> Result<bool, Fail> {
        self.flex_command(FlexCommand::ReadTransmitting, until)
            .await?;
        let transmitting = self.with(|core| core.transmitter.transmitting);
        transmitting.ok_or(Fail::NoAnswer)
    }

    /// Moves the dial of a slice by a fakeIt shift, or back.
    pub(super) async fn shift_dial(
        &self,
        letter: StationLetter,
        hz: f64,
        by: By,
    ) -> Result<(), Stop> {
        if self.on_cat() {
            return self.shift_cat_dial(hz, by).await;
        }
        self.with(|core| {
            let before = core.slice_of(letter).actual_dial_hz;
            if core.transmitter.shifted.is_none() {
                core.transmitter.shifted = before.map(|before| (letter, before));
            }
        });
        self.set_tuning(letter, Some(hz), OTHER, by).await
    }

    /// Sets a shifted dial back by one setting in closing; the radio's taking it is enough.
    pub(super) async fn set_dial_in_closing(&self, letter: StationLetter, before: f64) {
        let desired = self.with(|core| core.slice_of(letter).desired_dial_hz());
        let hz = desired.unwrap_or(before);
        // Where it is not taken, the first poll of the next link sets it back.
        let _ = if self.on_cat() {
            let setting = crate::hamlib::HamlibExchange::SetFrequency(hz);
            self.command(setting, Until::Closing).await
        } else {
            let command = FlexCommand::TuneSlice {
                letter: letter_char(letter),
                dial_frequency_hz: Some(hz),
                radio_mode: DESIRED_RADIO_MODE,
            };
            self.flex_command(command, Until::Closing).await
        };
    }
}

//! What the radio controller and its twins know, and what the operations of the part change of it.
//! Nothing here waits: what takes time with the radio is the link's (link.rs).

use wsjt_rust_settings::{
    Activity, CatPlace, OperatingMode, RadioChoice, RadioKind, RadioPlace, SaveShack,
    SettingChange, StationLetter,
};
use wsjt_rust_transmit::TransmitterRefusal;

use crate::bands;
use crate::flex_session::{FlexCommandFailure, SessionEnd};
use crate::hamlib::{HamlibExchange, RegisteredRig, RigCapabilities};
use crate::input::{Input, Stream};
use crate::levels::Levels;
use crate::output::Output;
use crate::part::RadioControllerSeams;
use crate::port::{ChooseBand, HaltCause, HaltCauseSeen, SetAttenuator, SliceLostAnswer};
use crate::seams::SliceAudioValues;
use crate::serial_ports::SerialPortEntry;
use crate::slice_audio::SliceAudio;
use crate::transmitter::Transmitter;
use crate::values::{
    AttenuatorRefusal, BandRefusal, FrequencyRange, NamedAudioEndpoints, RadioAbility,
    RadioControllerSettings, RadioMode, Sideband, SliceTwinValues, StationValues,
};

/// desiredRadioMode: USB with data.
pub(crate) const DESIRED_RADIO_MODE: RadioMode = RadioMode {
    sideband: Some(Sideband::Usb),
    data: true,
};

pub(crate) const LETTERS: [StationLetter; 6] = [
    StationLetter::A,
    StationLetter::B,
    StationLetter::C,
    StationLetter::D,
    StationLetter::E,
    StationLetter::F,
];

pub(crate) fn index(letter: StationLetter) -> usize {
    letter as usize
}

/// The letter as the radio and the settings write it.
pub(crate) fn letter_char(letter: StationLetter) -> char {
    char::from(b'A' + letter as u8)
}

pub(crate) fn letter_of(letter: char) -> Option<StationLetter> {
    LETTERS.into_iter().find(|l| letter_char(*l) == letter)
}

/// The name under which the settings know a rig.
fn rig_name(rig: &RegisteredRig) -> String {
    let (manufacturer, model) = (rig.rig.manufacturer.trim(), rig.rig.model_name.trim());
    format!("{manufacturer} {model}")
}

/// What a station gives its slice twin, and what the twin made of it.
pub(crate) struct Station {
    pub(crate) values: StationValues,
    pub(crate) band: Option<String>,
    pub(crate) desired_dial_hz: Option<f64>,
    band_refusal: Option<BandRefusal>,
    /// The SetAttenuator that waits for the radio; the latest one counts.
    pub(crate) attenuator_request: Option<SetAttenuator>,
    pub(crate) attenuator_refusal: Option<AttenuatorRefusal>,
}

/// The slice with one letter, and its station where there is one.
pub(crate) struct Slice {
    pub(crate) station: Option<Station>,
    pub(crate) attached: bool,
    pub(crate) live: bool,
    pub(crate) actual_dial_hz: Option<f64>,
    pub(crate) actual_radio_mode: Option<RadioMode>,
    pub(crate) actual_split: Option<bool>,
    pub(crate) actual_attenuator_db: Option<i64>,
    pub(crate) actual_preamp: Option<i64>,
    /// valueNotSetBack, with the change of the radio settings after which it began.
    pub(crate) fault: Option<u32>,
    pub(crate) stream: Stream,
    pub(crate) audio: Option<SliceAudio>,
    pub(crate) given: SliceAudioValues,
}

impl Slice {
    fn new() -> Self {
        Slice {
            station: None,
            attached: false,
            live: false,
            actual_dial_hz: None,
            actual_radio_mode: None,
            actual_split: None,
            actual_attenuator_db: None,
            actual_preamp: None,
            fault: None,
            stream: Stream::None,
            audio: None,
            given: SliceAudioValues {
                slice_live: false,
                audio_ready: false,
                actual_dial_frequency_hz: None,
            },
        }
    }

    pub(crate) fn band(&self) -> Option<&str> {
        self.station.as_ref()?.band.as_deref()
    }

    pub(crate) fn desired_dial_hz(&self) -> Option<f64> {
        self.station.as_ref()?.desired_dial_hz
    }
}

/// A fault ('CL-009-09').
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    KeyNotConfirmed,
    SliceValue(StationLetter),
    TransmitterValue,
    LinkError(LinkPart),
}

/// What of the link has an error that trying again cannot cure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkPart {
    Session,
    Input,
    Output,
}

/// How the serial port stands at Hamlib.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Port {
    Closed,
    /// An Open was begun: a Close is owed.
    Open,
    /// The Close was begun and its call has not returned.
    CloseCalled,
}

/// The questions on this link for a value that is asked for beside the polls ('CL-008-22').
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Questions {
    /// When the last one was asked.
    pub(crate) last_ms: Option<i64>,
    /// How many had no usable answer.
    pub(crate) failed: i64,
    /// The radio has told the value: it is asked for as long as the link lasts.
    pub(crate) told: bool,
}

/// The radio through CAT.
pub(crate) struct Cat {
    pub(crate) port: Port,
    /// Time spent waiting for a previous call also counts against the close deadline.
    pub(crate) close_asked_ms: Option<i64>,
    /// The serial port has failed.
    pub(crate) gone: bool,
    /// The longest wait for one answer: the time Hamlib gives the model, or a part of it while a
    /// search asks the kept place again.
    pub(crate) timeout_ms: i64,
    pub(crate) ptt_mic_and_data: bool,
    pub(crate) smallest_attenuator_db: Option<i64>,
    /// The readings that are unavailable on this link.
    pub(crate) unreadable: Vec<HamlibExchange>,
    /// What cannot be set on this link.
    pub(crate) unsettable: Vec<crate::link::Kept>,
    /// What was set on this link of the values that cannot be read.
    pub(crate) taken: Vec<(crate::link::Kept, crate::link::Value)>,
    /// When each value that is read once in a period was read last.
    pub(crate) read_at: Vec<(crate::link::Kept, i64)>,
    /// The questions for the values of link::cat::ASKED_BESIDE_POLLS, in their order.
    pub(crate) questions: [Questions; 2],
    /// A question had no usable answer, and no reading of a poll was answered since.
    pub(crate) question_failed: bool,
    pub(crate) second_vfo_mode_set: bool,
    /// When the last exchange ended.
    pub(crate) exchange_ended_ms: i64,
    /// Polls and correction reads share the failure count.
    pub(crate) failed_readings: i64,
    /// The reading of a poll that failed: the next poll makes it first.
    pub(crate) failed_reading: Option<HamlibExchange>,
    /// The readings the poll in work has made; the first poll of a link can last over several times
    /// of a poll.
    pub(crate) poll_made: Vec<HamlibExchange>,
    /// Reuse the port and rate that just answered instead of probing unrelated devices again.
    pub(crate) found: Option<CatPlace>,
    /// The catPlace last asked of the settings, not asked again while they have not taken it.
    pub(crate) keeping: Option<CatPlace>,
    /// The serial ports that were there when the last search began; none before the first.
    pub(crate) searched_ports: Option<Vec<SerialPortEntry>>,
}

/// The FlexRadio, as its reports say.
#[derive(Default)]
pub(crate) struct Flex {
    /// A search, an attempt or a session is in work or open.
    pub(crate) open: bool,
    /// The link, or the attempt at it, is one with a FlexRadio.
    pub(crate) linked: bool,
    /// A command is in work.
    pub(crate) busy: bool,
    pub(crate) found: Option<RadioChoice>,
    pub(crate) session_opened: bool,
    pub(crate) command_end: Option<Result<(), FlexCommandFailure>>,
    pub(crate) ended: Option<SessionEnd>,
    pub(crate) closed: bool,
    /// The letters of every slice the radio has.
    pub(crate) there: Vec<char>,
    pub(crate) opened_slice: Option<char>,
    /// The slice the radio last reported as the one that has the transmitter.
    pub(crate) transmitter_slice: Option<char>,
    /// The slice the radio controller is closing.
    pub(crate) closing_slice: Option<char>,
    /// The radio opened no slice, or one without a station: none is asked for until the radio
    /// reports a slice closed or a new link is there.
    pub(crate) opens_none: bool,
}

/// How an attempt at the radio link stands for a Tune check that waits for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Life {
    Idle,
    Searching,
    Connecting,
    Linked,
    Waiting,
}

pub(crate) struct Core {
    pub(crate) seams: RadioControllerSeams,
    pub(crate) settings: RadioControllerSettings,
    pub(crate) in_service: bool,
    /// The shack ends.
    pub(crate) ending: bool,
    /// The radio settings have changed, and the link's course has not taken it up yet.
    pub(crate) relink: bool,
    /// Counts the changes of the radio settings.
    pub(crate) changes: u32,
    /// The radio the settings were asked to name.
    own_naming: Option<RadioChoice>,

    pub(crate) rigs: Vec<RegisteredRig>,
    pub(crate) searched: bool,
    pub(crate) radio_found: Option<RadioChoice>,
    /// Absent while the link is missing, so that each return of the radio is a change ('CL-044-24').
    pub(crate) radio_place: Option<RadioPlace>,
    pub(crate) serial_ports: Vec<SerialPortEntry>,
    pub(crate) abilities: Vec<RadioAbility>,
    pub(crate) dial_range: Option<FrequencyRange>,
    pub(crate) tx_ranges: Vec<FrequencyRange>,

    pub(crate) life: Life,
    pub(crate) link_closed: bool,
    /// The failures in a row.
    pub(crate) failures: u32,
    pub(crate) failed_at_ms: i64,
    pub(crate) retry_after_ms: Option<i64>,
    /// A Tune check asks for the next attempt at once.
    pub(crate) attempt_now: bool,
    /// The first poll of the link is done, and what it found is set back.
    pub(crate) first_poll_done: bool,
    pub(crate) next_poll_ms: i64,

    pub(crate) slices: [Slice; 6],
    pub(crate) slices_lost: Vec<StationLetter>,
    /// The slice count the settings were asked for.
    slice_count_asked: Option<i64>,
    pub(crate) current_slice: Option<StationLetter>,

    pub(crate) transmitter: Transmitter,
    pub(crate) levels: Levels,
    pub(crate) output: Output,
    pub(crate) input: Input,
    pub(crate) cat: Cat,
    pub(crate) flex: Flex,
}

impl Core {
    pub(crate) fn new(seams: RadioControllerSeams, settings: RadioControllerSettings) -> Self {
        let rigs = seams.hamlib.rigs();
        Core {
            levels: Levels::new(&settings),
            seams,
            settings,
            in_service: false,
            ending: false,
            relink: false,
            changes: 0,
            own_naming: None,
            rigs,
            searched: false,
            radio_found: None,
            radio_place: None,
            serial_ports: Vec::new(),
            abilities: Vec::new(),
            dial_range: None,
            tx_ranges: Vec::new(),
            life: Life::Idle,
            link_closed: true,
            failures: 0,
            failed_at_ms: 0,
            retry_after_ms: None,
            attempt_now: false,
            first_poll_done: false,
            next_poll_ms: 0,
            slices: std::array::from_fn(|_| Slice::new()),
            slices_lost: Vec::new(),
            slice_count_asked: None,
            current_slice: None,
            transmitter: Transmitter::default(),
            output: Output::default(),
            input: Input::default(),
            cat: Cat {
                port: Port::Closed,
                close_asked_ms: None,
                gone: false,
                timeout_ms: 0,
                ptt_mic_and_data: false,
                smallest_attenuator_db: None,
                unreadable: Vec::new(),
                unsettable: Vec::new(),
                taken: Vec::new(),
                read_at: Vec::new(),
                questions: Default::default(),
                question_failed: false,
                second_vfo_mode_set: false,
                exchange_ended_ms: 0,
                failed_readings: 0,
                failed_reading: None,
                poll_made: Vec::new(),
                found: None,
                keeping: None,
                searched_ports: None,
            },
            flex: Flex::default(),
        }
    }

    pub(crate) fn now(&self) -> i64 {
        self.seams.passed_time.read().0
    }

    pub(crate) fn slice(&mut self, letter: StationLetter) -> &mut Slice {
        &mut self.slices[index(letter)]
    }

    pub(crate) fn slice_of(&self, letter: StationLetter) -> &Slice {
        &self.slices[index(letter)]
    }

    pub(crate) fn can(&self, ability: RadioAbility) -> bool {
        self.abilities.contains(&ability)
    }

    pub(crate) fn linked(&self) -> bool {
        self.life == Life::Linked
    }

    /// The link is to be closed and no further step of anything else follows.
    pub(crate) fn closing(&self) -> bool {
        self.ending || self.relink
    }

    /// The radio is one through CAT, by the settings or by what was found while they name none.
    pub(crate) fn on_cat(&self) -> bool {
        let radio = self.settings.radio.as_ref().or(self.radio_found.as_ref());
        radio.is_some_and(|r| r.kind == RadioKind::Cat)
    }

    pub(crate) fn no_radio(&self) -> bool {
        self.settings.radio.is_none() && self.searched && self.radio_found.is_none()
    }

    pub(crate) fn radio_differs(&self) -> bool {
        match (&self.settings.radio, &self.radio_found) {
            (Some(named), Some(found)) => (named.kind, &named.model) != (found.kind, &found.model),
            _ => false,
        }
    }

    pub(crate) fn slices_offered(&self) -> i64 {
        let radio = self.radio_found.as_ref().or(self.settings.radio.as_ref());
        radio.map_or(1, |r| r.slices_offered.clamp(1, 6))
    }

    /// The rig of the model the settings name.
    pub(crate) fn named_rig(&self) -> Option<RegisteredRig> {
        let named = self.settings.radio.as_ref()?;
        self.rigs
            .iter()
            .find(|rig| rig.rig.on_serial_port && rig_name(rig) == named.model)
            .cloned()
    }

    /// What the open rig can do ('CL-044-15').
    pub(crate) fn take_capabilities(&mut self, capabilities: &RigCapabilities) {
        self.abilities.clone_from(&capabilities.abilities);
        if capabilities.data_mode_in_ranges && capabilities.data_mode_in_filters {
            self.abilities.push(RadioAbility::DataRadioMode);
        }
        self.cat.ptt_mic_and_data = capabilities.ptt_mic_and_data;
        self.cat.smallest_attenuator_db = capabilities.smallest_attenuator_db;
        let rx = || capabilities.rx_range_lists.iter().flatten();
        self.dial_range = rx()
            .map(|r| r.low_hz)
            .min()
            .zip(rx().map(|r| r.high_hz).max())
            .map(|(low_hz, high_hz)| FrequencyRange { low_hz, high_hz });
        self.tx_ranges.clear();
        for range in capabilities.tx_range_lists.iter().flatten() {
            if !self.tx_ranges.contains(range) {
                self.tx_ranges.push(*range);
            }
        }
    }

    /// A search has ended.
    pub(crate) fn search_ended(&mut self, found: Option<RadioChoice>) {
        self.searched = true;
        if let (None, Some(found)) = (&self.settings.radio, &found) {
            self.own_naming = Some(found.clone());
            self.save(vec![SettingChange::Radio(Some(found.clone()))]);
        }
        self.radio_found = found;
    }

    /// The radio through CAT answered at `place`, which radioPlace gives from now on. The settings
    /// are asked to keep it where it differs from catPlace, or from the place last asked while they
    /// have not taken that ('CL-044-15').
    pub(crate) fn answered_at(&mut self, place: CatPlace) {
        self.radio_place = Some(RadioPlace {
            container: place.container.clone(),
            usb_parent: place.usb_parent.clone(),
            model: self.settings.radio.as_ref().map(|r| r.model.clone()),
        });
        let kept = self
            .cat
            .keeping
            .as_ref()
            .or(self.settings.cat_place.as_ref());
        if kept != Some(&place) {
            self.cat.keeping = Some(place.clone());
            self.save(vec![SettingChange::CatPlace(Some(place))]);
        }
    }

    fn save(&mut self, changes: Vec<SettingChange>) {
        self.seams.settings.save_shack(SaveShack {
            expected_revision: None,
            changes,
        });
    }

    /// An attempt or a link has failed at `at_ms`: the wait to the next attempt begins.
    pub(crate) fn wait_begins(&mut self, at_ms: i64) {
        use crate::limits::link_times::{FIRST_RETRY_SECONDS, MAX_RETRY_SECONDS};
        let seconds = (FIRST_RETRY_SECONDS << self.failures.min(8)).min(MAX_RETRY_SECONDS);
        self.failures += 1;
        self.failed_at_ms = at_ms;
        self.retry_after_ms = Some(seconds * 1000);
        self.life = Life::Waiting;
        self.radio_place = None;
    }

    /// The radio link is there: the radio has reported a dial frequency.
    pub(crate) fn link_there(&mut self) {
        self.life = Life::Linked;
        self.failures = 0;
        self.first_poll_done = false;
        self.next_poll_ms = self.now();
        self.cat.failed_readings = 0;
        self.cat.failed_reading = None;
        self.cat.poll_made.clear();
        // The old radio may still be keyed. A new connection alone cannot clear that fault.
        let before = |since: Option<u32>| since.is_some_and(|since| since < self.changes);
        for slice in &mut self.slices {
            if before(slice.fault) {
                slice.fault = None;
            }
        }
        if before(self.transmitter.value_not_set_back) {
            self.transmitter.value_not_set_back = None;
        }
        for error in &mut self.transmitter.link_errors {
            if before(*error) {
                *error = None;
            }
        }
    }

    /// What belonged to the link before ends with the next attempt.
    pub(crate) fn attempt_begins(&mut self) {
        self.life = Life::Connecting;
        self.link_closed = false;
        self.retry_after_ms = None;
        self.attempt_now = false;
        self.failed_at_ms = self.now();
        self.transmitter.may_be_keyed = false;
        self.transmitter.release_wanted = false;
        self.cat.unreadable.clear();
        self.cat.unsettable.clear();
        self.cat.taken.clear();
        self.cat.read_at.clear();
        self.cat.questions = Default::default();
        self.cat.question_failed = false;
        self.cat.second_vfo_mode_set = false;
        self.cat.gone = false;
        let on_flex = !self.on_cat();
        if self.flex.linked != on_flex {
            // After a loss the slices stay attached, but a radio of the other kind has none of them.
            for letter in LETTERS {
                self.slice_closed(letter);
            }
        }
        self.flex.linked = on_flex;
    }

    /// A new link knows nothing of the radio yet ('CL-008-05').
    pub(crate) fn forget_reports(&mut self) {
        for slice in &mut self.slices {
            slice.actual_dial_hz = None;
            slice.actual_radio_mode = None;
            slice.actual_split = None;
            slice.actual_attenuator_db = None;
            slice.actual_preamp = None;
        }
        self.transmitter.forget_reports();
    }

    /// The station whose period sets the pace of the slower CAT reads.
    pub(crate) fn reading_period_ms(&self) -> i64 {
        let of = |letter: StationLetter| self.slice_of(letter).station.as_ref();
        self.current_slice
            .and_then(of)
            .or_else(|| {
                let attached = LETTERS.into_iter().find(|l| self.slice_of(*l).attached);
                attached.and_then(of)
            })
            .map_or(OperatingMode::Ft8, |s| s.values.operating_mode)
            .properties()
            .period_ms
    }

    // The slices.

    /// How many slices the shack is to have.
    pub(crate) fn slices_wanted(&self) -> usize {
        let count = self.settings.slice_count;
        let count = self
            .slice_count_asked
            .map_or(count, |asked| count.min(asked));
        usize::try_from(count.min(self.slices_offered())).unwrap_or(0)
    }

    pub(crate) fn attached(&self) -> Vec<StationLetter> {
        LETTERS
            .into_iter()
            .filter(|l| self.slice_of(*l).attached)
            .collect()
    }

    /// The radio has lost a slice of the shack, which the radio controller did not close.
    pub(crate) fn slice_lost(&mut self, letter: StationLetter) {
        self.slice_closed(letter);
        if !self.slices_lost.contains(&letter) {
            self.slices_lost.push(letter);
            self.slices_lost.sort_by_key(|l| index(*l));
        }
    }

    pub(crate) fn slice_closed(&mut self, letter: StationLetter) {
        let slice = self.slice(letter);
        slice.attached = false;
        slice.live = false;
        slice.stream = Stream::None;
        slice.audio = None;
    }

    pub(crate) fn slice_lost_answer(&mut self, answer: SliceLostAnswer) {
        let before = self.slices_lost.len();
        self.slices_lost.retain(|l| *l != answer.letter);
        if self.slices_lost.len() == before {
            return;
        }
        if answer.open_new {
            self.flex.opens_none = false;
            return;
        }
        let count = self.settings.slice_count;
        let count = self
            .slice_count_asked
            .map_or(count, |asked| count.min(asked))
            - 1;
        self.slice_count_asked = Some(count);
        self.save(vec![SettingChange::SliceCount(count)]);
    }

    // The stations and their bands.

    pub(crate) fn station_changed(&mut self, letter: StationLetter, values: StationValues) {
        match &mut self.slice(letter).station {
            None => {
                self.slice(letter).station = Some(Station {
                    values,
                    band: None,
                    desired_dial_hz: None,
                    band_refusal: None,
                    attenuator_request: None,
                    attenuator_refusal: None,
                });
                self.transmitter.halted[index(letter)] = false;
                self.take_up_band(letter);
            }
            Some(station) => {
                let changed = station.values.operating_mode != values.operating_mode;
                station.values = values;
                if changed {
                    self.dial_of_band(letter);
                    self.take_up_band(letter);
                }
            }
        }
    }

    /// The station without a band takes one up, where one is offered.
    fn take_up_band(&mut self, letter: StationLetter) {
        let name = letter_char(letter).to_string();
        let records = &self.settings.station_records;
        let kept = records
            .iter()
            .find(|r| r.station_letter == name)
            .and_then(|r| r.band.as_deref());
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        if station.band.is_some() {
            return;
        }
        let frequencies = &self.settings.working_frequencies;
        let mode = station.values.operating_mode;
        if let Some((band, dial)) = bands::taken_up(frequencies, mode, kept) {
            station.desired_dial_hz = Some(dial as f64);
            self.levels.band_became(&band);
            station.band = Some(band);
        }
    }

    /// The usual frequency of the station's band as the working frequencies give it now; without
    /// one the station keeps the dial frequency it has.
    fn dial_of_band(&mut self, letter: StationLetter) {
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        let frequencies = &self.settings.working_frequencies;
        let mode = station.values.operating_mode;
        let dial = station
            .band
            .as_deref()
            .and_then(|band| bands::usual_frequency(frequencies, band, mode));
        if let Some(dial) = dial {
            station.desired_dial_hz = Some(dial as f64);
        }
    }

    /// WSJT-X follows the dial of its rig. Here the station's band decides, and the radio gets it.
    /// At a change of the radio settings the station keeps its desired dial frequency while that is
    /// still a working frequency of its band and OperatingMode ('CL-005-15').
    fn dial_after_radio_settings(&mut self, letter: StationLetter) {
        let keeps = self.slice_of(letter).station.as_ref().is_some_and(|s| {
            let frequencies = &self.settings.working_frequencies;
            let mode = s.values.operating_mode;
            s.band
                .as_deref()
                .zip(s.desired_dial_hz)
                .is_some_and(|(band, dial)| bands::is_working(frequencies, band, mode, dial))
        });
        if !keeps {
            self.dial_of_band(letter);
        }
    }

    pub(crate) fn choose_band(&mut self, letter: StationLetter, choose_band: ChooseBand) {
        let on_air = self.transmitter_requested(letter) || self.transmitter_keyed(letter);
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        let ChooseBand {
            band,
            dial_frequency_hz: named,
        } = choose_band;
        let frequencies = &self.settings.working_frequencies;
        let mode = station.values.operating_mode;
        let dial = match named {
            Some(named) => {
                bands::is_working(frequencies, &band, mode, named as f64).then_some(named)
            }
            None => bands::usual_frequency(frequencies, &band, mode),
        };
        // Even between transmissions, moving the dial would take Auto or an active QSO
        // away from its caller. A pending check already depends on this band and its power.
        let refusal = if station.values.auto_on {
            Some(BandRefusal::AutoOn)
        } else if station.values.qso_active {
            Some(BandRefusal::QsoActive)
        } else if on_air {
            Some(BandRefusal::OnAir)
        } else {
            match dial {
                None => Some(BandRefusal::NoWorkingFrequency),
                Some(dial) if bands::outside_radio(dial, self.dial_range, &self.tx_ranges) => {
                    Some(BandRefusal::OutsideRadio)
                }
                Some(_) => None,
            }
        };
        station.band_refusal = refusal;
        let (None, Some(dial)) = (refusal, dial) else {
            return;
        };
        station.desired_dial_hz = Some(dial as f64);
        if station.band.as_ref() != Some(&band) {
            self.levels.band_became(&band);
            station.band = Some(band);
        }
    }

    pub(crate) fn set_attenuator(&mut self, letter: StationLetter, set_attenuator: SetAttenuator) {
        let has_link = self.linked() && !self.closing() && self.slice_of(letter).attached;
        let refusal = if !has_link {
            Some(AttenuatorRefusal::NoLink)
        } else if self.flex.linked {
            Some(AttenuatorRefusal::NotTaken)
        } else {
            None
        };
        if let Some(station) = &mut self.slice(letter).station {
            station.attenuator_refusal = refusal;
            station.attenuator_request = refusal.is_none().then_some(set_attenuator);
        }
    }

    /// The link ends, and with it each request that waits: on a later link it would switch the
    /// attenuator at a moment when nobody asked for it ('CL-008-23').
    pub(crate) fn attenuator_requests_end(&mut self) {
        for station in self.slices.iter_mut().filter_map(|s| s.station.as_mut()) {
            if station.attenuator_request.take().is_some() {
                station.attenuator_refusal = Some(AttenuatorRefusal::NoLink);
            }
        }
    }

    pub(crate) fn transmitter_keyed(&self, letter: StationLetter) -> bool {
        self.transmitter.may_be_keyed && self.current_slice == Some(letter)
    }

    /// transmitterRequested: the station's request is in its Tune check or approved, and neither
    /// released nor refused nor taken back ('CL-008-11').
    pub(crate) fn transmitter_requested(&self, letter: StationLetter) -> bool {
        let transmitter = &self.transmitter;
        transmitter
            .approval
            .as_ref()
            .is_some_and(|a| a.letter == letter)
            || transmitter
                .check
                .as_ref()
                .is_some_and(|c| c.letter == letter)
    }

    // The settings.

    pub(crate) fn settings_changed(
        &mut self,
        settings: RadioControllerSettings,
        named: NamedAudioEndpoints,
    ) {
        let before = std::mem::replace(&mut self.settings, settings);
        if self.settings.cat_place == self.cat.keeping || self.settings.radio != before.radio {
            self.cat.keeping = None;
        }
        if self.settings.slice_count != before.slice_count {
            self.slice_count_asked = None;
        }
        if self.settings.slice_count > before.slice_count {
            self.flex.opens_none = false;
        }
        self.levels.remember(self.settings.remember_tune_level);

        let after = &self.settings;
        let elsewhere = (
            &before.flex_radio_address,
            &before.flex_discovery_address,
            before.flex_register_port,
            &before.gui_client,
        ) != (
            &after.flex_radio_address,
            &after.flex_discovery_address,
            after.flex_register_port,
            &after.gui_client,
        );
        let own_naming =
            before.radio.is_none() && after.radio.is_some() && after.radio == self.own_naming;
        let radio_settings = elsewhere || (before.radio != after.radio && !own_naming);
        let input = before.input_audio_endpoint != after.input_audio_endpoint;
        let output = before.output_audio_endpoint != after.output_audio_endpoint;
        if self.in_service && radio_settings && !self.ending {
            self.radio_settings_changed();
        }
        for letter in LETTERS {
            self.take_up_band(letter);
        }
        if input || named.input {
            self.input_named(input);
        }
        if output || named.output {
            self.output_named(output);
        }
    }

    fn radio_settings_changed(&mut self) {
        self.changes += 1;
        self.relink = true;
        self.attempt_now = false;
        self.slices_lost.clear();
        self.close_input();
        self.close_output();
        for letter in LETTERS {
            // It stays attached: the close of a link that is there still closes it at the radio.
            self.slice(letter).live = false;
            self.dial_after_radio_settings(letter);
        }
        self.link_closes();
    }

    pub(crate) fn came_into_service(&mut self) {
        if !self.in_service {
            self.in_service = true;
            self.relink = true;
        }
    }

    pub(crate) fn shack_ends(&mut self) {
        self.ending = true;
        self.close_input();
        self.close_output();
        self.link_closes();
        if self.cat.port != Port::Closed || self.flex.open {
            self.link_closed = false;
        }
    }

    // The faults.

    /// A fault begins: the twin that sees it halts the transmitter, and the shack gets the cause.
    /// One that lasts already begins nothing.
    pub(crate) fn fault_begins(&mut self, fault: Fault) {
        let since = Some(self.changes);
        let transmitter = &mut self.transmitter;
        let lasts = match fault {
            Fault::KeyNotConfirmed => std::mem::replace(&mut transmitter.key_not_confirmed, true),
            Fault::SliceValue(letter) => {
                let fault = &mut self.slices[index(letter)].fault;
                std::mem::replace(fault, fault.or(since)).is_some()
            }
            Fault::TransmitterValue => {
                let fault = &mut transmitter.value_not_set_back;
                std::mem::replace(fault, fault.or(since)).is_some()
            }
            // A new refusal of a format counts from now, also where the last one still lasts.
            Fault::LinkError(part) => transmitter.link_errors[part as usize]
                .replace(self.changes)
                .is_some_and(|before| before == self.changes),
        };
        if lasts {
            return;
        }
        self.halt(TransmitterRefusal::RadioNotReady);
        let halt_cause = match fault {
            Fault::SliceValue(_) | Fault::TransmitterValue => HaltCause::RadioDiffers,
            Fault::KeyNotConfirmed | Fault::LinkError(_) => HaltCause::RadioError,
        };
        self.seams
            .shack
            .halt_cause_seen(HaltCauseSeen { halt_cause });
    }

    /// What follows at once from every change.
    pub(crate) fn settle(&mut self) {
        self.follow_check();
        self.follow_approval();
        for letter in LETTERS {
            self.give_slice_audio_values(letter);
        }
        let changes = self.levels.changes_to_keep();
        if !changes.is_empty() {
            self.save(changes);
        }
    }

    pub(crate) fn slice_twin(&self, letter: StationLetter) -> Option<SliceTwinValues> {
        let slice = self.slice_of(letter);
        let station = slice.station.as_ref()?;
        Some(SliceTwinValues {
            letter,
            attached: slice.attached,
            slice_live: slice.live,
            band: station.band.clone(),
            band_refusal: station.band_refusal,
            band_offers: bands::offers(
                &self.settings.working_frequencies,
                station.values.operating_mode,
                station.values.activity_in_force == Activity::Hound,
                station.band.as_deref(),
                station.desired_dial_hz,
                self.dial_range,
                &self.tx_ranges,
            ),
            desired_dial_frequency_hz: station.desired_dial_hz,
            actual_dial_frequency_hz: slice.actual_dial_hz,
            actual_attenuator_db: slice.actual_attenuator_db,
            attenuator_refusal: station.attenuator_refusal,
            actual_preamp: slice.actual_preamp,
            desired_radio_mode: DESIRED_RADIO_MODE,
            actual_radio_mode: slice.actual_radio_mode,
            actual_split: slice.actual_split,
            value_not_set_back: slice.fault.is_some(),
            transmitter_keyed: self.transmitter_keyed(letter),
            transmitter_requested: self.transmitter_requested(letter),
            audio_condition: self.audio_condition(letter),
        })
    }
}

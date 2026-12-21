//! What the radio controller and its twins know, and what the operations of the part change of it.
//! Nothing here waits: what takes time with the radio is the link's (link.rs).

use wstx_receive::operating_mode_figures;
use wstx_settings::{
    OperatingMode, RadioChoice, RadioKind, RadioPlace, SaveShack, SettingChange, StationLetter,
};
use wstx_transmit::TransmitterRefusal;

use crate::bands;
use crate::flex_session::{FlexCommandFailure, SessionEnd};
use crate::hamlib::{HamlibExchange, RegisteredRig, RigCapabilities};
use crate::input::{Input, Stream};
use crate::levels::Levels;
use crate::output::Output;
use crate::part::RadioControllerSeams;
use crate::port::{ChooseBand, HaltCause, HaltCauseSeen, SliceLostAnswer};
use crate::seams::SliceAudioValues;
use crate::serial_ports::SerialPortEntry;
use crate::slice_audio::SliceAudio;
use crate::transmitter::Transmitter;
use crate::values::{
    BandRefusal, FrequencyRange, NamedAudioEndpoints, RadioAbility, RadioControllerSettings,
    RadioMode, Sideband, SliceTwinValues, StationValues,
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

fn period_ms(operating_mode: OperatingMode) -> i64 {
    match operating_mode {
        OperatingMode::Ft8 => operating_mode_figures::FT8_PERIOD_MS,
        OperatingMode::Ft4 => operating_mode_figures::FT4_PERIOD_MS,
    }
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
    /// A band was taken up, chosen or followed from the radio's dial: none is taken up again, also
    /// while a dial outside every band leaves the station without one ('CL-008-11').
    band_held: bool,
}

/// The slice with one letter, and its station where there is one.
pub(crate) struct Slice {
    pub(crate) station: Option<Station>,
    pub(crate) attached: bool,
    pub(crate) live: bool,
    pub(crate) actual_dial_hz: Option<f64>,
    pub(crate) actual_radio_mode: Option<RadioMode>,
    pub(crate) actual_split: Option<bool>,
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

/// The radio through CAT.
pub(crate) struct Cat {
    pub(crate) port: Port,
    /// When the Close owed was first asked for: its latest end counts from then ('CL-008-06').
    pub(crate) close_asked_ms: Option<i64>,
    /// The serial port has failed.
    pub(crate) gone: bool,
    /// The time Hamlib gives the model for one answer.
    pub(crate) timeout_ms: i64,
    pub(crate) ptt_mic_and_data: bool,
    /// The readings that are unavailable on this link.
    pub(crate) unreadable: Vec<HamlibExchange>,
    /// What cannot be set on this link.
    pub(crate) unsettable: Vec<crate::link::Kept>,
    /// What was set on this link of the values that cannot be read.
    pub(crate) taken: Vec<(crate::link::Kept, crate::link::Value)>,
    /// When each value that is read once in a period was read last.
    pub(crate) read_at: Vec<(crate::link::Kept, i64)>,
    pub(crate) second_vfo_mode_set: bool,
    /// The serial port and the rate at which each model has last answered in this run.
    pub(crate) answered: Vec<(String, String, i64)>,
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
    /// A setting of a kept value is in work: what the radio reports meanwhile is no change made at
    /// the radio ('CL-008-11').
    pub(crate) setting_in_work: bool,

    pub(crate) slices: [Slice; 6],
    pub(crate) slices_lost: Vec<StationLetter>,
    /// The slice count the settings were asked for.
    slice_count_asked: Option<i64>,
    /// currentSlice.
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
            setting_in_work: false,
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
                unreadable: Vec::new(),
                unsettable: Vec::new(),
                taken: Vec::new(),
                read_at: Vec::new(),
                second_vfo_mode_set: false,
                answered: Vec::new(),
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
    pub(crate) fn search_ended(
        &mut self,
        found: Option<RadioChoice>,
        radio_place: Option<RadioPlace>,
    ) {
        self.searched = true;
        self.radio_place = radio_place;
        if let (None, Some(found)) = (&self.settings.radio, &found) {
            self.own_naming = Some(found.clone());
            self.save(vec![SettingChange::Radio(Some(found.clone()))]);
        }
        self.radio_found = found;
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
    }

    /// The radio link is there: the radio has reported a dial frequency.
    pub(crate) fn link_there(&mut self) {
        self.life = Life::Linked;
        self.failures = 0;
        self.first_poll_done = false;
        self.setting_in_work = false;
        self.next_poll_ms = self.now();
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
        self.cat.second_vfo_mode_set = false;
        self.cat.gone = false;
        self.flex.linked = !self.on_cat();
    }

    /// A new link knows nothing of the radio yet ('CL-008-05').
    pub(crate) fn forget_reports(&mut self) {
        for slice in &mut self.slices {
            slice.actual_dial_hz = None;
            slice.actual_radio_mode = None;
            slice.actual_split = None;
        }
        self.transmitter.forget_reports();
    }

    /// The period of the station that counts for what is read once in each ('CL-044-10').
    pub(crate) fn reading_period_ms(&self) -> i64 {
        let of = |letter: StationLetter| self.slice_of(letter).station.as_ref();
        self.current_slice
            .and_then(of)
            .or_else(|| {
                let attached = LETTERS.into_iter().find(|l| self.slice_of(*l).attached);
                attached.and_then(of)
            })
            .map_or(period_ms(OperatingMode::Ft8), |s| {
                period_ms(s.values.operating_mode)
            })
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
                    band_held: false,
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
        if station.band_held {
            return;
        }
        let frequencies = &self.settings.working_frequencies;
        let mode = station.values.operating_mode;
        if let Some((band, dial)) = bands::taken_up(frequencies, mode, kept) {
            station.desired_dial_hz = Some(dial as f64);
            station.band_held = true;
            self.levels.band_became(&band);
            station.band = Some(band);
        }
    }

    /// The dial frequency of the station's band as the working frequencies give it now; without
    /// one the station keeps the one it has.
    fn dial_of_band(&mut self, letter: StationLetter) {
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        let frequencies = &self.settings.working_frequencies;
        let mode = station.values.operating_mode;
        let dial = station
            .band
            .as_deref()
            .and_then(|band| bands::dial_of(frequencies, band, mode));
        if let Some(dial) = dial {
            station.desired_dial_hz = Some(dial as f64);
        }
    }

    pub(crate) fn choose_band(&mut self, letter: StationLetter, choose_band: ChooseBand) {
        let on_air = self.transmitter_requested(letter) || self.transmitter_keyed(letter);
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        let band = choose_band.band;
        let frequencies = &self.settings.working_frequencies;
        let dial = bands::dial_of(frequencies, &band, station.values.operating_mode);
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
        station.band_held = true;
        if station.band.as_ref() != Some(&band) {
            self.levels.band_became(&band);
            station.band = Some(band);
        }
    }

    /// The radio reports the dial of a slice. One that differs from the dial it reported before
    /// and from the desired one is a dial changed at the radio, which the slice twin follows with
    /// its band, but where the link's first poll or a setting in work reads it ('CL-008-11'). A
    /// dial shifted for a split operation is not reported here. Nothing is read while the radio
    /// may be keyed: a dial a FlexRadio reports then is read in the first poll after the release.
    pub(crate) fn dial_reported(&mut self, letter: StationLetter, hz: f64) {
        if self.transmitter.may_be_keyed {
            return;
        }
        let same = |a: f64| (a - hz).abs() < 0.5;
        let judged = self.first_poll_done && !self.setting_in_work;
        let slice = self.slice(letter);
        let before = slice.actual_dial_hz.replace(hz);
        let desired = slice.desired_dial_hz();
        let changed = before.is_some_and(|b| !same(b)) && !desired.is_some_and(same);
        // DebugAid: a new reading that is not the desired dial.
        if desired.is_some_and(|d| !same(d)) && !before.is_some_and(same) {
            let band = slice.band().map(str::to_owned);
            wstx_eventlog::as_station(letter_char(letter), || {
                wstx_eventlog::event!(
                    "dial reading {hz} Hz differs from the desired {desired:?} Hz of band \
                     {band:?}; followed as changed at the radio: {}",
                    judged && changed
                );
            });
        }
        if judged && changed {
            self.follow_dial(letter, hz);
        }
    }

    /// A dial changed at the radio becomes the desired one, and its band, by the limits of ADIF,
    /// the station's band; outside every band the station has none.
    fn follow_dial(&mut self, letter: StationLetter, hz: f64) {
        let Some(station) = &mut self.slices[index(letter)].station else {
            return;
        };
        station.desired_dial_hz = Some(hz);
        station.band_held = true;
        let band = wstx_settings::adif_band_of(hz.round() as i64).map(str::to_owned);
        if station.band != band {
            // DebugAid: the band read from the radio's dial differs from the slice twin's.
            wstx_eventlog::as_station(letter_char(letter), || {
                wstx_eventlog::event!("band {:?} followed to {band:?} of the dial", station.band);
            });
            if let Some(band) = &band {
                self.levels.band_became(band);
            }
            station.band = band;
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
            self.dial_of_band(letter);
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
                self.dial_range,
                &self.tx_ranges,
            ),
            desired_dial_frequency_hz: station.desired_dial_hz,
            actual_dial_frequency_hz: slice.actual_dial_hz,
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

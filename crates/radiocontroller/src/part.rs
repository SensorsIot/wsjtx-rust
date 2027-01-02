//! WsjtRustRadioController::RadioController: the part with its twins, its CodeSeams filled, its
//! values and the items it takes.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_settings::{HamlibRig, RadioChoice, RadioPlace, StationLetter};
use wsjt_rust_transmit::{
    HaltAudio, PassedTimeSeam, ReleaseTransmitter, RequestTransmitter, Tone, TransmitterNeed,
    TransmitterRefusal, Waveform,
};

use crate::audio::{AudioInputSeam, AudioOutputSeam};
use crate::core::Core;
use crate::flex_session::FlexSessionSeam;
use crate::hamlib::HamlibSeam;
use crate::link::LinkCourse;
use crate::port::{
    ChooseBand, HaltTransmitter, SetAttenuator, SetAudioDrive, SetTxPower, SliceLostAnswer,
};
use crate::seams::{
    AudioJournalSeam, RadioLinkLogSeam, ReceiveSeam, SettingsSeam, ShackSeam, SliceTwinTimeSeam,
    TransmitSeam,
};
use crate::serial_ports::{SerialPortEntry, SerialPortsSeam};
use crate::values::{
    FrequencyRange, NamedAudioEndpoints, RadioAbility, RadioControllerSettings, SliceTwinValues,
    StationValues, TransmitterTwinValues,
};

/// The ports of WsjtRustRadioController::RadioController, filled by the entry point.
pub struct RadioControllerSeams {
    /// TransmitterTwin::transmitterSlicePort and transmissionAudioPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// SliceTwin::sliceAudioPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// RadioController::radioHaltPort.
    pub shack: Box<dyn ShackSeam>,
    /// TransmitterTwin::journalPort.
    pub audio_journal: Box<dyn AudioJournalSeam>,
    /// RadioController::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// SliceTwin::sliceTwinTimePort.
    pub slice_twin_time: Box<dyn SliceTwinTimeSeam>,
    /// The passed time; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// CatLink of a radio through CAT; in the product the linked Hamlib.
    pub hamlib: Box<dyn HamlibSeam>,
    /// The local CAT failure log ('CL-008-21').
    pub radio_link_log: Box<dyn RadioLinkLogSeam>,
    /// The PC's serial ports; in the product WindowsSerialPorts.
    pub serial_ports: Box<dyn SerialPortsSeam>,
    /// The PC's input AudioEndpoints; in the product WindowsAudio.
    pub audio_input: Box<dyn AudioInputSeam>,
    /// The PC's output AudioEndpoints; in the product WindowsAudio.
    pub audio_output: Box<dyn AudioOutputSeam>,
    /// CatLink and SliceAudioLink of a FlexRadio; in the product FlexSession over
    /// OperatingSystemFlexRadio.
    pub flex_session: Box<dyn FlexSessionSeam>,
}

/// WsjtRustRadioController::RadioController, with its slice twins and its transmitter twin.
pub struct RadioController {
    core: Rc<RefCell<Core>>,
    link: LinkCourse,
    shown: Shown,
}

/// The values the radio controller lends, as they stood after the last operation.
#[derive(Default)]
struct Shown {
    radio_found: Option<RadioChoice>,
    hamlib_rigs: Vec<HamlibRig>,
    radio_place: Option<RadioPlace>,
    abilities: Vec<RadioAbility>,
    tx_ranges: Vec<FrequencyRange>,
    serial_ports: Vec<SerialPortEntry>,
}

fn renew<T: Clone + PartialEq>(shown: &mut T, value: &T) {
    if shown != value {
        shown.clone_from(value);
    }
}

impl RadioController {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 10;

    /// WsjtRustRadioController::RadioController at the shack's start, with the settings of that
    /// moment. It searches for no radio and makes no RadioLink until `shack_in_service_changed`
    /// gives true ('CL-008-04').
    pub fn new(seams: RadioControllerSeams, settings: RadioControllerSettings) -> Self {
        let core = Rc::new(RefCell::new(Core::new(seams, settings)));
        let mut radio_controller = RadioController {
            link: LinkCourse::new(Rc::clone(&core)),
            core,
            shown: Shown::default(),
        };
        radio_controller.show();
        radio_controller
    }

    /// Takes the radio controller on to the present: the RadioLink, the twins, the audio and every
    /// limit of time. It waits for nothing.
    pub fn run(&mut self) {
        {
            let core = &mut *self.core.borrow_mut();
            core.serve_output();
            core.serve_inputs();
            core.follow_meter_reading();
            core.settle();
        }
        self.link.run();
        self.change(|_| ());
    }

    /// The settings have changed, or a setting was named again with the value it has.
    ///
    /// `named` is true for each AudioEndpoint the SaveShack taken names, also with the same id. One
    /// so named whose format was refused is opened again; one that is open with that id stays as it
    /// is ('CL-008-08', 'CL-009-14'). Without its flag, equal values change nothing.
    ///
    /// Once the shack is in service, a change of the RadioSettings (radio, flex_radio_address,
    /// flex_discovery_address, flex_register_port, gui_client; 'CL-005-02') closes the RadioLink
    /// and connects anew, and a refused AudioEndpoint is opened again with it. One of them with
    /// the value it has connects nothing anew, and the radio controller's own naming of the radio
    /// it found is no such change ('CL-008-04').
    pub fn settings_changed(
        &mut self,
        settings: RadioControllerSettings,
        named: NamedAudioEndpoints,
    ) {
        self.change(|core| core.settings_changed(settings, named));
    }

    /// A change of RadioController::shackInService.
    pub fn shack_in_service_changed(&mut self, shack_in_service: bool) {
        // It is out of service again only at its end, which shack_ends gives.
        if shack_in_service {
            self.change(Core::came_into_service);
        }
    }

    /// RadioHaltPort::haltTransmitter. After it each OwnStation's requests are refused until its
    /// `release_transmitter` with `at_halt` true, also after a halt that comes before the shack is
    /// in service ('CL-008-09').
    pub fn halt_transmitter(&mut self, halt_transmitter: HaltTransmitter) {
        let HaltTransmitter = halt_transmitter;
        self.change(|core| core.halt(TransmitterRefusal::RadioNotReady));
    }

    /// The shack ends: the radio controller goes to closing. It goes on being run until
    /// `link_closed` is true or the shack's own bound has passed ('CL-005-09'): a close may not
    /// end.
    pub fn shack_ends(&mut self) {
        self.change(Core::shack_ends);
    }

    pub fn slice_lost_answer(&mut self, slice_lost_answer: SliceLostAnswer) {
        self.change(|core| core.slice_lost_answer(slice_lost_answer));
    }

    /// A change of the out attributes of SlicePort; the first one gives the OwnStation its slice
    /// twin.
    pub fn station_changed(&mut self, letter: StationLetter, values: StationValues) {
        self.change(|core| core.station_changed(letter, values));
    }

    pub fn choose_band(&mut self, letter: StationLetter, choose_band: ChooseBand) {
        self.change(|core| core.choose_band(letter, choose_band));
    }

    /// BandChoicePort::setAttenuator. What becomes of it stands in SliceTwinValues::attenuator_refusal,
    /// at once or once the radio has been asked ('CL-008-23').
    pub fn set_attenuator(&mut self, letter: StationLetter, set_attenuator: SetAttenuator) {
        self.change(|core| core.set_attenuator(letter, set_attenuator));
    }

    /// A change of TransmitterSlicePort::transmitterNeed, with the new value; every change comes,
    /// also one that the next takes back at once ('CL-009-17').
    pub fn transmitter_need_changed(
        &mut self,
        letter: StationLetter,
        transmitter_need: Option<TransmitterNeed>,
    ) {
        self.change(|core| core.transmitter_need_changed(letter, transmitter_need));
    }

    pub fn request_transmitter(
        &mut self,
        letter: StationLetter,
        request_transmitter: RequestTransmitter,
    ) {
        self.change(|core| core.request_transmitter(letter, request_transmitter));
    }

    /// TransmitterSlicePort::releaseTransmitter. One with `at_halt` true comes at every halt of the
    /// OwnStation, also when it holds nothing; only that one ends the refusals a halt of the
    /// transmitter began ('CL-008-09').
    pub fn release_transmitter(
        &mut self,
        letter: StationLetter,
        release_transmitter: ReleaseTransmitter,
    ) {
        self.change(|core| core.release_transmitter(letter, release_transmitter));
    }

    /// TransmissionAudioPort::waveform. On a FlexRadio it is dropped while 'CL-013-09' is
    /// NotStated: no AudioStarted, no AudioEnded, and the approval stays.
    pub fn waveform(&mut self, letter: StationLetter, waveform: Waveform) {
        self.change(|core| core.waveform(letter, waveform));
    }

    /// TransmissionAudioPort::tone. On a FlexRadio it is dropped while 'CL-013-09' is NotStated: no
    /// AudioStarted, no AudioEnded, and the approval stays.
    pub fn tone(&mut self, letter: StationLetter, tone: Tone) {
        self.change(|core| core.tone(letter, tone));
    }

    pub fn halt_audio(&mut self, letter: StationLetter, halt_audio: HaltAudio) {
        let HaltAudio = halt_audio;
        self.change(|core| core.halt_audio(letter));
    }

    pub fn set_audio_drive(&mut self, set_audio_drive: SetAudioDrive) {
        self.change(|core| core.levels.set_audio_drive(&set_audio_drive));
    }

    pub fn set_tx_power(&mut self, set_tx_power: SetTxPower) {
        self.change(|core| core.levels.set_tx_power(&set_tx_power));
    }

    pub fn radio_found(&self) -> Option<&RadioChoice> {
        self.shown.radio_found.as_ref()
    }

    pub fn radio_differs(&self) -> bool {
        self.core.borrow().radio_differs()
    }

    pub fn no_radio(&self) -> bool {
        self.core.borrow().no_radio()
    }

    /// RadioController::slicesLost: the letters of the slices lost from outside and not answered
    /// yet with `slice_lost_answer` ('CL-008-04').
    pub fn slices_lost(&self) -> Vec<StationLetter> {
        self.core.borrow().slices_lost.clone()
    }

    pub fn slices_offered(&self) -> i64 {
        self.core.borrow().slices_offered()
    }

    /// RadioController::hamlibRigs, in Hamlib's order.
    pub fn hamlib_rigs(&self) -> &[HamlibRig] {
        &self.shown.hamlib_rigs
    }

    pub fn radio_place(&self) -> Option<&RadioPlace> {
        self.shown.radio_place.as_ref()
    }

    pub fn attached_letters(&self) -> Vec<StationLetter> {
        let core = self.core.borrow();
        let mut letters = core.attached();
        letters.retain(|letter| core.slice_of(*letter).live);
        letters
    }

    pub fn retry_after_ms(&self) -> Option<i64> {
        self.core.borrow().retry_after_ms
    }

    /// RadioController::linkClosed: true exactly while no link is open, before the first attempt
    /// and from the end of a close, also that of a link that went missing and of an attempt that
    /// failed, until the next attempt. It is false while a close has not ended ('CL-008-04').
    pub fn link_closed(&self) -> bool {
        self.core.borrow().link_closed
    }

    pub fn abilities(&self) -> &[RadioAbility] {
        &self.shown.abilities
    }

    /// RadioController::dialRange, from the lowest to the highest end of the receive ranges the
    /// radio found last names. None until a radio is found in this run of the shack, and for one
    /// that names no receive range. The transmit ranges still apply ('CL-044-15').
    pub fn dial_range(&self) -> Option<FrequencyRange> {
        self.core.borrow().dial_range
    }

    /// RadioController::txRanges. Empty where the radio names none, and then no band is refused for
    /// it ('CL-044-15').
    pub fn tx_ranges(&self) -> &[FrequencyRange] {
        &self.shown.tx_ranges
    }

    /// CatLink::serialPorts, in their order; empty while they could not be read ('CL-044-22').
    pub fn serial_ports(&self) -> &[SerialPortEntry] {
        &self.shown.serial_ports
    }

    /// The slice twin of the OwnStation; none before the OwnStation's first `station_changed`.
    pub fn slice_twin(&self, letter: StationLetter) -> Option<SliceTwinValues> {
        self.core.borrow().slice_twin(letter)
    }

    /// The transmitter twin.
    pub fn transmitter_twin(&self) -> TransmitterTwinValues {
        self.core.borrow().transmitter_twin()
    }

    /// One operation, with what follows from it at once.
    fn change(&mut self, operation: impl FnOnce(&mut Core)) {
        {
            let core = &mut *self.core.borrow_mut();
            operation(core);
            core.settle();
        }
        self.show();
    }

    fn show(&mut self) {
        let core = self.core.borrow();
        if self.shown.hamlib_rigs.is_empty() {
            self.shown.hamlib_rigs = core.rigs.iter().map(|r| r.rig.clone()).collect();
        }
        renew(&mut self.shown.radio_found, &core.radio_found);
        renew(&mut self.shown.radio_place, &core.radio_place);
        renew(&mut self.shown.abilities, &core.abilities);
        renew(&mut self.shown.tx_ranges, &core.tx_ranges);
        renew(&mut self.shown.serial_ports, &core.serial_ports);
    }
}

//! WstxRadioController::RadioController: the part with its twins, its CodeSeams filled, its values
//! and the items it takes.

use wstx_settings::{HamlibRig, RadioChoice, RadioPlace, StationLetter};
use wstx_transmit::{
    HaltAudio, PassedTimeSeam, ReleaseTransmitter, RequestTransmitter, Tone, TransmitterNeed,
    Waveform,
};

use crate::audio::{AudioInputSeam, AudioOutputSeam};
use crate::flex_session::FlexSessionSeam;
use crate::hamlib::HamlibSeam;
use crate::port::{ChooseBand, HaltTransmitter, SetTxLevel, SetTxPower, SliceLostAnswer};
use crate::seams::{ReceiveSeam, SettingsSeam, ShackSeam, SliceTwinTimeSeam, TransmitSeam};
use crate::serial_ports::{SerialPortEntry, SerialPortsSeam};
use crate::values::{
    FrequencyRange, NamedAudioEndpoints, RadioAbility, RadioControllerSettings, SliceTwinValues,
    StationValues, TransmitterTwinValues,
};

/// The ports of WstxRadioController::RadioController, filled by the entry point.
pub struct RadioControllerSeams {
    /// TransmitterTwin::transmitterSlicePort and transmissionAudioPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// SliceTwin::sliceAudioPort.
    pub receive: Box<dyn ReceiveSeam>,
    /// RadioController::radioHaltPort.
    pub shack: Box<dyn ShackSeam>,
    /// RadioController::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// SliceTwin::sliceTwinTimePort.
    pub slice_twin_time: Box<dyn SliceTwinTimeSeam>,
    /// The passed time; in the product OperatingSystemPassedTime.
    pub passed_time: Box<dyn PassedTimeSeam>,
    /// CatLink of a radio through CAT; in the product the linked Hamlib.
    pub hamlib: Box<dyn HamlibSeam>,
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

/// WstxRadioController::RadioController, with its slice twins and its transmitter twin.
pub struct RadioController {}

impl RadioController {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 10;

    /// WstxRadioController::RadioController at the shack's start, with the settings of that moment.
    /// It searches for no radio and makes no radio link until `shack_in_service_changed` gives true
    /// ('CL-008-04').
    pub fn new(seams: RadioControllerSeams, settings: RadioControllerSettings) -> Self {
        let _ = (seams, settings);
        todo!()
    }

    /// Takes the radio controller on to the present: the radio link, the twins, the audio and every
    /// limit of time. It waits for nothing.
    pub fn run(&mut self) {
        todo!()
    }

    /// The settings have changed, or a setting was named again with the value it has.
    ///
    /// `named` is true for each AudioEndpoint the SaveShack taken names, also with the same id. One
    /// so named whose format was refused is opened again; one that is open with that id stays as it
    /// is ('CL-008-08', 'CL-009-14'). Without its flag, equal values change nothing.
    ///
    /// Once the shack is in service, a change of a radio setting (radio, flex_radio_address,
    /// flex_discovery_address, flex_register_port, gui_client; 'CL-005-02') closes the radio link
    /// and connects anew, and a refused AudioEndpoint is opened again with it. A radio setting with
    /// the value it has connects nothing anew, and the radio controller's own naming of the radio
    /// it found is no such change ('CL-008-04').
    pub fn settings_changed(
        &mut self,
        settings: RadioControllerSettings,
        named: NamedAudioEndpoints,
    ) {
        let _ = (settings, named);
        todo!()
    }

    /// A change of RadioController::shackInService.
    pub fn shack_in_service_changed(&mut self, shack_in_service: bool) {
        let _ = shack_in_service;
        todo!()
    }

    /// RadioHaltPort::haltTransmitter. After it each station's requests are refused until its
    /// `release_transmitter` with `at_halt` true, also after a halt that comes before the shack is
    /// in service ('CL-008-09').
    pub fn halt_transmitter(&mut self, halt_transmitter: HaltTransmitter) {
        let _ = halt_transmitter;
        todo!()
    }

    /// The shack ends: the radio controller goes to closing. It goes on being run until
    /// `link_closed` is true or the shack's own bound has passed ('CL-005-09'): a close may not
    /// end.
    pub fn shack_ends(&mut self) {
        todo!()
    }

    /// RadioControllerPort::sliceLostAnswer.
    pub fn slice_lost_answer(&mut self, slice_lost_answer: SliceLostAnswer) {
        let _ = slice_lost_answer;
        todo!()
    }

    /// A change of the out attributes of SlicePort; the first one gives the station its slice twin.
    pub fn station_changed(&mut self, letter: StationLetter, values: StationValues) {
        let _ = (letter, values);
        todo!()
    }

    /// BandChoicePort::chooseBand.
    pub fn choose_band(&mut self, letter: StationLetter, choose_band: ChooseBand) {
        let _ = (letter, choose_band);
        todo!()
    }

    /// A change of TransmitterSlicePort::transmitterNeed, with the new value; every change comes,
    /// also one that the next takes back at once ('CL-009-17').
    pub fn transmitter_need_changed(
        &mut self,
        letter: StationLetter,
        transmitter_need: Option<TransmitterNeed>,
    ) {
        let _ = (letter, transmitter_need);
        todo!()
    }

    /// TransmitterSlicePort::requestTransmitter.
    pub fn request_transmitter(
        &mut self,
        letter: StationLetter,
        request_transmitter: RequestTransmitter,
    ) {
        let _ = (letter, request_transmitter);
        todo!()
    }

    /// TransmitterSlicePort::releaseTransmitter. One with `at_halt` true comes at every halt of the
    /// station, also when it holds nothing; only that one ends the refusals a halt of the
    /// transmitter began ('CL-008-09').
    pub fn release_transmitter(
        &mut self,
        letter: StationLetter,
        release_transmitter: ReleaseTransmitter,
    ) {
        let _ = (letter, release_transmitter);
        todo!()
    }

    /// TransmissionAudioPort::waveform. On a FlexRadio it is dropped while 'CL-013-09' is
    /// NotStated: no AudioStarted, no AudioEnded, and the approval stays.
    pub fn waveform(&mut self, letter: StationLetter, waveform: Waveform) {
        let _ = (letter, waveform);
        todo!()
    }

    /// TransmissionAudioPort::tone. On a FlexRadio it is dropped while 'CL-013-09' is NotStated: no
    /// AudioStarted, no AudioEnded, and the approval stays.
    pub fn tone(&mut self, letter: StationLetter, tone: Tone) {
        let _ = (letter, tone);
        todo!()
    }

    /// TransmissionAudioPort::haltAudio.
    pub fn halt_audio(&mut self, letter: StationLetter, halt_audio: HaltAudio) {
        let _ = (letter, halt_audio);
        todo!()
    }

    /// TransmitterStatusPort::setTxLevel.
    pub fn set_tx_level(&mut self, set_tx_level: SetTxLevel) {
        let _ = set_tx_level;
        todo!()
    }

    /// TransmitterStatusPort::setTxPower.
    pub fn set_tx_power(&mut self, set_tx_power: SetTxPower) {
        let _ = set_tx_power;
        todo!()
    }

    /// RadioController::radioFound.
    pub fn radio_found(&self) -> Option<&RadioChoice> {
        todo!()
    }

    /// RadioController::radioDiffers.
    pub fn radio_differs(&self) -> bool {
        todo!()
    }

    /// RadioController::noRadio.
    pub fn no_radio(&self) -> bool {
        todo!()
    }

    /// RadioController::slicesLost: the letters of the slices lost from outside and not answered
    /// yet with `slice_lost_answer` ('CL-008-04').
    pub fn slices_lost(&self) -> Vec<StationLetter> {
        todo!()
    }

    /// RadioController::slicesOffered.
    pub fn slices_offered(&self) -> i64 {
        todo!()
    }

    /// RadioController::hamlibRigs, in Hamlib's order.
    pub fn hamlib_rigs(&self) -> &[HamlibRig] {
        todo!()
    }

    /// RadioController::radioPlace.
    pub fn radio_place(&self) -> Option<&RadioPlace> {
        todo!()
    }

    /// RadioController::attachedLetters.
    pub fn attached_letters(&self) -> Vec<StationLetter> {
        todo!()
    }

    /// RadioController::retryAfterMs.
    pub fn retry_after_ms(&self) -> Option<i64> {
        todo!()
    }

    /// RadioController::linkClosed: true exactly while no link is open, before the first attempt
    /// and from the end of a close, also that of a link that went missing and of an attempt that
    /// failed, until the next attempt. It is false while a close has not ended ('CL-008-04').
    pub fn link_closed(&self) -> bool {
        todo!()
    }

    /// RadioController::abilities.
    pub fn abilities(&self) -> &[RadioAbility] {
        todo!()
    }

    /// RadioController::dialRange, from the lowest to the highest end of the receive ranges the
    /// radio found last names. None until a radio is found in this run of the shack, and for one
    /// that names no receive range; no band is then outsideRadio for it ('CL-044-15').
    pub fn dial_range(&self) -> Option<FrequencyRange> {
        todo!()
    }

    /// RadioController::txRanges. Empty where the radio names none, and then no band is refused for
    /// it ('CL-044-15').
    pub fn tx_ranges(&self) -> &[FrequencyRange] {
        todo!()
    }

    /// CatLink::serialPorts, in their order; empty while they could not be read ('CL-044-22').
    pub fn serial_ports(&self) -> &[SerialPortEntry] {
        todo!()
    }

    /// The slice twin of the station; none before the station's first `station_changed`.
    pub fn slice_twin(&self, letter: StationLetter) -> Option<SliceTwinValues> {
        let _ = letter;
        todo!()
    }

    /// The transmitter twin.
    pub fn transmitter_twin(&self) -> TransmitterTwinValues {
        todo!()
    }
}

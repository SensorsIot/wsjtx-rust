//! WstxShack::OwnStation: its life, its operating strategy, its Auto switch, its activity in force
//! and the state it keeps ('CL-063-03', 'CL-081-01', 'CL-024-06', 'CL-008-07', 'CL-045-01').
//!
//! The parts of the station stand behind its CodeSeams. Which of Auto and the manual selector is
//! there follows StationValue::AutoOn (autoOrManual): the entry point makes the one and drops the
//! other.

use wstx_radiocontroller::HaltCause;
use wstx_receive::PeriodParity;
use wstx_settings::{
    Activity, Contest, OperatingMode, OperatingStrategy, StationLetter, StationRecord,
};
use wstx_ui::{
    OffReason, OperatingModeRefused, SetAuto, SetLogFields, SetOperatingMode, SetOperatingStrategy,
    SetSpecialActivity, StrategySelectionRefused, TransmitCondition,
};

/// The CodeSeams of WstxShack::OwnStation, filled by the entry point.
pub struct StationSeams {
    /// What the station reads of OwnStation::receive.
    pub receive: Box<dyn ReceiveSeam>,
    /// What the station reads of OwnStation::transmit.
    pub transmit: Box<dyn TransmitSeam>,
    /// What the station reads of and orders OwnStation::qso.
    pub qso: Box<dyn StationQsoSeam>,
    /// OwnStation::settingsPort.
    pub settings: Box<dyn StationSettingsSeam>,
    /// The readers of what the station owns.
    pub readers: Box<dyn StationReadersSeam>,
}

/// WstxReceive::Receive, as its station reads it.
pub trait ReceiveSeam {
    /// Receive::sliceAudioPort.sliceLive.
    fn slice_live(&self) -> bool;
    /// Receive::receiveReady.
    fn receive_ready(&self) -> bool;
    /// Receive::rxOffset, in Hz.
    fn rx_offset_hz(&self) -> i64;
}

/// WstxTransmit::Transmit, as its station reads it: the values the radio thread last published
/// (TransmitValues).
pub trait TransmitSeam {
    /// Transmit::onAir; false while the values are of before an emergency halt the station took.
    fn on_air(&self) -> bool;
    /// Transmit::tuneOn; false while the values are of before an emergency halt the station took,
    /// so that a Tune this halt ends does not take the station to transmit again.
    fn tune_on(&self) -> bool;
    /// Transmit::txOffset, in Hz.
    fn tx_offset_hz(&self) -> f64;
}

/// WstxQSO::QSO, as its station uses it. It is there from the station's start on, also while no QSO
/// is in progress.
pub trait StationQsoSeam {
    /// QSO::aPrioriContext.qsoActive.
    fn qso_active(&self) -> bool;
    /// QSO::started.
    fn started(&self) -> bool;
    /// HaltQSO.
    fn halt_qso(&mut self);
}

/// WstxSettings::SettingsPort over stationSettings.
pub trait StationSettingsSeam {
    /// SettingsPort::operatingStrategies, of the same published settings as Auto reads at this
    /// moment: the station's selected strategy takes its keys from them.
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    /// SettingsPort::selectedContest, the contest selected for the shack.
    fn selected_contest(&self) -> Option<Contest>;
    /// The record of the letter in SettingsPort::stationRecords.
    fn station_record(&self, letter: StationLetter) -> Option<StationRecord>;
    /// SettingsPort::retainTxPower.
    fn retain_tx_power(&self) -> bool;
    /// SettingsPort::retainPropagationMode.
    fn retain_propagation_mode(&self) -> bool;
    /// The UpdateEntry of the station's record, a part's own request.
    fn update_station_record(&mut self, record: StationRecord);
}

/// The readers of the attributes the station owns: its parts, its StationUI, its slice twin, the
/// settings, the shack log and the shack.
pub trait StationReadersSeam {
    /// The value has changed; it is read from the station after the call.
    fn changed(&mut self, value: StationValue);
    /// transmitAllowed, for transmit and receive, each with its value and in order. Each false is a
    /// halt to transmit ('CL-009-16'). The station gives one at every emergency halt, when its slice
    /// is gone, which a change of the radio settings brings too, and at ShutDownStation, also when
    /// it was false already ('CL-008-20').
    fn transmit_allowed(&mut self, transmit_allowed: bool);
}

/// The attributes the station owns, but transmitAllowed, which StationReadersSeam::transmit_allowed
/// gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationValue {
    /// operatingMode.
    OperatingMode,
    /// band.
    Band,
    /// selectedStrategy.
    SelectedStrategy,
    /// specialActivity.
    SpecialActivity,
    /// qsoExchange.
    QsoExchange,
    /// txPower.
    TxPower,
    /// propagationMode.
    PropagationMode,
    /// activityInForce.
    ActivityInForce,
    /// autoOn.
    AutoOn,
    /// offReason.
    OffReason,
    /// emergencyHaltCause.
    EmergencyHaltCause,
    /// transmitCondition.
    TransmitCondition,
    /// ownParity.
    OwnParity,
    /// lastTransmissionStartMs.
    LastTransmissionStartMs,
    /// previousRr73Ms.
    PreviousRr73Ms,
    /// foxVerifiedMinuteMs.
    FoxVerifiedMinuteMs,
    /// inShutdown.
    InShutdown,
}

/// OwnStation::life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLife {
    /// startup.
    Startup,
    /// receive.
    Receive,
    /// transmit.
    Transmit,
    /// shutdown.
    Shutdown,
}

/// WstxShack::OwnStation.
pub struct OwnStation {
    _seams: StationSeams,
}

impl OwnStation {
    /// WstxShack::OwnStation at the shack's start: it takes up the record of its letter.
    pub fn new(letter: StationLetter, seams: StationSeams) -> Self {
        todo!()
    }

    /// Takes the changes of receive, transmit and the QSO that move its life and its record. To be
    /// called after each call of one of them, and at each change of the values of transmit.
    pub fn run(&mut self) {
        todo!()
    }

    /// SettingsPort::operatingStrategies or SettingsPort::selectedContest has changed.
    pub fn settings_changed(&mut self) {
        todo!()
    }

    /// SlicePort::band, as the slice twin gives it.
    pub fn band_changed(&mut self, band: Option<String>) {
        todo!()
    }

    /// OperatingModePort::setOperatingMode.
    pub fn set_operating_mode(
        &mut self,
        set_operating_mode: SetOperatingMode,
    ) -> Result<(), OperatingModeRefused> {
        todo!()
    }

    /// StrategySelectionPort::setOperatingStrategy. A name no strategy of the settings has changes
    /// nothing and is no refusal ('CL-063-03').
    pub fn set_operating_strategy(
        &mut self,
        set_operating_strategy: SetOperatingStrategy,
    ) -> Result<(), StrategySelectionRefused> {
        todo!()
    }

    /// StrategySelectionPort::setSpecialActivity.
    pub fn set_special_activity(
        &mut self,
        set_special_activity: SetSpecialActivity,
    ) -> Result<(), StrategySelectionRefused> {
        todo!()
    }

    /// StrategySelectionPort::setLogFields.
    pub fn set_log_fields(
        &mut self,
        set_log_fields: SetLogFields,
    ) -> Result<(), StrategySelectionRefused> {
        todo!()
    }

    /// AutoPort::setAuto.
    pub fn set_auto(&mut self, set_auto: SetAuto) {
        todo!()
    }

    /// EmergencyHaltPort::haltGiven.
    pub fn emergency_halt(&mut self, halt_cause: HaltCause) {
        todo!()
    }

    /// ShutDownStation.
    pub fn shut_down_station(&mut self) {
        todo!()
    }

    /// The QSO sets ownParity.
    pub fn own_parity_set(&mut self, own_parity: PeriodParity) {
        todo!()
    }

    /// The QSO sets lastTransmissionStartMs.
    pub fn last_transmission_start_set(&mut self, last_transmission_start_ms: i64) {
        todo!()
    }

    /// The QSO sets previousRr73Ms.
    pub fn previous_rr73_set(&mut self, previous_rr73_ms: i64) {
        todo!()
    }

    /// The QSO sets foxVerifiedMinuteMs; absent when the Hound ends.
    pub fn fox_verified_minute_set(&mut self, fox_verified_minute_ms: Option<i64>) {
        todo!()
    }

    /// letter.
    pub fn letter(&self) -> StationLetter {
        todo!()
    }

    /// life.
    pub fn life(&self) -> StationLife {
        todo!()
    }

    /// inShutdown.
    pub fn in_shutdown(&self) -> bool {
        todo!()
    }

    /// operatingMode.
    pub fn operating_mode(&self) -> OperatingMode {
        todo!()
    }

    /// band.
    pub fn band(&self) -> Option<&str> {
        todo!()
    }

    /// selectedStrategy, also while a contest is selected for the shack. It has the keys
    /// StationSettingsSeam::operating_strategies gives it at the same moment.
    pub fn selected_strategy(&self) -> &OperatingStrategy {
        todo!()
    }

    /// specialActivity.
    pub fn special_activity(&self) -> Activity {
        todo!()
    }

    /// qsoExchange.
    pub fn qso_exchange(&self) -> Option<&str> {
        todo!()
    }

    /// txPower.
    pub fn tx_power(&self) -> Option<&str> {
        todo!()
    }

    /// propagationMode.
    pub fn propagation_mode(&self) -> Option<&str> {
        todo!()
    }

    /// activityInForce.
    pub fn activity_in_force(&self) -> Activity {
        todo!()
    }

    /// autoOn.
    pub fn auto_on(&self) -> bool {
        todo!()
    }

    /// offReason.
    pub fn off_reason(&self) -> Option<OffReason> {
        todo!()
    }

    /// transmitAllowed.
    pub fn transmit_allowed(&self) -> bool {
        todo!()
    }

    /// emergencyHaltCause.
    pub fn emergency_halt_cause(&self) -> Option<HaltCause> {
        todo!()
    }

    /// transmitCondition.
    pub fn transmit_condition(&self) -> TransmitCondition {
        todo!()
    }

    /// ownParity.
    pub fn own_parity(&self) -> PeriodParity {
        todo!()
    }

    /// lastTransmissionStartMs.
    pub fn last_transmission_start_ms(&self) -> Option<i64> {
        todo!()
    }

    /// previousRr73Ms.
    pub fn previous_rr73_ms(&self) -> Option<i64> {
        todo!()
    }

    /// foxVerifiedMinuteMs.
    pub fn fox_verified_minute_ms(&self) -> Option<i64> {
        todo!()
    }
}

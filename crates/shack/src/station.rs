//! WsjtRustShack::OwnStation: its life, its operating strategy, its Auto switch, its activity in
//! force and the state it keeps ('CL-063-03', 'CL-081-01', 'CL-024-06', 'CL-008-07', 'CL-045-01').
//!
//! The parts of the station stand behind its CodeSeams. Whether Auto is there follows
//! StationValue::AutoOn (autoWhileOn): the entry point makes it and drops it.

use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_receive::PeriodParity;
use wsjt_rust_settings::{
    builtin_operating_strategies, Activity, Contest, OperatingMode, OperatingStrategy,
    StationLetter, StationRecord, WhatRuns,
};
use wsjt_rust_ui::{
    OffReason, OperatingModeRefused, SetAuto, SetLogFields, SetOperatingMode, SetOperatingStrategy,
    SetSpecialActivity, StrategySelectionRefused, TransmitCondition,
};

/// The CodeSeams of WsjtRustShack::OwnStation, filled by the entry point.
pub struct StationSeams {
    /// What the station reads of OwnStation::receive.
    pub receive: Box<dyn ReceiveSeam>,
    /// What the station reads of OwnStation::transmit.
    pub transmit: Box<dyn TransmitSeam>,
    /// What the station reads of and orders OwnStation::qso.
    pub qso: Box<dyn StationQsoSeam>,
    /// What the station reads of OwnStation::ranking.
    pub ranking: Box<dyn RankingSeam>,
    /// OwnStation::settingsPort.
    pub settings: Box<dyn StationSettingsSeam>,
    /// The readers of what the station owns.
    pub readers: Box<dyn StationReadersSeam>,
}

/// WsjtRustReceive::Receive, as its station reads it.
pub trait ReceiveSeam {
    fn slice_live(&self) -> bool;
    fn receive_ready(&self) -> bool;
    /// Receive::rxOffset, in Hz.
    fn rx_offset_hz(&self) -> i64;
}

/// WsjtRustTransmit::Transmit, as its station reads it: the values the radio thread last published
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

/// WsjtRustQSO::QSO, as its station uses it. It is there from the station's start on, also while no
/// QSO is in progress.
pub trait StationQsoSeam {
    fn qso_active(&self) -> bool;
    fn halt_qso(&mut self);
}

/// WsjtRustRanking::Ranking, as its station reads it.
pub trait RankingSeam {
    /// Ranking::ignoreList; before ranking is there, the one of the station's record.
    fn ignore_list(&self) -> Vec<String>;
}

/// WsjtRustSettings::SettingsPort over stationSettings.
pub trait StationSettingsSeam {
    /// SettingsPort::operatingStrategies, of the same published settings as Auto reads at this
    /// moment: the station's selected strategy takes its keys from them.
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    /// SettingsPort::selectedContest, the contest selected for the shack.
    fn selected_contest(&self) -> Option<Contest>;
    /// The record of the letter in SettingsPort::stationRecords.
    fn station_record(&self, letter: StationLetter) -> Option<StationRecord>;
    fn retain_tx_power(&self) -> bool;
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
    /// is gone, which a change of the RadioSettings brings too, and at ShutDownStation, also when
    /// it was false already ('CL-008-20').
    fn transmit_allowed(&mut self, transmit_allowed: bool);
    /// OwnStation::journalPort, StationJournalPort::stationHalted: each halt, before what it does.
    /// The port's actDone comes from the thread of the station, which gives the acts to their
    /// owners.
    fn station_halted(&mut self, station_halted: StationHalted);
}

/// An act of the operator or an agent, and what came of it ('CL-081-02').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActDone {
    /// The act in words, with the message it was on.
    pub act: String,
    pub outcome: ActOutcome,
    /// The owner's reason, as its answer gives it; present with `Refused` alone.
    pub refusal_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActOutcome {
    Taken,
    /// Also of a message that the station has not ('CL-003-08').
    Refused,
    /// Auto is on ('CL-039-35').
    HeldBack,
    /// Dropped at an emergency halt ('CL-008-20'), or in the station's shutdown.
    DroppedAtHalt,
}

/// The station has halted its QSO and its transmit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StationHalted {
    pub station_halt: StationHalt,
    /// Present with `EmergencyHalt` alone.
    pub halt_cause: Option<HaltCause>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationHalt {
    EmergencyHalt,
    SliceGone,
    Shutdown,
}

/// The attributes the station owns, but transmitAllowed, which StationReadersSeam::transmit_allowed
/// gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationValue {
    OperatingMode,
    Band,
    SelectedStrategy,
    SpecialActivity,
    QsoExchange,
    TxPower,
    PropagationMode,
    ActivityInForce,
    AutoOn,
    OffReason,
    EmergencyHaltCause,
    TransmitCondition,
    OwnParity,
    LastTransmissionStartMs,
    PreviousRr73Ms,
    FoxVerifiedMinuteMs,
    InShutdown,
}

/// OwnStation::life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLife {
    Startup,
    Receive,
    Transmit,
    Shutdown,
}

/// The offset a station starts with when it has no record.
pub(crate) const FIRST_OFFSET_HZ: i64 = 1500;

pub struct OwnStation {
    seams: StationSeams,
    letter: StationLetter,
    life: StationLife,
    own: Own,
    /// The band of the record: the one the slice twin last gave, before the first the kept one. So
    /// a record sent while there is no band keeps the band it has.
    record_band: Option<String>,
    transmit_allowed: bool,
    /// The contest's activity while one is selected for the shack.
    contest_activity: Option<Activity>,
    /// What the readers were last told.
    told: Told,
    /// The record as last sent, or as taken up.
    sent: StationRecord,
}

/// What the station owns but its life.
struct Own {
    operating_mode: OperatingMode,
    band: Option<String>,
    selected_strategy: OperatingStrategy,
    special_activity: Activity,
    qso_exchange: Option<String>,
    tx_power: Option<String>,
    propagation_mode: Option<String>,
    auto_on: bool,
    off_reason: Option<OffReason>,
    emergency_halt_cause: Option<HaltCause>,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
    fox_verified_minute_ms: Option<i64>,
}

/// Every value of StationValue, as the readers know it.
#[derive(Clone, PartialEq)]
struct Told {
    operating_mode: OperatingMode,
    band: Option<String>,
    selected_strategy: OperatingStrategy,
    special_activity: Activity,
    qso_exchange: Option<String>,
    tx_power: Option<String>,
    propagation_mode: Option<String>,
    activity_in_force: Activity,
    auto_on: bool,
    off_reason: Option<OffReason>,
    emergency_halt_cause: Option<HaltCause>,
    transmit_condition: TransmitCondition,
    own_parity: PeriodParity,
    last_transmission_start_ms: Option<i64>,
    previous_rr73_ms: Option<i64>,
    fox_verified_minute_ms: Option<i64>,
    in_shutdown: bool,
}

impl OwnStation {
    /// WsjtRustShack::OwnStation at the shack's start: it takes up the record of its letter.
    pub fn new(letter: StationLetter, seams: StationSeams) -> Self {
        let strategies = seams.settings.operating_strategies();
        let kept = seams
            .settings
            .station_record(letter)
            .unwrap_or_else(|| first_record(letter, &strategies));
        let own = Own {
            operating_mode: kept.operating_mode,
            band: None,
            selected_strategy: strategy_named(&strategies, &kept.selected_strategy_name)
                .unwrap_or_else(|| default_strategy(&strategies)),
            special_activity: kept.special_activity,
            qso_exchange: kept.qso_exchange,
            tx_power: kept.tx_power.filter(|_| seams.settings.retain_tx_power()),
            propagation_mode: kept
                .propagation_mode
                .filter(|_| seams.settings.retain_propagation_mode()),
            auto_on: false,
            off_reason: None,
            emergency_halt_cause: None,
            own_parity: PeriodParity::Odd,
            last_transmission_start_ms: None,
            previous_rr73_ms: None,
            fox_verified_minute_ms: None,
        };
        let contest_activity = contest_activity(&seams);
        let told = told(&own, contest_activity, false, false, StationLife::Startup);
        let mut station = Self {
            letter,
            life: StationLife::Startup,
            sent: first_record(letter, &strategies),
            own,
            record_band: kept.band,
            transmit_allowed: false,
            contest_activity,
            told,
            seams,
        };
        station.sent = station.record();
        station.told = station.values();
        station
    }

    /// Takes the changes of receive, transmit, ranking and the QSO that move its life and its
    /// record. To be called after each call of one of them, and at each change of the values of
    /// transmit.
    pub fn run(&mut self) {
        loop {
            let slice_live = self.seams.receive.slice_live();
            match self.life {
                StationLife::Startup if slice_live => self.life = StationLife::Receive,
                StationLife::Receive | StationLife::Transmit if !slice_live => {
                    self.tell_halt(StationHalt::SliceGone, None);
                    self.halt_transmit();
                    self.seams.qso.halt_qso();
                    self.life = StationLife::Startup;
                }
                StationLife::Receive
                    if self.seams.qso.qso_active() || self.seams.transmit.tune_on() =>
                {
                    self.life = StationLife::Transmit;
                    self.own.emergency_halt_cause = None;
                    self.transmit_allowed = true;
                    self.seams.readers.transmit_allowed(true);
                }
                StationLife::Transmit
                    if !(self.seams.qso.qso_active()
                        || self.seams.transmit.tune_on()
                        || self.seams.transmit.on_air()) =>
                {
                    self.life = StationLife::Receive;
                    self.halt_transmit();
                }
                _ => break,
            }
        }
        self.tell();
    }

    /// SettingsPort::operatingStrategies or SettingsPort::selectedContest has changed.
    pub fn settings_changed(&mut self) {
        let strategies = self.seams.settings.operating_strategies();
        if let Some(strategy) = strategy_named(&strategies, &self.own.selected_strategy.name) {
            self.own.selected_strategy = strategy;
        }
        self.contest_activity = contest_activity(&self.seams);
        self.tell();
    }

    /// SlicePort::band, as the slice twin gives it.
    pub fn band_changed(&mut self, band: Option<String>) {
        if band.is_some() {
            // The first band of a station that keeps none is the one the slice twin takes up at
            // the start (CL-045-01): no change, so the record waits for the next one.
            if self.record_band.is_none() {
                self.sent.band.clone_from(&band);
            }
            self.record_band.clone_from(&band);
        }
        self.own.band = band;
        self.tell();
    }

    // WSJT-X applyBandChange disarms a repeated response without a general QSO lock
    // on band or mode changes. Both choices here must leave a live QSO on the band
    // and protocol its other station expects. The slice twin checks the band.
    pub fn set_operating_mode(
        &mut self,
        set_operating_mode: SetOperatingMode,
    ) -> Result<(), OperatingModeRefused> {
        if self.in_shutdown() || set_operating_mode.operating_mode == self.own.operating_mode {
            return Ok(());
        }
        if let Some(what_runs) = self.what_runs() {
            return Err(OperatingModeRefused { what_runs });
        }
        self.own.operating_mode = set_operating_mode.operating_mode;
        self.tell();
        Ok(())
    }

    /// StrategySelectionPort::setOperatingStrategy. A name no strategy of the settings has changes
    /// nothing and is no refusal ('CL-063-03').
    pub fn set_operating_strategy(
        &mut self,
        set_operating_strategy: SetOperatingStrategy,
    ) -> Result<(), StrategySelectionRefused> {
        self.take_selection(|station| {
            let strategies = station.seams.settings.operating_strategies();
            if let Some(strategy) = strategy_named(&strategies, &set_operating_strategy.name) {
                station.own.selected_strategy = strategy;
            }
        })
    }

    pub fn set_special_activity(
        &mut self,
        set_special_activity: SetSpecialActivity,
    ) -> Result<(), StrategySelectionRefused> {
        self.take_selection(|station| {
            station.own.special_activity = set_special_activity.special_activity;
            station.own.qso_exchange = set_special_activity.qso_exchange;
        })
    }

    pub fn set_log_fields(
        &mut self,
        set_log_fields: SetLogFields,
    ) -> Result<(), StrategySelectionRefused> {
        self.take_selection(|station| {
            station.own.tx_power = set_log_fields.tx_power;
            station.own.propagation_mode = set_log_fields.propagation_mode;
        })
    }

    pub fn set_auto(&mut self, set_auto: SetAuto) {
        if self.in_shutdown() || set_auto.on == self.own.auto_on {
            return;
        }
        self.own.auto_on = set_auto.on;
        if set_auto.on {
            self.own.off_reason = None;
        } else {
            self.own.off_reason = Some(OffReason::OffByOperator);
        }
        self.tell();
    }

    /// EmergencyHaltPort::haltGiven.
    pub fn emergency_halt(&mut self, halt_cause: HaltCause) {
        if self.in_shutdown() {
            return;
        }
        self.tell_halt(StationHalt::EmergencyHalt, Some(halt_cause));
        self.halt_transmit();
        if self.life == StationLife::Transmit {
            self.life = StationLife::Receive;
        }
        self.own.emergency_halt_cause = Some(halt_cause);
        if self.own.auto_on {
            self.own.off_reason = Some(OffReason::OffByEmergencyHalt);
        }
        self.own.auto_on = false;
        self.seams.qso.halt_qso();
        self.tell();
    }

    pub fn shut_down_station(&mut self) {
        if self.in_shutdown() {
            return;
        }
        self.tell_halt(StationHalt::Shutdown, None);
        self.halt_transmit();
        self.seams.qso.halt_qso();
        self.life = StationLife::Shutdown;
        self.tell();
    }

    /// The QSO sets ownParity.
    pub fn own_parity_set(&mut self, own_parity: PeriodParity) {
        self.own.own_parity = own_parity;
        self.tell();
    }

    /// The QSO sets lastTransmissionStartMs.
    pub fn last_transmission_start_set(&mut self, last_transmission_start_ms: i64) {
        self.own.last_transmission_start_ms = Some(last_transmission_start_ms);
        self.tell();
    }

    /// The QSO sets previousRr73Ms.
    pub fn previous_rr73_set(&mut self, previous_rr73_ms: i64) {
        self.own.previous_rr73_ms = Some(previous_rr73_ms);
        self.tell();
    }

    /// The QSO sets foxVerifiedMinuteMs; absent when the Hound ends.
    pub fn fox_verified_minute_set(&mut self, fox_verified_minute_ms: Option<i64>) {
        self.own.fox_verified_minute_ms = fox_verified_minute_ms;
        self.tell();
    }

    pub fn letter(&self) -> StationLetter {
        self.letter
    }

    pub fn life(&self) -> StationLife {
        self.life
    }

    pub fn in_shutdown(&self) -> bool {
        self.life == StationLife::Shutdown
    }

    pub fn operating_mode(&self) -> OperatingMode {
        self.own.operating_mode
    }

    pub fn band(&self) -> Option<&str> {
        self.own.band.as_deref()
    }

    /// selectedStrategy, also while a contest is selected for the shack. It has the keys
    /// StationSettingsSeam::operating_strategies gives it at the same moment.
    pub fn selected_strategy(&self) -> &OperatingStrategy {
        &self.own.selected_strategy
    }

    pub fn special_activity(&self) -> Activity {
        self.own.special_activity
    }

    pub fn qso_exchange(&self) -> Option<&str> {
        self.own.qso_exchange.as_deref()
    }

    pub fn tx_power(&self) -> Option<&str> {
        self.own.tx_power.as_deref()
    }

    pub fn propagation_mode(&self) -> Option<&str> {
        self.own.propagation_mode.as_deref()
    }

    pub fn activity_in_force(&self) -> Activity {
        activity_in_force(&self.own, self.contest_activity)
    }

    pub fn auto_on(&self) -> bool {
        self.own.auto_on
    }

    pub fn off_reason(&self) -> Option<OffReason> {
        self.own.off_reason
    }

    pub fn transmit_allowed(&self) -> bool {
        self.transmit_allowed
    }

    pub fn emergency_halt_cause(&self) -> Option<HaltCause> {
        self.own.emergency_halt_cause
    }

    pub fn transmit_condition(&self) -> TransmitCondition {
        transmit_condition(
            &self.own,
            self.transmit_allowed,
            self.seams.receive.slice_live(),
        )
    }

    pub fn own_parity(&self) -> PeriodParity {
        self.own.own_parity
    }

    pub fn last_transmission_start_ms(&self) -> Option<i64> {
        self.own.last_transmission_start_ms
    }

    pub fn previous_rr73_ms(&self) -> Option<i64> {
        self.own.previous_rr73_ms
    }

    pub fn fox_verified_minute_ms(&self) -> Option<i64> {
        self.own.fox_verified_minute_ms
    }

    /// A `false` of transmitAllowed goes out also after a `false`: each is a halt to transmit.
    fn halt_transmit(&mut self) {
        self.transmit_allowed = false;
        self.seams.readers.transmit_allowed(false);
    }

    fn tell_halt(&mut self, station_halt: StationHalt, halt_cause: Option<HaltCause>) {
        self.seams.readers.station_halted(StationHalted {
            station_halt,
            halt_cause,
        });
    }

    /// What runs and uses the operatingMode ('CL-119-09').
    fn what_runs(&self) -> Option<WhatRuns> {
        if self.own.auto_on {
            Some(WhatRuns::Auto)
        } else if self.seams.qso.qso_active() {
            Some(WhatRuns::Qso)
        } else if self.seams.transmit.tune_on() {
            Some(WhatRuns::Tune)
        } else if self.seams.transmit.on_air() {
            Some(WhatRuns::Transmission)
        } else {
            None
        }
    }

    /// Takes a choice of StrategySelectionPort, which only Auto refuses.
    fn take_selection(
        &mut self,
        take: impl FnOnce(&mut Self),
    ) -> Result<(), StrategySelectionRefused> {
        if self.in_shutdown() {
            return Ok(());
        }
        if self.own.auto_on {
            return Err(StrategySelectionRefused {
                what_runs: WhatRuns::Auto,
            });
        }
        take(self);
        self.tell();
        Ok(())
    }

    fn record(&self) -> StationRecord {
        StationRecord {
            station_letter: letter_name(self.letter).to_owned(),
            band: self.record_band.clone(),
            operating_mode: self.own.operating_mode,
            selected_strategy_name: self.own.selected_strategy.name.clone(),
            special_activity: self.own.special_activity,
            qso_exchange: self.own.qso_exchange.clone(),
            rx_offset_hz: Some(self.seams.receive.rx_offset_hz()),
            tx_offset_hz: Some(whole_hz(self.seams.transmit.tx_offset_hz())),
            tx_power: self.own.tx_power.clone(),
            propagation_mode: self.own.propagation_mode.clone(),
            ignore_list: self.seams.ranking.ignore_list(),
        }
    }

    fn values(&self) -> Told {
        told(
            &self.own,
            self.contest_activity,
            self.transmit_allowed,
            self.seams.receive.slice_live(),
            self.life,
        )
    }

    /// Tells the readers every value that changed, and sends the record when one of its values did.
    fn tell(&mut self) {
        let now = self.values();
        let before = std::mem::replace(&mut self.told, now.clone());
        for (changed, value) in [
            (
                now.operating_mode != before.operating_mode,
                StationValue::OperatingMode,
            ),
            (now.band != before.band, StationValue::Band),
            (
                now.selected_strategy != before.selected_strategy,
                StationValue::SelectedStrategy,
            ),
            (
                now.special_activity != before.special_activity,
                StationValue::SpecialActivity,
            ),
            (
                now.qso_exchange != before.qso_exchange,
                StationValue::QsoExchange,
            ),
            (now.tx_power != before.tx_power, StationValue::TxPower),
            (
                now.propagation_mode != before.propagation_mode,
                StationValue::PropagationMode,
            ),
            (
                now.activity_in_force != before.activity_in_force,
                StationValue::ActivityInForce,
            ),
            (now.auto_on != before.auto_on, StationValue::AutoOn),
            (now.off_reason != before.off_reason, StationValue::OffReason),
            (
                now.emergency_halt_cause != before.emergency_halt_cause,
                StationValue::EmergencyHaltCause,
            ),
            (
                now.transmit_condition != before.transmit_condition,
                StationValue::TransmitCondition,
            ),
            (now.own_parity != before.own_parity, StationValue::OwnParity),
            (
                now.last_transmission_start_ms != before.last_transmission_start_ms,
                StationValue::LastTransmissionStartMs,
            ),
            (
                now.previous_rr73_ms != before.previous_rr73_ms,
                StationValue::PreviousRr73Ms,
            ),
            (
                now.fox_verified_minute_ms != before.fox_verified_minute_ms,
                StationValue::FoxVerifiedMinuteMs,
            ),
        ] {
            if changed {
                self.seams.readers.changed(value);
            }
        }
        let record = self.record();
        // WSJT-X writes mode and offsets at close and reconciles the rig dial on connection.
        // Save changes by letter as they happen so a lost session costs less work and the
        // slice twin can restore the saved band when the radio returns.
        if record != self.sent {
            self.sent = record.clone();
            self.seams.settings.update_station_record(record);
        }
        // Last, since the shack waits for it: the record has gone out before.
        if now.in_shutdown != before.in_shutdown {
            self.seams.readers.changed(StationValue::InShutdown);
        }
    }
}

/// The name of the letter, as the record and the links write it.
pub(crate) fn letter_name(letter: StationLetter) -> &'static str {
    match letter {
        StationLetter::A => "A",
        StationLetter::B => "B",
        StationLetter::C => "C",
        StationLetter::D => "D",
        StationLetter::E => "E",
        StationLetter::F => "F",
    }
}

/// An offset as the record keeps it.
fn whole_hz(offset_hz: f64) -> i64 {
    offset_hz.round() as i64
}

fn strategy_named(strategies: &[OperatingStrategy], name: &str) -> Option<OperatingStrategy> {
    strategies
        .iter()
        .find(|strategy| strategy.name == name)
        .cloned()
}

fn default_strategy(strategies: &[OperatingStrategy]) -> OperatingStrategy {
    strategy_named(strategies, builtin_operating_strategies::DEFAULT_NAME)
        .unwrap_or_else(|| builtin_operating_strategies().remove(0))
}

/// What a station starts with where the settings keep no record of its letter ('CL-045-01').
fn first_record(letter: StationLetter, strategies: &[OperatingStrategy]) -> StationRecord {
    StationRecord {
        station_letter: letter_name(letter).to_owned(),
        band: None,
        operating_mode: OperatingMode::Ft8,
        selected_strategy_name: default_strategy(strategies).name,
        special_activity: Activity::None,
        qso_exchange: None,
        rx_offset_hz: Some(FIRST_OFFSET_HZ),
        tx_offset_hz: Some(FIRST_OFFSET_HZ),
        tx_power: None,
        propagation_mode: None,
        ignore_list: Vec::new(),
    }
}

fn contest_activity(seams: &StationSeams) -> Option<Activity> {
    seams
        .settings
        .selected_contest()
        .map(|contest| contest.contest_special_activity)
}

/// activityGiven.
// WSJT-X offers Fox and Q65 pileup as special activities. The station can answer a Fox
// as a Hound in FT8, but has no Fox transmitter or Q65 mode. Its readers must agree on
// one activity they can actually decode and send.
fn activity_in_force(own: &Own, contest_activity: Option<Activity>) -> Activity {
    match contest_activity.unwrap_or(own.special_activity) {
        Activity::Hound if !own.operating_mode.properties().has_hound => Activity::None,
        activity => activity,
    }
}

/// transmitConditionGiven.
fn transmit_condition(own: &Own, transmit_allowed: bool, slice_live: bool) -> TransmitCondition {
    if transmit_allowed && own.auto_on {
        TransmitCondition::OnAuto
    } else if transmit_allowed {
        TransmitCondition::On
    } else if own.emergency_halt_cause.is_some() {
        TransmitCondition::Halted
    } else if !slice_live {
        TransmitCondition::SliceNotLive
    } else {
        TransmitCondition::Off
    }
}

fn told(
    own: &Own,
    contest_activity: Option<Activity>,
    transmit_allowed: bool,
    slice_live: bool,
    life: StationLife,
) -> Told {
    Told {
        operating_mode: own.operating_mode,
        band: own.band.clone(),
        selected_strategy: own.selected_strategy.clone(),
        special_activity: own.special_activity,
        qso_exchange: own.qso_exchange.clone(),
        tx_power: own.tx_power.clone(),
        propagation_mode: own.propagation_mode.clone(),
        activity_in_force: activity_in_force(own, contest_activity),
        auto_on: own.auto_on,
        off_reason: own.off_reason,
        emergency_halt_cause: own.emergency_halt_cause,
        transmit_condition: transmit_condition(own, transmit_allowed, slice_live),
        own_parity: own.own_parity,
        last_transmission_start_ms: own.last_transmission_start_ms,
        previous_rr73_ms: own.previous_rr73_ms,
        fox_verified_minute_ms: own.fox_verified_minute_ms,
        in_shutdown: life == StationLife::Shutdown,
    }
}

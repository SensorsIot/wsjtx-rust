//! The CodeSeams of QSO: its ports, the attributes the station binds, and the PC's random source.
//!
//! The filler of a seam calls no operation of QSO while QSO calls it: an item whose reader acts
//! on the QSO is handed on after the call. Which seam reaches another thread says the crate's
//! doc.

use wsjt_rust_receive::{FreeSlotStatus, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{Activity, Contest, OperatingMode};
use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent};
use wsjt_rust_shacktime::CurrentTimeMs;

use crate::port::{FoxVerificationAnswer, FoxVerificationQuery, QSOEnded, SetTxOffset};

/// QSO::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::gridLocator; empty: the shack has none.
    fn grid_locator(&self) -> String;
    /// SettingsPort::operatorCallsign.
    fn operator_callsign(&self) -> Option<String>;
    /// SettingsPort::qsoComment.
    fn qso_comment(&self) -> Option<String>;
    /// SettingsPort::callFirst.
    fn call_first(&self) -> bool;
    /// SettingsPort::holdTx.
    fn hold_tx(&self) -> bool;
    /// SettingsPort::repetitionLimit.
    fn repetition_limit(&self) -> i64;
    /// SettingsPort::foxVerificationURL.
    fn fox_verification_url(&self) -> String;
    /// SettingsPort::selectedContest.
    fn selected_contest(&self) -> Option<Contest>;
    /// SettingsPort::contestSelectedAt.
    fn contest_selected_at(&self) -> Option<String>;
}

/// The attributes of SettingsSeam whose changes the QSO is told. It reads the others when it needs
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    /// SettingsPort::repetitionLimit.
    RepetitionLimit,
}

/// The attributes of QSO the station binds (WsjtRustShack, the station's binds of qso), and those
/// of them the QSO sets. The station keeps what it is given, and the next read gives it.
pub trait StationSeam {
    /// QSO::operatingMode.
    fn operating_mode(&self) -> OperatingMode;
    /// QSO::activityInForce.
    fn activity_in_force(&self) -> Activity;
    /// QSO::qsoExchange.
    fn qso_exchange(&self) -> Option<String>;
    /// QSO::autoOn.
    fn auto_on(&self) -> bool;
    /// QSO::txPower.
    fn tx_power(&self) -> Option<String>;
    /// QSO::propagationMode.
    fn propagation_mode(&self) -> Option<String>;
    /// QSO::ownParity.
    fn own_parity(&self) -> PeriodParity;
    /// QSO::lastTransmissionStartMs.
    fn last_transmission_start_ms(&self) -> Option<i64>;
    /// QSO::previousRr73Ms.
    fn previous_rr73_ms(&self) -> Option<i64>;
    /// QSO::foxVerifiedMinuteMs.
    fn fox_verified_minute_ms(&self) -> Option<i64>;
    /// The QSO sets ownParity.
    fn set_own_parity(&mut self, own_parity: PeriodParity);
    /// The QSO sets lastTransmissionStartMs.
    fn set_last_transmission_start_ms(&mut self, last_transmission_start_ms: i64);
    /// The QSO sets previousRr73Ms.
    fn set_previous_rr73_ms(&mut self, previous_rr73_ms: i64);
    /// The QSO sets foxVerifiedMinuteMs; none when the Hound ends.
    fn set_fox_verified_minute_ms(&mut self, fox_verified_minute_ms: Option<i64>);
}

/// The attributes of StationSeam whose changes the QSO is told. It reads the others when it needs
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    /// QSO::activityInForce.
    ActivityInForce,
    /// QSO::qsoExchange.
    QsoExchange,
    /// QSO::autoOn.
    AutoOn,
}

/// QSO::startPort (~StartPort), its qsoEnded. It goes to the selector the station has when the
/// item is handed on, Auto or the manual selector. The port's out attributes are values of QSO, and
/// its startRefused is what QSO::start_cq and QSO::call_station return.
pub trait SelectorSeam {
    /// StartPort::qsoEnded. The QSO is in starting again when it gives it.
    fn qso_ended(&mut self, qso_ended: QSOEnded);
}

/// QSO::messageToSendPort (MessageToSendPort). Each change is given with its value and in order,
/// so that transmit sees the end of one QSO before the next one that starts at once
/// ('CL-009-17').
pub trait TransmitSeam {
    /// A change of MessageToSendPort::messageToSend or otherCallsign, with both values.
    fn message_to_send_changed(
        &mut self,
        message_to_send: Option<String>,
        other_callsign: Option<String>,
    );
    /// A change of MessageToSendPort::ownParity; it comes before the message that goes in it.
    fn own_parity_changed(&mut self, own_parity: PeriodParity);
    /// MessageToSendPort::setTxOffset.
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset);
    /// MessageToSendPort::txOffset, as transmit last published it: a SetTxOffset shows once
    /// transmit has taken it.
    fn tx_offset_hz(&self) -> f64;
}

/// QSO::qsoReceivePort (~WsjtRustReceive::QSOReceivePort).
pub trait ReceiveSeam {
    /// QSOReceivePort::sliceLive.
    fn slice_live(&self) -> bool;
    /// QSOReceivePort::actualDialFrequency.
    fn actual_dial_frequency_hz(&self) -> Option<f64>;
    /// QSOReceivePort::freeSlotStatus.
    fn free_slot_status(&self) -> Option<FreeSlotStatus>;
    /// QSOReceivePort::setRxOffset.
    fn set_rx_offset(&mut self, set_rx_offset: SetRxOffset);
    /// QSOReceivePort::aPrioriContext has changed; QSO::a_priori_context gives it.
    fn a_priori_context_changed(&mut self);
}

/// QSO::completedQSOPort (CompletedQSOPort), the station's own end of the connection: its filler
/// adds the station's letter.
pub trait ShackLogSeam {
    /// CompletedQSOPort::nextContestSerial.
    fn next_contest_serial(&self) -> i64;
    /// CompletedQSOPort::contestSerialSent: one at the TransmissionStarted of the first message
    /// that carries the serial, none at a repeat ('CL-010-12'). It comes before the CompletedQSO of
    /// its QSO, and also where that QSO is halted later.
    fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent);
    /// CompletedQSOPort::completedQSO. Its `app_wsjtrust_contact_id` is the QSO's identity, a
    /// random UUID of version 4 in lower case, a new one for each QSO ('CL-085-02'); a QSO that
    /// goes on after it ended unlogged gives one record ('CL-010-34').
    fn completed_qso(&mut self, completed_qso: CompletedQSO);
}

/// QSO::shackTimePort (~WsjtRustShackTime::ShackTimePort).
pub trait ShackTimeSeam {
    /// ShackTimePort::currentTimeMs, read now.
    fn current_time(&self) -> CurrentTimeMs;
}

/// QSO::foxVerificationPort (FoxVerificationPort). FoxVerificationLink fills it.
pub trait FoxVerificationSeam {
    /// FoxVerificationPort::query, to the address SettingsPort::foxVerificationURL gives. It does
    /// not wait for the network; several may be open.
    fn query(&mut self, url: &str, query: FoxVerificationQuery);
    /// FoxVerificationPort::answer: the answers that came since the last call. A query whose
    /// connection or certificate fails, or that has no answer within
    /// fox_verification_limits::ANSWER_MAX_MS, gives none.
    fn answers(&mut self) -> Vec<FoxVerificationAnswer>;
}

/// The PC's random source, from which the QSO draws a Hound's Tx offset ('CL-024-04') and the
/// random bits of the UUID that is its identity ('CL-085-02'). OperatingSystemRandom fills it.
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely.
    fn random_u64(&mut self) -> u64;
}

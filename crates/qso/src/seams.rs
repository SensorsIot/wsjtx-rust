//! The CodeSeams of QSO: its ports, the attributes the station binds, and the PC's random source.
//!
//! The filler of a seam calls no operation of QSO while QSO calls it: an item whose reader acts
//! on the QSO is handed on after the call. Which seam reaches another thread says the crate's
//! doc.

use std::ops::RangeInclusive;

use wsjt_rust_receive::{FreeSlotStatus, PeriodParity, SetRxOffset};
use wsjt_rust_settings::{
    Activity, AnswerCallers, Contest, OperatingModeProperties, OperatingStrategy,
};
use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent, StationLoggedLast};
use wsjt_rust_shacktime::CurrentTimeMs;

use crate::port::{
    CQAnswered, FoxVerificationAnswer, FoxVerificationQuery, QSOEnded, QSOFinished,
    QSOInLogAlready, SetTxOffset,
};

/// QSO::settingsPort (~WsjtRustSettings::SettingsPort).
pub trait SettingsSeam {
    /// SettingsPort::callsign; empty: the shack has none.
    fn callsign(&self) -> String;
    /// SettingsPort::gridLocator; empty: the shack has none.
    fn grid_locator(&self) -> String;
    fn operator_callsign(&self) -> Option<String>;
    fn qso_comment(&self) -> Option<String>;
<<<<<<< HEAD
=======
    fn hold_tx(&self) -> bool;
    /// SettingsPort::answerCallers, read at each list.
    fn answer_callers(&self) -> AnswerCallers;
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
    fn fox_verification_url(&self) -> String;
    /// SettingsPort::selectedContest, with the keys the settings hold for it at the same moment.
    fn selected_contest(&self) -> Option<Contest>;
    fn contest_selected_at(&self) -> Option<String>;
}

/// The attributes of QSO the station binds (WsjtRustShack, the station's binds of qso), and those
/// of them the QSO sets. The station keeps what it is given, and the next read gives it.
pub trait StationSeam {
    /// QSO::operatingMode, by its properties: two are the same OperatingMode when these are equal.
    fn operating_mode(&self) -> &'static OperatingModeProperties;
    fn activity_in_force(&self) -> Activity;
    fn qso_exchange(&self) -> Option<String>;
    /// QSO::selectedStrategy, with the keys the settings hold for it at the same moment.
    fn selected_strategy(&self) -> OperatingStrategy;
    fn receive_ready(&self) -> bool;
    /// QSO::autoOn, read at each list: Auto gets the same list after the QSO, and only one of the two
    /// may call.
    fn auto_on(&self) -> bool;
    /// Whether QSO::emergencyHaltCause is present. The QSO needs no more of it, and its type is of
    /// a crate that depends on this one.
    fn emergency_halted(&self) -> bool;
    fn psk_spots_in_use(&self) -> bool;
    fn heard_by(&self) -> Vec<String>;
    fn sending_psk_spots(&self) -> Vec<String>;
    fn tx_power(&self) -> Option<String>;
    fn propagation_mode(&self) -> Option<String>;
    fn own_parity(&self) -> PeriodParity;
    fn last_transmission_start_ms(&self) -> Option<i64>;
    fn previous_rr73_ms(&self) -> Option<i64>;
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
    ActivityInForce,
    QsoExchange,
    ReceiveReady,
}

/// QSO::startPort (~StartPort), its qsoEnded, for the parts that give the QSO its starts. The port's
/// out attributes are values of QSO, and its startRefused is what QSO::start_cq and
/// QSO::call_station return.
pub trait SelectorSeam {
    /// StartPort::qsoEnded. The QSO is in starting again when it gives it.
    fn qso_ended(&mut self, qso_ended: QSOEnded);
}

/// QSO::messageToSendPort (MessageToSendPort). Each change is given with its value and in order,
/// so that transmit sees the end of one QSO before the next one that starts at once
/// ('CL-009-17').
pub trait TransmitSeam {
    /// A change of MessageToSendPort::messageToSend, endPending or otherCallsign, with all three
    /// values: transmit must not see a message withdrawn without the reason.
    fn message_to_send_changed(
        &mut self,
        message_to_send: Option<String>,
        end_pending: bool,
        other_callsign: Option<String>,
    );
    /// A change of MessageToSendPort::ownParity; it comes before the message that goes in it.
    fn own_parity_changed(&mut self, own_parity: PeriodParity);
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset);
    /// MessageToSendPort::txOffset, as transmit last published it: a SetTxOffset shows once
    /// transmit has taken it.
    fn tx_offset_hz(&self) -> f64;
    /// Transmit::txOffsetRange: a SetTxOffset outside it transmit does not take, and says nothing.
    fn tx_offset_range_hz(&self) -> RangeInclusive<f64>;
}

/// QSO::qsoReceivePort (~WsjtRustReceive::QSOReceivePort).
pub trait ReceiveSeam {
    fn slice_live(&self) -> bool;
    /// QSOReceivePort::actualDialFrequency.
    fn actual_dial_frequency_hz(&self) -> Option<f64>;
    /// QSOReceivePort::rxOffset.
    fn rx_offset_hz(&self) -> i64;
    fn free_slot_status(&self) -> Option<FreeSlotStatus>;
    fn set_rx_offset(&mut self, set_rx_offset: SetRxOffset);
    /// QSOReceivePort::aPrioriContext has changed; QSO::a_priori_context gives it.
    fn a_priori_context_changed(&mut self);
}

/// QSO::completedQSOPort (CompletedQSOPort), the station's own end of the connection: its filler
/// adds the station's letter.
pub trait ShackLogSeam {
    fn next_contest_serial(&self) -> i64;
    /// CompletedQSOPort::stationLoggedLast. A CompletedQSO just given may not be in it yet.
    fn station_logged_last(&self) -> Option<StationLoggedLast>;
    /// CompletedQSOPort::contestSerialSent: one at the TransmissionStarted of the first message
    /// that carries the serial, none at a repeat ('CL-010-12'). It comes before the CompletedQSO of
    /// its QSO, and also where that QSO is halted later.
    fn contest_serial_sent(&mut self, contest_serial_sent: ContestSerialSent);
    /// CompletedQSOPort::completedQSO. Its `app_wsjtrust_contact_id` is the QSO's identity, a
    /// random UUID of version 4 in lower case, a new one for each QSO ('CL-085-02'); a QSO that
    /// goes on after it ended unlogged gives one record ('CL-010-34').
    fn completed_qso(&mut self, completed_qso: CompletedQSO);
}

/// QSO::haltQSOPort (~HaltQSOPort), its item to the controls. The port's attributes are values of
/// QSO, and its haltQSO is QSO::halt_qso.
pub trait ControlsSeam {
    fn qso_in_log_already(&mut self, qso_in_log_already: QSOInLogAlready);
}

/// QSO::journalPort (QSOJournalPort).
pub trait JournalSeam {
    /// QSOJournalPort::qsoFinished: one at each end of a QSO or a CQ, also at one by a start in its
    /// place, and one more where an interrupted QSO completes while it is not the one in progress
    /// ('CL-010-50').
    fn qso_finished(&mut self, qso_finished: QSOFinished);
    /// QSOJournalPort::cqAnswered: one for each call by 'CL-010-54'. The QSOFinished of what it
    /// ends comes before it.
    fn cq_answered(&mut self, cq_answered: CQAnswered);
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
/// random bits of the UUID that is its identity ('CL-085-02'). The SysmlModel has no port or part
/// for it. OperatingSystemRandom fills it.
pub trait RandomSeam {
    /// A number drawn at random, every value equally likely.
    fn random_u64(&mut self) -> u64;
}

//! WstxQSO::QSO: the part, its CodeSeams filled, its values and the items it takes.

use wstx_bandpicture::{DecodedMessage, PeriodDecoded, QSOExchange};
use wstx_receive::APrioriContext;

use crate::port::{
    CallStation, DialogueEntry, FoxVerificationResult, HaltQSO, StartCQ, TransmissionStarted,
};
use crate::seams::{
    FoxVerificationSeam, RandomSeam, ReceiveSeam, SelectorSeam, SettingsAttribute, SettingsSeam,
    ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};

/// The ports of WstxQSO::QSO, filled by the entry point.
pub struct QSOSeams {
    /// QSO::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// The attributes the station binds.
    pub station: Box<dyn StationSeam>,
    /// QSO::startPort.
    pub selector: Box<dyn SelectorSeam>,
    /// QSO::messageToSendPort.
    pub transmit: Box<dyn TransmitSeam>,
    /// QSO::qsoReceivePort.
    pub receive: Box<dyn ReceiveSeam>,
    /// QSO::completedQSOPort.
    pub shack_log: Box<dyn ShackLogSeam>,
    /// QSO::shackTimePort.
    pub shack_time: Box<dyn ShackTimeSeam>,
    /// QSO::foxVerificationPort; in the product a FoxVerificationLink.
    pub fox_verification: Box<dyn FoxVerificationSeam>,
    /// The PC's random source; in the product OperatingSystemRandom.
    pub random: Box<dyn RandomSeam>,
}

/// WstxQSO::QSO of one station.
///
/// One object serves the station for its whole run, also while no QSO is active: from logged and
/// from halted its life returns to starting by itself at once, with nothing of the QSO that ended
/// but `fox_verification_result` ('CL-011-04'). It keeps a QSO with a station that ended unlogged:
/// a start on his next message to the shack's callsign lets that QSO go on, and so does his
/// continuing it in a new QSO ('CL-010-34').
pub struct QSO {}

impl QSO {
    /// The longest time between two calls of `run`, in ms.
    pub const RUN_INTERVAL_MS: u64 = 100;

    /// WstxQSO::QSO in starting.
    pub fn new(seams: QSOSeams) -> Self {
        let _ = seams;
        todo!()
    }

    /// Takes the QSO on to the present: the Hound's limits, the Fox verifier's answers,
    /// houndVerified, and a changed contest serial in a message not yet sent ('CL-010-12').
    pub fn run(&mut self) {
        todo!()
    }

    /// StartPort::callStation.
    pub fn call_station(&mut self, call_station: CallStation) {
        let _ = call_station;
        todo!()
    }

    /// StartPort::startCQ.
    pub fn start_cq(&mut self, start_cq: StartCQ) {
        let _ = start_cq;
        todo!()
    }

    /// StartPort::haltQSO, HaltQSOPort::haltQSO and the station's own HaltQSO.
    pub fn halt_qso(&mut self, halt_qso: HaltQSO) {
        let _ = halt_qso;
        todo!()
    }

    /// DecodedMessagePort::decodedMessage, in the band picture's order.
    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let _ = decoded_message;
        todo!()
    }

    /// DecodedMessagePort::periodDecoded: the period's messages of the other station settle
    /// busyWith, and the busy move follows ('CL-010-28', 'CL-010-11').
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        let _ = period_decoded;
        todo!()
    }

    /// MessageToSendPort::transmissionStarted.
    pub fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        let _ = transmission_started;
        todo!()
    }

    /// An attribute of SettingsSeam has changed.
    pub fn settings_changed(&mut self, attribute: SettingsAttribute) {
        let _ = attribute;
        todo!()
    }

    /// An attribute of StationSeam has changed, by another than the QSO.
    pub fn station_changed(&mut self, attribute: StationAttribute) {
        let _ = attribute;
        todo!()
    }

    /// QSO::aPrioriContext; its qsoActive and otherCallsign are those of StartPort too. Its step is
    /// 0 in calling, 1 in replying, 2 in signalReport, 3 in rogerSignalReport, 4 in rogers, 5 in
    /// signoff and in logged, else 0 ('CL-010-02').
    pub fn a_priori_context(&self) -> APrioriContext {
        todo!()
    }

    /// QSO::messageToSend.
    pub fn message_to_send(&self) -> Option<&str> {
        todo!()
    }

    /// QSO::busyWith.
    pub fn busy_with(&self) -> Option<&str> {
        todo!()
    }

    /// QSO::keptCallsigns, judged now: it changes with the time too ('CL-010-34').
    pub fn kept_callsigns(&self) -> Vec<String> {
        todo!()
    }

    /// QSO::qsoExchangeSent.
    pub fn qso_exchange_sent(&self) -> Option<&QSOExchange> {
        todo!()
    }

    /// QSO::qsoExchangeRcvd.
    pub fn qso_exchange_rcvd(&self) -> Option<&QSOExchange> {
        todo!()
    }

    /// QSO::dialogue, the oldest entry first.
    pub fn dialogue(&self) -> &[DialogueEntry] {
        todo!()
    }

    /// QSO::started, which StartPort gives too.
    pub fn started(&self) -> bool {
        todo!()
    }

    /// QSO::foxVerificationResult, in the order the answers came: the results of the latest period
    /// of each parity that has one, also across the end of a QSO ('CL-024-07').
    pub fn fox_verification_result(&self) -> &[FoxVerificationResult] {
        todo!()
    }

    /// QSO::houndVerified.
    pub fn hound_verified(&self) -> bool {
        todo!()
    }
}

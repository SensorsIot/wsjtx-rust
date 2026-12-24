//! The real QSO of the station, calling CQ, joined to Transmit as docs/sysml/shack/Shack.sysml
//! connects them (messageToSend). What stands around the QSO is a station at rest without radio.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use wsjt_rust_qso::*;
use wsjt_rust_receive::free_slot_limits::FT8_SIGNAL_HZ;
use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus, SetRxOffset};
use wsjt_rust_settings::{Contest, OperatingMode};
use wsjt_rust_transmit::Transmit;

use super::{Bench, OWN};

/// One change or item of MessageToSendPort on its way to Transmit.
enum ToTransmit {
    Message(Option<String>, Option<String>),
    OwnParity(PeriodParity),
    TxOffset(SetTxOffset),
}

#[derive(Clone)]
struct Around {
    to_transmit: Rc<RefCell<VecDeque<ToTransmit>>>,
    tx_offset_hz: Rc<Cell<f64>>,
    own_parity: Rc<Cell<PeriodParity>>,
    last_transmission: Rc<Cell<Option<i64>>>,
    free_slots: Rc<RefCell<Option<FreeSlotStatus>>>,
    mode: OperatingMode,
}

impl SettingsSeam for Around {
    fn callsign(&self) -> String {
        OWN.into()
    }
    fn grid_locator(&self) -> String {
        "JN47".into()
    }
    fn operator_callsign(&self) -> Option<String> {
        None
    }
    fn qso_comment(&self) -> Option<String> {
        None
    }
    fn call_first(&self) -> bool {
        false
    }
    fn hold_tx(&self) -> bool {
        false
    }
    fn repetition_limit(&self) -> i64 {
        99
    }
    fn fox_verification_url(&self) -> String {
        String::new()
    }
    fn selected_contest(&self) -> Option<Contest> {
        None
    }
    fn contest_selected_at(&self) -> Option<String> {
        None
    }
}

impl StationSeam for Around {
    fn operating_mode(&self) -> OperatingMode {
        self.mode
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn qso_exchange(&self) -> Option<String> {
        None
    }
    fn auto_on(&self) -> bool {
        false
    }
    fn tx_power(&self) -> Option<String> {
        None
    }
    fn propagation_mode(&self) -> Option<String> {
        None
    }
    fn own_parity(&self) -> PeriodParity {
        self.own_parity.get()
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.last_transmission.get()
    }
    fn previous_rr73_ms(&self) -> Option<i64> {
        None
    }
    fn fox_verified_minute_ms(&self) -> Option<i64> {
        None
    }
    fn set_own_parity(&mut self, own_parity: PeriodParity) {
        self.own_parity.set(own_parity);
    }
    fn set_last_transmission_start_ms(&mut self, last_transmission_start_ms: i64) {
        self.last_transmission.set(Some(last_transmission_start_ms));
    }
    fn set_previous_rr73_ms(&mut self, _: i64) {}
    fn set_fox_verified_minute_ms(&mut self, _: Option<i64>) {}
}

impl SelectorSeam for Around {
    fn qso_ended(&mut self, _: QSOEnded) {}
}

impl TransmitSeam for Around {
    fn message_to_send_changed(&mut self, message: Option<String>, other: Option<String>) {
        let mut queue = self.to_transmit.borrow_mut();
        queue.push_back(ToTransmit::Message(message, other));
    }
    fn own_parity_changed(&mut self, own_parity: PeriodParity) {
        let mut queue = self.to_transmit.borrow_mut();
        queue.push_back(ToTransmit::OwnParity(own_parity));
    }
    fn set_tx_offset(&mut self, set_tx_offset: SetTxOffset) {
        let mut queue = self.to_transmit.borrow_mut();
        queue.push_back(ToTransmit::TxOffset(set_tx_offset));
    }
    fn tx_offset_hz(&self) -> f64 {
        self.tx_offset_hz.get()
    }
}

impl ReceiveSeam for Around {
    fn slice_live(&self) -> bool {
        true
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        None
    }
    fn free_slot_status(&self) -> Option<FreeSlotStatus> {
        self.free_slots.borrow().clone()
    }
    fn set_rx_offset(&mut self, _: SetRxOffset) {}
    fn a_priori_context_changed(&mut self) {}
}

impl ShackLogSeam for Around {
    fn next_contest_serial(&self) -> i64 {
        1
    }
    fn contest_serial_sent(&mut self, _: ContestSerialSent) {}
    fn completed_qso(&mut self, _: CompletedQSO) {}
}

impl FoxVerificationSeam for Around {
    fn query(&mut self, _: &str, _: FoxVerificationQuery) {}
    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        Vec::new()
    }
}

impl RandomSeam for Around {
    fn random_u64(&mut self) -> u64 {
        7
    }
}

/// The station's QSO beside the Bench's Transmit.
pub struct RealQso {
    pub qso: QSO,
    around: Around,
}

impl RealQso {
    /// The QSO in starting, its own periods the even ones.
    pub fn new(bench: &Bench) -> RealQso {
        let around = Around {
            to_transmit: Rc::default(),
            tx_offset_hz: Rc::new(Cell::new(bench.transmit.tx_offset_hz())),
            own_parity: Rc::new(Cell::new(PeriodParity::Even)),
            last_transmission: Rc::default(),
            free_slots: Rc::default(),
            mode: bench.mode,
        };
        let qso = QSO::new(QSOSeams {
            settings: Box::new(around.clone()),
            station: Box::new(around.clone()),
            selector: Box::new(around.clone()),
            transmit: Box::new(around.clone()),
            receive: Box::new(around.clone()),
            shack_log: Box::new(around.clone()),
            shack_time: Box::new(bench.shack_time.clone()),
            fox_verification: Box::new(around.clone()),
            random: Box::new(around.clone()),
        });
        RealQso { qso, around }
    }

    /// Receive gives the QSO one free FT8 slot, at this offset.
    pub fn one_free_slot(&self, tx_offset_hz: i64) {
        *self.around.free_slots.borrow_mut() = Some(FreeSlotStatus {
            slots: vec![FreeSlot {
                lo_hz: tx_offset_hz,
                hi_hz: tx_offset_hz + FT8_SIGNAL_HZ,
            }],
            grid_offsets: vec![FreeSlotGridOffset {
                tx_offset_hz,
                level_db: Some(0),
                decoded: false,
            }],
        });
    }

    /// Hands on what each has for the other, in the order given.
    pub fn hand_on(&mut self, bench: &mut Bench) {
        for started in bench.take_started() {
            self.qso.transmission_started(started);
        }
        loop {
            let item = self.around.to_transmit.borrow_mut().pop_front();
            match item {
                None => break,
                Some(ToTransmit::Message(message, other)) => {
                    bench.tell(|t: &mut Transmit| t.message_to_send_changed(message, other));
                }
                Some(ToTransmit::OwnParity(parity)) => bench.tell(|t| t.own_parity_changed(parity)),
                Some(ToTransmit::TxOffset(item)) => bench.tell(|t| t.set_tx_offset_by_qso(item)),
            }
        }
        self.around.tx_offset_hz.set(bench.transmit.tx_offset_hz());
    }
}

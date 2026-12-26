//! The inside of the manual selector: what it does with a start the VerificationCases of
//! 'CL-010-29' do not name.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_qso::{QSOEnded, StartCQ, StartRefusal, StartRefused};
use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DecodedMessage, FreeTextFields, PayloadFields, StandardFields,
};
use wsjt_rust_ranking::qso::{QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::RankedMessage;

use super::{ManualSelector, ManualSelectorSeams};
use crate::port::{NotForStation, StationChosen};
use crate::seams::{ManualCQSeam, ManualChoiceSeam, QsoSeam};

#[derive(Default)]
struct Qso {
    active: bool,
    other: Option<String>,
    given: Vec<String>,
    /// What the QSO answers every start with, and what the lists and the controls were answered.
    refuses: Option<StartRefusal>,
    refused: Vec<StartRefusal>,
}

impl Qso {
    fn take(&mut self, start: String) -> Option<StartRefused> {
        self.given.push(start);
        self.refuses.map(|reason| StartRefused { reason })
    }
}

struct QsoFake(Rc<RefCell<Qso>>);

impl QsoSeam for QsoFake {
    fn call_station(&mut self, received_message: DecodedMessage) -> Option<StartRefused> {
        self.0.borrow_mut().take(received_message.content)
    }
    fn start_cq(&mut self, _start_cq: StartCQ) -> Option<StartRefused> {
        self.0.borrow_mut().take("StartCQ".to_owned())
    }
    fn qso_active(&self) -> bool {
        self.0.borrow().active
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other.clone()
    }
}

impl ManualChoiceSeam for QsoFake {
    fn not_for_station(&mut self, _not_for_station: NotForStation) {
        panic!("the choice is asked back");
    }
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.borrow_mut().refused.push(start_refused.reason);
    }
}

impl ManualCQSeam for QsoFake {
    fn start_refused(&mut self, start_refused: StartRefused) {
        self.0.borrow_mut().refused.push(start_refused.reason);
    }
}

fn selector() -> (ManualSelector, Rc<RefCell<Qso>>) {
    let qso = Rc::new(RefCell::new(Qso::default()));
    let selector = ManualSelector::new(ManualSelectorSeams {
        qso: Box::new(QsoFake(qso.clone())),
        manual_choice: Box::new(QsoFake(qso.clone())),
        rx_frequency_choice: Box::new(QsoFake(qso.clone())),
        manual_cq: Box::new(QsoFake(qso.clone())),
    });
    (selector, qso)
}

fn chosen(content: &str, fields: PayloadFields) -> StationChosen {
    StationChosen {
        ranked_message: RankedMessage {
            decoded_message: DecodedMessage {
                content: content.to_owned(),
                frequency_hz: 1000.0,
                period_start_ms: 0,
                snr_db: 0,
                dt_s: 0.0,
                a_priori: None,
                low_confidence: false,
                family: None,
                fields: Some(fields),
                message_number: 1,
                for_rx_frequency: false,
            },
            dxpedition_addressee: None,
            rank: None,
            result_kind: None,
            grey: false,
            why: None,
            contest_result: None,
            dxcc_entity: None,
            grid_distance: None,
            flags: Vec::new(),
            callsign_standing: None,
            highlight: None,
        },
        cq_directive_confirmed: false,
    }
}

fn cq_of(callsign: &str) -> StationChosen {
    let field = |kind, text: &str| CallsignField {
        callsign_kind: kind,
        text: Some(text.to_owned()),
        hash_bits: None,
        hash_value: None,
    };
    chosen(
        &format!("CQ {callsign}"),
        PayloadFields::Standard(StandardFields {
            to_callsign: field(CallsignFieldKind::IsToken, "CQ"),
            from_callsign: field(CallsignFieldKind::IsCallsign, callsign),
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Blank,
                text_value: None,
                numeric_value: None,
            },
        }),
    )
}

fn with_station(qso: &RefCell<Qso>, active: bool) {
    let mut qso = qso.borrow_mut();
    qso.active = active;
    qso.other = active.then(|| "K1ABC".to_owned());
}

#[test]
fn a_choice_between_the_end_and_its_qso_ended_replaces_the_start_held() {
    let (mut selector, qso) = selector();
    with_station(&qso, true);
    selector.station_chosen(cq_of("W9XYZ"));
    with_station(&qso, false);
    selector.station_chosen(cq_of("G4ABC"));
    selector.qso_ended(QSOEnded { was_logged: true });
    assert_eq!(qso.borrow().given, ["CQ G4ABC"]);
    assert_eq!(selector.waiting_start(), None);
}

#[test]
fn a_message_that_names_no_station_leaves_the_start_held() {
    let (mut selector, qso) = selector();
    with_station(&qso, true);
    selector.station_chosen(cq_of("W9XYZ"));
    let free_text = PayloadFields::FreeText(FreeTextFields {
        value: "TNX BOB".to_owned(),
    });
    selector.station_chosen(chosen("TNX BOB", free_text));
    let waiting = selector.waiting_start().expect("a start is held");
    assert_eq!(waiting.other_callsign.as_deref(), Some("W9XYZ"));
    assert_eq!(qso.borrow().refused, [StartRefusal::StationNotCallable]);
}

#[test]
fn a_start_cq_that_changes_nothing_ends_the_held_start_refused() {
    let (mut selector, qso) = selector();
    with_station(&qso, true);
    selector.station_chosen(cq_of("W9XYZ"));
    with_station(&qso, false);
    qso.borrow_mut().refuses = Some(StartRefusal::SliceNotLive);
    selector.qso_ended(QSOEnded { was_logged: false });
    let refused = selector.held_start_refused().expect("the held start");
    assert_eq!(refused.other_callsign.as_deref(), Some("W9XYZ"));
    assert_eq!(refused.reason, StartRefusal::SliceNotLive);

    qso.borrow_mut().active = true;
    qso.borrow_mut().refuses = None;
    selector.start_cq(StartCQ);
    assert_eq!(selector.held_start_refused(), None);
    assert_eq!(qso.borrow().given, ["CQ W9XYZ", "StartCQ"]);
    assert_eq!(qso.borrow().refused, []);
}

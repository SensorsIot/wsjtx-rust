//! The Bench of the tests of the manual selector: the part over the real QSO, which the Bench of
//! the QSO's own tests runs with the real settings, ShackTime, Receive and ShackLog. TestFakes
//! stand at Band Activity, Rx Frequency and the controls, which are above: a recorder.

use std::cell::RefCell;
use std::rc::Rc;

use wsjt_rust_bandpicture as bp;
use wsjt_rust_manualselector::*;
use wsjt_rust_qso::{CallStation, QSOEnded, StartCQ, StartRefused};
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_ranking as rk;
use wsjt_rust_settings::SettingChange;

#[path = "../../../qso/tests/common/mod.rs"]
pub mod shack;

use crate::of_ranking::of_ranking;
pub use shack::{free_text, standard, Activity, StartRefusal, HIS, OTHER, OWN, T0};
pub use List::*;

/// A station beside HIS and OTHER.
pub const THIRD: &str = "G4ABC";

/// The list a station was chosen in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum List {
    BandActivity,
    RxFrequency,
}

/// What the manual selector asked of its ports, in the order of all of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// CallStation, by the text of its received message.
    Call(String),
    StartCq,
    NotForStation(List, Box<StationChosen>),
    /// StartRefused over the port of this list.
    Refused(List, StartRefusal),
    /// StartRefused over manualCQPort.
    CqRefused(StartRefusal),
}

/// The CallStation on the CQ `cq(callsign)`.
pub fn called(callsign: &str) -> Asked {
    Asked::Call(cq(callsign).content)
}

/// "CQ <callsign> FN42".
pub fn cq(callsign: &str) -> bp::DecodedMessage {
    standard("CQ", callsign, "FN42")
}

#[derive(Clone)]
struct Around {
    shack: Rc<RefCell<shack::Bench>>,
    asked: Rc<RefCell<Vec<Asked>>>,
    /// Every message of a station chosen.
    chosen: Rc<RefCell<Vec<bp::DecodedMessage>>>,
}

impl QsoSeam for Around {
    fn call_station(&mut self, received: rk::band_picture::DecodedMessage) -> Option<StartRefused> {
        let asked = Asked::Call(received.content.clone());
        self.asked.borrow_mut().push(asked);
        let chosen = self.chosen.borrow();
        let found = chosen.iter().find(|m| of_ranking(m) == received);
        let received_message = found.expect("the decoded message of a choice").clone();
        let call = CallStation { received_message };
        self.shack.borrow_mut().start(|q| q.call_station(call))
    }
    fn start_cq(&mut self, start_cq: StartCQ) -> Option<StartRefused> {
        self.asked.borrow_mut().push(Asked::StartCq);
        self.shack.borrow_mut().start(|q| q.start_cq(start_cq))
    }
    fn qso_active(&self) -> bool {
        self.shack.borrow().active()
    }
    fn other_callsign(&self) -> Option<String> {
        self.shack.borrow().other()
    }
}

struct Port(List, Around);

impl ManualChoiceSeam for Port {
    fn not_for_station(&mut self, not_for_station: NotForStation) {
        let chosen = Box::new(not_for_station.station_chosen);
        let asked = Asked::NotForStation(self.0, chosen);
        self.1.asked.borrow_mut().push(asked);
    }
    fn start_refused(&mut self, start_refused: StartRefused) {
        let asked = Asked::Refused(self.0, start_refused.reason);
        self.1.asked.borrow_mut().push(asked);
    }
}

/// The controls.
struct CqPort(Around);

impl ManualCQSeam for CqPort {
    fn start_refused(&mut self, start_refused: StartRefused) {
        let asked = Asked::CqRefused(start_refused.reason);
        self.0.asked.borrow_mut().push(asked);
    }
}

pub struct Bench {
    pub selector: ManualSelector,
    pub shack: Rc<RefCell<shack::Bench>>,
    around: Around,
}

impl Bench {
    /// The manual selector of a station whose QSO is not active.
    pub fn new() -> Bench {
        Bench::with(|_| {})
    }

    /// The same in the shack as `change` makes it.
    pub fn with(change: impl FnOnce(&mut shack::Start)) -> Bench {
        let around = Around {
            shack: Rc::new(RefCell::new(shack::Bench::with(change))),
            asked: Rc::default(),
            chosen: Rc::default(),
        };
        let selector = ManualSelector::new(ManualSelectorSeams {
            qso: Box::new(around.clone()),
            manual_choice: Box::new(Port(BandActivity, around.clone())),
            rx_frequency_choice: Box::new(Port(RxFrequency, around.clone())),
            manual_cq: Box::new(CqPort(around.clone())),
        });
        Bench {
            selector,
            shack: around.shack.clone(),
            around,
        }
    }

    /// The same in a QSO with HIS, which his next 73 completes.
    pub fn in_a_qso() -> Bench {
        let mut b = Bench::new();
        b.choose(standard(OWN, HIS, "R-12"));
        assert_eq!(b.asked(), [Asked::Call("HB9BLA K1ABC R-12".into())]);
        b.shack.borrow_mut().transmit();
        b.hand_on();
        assert_eq!(b.other().as_deref(), Some(HIS));
        b
    }

    /// The same with a CQ that the repetition limit has halted.
    pub fn with_a_halted_cq() -> Bench {
        let limit = SettingChange::RepetitionLimit(1);
        let mut b = Bench::with(|s| s.settings.push(limit));
        b.cq_button();
        assert_eq!(b.asked(), [Asked::StartCq]);
        b.shack.borrow_mut().transmit();
        b.hand_on();
        b.assert_cq_halted();
        b
    }

    /// The repetition limit has halted the CQ, which stays active.
    #[track_caller]
    pub fn assert_cq_halted(&self) {
        let shack = self.shack.borrow();
        assert_eq!((shack.text(), shack.other()), (None, None));
        assert!(shack.active() && shack.limit_reached());
    }

    /// The operator double-clicks this message in Band Activity, of the last even period.
    pub fn choose(&mut self, message: bp::DecodedMessage) {
        self.choose_in(BandActivity, message, false, false);
    }

    /// The same in this list, grey or not, with the confirmation or without; what was chosen.
    pub fn choose_in(
        &mut self,
        list: List,
        mut message: bp::DecodedMessage,
        grey: bool,
        cq_directive_confirmed: bool,
    ) -> StationChosen {
        let mut shack = self.shack.borrow_mut();
        let period = shack.next_period(shack::Even);
        let end = period + shack.period_ms();
        shack.to(end);
        drop(shack);
        self.hand_on();
        message.period_start_ms = T0 + period;
        message.message_number = self.around.chosen.borrow().len() as u32;
        let station_chosen = StationChosen {
            ranked_message: rk::RankedMessage {
                decoded_message: of_ranking(&message),
                dxpedition_addressee: None,
                rank: None,
                result_kind: None,
                grey,
                why: None,
                contest_result: None,
                dxcc_entity: None,
                grid_distance: None,
                flags: Vec::new(),
                callsign_standing: None,
                highlight: None,
            },
            cq_directive_confirmed,
        };
        self.around.chosen.borrow_mut().push(message);
        let chosen = station_chosen.clone();
        match list {
            BandActivity => self.selector.station_chosen(chosen),
            RxFrequency => self.selector.station_chosen_in_rx_frequency(chosen),
        }
        self.hand_on();
        station_chosen
    }

    /// The operator presses CQ.
    pub fn cq_button(&mut self) {
        self.selector.start_cq(StartCQ);
        self.hand_on();
    }

    /// HIS 73 completes the QSO.
    pub fn completes(&mut self) {
        self.shack.borrow_mut().hear(standard(OWN, HIS, "73"));
        self.hand_on();
    }

    pub fn operator_halts(&mut self) {
        self.shack.borrow_mut().halt();
        self.hand_on();
    }

    pub fn halt_cause(&mut self, halt_cause: Option<HaltCause>) {
        self.selector.emergency_halt_cause_changed(halt_cause);
        self.hand_on();
    }

    /// Hands each QSOEnded of the QSO on to its selector.
    fn hand_on(&mut self) {
        loop {
            let ended = shack::ended(&self.shack.borrow_mut().take());
            if ended.is_empty() {
                return;
            }
            for was_logged in ended {
                self.selector.qso_ended(QSOEnded { was_logged });
            }
        }
    }

    /// Sets whether the slice of the station is live.
    pub fn slice_live(&self, slice_live: bool) {
        self.shack.borrow().values.borrow_mut().slice_live = slice_live;
    }

    /// The held start refused, never beside a start held.
    #[track_caller]
    pub fn held_refused(&self) -> Option<HeldStartRefused> {
        let refused = self.selector.held_start_refused().cloned();
        assert!(refused.is_none() || self.waiting().is_none(), "never both");
        refused
    }

    /// What the manual selector asked since the last time.
    pub fn asked(&mut self) -> Vec<Asked> {
        std::mem::take(&mut *self.around.asked.borrow_mut())
    }

    /// The start held: whom it calls, or a CQ.
    pub fn waiting(&self) -> Option<WaitingStart> {
        self.selector.waiting_start().cloned()
    }

    pub fn other(&self) -> Option<String> {
        self.shack.borrow().other()
    }

    pub fn active(&self) -> bool {
        self.shack.borrow().active()
    }
}

/// The held start refused was a call of this station, or a CQ.
pub fn refused(other_callsign: Option<&str>, reason: StartRefusal) -> Option<HeldStartRefused> {
    Some(HeldStartRefused {
        other_callsign: other_callsign.map(String::from),
        reason,
    })
}

/// The start held is a call of this station, or a CQ.
pub fn held(other_callsign: Option<&str>) -> Option<WaitingStart> {
    Some(WaitingStart {
        other_callsign: other_callsign.map(String::from),
    })
}

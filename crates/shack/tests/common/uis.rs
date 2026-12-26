//! The real UIs of WsjtRustUI behind UisSeam, with TestFakes for the owners of what their acts
//! change.
//!
//! The UIs stand on one thread of their own, as on the shack's; every call goes there and is done
//! in the order it was given.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use wsjt_rust_receive::{DetailedSpectrumRow, SpectrumRow};
use wsjt_rust_settings::{RadioChoice, RadioKind, StationLetter};
use wsjt_rust_shack::{Answered, UiAct, UiChange, UisSeam};
use wsjt_rust_ui::{
    ActAnswer, ActId, LinksSeam, ShackAct, ShackOwnersSeam, ShackUI, ShackUISeams, ShackValue,
    SourcedItem, StationAct, StationItem, StationLinksSeam, StationOwnersSeam, StationUI,
    StationUISeams, StationValue,
};

use super::program::Gate;
use super::{wait_for, HANGS};

/// What the owners do with an act.
#[derive(Default)]
struct Script {
    /// The next answers, one for each act; after them every act is answered Given.
    answers: VecDeque<ActAnswer>,
    /// The owners take an act and answer it only when told.
    hold: bool,
}

/// The acts an owner has got, with the station of each, in order.
type OpenActs = VecDeque<(ActId, Option<StationLetter>)>;

/// What every owner and every link of the UIs shares.
#[derive(Clone, Default)]
struct Shared {
    /// The acts the owners have got, not yet answered.
    open: Rc<RefCell<OpenActs>>,
    /// The ways back of the acts.
    ways_back: Rc<RefCell<HashMap<ActId, Answered>>>,
    followers: Rc<RefCell<Vec<Sender<Arc<UiChange>>>>>,
    requests: Arc<Mutex<Vec<UiAct>>>,
}

impl Shared {
    fn change(&self, change: UiChange) {
        let change = Arc::new(change);
        let mut followers = self.followers.borrow_mut();
        followers.retain(|follower| follower.send(change.clone()).is_ok());
    }

    fn request(&self, id: ActId, act: UiAct) {
        let station = match &act {
            UiAct::Shack(_) => None,
            UiAct::Station(letter, _) => Some(*letter),
        };
        self.requests.lock().expect("the requests").push(act);
        self.open.borrow_mut().push_back((id, station));
    }

    fn answer(&self, id: ActId, answer: ActAnswer) {
        let way_back = self.ways_back.borrow_mut().remove(&id);
        way_back.expect("one answer to each act")(answer);
    }
}

/// The owners and the links of one UI: the station's, or the shack's without a letter.
struct Fake(Shared, Option<StationLetter>);

impl Fake {
    fn letter(&self) -> StationLetter {
        self.1.expect("a station's UI")
    }
}

impl ShackOwnersSeam for Fake {
    fn request(&mut self, id: ActId, act: ShackAct) {
        self.0.request(id, UiAct::Shack(act));
    }
}

impl StationOwnersSeam for Fake {
    fn request(&mut self, id: ActId, act: StationAct) {
        self.0.request(id, UiAct::Station(self.letter(), act));
    }
}

impl LinksSeam<ShackValue> for Fake {
    fn shown_value(&mut self, value: &ShackValue) {
        self.0.change(UiChange::ShackValue(value.clone()));
    }
    fn act_answer(&mut self, id: ActId, answer: ActAnswer) {
        self.0.answer(id, answer);
    }
}

impl LinksSeam<StationValue> for Fake {
    fn shown_value(&mut self, value: &StationValue) {
        let change = UiChange::StationValue(self.letter(), value.clone());
        self.0.change(change);
    }
    fn act_answer(&mut self, id: ActId, answer: ActAnswer) {
        self.0.answer(id, answer);
    }
}

impl StationLinksSeam for Fake {
    fn shown_item(&mut self, item: &SourcedItem) {
        let change = UiChange::StationItem(self.letter(), item.clone());
        self.0.change(change);
    }
}

/// The UIs, on their thread.
struct Held {
    shack: ShackUI,
    stations: Vec<(StationLetter, StationUI)>,
    shared: Shared,
    script: Arc<Mutex<Script>>,
    next_act: u64,
}

impl Held {
    fn station(&mut self, letter: StationLetter) -> &mut StationUI {
        let mut uis = self.stations.iter_mut();
        let found = uis.find(|(l, _)| *l == letter);
        &mut found.expect("a station of the shack").1
    }

    /// Answers every act the script answers.
    fn answer_open(&mut self) {
        loop {
            let answer = {
                let mut script = self.script.lock().expect("the script");
                if script.hold || self.shared.open.borrow().is_empty() {
                    return;
                }
                script.answers.pop_front().unwrap_or(ActAnswer::Given)
            };
            let (id, station) = self.shared.open.borrow_mut().pop_front().expect("an act");
            match station {
                None => self.shack.act_answered(id, answer),
                Some(letter) => self.station(letter).act_answered(id, answer),
            }
        }
    }
}

type Task = Box<dyn FnOnce(&mut Held) + Send>;

/// The UIs of a shack as both links use them.
pub struct TestUis {
    tasks: Sender<Task>,
    letters: Mutex<Vec<StationLetter>>,
    requests: Arc<Mutex<Vec<UiAct>>>,
    script: Arc<Mutex<Script>>,
    radio_list: Vec<RadioChoice>,
    /// Where a follower that has got a change stands before it takes those that came with it.
    pub follower_gate: Gate,
}

impl TestUis {
    /// The UIs of a shack with these stations; no value is given yet.
    pub fn new(letters: &[StationLetter]) -> Arc<Self> {
        let (tasks, to_do) = channel::<Task>();
        let script = Arc::new(Mutex::new(Script::default()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (held_script, held_requests) = (script.clone(), requests.clone());
        thread::spawn(move || {
            let shared = Shared {
                requests: held_requests,
                ..Shared::default()
            };
            let mut held = Held {
                shack: ShackUI::new(ShackUISeams {
                    owners: Box::new(Fake(shared.clone(), None)),
                    links: Box::new(Fake(shared.clone(), None)),
                }),
                stations: Vec::new(),
                shared,
                script: held_script,
                next_act: 1,
            };
            for task in to_do {
                task(&mut held);
                held.answer_open();
            }
        });
        let uis = Arc::new(TestUis {
            tasks,
            letters: Mutex::new(Vec::new()),
            requests,
            script,
            radio_list: vec![
                radio("IC-7300", RadioKind::Cat, 1),
                radio("FLEX-6600", RadioKind::FlexRadio, 4),
            ],
            follower_gate: Gate::default(),
        });
        for letter in letters {
            uis.add_station(*letter);
        }
        uis
    }

    fn give(&self, task: impl FnOnce(&mut Held) + Send + 'static) {
        self.tasks.send(Box::new(task)).expect("the UIs' thread");
    }

    /// Gives a task and waits for what it gives.
    #[track_caller]
    fn ask<T: Send + 'static>(&self, task: impl FnOnce(&mut Held) -> T + Send + 'static) -> T {
        let (give, take) = channel();
        self.give(move |held| give.send(task(held)).expect("the test waits"));
        take.recv_timeout(HANGS).expect("the UIs' thread answers")
    }

    /// The station is one of the shack's from now on.
    pub fn add_station(&self, letter: StationLetter) {
        self.letters.lock().expect("the letters").push(letter);
        self.ask(move |held| {
            let fake = || Fake(held.shared.clone(), Some(letter));
            let ui = StationUI::new(StationUISeams {
                owners: Box::new(fake()),
                links: Box::new(fake()),
            });
            held.stations.push((letter, ui));
            held.shared.change(UiChange::Station(letter, true));
        });
    }

    /// The station stops being one of the shack's.
    pub fn remove_station(&self, letter: StationLetter) {
        self.letters
            .lock()
            .expect("the letters")
            .retain(|l| *l != letter);
        self.ask(move |held| {
            held.stations.retain(|(l, _)| *l != letter);
            held.shared.change(UiChange::Station(letter, false));
        });
    }

    /// An owner gives a value of the ShackUI.
    pub fn shack_value(&self, value: ShackValue) {
        self.shack_values(vec![value]);
    }

    /// The owners give values of the ShackUI that belong together, such as a setting and the
    /// revision that counts it.
    pub fn shack_values(&self, values: Vec<ShackValue>) {
        self.ask(move |held| {
            for value in values {
                held.shack.value(value);
            }
        });
    }

    /// An owner gives a value of a StationUI.
    pub fn value(&self, letter: StationLetter, value: StationValue) {
        self.ask(move |held| held.station(letter).value(value));
    }

    /// An owner gives an item of a StationUI.
    pub fn item(&self, letter: StationLetter, item: StationItem) {
        self.ask(move |held| held.station(letter).item(item));
    }

    /// The message numbers of the station's receive begin anew.
    pub fn new_source(&self, letter: StationLetter) {
        self.ask(move |held| held.station(letter).new_source());
    }

    /// What the next act is answered with.
    pub fn answer_next(&self, answer: ActAnswer) {
        self.script
            .lock()
            .expect("the script")
            .answers
            .push_back(answer);
    }

    /// The owners answer no act until `release`.
    pub fn hold(&self) {
        self.script.lock().expect("the script").hold = true;
    }

    /// The owners answer the acts held, and every later one at once.
    pub fn release(&self) {
        self.script.lock().expect("the script").hold = false;
        self.ask(|_| ());
    }

    /// The acts the owners have got so far, in order.
    pub fn requests(&self) -> Vec<UiAct> {
        self.ask(|_| ());
        self.requests.lock().expect("the requests").clone()
    }

    /// The one act the owners got, once they have it.
    #[track_caller]
    pub fn request(&self) -> UiAct {
        let requests = wait_for("an act at its owner", || {
            let requests = self.requests();
            (!requests.is_empty()).then_some(requests)
        });
        assert_eq!(requests.len(), 1, "one act: {requests:?}");
        requests.into_iter().next().expect("one")
    }

    /// No owner got an act.
    #[track_caller]
    pub fn assert_no_request(&self) {
        let requests = self.requests();
        assert!(requests.is_empty(), "no act reaches an owner: {requests:?}");
    }
}

impl UisSeam for TestUis {
    fn has_station(&self, station: StationLetter) -> bool {
        self.letters.lock().expect("the letters").contains(&station)
    }

    fn act(&self, act: UiAct, answered: Answered) {
        self.give(move |held| {
            let id = ActId(held.next_act);
            held.next_act += 1;
            held.shared.ways_back.borrow_mut().insert(id, answered);
            match act {
                UiAct::Shack(act) => held.shack.act(id, act),
                UiAct::Station(letter, act) => held.station(letter).act(id, act),
            }
        });
    }

    fn radio_list(&self) -> Vec<RadioChoice> {
        self.radio_list.clone()
    }

    fn follow(&self, changes: Sender<Arc<UiChange>>) -> Vec<Arc<UiChange>> {
        self.ask(move |held| {
            let mut shown: Vec<UiChange> = Vec::new();
            shown.extend(
                held.shack
                    .shown()
                    .into_iter()
                    .cloned()
                    .map(UiChange::ShackValue),
            );
            for (letter, ui) in &held.stations {
                let (values, items) = ui.shown();
                let value = |v: &StationValue| UiChange::StationValue(*letter, v.clone());
                let item = |i: &SourcedItem| UiChange::StationItem(*letter, i.clone());
                shown.push(UiChange::Station(*letter, true));
                shown.extend(values.into_iter().map(value));
                shown.extend(items.into_iter().map(item));
            }
            held.shared.followers.borrow_mut().push(changes);
            shown.into_iter().map(Arc::new).collect()
        })
    }

    /// The UIs' thread stands between two tasks while `take` runs.
    fn between_changes(&self, take: &mut dyn FnMut()) {
        // Before the UIs' thread stands: the test may give more meanwhile.
        self.follower_gate.pass();
        let (stands, standing) = channel();
        let (go_on, goes_on) = channel::<()>();
        self.give(move |_| {
            let _ = stands.send(());
            // Also when the taker has ended without a word.
            let _ = goes_on.recv();
        });
        standing.recv_timeout(HANGS).expect("the UIs' thread");
        take();
        drop(go_on);
    }
}

pub fn radio(model: &str, kind: RadioKind, slices_offered: i64) -> RadioChoice {
    RadioChoice {
        model: model.into(),
        kind,
        slices_offered,
    }
}

/// A row of the thin detail, known by its first sample.
pub fn thin_row(first_sample: u64) -> StationItem {
    StationItem::SpectrumRow(SpectrumRow {
        first_sample,
        levels: [40; 128],
        transmit_period: false,
    })
}

/// A row of the detail, known by its first sample.
pub fn detailed_row(first_sample: u64) -> StationItem {
    StationItem::DetailedSpectrumRow(Box::new(DetailedSpectrumRow {
        first_sample,
        levels: [40; 1024],
        transmit_period: false,
        period_start_ms: super::T0,
    }))
}

/// A decoded message with its RankedMessage.
pub fn ranked_message(
    number: u32,
    content: &str,
    period_start_ms: i64,
) -> wsjt_rust_ranking::RankedMessage {
    wsjt_rust_ranking::RankedMessage {
        decoded_message: wsjt_rust_ranking::band_picture::DecodedMessage {
            content: content.into(),
            frequency_hz: 1200.0,
            period_start_ms,
            snr_db: -7,
            dt_s: 0.2,
            a_priori: None,
            low_confidence: false,
            family: None,
            fields: None,
            message_number: number,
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
    }
}

/// The RankedList of a period with these RankedMessages, numbered from `first_number`.
pub fn ranked_list(
    period_start_ms: i64,
    first_number: u32,
    ranked_messages: Vec<wsjt_rust_ranking::RankedMessage>,
) -> StationItem {
    StationItem::RankedList(Box::new(wsjt_rust_ranking::RankedList {
        period_decoded: wsjt_rust_ranking::receive::PeriodDecoded {
            period_start_ms,
            first_number,
            next_number: first_number + ranked_messages.len() as u32,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages,
        off_band: false,
        tally: None,
    }))
}

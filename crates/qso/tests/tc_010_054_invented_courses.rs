//! TC-010-054 "Invented courses of a QSO keep the general rules".
//!
//! Three OtherStations, an operator and a bad band do anything in any order, and after every step
//! the rules must hold. A course is made from its number, so every run plays the same ones. One
//! that breaks a rule is cut down until nothing more can be left out. Every second course has the
//! setting on that an OtherStation is left as soon as it works another one. Half of the courses
//! begin with "Answer callers" at "Always", and the operator changes it on the way.
//!
//! What the rules expect comes from the messages on the air, the operator's acts and what the QSO
//! gives its neighbours (the message to send, endPending, the own parity, log entries,
//! QSOInLogAlready, QSOEnded, waitingCallers), never from its state. The stage of a QSO too comes
//! from the messages on the air, and the one the QSO gives is held against it. Where the SysmlModel leaves a
//! case open, the course goes on with what the QSO did.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use common::real::RealSettings;
use common::*;
use wsjt_rust_bandpicture::{DecodedMessage, FreeTextFields, MessageFamily, PayloadFields};
use wsjt_rust_qso::{CallStation, CompletedQSO, LeaveReason, QSOEnd, QSOStage, StartRefusal};
use wsjt_rust_ranking::{RankedList, RankingResultKind};
use wsjt_rust_settings::{AnswerCallers, LeaveMode};

const COURSES: u64 = 2000;
/// The calls of a CQ: so few that a course sees the last one.
const CQ_CALLS: i64 = 3;
/// The UnansweredCalls after which an OtherStation is given up.
const LEAVE_CALLS: i64 = 3;
/// The longest course in periods: shorter than the 10 minutes for which who was halted or given up
/// stays shut out, so that he does to its end.
const LONGEST: u64 = 31;
const _: () = assert!(LONGEST * 15 < 10 * 60);

const CALLS: [&str; 3] = [HIS, OTHER, "DL1AA"];
const GRIDS: [&str; 3] = ["FN42", "EN61", "JO62"];
/// The OtherStation the three send to beside the shack.
const FOURTH: &str = "JA1XX";

// The rules, as a failure prints them.
const ASKED_FOR: &str = "nothing is to be sent that nobody asked for";
const HALTED: &str = "a halt leaves nothing to send";
const EMERGENCY: &str =
    "after an emergency halt nobody is called until the operator begins a QSO or \
                         a CQ";
const PROTOCOL: &str = "his last message decides the answer";
const ENDS: &str = "a QSO ends at our RR73, at our 73 and at his 73, and at no other message";
const WAITING: &str = "whoever called and has no answer waits with his last message, and nobody \
                       else does";
const CALLING: &str = "who waits on top is called once the present one, before a RunningQSO with \
                       him, sends nothing new, or once he is given up or has ended: with \"After a \
                       CQ\" from a CQ on, until nobody waits or the operator halts, and with \
                       \"Always\" at any time, also after Halt QSO";
const PROTECTED: &str =
    "in a RunningQSO no caller takes the place of the OtherStation, and only the limit \
                         gives it up";
const STAGE: &str = "a QSO is a RunningQSO once both have sent each other a message in it, also \
                     before an interruption, and a ValidQSO once it is complete";
const PERIODS: &str = "the shack never sends in the periods of the OtherStation";
const ADDRESSEE: &str =
    "what is sent goes to the OtherStation that was clicked or that waits on top of \
                         a list while callers are called, or is the CQ that was asked for";
const WAIT: &str =
    "a QSO is without a message only from a call that can be the last one until the \
                    list of a later period";
const WAIT_EACH: &str =
    "before a RunningQSO no further call is ready before the list after the last \
                         one while callers are called, after a CQ or with \"Always\", nor with the \
                         setting on";
const READY: &str = "in a RunningQSO the next message is ready at once after a transmission that \
                     cannot be the last one";
const LEAVE: &str = "with the setting on an OtherStation is left, before a RunningQSO with it, at \
                     the first list in which it begins with another one, and for this reason never \
                     else";
const CLICK: &str =
    "each click is taken, but for one on an OtherStation whose last message is a 73 to us";
const ONE_ENTRY: &str =
    "a completed QSO gives one log entry as it is complete, also while another \
                         is worked, and nothing else gives one";
const ENTRY: &str = "a log entry has the right callsign, band, mode and reports";
const LOGGED_LAST: &str = "a whole second QSO in a row with the OtherStation logged last gives \
                           QSOInLogAlready in place of a log entry";

/// A rule that does not hold, and what was seen.
struct Broken {
    rule: String,
    what: String,
}

type Holds = Result<(), Broken>;

fn hold(holds: bool, rule: &str, what: impl FnOnce() -> String) -> Holds {
    match holds {
        true => Ok(()),
        false => Err(Broken {
            rule: rule.into(),
            what: what(),
        }),
    }
}

// ---------------------------------------------------------------------------------------------
// A course.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Says {
    /// What an OtherStation that copied the shack's last message to it sends.
    Answer,
    /// Its last message once more.
    Again,
    Cq,
    /// To a fourth OtherStation.
    ToAnother,
    Grid,
    Report,
    RogerReport,
    Rrr,
    Rr73,
    SeventyThree,
    /// "TU 73 GL" on its frequency.
    FreeText,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    /// Clicks the newest message of this OtherStation.
    Click(usize),
    /// Halt QSO.
    Halt,
    EmergencyHalt,
    Cq,
    /// Sets "Answer callers".
    AnswerCallers(AnswerCallers),
    /// No act of the operator: the receiver goes away and comes back.
    ReceiverGone,
}

/// The RankedList of a period, as it reaches the QSO.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum List {
    #[default]
    Missing,
    /// It counts no UnansweredCall.
    Incomplete,
    Complete,
}

/// One period.
#[derive(Debug, Clone, Default, PartialEq)]
struct Period {
    /// OtherStation, message and the report in it. An OtherStation that is silent and one that is
    /// not heard are the same to the shack: neither stands here.
    says: Vec<(usize, Says, i32)>,
    /// In the middle of the period, also while the shack transmits.
    middle: Option<Does>,
    /// At its end, after its messages.
    end: Option<Does>,
    /// The shack does not transmit in it.
    no_start: bool,
    list: List,
}

#[derive(Debug, Clone, PartialEq)]
struct Course {
    ft4: bool,
    /// The setting: an OtherStation is left as soon as it works another one.
    leaves: bool,
    /// "Answer callers" at its beginning.
    answer_callers: AnswerCallers,
    periods: Vec<Period>,
}

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.roll() % n
    }
    fn percent(&mut self, n: u64) -> bool {
        self.below(100) < n
    }
    fn act(&mut self) -> Does {
        match self.below(25) {
            0..=14 => Does::Click(self.below(3) as usize),
            15..=16 => Does::Halt,
            17..=18 => Does::EmergencyHalt,
            19..=20 => Does::Cq,
            21..=22 => Does::AnswerCallers(AnswerCallers::AfterCq),
            23 => Does::AnswerCallers(AnswerCallers::Always),
            _ => Does::ReceiverGone,
        }
    }
}

fn invent(number: u64) -> Course {
    use Says::*;
    const ANYTHING: [Says; 10] = [
        Again,
        Cq,
        ToAnother,
        Grid,
        Report,
        RogerReport,
        Rrr,
        Rr73,
        SeventyThree,
        FreeText,
    ];
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let ft4 = dice.percent(30);
    // Where every list is incomplete, no OtherStation is given up, and the course goes on longer.
    let list = match dice.percent(50) {
        true => List::Complete,
        false => List::Incomplete,
    };
    // How much of what is said fits nothing, and how often the operator acts.
    let wild = 10 + dice.below(40);
    let busy = 10 + dice.below(25);
    let length = LONGEST - 19 + dice.below(20);
    let periods = (0..length).map(|_| {
        let mut period = Period::default();
        if !dice.percent(12) {
            period.list = list;
        }
        for other_station in 0..CALLS.len() {
            // The operator works mostly the first.
            if !dice.percent(if other_station == 0 { 75 } else { 35 }) {
                continue;
            }
            let says = match dice.percent(wild) {
                true => ANYTHING[dice.below(ANYTHING.len() as u64) as usize],
                false => Answer,
            };
            let report_db = dice.below(40) as i32 - 24;
            period.says.push((other_station, says, report_db));
        }
        period.middle = dice.percent(busy / 3).then(|| dice.act());
        period.end = dice.percent(busy).then(|| dice.act());
        period.no_start = dice.percent(8);
        period
    });
    let periods = periods.collect();
    Course {
        ft4,
        leaves: number.is_multiple_of(2),
        answer_callers: match (number / 2).is_multiple_of(2) {
            true => AnswerCallers::AfterCq,
            false => AnswerCallers::Always,
        },
        periods,
    }
}

// ---------------------------------------------------------------------------------------------
// What is said on the air.

fn hz(other_station: usize) -> f64 {
    900.0 + 300.0 * other_station as f64
}

/// To whom a message is and what it says: "K1ABC HB9BLA R-07" gives K1ABC and "R-07".
fn parts(text: &str) -> (&str, &str) {
    let mut words = text.splitn(3, ' ');
    let to = words.next().unwrap_or_default();
    (to, words.nth(1).unwrap_or_default())
}

/// The SignalReport in what a message says, with or without its R.
fn report_in(said: &str) -> Option<&str> {
    let report = said.strip_prefix('R').unwrap_or(said);
    report.starts_with(['+', '-']).then_some(report)
}

fn is_roger_report(said: &str) -> bool {
    said.starts_with('R') && report_in(said).is_some()
}

fn is_free_text(message: &DecodedMessage) -> bool {
    message.family == Some(MessageFamily::FreeText)
}

fn is_to_another(message: &DecodedMessage) -> bool {
    message.content.starts_with(FOURTH)
}

fn free_text(text: &str) -> DecodedMessage {
    DecodedMessage {
        content: text.into(),
        family: Some(MessageFamily::FreeText),
        fields: Some(PayloadFields::FreeText(FreeTextFields {
            value: text.into(),
        })),
        ..to_me("73")
    }
}

/// A message of the shack to an OtherStation, by its step of the exchange.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The grid locator, to one who has sent the shack nothing.
    Call,
    Report,
    RogerReport,
    Rr73,
    SeventyThree,
}

fn step_of(said: &str) -> Step {
    match said {
        "RR73" => Step::Rr73,
        "73" => Step::SeventyThree,
        _ if is_roger_report(said) => Step::RogerReport,
        _ if report_in(said).is_some() => Step::Report,
        _ => Step::Call,
    }
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// What the shack and one OtherStation have told each other in one QSO.
#[derive(Debug, Clone, Default)]
struct Told {
    his_report: Option<String>,
    our_report: Option<String>,
    /// He has sent R and report, which says that he has the shack's report.
    he_rogers: bool,
    /// The QSO is complete. It stays the present one until the shack has sent him a report in a new
    /// one.
    complete: bool,
    /// His plain report since then: that of the new QSO.
    new_report: Option<String>,
}

impl Told {
    /// He or the shack confirms: whether that completes the QSO.
    fn confirmed(&mut self) -> bool {
        let both = self.his_report.is_some() && (self.our_report.is_some() || self.he_rogers);
        let completes = both && !self.complete;
        self.complete |= both;
        completes
    }
}

#[derive(Debug, Clone, Default)]
struct OtherStation {
    told: Told,
    /// His newest message, with its period; no free text, which names nobody.
    newest: Option<(DecodedMessage, i64)>,
    /// The shack's last message to him that went out.
    ours: Option<String>,
    /// The answer his last message to the shack asks for; none after his 73.
    asks_for: Option<Step>,
    /// That message, as long as its answer has not gone out and he is still there.
    unanswered: Option<DecodedMessage>,
    /// He was halted or given up and not called since; the answer he had asked for last then.
    shut_out: Option<Option<Step>>,
    /// The model leaves open whether he waits.
    unclear: bool,
    /// The shack has called him, by which the QSO with him began. What he sent before is no part of
    /// it, but for the message he was called on.
    was_called: bool,
    /// His last message is an RR73 to a report the shack has never sent him. The model leaves open
    /// whether a report of his from before he was called counts as received.
    rogers_nothing: bool,
    /// The transmissions of the same step to him, one after the other.
    repeated: i64,
    /// He has sent the shack a message in the QSO with him, and the shack has sent him one, also
    /// before an interruption.
    he_sent: bool,
    we_sent: bool,
    /// A new QSO has begun after the complete one, and the shack has not sent him a report in it.
    anew: bool,
}

impl OtherStation {
    /// How far the QSO with him is ('FR-041', 'FR-042').
    fn stage(&self) -> QSOStage {
        if self.told.complete && !self.anew {
            QSOStage::ValidQSO
        } else if self.he_sent && self.we_sent {
            QSOStage::RunningQSO
        } else {
            QSOStage::BeforeRunningQSO
        }
    }

    /// Whether what he says to the shack belongs to the QSO that is in the log ('CL-010-34').
    fn belongs_to_logged(&self, said: &str) -> bool {
        self.told.complete && (is_roger_report(said) || ["RRR", "RR73", "73"].contains(&said))
    }

    /// The QSO with him goes on by his call, his report or the shack's call, or a new one begins
    /// after the complete one.
    fn goes_on(&mut self) {
        if self.told.complete && !self.anew {
            (self.anew, self.he_sent, self.we_sent) = (true, false, false);
        }
    }

    /// He says this to the shack; `is_worked`: he is the OtherStation of the running QSO.
    fn has_sent(&mut self, said: &str, is_worked: bool) {
        if !self.was_called {
            return;
        }
        if self.belongs_to_logged(said) {
            self.anew &= !is_worked;
        } else if is_worked || self.anew || !self.told.complete {
            self.goes_on();
            self.he_sent = true;
        }
    }
}

/// Whom the shack sends to: by the operator's last act, or as a caller.
#[derive(Debug, Clone, Copy, PartialEq)]
enum For {
    /// Nobody since the start, a halt or an end.
    Nobody,
    Cq,
    OtherStation(usize),
}

/// The newest transmission to the OtherStation of the running QSO, since he was called.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sent {
    No,
    /// In this period.
    In(i64),
    /// The operator has chosen him again after it.
    ChosenAgain,
}

/// The call of the OtherStation the operator chose last, or that was called as a caller last.
#[derive(Debug, Clone, Copy)]
struct Called {
    /// The period of the message he was called on.
    on: i64,
    /// He works the fourth OtherStation, by the lists the QSO was given.
    works_fourth: bool,
}

/// How often there was something to judge.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    courses: usize,
    log_entries: usize,
    in_log_already: usize,
    /// QSOs completed while another OtherStation or none was the QSO's.
    completed_aside: usize,
    /// Answers in a QSO that was in the log already.
    late_answers: usize,
    signed_off: usize,
    clicks_refused: usize,
    /// Transmissions after which the QSO waited without a message.
    waits: usize,
    /// Transmissions in a RunningQSO after which the next message was ready though callers are called
    /// or the setting is on.
    ready_at_once: usize,
    /// OtherStations left as they began with another one.
    left_for_another: usize,
    /// OtherStations that began with another one in a RunningQSO and were kept with the setting on.
    kept_for_another: usize,
    /// Lists with a caller on top who would have been called but for the RunningQSO.
    protected: usize,
    /// Callers called while a CQ runs, after an end and in place of an OtherStation with nothing
    /// new.
    cqs_answered: usize,
    called_after_an_end: usize,
    called_in_place: usize,
    /// Those called with a message of an earlier period than that of the list.
    called_late: usize,
    /// Lists with a caller on top while none is called.
    left_waiting: usize,
    /// Callers called with "Always" without a CQ, and those of them right after Halt QSO.
    called_without_a_cq: usize,
    called_after_halt_qso: usize,
    /// Lists with a caller on top who is not called with "Always" because of an emergency halt.
    left_after_an_emergency: usize,
    /// Lists with a caller on top who is not called as the operator went back to "After a CQ".
    left_back_on_after_a_cq: usize,
    /// QSOs in progress as the operator went back to "After a CQ".
    going_on_after_a_cq: usize,
}

struct Play {
    b: Bench,
    ft4: bool,
    leaves: bool,
    other_stations: [OtherStation; 3],
    asked: For,
    /// The steps one of which is to be sent to the OtherStation of the running QSO.
    due: Vec<Step>,
    sent: Sent,
    /// He has sent something new since then.
    has_new: bool,
    called: Called,
    /// Callers are called after a CQ: one was begun, and neither the operator nor an empty list has
    /// ended it. None: that list is missing, and the model leaves open whether a later one ends it.
    calling: Option<bool>,
    /// "Answer callers" as the operator set it last.
    answer_callers: AnswerCallers,
    /// He went back from "Always" and has begun no CQ since.
    is_back: bool,
    /// His last act to begin or end something was Halt QSO.
    halted_qso: bool,
    /// An emergency halt, and nothing has begun since.
    emergency: bool,
    /// The complete list of the period right after the last transmission has come.
    is_listed: bool,
    /// The period of the shack's last transmission.
    last_sent: Option<i64>,
    /// The period of the shack's last message to the OtherStation of the running QSO, until the
    /// list of a later period has come or he was chosen again.
    unjudged: Option<i64>,
    /// The OtherStation of the last log entry.
    logged_last: Option<usize>,
    seen: Seen,
    /// The course in plain words.
    log: Vec<String>,
}

thread_local! {
    /// The start of the real settings reads the whole country file. No course alters a setting
    /// there ("Answer callers" stands in the Values of the Bench), so the courses of a thread share
    /// theirs.
    static RUNNING: RefCell<Option<Rc<RealSettings>>> = const { RefCell::new(None) };
}

impl Play {
    fn new(ft4: bool, leaves: bool, answer_callers: AnswerCallers) -> Self {
        let running = RUNNING.with_borrow_mut(|running| {
            let running = running.get_or_insert_with(|| Bench::new().settings.clone());
            running.clone()
        });
        let mode = if ft4 { Ft4 } else { Ft8 };
        let mut b = Bench::on(Some(running), |s| {
            s.values.mode = mode;
            s.values.answer_callers = answer_callers;
            let keys = &mut s.values.strategy.auto_keys;
            keys.leave_when_working_another = leaves;
            keys.leave_mode = LeaveMode::Calls;
            keys.leave_calls = Some(LEAVE_CALLS);
            keys.cq_calls = CQ_CALLS;
        });
        b.take();
        // Without a Hound, a contest and a Fox nothing in these courses comes from the passing of
        // time alone.
        b.longest_step_ms = i64::MAX;
        Play {
            b,
            ft4,
            leaves,
            other_stations: Default::default(),
            asked: For::Nobody,
            due: Vec::new(),
            sent: Sent::No,
            has_new: false,
            called: Called {
                on: 0,
                works_fourth: false,
            },
            calling: Some(false),
            answer_callers,
            is_back: false,
            halted_qso: false,
            emergency: false,
            is_listed: false,
            last_sent: None,
            unjudged: None,
            logged_last: None,
            seen: Seen {
                courses: 1,
                ..Seen::default()
            },
            log: Vec::new(),
        }
    }

    fn says(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    // The rules.

    /// Judges what an event gave: the log entries, who waits and the message to send. `completes`:
    /// the OtherStation whose QSO the event completes. `ends`: it ends the running QSO by a
    /// message.
    fn judge(&mut self, completes: Option<usize>, ends: bool) -> Holds {
        self.judge_log(completes, ends)?;
        self.judge_waiting()?;
        self.judge_sending()
    }

    fn judge_log(&mut self, completes: Option<usize>, ends: bool) -> Holds {
        let calls = self.b.take();
        let entries = completed(&calls);
        let already = calls.iter().filter_map(|call| match call {
            Call::InLogAlready(item) => Some(item.other_callsign.clone()),
            _ => None,
        });
        let already: Vec<String> = already.collect();
        for entry in &entries {
            let of = |report: &Option<String>| report.clone().unwrap_or("none".into());
            self.says(format!(
                "  -> log entry: {}, report sent {}, received {}",
                entry.call,
                of(&entry.rst_sent),
                of(&entry.rst_rcvd)
            ));
        }
        for call in &already {
            self.says(format!("  -> QSOInLogAlready: {call}"));
        }

        let given = entries.len() + already.len();
        hold(
            given == usize::from(completes.is_some()),
            ONE_ENTRY,
            || match completes {
                None => "logged, though no QSO has become complete".into(),
                Some(s) => format!("{given} for the complete QSO with {}", CALLS[s]),
            },
        )?;
        if let Some(s) = completes {
            let is_logged_last = self.logged_last == Some(s);
            hold(
                entries.is_empty() == is_logged_last,
                LOGGED_LAST,
                || match is_logged_last {
                    true => format!("{} was logged last and gets a second entry", CALLS[s]),
                    false => format!("{} was not logged last and gets no entry", CALLS[s]),
                },
            )?;
            for call in &already {
                let what = || format!("QSOInLogAlready for {call}, not {}", CALLS[s]);
                hold(call == CALLS[s], ENTRY, what)?;
                self.seen.in_log_already += 1;
            }
            for entry in &entries {
                self.judge_entry(entry, s)?;
                self.logged_last = Some(s);
                self.seen.log_entries += 1;
            }
            self.seen.completed_aside += usize::from(self.asked != For::OtherStation(s));
        }

        let how_ended: Vec<QSOEnd> = common::ends(&calls).iter().map(|e| e.how_ended).collect();
        hold(!ends || how_ended.len() == 1, ENDS, || {
            format!("this message ends it, and it gives {how_ended:?}")
        })?;
        if how_ended.contains(&QSOEnd::Logged) {
            let is_complete = match self.asked {
                For::OtherStation(s) => self.other_stations[s].told.complete,
                _ => false,
            };
            hold(is_complete, ENDS, || {
                "it ends as a logged one and is not complete".into()
            })?;
        }
        if let (For::OtherStation(s), true) = (self.asked, how_ended.contains(&QSOEnd::GivenUp)) {
            self.says(format!("  -> {} is given up", CALLS[s]));
            let (stage, repeated) = (
                self.other_stations[s].stage(),
                self.other_stations[s].repeated,
            );
            let may_go = stage == QSOStage::BeforeRunningQSO || repeated >= LEAVE_CALLS;
            hold(may_go, PROTECTED, || {
                format!(
                    "{} is given up after {repeated} transmissions, in {stage:?}",
                    CALLS[s]
                )
            })?;
            // Who begins with another OtherStation does not wait anyway.
            self.shut_out(s);
        }
        if !how_ended.is_empty() {
            self.asked = For::Nobody;
        }
        Ok(())
    }

    /// The end of his QSO by a halt or at the limit.
    fn shut_out(&mut self, s: usize) {
        let other_station = &mut self.other_stations[s];
        other_station.shut_out = Some(other_station.asks_for);
        other_station.unanswered = None;
        other_station.unclear = false;
    }

    fn judge_entry(&self, entry: &CompletedQSO, s: usize) -> Holds {
        let told = &self.other_stations[s].told;
        let is = |what: &str, is: Option<&str>, expected: Option<&str>| {
            let or_none = |value: Option<&str>| value.unwrap_or("none").to_string();
            hold(is == expected, ENTRY, || {
                let (is, expected) = (or_none(is), or_none(expected));
                format!("the {what} of the entry is {is}, not {expected}")
            })
        };
        // How ADIF names the modes; the Bench's dial stands on 14.074 MHz.
        let (mode, submode) = match self.ft4 {
            true => ("MFSK", Some("FT4")),
            false => ("FT8", None),
        };
        is("callsign", Some(&entry.call), Some(CALLS[s]))?;
        is("band", entry.band.as_deref(), Some("20m"))?;
        is("mode", Some(&entry.mode), Some(mode))?;
        is("submode", entry.submode.as_deref(), submode)?;
        // A report the shack never sent is lacking in the entry ('CL-085-02').
        let (sent, received) = (entry.rst_sent.as_deref(), entry.rst_rcvd.as_deref());
        is("report sent", sent, told.our_report.as_deref())?;
        is("report received", received, told.his_report.as_deref())
    }

    fn judge_waiting(&mut self) -> Holds {
        let waiting = self.b.waiting();
        for (s, call) in CALLS.into_iter().enumerate() {
            let is = waiting.iter().find(|(callsign, _)| callsign == call);
            let is = is.map(|(_, text)| text.clone());
            let goes_on = self.asked == For::OtherStation(s);
            let other_station = &mut self.other_stations[s];
            if other_station.unclear && !goes_on {
                continue;
            }
            let expected = other_station.unanswered.as_ref().filter(|_| !goes_on);
            let expected = expected.map(|message| message.content.clone());
            // An OtherStation that repeats after its complete QSO is given up at the limit, which
            // nothing but this shows ('CL-010-45').
            let at_limit = other_station.told.complete && other_station.repeated >= LEAVE_CALLS;
            if expected.is_some() && is.is_none() && at_limit {
                self.shut_out(s);
                continue;
            }
            hold(is == expected, WAITING, || {
                let or_none = |text: Option<String>| text.unwrap_or("nothing".into());
                let (is, expected) = (or_none(is), or_none(expected));
                format!("{call} waits with {is}, not with {expected}")
            })?;
        }
        Ok(())
    }

    /// The stage the QSO gives Auto.
    fn judge_stage(&self) -> Holds {
        let (For::OtherStation(s), Some(counts)) = (self.asked, self.b.qso.qso_counts()) else {
            return Ok(());
        };
        let (is, expected) = (counts.qso_stage, self.other_stations[s].stage());
        hold(is == expected, STAGE, || {
            format!(
                "the QSO with {} is given as {is:?}, not {expected:?}",
                CALLS[s]
            )
        })
    }

    fn judge_sending(&mut self) -> Holds {
        self.judge_stage()?;
        let pending = self.b.qso.end_pending();
        let Some(text) = self.b.text() else {
            if pending {
                let is_with_station = matches!(self.asked, For::OtherStation(_));
                return hold(is_with_station && self.unjudged.is_some(), WAIT, || {
                    format!(
                        "it waits, though no message to {:?} is to be judged",
                        self.asked
                    )
                });
            }
            let what = || "it is withdrawn, though nothing ended it".into();
            return hold(self.asked == For::Nobody, ADDRESSEE, what);
        };
        hold(!pending, WAIT, || format!("it waits with \"{text}\" ready"))?;
        let to_send = |why: &str| format!("\"{text}\" is to be sent{why}");
        let (to, said) = parts(&text);
        let own_grid = &OWN_GRID[..4];
        let s = match self.asked {
            For::Nobody => return hold(false, ASKED_FOR, || to_send("")),
            For::Cq => {
                hold(to == "CQ", ADDRESSEE, || to_send(", not the CQ"))?;
                let cq = format!("CQ {OWN} {own_grid}");
                return hold(text == cq, PROTOCOL, || to_send(&format!(", not \"{cq}\"")));
            }
            For::OtherStation(s) => s,
        };
        hold(to == CALLS[s], ADDRESSEE, || {
            to_send(&format!(", not a message to {}", CALLS[s]))
        })?;
        let is_call = report_in(said).is_some() || ["RR73", "73", own_grid].contains(&said);
        let is_whole = is_call && text == format!("{to} {OWN} {said}");
        let follows = is_whole && self.due.contains(&step_of(said));
        hold(follows, PROTOCOL, || {
            to_send(&format!(", and due is {:?}", self.due))
        })?;
        let own_is_even = matches!(self.b.values.borrow().own_parity, Even);
        let newest = self.other_stations[s].newest.as_ref();
        let his_is_even = newest.map(|(_, period)| self.is_even(*period));
        hold(his_is_even != Some(own_is_even), PERIODS, || {
            to_send(&format!(" in the periods of {}", CALLS[s]))
        })
    }

    fn is_even(&self, period: i64) -> bool {
        (period / self.b.period_ms()) % 2 == 0
    }

    /// Whether callers are called now; None where the model leaves it open.
    fn answers(&self) -> Option<bool> {
        match self.answer_callers {
            _ if self.emergency => Some(false),
            AnswerCallers::Always => Some(true),
            AnswerCallers::AfterCq => self.calling,
        }
    }

    // What happens.

    /// Time passes.
    fn to(&mut self, ms: i64) -> Holds {
        self.b.to(ms);
        self.judge(None, false)
    }

    fn act(&mut self, does: Does) -> Holds {
        match does {
            Does::Click(s) => self.click(s),
            Does::Halt | Does::EmergencyHalt => {
                if let For::OtherStation(s) = self.asked {
                    self.shut_out(s);
                }
                self.calling = Some(false);
                if does == Does::Halt {
                    // It does not take an emergency halt back.
                    self.says("the operator halts the QSO");
                    self.halted_qso = true;
                    self.b.halt();
                } else {
                    self.says("the operator asks for an emergency halt");
                    (self.emergency, self.halted_qso) = (true, false);
                    self.b.emergency_halt();
                }
                self.judge_log(None, false)?;
                self.asked = For::Nobody;
                let text = self.b.text();
                hold(text.is_none(), HALTED, || {
                    format!("\"{}\" is still to be sent", text.unwrap_or_default())
                })?;
                self.judge_waiting()
            }
            Does::Cq => {
                self.says("the operator calls CQ");
                self.b.start_cq();
                self.judge_log(None, false)?;
                self.asked = For::Cq;
                self.calling = Some(true);
                (self.emergency, self.halted_qso, self.is_back) = (false, false, false);
                self.judge_waiting()?;
                self.judge_sending()
            }
            Does::AnswerCallers(answer_callers) => {
                self.says(format!(
                    "the operator sets \"Answer callers\" to {answer_callers:?}"
                ));
                let before = std::mem::replace(&mut self.answer_callers, answer_callers);
                if (before, answer_callers) == (AnswerCallers::Always, AnswerCallers::AfterCq) {
                    self.is_back = true;
                    let is_in_qso = matches!(self.asked, For::OtherStation(_));
                    self.seen.going_on_after_a_cq += usize::from(is_in_qso);
                }
                self.b.values.borrow_mut().answer_callers = answer_callers;
                self.b.run();
                // It counts from the next list on: what runs goes on.
                self.judge(None, false)
            }
            Does::ReceiverGone => {
                self.says("the receiver goes away and comes back");
                self.calling = Some(false);
                self.b.set_receive_ready(false);
                self.judge(None, false)?;
                self.b.set_receive_ready(true);
                self.judge(None, false)
            }
        }
    }

    /// An OtherStation is called, which the QSO has taken: with the message he waits with, else
    /// with his newest one.
    fn is_called(&mut self, s: usize) -> Holds {
        let goes_on = self.asked == For::OtherStation(s);
        let other_station = &mut self.other_stations[s];
        let (newest, period) = other_station.newest.clone().expect("a message of his");
        let to_shack = parts(&newest.content).0 == OWN;
        let waits = other_station.unanswered.is_some() && !goes_on;
        self.due = match (waits, other_station.asks_for) {
            (true, Some(step)) => vec![step],
            (false, Some(step)) if to_shack => vec![step],
            // The OtherStation of the running QSO chosen again on a CQ of his, or one that may
            // wait.
            (_, Some(step)) if goes_on || other_station.unclear => vec![Step::Call, step],
            _ => vec![Step::Call],
        };
        if other_station.rogers_nothing {
            self.due.push(Step::Report);
        }
        let on_message = match (&other_station.unanswered, waits) {
            (Some(message), true) => message.content.clone(),
            _ => newest.content.clone(),
        };
        let (to, said) = parts(&on_message);
        let report = report_in(said).filter(|_| to == OWN).map(String::from);
        let told = &mut other_station.told;
        if !other_station.was_called {
            told.he_rogers = report.is_some() && is_roger_report(said);
            told.his_report = report;
        } else if told.complete && told.new_report.is_none() && !is_roger_report(said) {
            // Chosen on a report of the logged QSO, he begins the new one with it.
            told.new_report = report;
        }
        other_station.was_called = true;
        // His last message to the shack decides while it has no answer, also after a later CQ of his
        // ('CL-010-02').
        let open = other_station
            .unanswered
            .as_ref()
            .filter(|_| !other_station.unclear);
        let decides = open.map_or(&newest.content, |open| &open.content).clone();
        let (to, said) = parts(&decides);
        if to == OWN {
            other_station.has_sent(said, true);
        } else {
            other_station.goes_on();
        }
        if !(to_shack && goes_on) {
            self.called = Called {
                on: period,
                works_fourth: is_to_another(&newest),
            };
        }
        other_station.shut_out = None;
        if std::mem::take(&mut other_station.unclear) {
            // His last message asked for nothing new while he was shut out. That is over with this
            // call, and only what he sends from now on can make him wait ('CL-010-55').
            other_station.unanswered = None;
        }
        self.sent = match (goes_on, self.sent) {
            (true, Sent::In(_) | Sent::ChosenAgain) => Sent::ChosenAgain,
            _ => Sent::No,
        };
        self.has_new = false;
        // Every start gives the message at once.
        self.unjudged = None;
        self.judge_log(None, false)?;
        (self.emergency, self.halted_qso) = (false, false);
        self.asked = For::OtherStation(s);
        self.judge_waiting()?;
        self.judge_sending()
    }

    fn click(&mut self, s: usize) -> Holds {
        let Some((message, period)) = self.other_stations[s].newest.clone() else {
            return Ok(());
        };
        self.says(format!("the operator clicks \"{}\"", message.content));
        let call_station = CallStation {
            received_message: DecodedMessage {
                period_start_ms: T0 + period,
                ..message.clone()
            },
            chosen_by_operator: true,
        };
        let refused = self.b.start(|q| q.call_station(call_station));
        let refused = refused.map(|refused| refused.reason);
        let expected =
            (parts(&message.content) == (OWN, "73")).then_some(StartRefusal::NothingToAnswer);
        hold(refused == expected, CLICK, || match refused {
            Some(reason) => format!("it is refused: {reason:?}"),
            None => format!("it is taken, though {} has sent his 73", CALLS[s]),
        })?;
        if refused.is_some() {
            self.says("  -> refused: he has sent his 73");
            self.seen.clicks_refused += 1;
            return self.judge(None, false);
        }
        self.other_stations[s].repeated = 0;
        self.is_called(s)
    }

    /// Takes what a message of an OtherStation tells the shack: whether it completes his QSO and
    /// whether it ends the running one.
    fn tells(&mut self, s: usize, message: &DecodedMessage) -> (bool, bool) {
        let goes_on = self.asked == For::OtherStation(s);
        let other_station = &mut self.other_stations[s];
        let (to, said) = parts(&message.content);
        if !is_free_text(message) && to == OWN {
            other_station.has_sent(said, goes_on);
        }
        if is_free_text(message) || (to, said) == (OWN, "73") {
            other_station.unanswered = None;
            // A free text names nobody: a click finds the message before it.
            if !is_free_text(message) {
                other_station.asks_for = None;
            }
            other_station.unclear = false;
            return (other_station.told.confirmed(), goes_on);
        }
        if to != OWN {
            // A CQ of his is no message to another OtherStation.
            if to == FOURTH {
                other_station.unanswered = None;
                other_station.unclear = false;
            }
            return (false, false);
        }
        let told = &mut other_station.told;
        let mut completes = false;
        other_station.rogers_nothing = false;
        let step = match said {
            "RRR" | "RR73" => {
                let has_his_report = told.his_report.is_some();
                let has_ours = told.our_report.is_some() || told.he_rogers;
                other_station.rogers_nothing = !told.complete && !has_ours;
                completes = told.confirmed();
                match has_his_report {
                    true => Step::SeventyThree,
                    false => Step::Report,
                }
            }
            _ => match report_in(said) {
                Some(_) if !other_station.was_called => match is_roger_report(said) {
                    true => Step::Rr73,
                    false => Step::RogerReport,
                },
                Some(report) if is_roger_report(said) => {
                    if !told.complete {
                        told.his_report = Some(report.into());
                        told.he_rogers = true;
                    }
                    Step::Rr73
                }
                Some(report) => {
                    match told.complete {
                        true => told.new_report = Some(report.into()),
                        false => told.his_report = Some(report.into()),
                    }
                    Step::RogerReport
                }
                None => Step::Report,
            },
        };
        other_station.asks_for = Some(step);
        if goes_on {
            self.due = vec![step];
            if other_station.rogers_nothing {
                self.due.push(Step::Report);
            }
            let ours = other_station
                .ours
                .as_deref()
                .map(|ours| step_of(parts(ours).1));
            self.has_new |= matches!(self.sent, Sent::In(_)) && ours != Some(step);
        } else if other_station.shut_out == Some(Some(step)) {
            // Whether an earlier message of another step still makes him wait is left open.
            other_station.unclear |= other_station.unanswered.is_some();
            return (completes, false);
        }
        other_station.unanswered = Some(message.clone());
        other_station.unclear = false;
        (completes, false)
    }

    /// The transmission of the message to send starts.
    fn transmits(&mut self, text: &str, period: i64) -> Holds {
        self.says(format!("{OWN} sends \"{text}\""));
        self.last_sent = Some(period);
        self.is_listed = false;
        let mut completes = None;
        let mut ends = false;
        let said = parts(text).1;
        if let For::OtherStation(s) = self.asked {
            self.sent = Sent::In(period);
            self.has_new = false;
            self.unjudged = Some(period);
            let other_station = &mut self.other_stations[s];
            let step = step_of(said);
            let before = other_station
                .ours
                .as_deref()
                .map(|ours| step_of(parts(ours).1));
            other_station.repeated = match before == Some(step) {
                true => other_station.repeated + 1,
                false => 1,
            };
            other_station.ours = Some(text.into());
            other_station.unanswered = None;
            other_station.we_sent = true;
            let told = &mut other_station.told;
            if other_station.rogers_nothing && step == Step::Report {
                // It has not counted as received.
                told.his_report = None;
                other_station.rogers_nothing = false;
            }
            if let Some(report) = report_in(said) {
                if told.complete {
                    *told = Told {
                        his_report: told.new_report.take(),
                        ..Told::default()
                    };
                    other_station.anew = false;
                }
                told.our_report = Some(report.into());
            }
            ends = matches!(step, Step::Rr73 | Step::SeventyThree);
            self.seen.late_answers += usize::from(ends && told.complete);
            if step == Step::Rr73 {
                completes = told.confirmed().then_some(s);
            }
        }
        self.b.transmit_of(text, period);
        let waits = self.b.qso.end_pending();
        self.seen.waits += usize::from(waits);
        if let (For::OtherStation(s), false) = (self.asked, ends) {
            let (stage, repeated) = (
                self.other_stations[s].stage(),
                self.other_stations[s].repeated,
            );
            let each = self.answers() == Some(true) || self.leaves;
            if stage == QSOStage::BeforeRunningQSO {
                hold(waits || !each, WAIT_EACH, || {
                    format!("\"{text}\" has begun, and the next call is ready")
                })?;
            } else if repeated < LEAVE_CALLS {
                hold(!waits, READY, || {
                    format!("\"{text}\" has begun for the {repeated}. time, and the next waits")
                })?;
                self.seen.ready_at_once += usize::from(each);
            }
        }
        self.judge(completes, ends)
    }

    /// What an OtherStation that copied the shack's last message to it sends.
    fn answer(&self, s: usize) -> Says {
        let Some(ours) = &self.other_stations[s].ours else {
            return Says::Cq;
        };
        match step_of(parts(ours).1) {
            Step::Rr73 => Says::SeventyThree,
            Step::SeventyThree => Says::Cq,
            Step::RogerReport => Says::Rr73,
            Step::Report => Says::RogerReport,
            Step::Call => Says::Report,
        }
    }

    fn message(&self, s: usize, says: Says, report_db: i32) -> Option<DecodedMessage> {
        let to_shack = |said: &str| standard(OWN, CALLS[s], said);
        let message = match says {
            Says::Answer => return self.message(s, self.answer(s), report_db),
            Says::Again => {
                let newest = self.other_stations[s].newest.as_ref();
                return newest.map(|(message, _)| message.clone());
            }
            Says::Cq => standard("CQ", CALLS[s], GRIDS[s]),
            Says::ToAnother => standard(FOURTH, CALLS[s], "-10"),
            Says::Grid => to_shack(GRIDS[s]),
            Says::Report => to_shack(&format!("{report_db:+03}")),
            Says::RogerReport => to_shack(&format!("R{report_db:+03}")),
            Says::Rrr => to_shack("RRR"),
            Says::Rr73 => to_shack("RR73"),
            Says::SeventyThree => to_shack("73"),
            Says::FreeText => free_text("TU 73 GL"),
        };
        Some(DecodedMessage {
            frequency_hz: hz(s),
            // Another with nearly each message, so that an old report shows.
            snr_db: -(s as i32) * 3 - report_db.rem_euclid(9),
            ..message
        })
    }

    /// A message of an OtherStation is decoded; it becomes the one the QSO was given, with its
    /// number.
    fn decodes(&mut self, s: usize, message: &mut DecodedMessage, period: i64) -> Holds {
        self.says(format!("{} sends \"{}\"", CALLS[s], message.content));
        *message = self.b.hear_now(message.clone(), period);
        // A free text names nobody: it is his 73 only once the shack has his report.
        let has_his_report = !self.due.contains(&Step::Call) && !self.due.contains(&Step::Report);
        let counts = match is_free_text(message) {
            true => self.asked == For::OtherStation(s) && has_his_report,
            false => true,
        };
        if !is_free_text(message) {
            self.other_stations[s].newest = Some((message.clone(), period));
        }
        let (completes, ends) = match counts {
            true => self.tells(s, message),
            false => (false, false),
        };
        if ends {
            self.seen.signed_off += usize::from(!completes);
        }
        self.judge(completes.then_some(s), ends)
    }

    fn period(&mut self, n: usize, period: &Period) -> Holds {
        self.says(format!("-- period {}", n + 1));
        let length = self.b.period_ms();
        let start = n as i64 * length;
        self.to(start)?;
        let own = matches!(self.b.values.borrow().own_parity, Even) == self.is_even(start);
        let text = self.b.text().filter(|_| own && !period.no_start);
        let sends = text.is_some();
        if own && period.no_start && self.b.text().is_some() {
            self.says(format!("{OWN} misses its period"));
        }
        if let Some(text) = text {
            self.transmits(&text, start)?;
        }
        if let Some(does) = period.middle {
            self.to(start + length * 4 / 10)?;
            self.act(does)?;
        }
        // While it transmits the shack hears nothing.
        let mut heard = Vec::new();
        for (s, says, report_db) in period.says.iter().filter(|_| !sends) {
            // An OtherStation sends in the one parity.
            let newest = self.other_stations[*s].newest.as_ref();
            let his = newest.map(|(_, period)| self.is_even(*period));
            if his.is_none_or(|his| his == self.is_even(start)) {
                let message = self.message(*s, *says, *report_db);
                heard.extend(message.map(|message| (*s, message)));
            }
        }
        self.to(start + length)?;
        for (s, message) in &mut heard {
            self.decodes(*s, message, start)?;
        }
        self.b.end_period(start);
        self.judge(None, false)?;
        match period.list {
            List::Missing => {}
            List::Incomplete => self.ranked_list(start, sends, false, &heard)?,
            List::Complete => self.ranked_list(start, sends, true, &heard)?,
        }
        period.end.map_or(Ok(()), |does| self.act(does))
    }

    /// The RankedList of a period comes, by which the QSO counts its UnansweredCalls, sees that
    /// he begins with another OtherStation and calls who waits.
    fn ranked_list(
        &mut self,
        start: i64,
        transmit_period: bool,
        complete: bool,
        heard: &[(usize, DecodedMessage)],
    ) -> Holds {
        self.says(match complete {
            true => "the RankedList of the period comes",
            false => "the RankedList of the period comes, incomplete",
        });
        // The waiting callers are on top, each with the message he waits with ('CL-039-40'); the
        // others have no rank. Which caller comes first is ranking's choice; here it is the one
        // whose message was decoded first. A free text names no OtherStation.
        let mut callers = self.b.qso.waiting_callers();
        callers.sort_by_key(|caller| caller.received_message.message_number);
        let first = callers.first().map(|caller| {
            let call = |call: &&str| **call == caller.callsign;
            let s = CALLS.iter().position(call);
            let period = caller.received_message.period_start_ms - T0;
            (s.expect("one of the three"), period)
        });
        let ranked = callers.iter().zip(1..).map(|(caller, rank)| {
            let message = &caller.received_message;
            let mut ranked = listed(message, message.period_start_ms);
            ranked.rank = Some(rank);
            ranked.result_kind = Some(RankingResultKind::CallsOwnCallsign);
            ranked
        });
        let is_caller = |message: &DecodedMessage| {
            let number = |c: &wsjt_rust_qso::WaitingCaller| c.received_message.message_number;
            callers.iter().any(|c| number(c) == message.message_number)
        };
        let others = heard.iter().map(|(_, message)| message);
        let others = others.filter(|message| !is_free_text(message) && !is_caller(message));
        let unranked = others.map(|message| listed(message, T0 + start));
        let ranked_messages = ranked.chain(unranked).collect();
        let list = RankedList {
            period_decoded: wsjt_rust_ranking::receive::PeriodDecoded {
                period_start_ms: T0 + start,
                first_number: 0,
                next_number: 0,
                complete,
                transmit_period,
                decoded_late: false,
            },
            ranked_messages,
            off_band: false,
            tally: None,
        };
        let before = self.asked;
        self.b.tell(|q| q.ranked_list(&list));
        self.unjudged = self.unjudged.filter(|sent| start <= *sent);
        self.judge_log(None, false)?;

        let length = self.b.period_ms();
        let is_right_after = self.last_sent == Some(start - length);
        self.is_listed |= complete && is_right_after;
        let in_time = self.last_sent.is_none_or(|sent| start <= sent + length);
        let is_always = self.answer_callers == AnswerCallers::Always;
        // None: the model leaves it open, as the list right after the last transmission is missing.
        let after_the_end = (is_always || in_time).then_some(true);
        let has_nothing_new = match self.sent {
            Sent::No => Some(false),
            Sent::In(period) if start <= period || self.has_new => Some(false),
            Sent::In(_) => self.is_listed.then_some(true),
            Sent::ChosenAgain => None,
        };
        let is_running = match self.asked {
            For::OtherStation(s) => self.other_stations[s].stage() != QSOStage::BeforeRunningQSO,
            _ => false,
        };
        let answers = self.answers();
        let is_due = match (first, before) {
            _ if !complete || answers == Some(false) => Some(false),
            (None, _) => Some(false),
            (_, For::Cq) => Some(true),
            (_, For::OtherStation(_)) if is_running => Some(false),
            _ if answers.is_none() => None,
            (_, For::Nobody) => after_the_end,
            (_, For::OtherStation(_)) if self.asked == For::Nobody => after_the_end,
            (_, For::OtherStation(_)) => has_nothing_new,
        };
        let is_called = first.is_some_and(|(s, _)| self.b.other().as_deref() == Some(CALLS[s]));
        hold(!(is_running && is_called), PROTECTED, || {
            format!("a caller takes the place of {before:?}")
        })?;
        hold(!(self.emergency && is_called), EMERGENCY, || {
            "a caller is called after it".into()
        })?;
        let would_be_called = complete && first.is_some() && answers == Some(true);
        self.seen.protected +=
            usize::from(is_running && would_be_called && has_nothing_new == Some(true));
        hold(is_due.is_none_or(|due| due == is_called), CALLING, || {
            let call = first.map_or("nobody", |(s, _)| CALLS[s]);
            match is_called {
                true => format!("{call} is called"),
                false => format!("{call} waits on top and is not called"),
            }
        })?;
        if let Some((s, period)) = first {
            if is_called {
                self.says(format!("  -> {} waits on top and is called", CALLS[s]));
                self.seen.cqs_answered += usize::from(before == For::Cq);
                self.seen.called_after_an_end += usize::from(before == For::Nobody);
                self.seen.called_in_place += usize::from(matches!(before, For::OtherStation(_)));
                self.seen.called_late += usize::from(period < start);
                if is_always {
                    // "Always" begins no calling that would go on with "After a CQ".
                    let is_without_a_cq = self.calling == Some(false);
                    self.seen.called_without_a_cq += usize::from(is_without_a_cq);
                    self.seen.called_after_halt_qso += usize::from(self.halted_qso);
                } else {
                    self.calling = Some(true);
                }
                return self.is_called(s);
            }
            self.seen.left_waiting += usize::from(answers == Some(false));
            let is_left = complete && before == For::Nobody;
            self.seen.left_after_an_emergency +=
                usize::from(is_left && is_always && self.emergency);
            self.seen.left_back_on_after_a_cq +=
                usize::from(is_left && self.is_back && !self.emergency && answers == Some(false));
        }
        if complete && self.asked == For::Nobody && self.calling == Some(true) {
            self.calling = match (is_right_after, in_time) {
                (true, _) => Some(false),
                (false, true) => Some(true),
                (false, false) => None,
            };
        }
        // An incomplete list judges nobody.
        if let (true, For::OtherStation(s)) = (complete, before) {
            let his = heard.iter().find(|(other_station, _)| *other_station == s);
            self.judge_leaving(s, start, his.map(|(_, message)| message))?;
        }
        self.judge_waiting()?;
        self.judge_sending()
    }

    /// Judges whether the list of a period, with this message of the OtherStation of the running
    /// QSO in it, had him left as one that begins with another OtherStation.
    fn judge_leaving(&mut self, s: usize, start: i64, his: Option<&DecodedMessage>) -> Holds {
        let to_another = his.is_some_and(is_to_another);
        let begins = to_another && !self.called.works_fourth && start > self.called.on;
        let left = self.b.qso.left().filter(|_| !self.b.active());
        let is_left = left.is_some_and(|left| left.leave_reason == LeaveReason::WorksAnother);
        let is_running = self.other_stations[s].stage() != QSOStage::BeforeRunningQSO;
        let is_due = self.leaves && begins && !is_running;
        hold(is_left == is_due, LEAVE, || match is_due {
            true => format!("{} begins with {FOURTH} and is not left for it", CALLS[s]),
            false => format!("{} is left as one that begins with another", CALLS[s]),
        })?;
        self.seen.kept_for_another += usize::from(self.leaves && begins && is_running);
        if is_left {
            // Only the limit and a halt shut him out.
            self.other_stations[s].shut_out = None;
            self.seen.left_for_another += 1;
        }
        // A CQ alone ends his QSOs; silence, a message to the shack and a free text do not.
        if to_another || his.is_some_and(|message| message.content.starts_with("CQ ")) {
            self.called.works_fourth = to_another;
        }
        Ok(())
    }
}

struct Played {
    broken: Option<Broken>,
    seen: Seen,
    log: Vec<String>,
}

fn played(course: &Course) -> Played {
    let mut play = Play::new(course.ft4, course.leaves, course.answer_callers);
    let holds = catch_unwind(AssertUnwindSafe(|| {
        let mut periods = course.periods.iter().enumerate();
        periods.try_for_each(|(n, period)| play.period(n, period))
    }));
    // A panic is one of the Bench, the QSO or this test; its message has been printed with its
    // place. It counts as a broken rule, so that its course is seen too.
    let holds = holds.unwrap_or_else(|panic| {
        // It may have left the shared settings unusable.
        RUNNING.take();
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        let text = text.unwrap_or("a panic without a text");
        let (rule, what) = text.split_once('\n').unwrap_or((text, "a panic"));
        hold(false, rule, || what.into())
    });
    Played {
        broken: holds.err(),
        seen: play.seen,
        log: play.log,
    }
}

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The course without each thing of its period `i` that can be left out alone, and first without
/// more than one, which is faster.
fn with_less(course: &Course, i: usize) -> Vec<Course> {
    let mut all = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Vec<Period>)| {
        let mut less = course.clone();
        leave_out(&mut less.periods);
        if less != *course {
            all.push(less);
        }
    };
    // Two periods, so that the others keep their parity.
    without(&|p| drop(p.drain(i..(i + 2).min(p.len()))));
    without(&|p| drop(p.remove(i)));
    without(&|p| p[i] = Period::default());
    without(&|p| p[i].middle = None);
    without(&|p| p[i].end = None);
    without(&|p| p[i].no_start = false);
    without(&|p| p[i].list = List::Missing);
    for k in 0..course.periods[i].says.len() {
        without(&|p| {
            p[i].says.remove(k);
        });
    }
    all
}

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut course: Course, rule: &str) -> Course {
    let still_breaks = |less: &Course| played(less).broken.is_some_and(|b| b.rule == rule);
    loop {
        let before = course.clone();
        let mut i = 0;
        while i < course.periods.len() {
            match with_less(&course, i).into_iter().find(still_breaks) {
                Some(less) => course = less,
                None => i += 1,
            }
        }
        if course == before {
            return course;
        }
    }
}

/// The broken rule, and the course of this number cut down to what breaks it.
fn report(rule: &str, number: u64, times: usize) -> String {
    let course = cut_down(invent(number), rule);
    let Played { broken, log, .. } = played(&course);
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    let mode = if course.ft4 { "FT4" } else { "FT8" };
    let leaves = if course.leaves { "on" } else { "off" };
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} of {COURSES} courses; the first, course {number}, cut down, in {mode}, the \
         setting {leaves}, \"Answer callers\" at {:?}:\n  \
         {}\n  => {what}\n",
        course.answer_callers,
        log.join("\n  ")
    )
}

// The faults of a QSO that were met on the air came from courses nobody had thought of. Whatever
// the OtherStations, the band and the operator do, the shack must not disturb the band, answer the
// wrong OtherStation, forget one that called or spoil the log.
// Proves: TC-010-054
#[test]
fn whatever_the_stations_and_the_operator_do_the_general_rules_hold() {
    /// What all courses gave: what was seen in FT8 and in FT4, and for each broken rule the first
    /// course that breaks it and how many do.
    #[derive(Default)]
    struct All {
        seen: [Seen; 2],
        broken: BTreeMap<String, (u64, usize)>,
    }
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(1);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let number = next.fetch_add(1, Ordering::Relaxed);
                if number > COURSES {
                    return;
                }
                let course = invent(number);
                let Played { broken, seen, .. } = played(&course);
                let mut all = all.lock().expect("no thread stops within the lock");
                let sum = &mut all.seen[usize::from(course.ft4)];
                sum.courses += seen.courses;
                sum.log_entries += seen.log_entries;
                sum.in_log_already += seen.in_log_already;
                sum.completed_aside += seen.completed_aside;
                sum.late_answers += seen.late_answers;
                sum.signed_off += seen.signed_off;
                sum.clicks_refused += seen.clicks_refused;
                sum.waits += seen.waits;
                sum.ready_at_once += seen.ready_at_once;
                sum.left_for_another += seen.left_for_another;
                sum.kept_for_another += seen.kept_for_another;
                sum.protected += seen.protected;
                sum.cqs_answered += seen.cqs_answered;
                sum.called_after_an_end += seen.called_after_an_end;
                sum.called_in_place += seen.called_in_place;
                sum.called_late += seen.called_late;
                sum.left_waiting += seen.left_waiting;
                sum.called_without_a_cq += seen.called_without_a_cq;
                sum.called_after_halt_qso += seen.called_after_halt_qso;
                sum.left_after_an_emergency += seen.left_after_an_emergency;
                sum.left_back_on_after_a_cq += seen.left_back_on_after_a_cq;
                sum.going_on_after_a_cq += seen.going_on_after_a_cq;
                if let Some(broken) = broken {
                    let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
                    *first = number.min(*first);
                    *times += 1;
                }
            });
        }
    });
    let All { seen, broken } = all.into_inner().expect("no thread stops within the lock");
    println!("in FT8 {:?}\nin FT4 {:?}", seen[0], seen[1]);
    let reports = broken.iter();
    let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times));
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "whatever happens, the general rules of a QSO must hold\n\n{}",
        reports.join("\n")
    );
    for (mode, seen) in ["FT8", "FT4"].into_iter().zip(seen) {
        let occurred = [
            seen.courses,
            seen.log_entries,
            seen.in_log_already,
            seen.completed_aside,
            seen.late_answers,
            seen.signed_off,
            seen.clicks_refused,
            seen.waits,
            seen.ready_at_once,
            seen.left_for_another,
            seen.kept_for_another,
            seen.protected,
            seen.cqs_answered,
            seen.called_after_an_end,
            seen.called_in_place,
            seen.called_late,
            seen.left_waiting,
            seen.called_without_a_cq,
            seen.called_after_halt_qso,
            seen.left_after_an_emergency,
            seen.left_back_on_after_a_cq,
            seen.going_on_after_a_cq,
        ];
        assert!(
            !occurred.contains(&0),
            "inconclusive: the courses in {mode} show too little to judge the rules: {seen:?}"
        );
    }
}

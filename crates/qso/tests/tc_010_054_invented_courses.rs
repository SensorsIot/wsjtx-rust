//! TC-010-054 "Invented courses of a QSO keep the general rules".
//!
//! Three stations, an operator and a bad band do anything in any order, and after every step the
//! rules must hold. A course is made from its number, so every run plays the same ones. One that
//! breaks a rule is cut down until nothing more can be left out. Every second course has the setting
//! on that a station is left as soon as it works another one.
//!
//! What the rules expect comes from the messages on the air, the operator's acts and what the QSO
//! gives its neighbours (the message to send, endPending, the own parity, log entries,
//! QSOInLogAlready, QSOEnded), never from its state.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use common::real::RealSettings;
use common::*;
use wsjt_rust_bandpicture::{
    CallsignField, CallsignFieldKind, DecodedMessage, FreeTextFields, MessageFamily, PayloadFields,
    QSOExchange, QSOExchangeKind,
};
use wsjt_rust_qso::{CallStation, CompletedQSO, LeaveReason, StartRefusal, TransmissionCompleted};
use wsjt_rust_ranking::{band_picture as rp, qso as rq, RankedList, RankedMessage};

const COURSES: u64 = 2000;

const CALLS: [&str; 3] = [HIS, OTHER, "DL1AA"];
const GRIDS: [&str; 3] = ["FN42", "EN61", "JO62"];
/// The station the three send to beside the shack.
const FOURTH: &str = "JA1XX";

// The rules, as a failure prints them.
const ASKED_FOR: &str = "nothing is to be sent that nobody asked for";
const HALTED: &str = "nothing is to be sent after a halt";
const PROTOCOL: &str = "each message follows the protocol of the mode";
const PERIODS: &str = "the shack never sends in the periods of the other station";
const ADDRESSEE: &str =
    "what is sent goes to the station that was clicked, or is the CQ that was asked for";
const WAIT: &str =
    "a QSO is without a message only from an RRR or a call that can be the last one \
                    until the list of a later period";
const RRR_WAITS: &str = "an RRR that has gone out is not ready again before the list of a later \
                         period, a click on him or another step of the QSO";
const WAIT_EACH: &str = "with the setting on no further call is ready before the list after the \
                         last one, as long as he has not answered";
const LEAVE: &str =
    "with the setting on a station that has not answered is left at the first list \
                     in which it begins with another one, and for this reason never else";
const CLICK: &str = "each click is taken, but for one on the 73 of the station logged last";
const ONE_ENTRY: &str = "a completed QSO gives one log entry, and nothing else gives one";
const ENTRY: &str = "a log entry has the right callsign, band, mode and reports";
const LOGGED_LAST: &str = "a repeat from the station logged last gives no log entry, and a whole \
                           second QSO with him gives QSOInLogAlready in place of one";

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
    /// What a station that copied the shack's last message to it sends.
    Answer,
    /// Its last message once more.
    Again,
    Cq,
    /// To a fourth station.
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
    /// Clicks the newest message of this station.
    Click(usize),
    Halt,
    Cq,
    /// No act of the operator: the receiver goes away and comes back.
    ReceiverGone,
}

/// The RankedList of a period, as it reaches the QSO.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum List {
    #[default]
    Missing,
    /// It counts no unanswered call.
    Incomplete,
    Complete,
}

/// One period.
#[derive(Debug, Clone, Default, PartialEq)]
struct Period {
    /// Station, message and the report in it. A station that is silent and one that is not heard
    /// are the same to the shack: neither stands here.
    says: Vec<(usize, Says, i32)>,
    /// In the middle of the period, also while the shack transmits.
    middle: Option<Does>,
    /// At its end, after its messages.
    end: Option<Does>,
    /// The shack does not transmit in it, or not to the end.
    no_start: bool,
    cut_off: bool,
    list: List,
}

#[derive(Debug, Clone, PartialEq)]
struct Course {
    ft4: bool,
    /// The setting: a station is left as soon as it works another one.
    leaves: bool,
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
        match self.below(20) {
            0..=14 => Does::Click(self.below(3) as usize),
            15..=16 => Does::Halt,
            17..=18 => Does::Cq,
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
    // Where every list is incomplete, no station is given up, and the course goes on longer.
    let list = match dice.percent(50) {
        true => List::Complete,
        false => List::Incomplete,
    };
    // How much of what is said fits nothing, and how often the operator acts.
    let wild = 10 + dice.below(40);
    let busy = 10 + dice.below(25);
    let length = 12 + dice.below(20);
    let periods = (0..length).map(|_| {
        let mut period = Period::default();
        if !dice.percent(12) {
            period.list = list;
        }
        for station in 0..CALLS.len() {
            // The operator works mostly the first.
            if !dice.percent(if station == 0 { 75 } else { 35 }) {
                continue;
            }
            let says = match dice.percent(wild) {
                true => ANYTHING[dice.below(ANYTHING.len() as u64) as usize],
                false => Answer,
            };
            let report_db = dice.below(40) as i32 - 24;
            period.says.push((station, says, report_db));
        }
        period.middle = dice.percent(busy / 3).then(|| dice.act());
        period.end = dice.percent(busy).then(|| dice.act());
        period.no_start = dice.percent(8);
        period.cut_off = dice.percent(8);
        period
    });
    let periods = periods.collect();
    Course {
        ft4,
        leaves: number.is_multiple_of(2),
        periods,
    }
}

// ---------------------------------------------------------------------------------------------
// What is said on the air.

fn hz(station: usize) -> f64 {
    900.0 + 300.0 * station as f64
}

/// To whom a message is and what it says: "K1ABC HB9BLA R-07" gives K1ABC and "R-07".
fn parts(text: &str) -> (&str, &str) {
    let mut words = text.splitn(3, ' ');
    let to = words.next().unwrap_or_default();
    (to, words.nth(1).unwrap_or_default())
}

/// The signal report in what a message says, with or without its R.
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

// ---------------------------------------------------------------------------------------------
// A course played.

/// Whether an RRR of the shack has gone to a station, and whether since the operator last began
/// with him.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Sent {
    #[default]
    No,
    /// Before he began anew. Whether that QSO goes on ('CL-010-34') no rule here says.
    Before,
    Now,
}

impl Sent {
    fn begun_anew(self) -> Sent {
        match self {
            Sent::No => Sent::No,
            Sent::Before | Sent::Now => Sent::Before,
        }
    }

    /// What an event makes of the QSO with a station that such an RRR completes.
    fn completes(self, station: usize) -> Completes {
        match self {
            Sent::No => Completes::No,
            Sent::Before => Completes::May(station),
            Sent::Now => Completes::Must(station),
        }
    }
}

/// What the shack and one station have told each other since the last log entry or QSOInLogAlready
/// with him.
#[derive(Debug, Clone, Default)]
struct Told {
    his_report: Option<String>,
    roger_report: bool,
    rogers: bool,
    seventy_three: bool,
    our_report: Option<String>,
    rrr_started: Sent,
    rrr_to_its_end: Sent,
}

/// Whom the operator's last act is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum For {
    /// Nobody since the start, a halt or an end.
    Nobody,
    Cq,
    Station(usize),
    /// The one answer to a repeat of the station logged last; true: to his R and report.
    Answer(usize, bool),
}

/// Whether an event completes the QSO with a station.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Completes {
    No,
    May(usize),
    Must(usize),
}

/// The call of the station the operator chose last.
#[derive(Debug, Clone, Copy, Default)]
struct Called {
    /// The period of the message he was called on.
    on: i64,
    /// He works the fourth station, by the lists the QSO was given.
    works_fourth: bool,
    /// He was called on a message to the shack, or one of his has changed what is to be sent.
    has_answered: bool,
}

/// How often there was something to judge.
#[derive(Debug, Clone, Copy, Default)]
struct Seen {
    courses: usize,
    log_entries: usize,
    in_log_already: usize,
    /// Halts while the answer to a repeat waited for its period.
    halted_answers: usize,
    /// Transmissions after which the QSO waited without a message.
    waits: usize,
    /// Stations left as they began with another one.
    left_for_another: usize,
    /// RRRs given back by an incomplete list, and by a list after that of his period was missing.
    rrr_after_incomplete: usize,
    rrr_after_missing: usize,
}

struct Play {
    b: Bench,
    ft4: bool,
    leaves: bool,
    called: Called,
    told: [Told; 3],
    /// Each station's newest message, with its period.
    newest: [Option<(DecodedMessage, i64)>; 3],
    /// The shack's last message to each station that went out.
    ours: [Option<String>; 3],
    asked: For,
    /// The period of the shack's last message to the station of the running QSO, until the list of a
    /// later period has come or the operator has clicked him again.
    unjudged: Option<i64>,
    /// That message is an RRR, and no message of his has changed the step since.
    rrr_unjudged: bool,
    /// An RRR on the air of a QSO that has not ended, with its period.
    rrr_on_air: Option<(usize, String, i64)>,
    /// The station of the last log entry.
    logged_last: Option<usize>,
    seen: Seen,
    /// The course in plain words.
    log: Vec<String>,
}

thread_local! {
    /// The start of the real settings reads the whole country file. No course alters a setting, so
    /// the courses of a thread share theirs.
    static RUNNING: RefCell<Option<Rc<RealSettings>>> = const { RefCell::new(None) };
}

impl Play {
    fn new(ft4: bool, leaves: bool) -> Self {
        let running = RUNNING.with_borrow_mut(|running| {
            let running = running.get_or_insert_with(|| Bench::new().settings.clone());
            running.clone()
        });
        let mode = if ft4 { Ft4 } else { Ft8 };
        let mut b = Bench::on(Some(running), |s| {
            s.values.mode = mode;
            s.values.strategy.auto_keys.leave_when_working_another = leaves;
        });
        b.take();
        // Without a Hound, a contest and a Fox nothing comes from the passing of time alone.
        b.longest_step_ms = i64::MAX;
        Play {
            b,
            ft4,
            leaves,
            called: Called::default(),
            told: Default::default(),
            newest: Default::default(),
            ours: Default::default(),
            asked: For::Nobody,
            unjudged: None,
            rrr_unjudged: false,
            rrr_on_air: None,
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

    /// The Tx4 of the mode ('CL-010-12').
    fn tx4(&self) -> &'static str {
        match self.ft4 {
            true => "RR73",
            false => "RRR",
        }
    }

    /// The message the running QSO is at: the one to send, or while it waits, the one it sent last.
    fn current_text(&self) -> Option<String> {
        self.b.text().or_else(|| match self.asked {
            For::Station(s) if self.b.qso.end_pending() => self.ours[s].clone(),
            _ => None,
        })
    }

    // The rules.

    /// What an end of the running QSO makes of it: an RRR that went out to its end completes it.
    fn at_end(&self) -> Completes {
        match self.asked {
            For::Station(s) if self.current_text().is_some_and(|t| t.ends_with(" RRR")) => {
                self.told[s].rrr_to_its_end.completes(s)
            }
            _ => Completes::No,
        }
    }

    /// Judges what an event gave, the log entries and the message to send. `completes`: what the
    /// event itself completes; `at_end`: what `at_end` gave before it.
    fn judge(&mut self, completes: Completes, at_end: Completes) -> Holds {
        self.judge_log(completes, at_end)?;
        self.judge_sending()
    }

    fn judge_log(&mut self, completes: Completes, at_end: Completes) -> Holds {
        let calls = self.b.take();
        let has_ended = !ends(&calls).is_empty();
        let completes = match completes {
            Completes::No if has_ended => at_end,
            completes => completes,
        };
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
        let s = match completes {
            Completes::No => {
                hold(given == 0, ONE_ENTRY, || {
                    "logged, though no QSO is complete".into()
                })?;
                None
            }
            Completes::May(s) => {
                hold(given <= 1, ONE_ENTRY, || format!("{given} for one QSO"))?;
                (given == 1).then_some(s)
            }
            Completes::Must(s) => {
                let what = || format!("{given} for the complete QSO with {}", CALLS[s]);
                hold(given == 1, ONE_ENTRY, what)?;
                Some(s)
            }
        };
        if let Some(s) = s {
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
            self.told[s] = Told::default();
        }
        if s.is_some() || has_ended {
            self.asked = For::Nobody;
            self.rrr_on_air = None;
        }
        Ok(())
    }

    fn judge_entry(&self, entry: &CompletedQSO, s: usize) -> Holds {
        let told = &self.told[s];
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
        // A report the station left out is lacking in the entry ('CL-085-02').
        let (sent, received) = (entry.rst_sent.as_deref(), entry.rst_rcvd.as_deref());
        is("report sent", sent, told.our_report.as_deref())?;
        is("report received", received, told.his_report.as_deref())
    }

    fn judge_sending(&mut self) -> Holds {
        let pending = self.b.qso.end_pending();
        let Some(text) = self.b.text() else {
            if pending {
                let is_with_station = matches!(self.asked, For::Station(_));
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
        if matches!(self.asked, For::Station(_)) && self.unjudged.is_some() {
            hold(!self.rrr_unjudged || said != "RRR", RRR_WAITS, || {
                to_send(" again at once")
            })?;
            self.rrr_unjudged = false;
        }
        let own_grid = &OWN_GRID[..4];
        let (s, follows) = match self.asked {
            For::Nobody => return hold(false, ASKED_FOR, || to_send("")),
            For::Cq => {
                hold(to == "CQ", ADDRESSEE, || to_send(", not the CQ"))?;
                let cq = format!("CQ {OWN} {own_grid}");
                return hold(text == cq, PROTOCOL, || to_send(&format!(", not \"{cq}\"")));
            }
            For::Answer(s, to_roger_report) => {
                let answer = if to_roger_report { self.tx4() } else { "73" };
                (s, said == answer)
            }
            For::Station(s) => {
                let told = &self.told[s];
                let follows = match said {
                    "73" => told.rogers || told.seventy_three,
                    "RRR" | "RR73" => said == self.tx4() && told.roger_report,
                    _ if is_roger_report(said) => told.his_report.is_some(),
                    _ => report_in(said).is_some() || said == own_grid,
                };
                (s, follows)
            }
        };
        hold(to == CALLS[s], ADDRESSEE, || {
            to_send(&format!(", not a message to {}", CALLS[s]))
        })?;
        let is_whole = text == format!("{to} {OWN} {said}");
        hold(follows && is_whole, PROTOCOL, || {
            to_send(" and does not follow what was said before")
        })?;
        let own_is_even = matches!(self.b.values.borrow().own_parity, Even);
        let his_is_even = self.newest[s].as_ref().map(|(_, p)| self.is_even(*p));
        hold(his_is_even != Some(own_is_even), PERIODS, || {
            to_send(&format!(" in the periods of {}", CALLS[s]))
        })
    }

    fn is_even(&self, period: i64) -> bool {
        (period / self.b.period_ms()) % 2 == 0
    }

    // What happens.

    /// Time passes.
    fn to(&mut self, ms: i64) -> Holds {
        let at_end = self.at_end();
        self.b.to(ms);
        self.judge(Completes::No, at_end)
    }

    fn act(&mut self, does: Does) -> Holds {
        let at_end = self.at_end();
        match does {
            Does::Click(s) => self.click(s, at_end),
            Does::Halt => {
                self.says("the operator halts");
                if matches!(self.asked, For::Answer(..)) {
                    self.seen.halted_answers += 1;
                }
                self.b.halt();
                self.judge_log(at_end, at_end)?;
                self.asked = For::Nobody;
                self.rrr_on_air = None;
                let text = self.b.text();
                hold(text.is_none(), HALTED, || {
                    format!("\"{}\" is still to be sent", text.unwrap_or_default())
                })
            }
            Does::Cq => {
                self.says("the operator calls CQ");
                self.b.start_cq();
                self.judge_log(at_end, at_end)?;
                self.asked = For::Cq;
                self.rrr_on_air = None;
                self.judge_sending()
            }
            Does::ReceiverGone => {
                self.says("the receiver goes away and comes back");
                self.b.set_receive_ready(false);
                self.judge(at_end, at_end)?;
                self.b.set_receive_ready(true);
                self.judge(Completes::No, Completes::No)
            }
        }
    }

    fn click(&mut self, s: usize, at_end: Completes) -> Holds {
        let Some((message, period)) = self.newest[s].clone() else {
            return Ok(());
        };
        self.says(format!("the operator clicks \"{}\"", message.content));
        let (to, said) = parts(&message.content);
        let to_shack = to == OWN;
        let goes_on = to_shack && self.asked == For::Station(s);
        let is_repeat = to_shack && !goes_on && self.logged_last == Some(s);
        let received_message = DecodedMessage {
            period_start_ms: T0 + period,
            ..message.clone()
        };
        let call_station = CallStation { received_message };
        let refused = self.b.start(|q| q.call_station(call_station));
        let refused = refused.map(|refused| refused.reason);
        if refused.is_none() && !goes_on {
            self.called = Called {
                on: period,
                works_fourth: is_to_another(&message),
                has_answered: to_shack,
            };
        }
        let expected = (is_repeat && said == "73").then_some(StartRefusal::AlreadyLogged);
        hold(refused == expected, CLICK, || match refused {
            Some(reason) => format!("it is refused: {reason:?}"),
            None => format!("it is taken, though {} is in the log already", CALLS[s]),
        })?;
        if refused.is_some() {
            self.says("  -> refused: he is in the log already");
            return self.judge(Completes::No, Completes::No);
        }
        // Every start gives the message at once.
        self.unjudged = None;
        self.rrr_unjudged = false;
        if goes_on {
            self.judge_log(Completes::No, Completes::No)?;
        } else {
            self.judge_log(at_end, at_end)?;
            self.rrr_on_air = None;
            let told = &mut self.told[s];
            told.rrr_started = told.rrr_started.begun_anew();
            told.rrr_to_its_end = told.rrr_to_its_end.begun_anew();
        }
        if is_repeat {
            self.asked = For::Answer(s, is_roger_report(said));
        } else {
            self.asked = For::Station(s);
            self.tells(s, &message);
        }
        self.judge_sending()
    }

    /// Takes what a message of a station tells the shack.
    fn tells(&mut self, s: usize, message: &DecodedMessage) {
        let told = &mut self.told[s];
        if is_free_text(message) {
            told.seventy_three = true;
            return;
        }
        match parts(&message.content) {
            (OWN, "RRR" | "RR73") => told.rogers = true,
            (OWN, "73") => told.seventy_three = true,
            (OWN, said) => {
                if let Some(report) = report_in(said) {
                    told.his_report = Some(report.into());
                    told.roger_report |= is_roger_report(said);
                }
            }
            _ => {}
        }
    }

    /// The transmission of the message to send starts.
    fn transmits(&mut self, text: &str, period: i64) -> Holds {
        self.says(format!("{OWN} sends \"{text}\""));
        let at_end = self.at_end();
        let mut completes = Completes::No;
        let said = parts(text).1;
        match self.asked {
            For::Nobody | For::Cq => {}
            For::Answer(s, _) => {
                self.ours[s] = Some(text.into());
                self.asked = For::Nobody;
            }
            For::Station(s) => {
                self.ours[s] = Some(text.into());
                self.unjudged = Some(period);
                self.rrr_unjudged = said == "RRR";
                let told = &mut self.told[s];
                if let Some(report) = report_in(said) {
                    told.our_report = Some(report.into());
                }
                match said {
                    "73" | "RR73" => completes = Completes::Must(s),
                    "RRR" => {
                        told.rrr_started = Sent::Now;
                        self.rrr_on_air = Some((s, text.into(), period));
                    }
                    _ => {}
                }
            }
        }
        self.b.transmit_of(text, period);
        let waits = self.b.qso.end_pending();
        self.seen.waits += usize::from(waits);
        let calls_him = matches!(self.asked, For::Station(_)) && completes == Completes::No;
        if self.leaves && calls_him && !self.called.has_answered {
            hold(waits, WAIT_EACH, || {
                format!("\"{text}\" has begun, and the next call is ready")
            })?;
        }
        self.judge(completes, at_end)
    }

    /// An RRR has gone out to its end.
    fn rrr_ends(&mut self) -> Holds {
        let Some((s, content, period)) = self.rrr_on_air.take() else {
            return Ok(());
        };
        let at_end = self.at_end();
        let sent_message = wsjt_rust_qso::Message {
            content,
            frequency_hz: self.b.values.borrow().tx_offset_hz,
            period_start_ms: T0 + period,
            snr_db: None,
        };
        let completed = TransmissionCompleted { sent_message };
        self.b.tell(|q| q.transmission_completed(completed));
        self.told[s].rrr_to_its_end = Sent::Now;
        self.judge(Completes::No, at_end)
    }

    /// What a station that copied the shack's last message to it sends.
    fn answer(&self, s: usize) -> Says {
        let Some(ours) = &self.ours[s] else {
            return Says::Cq;
        };
        match parts(ours).1 {
            "RRR" | "RR73" => Says::SeventyThree,
            "73" => Says::Cq,
            said if is_roger_report(said) => Says::Rr73,
            said if report_in(said).is_some() => Says::RogerReport,
            _ => Says::Report,
        }
    }

    fn message(&self, s: usize, says: Says, report_db: i32) -> Option<DecodedMessage> {
        let to_shack = |said: &str| standard(OWN, CALLS[s], said);
        let message = match says {
            Says::Answer => return self.message(s, self.answer(s), report_db),
            Says::Again => return self.newest[s].as_ref().map(|(m, _)| m.clone()),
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

    /// A message of a station is decoded.
    fn decodes(&mut self, s: usize, message: DecodedMessage, period: i64) -> Holds {
        self.says(format!("{} sends \"{}\"", CALLS[s], message.content));
        let at_end = self.at_end();
        let mut completes = Completes::No;
        if self.asked == For::Station(s) {
            let text = self.current_text().unwrap_or_default();
            let ours = parts(&text).1;
            // A free text names nobody: it is his 73 only once the shack has his report.
            let has_his_report = is_roger_report(ours) || matches!(ours, "RRR" | "RR73" | "73");
            if !is_free_text(&message) || has_his_report {
                self.tells(s, &message);
            }
            let says_73 = is_free_text(&message) || parts(&message.content) == (OWN, "73");
            if says_73 && ours == "RRR" {
                completes = self.told[s].rrr_started.completes(s);
            }
        }
        let next = |play: &Self| play.b.qso.next_message().map(String::from);
        let before = next(self);
        self.b.hear_now(message.clone(), period);
        if self.asked == For::Station(s) && next(self) != before {
            self.called.has_answered = true;
        }
        if !is_free_text(&message) {
            self.newest[s] = Some((message, period));
        }
        self.judge(completes, at_end)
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
        if sends && period.cut_off {
            self.says(format!("the transmission of {OWN} is cut off"));
        } else if sends {
            self.to(start + length * 88 / 100)?;
            self.rrr_ends()?;
        }
        self.rrr_on_air = None;
        // While it transmits the shack hears nothing.
        let mut heard = Vec::new();
        for (s, says, report_db) in period.says.iter().filter(|_| !sends) {
            // A station sends in the one parity.
            let his = self.newest[*s].as_ref().map(|(_, p)| self.is_even(*p));
            if his.is_none_or(|his| his == self.is_even(start)) {
                let message = self.message(*s, *says, *report_db);
                heard.extend(message.map(|message| (*s, message)));
            }
        }
        self.to(start + length)?;
        for (s, message) in &heard {
            self.decodes(*s, message.clone(), start)?;
        }
        let at_end = self.at_end();
        self.b.end_period(start);
        self.judge(Completes::No, at_end)?;
        match period.list {
            List::Missing => {}
            List::Incomplete => self.ranked_list(start, sends, false, &heard)?,
            List::Complete => self.ranked_list(start, sends, true, &heard)?,
        }
        period.end.map_or(Ok(()), |does| self.act(does))
    }

    /// The RankedList of a period comes, by which the QSO counts its unanswered calls and sees that
    /// he begins with another station.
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
        // A free text names no station.
        let of_stations = heard.iter().filter(|(_, message)| !is_free_text(message));
        let ranked_messages = of_stations.map(|(_, message)| listed(message, start));
        let list = RankedList {
            period_decoded: wsjt_rust_ranking::receive::PeriodDecoded {
                period_start_ms: T0 + start,
                first_number: 0,
                next_number: 0,
                complete,
                transmit_period,
                decoded_late: false,
            },
            ranked_messages: ranked_messages.collect(),
            off_band: false,
            tally: None,
        };
        let at_end = self.at_end();
        self.b.tell(|q| q.ranked_list(&list));
        let judged = self.unjudged.take_if(|sent| start > *sent);
        // `judge` finds an RRR that does not come back: its QSO is then without a message.
        if let Some(sent) = judged.filter(|_| self.rrr_unjudged) {
            self.rrr_unjudged = false;
            if self.b.text().is_some_and(|text| text.ends_with(" RRR")) {
                let is_his_period = start == sent + self.b.period_ms();
                self.seen.rrr_after_incomplete += usize::from(!complete);
                self.seen.rrr_after_missing += usize::from(!is_his_period);
            }
        }
        // An incomplete list judges nobody.
        if let (true, For::Station(s)) = (complete, self.asked) {
            let his = heard.iter().find(|(station, _)| *station == s);
            self.judge_leaving(s, start, his.map(|(_, message)| message))?;
        }
        self.judge(Completes::No, at_end)
    }

    /// Judges whether the list of a period, with this message of the station of the running QSO in
    /// it, had him left as one that begins with another station.
    fn judge_leaving(&mut self, s: usize, start: i64, his: Option<&DecodedMessage>) -> Holds {
        let to_another = his.is_some_and(is_to_another);
        let begins = to_another && !self.called.works_fourth && start > self.called.on;
        let is_due = self.leaves && begins && !self.called.has_answered;
        let left = self.b.qso.left().filter(|_| !self.b.active());
        let is_left = left.is_some_and(|left| left.leave_reason == LeaveReason::WorksAnother);
        hold(is_left == is_due, LEAVE, || match is_due {
            true => format!("{} begins with {FOURTH} and is not left for it", CALLS[s]),
            false => format!("{} is left as one that begins with another", CALLS[s]),
        })?;
        self.seen.left_for_another += usize::from(is_left);
        // A CQ alone ends his QSOs; silence, a message to the shack and a free text do not.
        if to_another || his.is_some_and(|message| message.content.starts_with("CQ ")) {
            self.called.works_fourth = to_another;
        }
        Ok(())
    }
}

/// A callsign field in the types of ranking.
fn callsign_of_ranking(field: &CallsignField) -> rp::CallsignField {
    rp::CallsignField {
        callsign_kind: match field.callsign_kind {
            CallsignFieldKind::IsCallsign => rp::CallsignFieldKind::IsCallsign,
            CallsignFieldKind::IsToken => rp::CallsignFieldKind::IsToken,
            CallsignFieldKind::IsHash => panic!("no station of a course sends a hash"),
        },
        text: field.text.clone(),
        hash_bits: field.hash_bits,
        hash_value: field.hash_value,
    }
}

/// An exchange in the types of ranking.
fn exchange_of_ranking(exchange: &QSOExchange) -> rq::QSOExchange {
    rq::QSOExchange {
        exchange_kind: match exchange.exchange_kind {
            QSOExchangeKind::Grid => rq::QSOExchangeKind::Grid,
            QSOExchangeKind::Report => rq::QSOExchangeKind::Report,
            QSOExchangeKind::RogerOr73 => rq::QSOExchangeKind::RogerOr73,
            other => panic!("no station of a course sends {other:?}"),
        },
        text_value: exchange.text_value.clone(),
        numeric_value: exchange.numeric_value,
    }
}

/// A standard message of the period that starts at `start` in its RankedList, without a rank.
fn listed(message: &DecodedMessage, start: i64) -> RankedMessage {
    let Some(PayloadFields::Standard(fields)) = &message.fields else {
        panic!("not a standard message: {message:?}");
    };
    let fields = rp::StandardFields {
        to_callsign: callsign_of_ranking(&fields.to_callsign),
        from_callsign: callsign_of_ranking(&fields.from_callsign),
        ack: fields.ack,
        exchange: exchange_of_ranking(&fields.exchange),
    };
    RankedMessage {
        decoded_message: rp::DecodedMessage {
            content: message.content.clone(),
            frequency_hz: message.frequency_hz,
            period_start_ms: T0 + start,
            snr_db: message.snr_db,
            dt_s: message.dt_s,
            a_priori: message.a_priori,
            low_confidence: message.low_confidence,
            family: Some(rp::MessageFamily::Standard),
            fields: Some(rp::PayloadFields::Standard(fields)),
            message_number: message.message_number,
            for_rx_frequency: message.for_rx_frequency,
        },
        dxpedition_addressee: None,
        rank: None,
        result_kind: None,
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        grid_square: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
        highlight_class: None,
    }
}

struct Played {
    broken: Option<Broken>,
    seen: Seen,
    log: Vec<String>,
}

fn played(course: &Course) -> Played {
    let mut play = Play::new(course.ft4, course.leaves);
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
    without(&|p| p[i].cut_off = false);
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
         setting {leaves}:\n  \
         {}\n  => {what}\n",
        log.join("\n  ")
    )
}

// The faults of a QSO that were met on the air came from courses nobody had thought of. Whatever
// the stations, the band and the operator do, the shack must not disturb the band, answer the
// wrong station or spoil the log.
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
                sum.halted_answers += seen.halted_answers;
                sum.waits += seen.waits;
                sum.left_for_another += seen.left_for_another;
                sum.rrr_after_incomplete += seen.rrr_after_incomplete;
                sum.rrr_after_missing += seen.rrr_after_missing;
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
    // FT4 has no RRR.
    let in_ft8 = &seen[0];
    assert!(
        in_ft8.rrr_after_incomplete > 0 && in_ft8.rrr_after_missing > 0,
        "inconclusive: no course shows the RRR given back by such lists: {in_ft8:?}"
    );
    for (mode, seen) in ["FT8", "FT4"].into_iter().zip(seen) {
        let occurred = [
            seen.courses,
            seen.log_entries,
            seen.in_log_already,
            seen.halted_answers,
            seen.waits,
            seen.left_for_another,
        ];
        assert!(
            !occurred.contains(&0),
            "inconclusive: the courses in {mode} show too little to judge the rules: {seen:?}"
        );
    }
}

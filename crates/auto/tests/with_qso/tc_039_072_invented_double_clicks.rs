//! TC-039-072 "Invented courses of double-clicks call the station chosen last or say why not".
//!
//! Three stations do anything in any order, and an operator double-clicks them in both lists,
//! switches Auto, halts, calls CQ and changes the band. After every step the rules must hold. A
//! course is made from its number, so every run plays the same ones. One that breaks a rule is cut
//! down until nothing more can be left out.
//!
//! What the rules expect comes from the operator's acts and the messages on the air. It is held
//! against what the parts give: the message to send and the QSO's other station, the refusal of a
//! double-click, and nextStation and waitReason, by which the page says why not. That these two are
//! true is judged by the air too.
//!
//! A change of band shows only as a list off the band of the strategy, without the rows of before:
//! the QSO of this Bench stays on its dial frequency.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use wsjt_rust_auto::WaitReason;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_settings::OperatingMode;

use crate::bench::shack::real::RealSettings;
use crate::bench::{
    self, cq_keys, heard, keys, standard, Asked, Bench, Heard, How, Odd, AS_EVER, HIS, OTHER, OWN,
};

const COURSES: u64 = 2000;

const CALLS: [&str; 3] = [HIS, OTHER, "DL1AA"];
const GRIDS: [&str; 3] = ["FN42", "EN61", "JO62"];
/// To whom a message goes that goes to a fourth station.
const ANOTHER: &str = "JA1XX";
/// The unanswered calls after which `keys` lets a station be given up.
const LEAVE_CALLS: usize = 3;

// The rules, as a failure prints them.
const NEXT: &str = "the next transmission after a double-click goes to the station double-clicked \
                    last, once an answered QSO is finished";
const LOST: &str =
    "a double-click has the station called, or the operator is given the reason why \
                    not";
const REFUSED: &str = "only the 73 of the station logged last is refused";
const WAITS: &str = "the next station waits only for an answered QSO to end or for what the wait \
                     reason says, and is then called";
const FINISHED: &str = "while Auto is on, a QSO whose station has answered is finished first";
const KEPT: &str = "a station the operator chose, or that is called when Auto is switched on, is \
                    called until he answers or is given up";
const ANSWER: &str = "an answer that waits for the station logged last goes out before Auto calls \
                      anybody or CQ";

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
    ToAnother,
    Grid,
    Report,
    RogerReport,
    Rrr,
    Rr73,
    SeventyThree,
}

/// What a station sends in a period.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Said {
    station: usize,
    says: Says,
    report_db: i32,
    /// Ranking gives it a rank; one to another station never gets one.
    ranked: bool,
    /// Its place among the like ones of the list.
    place: u64,
}

/// The two lists the operator double-clicks in; the parts are not told which one it was.
#[derive(Debug, Clone, Copy, PartialEq)]
enum List {
    BandActivity,
    RxFrequency,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Click {
    station: usize,
    list: List,
    /// An older message than his newest, which Rx Frequency still shows.
    older: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    DoubleClick(Click),
    AutoOn,
    AutoOff,
    Halt,
    Cq,
    Cancel,
    Band,
}

/// When in a period the operator acts.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Moment {
    /// Before a transmission of the period begins.
    Start,
    /// Also while the shack transmits.
    Middle,
    /// The messages of the period are decoded, and its list has not come.
    BeforeList,
    End,
}

const MOMENTS: [Moment; 4] = [
    Moment::Start,
    Moment::Middle,
    Moment::BeforeList,
    Moment::End,
];

#[derive(Debug, Clone, Default, PartialEq)]
struct Period {
    says: Vec<Said>,
    /// What the operator does, in this order; two at one moment directly after each other.
    does: Vec<(usize, Does)>,
    /// The shack does not transmit in it.
    no_start: bool,
    /// Its list comes only after the next period has begun, and a transmission in it.
    late_list: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Course {
    ft4: bool,
    /// Auto is on from the start.
    auto_on: bool,
    /// Auto calls CQ when idle.
    cq_when_idle: bool,
    /// The stations that send in the odd periods.
    odd: [bool; 3],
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
        match self.below(100) {
            0..=57 => {
                let older = self.percent(15);
                Does::DoubleClick(Click {
                    station: self.below(3) as usize,
                    // Band Activity shows the newest alone.
                    list: match older || self.percent(40) {
                        true => List::RxFrequency,
                        false => List::BandActivity,
                    },
                    older,
                })
            }
            58..=71 => Does::AutoOn,
            72..=79 => Does::AutoOff,
            80..=85 => Does::Halt,
            86..=89 => Does::Cq,
            90..=92 => Does::Cancel,
            _ => Does::Band,
        }
    }
}

fn invent(number: u64) -> Course {
    use Says::*;
    const ANYTHING: [Says; 9] = [
        Again,
        Cq,
        ToAnother,
        Grid,
        Report,
        RogerReport,
        Rrr,
        Rr73,
        SeventyThree,
    ];
    let dice = &mut Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let (ft4, auto_on, cq_when_idle) = (dice.percent(30), dice.percent(50), dice.percent(30));
    let odd = [(); 3].map(|()| dice.percent(15));
    // How much of what is said fits nothing, and how often the operator acts.
    let wild = 10 + dice.below(40);
    let busy = 4 + dice.below(20);
    let length = 12 + dice.below(20);
    // In some courses all stations fall silent for good, so that one who has answered is given up.
    let silent_from = match dice.percent(40) {
        true => 4 + dice.below(12),
        false => length,
    };
    let periods = (0..length).map(|n| {
        let mut period = Period::default();
        for (station, is_odd) in odd.into_iter().enumerate() {
            let sends = dice.percent(if station == 0 { 75 } else { 50 });
            if is_odd != (n % 2 == 1) || !sends || n >= silent_from {
                continue;
            }
            period.says.push(Said {
                station,
                says: match dice.percent(wild) {
                    true => ANYTHING[dice.below(ANYTHING.len() as u64) as usize],
                    false => Answer,
                },
                report_db: dice.below(40) as i32 - 24,
                ranked: dice.percent(80),
                place: dice.below(100),
            });
        }
        for moment in 0..MOMENTS.len() {
            if dice.percent(busy) {
                period.does.push((moment, dice.act()));
                if dice.percent(35) {
                    period.does.push((moment, dice.act()));
                }
            }
        }
        period.no_start = dice.percent(8);
        period.late_list = dice.percent(10);
        period
    });
    let periods = periods.collect();
    Course {
        ft4,
        auto_on,
        cq_when_idle,
        odd,
        periods,
    }
}

// ---------------------------------------------------------------------------------------------
// What is said on the air.

/// To whom a message is, from whom, and what it says: "K1ABC HB9BLA R-07" gives K1ABC, HB9BLA and
/// "R-07".
fn parts(text: &str) -> (&str, &str, &str) {
    let mut words = text.splitn(3, ' ');
    let mut next = || words.next().unwrap_or_default();
    (next(), next(), next())
}

fn station(callsign: &str) -> Option<usize> {
    CALLS.iter().position(|call| *call == callsign)
}

fn has_report(said: &str) -> bool {
    let report = said.strip_prefix('R').unwrap_or(said);
    report.starts_with(['+', '-'])
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// Whether the station of the QSO has answered the shack.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Answered {
    No,
    /// His 73 alone, at a call: an answer only where an earlier QSO with him goes on by it
    /// ('CL-010-34'), of which no rule here speaks.
    May,
    Yes,
}

/// The QSO with a station.
#[derive(Debug, Clone, Copy)]
struct Running {
    station: usize,
    answered: Answered,
    /// The operator chose him, or he was called when Auto was switched on.
    kept: bool,
    calls: usize,
}

/// To whom the message to send goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum To {
    Cq,
    Station(usize),
}

/// What the parts are judged after.
#[derive(Debug, Clone, Copy, PartialEq)]
enum After {
    /// Something that ends no choice of the operator.
    AnyEvent,
    /// The start of a transmission.
    Transmission,
    /// A double-click that was taken, Halt QSO or the operator's CQ.
    NewChoice,
}

/// What occurred, in words, and how often.
type Occurred = BTreeMap<&'static str, usize>;

struct Play<'a> {
    course: &'a Course,
    b: Bench,
    /// The station double-clicked last, until the next transmission to him, a reason why not or an
    /// act of the operator that ends the choice.
    chosen: Option<usize>,
    running: Option<Running>,
    /// Whose repeat the message to send answers, without a QSO.
    answer: Option<usize>,
    calls_cq: bool,
    /// The message to the shack or to others that the operator clicked for the QSO that begins.
    clicked_to_shack: bool,
    /// Each station's messages the lists still show, the newest last.
    rows: [Vec<DecodedMessage>; 3],
    /// The shack's last message to each station that went out.
    ours: [Option<String>; 3],
    /// The stations logged.
    logged: BTreeSet<usize>,
    off_band: bool,
    /// A change of band falls in this period: nothing of it is decoded.
    band_changed: bool,
    on_air: bool,
    /// The messages of the last list, in its order.
    listed: Vec<Heard>,
    /// A list still to come, with its period.
    late: Option<(i64, Vec<Heard>)>,
    /// What the log said last of the message to send and of the next station.
    shown: (Option<String>, Option<String>),
    occurred: Occurred,
    /// The course in plain words.
    log: Vec<String>,
}

thread_local! {
    /// The start of the real settings reads the whole country file. No course alters a setting, so
    /// the courses of a thread share theirs.
    static RUNNING: RefCell<Option<Rc<RealSettings>>> = const { RefCell::new(None) };
}

impl<'a> Play<'a> {
    fn new(course: &'a Course) -> Self {
        let running = RUNNING.with_borrow_mut(|running| {
            let start = || bench::shack::Bench::new().settings.clone();
            running.get_or_insert_with(start).clone()
        });
        let keys = if course.cq_when_idle {
            cq_keys()
        } else {
            keys()
        };
        let set_mode = |s: &mut bench::shack::Start| {
            if course.ft4 {
                s.values.mode = OperatingMode::Ft4;
            }
        };
        let mut b = Bench::on(Some(running), keys, set_mode, |_| {}, |_| {});
        // Without a Hound and a Fox nothing comes from the passing of time alone.
        b.shack.borrow_mut().longest_step_ms = i64::MAX;
        if !course.auto_on {
            b.switch_auto_off();
        }
        Play {
            course,
            b,
            chosen: None,
            running: None,
            answer: None,
            calls_cq: false,
            clicked_to_shack: false,
            rows: Default::default(),
            ours: Default::default(),
            logged: BTreeSet::new(),
            off_band: false,
            band_changed: false,
            on_air: false,
            listed: Vec::new(),
            late: None,
            shown: (None, None),
            occurred: Occurred::new(),
            log: Vec::new(),
        }
    }

    fn says(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    fn saw(&mut self, kind: &'static str) {
        *self.occurred.entry(kind).or_default() += 1;
    }

    fn saw_if(&mut self, holds: bool, kind: &'static str) {
        if holds {
            self.saw(kind);
        }
    }

    // What the parts give.

    fn to(&self) -> Option<To> {
        let text = self.b.to_send()?;
        let to = parts(&text).0;
        Some(match station(to) {
            Some(station) => To::Station(station),
            None => To::Cq,
        })
    }

    /// The station that waits for his call, by nextStation without a refusal.
    fn waiting(&self) -> Option<usize> {
        let next = self.b.next_station()?;
        let waits = next.start_refusal.is_none();
        station(&next.callsign).filter(|_| waits)
    }

    fn is_logged_last(&self, s: usize) -> bool {
        self.b.logged_last().as_deref() == Some(CALLS[s])
    }

    /// The message to send and the next station, in the words of the log where they have changed.
    fn log_what_is_shown(&mut self) {
        let text = self.b.to_send();
        let next = self.b.next_station().map(|next| match next.start_refusal {
            None => format!("{} waits as the next station", next.callsign),
            Some(reason) => format!("{} is shown as refused: {reason:?}", next.callsign),
        });
        if self.shown.0 != text {
            self.says(match &text {
                Some(text) => format!("  -> to be sent now: \"{text}\""),
                None => "  -> nothing is to be sent now".into(),
            });
        }
        if self.shown.1 != next {
            let none = || "no next station is shown".into();
            self.says(format!("  -> {}", next.clone().unwrap_or_else(none)));
        }
        self.shown = (text, next);
    }

    // The rules.

    /// Judges what the parts have made of an event.
    fn judge(&mut self, after: After) -> Holds {
        self.log_what_is_shown();
        let (ends, asked) = (self.b.ends(), self.b.asked());
        let to = self.to();
        let other = self.b.other().and_then(|other| station(&other));
        let text = self.b.to_send();
        let sends = || match &text {
            Some(text) => format!("\"{text}\" is to be sent"),
            None => "nothing is to be sent".into(),
        };

        // An answer to a repeat has no other station of a QSO ('CL-010-42').
        let answer = match (to, other) {
            (Some(To::Station(s)), None) => Some(s),
            _ => None,
        };
        let answer_before = self.answer;
        if let (Some(s), After::AnyEvent) = (answer_before, after) {
            hold(answer == Some(s), ANSWER, || {
                format!("the answer to {} waited, and now {}", CALLS[s], sends())
            })?;
        }

        let before = self.running;
        let goes_on = ends.is_empty() && before.map(|running| running.station) == other;
        if let (Some(running), false, false) = (before, goes_on, after == After::NewChoice) {
            let call = CALLS[running.station];
            let may_go =
                !running.kept || running.answered != Answered::No || running.calls >= LEAVE_CALLS;
            hold(may_go, KEPT, || {
                format!(
                    "{call} was called {} times, and now {}",
                    running.calls,
                    sends()
                )
            })?;
            let is_displaced = ends.is_empty() && running.answered == Answered::Yes;
            hold(!is_displaced, FINISHED, || {
                format!("the QSO with {call} had not ended, and now {}", sends())
            })?;
        }
        let begins = other.filter(|_| !goes_on);
        let running = match begins {
            None => before.filter(|_| goes_on && other.is_some()),
            Some(s) => {
                let of_auto = asked.iter().rev().find_map(|asked| match asked {
                    Asked::Call(text) if parts(text).1 == CALLS[s] => Some(parts(text).0 == OWN),
                    _ => None,
                });
                let by_itself = of_auto.is_none() && after != After::NewChoice;
                self.saw_if(by_itself, "a station that answers a CQ is called by itself");
                // Who is called without Auto and without a double-click answers the operator's CQ.
                let to_shack = by_itself || of_auto.unwrap_or(self.clicked_to_shack);
                Some(Running {
                    station: s,
                    answered: match to_shack {
                        true => Answered::Yes,
                        false => Answered::No,
                    },
                    kept: self.chosen == Some(s),
                    calls: 0,
                })
            }
        };

        let next = self.b.next_station();
        let waiting = self.waiting();
        if let Some(s) = self.chosen {
            let refusal = next.as_ref().filter(|next| next.callsign == CALLS[s]);
            let refusal = refusal.and_then(|next| next.start_refusal);
            let is_completed =
                ends.contains(&true) && before.is_some_and(|running| running.station == s);
            if let Some(reason) = refusal {
                hold(self.is_logged_last(s), REFUSED, || {
                    format!("{} is refused after his wait: {reason:?}", CALLS[s])
                })?;
                self.chosen = None;
                self.saw("the next station is shown with a refusal");
            } else if is_completed && waiting != Some(s) {
                // Nothing is left to send to him: the QSO is in the log.
                self.chosen = None;
            } else {
                let begins_answer = answer.filter(|_| answer != answer_before);
                let begins_cq = to == Some(To::Cq) && !self.calls_cq;
                let another = |begun: Option<usize>| begun.is_some_and(|begun| begun != s);
                let gives_way = another(begins) || another(begins_answer) || begins_cq;
                hold(!gives_way || after == After::NewChoice, NEXT, || {
                    format!("{} was double-clicked last, and now {}", CALLS[s], sends())
                })?;
                let is_seen = to == Some(To::Station(s)) || waiting == Some(s);
                hold(is_seen, LOST, || {
                    let call = CALLS[s];
                    format!(
                        "{call} is neither called nor shown as the next station, and no refusal \
                         was given; {}",
                        sends()
                    )
                })?;
            }
        }

        let wait_reason = self.b.wait_reason();
        let is_true =
            wait_reason.is_none_or(|reason| reason == WaitReason::OffBand && self.off_band);
        hold(is_true, WAITS, || {
            format!("the wait reason is {wait_reason:?}, and the band is one of the strategy")
        })?;
        if let Some(s) = waiting {
            let for_qso = running
                .is_some_and(|running| running.station != s && running.answered != Answered::No);
            hold(for_qso || wait_reason.is_some(), WAITS, || {
                format!("{} waits for nothing: {}", CALLS[s], sends())
            })?;
            self.saw_if(for_qso, "the next station waits for an answered QSO");
            self.saw_if(
                wait_reason.is_some(),
                "the next station waits for the wait reason",
            );
        }

        if let Some(ended) = before.filter(|_| !ends.is_empty()) {
            if ends.contains(&true) {
                self.logged.insert(ended.station);
                self.saw("a QSO ends: logged");
            } else if after == After::NewChoice {
                self.saw("a QSO ends: halted");
            } else {
                self.saw("a QSO ends: given up");
            }
            let is_called = self.chosen.is_some() && self.chosen == begins;
            self.saw_if(is_called, "the next station is called after his wait");
        }
        self.running = running;
        self.answer = answer;
        self.calls_cq = to == Some(To::Cq);
        if !ends.is_empty() && !self.listed.is_empty() {
            return self.lists_again(before);
        }
        Ok(())
    }

    /// Ranking gives its last list again at the end of a QSO, whose station has no rank in it now.
    fn lists_again(&mut self, ended: Option<Running>) -> Holds {
        let from = |heard: &Heard| station(parts(&heard.message.content).1);
        for heard in &mut self.listed {
            if from(heard) == ended.map(|ended| ended.station) {
                heard.ranked = false;
            }
        }
        self.listed.sort_by_key(|heard| !heard.ranked);
        self.says("the last list comes again");
        self.b.list_again(self.listed.clone());
        self.judge(After::AnyEvent)
    }

    // What the operator does.

    fn acts(&mut self, period: &Period, moment: Moment) -> Holds {
        let mut last_clicked = None;
        for (at, does) in &period.does {
            if MOMENTS[*at] != moment {
                continue;
            }
            if let Does::DoubleClick(click) = does {
                let first = last_clicked.replace(click.station);
                let is_second = first.is_some_and(|first| first != click.station);
                self.saw_if(is_second, TWO_CLICKS);
                self.saw(match moment {
                    Moment::Start => "a double-click before a transmission begins",
                    Moment::Middle if self.on_air => "a double-click during a transmission",
                    Moment::Middle => "a double-click in the middle of a period",
                    Moment::BeforeList => "a double-click between the messages and the list",
                    Moment::End => "a double-click after the list",
                });
            }
            self.act(*does)?;
        }
        Ok(())
    }

    fn act(&mut self, does: Does) -> Holds {
        let is_auto_on = self.b.is_auto_on();
        match does {
            Does::DoubleClick(click) => self.double_click(click),
            Does::AutoOn if !is_auto_on => {
                self.says("the operator switches Auto on");
                self.saw("Auto switched on");
                let chosen = self.chosen.is_some();
                self.saw_if(chosen, "Auto on between a double-click and the first call");
                self.b.switch_auto_on();
                if let Some(running) = &mut self.running {
                    running.kept = true;
                }
                self.judge(After::AnyEvent)
            }
            Does::AutoOff if is_auto_on => {
                self.says("the operator switches Auto off");
                self.saw("Auto switched off");
                let chosen = self.chosen.is_some();
                self.saw_if(chosen, "Auto off between a double-click and the first call");
                self.lets_the_waiting_go();
                self.b.switch_auto_off();
                self.judge(After::AnyEvent)
            }
            Does::Halt => {
                self.says("the operator halts the QSO");
                self.chosen = None;
                self.b.halt_qso();
                self.judge(After::NewChoice)
            }
            Does::Cq if !is_auto_on => {
                self.says("the operator calls CQ");
                self.chosen = None;
                self.b.operator_calls_cq();
                self.judge(After::NewChoice)
            }
            Does::Cancel if is_auto_on => {
                self.says("the operator cancels the next station");
                self.lets_the_waiting_go();
                self.b.operator_cancels();
                self.judge(After::AnyEvent)
            }
            // The radio controller refuses it while Auto is on, something is to be sent or the
            // station is on the air.
            Does::Band if !is_auto_on && !self.on_air && self.b.to_send().is_none() => {
                self.off_band = !self.off_band;
                let which = if self.off_band { "not " } else { "" };
                self.says(format!(
                    "the operator changes to a band that is {which}one of the strategy"
                ));
                self.saw(match self.off_band {
                    true => "a change to a band that is not one of the strategy",
                    false => "a change to a band of the strategy",
                });
                self.band_changed = true;
                self.late = None;
                self.rows = Default::default();
                self.ours = Default::default();
                self.judge(After::AnyEvent)
            }
            Does::AutoOn | Does::AutoOff | Does::Cq | Does::Cancel | Does::Band => Ok(()),
        }
    }

    /// The choice of a station that waits ends; one whose call has begun goes on.
    fn lets_the_waiting_go(&mut self) {
        if self.chosen.is_some() && self.chosen == self.waiting() {
            self.chosen = None;
        }
    }

    fn double_click(&mut self, click: Click) -> Holds {
        let s = click.station;
        let rows = &self.rows[s];
        let row = rows.iter().rev().nth(usize::from(click.older));
        let Some(message) = row.or(rows.last()).cloned() else {
            return Ok(());
        };
        let (to, _, said) = parts(&message.content);
        let to_shack = to == OWN;
        let is_auto_on = self.b.is_auto_on();
        let place = match click.list {
            List::BandActivity => "Band Activity",
            List::RxFrequency => "Rx Frequency",
        };
        self.says(format!(
            "the operator double-clicks \"{}\" in {place}",
            message.content
        ));
        self.saw(match (click.list, is_auto_on) {
            (List::BandActivity, false) => "a double-click in Band Activity in manual",
            (List::BandActivity, true) => "a double-click in Band Activity while Auto is on",
            (List::RxFrequency, false) => "a double-click in Rx Frequency in manual",
            (List::RxFrequency, true) => "a double-click in Rx Frequency while Auto is on",
        });
        let running = self.running;
        let his = running.filter(|running| running.station == s);
        let is_logged_last = self.is_logged_last(s);
        let is_repeat = is_logged_last && to_shack && his.is_none();
        let to_send_before = self.b.to_send();

        if let Some(refused) = self.b.double_click(&message) {
            let reason = refused.reason;
            self.says(format!("  -> refused: {reason:?}"));
            self.saw("a double-click refused at once");
            hold(is_repeat && said == "73", REFUSED, || {
                format!("the double-click on {} is refused: {reason:?}", CALLS[s])
            })?;
            return self.judge(After::AnyEvent);
        }

        let waiting = self.waiting();
        let answered = running.map_or(Answered::No, |running| running.answered);
        if is_auto_on && answered == Answered::Yes {
            hold(self.b.to_send() == to_send_before, FINISHED, || {
                let was = to_send_before.clone().unwrap_or_default();
                let now = self.b.to_send().unwrap_or("nothing".into());
                format!("\"{was}\" was to be sent, and at the double-click it is {now}")
            })?;
            self.saw("a double-click while an answered QSO runs and Auto is on");
        }
        self.saw_if(
            !is_auto_on && running.is_some(),
            "a double-click while a QSO runs in manual",
        );
        // The QSO with him that runs fulfils it, and whoever waits stays.
        let keeps_waiting = waiting.is_some() && waiting == self.chosen && waiting != Some(s);
        let is_worked = match his.map(|his| his.answered) {
            Some(Answered::Yes) => true,
            Some(Answered::May) => keeps_waiting,
            Some(Answered::No) | None => false,
        };
        if is_auto_on && is_worked {
            self.saw("a double-click on the station being worked while Auto is on");
            return self.judge(After::AnyEvent);
        }

        self.saw_if(is_repeat, "a double-click on the repeat after a logged QSO");
        self.saw_if(
            self.logged.contains(&s) && !is_logged_last,
            "a double-click on a station worked before",
        );
        self.chosen = Some(s);
        if waiting != Some(s) {
            self.running = None;
            self.clicked_to_shack = to_shack;
        }
        self.judge(After::NewChoice)?;
        if let (Some(Answered::May), Some(running)) =
            (his.map(|his| his.answered), &mut self.running)
        {
            // Whether it began anew is not seen where the QSO with him ran on.
            running.answered = match running.answered {
                Answered::No => Answered::May,
                answered => answered,
            };
        }
        Ok(())
    }

    // What happens on the air.

    /// The transmission of the message to send starts.
    fn transmits(&mut self, text: &str, start: i64) -> Holds {
        self.says(format!("{OWN} sends \"{text}\""));
        let to = station(parts(text).0);
        if let Some(s) = self.chosen {
            if to == Some(s) {
                self.chosen = None;
                self.saw("the station double-clicked last is called");
            } else {
                let is_answered = |running: Running| {
                    Some(running.station) == to && running.answered != Answered::No
                };
                // The operator is given the wait reason, and what runs goes on as long as it holds.
                let is_explained = self.waiting() == Some(s) && self.b.wait_reason().is_some();
                let may_go_on = is_explained || self.running.is_some_and(is_answered);
                hold(may_go_on, NEXT, || {
                    format!("{} was double-clicked last", CALLS[s])
                })?;
            }
        }
        if let Some(s) = to {
            self.ours[s] = Some(text.into());
            if let Some(running) = &mut self.running {
                running.calls += usize::from(running.station == s);
            }
        }
        self.saw_if(self.answer.is_some(), "an answer to a repeat goes out");
        self.on_air = true;
        self.b.transmission_starts(text, start);
        self.judge(After::Transmission)
    }

    /// What a station that copied the shack's last message to it sends.
    fn answer(&self, s: usize) -> Says {
        let Some(ours) = &self.ours[s] else {
            return Says::Cq;
        };
        match parts(ours).2 {
            "RR73" => Says::SeventyThree,
            "73" => Says::Cq,
            said if has_report(said) && said.starts_with('R') => Says::Rr73,
            said if has_report(said) => Says::RogerReport,
            _ => Says::Report,
        }
    }

    fn message(&self, said: &Said, says: Says) -> Option<DecodedMessage> {
        let s = said.station;
        let db = said.report_db;
        let to_shack = |tail: &str| standard(OWN, CALLS[s], tail);
        let message = match says {
            Says::Answer => return self.message(said, self.answer(s)),
            Says::Again => return self.rows[s].last().cloned(),
            Says::Cq => standard("CQ", CALLS[s], GRIDS[s]),
            Says::ToAnother => standard(ANOTHER, CALLS[s], "-10"),
            Says::Grid => to_shack(GRIDS[s]),
            Says::Report => to_shack(&format!("{db:+03}")),
            Says::RogerReport => to_shack(&format!("R{db:+03}")),
            Says::Rrr => to_shack("RRR"),
            Says::Rr73 => to_shack("RR73"),
            Says::SeventyThree => to_shack("73"),
        };
        Some(DecodedMessage {
            frequency_hz: 900.0 + 300.0 * s as f64,
            snr_db: -(s as i32) * 3 - db.rem_euclid(9),
            ..message
        })
    }

    /// A message of a station is decoded.
    fn decodes(&mut self, s: usize, message: DecodedMessage, start: i64) -> Holds {
        /// The messages of a station that the lists still show.
        const ROWS: usize = 3;
        self.says(format!("{} sends \"{}\"", CALLS[s], message.content));
        let (to, _, said) = parts(&message.content);
        if let Some(running) = &mut self.running {
            if running.station == s && to == OWN {
                running.answered = match (said, running.answered) {
                    ("73", Answered::No) => Answered::May,
                    ("73", answered) => answered,
                    _ => Answered::Yes,
                };
            }
        }
        let works_another = self.running.is_some_and(|r| r.station == s) && to == ANOTHER;
        self.saw_if(works_another, "a station called works somebody else");
        let message = self.b.hears(start, message);
        self.rows[s].push(message);
        if self.rows[s].len() > ROWS {
            self.rows[s].remove(0);
        }
        self.judge(After::AnyEvent)
    }

    /// The list of a period comes.
    fn lists(&mut self, start: i64, listed: Vec<Heard>) -> Holds {
        let ranked = listed.iter().filter(|heard| heard.ranked);
        let ranked: Vec<&str> = ranked.map(|h| h.message.content.as_str()).collect();
        self.says(match ranked.is_empty() {
            true => "the list comes, without anybody to call".into(),
            false => format!("the list comes, from the top: {ranked:?}"),
        });
        if let (Some(top), true) = (ranked.first(), self.b.is_auto_on()) {
            let (to, from, _) = parts(top);
            let from = station(from);
            let is_left_alone = self.running.is_some_and(|running| {
                running.kept
                    && running.answered == Answered::No
                    && to == OWN
                    && from != Some(running.station)
            });
            let waits = self.answer.is_some() && self.answer != from;
            self.saw_if(is_left_alone, CALLER);
            self.saw_if(waits, "somebody Auto may call while an answer waits");
        }
        let how = How {
            off_band: self.off_band,
            ..AS_EVER
        };
        self.b.ranks(start, &listed, how);
        self.listed = listed;
        self.judge(After::AnyEvent)
    }

    fn period(&mut self, n: usize, period: &Period) -> Holds {
        self.says(format!("-- period {}", n + 1));
        let length = self.b.shack.borrow().period_ms();
        let start = n as i64 * length;
        let is_odd = n % 2 == 1;
        self.band_changed = false;
        self.b.to(start);
        self.judge(After::AnyEvent)?;
        self.acts(period, Moment::Start)?;

        let own_is_odd = self.b.shack.borrow().values.borrow().own_parity == Odd;
        let text = self.b.to_send().filter(|_| own_is_odd == is_odd);
        if text.is_some() && period.no_start {
            self.says(format!("{OWN} misses its period"));
        }
        let text = text.filter(|_| !period.no_start);
        if let Some(text) = &text {
            self.transmits(text, start)?;
        }
        if let Some((of, listed)) = self.late.take() {
            self.lists(of, listed)?;
        }
        self.b.to(start + length * 4 / 10);
        self.judge(After::AnyEvent)?;
        self.acts(period, Moment::Middle)?;
        self.on_air = false;

        self.b.to(start + length);
        self.judge(After::AnyEvent)?;
        // While it transmits the shack hears nothing.
        let is_deaf = text.is_some() || self.band_changed;
        let mut heard_now = Vec::new();
        for said in period.says.iter().filter(|_| !is_deaf) {
            if self.course.odd[said.station] == is_odd {
                let message = self.message(said, said.says);
                heard_now.extend(message.map(|message| (*said, message)));
            }
        }
        let is_silent = self.running.is_some_and(|running| {
            let mut others = heard_now.iter();
            running.calls > 0
                && self.course.odd[running.station] == is_odd
                && others.all(|(said, _)| said.station != running.station)
        });
        self.saw_if(is_silent && !is_deaf, "a station called is silent");
        let mut listed = Vec::new();
        for (said, message) in heard_now {
            self.decodes(said.station, message, start)?;
            let message = self.rows[said.station].last().expect("decoded").clone();
            let to = parts(&message.content).0;
            let ranked = said.ranked && to != ANOTHER;
            // As ranking orders them: those with a rank first, of these the callers.
            let place = (!ranked, to != OWN, said.place, said.station);
            listed.push((
                place,
                Heard {
                    ranked,
                    ..heard(message)
                },
            ));
        }
        self.b.end_period(start);
        self.judge(After::AnyEvent)?;
        self.acts(period, Moment::BeforeList)?;
        listed.sort_by_key(|(place, _)| *place);
        let listed = listed.into_iter().map(|(_, heard)| heard).collect();
        if period.late_list {
            self.says("the list of this period comes late");
            self.late = Some((start, listed));
        } else {
            self.lists(start, listed)?;
        }
        self.acts(period, Moment::End)
    }
}

struct Played {
    broken: Option<Broken>,
    occurred: Occurred,
    log: Vec<String>,
}

fn played(course: &Course) -> Played {
    let mut play = Play::new(course);
    let holds = catch_unwind(AssertUnwindSafe(|| {
        let mut periods = course.periods.iter().enumerate();
        periods.try_for_each(|(n, period)| play.period(n, period))
    }));
    // A panic is one of the Bench, the product or this test; its message has been printed with its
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
        occurred: play.occurred,
        log: play.log,
    }
}

// ---------------------------------------------------------------------------------------------
// The kinds that must occur.

const TWO_CLICKS: &str = "two double-clicks directly after each other";
const CALLER: &str = "a caller at the top while the station kept has not answered";

/// The kinds the AcceptanceCriteria list, and the outcomes without which a rule judges nothing.
const KINDS: [&str; 39] = [
    "a double-click in Band Activity in manual",
    "a double-click in Band Activity while Auto is on",
    "a double-click in Rx Frequency in manual",
    "a double-click in Rx Frequency while Auto is on",
    "a double-click before a transmission begins",
    "a double-click during a transmission",
    "a double-click in the middle of a period",
    "a double-click between the messages and the list",
    "a double-click after the list",
    TWO_CLICKS,
    "Auto switched on",
    "Auto switched off",
    "Auto on between a double-click and the first call",
    "Auto off between a double-click and the first call",
    "a double-click while a QSO runs in manual",
    "a double-click while an answered QSO runs and Auto is on",
    "a double-click on the station being worked while Auto is on",
    "a QSO ends: logged",
    "a QSO ends: given up",
    "a QSO ends: halted",
    "a station called is silent",
    "a station called works somebody else",
    "a double-click on a station worked before",
    "a double-click on the repeat after a logged QSO",
    "a change to a band that is not one of the strategy",
    "a change to a band of the strategy",
    "the station double-clicked last is called",
    "a double-click refused at once",
    "the next station waits for an answered QSO",
    "the next station waits for the wait reason",
    "the next station is called after his wait",
    "the next station is shown with a refusal",
    CALLER,
    "somebody Auto may call while an answer waits",
    "an answer to a repeat goes out",
    "a station that answers a CQ is called by itself",
    "a course in FT8",
    "a course in FT4",
    "a course in which Auto calls CQ when idle",
];

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The course without each thing that can be left out alone or made plainer, and first without two
/// periods, so that the others keep their parity.
fn with_less(course: &Course) -> Vec<Course> {
    let mut all = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Course)| {
        let mut less = course.clone();
        leave_out(&mut less);
        if less != *course {
            all.push(less);
        }
    };
    for i in 0..course.periods.len() {
        without(&|c| drop(c.periods.drain(i..(i + 2).min(c.periods.len()))));
    }
    without(&|c| c.cq_when_idle = false);
    without(&|c| c.ft4 = false);
    without(&|c| c.auto_on = false);
    for (i, period) in course.periods.iter().enumerate() {
        without(&|c| drop(c.periods.remove(i)));
        without(&|c| c.periods[i] = Period::default());
        for k in 0..period.does.len() {
            without(&|c| _ = c.periods[i].does.remove(k));
            without(&|c| {
                if let Does::DoubleClick(click) = &mut c.periods[i].does[k].1 {
                    click.older = false;
                    click.list = List::BandActivity;
                }
            });
        }
        for k in 0..period.says.len() {
            without(&|c| _ = c.periods[i].says.remove(k));
            // A message that needs none of the shack's before it.
            for plainer in [Says::Cq, Says::Grid, Says::Rr73] {
                without(&|c| {
                    let says = &mut c.periods[i].says[k].says;
                    if matches!(says, Says::Answer | Says::Again) {
                        *says = plainer;
                    }
                });
            }
        }
        without(&|c| c.periods[i].no_start = false);
        without(&|c| c.periods[i].late_list = false);
    }
    all
}

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut course: Course, rule: &str) -> Course {
    let still_breaks = |less: &Course| played(less).broken.is_some_and(|b| b.rule == rule);
    while let Some(less) = with_less(&course).into_iter().find(still_breaks) {
        course = less;
    }
    course
}

/// The broken rule, and the course of this number cut down to what breaks it.
fn report(rule: &str, number: u64, times: usize) -> String {
    let course = cut_down(invent(number), rule);
    let Played { broken, log, .. } = played(&course);
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    let mode = if course.ft4 { "FT4" } else { "FT8" };
    let auto = if course.auto_on { "on" } else { "off" };
    let cq = if course.cq_when_idle {
        " and calls CQ when idle"
    } else {
        ""
    };
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} of {COURSES} courses; the first, course {number}, cut down, in {mode}; at the \
         start Auto is {auto}{cq}:\n  \
         {}\n  => {what}\n",
        log.join("\n  ")
    )
}

// The operator relies on a double-click: the shack must call nobody else in its place, and must not
// drop it without a word. Whatever the stations do and whether Auto is on, the station he chose last
// is the next one called, or he is given the reason why not.
// Proves: TC-039-072
#[test]
fn whatever_happens_the_station_double_clicked_last_is_the_next_one_called_or_a_reason_is_given() {
    /// What all courses gave: what occurred, and for each broken rule the first course that breaks
    /// it and how many do.
    #[derive(Default)]
    struct All {
        occurred: Occurred,
        broken: BTreeMap<String, (u64, usize)>,
    }
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(1);
    let play = || loop {
        let number = next.fetch_add(1, Ordering::Relaxed);
        if number > COURSES {
            return;
        }
        let course = invent(number);
        let mut played = played(&course);
        let mode = if course.ft4 {
            "a course in FT4"
        } else {
            "a course in FT8"
        };
        played.occurred.insert(mode, 1);
        if course.cq_when_idle {
            let kind = "a course in which Auto calls CQ when idle";
            played.occurred.insert(kind, 1);
        }
        let mut all = all.lock().expect("no thread stops within the lock");
        for (kind, times) in played.occurred {
            *all.occurred.entry(kind).or_default() += times;
        }
        if let Some(broken) = played.broken {
            let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
            *first = number.min(*first);
            *times += 1;
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(play);
        }
    });
    let All { occurred, broken } = all.into_inner().expect("no thread stops within the lock");
    println!("{occurred:#?}");
    let reports = broken.iter();
    let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times));
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "the station double-clicked last must be the next one called, or the operator is given the \
         reason why not\n\n{}",
        reports.join("\n")
    );
    let missing = KINDS
        .into_iter()
        .filter(|kind| !occurred.contains_key(kind));
    let missing: Vec<&str> = missing.collect();
    assert!(
        missing.is_empty(),
        "inconclusive: these never occur in {COURSES} courses: {missing:#?}"
    );
}

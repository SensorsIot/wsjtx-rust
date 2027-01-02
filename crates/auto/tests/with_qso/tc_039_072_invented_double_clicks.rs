//! TC-039-072 "Invented courses of DoubleClicks call the OtherStation chosen last or say why not".
//!
//! Three OtherStations do anything in any order, and an operator double-clicks them in both lists,
//! switches Auto, halts, calls CQ and changes the band. After every step the rules must hold. A
//! course is made from its number, so every run plays the same ones. One that breaks a rule is cut
//! down until nothing more can be left out.
//!
//! What the rules expect comes from the operator's acts and the messages on the air. It is held
//! against what the parts give: the message to send, the QSO's OtherStation and its end, and the
//! refusal of a DoubleClick.
//!
//! A list is made as ranking makes it: the callers who wait in the QSO first, here in the order in
//! which they were decoded, then the CQs the course lets Auto call. A change of band shows only as a
//! list off the bands of the contest, without the rows of before: the QSO of this Bench stays on its
//! DialFrequency. A course with such a change runs under a contest, every other one under a strategy,
//! which holds on every band.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use wsjt_rust_auto::WaitReason;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_settings::OperatingMode;

use crate::bench::shack::real::RealSettings;
use crate::bench::{
    self, contest, cq_keys, heard, keys, standard, Bench, Heard, How, Odd, AS_EVER, CONTEST, HIS,
    OTHER, OWN,
};

const COURSES: u64 = 2000;

const CALLS: [&str; 3] = [HIS, OTHER, "DL1AA"];
const GRIDS: [&str; 3] = ["FN42", "EN61", "JO62"];
/// To whom a message goes that goes to a fourth OtherStation.
const ANOTHER: &str = "JA1XX";
/// The UnansweredCalls after which `keys` lets an OtherStation be given up.
const LEAVE_CALLS: usize = 3;

// The rules, as a failure prints them.
const AT_ONCE: &str =
    "a double-click has the OtherStation called at once, whatever runs, or is refused";
const NEXT: &str =
    "the next transmission after a double-click goes to the OtherStation double-clicked \
                    last";
const REFUSED: &str =
    "a double-click is refused exactly when the last message of the OtherStation is a \
                       73 to the shack";
const UNTOUCHED: &str = "a refused double-click leaves what runs alone";
const LEFT: &str =
    "without an act of the operator an OtherStation is left only once his QSO has ended, \
                    or before both have sent each other a message, once his period after a \
                    transmission to him brought nothing new";
const CALLER: &str =
    "only an OtherStation that waits for an answer takes the place of another, and never \
                      that of one in a RunningQSO";
const LIMIT: &str =
    "an OtherStation the operator chose is called until he sends something new, signs \
                     off or is given up at the limit";
const BY_HAND: &str = "with Auto off and no CQ by hand nobody is called but by a double-click";
const WAITS: &str = "off the bands of the contest, and only there, Auto calls nobody by itself \
                     but who waits for an answer, and gives the reason";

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
    ToAnother,
    Grid,
    Report,
    RogerReport,
    Rrr,
    Rr73,
    SeventyThree,
}

/// What an OtherStation sends in a period.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Said {
    other_station: usize,
    says: Says,
    report_db: i32,
    /// Ranking gives his CQ a class that Auto may call.
    ranked: bool,
    /// Its place among the CQs of the list.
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
    other_station: usize,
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
    /// The OtherStations that send in the odd periods.
    odd: [bool; 3],
    periods: Vec<Period>,
}

impl Course {
    /// Only a contest has bands that do not count.
    fn is_contest(&self) -> bool {
        let mut acts = self.periods.iter().flat_map(|period| &period.does);
        acts.any(|(_, does)| *does == Does::Band)
    }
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
                    other_station: self.below(3) as usize,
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
            86..=91 => Does::Cq,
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
    // In some courses all OtherStations fall silent for good, so that one who has answered is given
    // up.
    let silent_from = match dice.percent(40) {
        true => 4 + dice.below(12),
        false => length,
    };
    let periods = (0..length).map(|n| {
        let mut period = Period::default();
        for (other_station, is_odd) in odd.into_iter().enumerate() {
            let sends = dice.percent(if other_station == 0 { 75 } else { 50 });
            if is_odd != (n % 2 == 1) || !sends || n >= silent_from {
                continue;
            }
            period.says.push(Said {
                other_station,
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

fn other_station(callsign: &str) -> Option<usize> {
    CALLS.iter().position(|call| *call == callsign)
}

fn has_report(said: &str) -> bool {
    let report = said.strip_prefix('R').unwrap_or(said);
    report.starts_with(['+', '-'])
}

/// Whether a message to the shack asks for another answer than the last one sent to him. RR73 or RRR
/// does for certain only after the shack's R and report: before that it depends on whether his
/// report was received, which no rule here speaks of.
fn asks_for_another(said: &str, sent: Option<Step>) -> bool {
    let answer = match step(said) {
        Step::Call => Step::Report,
        Step::Report => Step::RogerReport,
        Step::RogerReport => Step::Roger,
        Step::Roger => return sent == Some(Step::RogerReport),
        Step::SeventyThree => return false,
    };
    sent != Some(answer)
}

/// The steps of a QSO; another report value is the same step, and RRR is the step of RR73.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Call,
    Report,
    RogerReport,
    Roger,
    SeventyThree,
}

fn step(said: &str) -> Step {
    match said {
        "73" => Step::SeventyThree,
        "RRR" | "RR73" => Step::Roger,
        said if has_report(said) && said.starts_with('R') => Step::RogerReport,
        said if has_report(said) => Step::Report,
        _ => Step::Call,
    }
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// The OtherStation of the QSO, since it was called.
#[derive(Debug, Clone, Copy)]
struct Running {
    other_station: usize,
    /// The operator double-clicked him for it.
    by_operator: bool,
    /// The transmissions to him since something new came from him.
    tries: usize,
    /// Something was sent to him.
    sent: bool,
    /// He was called on a message to the shack or has sent one since. What was exchanged before an
    /// earlier interruption is not followed here; TC-010-054 does that.
    has_sent: bool,
    /// His last message since the last transmission asks for another answer than that one.
    fresh: bool,
    /// His period after the last transmission brought nothing new.
    quiet: bool,
}

impl Running {
    /// Both have sent each other a message: only the operator can interrupt the QSO ('FR-043').
    fn is_protected(&self) -> bool {
        self.sent && self.has_sent
    }
}

/// To whom the message to send goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum To {
    Cq,
    OtherStation(usize),
}

/// What the parts are judged after.
#[derive(Debug, Clone, Copy, PartialEq)]
enum After {
    /// Something that is no choice of the operator.
    AnyEvent,
    /// A DoubleClick that was taken, Halt QSO or the operator's CQ.
    NewChoice,
}

/// What occurred, in words, and how often.
type Occurred = BTreeMap<&'static str, usize>;

/// A message of a period with what the course says of its place in the list.
type Row = (Said, DecodedMessage);

struct Play<'a> {
    course: &'a Course,
    b: Bench,
    /// The OtherStation double-clicked last, until the next transmission to him, his 73 or an act
    /// of the operator that ends the choice.
    chosen: Option<usize>,
    running: Option<Running>,
    /// A CQ was called since the last Halt QSO.
    cq_called: bool,
    /// Each OtherStation's messages the lists still show, the newest last.
    rows: [Vec<DecodedMessage>; 3],
    /// The last message of each that is no CQ.
    last: [Option<String>; 3],
    /// Whether the newest message of each is a 73 to the shack.
    signed_off: [bool; 3],
    /// The shack's last message to each OtherStation that went out.
    ours: [Option<String>; 3],
    /// Its step, also after a change of band.
    sent: [Option<Step>; 3],
    off_band: bool,
    /// A change of band falls in this period: nothing of it is decoded.
    band_changed: bool,
    on_air: bool,
    /// The period of the last list with its messages.
    listed: Option<(i64, Vec<Row>)>,
    /// A list still to come, with its period.
    late: Option<(i64, Vec<Row>)>,
    /// Who waited in the last list.
    waited: Vec<String>,
    /// What the log said last of the message to send.
    shown: Option<String>,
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
        let select = |v: &mut bench::Values| {
            v.contest = course.is_contest().then(|| contest(CONTEST, keys));
        };
        let mut b = Bench::on(Some(running), keys, set_mode, select, |_| {});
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
            cq_called: false,
            rows: Default::default(),
            last: Default::default(),
            signed_off: [false; 3],
            ours: Default::default(),
            sent: [None; 3],
            off_band: false,
            band_changed: false,
            on_air: false,
            listed: None,
            late: None,
            waited: Vec::new(),
            shown: None,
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
        Some(match other_station(to) {
            Some(other_station) => To::OtherStation(other_station),
            None => To::Cq,
        })
    }

    /// Who waits for an answer in the QSO, in the order of the decoding: which one comes first is
    /// ranking's choice.
    fn waiting(&self) -> Vec<DecodedMessage> {
        let shack = self.b.shack.borrow();
        let callers = shack.qso.waiting_callers().into_iter();
        let mut callers: Vec<_> = callers.map(|caller| caller.received_message).collect();
        callers.sort_by_key(|message| message.message_number);
        callers
    }

    /// Whether the last message of this OtherStation that is no CQ asks the shack for an answer.
    fn is_caller(&self, s: usize) -> bool {
        let last = self.last[s].as_deref().map(parts);
        last.is_some_and(|(to, _, said)| to == OWN && said != "73")
    }

    fn sends(&self) -> String {
        match self.b.to_send() {
            Some(text) => format!("\"{text}\" is to be sent"),
            None => "nothing is to be sent".into(),
        }
    }

    fn log_what_is_shown(&mut self) {
        let text = self.b.to_send();
        if self.shown != text {
            self.says(match &text {
                Some(text) => format!("  -> to be sent now: \"{text}\""),
                None => "  -> nothing is to be sent now".into(),
            });
            self.shown = text;
        }
    }

    // The rules.

    /// Judges what the parts have made of an event.
    fn judge(&mut self, after: After) -> Holds {
        self.log_what_is_shown();
        let ends = self.b.ends();
        self.b.asked();
        let other = self.b.other().and_then(|other| other_station(&other));
        let to = self.to();
        let sends = self.sends();
        let own_act = after == After::NewChoice;

        let before = self.running;
        let goes_on = ends.is_empty() && before.map(|running| running.other_station) == other;
        let begins = other.filter(|_| !goes_on);
        if let (Some(running), false, false) = (before, goes_on, own_act) {
            let call = CALLS[running.other_station];
            if ends.is_empty() {
                if let Some(s) = begins {
                    hold(!running.is_protected(), CALLER, || {
                        format!("{} takes the place of {call}, who has answered", CALLS[s])
                    })?;
                }
                hold(running.quiet && !running.is_protected(), LEFT, || {
                    format!("{call} is left, and {sends}")
                })?;
                self.saw_if(
                    begins.is_some(),
                    "a waiting caller takes the place of an OtherStation that sends nothing new",
                );
                self.saw_if(
                    begins.is_some() && running.by_operator,
                    "a waiting caller takes the place of an OtherStation the operator chose",
                );
                if let Some(s) = begins {
                    hold(self.is_caller(s), CALLER, || {
                        format!("{} takes the place of {call}", CALLS[s])
                    })?;
                }
            } else if ends.contains(&true) {
                self.saw("a QSO ends: logged");
            } else {
                let signed_off = self.signed_off[running.other_station];
                // The shack's 73 ends the QSO after his RR73, also where he never got a report.
                let has_ended = self.sent[running.other_station] == Some(Step::SeventyThree);
                let has_ended = has_ended || signed_off;
                let may_go = !running.by_operator || has_ended || running.tries >= LEAVE_CALLS;
                hold(may_go, LIMIT, || {
                    format!("{call} was called {} times, and {sends}", running.tries)
                })?;
                self.saw(match signed_off {
                    true => "a QSO ends: signed off",
                    false => "a QSO ends: given up",
                });
            }
        }
        if let (Some(s), false) = (begins, own_act) {
            let is_auto_on = self.b.is_auto_on();
            hold(is_auto_on || self.cq_called, BY_HAND, || {
                format!("{} is called: {sends}", CALLS[s])
            })?;
            let is_off = is_auto_on && self.off_band;
            hold(!is_off || self.is_caller(s), WAITS, || {
                format!("{} is called: {sends}", CALLS[s])
            })?;
            self.saw_if(is_off, "Auto calls a caller off the bands");
            self.saw_if(
                !is_auto_on,
                "a caller after a CQ by hand is called by itself",
            );
        }
        self.saw_if(
            before.is_some() && own_act && begins.is_none() && !goes_on,
            "a QSO ends: halted",
        );

        self.running = match begins {
            None => before.filter(|_| goes_on && other.is_some()),
            Some(other_station) => Some(Running {
                other_station,
                by_operator: self.chosen == Some(other_station),
                tries: 0,
                sent: false,
                has_sent: self.rows[other_station]
                    .last()
                    .is_some_and(|message| parts(&message.content).0 == OWN),
                fresh: false,
                quiet: false,
            }),
        };
        if let Some(s) = self.chosen {
            let is_called = to == Some(To::OtherStation(s));
            let rule = if own_act { AT_ONCE } else { NEXT };
            hold(is_called, rule, || {
                format!("{} was double-clicked last, and {sends}", CALLS[s])
            })?;
        }
        self.cq_called |= to == Some(To::Cq);

        let wait_reason = self.b.wait_reason();
        let is_true =
            wait_reason.is_none_or(|reason| reason == WaitReason::OffBand && self.off_band);
        hold(is_true, WAITS, || {
            format!("the wait reason is {wait_reason:?}, and the band counts for the contest")
        })?;
        self.saw_if(wait_reason.is_some(), "Auto waits off the bands");

        let has_left = {
            let waiting = self.waiting();
            let waits = |call: &String| waiting.iter().any(|m| parts(&m.content).1 == call);
            !self.waited.iter().all(waits)
        };
        if has_left || (!ends.is_empty() && self.listed.is_some()) {
            return self.lists_again(before.filter(|_| !ends.is_empty()));
        }
        Ok(())
    }

    /// Ranking gives its last list again at the end of a QSO, whose OtherStation Auto may not call
    /// now, and when a caller has left.
    fn lists_again(&mut self, ended: Option<Running>) -> Holds {
        let Some((start, mut rows)) = self.listed.take() else {
            self.waited.clear();
            return Ok(());
        };
        for (said, _) in &mut rows {
            said.ranked &= Some(said.other_station) != ended.map(|ended| ended.other_station);
        }
        self.says("the last list comes again");
        self.gives_list(start, rows)
    }

    /// The list of these messages, made as ranking makes it at this moment.
    fn gives_list(&mut self, start: i64, rows: Vec<Row>) -> Holds {
        let callers = self.waiting();
        self.waited = callers
            .iter()
            .map(|message| parts(&message.content).1.into())
            .collect();
        let mut others = rows.clone();
        others.retain(|(_, message)| {
            let is_same = |c: &DecodedMessage| c.message_number == message.message_number;
            !callers.iter().any(is_same)
        });
        let is_ranked = |(said, message): &Row| said.ranked && parts(&message.content).0 == "CQ";
        others.sort_by_key(|row| (!is_ranked(row), row.0.place, row.0.other_station));
        let others = others.into_iter().map(|row| match is_ranked(&row) {
            true => heard(row.1),
            false => heard(row.1).not_called(),
        });
        let listed: Vec<Heard> = callers.into_iter().map(heard).chain(others).collect();
        let ranked = listed.iter().filter(|heard| heard.class.may_be_called());
        let ranked: Vec<&str> = ranked.map(|h| h.message.content.as_str()).collect();
        self.says(match ranked.is_empty() {
            true => "the list comes, without anybody to call".into(),
            false => format!("the list comes, from the top: {ranked:?}"),
        });
        let how = How {
            off_band: self.off_band,
            ..AS_EVER
        };
        let is_kept = self.running.is_some_and(|r| r.quiet && r.is_protected());
        let calls_callers = self.b.is_auto_on() || self.cq_called;
        self.saw_if(
            is_kept && calls_callers && !self.waited.is_empty(),
            "a caller waits while an OtherStation that has answered sends nothing new",
        );
        self.listed = Some((start, rows));
        self.b.ranks(start, &listed, how);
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
                let first = last_clicked.replace(click.other_station);
                let is_second = first.is_some_and(|first| first != click.other_station);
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
                self.judge(After::AnyEvent)
            }
            Does::AutoOff if is_auto_on => {
                self.says("the operator switches Auto off");
                self.saw("Auto switched off");
                let chosen = self.chosen.is_some();
                self.saw_if(chosen, "Auto off between a double-click and the first call");
                self.b.switch_auto_off();
                self.judge(After::AnyEvent)
            }
            Does::Halt => {
                self.says("the operator halts the QSO");
                self.chosen = None;
                self.cq_called = false;
                self.b.operator_halts();
                self.judge(After::NewChoice)
            }
            Does::Cq if !is_auto_on => {
                self.says("the operator calls CQ");
                self.chosen = None;
                self.cq_called = true;
                self.b.operator_calls_cq();
                self.judge(After::NewChoice)
            }
            // The radio controller refuses it while Auto is on, something is to be sent or the
            // OtherStation is on the air.
            Does::Band if !is_auto_on && !self.on_air && self.b.to_send().is_none() => {
                self.off_band = !self.off_band;
                let which = if self.off_band { "not " } else { "" };
                self.says(format!(
                    "the operator changes to a band that is {which}one of the contest"
                ));
                self.saw(match self.off_band {
                    true => "a change to a band that is not one of the contest",
                    false => "a change to a band of the contest",
                });
                self.band_changed = true;
                self.late = None;
                self.rows = Default::default();
                self.ours = Default::default();
                self.judge(After::AnyEvent)
            }
            Does::AutoOn | Does::AutoOff | Does::Cq | Does::Band => Ok(()),
        }
    }

    fn double_click(&mut self, click: Click) -> Holds {
        let s = click.other_station;
        let rows = &self.rows[s];
        let row = rows.iter().rev().nth(usize::from(click.older));
        let Some(message) = row.or(rows.last()).cloned() else {
            return Ok(());
        };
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
        let sends_before = self.sends();
        let other_before = self.b.other();
        let refused = self.b.double_click(&message);
        let expected = self.signed_off[s];
        hold(refused.is_some() == expected, REFUSED, || {
            let reason = refused.as_ref().map(|refused| refused.reason);
            format!("the refusal of {} is {reason:?}", CALLS[s])
        })?;
        if let Some(refused) = refused {
            self.says(format!("  -> refused: {:?}", refused.reason));
            self.saw("a double-click refused");
            self.saw_if(running.is_some(), "a double-click refused while a QSO runs");
            let sends = self.sends();
            let is_same = sends == sends_before && self.b.other() == other_before;
            hold(is_same, UNTOUCHED, || {
                format!("{sends_before} before it, and now {sends}")
            })?;
            return self.judge(After::AnyEvent);
        }

        let another = running.filter(|running| running.other_station != s);
        self.saw_if(
            running.is_some() && another.is_none(),
            "a double-click on the OtherStation being worked",
        );
        self.saw_if(
            another.is_some() && is_auto_on,
            "a double-click while a QSO with another runs and Auto is on",
        );
        self.saw_if(
            another.is_some() && !is_auto_on,
            "a double-click while a QSO with another runs in manual",
        );
        self.saw_if(
            is_auto_on && self.b.wait_reason().is_some(),
            "a double-click while Auto waits off the bands",
        );
        let has_waited = self.waited.iter().any(|call| call == CALLS[s]);
        self.saw_if(has_waited, "a double-click on a waiting caller");
        self.chosen = Some(s);
        self.running = None;
        self.judge(After::NewChoice)
    }

    // What happens on the air.

    /// The transmission of the message to send starts.
    fn transmits(&mut self, text: &str, start: i64) -> Holds {
        self.says(format!("{OWN} sends \"{text}\""));
        let to = other_station(parts(text).0);
        if let Some(s) = self.chosen {
            hold(to == Some(s), NEXT, || {
                format!("{} was double-clicked last", CALLS[s])
            })?;
            self.chosen = None;
            self.saw("the OtherStation double-clicked last is called");
        }
        if let Some(s) = to {
            self.ours[s] = Some(text.into());
            self.sent[s] = Some(step(parts(text).2));
            if let Some(running) = self.running.as_mut().filter(|r| r.other_station == s) {
                running.tries += 1;
                running.sent = true;
                running.fresh = false;
                running.quiet = false;
            }
        }
        self.on_air = true;
        self.b.transmission_starts(text, start);
        self.judge(After::AnyEvent)
    }

    /// What an OtherStation that copied the shack's last message to it sends.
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
        let s = said.other_station;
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

    /// A message of an OtherStation is decoded; it as the parts got it.
    fn decodes(
        &mut self,
        s: usize,
        message: DecodedMessage,
        start: i64,
    ) -> Result<DecodedMessage, Broken> {
        /// The messages of an OtherStation that the lists still show.
        const ROWS: usize = 3;
        self.says(format!("{} sends \"{}\"", CALLS[s], message.content));
        let (to, _, said) = parts(&message.content);
        self.signed_off[s] = to == OWN && said == "73";
        if to != "CQ" {
            self.last[s] = Some(message.content.clone());
            let is_new = to == OWN && asks_for_another(said, self.sent[s]);
            if let Some(running) = self.running.as_mut().filter(|r| r.other_station == s) {
                if is_new {
                    running.tries = 0;
                    running.quiet = false;
                }
                running.has_sent |= to == OWN;
                // His last message decides, also where he went back a step before he was answered.
                running.fresh = is_new || (running.fresh && to != OWN);
            }
        }
        // His 73 ends the choice: nothing is left to send to him.
        if self.signed_off[s] && self.chosen == Some(s) {
            self.chosen = None;
            self.saw("a 73 from an OtherStation chosen before he is called");
        }
        let works_another = self.running.is_some_and(|r| r.other_station == s) && to == ANOTHER;
        self.saw_if(works_another, "an OtherStation called works somebody else");
        let message = self.b.hears(start, message);
        self.rows[s].push(message.clone());
        if self.rows[s].len() > ROWS {
            self.rows[s].remove(0);
        }
        self.judge(After::AnyEvent)?;
        Ok(message)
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

        let own_is_odd = |b: &Bench| b.shack.borrow().values.borrow().own_parity == Odd;
        let text = self.b.to_send().filter(|_| own_is_odd(&self.b) == is_odd);
        if text.is_some() && period.no_start {
            self.says(format!("{OWN} misses its period"));
        }
        let text = text.filter(|_| !period.no_start);
        if let Some(text) = &text {
            self.transmits(text, start)?;
        }
        if let Some((of, rows)) = self.late.take() {
            self.gives_list(of, rows)?;
        }
        self.b.to(start + length * 4 / 10);
        self.judge(After::AnyEvent)?;
        self.acts(period, Moment::Middle)?;
        self.on_air = false;

        self.b.to(start + length);
        self.judge(After::AnyEvent)?;
        // While it transmits the shack hears nothing.
        let is_deaf = text.is_some() || self.band_changed;
        let mut rows = Vec::new();
        for said in period.says.iter().filter(|_| !is_deaf) {
            if self.course.odd[said.other_station] == is_odd {
                if let Some(message) = self.message(said, said.says) {
                    rows.push((*said, self.decodes(said.other_station, message, start)?));
                }
            }
        }
        if let Some(running) = &mut self.running {
            // Only the periods in which the shack does not transmit are his.
            let is_his = own_is_odd(&self.b) != is_odd;
            running.quiet |= is_his && running.sent && !running.fresh;
        }
        self.saw_if(
            self.running.is_some_and(|running| running.quiet),
            "an OtherStation called sends nothing new",
        );
        self.b.end_period(start);
        self.judge(After::AnyEvent)?;
        self.acts(period, Moment::BeforeList)?;
        if period.late_list {
            self.says("the list of this period comes late");
            self.late = Some((start, rows));
        } else {
            self.gives_list(start, rows)?;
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

/// The kinds the AcceptanceCriteria list, and the outcomes without which a rule judges nothing.
const KINDS: [&str; 40] = [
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
    "a double-click while a QSO with another runs in manual",
    "a double-click while a QSO with another runs and Auto is on",
    "a double-click on the OtherStation being worked",
    "a double-click on a waiting caller",
    "a double-click while Auto waits off the bands",
    "a double-click refused",
    "a double-click refused while a QSO runs",
    "a QSO ends: logged",
    "a QSO ends: given up",
    "a QSO ends: signed off",
    "a QSO ends: halted",
    "an OtherStation called sends nothing new",
    "an OtherStation called works somebody else",
    "a waiting caller takes the place of an OtherStation that sends nothing new",
    "a waiting caller takes the place of an OtherStation the operator chose",
    "a caller waits while an OtherStation that has answered sends nothing new",
    "a change to a band that is not one of the contest",
    "a change to a band of the contest",
    "the OtherStation double-clicked last is called",
    "a 73 from an OtherStation chosen before he is called",
    "Auto waits off the bands",
    "Auto calls a caller off the bands",
    "a caller after a CQ by hand is called by itself",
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

// The operator relies on a DoubleClick: the shack must call nobody else in its place, and must not
// drop it without a word. Whatever the OtherStations do and whether Auto is on, the OtherStation he
// chose last is called at once, or he is told that this OtherStation has nothing left to answer.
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
        "the OtherStation double-clicked last must be the next one called, or the operator is \
         given the reason why not\n\n{}",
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

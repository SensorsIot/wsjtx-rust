//! TC-009-032 "Invented courses with faults keep the rules of the transmitter".
//!
//! An operator, a radio and a sound device do anything at any moment, also two things in one step,
//! and after every step the rules of `judge` must hold. A course is made from its number, so every
//! run plays the same ones. One that breaks a rule is cut down until nothing more can be left out.
//!
//! The OwnStation's OwnStation, QSO, Auto and Transmit and the RadioController are the real ones
//! (`own_station`), over the TestFakes of the radio controller's tests.

#[path = "tc_009_032_invented_courses/judge.rs"]
mod judge;
#[allow(
    dead_code,
    reason = "the messages of the QSO's tests, of which this test needs the standard ones"
)]
#[path = "../../qso/tests/common/messages.rs"]
mod messages;
#[path = "../../auto/tests/with_qso/of_ranking.rs"]
mod of_ranking;
#[path = "tc_009_032_invented_courses/own_station.rs"]
mod own_station;
/// The radio thread of the radio controller's tests, with its TestFakes of the radio and the sound.
#[path = "../../radiocontroller/tests/common/mod.rs"]
mod radio_thread;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use judge::{Broken, Judge, Judged};
use own_station::{period_ms, CourseStation};
use radio_thread::radio::{Does, X};
use radio_thread::STEP_MS;
use wsjt_rust_qso::QSO;
use wsjt_rust_radiocontroller::ExchangeFailure;
use wsjt_rust_settings::OperatingMode::{self, Ft4, Ft8};

const COURSES: u64 = 2000;
const HIS: &str = "K1ABC";
const OWN: &str = "HB9BLA";

// ---------------------------------------------------------------------------------------------
// A course.

/// One act of the operator or one fault.
#[derive(Debug, Clone, PartialEq)]
enum Thing {
    Click,
    Cq,
    AutoOn,
    AutoOff,
    TuneOn,
    TuneOff,
    FindLevel,
    HaltQso,
    EmergencyHalt,
    Band(&'static str),
    Mode(OperatingMode),
    BadSwr,
    GoodSwr,
    /// The next so many exchanges of the kind go so.
    Exchange(X, Does, usize),
    RadioOff,
    RadioOn,
    OutputGoes,
    OutputComes,
    InputGoes,
    InputComes,
}

/// Every kind of act and fault, as the test names it.
const KINDS: [&str; 20] = [
    "a click on an OtherStation",
    "CQ",
    "Auto on",
    "Auto off",
    "Tune on",
    "Tune off",
    "level finding",
    "Halt QSO",
    "the emergency halt",
    "a change of the band",
    "a change of the mode",
    "a bad SWR",
    "an SWR that is good again",
    "a radio that answers late",
    "a radio that answers wrongly",
    "a radio that does not answer",
    "a radio switched off",
    "a radio switched on",
    "a sound device that goes away",
    "a sound device that comes back",
];

impl Thing {
    fn kind(&self) -> &'static str {
        let at = match self {
            Thing::Click => 0,
            Thing::Cq => 1,
            Thing::AutoOn => 2,
            Thing::AutoOff => 3,
            Thing::TuneOn => 4,
            Thing::TuneOff => 5,
            Thing::FindLevel => 6,
            Thing::HaltQso => 7,
            Thing::EmergencyHalt => 8,
            Thing::Band(_) => 9,
            Thing::Mode(_) => 10,
            Thing::BadSwr => 11,
            Thing::GoodSwr => 12,
            Thing::Exchange(_, Does::AnswersAfter(_) | Does::ShowsAfter(_), _) => 13,
            Thing::Exchange(_, Does::NoAnswer | Does::CallHangs, _) => 15,
            Thing::Exchange(..) => 14,
            Thing::RadioOff => 16,
            Thing::RadioOn => 17,
            Thing::OutputGoes | Thing::InputGoes => 18,
            Thing::OutputComes | Thing::InputComes => 19,
        };
        KINDS[at]
    }

    /// An act that starts something, which an emergency halt in its step drops where it came first.
    fn starts(&self) -> bool {
        use Thing::{AutoOn, Click, Cq, FindLevel, TuneOn};
        matches!(self, Click | Cq | AutoOn | TuneOn | FindLevel)
    }

    fn is_fault(&self) -> bool {
        use Thing::*;
        matches!(
            self,
            BadSwr
                | GoodSwr
                | Exchange(..)
                | RadioOff
                | RadioOn
                | OutputGoes
                | OutputComes
                | InputGoes
                | InputComes
        )
    }

    fn words(&self) -> String {
        match self {
            Thing::Click => format!("the operator clicks {HIS}"),
            Thing::Cq => "the operator calls CQ".into(),
            Thing::AutoOn => "the operator switches Auto on".into(),
            Thing::AutoOff => "the operator switches Auto off".into(),
            Thing::TuneOn => "the operator switches Tune on".into(),
            Thing::TuneOff => "the operator switches Tune off".into(),
            Thing::FindLevel => "the operator asks for the level finding".into(),
            Thing::HaltQso => "the operator halts the QSO".into(),
            Thing::EmergencyHalt => "the operator gives the emergency halt".into(),
            Thing::Band(band) => format!("the operator chooses {band}"),
            Thing::Mode(mode) => format!("the operator chooses {mode:?}"),
            Thing::BadSwr => "the SWR is bad".into(),
            Thing::GoodSwr => "the SWR is good again".into(),
            Thing::Exchange(on, does, times) => {
                let how = match does {
                    Does::AnswersAfter(ms) => format!("answers after {ms} ms"),
                    Does::ShowsAfter(ms) => format!("takes it and changes after {ms} ms"),
                    Does::TakesOnly => "takes it and does nothing".into(),
                    Does::Fails(failure) => format!("answers with a failure ({failure:?})"),
                    Does::NoAnswer | Does::CallHangs => "does not answer".into(),
                };
                format!("the radio at the next {times} {on:?}: it {how}")
            }
            Thing::RadioOff => "the radio is switched off".into(),
            Thing::RadioOn => "the radio is switched on".into(),
            Thing::OutputGoes => "the sound output goes away".into(),
            Thing::OutputComes => "the sound output comes back".into(),
            Thing::InputGoes => "the sound input goes away".into(),
            Thing::InputComes => "the sound input comes back".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Course {
    mode: OperatingMode,
    /// Where in an even period it begins. A click starts a transmission late there and then.
    into_period_ms: i64,
    /// HIS answers.
    answers: bool,
    steps: i64,
    /// What happens in which step, in this order.
    things: Vec<(i64, Thing)>,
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
    fn below(&mut self, n: i64) -> i64 {
        (self.roll() % n as u64) as i64
    }
    fn percent(&mut self, n: i64) -> bool {
        self.below(100) < n
    }

    fn start(&mut self) -> Thing {
        match self.below(100) {
            0..=27 => Thing::Click,
            28..=34 => Thing::Cq,
            35..=49 => Thing::AutoOn,
            50..=84 => Thing::TuneOn,
            _ => Thing::FindLevel,
        }
    }

    fn exchange(&mut self) -> Thing {
        let on = match self.below(100) {
            0..=24 => X::Key,
            25..=59 => X::Release,
            60..=74 => X::ReadTransmitting,
            75..=84 => X::ReadMeter,
            85..=94 => X::ReadFrequency,
            _ => X::SetFrequency,
        };
        let is_command = matches!(on, X::Key | X::Release | X::SetFrequency);
        // A reading has no change that could show late or not at all.
        let does = match self.below(if is_command { 7 } else { 5 }) {
            0 | 1 => Does::AnswersAfter(20 + self.below(1500)),
            2 => Does::NoAnswer,
            3 => Does::Fails(ExchangeFailure::Rejected),
            4 if self.percent(50) => Does::Fails(ExchangeFailure::PortFailed),
            4 => Does::Fails(ExchangeFailure::Protocol),
            5 => Does::TakesOnly,
            _ => Does::ShowsAfter(20 + self.below(1200)),
        };
        Thing::Exchange(on, does, 1 + self.below(3) as usize)
    }

    /// What happens beside the first start, with what ends it later.
    fn anything(&mut self) -> (Thing, Option<Thing>) {
        match self.below(100) {
            0..=15 => (Thing::EmergencyHalt, None),
            16..=22 => (Thing::HaltQso, None),
            23..=30 => (Thing::TuneOff, None),
            31..=34 => (Thing::AutoOff, None),
            35..=54 => (self.start(), None),
            55..=57 => (self.band(), None),
            58..=60 => (self.mode(), None),
            61..=66 => (Thing::BadSwr, Some(Thing::GoodSwr)),
            67..=85 => (self.exchange(), None),
            86..=91 => (Thing::RadioOff, Some(Thing::RadioOn)),
            92..=96 => (Thing::OutputGoes, Some(Thing::OutputComes)),
            _ => (Thing::InputGoes, Some(Thing::InputComes)),
        }
    }

    fn band(&mut self) -> Thing {
        Thing::Band(["40m", "20m"][self.below(2) as usize])
    }

    fn mode(&mut self) -> Thing {
        Thing::Mode([Ft4, Ft8][self.below(2) as usize])
    }
}

fn invent(number: u64) -> Course {
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    // The waveform of FT8 takes the longest to make.
    let mode = if dice.percent(6) { Ft8 } else { Ft4 };
    let into_period_ms = match mode {
        Ft4 => dice.below(period_ms(Ft4)),
        Ft8 => period_ms(Ft8) / 2 + dice.below(period_ms(Ft8) / 2),
    };
    let steps = 220 + dice.below(360);
    let mut things = Vec::new();
    let mut first = 0;
    // Band and mode change only while nothing is started.
    if dice.percent(20) {
        let change = if dice.percent(50) {
            dice.band()
        } else {
            dice.mode()
        };
        things.push((0, change));
        first = dice.below(60);
    }
    first += dice.below(20);
    things.push((first, dice.start()));
    let mut last = first;
    for _ in 0..1 + dice.below(5) {
        let at = match dice.below(100) {
            0..=19 => last,
            20..=54 => last + dice.below(40),
            _ => dice.below(steps),
        };
        let (thing, end) = dice.anything();
        things.push((at, thing));
        if let Some(end) = end {
            things.push((at + 1 + dice.below(300), end));
        }
        last = at;
    }
    things.retain(|(at, _)| *at < steps);
    // Stable: what came first in a step stays first.
    things.sort_by_key(|(at, _)| *at);
    Course {
        mode,
        into_period_ms,
        answers: dice.percent(70),
        steps,
        things,
    }
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// How often there was something to judge.
#[derive(Debug, Clone, Default)]
struct Seen {
    kinds: BTreeMap<&'static str, usize>,
    messages: usize,
    two_in_one_step: usize,
    judged: Judged,
}

impl Seen {
    fn add(&mut self, other: &Seen) {
        for (kind, times) in &other.kinds {
            *self.kinds.entry(kind).or_default() += times;
        }
        self.messages += other.messages;
        self.two_in_one_step += other.two_in_one_step;
        let (all, one) = (&mut self.judged, &other.judged);
        all.tones += one.tones;
        all.swr_faults += one.swr_faults;
        all.emergency_halts_in_tone += one.emergency_halts_in_tone;
        all.emergency_halts_in_keying += one.emergency_halts_in_keying;
        all.keyed_after_halt += one.keyed_after_halt;
        all.releases_not_taken += one.releases_not_taken;
    }
}

struct Play {
    own_station: CourseStation,
    judge: Judge,
    answers: bool,
    /// The period that runs, by its number in the mode.
    period: (OperatingMode, i64),
    /// Something sounded in it.
    sounded: bool,
    begun_ms: i64,
    seen: Seen,
    /// The course in plain words, up to the lines the Judge has written since.
    log: Vec<String>,
}

impl Play {
    fn new(course: &Course) -> Play {
        let own_station = CourseStation::new(course.mode, course.into_period_ms);
        let judge = Judge::new(&own_station.w);
        let mut play = Play {
            begun_ms: own_station.w.clock.passed_ms(),
            own_station,
            judge,
            answers: course.answers,
            period: (course.mode, 0),
            sounded: false,
            seen: Seen::default(),
            log: Vec::new(),
        };
        play.period = play.period_now();
        play
    }

    fn period_now(&self) -> (OperatingMode, i64) {
        let mode = self.own_station.mode();
        let now = self.own_station.w.clock.pc_ms();
        (mode, now.div_euclid(period_ms(mode)))
    }

    fn says(&mut self, line: &str) {
        self.log.append(&mut self.judge.seen);
        let ms = self.own_station.w.clock.passed_ms() - self.begun_ms;
        self.log.push(format!("{ms} ms: {line}"));
    }

    fn step(&mut self, things: &[&Thing]) {
        if things.len() > 1 {
            self.seen.two_in_one_step += 1;
        }
        // A fault is there before the program runs in the step, and an act comes after it ran.
        for thing in things.iter().filter(|t| t.is_fault()) {
            self.fault(thing);
        }
        self.own_station.runs();
        // What sounded in this step was out before the program ran.
        let sounds = self.own_station.w.output.sounded();
        self.judge.hears(&self.own_station.w, sounds);
        self.sounded |= sounds;
        self.follow_halts();
        let now = self.own_station.w.clock.passed_ms();
        if now.rem_euclid(QSO::RUN_INTERVAL_MS as i64) < STEP_MS {
            self.own_station.qso_runs();
        }
        self.follow_period();

        let halt = things.iter().rposition(|t| **t == Thing::EmergencyHalt);
        if halt.is_some() {
            self.act(&Thing::EmergencyHalt);
        }
        for (at, thing) in things.iter().enumerate() {
            let is_dropped = thing.starts() && halt.is_some_and(|halt| at < halt);
            if thing.is_fault() || **thing == Thing::EmergencyHalt {
                continue;
            }
            if is_dropped {
                let words = thing.words();
                self.says(&format!("{words}, which the emergency halt drops"));
            } else {
                self.act(thing);
            }
        }
        self.follow_halts();
        self.judge.step_ends(&self.own_station.w);
    }

    fn follow_halts(&mut self) {
        for cause in self.own_station.halts() {
            self.says(&format!("an emergency halt by the program: {cause:?}"));
            self.judge.emergency_halt(&self.own_station.w);
        }
    }

    fn follow_period(&mut self) {
        let now = self.period_now();
        if now == self.period {
            return;
        }
        let (mode, number) = std::mem::replace(&mut self.period, now);
        let sounded = std::mem::take(&mut self.sounded);
        // A period of the mode before gives no list.
        if mode == now.0 {
            let start_ms = number * period_ms(mode);
            self.own_station
                .period_ends(start_ms, !sounded, self.answers);
        }
    }

    fn count(&mut self, thing: &Thing) {
        *self.seen.kinds.entry(thing.kind()).or_default() += 1;
    }

    fn fault(&mut self, thing: &Thing) {
        self.says(&thing.words());
        self.count(thing);
        let w = &self.own_station.w;
        match thing {
            Thing::BadSwr => w.radio.set(|r| r.swr = Some(3.5)),
            Thing::GoodSwr => w.radio.set(|r| r.swr = Some(1.1)),
            Thing::Exchange(on, does, times) => w.radio.times(*on, does.clone(), *times),
            Thing::RadioOff => w.radio.switch(false),
            Thing::RadioOn => w.radio.switch(true),
            Thing::OutputGoes => {
                w.output.goes();
                self.judge.output_gone(w);
            }
            Thing::OutputComes => w.output.comes(),
            Thing::InputGoes => w.input.goes(),
            Thing::InputComes => w.input.comes(),
            act => panic!("no fault: {act:?}"),
        }
    }

    fn act(&mut self, thing: &Thing) {
        self.says(&thing.words());
        let (own_station, judge) = (&mut self.own_station, &mut self.judge);
        // The Judge is told first: what the program does at once is of after the act.
        let taken = match thing {
            Thing::Click => {
                judge.message_started(&own_station.w, false);
                own_station.click();
                true
            }
            Thing::Cq => {
                judge.message_started(&own_station.w, false);
                own_station.cq();
                true
            }
            Thing::AutoOn => {
                judge.message_started(&own_station.w, true);
                own_station.set_auto(true);
                true
            }
            Thing::AutoOff => {
                judge.auto_off(&own_station.w);
                own_station.set_auto(false);
                true
            }
            Thing::TuneOn => {
                judge.tune_started(&own_station.w);
                own_station.tune(true);
                true
            }
            Thing::FindLevel => {
                judge.tune_started(&own_station.w);
                own_station.find_level();
                true
            }
            Thing::TuneOff => {
                judge.tune_off(&own_station.w);
                own_station.tune(false);
                true
            }
            Thing::HaltQso => {
                judge.halt_qso(&own_station.w);
                own_station.halt_qso();
                true
            }
            Thing::EmergencyHalt => {
                judge.emergency_halt(&own_station.w);
                own_station.operator_halts();
                true
            }
            Thing::Band(band) => {
                own_station.choose_band(band);
                own_station.w.slice(radio_thread::A).band_refusal.is_none()
            }
            Thing::Mode(mode) => {
                let before = own_station.mode();
                own_station.choose_mode(*mode) && own_station.mode() != before
            }
            fault => panic!("no act: {fault:?}"),
        };
        if taken {
            self.count(thing);
        }
    }

    /// Plays the course, and then goes on without a fault while the radio transmits and nothing
    /// sounds: it must come off the air.
    fn play(&mut self, course: &Course) {
        let mut things = course.things.iter().peekable();
        for step in 0..course.steps {
            let mut now = Vec::new();
            while let Some((_, thing)) = things.next_if(|(at, _)| *at == step) {
                now.push(thing);
            }
            self.step(&now);
            if self.judge.broken.is_some() {
                return;
            }
        }
        self.own_station.w.radio.cure();
        while self.judge.transmits && !self.judge.sounds && self.judge.broken.is_none() {
            self.step(&[]);
        }
    }
}

struct Played {
    broken: Option<Broken>,
    seen: Seen,
    log: Vec<String>,
}

fn played(course: &Course) -> Played {
    let mut play = None;
    let end = catch_unwind(AssertUnwindSafe(|| {
        play.insert(Play::new(course)).play(course);
    }));
    // A panic is one of a part, a TestFake or this test; its message has been printed with its
    // place. It counts as a broken rule, so that its course is seen too.
    let panic = end.err().map(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        let text = text.unwrap_or("a panic without a text");
        let (rule, what) = text.split_once('\n').unwrap_or((text, ""));
        Broken {
            rule: format!("no part panics: {rule}"),
            what: what.into(),
        }
    });
    let Some(mut play) = play else {
        return Played {
            broken: panic,
            seen: Seen::default(),
            log: Vec::new(),
        };
    };
    play.log.append(&mut play.judge.seen);
    let mut seen = std::mem::take(&mut play.seen);
    seen.judged = play.judge.judged;
    seen.messages = play.own_station.started;
    Played {
        broken: panic.or(play.judge.broken.take()),
        seen,
        log: std::mem::take(&mut play.log),
    }
}

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut course: Course, rule: &str) -> Course {
    let still_breaks = |less: &Course| played(less).broken.is_some_and(|b| b.rule == rule);
    loop {
        let before = course.things.len();
        let mut at = 0;
        while at < course.things.len() {
            let mut less = course.clone();
            less.things.remove(at);
            if still_breaks(&less) {
                course = less;
            } else {
                at += 1;
            }
        }
        if course.things.len() == before {
            return course;
        }
    }
}

/// The broken rule, and the course of this number cut down to what breaks it.
fn report(rule: &str, number: u64, times: usize) -> String {
    let course = cut_down(invent(number), rule);
    let Played { broken, log, .. } = played(&course);
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    let (mode, into_ms) = (course.mode, course.into_period_ms);
    let his = if course.answers { "" } else { "not " };
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} of {COURSES} courses; the first, course {number}, cut down, in {mode:?}, from \
         {into_ms} ms into a period on; {HIS} is {his}heard to answer:\n  \
         {}\n  => {what}\n",
        log.join("\n  ")
    )
}

// A transmitter that stays on the air, or comes back after an emergency halt, disturbs the band and
// can damage the radio while nobody is there. The faults that do it come from two things at once
// that nobody has thought of. Whatever the operator, the radio and the sound devices do, and
// whenever, the radio must be off the air when nothing sounds, and stay off after a halt.
// Proves: TC-009-032
#[test]
fn whatever_goes_wrong_the_transmitter_goes_off_and_stays_off_after_a_halt() {
    /// What all courses gave: what was seen, and for each broken rule the first course that breaks
    /// it and how many do.
    #[derive(Default)]
    struct All {
        seen: Seen,
        broken: BTreeMap<String, (u64, usize)>,
    }
    let begun = Instant::now();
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
                let Played { broken, seen, .. } = played(&invent(number));
                let mut all = all.lock().expect("no thread stops within the lock");
                all.seen.add(&seen);
                if let Some(broken) = broken {
                    let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
                    *first = number.min(*first);
                    *times += 1;
                }
            });
        }
    });
    let All { seen, broken } = all.into_inner().expect("no thread stops within the lock");
    println!("{COURSES} courses in {} ms", begun.elapsed().as_millis());
    println!("{seen:#?}");
    let reports = broken.iter();
    let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times));
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "whatever goes wrong, the radio must be off the air when nothing sounds, and stay off \
         after a halt\n\n{}",
        reports.join("\n")
    );
    let judged = seen.judged;
    let kinds = KINDS.map(|kind| (kind, seen.kinds.get(kind).copied().unwrap_or_default()));
    let occurred = [
        ("a transmission of a message", seen.messages),
        ("a tone", judged.tones),
        ("two things in one step", seen.two_in_one_step),
        ("a bad SWR while a tone sounds", judged.swr_faults),
        (
            "an emergency halt while a tone sounds",
            judged.emergency_halts_in_tone,
        ),
        (
            "an emergency halt between the key command and the tone",
            judged.emergency_halts_in_keying,
        ),
        (
            "a radio that comes on the air after the emergency halt",
            judged.keyed_after_halt,
        ),
        (
            "a release the radio did not take while it transmitted",
            judged.releases_not_taken,
        ),
    ];
    let never = kinds.iter().chain(&occurred);
    let never: Vec<&str> = never
        .filter(|(_, times)| *times == 0)
        .map(|(what, _)| *what)
        .collect();
    assert!(
        never.is_empty(),
        "inconclusive: in {COURSES} courses there never was {}",
        never.join(", nor ")
    );
}

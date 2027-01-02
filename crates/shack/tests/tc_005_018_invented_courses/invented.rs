//! A course from its number: where the QSO begins, with whom, and what goes wrong at which moment.

use wsjt_rust_settings::OperatingMode;

use super::outside::{Answer, Broker, Content, Service};

pub const FT4_PERIOD_MS: i64 = OperatingMode::Ft4.properties().period_ms;

/// Every time of a course is a multiple of it.
pub const GRID_MS: i64 = 100;

/// How many courses one program plays, one after the other.
pub const IN_ONE_PROGRAM: u64 = 42;

/// Longer than the longest tone of a message, from the start of its period.
pub const SENT_MS: i64 = 5_700;

/// The OtherStations. Two QSOs in a row with the same one would be logged once.
const CALLS: [&str; 4] = ["W9XYZ", "N0ABC", "K5DEF", "W3GHI"];

/// Those of the courses that begin with his R and report, one for each course of a program: from an
/// OtherStation that is in the log already it would belong to the logged QSO and give no record.
#[rustfmt::skip]
const REPORTERS: [&str; IN_ONE_PROGRAM as usize] = [
    "W4AAA", "W4AAB", "W4AAC", "W4AAD", "W4AAE", "W4AAF", "W4AAG", "W4AAH", "W4AAI", "W4AAJ",
    "W4AAK", "W4AAL", "W4AAM", "W4AAN", "W4AAO", "W4AAP", "W4AAQ", "W4AAR", "W4AAS", "W4AAT",
    "W4AAU", "W4AAV", "W4AAW", "W4AAX", "W4AAY", "W4AAZ", "W4ABA", "W4ABB", "W4ABC", "W4ABD",
    "W4ABE", "W4ABF", "W4ABG", "W4ABH", "W4ABI", "W4ABJ", "W4ABK", "W4ABL", "W4ABM", "W4ABN",
    "W4ABO", "W4ABP",
];

/// What of the QSO a course plays, always up to our last message. The operator chooses the
/// OtherStation at the first message heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(
    clippy::enum_variant_names,
    reason = "each says with which message of his the course begins"
)]
pub enum Stretch {
    FromHisCq,
    FromHisCall,
    FromHisReport,
}

impl Stretch {
    pub const ALL: [Stretch; 3] = [
        Stretch::FromHisCq,
        Stretch::FromHisCall,
        Stretch::FromHisReport,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Stretch::FromHisCq => "a whole QSO from his CQ",
            Stretch::FromHisCall => "a QSO from his call to us",
            Stretch::FromHisReport => "a QSO from his R and report",
        }
    }

    /// How many messages we send.
    pub fn own_messages(self) -> usize {
        match self {
            Stretch::FromHisCq => 3,
            Stretch::FromHisCall => 2,
            Stretch::FromHisReport => 1,
        }
    }

    /// The same QSO, begun later.
    fn shorter(self) -> Option<Stretch> {
        match self {
            Stretch::FromHisCq => Some(Stretch::FromHisCall),
            Stretch::FromHisCall => Some(Stretch::FromHisReport),
            Stretch::FromHisReport => None,
        }
    }
}

/// The start of our message of this number, from 0, on the time of the course.
pub fn own_start(message: usize) -> i64 {
    (2 * message as i64 + 1) * FT4_PERIOD_MS
}

/// Spots that are no use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    Callsign,
    Band,
    Time,
}

/// Something that goes wrong, or that another does meanwhile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    Spots(Broker),
    /// The spots of several periods come at once.
    LateSpots,
    WrongSpots(Wrong),
    FarTooManySpots,
    /// The name of the collector of the reports.
    Collector(Answer),
    CollectorTakesNothing,
    /// The operator asks for the update of the list, and the service answers so.
    Update(Service, Answer, Content),
    LogAdded,
    LogRemoved,
    LogShut,
    LogRefuses,
    LogFloods,
    PageOpens,
    PageCloses,
    LastPageCloses,
    Reads,
}

/// Every row of the table with each of its faults.
pub const KINDS: [&str; 33] = [
    "a name of the spots' broker that comes late",
    "a name of the spots' broker that is an error",
    "a name of the spots' broker that never comes",
    "a broker that refuses the connection",
    "a broker that never answers the handshake",
    "spots of many periods at once",
    "spots of another callsign",
    "spots of another band",
    "spots of another time",
    "far too many spots at once",
    "a name of the reports' collector that comes late",
    "a name of the reports' collector that is an error",
    "a name of the reports' collector that never comes",
    "a collector that takes nothing",
    "Club Log answers late",
    "Club Log answers with an error",
    "Club Log answers with no list",
    "Club Log answers with far too much",
    "Club Log never answers",
    "country-files.com answers late",
    "country-files.com answers with an error",
    "country-files.com answers with no list",
    "country-files.com answers with far too much",
    "country-files.com never answers",
    "an ExternalLog added",
    "an ExternalLog removed",
    "an ExternalLog that cannot be opened",
    "an ExternalLog that refuses what is sent",
    "an ExternalLog that sends far too much",
    "a page that opens",
    "a page that closes",
    "the last page that closes",
    "a burst of requests that only read",
];

impl Thing {
    /// Its place in KINDS.
    pub fn kind(self) -> usize {
        let of_name = |answer| match answer {
            Answer::After(_) => 0,
            Answer::Error => 1,
            Answer::Never => 2,
        };
        match self {
            Thing::Spots(Broker::Unnamed(answer)) => of_name(answer),
            Thing::Spots(Broker::Refuses) => 3,
            Thing::Spots(Broker::Silent) => 4,
            Thing::LateSpots => 5,
            Thing::WrongSpots(Wrong::Callsign) => 6,
            Thing::WrongSpots(Wrong::Band) => 7,
            Thing::WrongSpots(Wrong::Time) => 8,
            Thing::FarTooManySpots => 9,
            Thing::Collector(answer) => 10 + of_name(answer),
            Thing::CollectorTakesNothing => 13,
            Thing::Update(service, answer, content) => {
                let first = match service {
                    Service::ClubLog => 14,
                    Service::CountryFiles => 19,
                };
                first
                    + match (answer, content) {
                        (Answer::Never, _) => 4,
                        (Answer::Error, _) => 1,
                        (Answer::After(_), Content::List) => 0,
                        (Answer::After(_), Content::NoList) => 2,
                        (Answer::After(_), Content::FarTooLong) => 3,
                    }
            }
            Thing::LogAdded => 24,
            Thing::LogRemoved => 25,
            Thing::LogShut => 26,
            Thing::LogRefuses => 27,
            Thing::LogFloods => 28,
            Thing::PageOpens => 29,
            Thing::PageCloses => 30,
            Thing::LastPageCloses => 31,
            Thing::Reads => 32,
        }
    }

    pub fn words(self) -> String {
        let how = |answer| match answer {
            Answer::After(ms) => format!("comes after {:.1} s", ms as f64 / 1000.0),
            Answer::Error => "is an error".into(),
            Answer::Never => "never comes".into(),
        };
        match self {
            Thing::Spots(Broker::Unnamed(answer)) => format!(
                "the shack connects to the broker of the spots, whose name {}",
                how(answer)
            ),
            Thing::Collector(answer) => format!(
                "the reports go out, and the name of their collector {}",
                how(answer)
            ),
            Thing::Update(service, answer, content) => {
                let list = match service {
                    Service::ClubLog => "Club Log",
                    Service::CountryFiles => "country-files.com",
                };
                let what = match (answer, content) {
                    (Answer::Error, _) => "is a status of an error".into(),
                    (Answer::After(_), Content::NoList) => "is no list".into(),
                    (Answer::After(_), Content::FarTooLong) => "is far too long".into(),
                    _ => how(answer),
                };
                format!("the operator asks for the update from {list}, whose answer {what}")
            }
            kind => format!("there is {}", KINDS[kind.kind()]),
        }
    }

    /// Whether it has taken effect only when a message of ours was due while the answer was open.
    pub fn holds_an_answer(self) -> bool {
        matches!(
            self,
            Thing::Spots(Broker::Unnamed(Answer::After(_) | Answer::Never) | Broker::Silent)
                | Thing::Collector(Answer::After(_) | Answer::Never)
                | Thing::Update(_, Answer::After(_) | Answer::Never, Content::List)
        )
    }

    /// Two things of one group would take each other's place in a course.
    fn group(self) -> usize {
        match self {
            Thing::Spots(_) => 0,
            Thing::LateSpots | Thing::WrongSpots(_) | Thing::FarTooManySpots => 1,
            Thing::Collector(_) | Thing::CollectorTakesNothing => 2,
            Thing::Update(Service::ClubLog, ..) => 3,
            Thing::Update(Service::CountryFiles, ..) => 4,
            Thing::LogAdded | Thing::LogRemoved | Thing::LogShut => 5,
            Thing::LogRefuses => 6,
            Thing::LogFloods => 7,
            Thing::PageOpens | Thing::PageCloses | Thing::LastPageCloses => 8,
            Thing::Reads => 9,
        }
    }

    /// The same, open for so many ms.
    fn open_for(self, ms: i64) -> Thing {
        match self {
            Thing::Spots(Broker::Unnamed(Answer::After(_))) => {
                Thing::Spots(Broker::Unnamed(Answer::After(ms)))
            }
            Thing::Collector(Answer::After(_)) => Thing::Collector(Answer::After(ms)),
            Thing::Update(service, Answer::After(_), Content::List) => {
                Thing::Update(service, Answer::After(ms), Content::List)
            }
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Course {
    pub stretch: Stretch,
    /// The OtherStation.
    pub his: &'static str,
    /// Our messages it plays; only a course cut down plays fewer than the stretch has.
    pub own: usize,
    /// What happens at which ms after the start of his first message, in this order.
    pub things: Vec<(i64, Thing)>,
}

impl Course {
    /// The same QSO with nothing beside it.
    pub fn undisturbed(stretch: Stretch, his: &'static str) -> Course {
        Course {
            stretch,
            his,
            own: stretch.own_messages(),
            things: Vec::new(),
        }
    }

    /// Each undisturbed QSO, in lists for one program each; the OtherStations take turns in a list.
    pub fn every_undisturbed() -> Vec<Vec<Course>> {
        let of_program = |first: usize| {
            let stretches = Stretch::ALL.into_iter().enumerate();
            let his = |at: usize| CALLS[(first + at) % CALLS.len()];
            let with_calls = stretches.map(|(at, stretch)| Course::undisturbed(stretch, his(at)));
            let reporters = REPORTERS.iter().skip(first).step_by(CALLS.len());
            let with_reporters =
                reporters.map(|his| Course::undisturbed(Stretch::FromHisReport, his));
            with_calls.chain(with_reporters).collect()
        };
        (0..CALLS.len()).map(of_program).collect()
    }

    pub fn is_whole(&self) -> bool {
        self.own == self.stretch.own_messages()
    }

    pub fn ends_ms(&self) -> i64 {
        own_start(self.own - 1) + SENT_MS
    }

    /// What he sends in his periods, from the first on.
    pub fn his_messages(&self) -> Vec<String> {
        let his = self.his;
        let all = [
            format!("CQ {his} EN37"),
            format!("K1ABC {his} -10"),
            format!("K1ABC {his} RR73"),
        ];
        match self.stretch {
            Stretch::FromHisCq => all.into(),
            Stretch::FromHisCall => {
                vec![format!("K1ABC {his} EN37"), format!("K1ABC {his} R-10")]
            }
            Stretch::FromHisReport => vec![format!("K1ABC {his} R-10")],
        }
    }

    /// The courses that are this one with one thing less, or with less of the QSO.
    pub fn shorter(&self) -> Vec<Course> {
        let mut all = Vec::new();
        for at in 0..self.things.len() {
            let mut less = self.clone();
            less.things.remove(at);
            all.push(less);
        }
        if self.own > 1 {
            let mut less = self.clone();
            less.own -= 1;
            let ends_ms = less.ends_ms();
            less.things.retain(|(at, _)| *at < ends_ms);
            all.push(less);
        }
        if let Some(stretch) = self.stretch.shorter().filter(|_| self.own > 1) {
            let earlier = 2 * FT4_PERIOD_MS;
            let mut less = self.clone();
            less.stretch = stretch;
            less.own -= 1;
            less.things = self
                .things
                .iter()
                .map(|(at, t)| (at - earlier, *t))
                .collect();
            less.things.retain(|(at, _)| *at >= 0);
            all.push(less);
        }
        all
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

    fn below(&mut self, n: i64) -> i64 {
        (self.roll() % n as u64) as i64
    }

    fn percent(&mut self, n: i64) -> bool {
        self.below(100) < n
    }

    /// A time from this to that, on the grid.
    fn time(&mut self, from_ms: i64, to_ms: i64) -> i64 {
        (from_ms / GRID_MS + self.below((to_ms - from_ms) / GRID_MS)) * GRID_MS
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as i64) as usize]
    }

    fn answer(&mut self) -> Answer {
        self.one_of(&[Answer::After(0), Answer::Error, Answer::Never])
    }

    fn update(&mut self, service: Service) -> Thing {
        let after = Answer::After(300);
        let (answer, content) = self.one_of(&[
            (Answer::After(0), Content::List),
            (Answer::Error, Content::List),
            (Answer::Never, Content::List),
            (after, Content::NoList),
            (after, Content::FarTooLong),
        ]);
        Thing::Update(service, answer, content)
    }

    fn thing(&mut self) -> Thing {
        match self.below(100) {
            0..=11 => Thing::Spots(Broker::Unnamed(self.answer())),
            12..=16 => Thing::Spots(Broker::Silent),
            17..=36 => self.one_of(&[
                Thing::LateSpots,
                Thing::WrongSpots(Wrong::Callsign),
                Thing::WrongSpots(Wrong::Band),
                Thing::WrongSpots(Wrong::Time),
                Thing::FarTooManySpots,
            ]),
            // The clock goes on for two minutes before the reports go out.
            37 => Thing::Collector(self.answer()),
            38 => match self.below(3) {
                0 => Thing::Collector(self.answer()),
                _ => Thing::CollectorTakesNothing,
            },
            39..=56 => self.update(Service::ClubLog),
            57..=74 => self.update(Service::CountryFiles),
            // The settings are written to the disk for these.
            75..=79 => self.one_of(&[Thing::LogAdded, Thing::LogRemoved, Thing::LogShut]),
            80..=84 => Thing::LogRefuses,
            85..=88 => Thing::LogFloods,
            89..=96 => self.one_of(&[Thing::PageOpens, Thing::PageCloses, Thing::LastPageCloses]),
            _ => Thing::Reads,
        }
    }

    /// A moment while we send this message, or between the message before it and it.
    fn moment(&mut self, message: usize, sending: bool) -> i64 {
        let start = own_start(message);
        match sending {
            true => self.time(start + 700, start + 5_200),
            false => self.time(start - FT4_PERIOD_MS + GRID_MS, start),
        }
    }
}

/// The course of this number.
pub fn invent(number: u64) -> Course {
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    // Windows takes two seconds to say that a connection is refused.
    const REFUSED_EVERY: u64 = 250;
    let refused = number
        .is_multiple_of(REFUSED_EVERY)
        .then_some(number / REFUSED_EVERY);
    let stretch = match dice.below(100) {
        0..=2 => Stretch::FromHisCq,
        3..=10 => Stretch::FromHisCall,
        _ => Stretch::FromHisReport,
    };
    let his = match stretch {
        Stretch::FromHisReport => REPORTERS[((number - 1) % IN_ONE_PROGRAM) as usize],
        _ => CALLS[(number % 4) as usize],
    };
    let mut course = Course::undisturbed(stretch, his);
    let mut count = match dice.below(100) {
        0..=39 => 1,
        40..=64 => 2,
        65..=84 => 3,
        _ => 4,
    };
    let mut last = None;
    if let Some(turn) = refused {
        let message = dice.below(course.own as i64) as usize;
        let at = dice.moment(message, turn.is_multiple_of(2));
        course.things.push((at, Thing::Spots(Broker::Refuses)));
        last = Some(at);
        count = if turn / 2 % 2 == 0 { 0 } else { 2 };
    }
    for _ in 0..count {
        let thing = dice.thing();
        let mut others = course.things.iter();
        if others.any(|(_, other)| other.group() == thing.group()) {
            continue;
        }
        let message = dice.below(course.own as i64) as usize;
        let due = own_start(message);
        let with_the_last = last.filter(|_| dice.percent(40));
        let (at, thing) = if thing.holds_an_answer() {
            // It begins before the message is due and is over after it, and it may last for
            // more than one of them.
            let before = with_the_last.filter(|at| (due - FT4_PERIOD_MS..due).contains(at));
            let at = before.unwrap_or_else(|| dice.time(due - 7_000, due - 100));
            let ms = due - at + dice.time(1_500, 10_000);
            (at, thing.open_for(ms))
        } else {
            let sending = dice.percent(50);
            let at = with_the_last.unwrap_or_else(|| dice.moment(message, sending));
            (at, thing)
        };
        last = Some(at);
        course.things.push((at, thing));
    }
    course.things.sort_by_key(|(at, _)| *at);
    course
}

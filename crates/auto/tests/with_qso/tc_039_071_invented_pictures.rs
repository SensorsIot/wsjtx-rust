//! TC-039-071 "Invented pictures of the band keep the two rules for a CQ".
//!
//! A picture is one period: a shack, its selection, its log and what a few stations send. The real
//! ranking ranks it and the real Auto takes the list. A picture is made from its number, so every
//! run plays the same ones. One that breaks a rule is cut down until nothing more can be left out.
//!
//! What the rules expect comes from the words of the picture: whom a CQ word names (WORDS), what the
//! log, the ignore list and the filters leave out, and what is new by the log and the country file.
//! It never comes from ranking, whose rank, grey and colour can agree and all be wrong.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use wsjt_rust_bandpicture as bp;
use wsjt_rust_qso::callsign_callable;
use wsjt_rust_ranking as rk;
use wsjt_rust_ranking::{IgnoreCommand, StationAttribute};
use wsjt_rust_settings as st;
use wsjt_rust_settings::{
    Activity, Continent, DuplicateQSORule, HighlightClass, MultiplierRule, OperatingMode,
    RegionKind, WindowKind,
};

use crate::bench::shack::messages::rtty;
use crate::bench::shack::real::RealSettings;
use crate::bench::{self, keys, standard, Asked, T0};
use crate::convert::To;
use crate::ranking::{self as rb, RecordExt};

const PICTURES: u64 = 3000;
/// So many pictures in a row are of one shack: a thread plays them together, because another
/// callsign takes the settings of the QSO longer than a picture.
const OF_ONE_SHACK: u64 = 50;

// The rules, as a failure prints them.
const PALE: &str = "a CQ is pale, with its reason, exactly when it has no rank; no other row is";
const COLOUR: &str = "a row that neither goes to the shack nor names it has a colour only with a \
                      rank, and then that of the first class that is on and applies";
const LEFT_OUT: &str =
    "a CQ that the log, the ignore list, the band or a filter leaves out has no rank";
const PASSED_OVER: &str = "a CQ without a word that nothing in the picture leaves out has a rank";
const CALLERS: &str = "whoever called the shack and waits for an answer stands on top, whatever \
                       else the picture says of him, unless he is ignored; no other message to \
                       the shack has a rank";
const ORDER: &str = "of those who wait the wanted ones come first, and then the selection puts \
                     them in order as it does all stations";
const AUTO: &str =
    "Auto calls the station in the top row that has a rank, and off the bands of the \
                    selection only one that calls the shack";
const WORD: &str = "a CQ is taken as one without a word, unless its word names somebody else or a \
                    word list of the selection leaves it out";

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
// The words of a CQ.

/// Whom the word of a CQ names.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Names {
    Continent(Continent),
    /// The stations of other continents than the sender's.
    Dx,
    /// The stations of any of these countries, by their names in the country file. A US state is the
    /// own one for a shack in the United States, Alaska or Hawaii.
    Countries(&'static [&'static str]),
    /// The participants of a contest.
    Contest,
    Nobody,
}

const WORDS: [(&str, Names); 41] = {
    use Names::*;
    [
        ("EU", Continent(self::Continent::Eu)),
        ("NA", Continent(self::Continent::Na)),
        ("SA", Continent(self::Continent::Sa)),
        ("AS", Continent(self::Continent::As)),
        ("ASIA", Continent(self::Continent::As)),
        ("AF", Continent(self::Continent::Af)),
        ("OC", Continent(self::Continent::Oc)),
        ("AN", Continent(self::Continent::An)),
        ("DX", Dx),
        ("USA", Countries(&["United States"])),
        ("K", Countries(&["United States"])),
        ("KL", Countries(&["Alaska"])),
        ("KH6", Countries(&["Hawaii"])),
        ("VE", Countries(&["Canada"])),
        ("JA", Countries(&["Japan"])),
        ("HB", Countries(&["Switzerland"])),
        ("DL", Countries(&["Fed. Rep. of Germany"])),
        ("G", Countries(&["England"])),
        ("VK", Countries(&["Australia"])),
        ("ZS", Countries(&["South Africa"])),
        ("PY", Countries(&["Brazil"])),
        ("NY", Countries(&["United States", "Alaska", "Hawaii"])),
        (
            "AZ",
            Countries(&["United States", "Alaska", "Hawaii", "Argentina"]),
        ),
        (
            "PA",
            Countries(&["United States", "Alaska", "Hawaii", "Netherlands"]),
        ),
        (
            "CO",
            Countries(&["United States", "Alaska", "Hawaii", "Cuba"]),
        ),
        (
            "VA",
            Countries(&["United States", "Alaska", "Hawaii", "Canada"]),
        ),
        (
            "OH",
            Countries(&["United States", "Alaska", "Hawaii", "Finland"]),
        ),
        ("AK", Countries(&["United States", "Alaska", "Hawaii"])),
        (
            "HI",
            Countries(&["United States", "Alaska", "Hawaii", "Dominican Republic"]),
        ),
        ("TEST", Contest),
        ("WW", Contest),
        ("FD", Contest),
        ("RU", Contest),
        ("POTA", Nobody),
        ("SOTA", Nobody),
        ("WWFF", Nobody),
        ("BOTA", Nobody),
        ("QRP", Nobody),
        ("QRPP", Nobody),
        ("FUN", Nobody),
        ("XYZQ", Nobody),
    ]
};

// ---------------------------------------------------------------------------------------------
// The world the pictures are taken from: the shipped country file and the shacks.

/// What the country file says of a callsign.
#[derive(Debug, Clone, PartialEq)]
struct Facts {
    country: String,
    continent: Continent,
    cq_zone: i64,
    itu_zone: i64,
    /// Its middle, in degrees north and east.
    middle: (f64, f64),
}

struct World {
    /// Of the shipped file the entries that a callsign or a CQ word of the pictures begins with.
    /// Ranking indexes the file for every picture, and the whole one takes it too long.
    country_file: Arc<rk::settings::CountryFile>,
    by_prefix: HashMap<String, Facts>,
    /// Each country with the first characters of its callsigns here, up to the digit.
    countries: Vec<(String, String)>,
}

/// Callsign, grid locator and country.
const SHACKS: [(&str, &str, &str); 11] = [
    ("HB9SHK", "JN47PN", "Switzerland"),
    ("DL1SHK", "JO62QM", "Fed. Rep. of Germany"),
    ("PA3SHK", "JO21QK", "Netherlands"),
    ("K1SHK", "FN42HN", "United States"),
    ("VE3SHK", "FN03HR", "Canada"),
    ("KL7SHK", "BP51BE", "Alaska"),
    ("KH6SHK", "BL11BH", "Hawaii"),
    ("JA1SHK", "PM95RQ", "Japan"),
    ("VK3SHK", "QF22LE", "Australia"),
    ("ZS6SHK", "KG33VV", "South Africa"),
    ("PY2SHK", "GG66RK", "Brazil"),
];

const US: [&str; 3] = ["United States", "Alaska", "Hawaii"];

fn world() -> &'static World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD.get_or_init(|| {
        let settings = bench::shack::Bench::new().settings.clone();
        let mut file = settings.values(|v| v.country_file_in_use.clone());
        let starts = |entity: &st::DXCCEntity| {
            let mut start = entity.primary_prefix.clone();
            if !start.ends_with(|c: char| c.is_ascii_digit()) {
                start.push('1');
            }
            start
        };
        let mut used: Vec<String> = file.dxcc_entities.iter().map(starts).collect();
        used.extend(SHACKS.map(|(callsign, ..)| callsign.into()));
        used.extend(WORDS.map(|(word, _)| word.into()));
        used.push(ANOTHER.into());
        let is_used = |key: &str| used.iter().any(|one| one.starts_with(key));
        file.entries.retain(|e| !e.exact && is_used(&e.key));
        let facts = |e: &st::CountryFileEntry| Facts {
            country: e.dxcc_entity.name.clone(),
            continent: e.continent.unwrap_or(e.dxcc_entity.continent),
            cq_zone: e.cq_zone.unwrap_or(e.dxcc_entity.cq_zone),
            itu_zone: e.itu_zone.unwrap_or(e.dxcc_entity.itu_zone),
            middle: (
                e.latitude_deg.unwrap_or(e.dxcc_entity.latitude_deg),
                e.longitude_deg.unwrap_or(e.dxcc_entity.longitude_deg),
            ),
        };
        let by_prefix = file.entries.iter().map(|e| (e.key.clone(), facts(e)));
        let mut world = World {
            by_prefix: by_prefix.collect(),
            countries: Vec::new(),
            country_file: Arc::new(file.clone().to()),
        };
        for entity in &file.dxcc_entities {
            let start = starts(entity);
            // Those of a standard callsign.
            let is_standard = (2..=3).contains(&start.len()) && !start.contains('/');
            let found = world.find(&format!("{start}AB"));
            if is_standard && found.is_some_and(|facts| facts.country == entity.name) {
                world.countries.push((entity.name.clone(), start));
            }
        }
        for (callsign, _, country) in SHACKS {
            let found = &world.facts(callsign).country;
            assert_eq!(found, country, "inconclusive: {callsign}");
        }
        world
    })
}

impl World {
    /// The entry with the longest beginning of the callsign.
    fn find(&self, callsign: &str) -> Option<&Facts> {
        let mut beginnings = (1..=callsign.len()).rev().map(|n| &callsign[..n]);
        beginnings.find_map(|beginning| self.by_prefix.get(beginning))
    }

    fn facts(&self, callsign: &str) -> &Facts {
        let found = self.find(callsign);
        found.unwrap_or_else(|| panic!("inconclusive: {callsign} is of no country"))
    }
}

/// The middle of a grid locator of four or six characters, in degrees north and east.
fn middle_of(grid: &str) -> (f64, f64) {
    let at = |n: usize, first: u8| f64::from(grid.as_bytes()[n] - first);
    let mut east = at(0, b'A') * 20.0 + at(2, b'0') * 2.0 - 180.0;
    let mut north = at(1, b'A') * 10.0 + at(3, b'0') - 90.0;
    if grid.len() == 6 {
        east += (at(4, b'A') + 0.5) / 12.0;
        north += (at(5, b'A') + 0.5) / 24.0;
    } else {
        east += 1.0;
        north += 0.5;
    }
    (north, east)
}

/// The distance on a sphere, which is within 0.6 % of that on the Earth.
fn km_between(one: (f64, f64), other: (f64, f64)) -> f64 {
    const RADIUS_KM: f64 = 6371.0;
    let [north, east, other_north, other_east] =
        [one.0, one.1, other.0, other.1].map(f64::to_radians);
    let half = |angle: f64| (angle / 2.0).sin().powi(2);
    let a = half(other_north - north) + north.cos() * other_north.cos() * half(other_east - east);
    2.0 * RADIUS_KM * a.sqrt().min(1.0).asin()
}

/// By more than this one station is farther than another by every way to calculate it.
const FARTHER_BY_KM: f64 = 250.0;

// ---------------------------------------------------------------------------------------------
// A picture.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Says {
    /// With its word, and with the grid locator or not.
    Cq(Option<&'static str>, bool),
    /// To the shack: GRID stands for the grid locator.
    ToShack(&'static str),
    ToAnother(&'static str),
    /// To another station, with this US state.
    State(&'static str),
}

const GRID: &str = "grid";
const TAILS: [&str; 6] = [GRID, "-10", "R-10", "RRR", "RR73", "73"];
/// To whom a message goes that goes to another station.
const ANOTHER: &str = "W1AW";
const STATES: [&str; 4] = ["MA", "NY", "CA", "TX"];
const GRIDS: [&str; 8] = [
    "JN47", "JN36", "FN42", "PM95", "QF22", "GG66", "KG33", "BL11",
];

/// The QSO with a station in the shack log.
#[derive(Debug, Clone, PartialEq)]
struct Logged {
    band: &'static str,
    /// In the mode of the picture; else in the other one.
    this_mode: bool,
    /// Half an hour before the picture; else the day before.
    today: bool,
    confirmed: bool,
    grid: Option<&'static str>,
    state: Option<&'static str>,
    /// With the id of the selected contest, which was selected an hour before the picture.
    contest: bool,
}

/// What the shack has done with a station in this run.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Past {
    Nothing,
    /// He was given up a period ago.
    RetryPause,
    LoggedLast,
    /// He called the shack two periods ago and has no answer.
    Called,
}

#[derive(Debug, Clone, PartialEq)]
struct Station {
    callsign: String,
    grid: &'static str,
    snr_db: i32,
    /// Each with its place among the messages of the period.
    says: Vec<(Says, u64)>,
    logged: Option<Logged>,
    /// A QSO with him comes into the log after the list of the period.
    logged_after: bool,
    ignored: bool,
    wanted: bool,
    past: Past,
}

/// A station that called the shack and waits.
struct Caller<'a> {
    station: &'a Station,
    /// Of the message he waits with.
    grid: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
enum Filter {
    OnlyDx,
    OnlyContinent(Continent),
    MinimumSnr(i64),
    SkipWorkedOff,
    SignoffIsNoCq,
    OnlyBand(&'static str),
    OnlyCountry(String),
    NotPrefix(String),
    OnlyState(&'static str),
    NotState(&'static str),
    OnlyWord(&'static str),
    NotWord(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Selection {
    /// By its place among the shipped ones.
    Strategy(usize),
    Contest(usize),
}

#[derive(Debug, Clone, PartialEq)]
struct Picture {
    shack: usize,
    /// The operator's setting in place of the continent of the callsign.
    continent: Option<Continent>,
    ft4: bool,
    band: Option<&'static str>,
    selection: Selection,
    filters: Vec<Filter>,
    /// The classes of the selection's colours switched the other way, by their places.
    switched: Vec<usize>,
    /// The class put first.
    first_class: Option<usize>,
    /// The CQ words the shack accepts.
    cq_words: Vec<&'static str>,
    stations: Vec<Station>,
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
    fn below(&mut self, n: usize) -> usize {
        (self.roll() % n as u64) as usize
    }
    fn percent(&mut self, n: usize) -> bool {
        self.below(100) < n
    }
    fn of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())].clone()
    }
    fn word(&mut self) -> &'static str {
        self.of(&WORDS).0
    }
}

const CONTINENTS: [Continent; 7] = [
    Continent::Af,
    Continent::An,
    Continent::As,
    Continent::Eu,
    Continent::Na,
    Continent::Oc,
    Continent::Sa,
];

/// The bands of the shipped contests and three of the operator's, for a text that lives on.
fn bands_of(contest: &st::Contest) -> Vec<&'static str> {
    const BANDS: [&str; 12] = [
        "160m", "80m", "40m", "20m", "15m", "10m", "6m", "4m", "2m", "70cm", "23cm", "3cm",
    ];
    let has = |band: &&str| contest.bands.iter().any(|b| b == band);
    BANDS.into_iter().filter(has).collect()
}

fn invent(number: u64) -> Picture {
    let dice = &mut Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let contests = st::contest_table();
    let shack = (number / OF_ONE_SHACK) as usize % SHACKS.len();
    let is_contest = dice.percent(35);
    let (selection, band) = if is_contest {
        let contest = dice.below(contests.len());
        let bands = bands_of(&contests[contest]);
        let band = if dice.percent(90) {
            dice.of(&bands)
        } else {
            "30m"
        };
        (Selection::Contest(contest), band)
    } else {
        let strategies = st::builtin_operating_strategies().len();
        let strategy = Selection::Strategy(dice.below(strategies));
        (strategy, dice.of(&["20m", "40m", "15m"]))
    };
    let band = (!dice.percent(2)).then_some(band);
    let mut picture = Picture {
        shack,
        continent: dice.percent(12).then(|| dice.of(&CONTINENTS)),
        ft4: dice.percent(25),
        band,
        selection,
        filters: Vec::new(),
        switched: (0..16).filter(|_| dice.percent(8)).collect(),
        first_class: dice.percent(15).then(|| dice.below(15)),
        cq_words: (0..2).filter(|_| dice.percent(12)).map(|_| "").collect(),
        stations: Vec::new(),
    };
    for word in &mut picture.cq_words {
        *word = dice.word();
    }
    for _ in 0..1 + dice.below(7) {
        let station = invent_station(dice, &picture);
        let mut others = picture.stations.iter();
        if others.all(|other| other.callsign != station.callsign) {
            picture.stations.push(station);
        }
    }
    invent_filters(dice, &mut picture);
    picture
}

fn invent_station(dice: &mut Dice, picture: &Picture) -> Station {
    let (own_callsign, _, own_country) = SHACKS[picture.shack];
    let countries = &world().countries;
    let country = match dice.below(100) {
        0..18 => own_country,
        18..40 => "United States",
        _ => dice.of(countries).0.leak_from(countries),
    };
    let start = countries.iter().find(|(name, _)| name == country);
    let start = &start.expect("inconclusive: a country with callsigns").1;
    let mut letter = || char::from(b'A' + dice.below(26) as u8);
    let mut callsign = format!("{start}{}{}", letter(), letter());
    let is_own = dice.percent(3);
    if is_own {
        callsign = own_callsign.into();
    }
    let is_us = US.contains(&country) && !is_own;
    let state = is_us.then(|| dice.of(&STATES));
    let grid = dice.of(&GRIDS);

    let says = match dice.below(100) {
        0..12 if !is_own => Says::ToShack(dice.of(&TAILS)),
        0..35 => Says::ToAnother(dice.of(&TAILS)),
        _ => {
            let word = dice.percent(65).then(|| dice.word());
            Says::Cq(word, dice.percent(75))
        }
    };
    let mut says = vec![(says, dice.roll())];
    if let Some(state) = state.filter(|_| dice.percent(50)) {
        says.push((Says::State(state), dice.roll()));
    }

    let logged = (!is_own && dice.percent(30)).then(|| Logged {
        band: match picture.band {
            Some(band) if dice.percent(65) => band,
            _ => "80m",
        },
        this_mode: dice.percent(80),
        today: dice.percent(50),
        confirmed: dice.percent(50),
        grid: match dice.below(3) {
            0 => None,
            1 => Some(grid),
            _ => Some(dice.of(&GRIDS)),
        },
        state: is_us.then(|| dice.of(&STATES)),
        contest: matches!(picture.selection, Selection::Contest(_)) && dice.percent(70),
    });
    let has_logged_last = picture.stations.iter().any(|s| s.past == Past::LoggedLast);
    let past = match dice.below(100) {
        _ if is_own => Past::Nothing,
        0..5 => Past::RetryPause,
        5..9 if !has_logged_last && picture.band.is_some() => Past::LoggedLast,
        9..16 => Past::Called,
        _ => Past::Nothing,
    };
    Station {
        callsign,
        grid,
        snr_db: dice.below(40) as i32 - 24,
        says,
        logged_after: logged.is_none() && !is_own && dice.percent(10),
        logged,
        ignored: !is_own && dice.percent(5),
        wanted: !is_own && dice.percent(8),
        past,
    }
}

fn invent_filters(dice: &mut Dice, picture: &mut Picture) {
    let mut filters = Vec::new();
    let someone = dice.of(&picture.stations).callsign;
    if matches!(picture.selection, Selection::Strategy(_)) {
        match dice.below(100) {
            0..10 => filters.push(Filter::OnlyDx),
            10..18 => filters.push(Filter::OnlyContinent(dice.of(&CONTINENTS))),
            _ => {}
        }
        if dice.percent(30) {
            filters.push(Filter::MinimumSnr(dice.below(30) as i64 - 24));
        }
        if dice.percent(20) {
            filters.push(Filter::SkipWorkedOff);
        }
        if dice.percent(15) {
            filters.push(Filter::SignoffIsNoCq);
        }
    }
    if dice.percent(6) {
        filters.push(Filter::OnlyBand(match picture.band {
            Some(band) if dice.percent(50) => band,
            _ => "17m",
        }));
    }
    match dice.below(100) {
        0..5 => filters.push(Filter::OnlyCountry(world().facts(&someone).country.clone())),
        5..12 => filters.push(Filter::NotPrefix(someone[..2].into())),
        _ => {}
    }
    match dice.below(100) {
        0..10 => filters.push(Filter::OnlyState(dice.of(&STATES))),
        10..18 => filters.push(Filter::NotState(dice.of(&STATES))),
        _ => {}
    }
    match dice.below(100) {
        0..6 => filters.push(Filter::OnlyWord(dice.word())),
        6..18 => filters.push(Filter::NotWord(dice.word())),
        _ => {}
    }
    picture.filters = filters;
}

/// The name that lives as long as the list it is of.
trait LeakFrom {
    fn leak_from(self, all: &'static [(String, String)]) -> &'static str;
}

impl LeakFrom for String {
    fn leak_from(self, all: &'static [(String, String)]) -> &'static str {
        let found = all.iter().find(|(name, _)| *name == self);
        &found.expect("a country of the list").0
    }
}

// ---------------------------------------------------------------------------------------------
// What the words of a picture say.

impl Picture {
    fn own_callsign(&self) -> &'static str {
        SHACKS[self.shack].0
    }

    fn own_continent(&self) -> Continent {
        let of_callsign = || world().facts(self.own_callsign()).continent;
        self.continent.unwrap_or_else(of_callsign)
    }

    fn contest(&self) -> Option<st::Contest> {
        match self.selection {
            Selection::Contest(at) => Some(st::contest_table().swap_remove(at)),
            Selection::Strategy(_) => None,
        }
    }

    /// The keys and the colours of the selection. Without `word_lists` it has no list of CQ words.
    fn keys_and_colours(&self, word_lists: bool) -> (st::RankingKeys, Vec<st::HighlightEntry>) {
        let (mut keys, mut colours) = match self.selection {
            Selection::Strategy(at) => {
                let strategy = st::builtin_operating_strategies().swap_remove(at);
                (strategy.ranking_keys, strategy.highlights)
            }
            Selection::Contest(at) => {
                let contest = st::contest_table().swap_remove(at);
                (contest.ranking_keys, contest.highlights)
            }
        };
        let entry = |kind, value: &str| st::DXCCEntityEntry {
            kind,
            value: value.into(),
            bands: None,
        };
        for filter in &self.filters {
            match filter {
                Filter::OnlyDx => keys.region = Some(RegionKind::Dx),
                Filter::OnlyContinent(continent) => {
                    keys.region = Some(RegionKind::Selected);
                    keys.region_continents = vec![*continent];
                }
                Filter::MinimumSnr(db) => keys.minimum_snr_db = Some(*db),
                Filter::SkipWorkedOff => keys.skip_worked = Some(false),
                Filter::SignoffIsNoCq => keys.treat73_as_cq = Some(false),
                Filter::OnlyBand(band) => {
                    let bands = vec![(*band).into()];
                    keys.bands = Some(st::OperatingStrategyBands { bands });
                }
                Filter::OnlyCountry(name) => {
                    let entry = entry(st::DXCCEntityEntryKind::DxccEntity, name);
                    keys.dxcc_entities.included.push(entry);
                }
                Filter::NotPrefix(prefix) => {
                    let entry = entry(st::DXCCEntityEntryKind::Prefix, prefix);
                    keys.dxcc_entities.excluded.push(entry);
                }
                Filter::OnlyState(state) => keys.states.included.push((*state).into()),
                Filter::NotState(state) => keys.states.excluded.push((*state).into()),
                Filter::OnlyWord(word) => keys.cq_directives.included.push((*word).into()),
                Filter::NotWord(word) => keys.cq_directives.excluded.push((*word).into()),
            }
        }
        if !word_lists {
            keys.cq_directives.included.clear();
            keys.cq_directives.excluded.clear();
        }
        for at in &self.switched {
            if let Some(colour) = colours.get_mut(*at) {
                colour.on = !colour.on;
            }
        }
        if let Some(at) = self.first_class {
            let first = colours.remove(at);
            colours.insert(0, first);
        }
        (keys, colours)
    }

    /// Whether the word of a CQ names somebody else than the shack.
    fn names_somebody_else(&self, word: &str, sender: &Station) -> bool {
        let names = WORDS.iter().find(|(w, _)| *w == word);
        match names.expect("a word of the table").1 {
            Names::Continent(continent) => continent != self.own_continent(),
            Names::Dx => world().facts(&sender.callsign).continent == self.own_continent(),
            Names::Countries(countries) => !countries.contains(&SHACKS[self.shack].2),
            Names::Contest => true,
            Names::Nobody => false,
        }
    }

    /// Whether the shack or the selection accepts a word, whomever it names.
    fn accepts(&self, word: &str) -> bool {
        let of_contest = self.contest().is_some_and(|c| has(&c.cq_words, word));
        let (keys, _) = self.keys_and_colours(true);
        self.cq_words.contains(&word) || of_contest || has(&keys.cq_directives.included, word)
    }

    /// The US state of a station: that sent in the period counts before that in the log.
    fn state_of(&self, station: &Station) -> Option<&'static str> {
        if !US.contains(&world().facts(&station.callsign).country.as_str()) {
            return None;
        }
        let sent = station.says.iter().find_map(|(says, _)| match says {
            Says::State(state) => Some(*state),
            _ => None,
        });
        sent.or_else(|| station.logged.as_ref()?.state)
    }

    /// The stations that called the shack and wait: the last message of each that is no CQ is to the
    /// shack and no 73. Each with the grid locator of that message.
    fn callers(&self) -> Vec<Caller<'_>> {
        let waits_with = |station: &Station| {
            let not_cq = |says: &&(Says, u64)| !matches!(says.0, Says::Cq(..));
            let last = station.says.iter().filter(not_cq).max_by_key(|s| s.1);
            match last {
                None if station.past == Past::Called => Some(GRID),
                Some((Says::ToShack(tail), _)) if *tail != "73" => Some(*tail),
                _ => None,
            }
        };
        let stations = self.stations.iter().filter(|station| !station.ignored);
        let callers = stations.filter_map(|station| {
            let tail = waits_with(station)?;
            let grid = (tail == GRID).then_some(station.grid);
            Some(Caller { station, grid })
        });
        callers.collect()
    }

    /// What puts the one caller before the other, by the words of the picture alone; None where they
    /// do not tell it: the limits of the steps in which a strategy takes the SNR, and the points of a
    /// contest for two different places.
    fn goes_first(&self, one: &Caller, other: &Caller) -> Option<&'static str> {
        use st::QSOValueCriterion::{Cq, Distance, MostWanted, Snr, SnrBucket};
        if one.station.wanted != other.station.wanted {
            return one.station.wanted.then_some("a wanted caller goes first");
        }
        let is_stronger = one.station.snr_db > other.station.snr_db;
        let country = |caller: &Caller| &world().facts(&caller.station.callsign).country;
        let is_same_place = match (one.grid, other.grid) {
            (Some(one), Some(other)) => one == other,
            (None, None) => country(one) == country(other),
            _ => false,
        };
        if let Some(contest) = self.contest() {
            // A QSO on another band counts for nothing in it ('CL-063-09').
            if self.band.is_none_or(|band| !has(&contest.bands, band)) {
                return is_stronger.then_some("off the bands of the contest the stronger");
            }
            let is_new = |caller: &Caller| self.is_new_multiplier(caller.station, caller.grid);
            let is_duplicate =
                |caller: &Caller| self.is_duplicate(&contest, caller.station, caller.grid);
            if is_new(one) != is_new(other) {
                return is_new(one).then_some("a new Multiplier goes first");
            }
            let same_points = is_same_place
                && country(one) == country(other)
                && !is_duplicate(one)
                && !is_duplicate(other);
            return (same_points && is_stronger).then_some("of the same points the stronger");
        }
        let own = middle_of(SHACKS[self.shack].1);
        let km = |caller: &Caller| {
            let middle = world().facts(&caller.station.callsign).middle;
            km_between(own, caller.grid.map_or(middle, middle_of))
        };
        let is_farther = km(one) > km(other) + FARTHER_BY_KM;
        let (keys, _) = self.keys_and_colours(true);
        match keys.order.as_slice() {
            // No caller calls CQ.
            [Cq, Distance, Snr] => is_farther
                .then_some("the farther goes first")
                .or((is_same_place && is_stronger).then_some("at the same distance the stronger")),
            // No Most Wanted list is in use.
            [MostWanted, Snr] => is_stronger.then_some("the stronger goes first"),
            [SnrBucket, Distance] => (is_farther && one.station.snr_db >= other.station.snr_db)
                .then_some("the farther goes first, who is not weaker"),
            order => panic!("inconclusive: no shipped strategy had the order {order:?}"),
        }
    }

    /// Off which bands of the selection the shack is.
    fn off_the_bands(&self) -> Option<&'static str> {
        let (keys, _) = self.keys_and_colours(true);
        let is_off = |bands: &[String]| self.band.is_none_or(|band| !has(bands, band));
        if keys.bands.as_ref().is_some_and(|b| is_off(&b.bands)) {
            return Some("off the bands of the filter");
        }
        let contest = self.contest();
        let is_off_contest = contest.is_some_and(|c| is_off(&c.bands));
        is_off_contest.then_some("off the bands of the contest")
    }

    /// What the picture leaves the CQ of a station out for, beside its word.
    fn left_out_for(&self, station: &Station) -> Option<&'static str> {
        let (keys, _) = self.keys_and_colours(true);
        let contest = self.contest();
        if station.callsign == self.own_callsign() {
            return Some("the own CQ");
        }
        if station.ignored {
            return Some("ignored");
        }
        if let Some(why) = self.off_the_bands() {
            return Some(why);
        }
        let minimum = keys.minimum_snr_db;
        if minimum.is_some_and(|minimum| i64::from(station.snr_db) < minimum) {
            return Some("too weak");
        }
        if station.past == Past::RetryPause {
            return Some("in his retry pause");
        }
        if station.past == Past::LoggedLast {
            return Some("logged last");
        }
        if station.goes_before() {
            return None;
        }
        let logged = station.logged.as_ref();
        let is_worked = match &contest {
            Some(contest) => self.is_duplicate(contest, station, self.cq_grid(station)),
            None => {
                let today_alone = is_today_alone(&keys);
                let is_here = |l: &Logged| Some(l.band) == self.band && l.this_mode;
                let counts = |l: &&Logged| is_here(l) && (l.today || !today_alone);
                keys.skip_worked == Some(true) && logged.filter(counts).is_some()
            }
        };
        if is_worked {
            return Some("worked");
        }
        let facts = world().facts(&station.callsign);
        let is_in_region = match keys.region {
            Some(RegionKind::Dx) => facts.continent != self.own_continent(),
            Some(RegionKind::Selected) => keys.region_continents.contains(&facts.continent),
            _ => true,
        };
        if !is_in_region {
            return Some("out of the region");
        }
        if contest.is_none() && self.brings_nothing_new(&keys, station) {
            return Some("nothing new, which the strategy asks for");
        }
        let state = self.state_of(station);
        let of_filter = self.filters.iter().find_map(|filter| match filter {
            Filter::OnlyCountry(name) if *name != facts.country => Some("not of the country"),
            Filter::NotPrefix(prefix) if station.callsign.starts_with(prefix) => {
                Some("of the excluded prefix")
            }
            Filter::OnlyState(only) if state != Some(only) => Some("not of the US state"),
            Filter::NotState(not) if state == Some(not) => Some("of the excluded US state"),
            _ => None,
        });
        of_filter
    }

    /// Whether the strategy asks for a new country or callsign and this station is none.
    fn brings_nothing_new(&self, keys: &st::RankingKeys, of: &Station) -> bool {
        use st::{WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing};
        let today_alone = is_today_alone(keys);
        let confirmed_alone = keys.worked_before_basis == Some(WorkedBeforeBasis::NotConfirmed);
        let is_ever = keys.worked_before_scope == Some(WorkedBeforeScope::Ever);
        let any_mode = keys.worked_before_scope != Some(WorkedBeforeScope::BandOperatingMode);
        // On an unknown band nothing is known to be new.
        let is_band_known = is_ever || self.band.is_some();
        let is_new = |thing: &WorkedBeforeThing| {
            let country = |station: &Station| &world().facts(&station.callsign).country;
            let is_same = |station: &&Station| match thing {
                WorkedBeforeThing::CallsignKey => station.callsign == of.callsign,
                WorkedBeforeThing::Dxcc => country(station) == country(of),
                other => panic!("inconclusive: no shipped strategy asked for a new {other:?}"),
            };
            let counts = |l: &Logged| {
                (is_ever || (Some(l.band) == self.band && (any_mode || l.this_mode)))
                    && (l.today || !today_alone)
                    && (l.confirmed || !confirmed_alone)
            };
            let mut same = self.stations.iter().filter(is_same);
            is_band_known && !same.any(|s| s.logged.as_ref().is_some_and(counts))
        };
        let things = &keys.worked_before_thing;
        !things.is_empty() && !things.iter().any(is_new)
    }

    fn cq_grid(&self, station: &Station) -> Option<&'static str> {
        let has_grid = |says: &(Says, u64)| matches!(says.0, Says::Cq(_, true));
        station.says.iter().any(has_grid).then_some(station.grid)
    }

    /// The QSO with a station that the contest counts.
    fn counted<'a>(&self, contest: &st::Contest, station: &'a Station) -> Option<&'a Logged> {
        let counts = |l: &&Logged| l.contest && l.today && has(&contest.bands, l.band);
        station.logged.as_ref().filter(counts)
    }

    fn is_duplicate(&self, contest: &st::Contest, of: &Station, grid: Option<&str>) -> bool {
        let Some(counted) = self.counted(contest, of) else {
            return false;
        };
        let is_on_band = Some(counted.band) == self.band;
        match contest.duplicate_qso_rule {
            DuplicateQSORule::PerCallsign => true,
            DuplicateQSORule::PerBand | DuplicateQSORule::PerBandClassMode => is_on_band,
            DuplicateQSORule::PerBandGrid => {
                let same = grid.zip(counted.grid).is_none_or(|(a, b)| a == b);
                is_on_band && same
            }
        }
    }

    /// Whether a QSO with a station of this grid square is a new Multiplier.
    fn is_new_multiplier(&self, of: &Station, grid: Option<&str>) -> bool {
        let (Some(contest), Some(grid)) = (self.contest(), grid) else {
            return false;
        };
        let length = match contest.multiplier_rule {
            MultiplierRule::NoMultiplier => return false,
            MultiplierRule::FieldPerBand => 2,
            MultiplierRule::GridPerBand => 4,
        };
        let mut counted = self.stations.iter();
        let is_counted = counted.any(|station| {
            self.counted(&contest, station).is_some_and(|l| {
                let same = l.grid.is_some_and(|g| g[..length] == grid[..length]);
                Some(l.band) == self.band && same
            })
        });
        !is_counted && !self.is_duplicate(&contest, of, Some(grid))
    }

    /// The colour of a row with a rank that neither goes to the shack nor names it: that of the first
    /// class that is on and applies. `after`: once the QSOs after the list are in the log.
    fn colour(&self, of: &Station, grid: Option<&str>, after: bool) -> Option<String> {
        struct Worked {
            callsign: String,
            facts: &'static Facts,
            band: &'static str,
            grid: Option<&'static str>,
        }
        let mut worked = Vec::new();
        for station in &self.stations {
            let mut add = |band, grid| {
                worked.push(Worked {
                    callsign: station.callsign.clone(),
                    facts: world().facts(&station.callsign),
                    band,
                    grid,
                })
            };
            if let Some(logged) = &station.logged {
                add(logged.band, logged.grid);
            }
            if after && station.logged_after {
                add(self.band.unwrap_or("80m"), Some(station.grid));
            }
        }
        let facts = world().facts(&of.callsign);
        let is_new = |is_same: &dyn Fn(&Worked) -> bool, on_band: bool| {
            let counts = |w: &&Worked| !on_band || Some(w.band) == self.band;
            let is_known = !on_band || self.band.is_some();
            is_known && !worked.iter().filter(counts).any(is_same)
        };
        let continent = |w: &Worked| w.facts.continent == facts.continent;
        let cq_zone = |w: &Worked| w.facts.cq_zone == facts.cq_zone;
        let itu_zone = |w: &Worked| w.facts.itu_zone == facts.itu_zone;
        let country = |w: &Worked| w.facts.country == facts.country;
        let callsign = |w: &Worked| w.callsign == of.callsign;
        // A QSO with him in an unknown square can have been in this one.
        let square = |w: &Worked| w.grid == grid;
        let is_square_known =
            grid.is_some() && !worked.iter().any(|w| callsign(w) && w.grid.is_none());
        let applies = |class: HighlightClass| {
            use HighlightClass::*;
            match class {
                ToOwnCallsign | NamesOwnCallsign => false,
                NotWorkedBeforeContinent => is_new(&continent, false),
                NotWorkedBeforeContinentBand => is_new(&continent, true),
                NotWorkedBeforeCQZone => is_new(&cq_zone, false),
                NotWorkedBeforeCQZoneBand => is_new(&cq_zone, true),
                NotWorkedBeforeItuZone => is_new(&itu_zone, false),
                NotWorkedBeforeItuZoneBand => is_new(&itu_zone, true),
                NotWorkedBeforeDXCCEntity => is_new(&country, false),
                NotWorkedBeforeDXCCEntityBand => is_new(&country, true),
                NotWorkedBeforeGrid => is_square_known && is_new(&square, false),
                NotWorkedBeforeGridBand => is_square_known && is_new(&square, true),
                NotWorkedBeforeCallsign => is_new(&callsign, false),
                NotWorkedBeforeCallsignBand => is_new(&callsign, true),
                Cq => true,
                NewMultiplier => self.is_new_multiplier(of, grid),
            }
        };
        let (_, colours) = self.keys_and_colours(true);
        let mut colours = colours.into_iter();
        let first = colours.find(|entry| entry.on && applies(entry.highlight_class));
        first.map(|entry| entry.background)
    }
}

impl Station {
    /// Whether it is wanted and so goes before the candidates and their filters ('CL-124-02').
    fn goes_before(&self) -> bool {
        self.wanted && !matches!(self.past, Past::LoggedLast | Past::RetryPause)
    }
}

/// Whether only the QSOs of today count as worked.
fn is_today_alone(keys: &st::RankingKeys) -> bool {
    let since = keys.worked_since.as_ref();
    since.is_some_and(|since| since.kind == WindowKind::Today)
}

fn has(all: &[String], one: &str) -> bool {
    all.iter().any(|each| each == one)
}

// ---------------------------------------------------------------------------------------------
// A picture ranked.

/// A row as Band Activity shows it ('periodsOf' in crates/ui/page/lists.mjs): its rank, its grey and
/// the reason are those of the last RankedList, its colour that of the RankedMessage last given by
/// itself.
#[derive(Debug, Clone)]
struct Row {
    station: usize,
    says: Says,
    text: String,
    rank: Option<u32>,
    grey: bool,
    why: Option<String>,
    colour: Option<String>,
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rank = match self.rank {
            Some(rank) => format!("rank {rank}"),
            None => "no rank".into(),
        };
        let grey = if self.grey { "pale" } else { "not pale" };
        let colour = self.colour.as_deref().unwrap_or("no colour");
        let why = self.why.as_deref().unwrap_or("none");
        write!(
            f,
            "\"{}\" has {rank}, is {grey}, has {colour}; reason: {why}",
            self.text
        )
    }
}

struct RankedPicture {
    b: rb::Bench,
    /// Those of two periods ago.
    before: Vec<bp::DecodedMessage>,
    messages: Vec<bp::DecodedMessage>,
    /// Of each message, by its number, its station and what it says.
    said: Vec<(usize, Says)>,
}

impl RankedPicture {
    /// The picture to the end of its period. Without `words` no CQ has a word and the selection no
    /// list of them.
    fn of(picture: &Picture, words: bool) -> Self {
        let (callsign, grid_locator, _) = SHACKS[picture.shack];
        let (ranking_keys, highlights) = picture.keys_and_colours(words);
        let mut contests = st::contest_table();
        let mut strategies = st::builtin_operating_strategies();
        let strategy = match picture.selection {
            Selection::Strategy(at) => at,
            Selection::Contest(_) => 0,
        };
        match picture.selection {
            Selection::Strategy(at) => {
                strategies[at].ranking_keys = ranking_keys;
                strategies[at].highlights = highlights;
            }
            Selection::Contest(at) => {
                contests[at].ranking_keys = ranking_keys;
                contests[at].highlights = highlights;
            }
        }
        let contest = picture.contest();
        let activity = contest
            .as_ref()
            .map_or(Activity::None, |c| c.contest_special_activity);
        let mode = if picture.ft4 {
            OperatingMode::Ft4
        } else {
            OperatingMode::Ft8
        };
        let with = |past| {
            let all = picture.stations.iter();
            all.filter(move |station| station.past == past)
        };
        let logged_last = with(Past::LoggedLast).next();
        let logged_last = logged_last.map(|station| rk::shack_log::StationLoggedLast {
            callsign: station.callsign.clone(),
            band: picture.band.expect("a band").into(),
            operating_mode: mode,
            grid_locator: None,
        });
        let mut callsigns = picture.stations.iter().map(|s| s.callsign.as_str());
        let uncallable = callsigns.find(|other| !callsign_callable(activity, callsign, other));
        assert_eq!(
            uncallable, None,
            "inconclusive: a callsign that cannot be called"
        );
        let selected_strategy = strategies[strategy].clone();
        let wanted = picture.stations.iter().filter(|s| s.wanted);
        let settings = rb::SettingsState {
            callsign: callsign.into(),
            grid_locator: grid_locator.into(),
            cq_words: picture.cq_words.iter().map(|w| w.to_string()).collect(),
            operating_strategies: strategies.to(),
            selected_contest: contest.as_ref().map(|c| c.id.clone()),
            contests: contests.to(),
            contest_selected_at: SELECTED_AT.into(),
            country_file_in_use: rb::Shared::of(world().country_file.clone()),
            wanted: wanted.map(wanted_entry).collect(),
            worked: Vec::new(),
            most_wanted: None,
            continent: picture.continent.to(),
            miles: false,
        };
        let station = rb::StationState {
            auto: false,
            other: None,
            left: None,
            waiting: Vec::new(),
            logged_last,
            activity: activity.to(),
            uncallable: None,
            mode,
            selected_strategy: selected_strategy.to(),
            band: picture.band.map(String::from),
        };
        let contest_id = contest.as_ref().map(contest_id);
        let logged = picture.stations.iter().filter_map(|station| {
            let logged = station.logged.as_ref()?;
            let (date, time) = if logged.today {
                (TODAY, "113000")
            } else {
                (YESTERDAY, "120000")
            };
            let mut record = rb::rec(&station.callsign, Some(logged.band), date, time);
            if logged.this_mode == picture.ft4 {
                record = record.ft4();
            }
            if logged.confirmed {
                record = record.confirmed();
            }
            record.gridsquare = logged.grid.map(String::from);
            record.state = logged.state.map(String::from);
            record.contest_id = contest_id.clone().filter(|_| logged.contest);
            Some(record)
        });
        let mut b = rb::Bench::of(settings, station, logged.collect(), true);
        for station in picture.stations.iter().filter(|s| s.ignored) {
            let ignore = IgnoreCommand {
                ignore_entry: station.callsign.clone(),
                ignore: true,
            };
            let taken = b.ranking.ignore_command(ignore);
            taken.expect("inconclusive: an entry of the ignore list");
        }
        // The period in which one was given up and another called.
        b.period_start = T0 - 2 * rb::PERIOD_MS;
        let mut before = Vec::new();
        let mut said = Vec::new();
        for (at, station) in picture.stations.iter().enumerate() {
            if station.past != Past::Called {
                continue;
            }
            let mut call = message(picture, station, Says::ToShack(GRID), words);
            call.message_number = before.len() as u32;
            call.period_start_ms = b.period_start;
            b.give(call.clone().to());
            before.push(call);
            said.push((at, Says::ToShack(GRID)));
        }
        b.end_period();
        for station in with(Past::RetryPause) {
            let other = Some(station.callsign.clone());
            b.station(StationAttribute::OtherCallsign, |s| s.other = other);
            b.station(StationAttribute::OtherCallsign, |s| s.other = None);
        }

        b.period_start = T0;
        let mut now = Vec::new();
        for (at, station) in picture.stations.iter().enumerate() {
            now.extend(station.says.iter().map(|(says, place)| (*place, at, *says)));
        }
        now.sort_by_key(|(place, ..)| *place);
        said.extend(now.into_iter().map(|(_, at, says)| (at, says)));
        let mut messages = Vec::new();
        for (number, (at, says)) in said.iter().enumerate().skip(before.len()) {
            let mut message = message(picture, &picture.stations[*at], *says, words);
            message.frequency_hz = 300.0 + 150.0 * number as f64;
            message.message_number = number as u32;
            message.period_start_ms = T0;
            b.give(message.clone().to());
            messages.push(message);
        }
        b.end_period();
        RankedPicture {
            b,
            before,
            messages,
            said,
        }
    }

    /// The QSOs after the list come into the log; whether there is one.
    fn log_after(&mut self, picture: &Picture) -> bool {
        let new: Vec<_> = picture.stations.iter().filter(|s| s.logged_after).collect();
        for station in &new {
            let band = picture.band.unwrap_or("80m");
            let mut record = rb::rec(&station.callsign, Some(band), TODAY, "120000");
            if picture.ft4 {
                record = record.ft4();
            }
            self.b
                .log(|log| log.records.push(record.grid(station.grid)));
        }
        !new.is_empty()
    }

    fn rows(&self) -> Vec<Row> {
        let list = self.b.last_list();
        let out = self.b.out.borrow();
        let row = |own: &rk::RankedMessage| {
            let number = own.decoded_message.message_number;
            let mut by_themselves = out.band_activity_messages.iter();
            let last = by_themselves.rfind(|m| m.decoded_message.message_number == number);
            let (station, says) = self.said[number as usize];
            Row {
                station,
                says,
                text: own.decoded_message.content.clone(),
                rank: own.rank,
                grey: own.grey,
                why: own.why.clone(),
                colour: last.expect("a message given by itself").highlight.clone(),
            }
        };
        list.ranked_messages.iter().map(row).collect()
    }
}

// The time of the picture is T0 of the Bench, 2025-08-12 12:00:00 UTC.
const TODAY: &str = "20250812";
const YESTERDAY: &str = "20250811";
const SELECTED_AT: &str = "2025-08-12T11:00:00Z";

fn contest_id(contest: &st::Contest) -> String {
    let id = contest.adif_contest_id.as_ref();
    id.unwrap_or(&contest.id).clone()
}

/// Wanted since a moment after every QSO that is in the log already.
fn wanted_entry(station: &Station) -> rk::settings::WantedEntry {
    rk::settings::WantedEntry {
        pattern: station.callsign.clone(),
        added_utc_ms: T0,
    }
}

fn message(picture: &Picture, of: &Station, says: Says, words: bool) -> bp::DecodedMessage {
    let tail = |tail| if tail == GRID { of.grid } else { tail };
    let mut message = match says {
        Says::Cq(word, has_grid) => {
            let to = match word.filter(|_| words) {
                Some(word) => format!("CQ {word}"),
                None => "CQ".into(),
            };
            standard(&to, &of.callsign, if has_grid { of.grid } else { "" })
        }
        Says::ToShack(text) => standard(picture.own_callsign(), &of.callsign, tail(text)),
        Says::ToAnother(text) => standard(ANOTHER, &of.callsign, tail(text)),
        Says::State(state) => rtty(ANOTHER, &of.callsign, false, 579, state),
    };
    message.snr_db = of.snr_db;
    message
}

// ---------------------------------------------------------------------------------------------
// A picture judged.

/// What occurred, in words, and how often.
type Occurred = BTreeMap<String, usize>;

struct Play<'a> {
    picture: &'a Picture,
    occurred: Occurred,
}

impl Play<'_> {
    fn saw(&mut self, kind: impl Into<String>) {
        *self.occurred.entry(kind.into()).or_default() += 1;
    }

    fn judge(&mut self) -> Holds {
        self.judge_kinds();
        let mut ranked = RankedPicture::of(self.picture, true);
        let rows = ranked.rows();
        self.judge_rows(&rows, false)?;
        self.judge_words(&rows)?;
        self.judge_callers(&rows)?;
        self.judge_auto(&ranked, &rows)?;
        if ranked.log_after(self.picture) {
            self.saw("a QSO logged after the list");
            self.judge_rows(&ranked.rows(), true)?;
        }
        Ok(())
    }

    /// Rule 1 for the rows; `after` the QSOs after the list have come into the log.
    fn judge_rows(&mut self, rows: &[Row], after: bool) -> Holds {
        let own = self.picture.own_callsign();
        for row in rows {
            let station = &self.picture.stations[row.station];
            let when = if after { " once the QSO is logged" } else { "" };
            let seen = || format!("{row}{when}");
            let is_cq = matches!(row.says, Says::Cq(..));
            let is_explained = row.why.as_ref().is_some_and(|why| !why.is_empty());
            let is_pale = is_cq && row.rank.is_none();
            hold(
                row.grey == is_pale && (is_explained || !is_pale),
                PALE,
                seen,
            )?;
            if is_cq && !after {
                if let Some(why) = self.picture.left_out_for(station) {
                    self.saw(format!("a CQ left out: {why}"));
                    hold(row.rank.is_none(), LEFT_OUT, || {
                        format!("{row}; he is {why}")
                    })?;
                }
            }
            if matches!(row.says, Says::ToShack(_)) || station.callsign == own {
                continue;
            }
            let grid = match row.says {
                Says::Cq(_, true) | Says::ToAnother(GRID) => Some(station.grid),
                _ => None,
            };
            let expected = row
                .rank
                .and_then(|_| self.picture.colour(station, grid, after));
            hold(row.colour == expected, COLOUR, || {
                let expected = expected.as_deref().unwrap_or("none");
                format!("{row}{when}; expected colour: {expected}")
            })?;
            if row.rank.is_some() {
                self.saw(match row.says {
                    Says::Cq(..) => "a CQ with a rank",
                    _ => "a sign-off to another station with a rank",
                });
            }
        }
        Ok(())
    }

    /// Rule 2: each CQ beside the same one in the same picture without words.
    fn judge_words(&mut self, rows: &[Row]) -> Holds {
        let plain = RankedPicture::of(self.picture, false).rows();
        let (keys, _) = self.picture.keys_and_colours(true);
        let lists = keys.cq_directives;
        for row in rows {
            let Says::Cq(word, _) = row.says else {
                continue;
            };
            let station = &self.picture.stations[row.station];
            let is_same = |p: &&Row| p.station == row.station && p.says == row.says;
            let plain = plain.iter().find(is_same).expect("the same CQ");
            let is_left_out = self.picture.left_out_for(station).is_some();
            hold(plain.rank.is_none() == is_left_out, PASSED_OVER, || {
                plain.to_string()
            })?;
            let names_somebody_else =
                word.is_some_and(|word| self.picture.names_somebody_else(word, station));
            let is_accepted = word.is_some_and(|word| self.picture.accepts(word));
            let is_listed = |list: &[String]| word.is_some_and(|word| has(list, word));
            let passes_lists = !is_listed(&lists.excluded)
                && (lists.included.is_empty() || is_listed(&lists.included));
            let is_for_us = is_accepted || !names_somebody_else;
            // A word list is for the candidates; a wanted station has his place before them.
            let passes = is_for_us && (passes_lists || station.goes_before());
            let kind = match (is_accepted, names_somebody_else, passes) {
                (true, true, _) => "a word accepted though it names somebody else",
                (false, true, _) => "a word that names somebody else",
                (_, false, false) => "a CQ that a word list leaves out",
                (_, false, true) => "a CQ for the shack",
            };
            if plain.rank.is_some() {
                self.saw(format!("{kind}, worth a call without its word"));
            }
            let why = || {
                let whom = match word {
                    _ if !is_for_us => "its word names somebody else",
                    _ if !passes => "a word list of the selection leaves it out",
                    _ => "it is for the shack",
                };
                format!("{row}; {whom}; without a word {plain}")
            };
            let has_rank = plain.rank.is_some() && passes;
            hold(row.rank.is_some() == has_rank, WORD, why)?;
            if has_rank {
                hold(row.colour == plain.colour, WORD, why)?;
            }
        }
        Ok(())
    }

    fn judge_callers(&mut self, rows: &[Row]) -> Holds {
        let callers = self.picture.callers();
        let seen = || {
            let rows: Vec<String> = rows.iter().map(Row::to_string).collect();
            let callers = callers.iter().map(|c| c.station.callsign.as_str());
            let callers: Vec<&str> = callers.collect();
            format!(
                "{callers:?} wait, and the rows are\n    {}",
                rows.join("\n    ")
            )
        };
        let to_shack = |row: &&Row| matches!(row.says, Says::ToShack(_)) && row.rank.is_some();
        hold(
            rows.iter().filter(to_shack).count() == callers.len(),
            CALLERS,
            seen,
        )?;
        let mut on_top: Vec<&Caller> = Vec::new();
        for row in rows.iter().take(callers.len()) {
            let is_him =
                |c: &&Caller| c.station.callsign == self.picture.stations[row.station].callsign;
            let caller = callers.iter().find(is_him);
            let caller = caller.filter(|_| to_shack(&row));
            hold(caller.is_some(), CALLERS, seen)?;
            on_top.extend(caller);
        }
        for (place, above) in on_top.iter().enumerate() {
            for below in &on_top[place + 1..] {
                if let Some(why) = self.picture.goes_first(below, above) {
                    return hold(false, ORDER, || {
                        let (below, above) = (&below.station.callsign, &above.station.callsign);
                        format!("{below} belongs before {above}: {why}; {}", seen())
                    });
                }
                if let Some(why) = self.picture.goes_first(above, below) {
                    self.saw(format!("two wait: {why}"));
                }
            }
        }
        let any = |holds: &dyn Fn(&Station) -> bool| callers.iter().any(|c| holds(c.station));
        for (holds, kind) in [
            (
                any(&|s| s.past == Past::Called),
                "one who called in an earlier period waits",
            ),
            (
                any(&|s| s.past == Past::RetryPause),
                "one in his retry pause waits",
            ),
            (
                any(&|s| s.past == Past::LoggedLast),
                "the station logged last waits",
            ),
            (
                self.picture.stations.iter().any(|s| {
                    let calls = |says: &(Says, u64)| matches!(says.0, Says::ToShack(_));
                    s.ignored && (s.past == Past::Called || s.says.iter().any(calls))
                }),
                "an ignored one calls the shack",
            ),
        ] {
            if holds {
                self.saw(kind);
            }
        }
        Ok(())
    }

    fn judge_auto(&mut self, ranked: &RankedPicture, rows: &[Row]) -> Holds {
        let top = rows.iter().find(|row| row.rank.is_some());
        let is_off = self.picture.off_the_bands().is_some();
        let top = top.filter(|row| !is_off || matches!(row.says, Says::ToShack(_)));
        self.saw(match top {
            Some(_) if is_off => "a caller off the bands, whom Auto calls",
            Some(_) => "a station Auto calls",
            None => "nobody to call",
        });
        let called = called_by_auto(self.picture, ranked);
        let expected: Vec<String> = top.map(|row| row.text.clone()).into_iter().collect();
        hold(called == expected, AUTO, || {
            format!("Auto calls on {called:?}, and the top row with a rank is {expected:?}")
        })
    }
}

thread_local! {
    /// The settings of the QSO, whose start takes long, and the shack they are of.
    static RUNNING: RefCell<Option<(usize, Rc<RealSettings>)>> = const { RefCell::new(None) };
}

/// The messages on which Auto calls a station when it gets the list of the picture.
fn called_by_auto(picture: &Picture, ranked: &RankedPicture) -> Vec<String> {
    let (callsign, grid_locator, _) = SHACKS[picture.shack];
    let running = RUNNING.with_borrow_mut(|running| {
        let start = || (usize::MAX, bench::shack::Bench::new().settings.clone());
        let (shack, settings) = running.get_or_insert_with(start);
        if *shack != picture.shack {
            settings.save(vec![
                st::SettingChange::Callsign(callsign.into()),
                st::SettingChange::GridLocator(grid_locator.into()),
            ]);
            *shack = picture.shack;
        }
        settings.clone()
    });
    let contest = picture.contest();
    let mut b = bench::Bench::on(
        Some(running),
        keys(),
        |s| {
            s.values.activity = match &contest {
                Some(contest) => contest.contest_special_activity,
                None => Activity::None,
            };
            // Field Day needs one.
            s.values.qso_exchange = Some("1A CT".into());
            if picture.ft4 {
                s.values.mode = OperatingMode::Ft4;
            }
        },
        |v| {
            v.contest = contest.clone();
            v.callsign = callsign.into();
            v.grid_locator = grid_locator.into();
        },
        |_| {},
    );
    for call in &ranked.before {
        b.heard_before(call.clone());
    }
    b.list_of_ranking(0, ranked.messages.clone(), ranked.b.last_list());
    let calls = b.asked().into_iter().filter_map(|asked| match asked {
        Asked::Call(text) => Some(text),
        _ => None,
    });
    calls.collect()
}

struct Played {
    broken: Option<Broken>,
    occurred: Occurred,
}

fn played(picture: &Picture) -> Played {
    let mut play = Play {
        picture,
        occurred: Occurred::new(),
    };
    // A panic is one of the Benches, the product or this test; its message has been printed with its
    // place. It counts as a broken rule, so that its picture is seen too.
    let holds = catch_unwind(AssertUnwindSafe(|| play.judge())).unwrap_or_else(|panic| {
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
    }
}

// ---------------------------------------------------------------------------------------------
// The kinds that must occur.

impl Filter {
    fn kind(&self) -> &'static str {
        match self {
            Filter::OnlyDx => "a filter: only DX",
            Filter::OnlyContinent(_) => "a filter: only a continent",
            Filter::MinimumSnr(_) => "a filter: a minimum SNR",
            Filter::SkipWorkedOff => "a filter: worked stations not skipped",
            Filter::SignoffIsNoCq => "a filter: a sign-off is no CQ",
            Filter::OnlyBand(_) => "a filter: only a band",
            Filter::OnlyCountry(_) => "a filter: only a country",
            Filter::NotPrefix(_) => "a filter: not a prefix",
            Filter::OnlyState(_) => "a filter: only a US state",
            Filter::NotState(_) => "a filter: not a US state",
            Filter::OnlyWord(_) => "a filter: only a CQ word",
            Filter::NotWord(_) => "a filter: not a CQ word",
        }
    }
}

fn country_kind(country: &str) -> String {
    format!("a station of {country}")
}

fn word_kind(word: &str) -> String {
    format!("\"CQ {word}\"")
}

fn continent_kind(continent: Continent) -> String {
    format!("the shack in {continent:?}")
}

const ANY_SIGNAL: [&str; 3] = ["a weak signal", "a fair signal", "a strong signal"];

impl Play<'_> {
    fn judge_kinds(&mut self) {
        let picture = self.picture;
        self.saw(continent_kind(picture.own_continent()));
        self.saw(selection_name(picture));
        for filter in &picture.filters {
            self.saw(filter.kind());
        }
        for station in &picture.stations {
            self.saw(country_kind(&world().facts(&station.callsign).country));
            self.saw(
                ANY_SIGNAL[match station.snr_db {
                    ..-15 => 0,
                    -15..0 => 1,
                    _ => 2,
                }],
            );
            if station.logged.is_some() {
                self.saw("a station in the log");
            }
            for (says, place) in &station.says {
                match says {
                    Says::Cq(Some(word), _) => self.saw(word_kind(word)),
                    Says::Cq(None, _) => self.saw("a CQ without a word"),
                    Says::ToShack(tail) => self.saw(format!("a call to the shack: {tail}")),
                    Says::ToAnother(tail) => self.saw(format!("to another station: {tail}")),
                    Says::State(_) => {
                        let is_filtered =
                            |f: &Filter| matches!(f, Filter::OnlyState(_) | Filter::NotState(_));
                        let cq = station.says.iter().find(|(s, _)| matches!(s, Says::Cq(..)));
                        if let (true, Some((_, cq))) = (picture.filters.iter().any(is_filtered), cq)
                        {
                            let order = if place > cq { "after" } else { "before" };
                            self.saw(format!("his US state {order} his CQ, under a filter on it"));
                        }
                    }
                }
            }
        }
    }
}

/// The kinds the issue lists, and the outcomes without which a rule judges nothing.
fn kinds() -> BTreeSet<String> {
    let mut kinds: BTreeSet<String> = CONTINENTS.map(continent_kind).into();
    kinds.extend(world().countries.iter().map(|(name, _)| country_kind(name)));
    kinds.extend(WORDS.map(|(word, _)| word_kind(word)));
    for tail in TAILS {
        kinds.insert(format!("a call to the shack: {tail}"));
        kinds.insert(format!("to another station: {tail}"));
    }
    kinds.extend(
        st::builtin_operating_strategies()
            .into_iter()
            .map(|s| s.name),
    );
    kinds.extend(st::contest_table().into_iter().map(|c| c.name));
    let filters = [
        Filter::OnlyDx,
        Filter::OnlyContinent(Continent::Eu),
        Filter::MinimumSnr(0),
        Filter::SkipWorkedOff,
        Filter::SignoffIsNoCq,
        Filter::OnlyBand(""),
        Filter::OnlyCountry(String::new()),
        Filter::NotPrefix(String::new()),
        Filter::OnlyState(""),
        Filter::NotState(""),
        Filter::OnlyWord(""),
        Filter::NotWord(""),
    ];
    kinds.extend(filters.map(|filter| filter.kind().into()));
    kinds.extend(ANY_SIGNAL.map(String::from));
    let others = [
        "a CQ without a word",
        "a station in the log",
        "his US state before his CQ, under a filter on it",
        "his US state after his CQ, under a filter on it",
        "a QSO logged after the list",
        "a CQ with a rank",
        "a sign-off to another station with a rank",
        "a station Auto calls",
        "a caller off the bands, whom Auto calls",
        "nobody to call",
        "two wait: a wanted caller goes first",
        "two wait: a new Multiplier goes first",
        "two wait: the farther goes first",
        "two wait: the stronger goes first",
        "two wait: the farther goes first, who is not weaker",
        "one who called in an earlier period waits",
        "one in his retry pause waits",
        "the station logged last waits",
        "an ignored one calls the shack",
        "a word that names somebody else, worth a call without its word",
        "a word accepted though it names somebody else, worth a call without its word",
        "a CQ that a word list leaves out, worth a call without its word",
        "a CQ for the shack, worth a call without its word",
    ];
    kinds.extend(others.map(String::from));
    let left_out = [
        "ignored",
        "off the bands of the filter",
        "off the bands of the contest",
        "too weak",
        "in his retry pause",
        "logged last",
        "worked",
        "out of the region",
        "nothing new, which the strategy asks for",
        "not of the country",
        "of the excluded prefix",
        "not of the US state",
        "of the excluded US state",
    ];
    kinds.extend(left_out.map(|why| format!("a CQ left out: {why}")));
    kinds
}

fn selection_name(picture: &Picture) -> String {
    match picture.selection {
        Selection::Strategy(at) => st::builtin_operating_strategies().swap_remove(at).name,
        Selection::Contest(at) => st::contest_table().swap_remove(at).name,
    }
}

// ---------------------------------------------------------------------------------------------
// A picture cut down.

/// The picture without each thing that can be left out alone, the stations first.
fn with_less(picture: &Picture) -> Vec<Picture> {
    let mut all = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Picture)| {
        let mut less = picture.clone();
        leave_out(&mut less);
        if less != *picture {
            all.push(less);
        }
    };
    if picture.stations.len() > 1 {
        for at in 0..picture.stations.len() {
            without(&|p| drop(p.stations.remove(at)));
        }
    }
    for at in 0..picture.filters.len() {
        without(&|p| drop(p.filters.remove(at)));
    }
    without(&|p| p.switched.clear());
    for at in 0..picture.switched.len() {
        without(&|p| _ = p.switched.remove(at));
    }
    for at in 0..picture.cq_words.len() {
        without(&|p| _ = p.cq_words.remove(at));
    }
    without(&|p| p.first_class = None);
    without(&|p| p.continent = None);
    without(&|p| p.ft4 = false);
    if matches!(picture.selection, Selection::Strategy(_)) {
        without(&|p| p.selection = Selection::Strategy(0));
    }
    for (at, station) in picture.stations.iter().enumerate() {
        if station.says.len() > 1 {
            for one in 0..station.says.len() {
                without(&|p| _ = p.stations[at].says.remove(one));
            }
        }
        for one in 0..station.says.len() {
            without(&|p| {
                if let Says::Cq(word, _) = &mut p.stations[at].says[one].0 {
                    *word = None;
                }
            });
        }
        without(&|p| p.stations[at].logged = None);
        without(&|p| p.stations[at].logged_after = false);
        without(&|p| p.stations[at].ignored = false);
        without(&|p| p.stations[at].wanted = false);
        without(&|p| p.stations[at].past = Past::Nothing);
    }
    all
}

/// The picture cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut picture: Picture, rule: &str) -> Picture {
    let still_breaks = |less: &Picture| played(less).broken.is_some_and(|b| b.rule == rule);
    while let Some(less) = with_less(&picture).into_iter().find(still_breaks) {
        picture = less;
    }
    picture
}

fn code(continent: Continent) -> String {
    format!("{continent:?}").to_uppercase()
}

impl fmt::Display for Filter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Filter::OnlyDx => write!(f, "only other continents"),
            Filter::OnlyContinent(continent) => write!(f, "only {}", code(*continent)),
            Filter::MinimumSnr(db) => write!(f, "a minimum SNR of {db} dB"),
            Filter::SkipWorkedOff => write!(f, "worked stations are not skipped"),
            Filter::SignoffIsNoCq => write!(f, "an RR73 or 73 is no CQ"),
            Filter::OnlyBand(band) => write!(f, "only on {band}"),
            Filter::OnlyCountry(name) => write!(f, "only {name}"),
            Filter::NotPrefix(prefix) => write!(f, "not {prefix}*"),
            Filter::OnlyState(state) => write!(f, "only the US state {state}"),
            Filter::NotState(state) => write!(f, "not the US state {state}"),
            Filter::OnlyWord(word) => write!(f, "only \"CQ {word}\""),
            Filter::NotWord(word) => write!(f, "not \"CQ {word}\""),
        }
    }
}

impl fmt::Display for Picture {
    /// In plain words, one thing in a line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (callsign, _, country) = SHACKS[self.shack];
        let continent = code(self.own_continent());
        let mode = if self.ft4 { "FT4" } else { "FT8" };
        let band = self.band.unwrap_or("an unknown band");
        writeln!(
            f,
            "  the shack: {callsign} in {country}, {continent}, on {band} in {mode}"
        )?;
        let kind = match self.selection {
            Selection::Strategy(_) => "strategy",
            Selection::Contest(_) => "contest",
        };
        writeln!(f, "  the {kind}: {}", selection_name(self))?;
        for filter in &self.filters {
            writeln!(f, "    with the filter: {filter}")?;
        }
        if !self.switched.is_empty() || self.first_class.is_some() {
            let (_, colours) = self.keys_and_colours(true);
            let on = colours.iter().filter(|c| c.on).map(|c| c.highlight_class);
            writeln!(f, "    with the colours of {:?}", on.collect::<Vec<_>>())?;
        }
        if !self.cq_words.is_empty() {
            writeln!(f, "  the shack accepts the CQ words {:?}", self.cq_words)?;
        }
        let mut said = Vec::new();
        for station in &self.stations {
            let facts = world().facts(&station.callsign);
            write!(
                f,
                "  {}: {}, {}, at {} dB",
                station.callsign,
                facts.country,
                code(facts.continent),
                station.snr_db
            )?;
            if let Some(l) = &station.logged {
                let when = if l.today { "today" } else { "yesterday" };
                let mode = if l.this_mode { "this" } else { "the other" };
                let contest = if l.contest { ", in the contest" } else { "" };
                let grid = l.grid.unwrap_or("no grid locator");
                write!(
                    f,
                    "; worked {when} on {} in {mode} mode, {grid}{contest}",
                    l.band
                )?;
                if let Some(state) = l.state {
                    write!(f, ", {state}")?;
                }
            }
            for (holds, text) in [
                (station.ignored, "; ignored"),
                (station.wanted, "; wanted"),
                (station.past == Past::RetryPause, "; in his retry pause"),
                (station.past == Past::LoggedLast, "; logged last"),
                (
                    station.past == Past::Called,
                    "; called the shack two periods ago",
                ),
                (station.logged_after, "; logged after the list"),
            ] {
                if holds {
                    write!(f, "{text}")?;
                }
            }
            writeln!(f)?;
            let texts = station.says.iter();
            said.extend(texts.map(|(s, place)| (*place, message(self, station, *s, true).content)));
        }
        said.sort();
        for (_, text) in said {
            writeln!(f, "  is heard: \"{text}\"")?;
        }
        Ok(())
    }
}

/// The broken rule, and the picture of this number cut down to what breaks it.
fn report(rule: &str, number: u64, times: usize) -> String {
    let picture = cut_down(invent(number), rule);
    let broken = played(&picture).broken;
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} of {PICTURES} pictures; the first, picture {number}, cut down:\n\
         {picture}  => {what}\n"
    )
}

// The operator trusts the colours: a coloured row is one Auto may call, and a pale CQ one it passes
// over. Auto must neither answer a CQ meant for others nor pass over one meant for the shack, and who
// called and has no answer comes before every CQ.
// Proves: TC-039-071
#[test]
fn whatever_is_on_the_band_colours_show_whom_auto_may_call_and_a_cq_is_ours_unless_it_names_others()
{
    /// What all pictures gave: what occurred, and for each broken rule the first picture that breaks
    /// it and how many do.
    #[derive(Default)]
    struct All {
        occurred: Occurred,
        broken: BTreeMap<String, (u64, usize)>,
    }
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(0);
    let play = || loop {
        let first = next.fetch_add(OF_ONE_SHACK, Ordering::Relaxed);
        if first >= PICTURES {
            return;
        }
        for number in first..PICTURES.min(first + OF_ONE_SHACK) {
            let Played { broken, occurred } = played(&invent(number));
            let mut all = all.lock().expect("no thread stops within the lock");
            for (kind, times) in occurred {
                *all.occurred.entry(kind).or_default() += times;
            }
            if let Some(broken) = broken {
                let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
                *first = number.min(*first);
                *times += 1;
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(play);
        }
    });
    let All { occurred, broken } = all.into_inner().expect("no thread stops within the lock");
    let reports = broken.iter();
    let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times));
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "a colour must say whom Auto may call, and a CQ is for the shack unless it names somebody \
         else\n\n{}",
        reports.join("\n")
    );
    let missing: Vec<String> = kinds()
        .into_iter()
        .filter(|kind| !occurred.contains_key(kind))
        .collect();
    assert!(
        missing.is_empty(),
        "inconclusive: these never occur in {PICTURES} pictures: {missing:#?}"
    );
}

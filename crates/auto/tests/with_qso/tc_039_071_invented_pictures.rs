//! TC-039-071 "Invented pictures of the band keep the two rules for a CQ".
//!
//! A picture is one period: a shack, its selection, its log and what a few OtherStations send. The
//! real ranking ranks it and the real Auto takes the list. A picture is made from its number, so
//! every run plays the same ones. One that breaks a rule is cut down until nothing more can be left
//! out.
//!
//! What the rules expect comes from the words of the picture: whom a CQ word names (WORDS), what the
//! log, the ignore list and the settings say of an OtherStation, and what is new by the log and the
//! country file. It never comes from ranking, whose class, place, grey and colour can agree and all
//! be wrong.

use std::cell::RefCell;
use std::cmp::Ordering as Order;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use wsjt_rust_bandpicture as bp;
use wsjt_rust_qso::callsign_callable;
use wsjt_rust_ranking as rk;
use wsjt_rust_ranking::{IgnoreCommand, RankingClass, StationAttribute};
use wsjt_rust_settings as st;
use wsjt_rust_settings::{
    Activity, Continent, DuplicateQSORule, HighlightClass, MultiplierRule, OperatingMode,
    QSOValueCriterion, RegionKind, WindowKind,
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
const CLASS: &str =
    "each row has the highest class that holds for its OtherStation, but whoever waits \
                     for an answer of the shack calls us unless he is ignored";
const WORD: &str =
    "a CQ is not suitable by its word exactly when the word names somebody else and \
                    is not accepted";
const PALE: &str =
    "a row is pale exactly when its OtherStation is confirmed, not suitable or ignored, \
                    and then it gives the reason";
const COLOUR: &str = "a row that neither goes to the shack nor names it has a colour only if Auto \
                      may call its OtherStation, and then the first that is on and applies";
const CALLERS: &str = "whoever called the shack and waits for an answer stands in the list, once";
const ORDER: &str = "the classes stand in their order, and in each the criteria of the selection \
                     decide from top to bottom, then who was decoded first";
const AUTO: &str =
    "Auto calls the OtherStation in the top row if it calls us, calls CQ or ends its QSO, \
                    and else nobody";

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
    /// The OtherStations of other continents than the sender's.
    Dx,
    /// The OtherStations of any of these countries, by their names in the country file. A US state
    /// is the own one for a shack in the United States, Alaska or Hawaii.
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

/// By more than this one OtherStation is farther than another by every way to calculate it.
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
    /// To another OtherStation, with this US state.
    State(&'static str),
}

const GRID: &str = "grid";
const TAILS: [&str; 6] = [GRID, "-10", "R-10", "RRR", "RR73", "73"];
/// To whom a message goes that goes to another OtherStation.
const ANOTHER: &str = "W1AW";
const STATES: [&str; 4] = ["MA", "NY", "CA", "TX"];
const GRIDS: [&str; 8] = [
    "JN47", "JN36", "FN42", "PM95", "QF22", "GG66", "KG33", "BL11",
];

/// The QSO with an OtherStation in the shack log.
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

/// What the shack has done with an OtherStation in this run.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Past {
    Nothing,
    /// He was given up a period ago.
    RetryPause,
    /// He called the shack two periods ago and has no answer.
    Called,
}

#[derive(Debug, Clone, PartialEq)]
struct OtherStation {
    callsign: String,
    grid: &'static str,
    snr_db: i32,
    /// Each with its place among the messages of the period.
    says: Vec<(Says, u64)>,
    logged: Option<Logged>,
    /// A QSO with him comes into the log after the list of the period.
    logged_after: bool,
    ignored: bool,
    past: Past,
}

/// What the operator has set in the selection. What he prefers he has put first in its order.
#[derive(Debug, Clone, PartialEq)]
enum Setting {
    MinimumSnr(i64),
    SignoffIsNoCq,
    PrefersDx,
    PrefersContinent(Continent),
    PrefersCountry(String),
    PrefersPrefix(String),
    PrefersState(&'static str),
    PrefersWord(&'static str),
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
    settings: Vec<Setting>,
    /// The classes of the selection's colours switched the other way, by their places.
    switched: Vec<usize>,
    /// The class put first.
    first_class: Option<usize>,
    /// The CQ words the shack accepts.
    cq_words: Vec<&'static str>,
    other_stations: Vec<OtherStation>,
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
        settings: Vec::new(),
        switched: (0..16).filter(|_| dice.percent(8)).collect(),
        first_class: dice.percent(15).then(|| dice.below(15)),
        cq_words: (0..2).filter(|_| dice.percent(12)).map(|_| "").collect(),
        other_stations: Vec::new(),
    };
    for word in &mut picture.cq_words {
        *word = dice.word();
    }
    for _ in 0..1 + dice.below(7) {
        let other_station = invent_station(dice, &picture);
        let mut others = picture.other_stations.iter();
        if others.all(|other| other.callsign != other_station.callsign) {
            picture.other_stations.push(other_station);
        }
    }
    invent_settings(dice, &mut picture);
    picture
}

fn invent_station(dice: &mut Dice, picture: &Picture) -> OtherStation {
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
    let past = match dice.below(100) {
        _ if is_own => Past::Nothing,
        0..5 => Past::RetryPause,
        5..14 => Past::Called,
        _ => Past::Nothing,
    };
    OtherStation {
        callsign,
        grid,
        snr_db: dice.below(40) as i32 - 24,
        says,
        logged_after: logged.is_none() && !is_own && dice.percent(10),
        logged,
        ignored: !is_own && dice.percent(5),
        past,
    }
}

fn invent_settings(dice: &mut Dice, picture: &mut Picture) {
    let mut settings = Vec::new();
    let someone = dice.of(&picture.other_stations).callsign;
    // A contest has neither.
    if matches!(picture.selection, Selection::Strategy(_)) {
        if dice.percent(30) {
            settings.push(Setting::MinimumSnr(dice.below(30) as i64 - 24));
        }
        if dice.percent(15) {
            settings.push(Setting::SignoffIsNoCq);
        }
    }
    match dice.below(100) {
        0..8 => settings.push(Setting::PrefersDx),
        8..16 => settings.push(Setting::PrefersContinent(dice.of(&CONTINENTS))),
        _ => {}
    }
    match dice.below(100) {
        0..6 => {
            let country = world().facts(&someone).country.clone();
            settings.push(Setting::PrefersCountry(country));
        }
        6..12 => settings.push(Setting::PrefersPrefix(someone[..2].into())),
        _ => {}
    }
    if dice.percent(15) {
        settings.push(Setting::PrefersState(dice.of(&STATES)));
    }
    if dice.percent(12) {
        settings.push(Setting::PrefersWord(dice.word()));
    }
    picture.settings = settings;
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

    /// The keys and the colours of the selection.
    fn keys_and_colours(&self) -> (st::RankingKeys, Vec<st::HighlightEntry>) {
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
        };
        for setting in &self.settings {
            match setting {
                Setting::MinimumSnr(db) => keys.minimum_snr_db = Some(*db),
                Setting::SignoffIsNoCq => keys.treat73_as_cq = Some(false),
                Setting::PrefersDx => keys.region = Some(RegionKind::Dx),
                Setting::PrefersContinent(continent) => {
                    keys.region = Some(RegionKind::Selected);
                    keys.region_continents = vec![*continent];
                }
                Setting::PrefersCountry(name) => {
                    let entry = entry(st::DXCCEntityEntryKind::DxccEntity, name);
                    keys.dxcc_entities.included.push(entry);
                }
                Setting::PrefersPrefix(prefix) => {
                    let entry = entry(st::DXCCEntityEntryKind::Prefix, prefix);
                    keys.dxcc_entities.included.push(entry);
                }
                Setting::PrefersState(state) => keys.states.included.push((*state).into()),
                Setting::PrefersWord(word) => keys.cq_directives.included.push((*word).into()),
            }
            if let Some(criterion) = setting.criterion() {
                keys.order.retain(|one| *one != criterion);
                keys.order.insert(0, criterion);
            }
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
    fn names_somebody_else(&self, word: &str, sender: &OtherStation) -> bool {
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
        let (keys, _) = self.keys_and_colours();
        self.cq_words.contains(&word) || of_contest || has(&keys.cq_directives.included, word)
    }

    /// The US state of an OtherStation: that sent in the period counts before that in the log.
    fn state_of(&self, other_station: &OtherStation) -> Option<&'static str> {
        if !US.contains(&world().facts(&other_station.callsign).country.as_str()) {
            return None;
        }
        let sent = other_station.says.iter().find_map(|(says, _)| match says {
            Says::State(state) => Some(*state),
            _ => None,
        });
        sent.or_else(|| other_station.logged.as_ref()?.state)
    }

    /// Whether an OtherStation called the shack and waits: its last message that is no CQ is to the
    /// shack and no 73.
    fn waits(&self, other_station: &OtherStation) -> bool {
        let not_cq = |says: &&(Says, u64)| !matches!(says.0, Says::Cq(..));
        let last = other_station.says.iter().filter(not_cq).max_by_key(|s| s.1);
        match last {
            None => other_station.past == Past::Called,
            Some((says, _)) => matches!(says, Says::ToShack(tail) if *tail != "73"),
        }
    }

    /// Whether the shack is off the bands of its contest; a strategy holds on every band.
    fn is_off_the_bands(&self) -> bool {
        let is_off = |contest: st::Contest| self.band.is_none_or(|b| !has(&contest.bands, b));
        self.contest().is_some_and(is_off)
    }

    /// The class of the OtherStation of a row by the words of the picture, and why in a few; None
    /// for the shack itself. `after`: once the QSOs after the list are in the log.
    fn class_of(&self, row: &Row, after: bool) -> Option<(RankingClass, &'static str)> {
        let other_station = &self.other_stations[row.other_station];
        let (keys, _) = self.keys_and_colours();
        if other_station.callsign == self.own_callsign() {
            return None;
        }
        if other_station.ignored {
            return Some((RankingClass::Ignored, "ignored"));
        }
        // He says at most one thing to the shack that is in the list.
        if matches!(row.says, Says::ToShack(_)) && self.waits(other_station) {
            return Some((RankingClass::CallsUs, "waiting for an answer"));
        }
        if let Says::Cq(Some(word), _) = row.says {
            if self.names_somebody_else(word, other_station) && !self.accepts(word) {
                return Some((RankingClass::NotSuitable, "calling somebody else"));
            }
        }
        if self.is_off_the_bands() {
            let why = "off the bands of the contest";
            return Some((RankingClass::NotSuitable, why));
        }
        let minimum = keys.minimum_snr_db;
        if minimum.is_some_and(|minimum| i64::from(other_station.snr_db) < minimum) {
            return Some((RankingClass::NotSuitable, "too weak"));
        }
        match self.contest() {
            Some(contest) if self.is_duplicate(&contest, other_station, row.grid(self)) => {
                return Some((RankingClass::Confirmed, "worked in the contest"));
            }
            Some(_) => {}
            None => match self.worked(row, after) {
                Some(true) => return Some((RankingClass::Confirmed, "confirmed")),
                Some(false) => return Some((RankingClass::WorkedBefore, "not confirmed")),
                None => {}
            },
        }
        if other_station.past == Past::RetryPause {
            return Some((RankingClass::Wait, "in his retry pause"));
        }
        Some(match row.says {
            Says::Cq(..) => (RankingClass::CallsCQ, "worth a call"),
            // A contest has no such setting and takes it as on.
            Says::ToAnother("RR73" | "73") if keys.treat73_as_cq != Some(false) => {
                (RankingClass::Finishing, "about to be free")
            }
            _ => (RankingClass::Wait, "in a QSO"),
        })
    }

    /// Whether what the strategy looks for in an OtherStation is confirmed; None while any of it is
    /// new.
    fn worked(&self, row: &Row, after: bool) -> Option<bool> {
        let (keys, _) = self.keys_and_colours();
        let mut sought: Vec<_> = keys.order.iter().filter_map(|c| New::of(*c)).collect();
        if sought.is_empty() {
            sought.push(New::of(QSOValueCriterion::NotWorkedBeforeCallsignBand).expect("a New"));
        }
        let standings = sought.iter().map(|new| self.standing(*new, row, after));
        let standings: Vec<Option<Standing>> = standings.collect();
        let is = |standing| move |one: &Option<Standing>| *one == Some(standing);
        let is_new = standings.iter().any(is(Standing::New));
        (!is_new).then(|| standings.iter().all(is(Standing::Confirmed)))
    }

    /// What the log that counts for the selection says of this of an OtherStation; None while it is
    /// not known what he is or on which band.
    fn standing(&self, new: New, row: &Row, after: bool) -> Option<Standing> {
        let of = &self.other_stations[row.other_station];
        let is_contest = self.contest().is_some();
        let (keys, _) = self.keys_and_colours();
        let today_alone = is_contest || is_today_alone(&keys);
        let is_since = |w: &&Worked| w.today || !today_alone;
        let records = self.worked_stations(after);
        let counted = || {
            let of_selection = records.iter().filter(|w| w.contest || !is_contest);
            of_selection.filter(is_since)
        };
        if new.on_band && self.band.is_none() {
            return None;
        }
        let country = &world().facts(&of.callsign).country;
        let grid = row.grid(self);
        if let Thing::Grid(_) = new.thing {
            let is_unknown = |w: &Worked| w.callsign == of.callsign && w.grid.is_none();
            if grid.is_none() || counted().any(is_unknown) {
                return None;
            }
        }
        let is_same = |w: &&Worked| match new.thing {
            Thing::Callsign => w.callsign == of.callsign,
            Thing::Country => w.facts.country == *country,
            Thing::Grid(length) => {
                w.grid.map(|grid| &grid[..length]) == grid.map(|grid| &grid[..length])
            }
        };
        let is_here = |w: &&Worked| {
            !new.on_band || (Some(w.band) == self.band && (w.this_mode || is_contest))
        };
        let same: Vec<&Worked> = counted().filter(is_same).filter(is_here).collect();
        Some(match same.as_slice() {
            [] => Standing::New,
            same if same.iter().any(|w| w.confirmed) => Standing::Confirmed,
            _ => Standing::Worked,
        })
    }

    /// Which of two rows of the same class a criterion puts first; None where the picture does not
    /// tell it: two distances too near each other for the way they are calculated here, and whether
    /// the US state sent now counts for a message of an earlier period.
    fn compared(
        &self,
        criterion: QSOValueCriterion,
        one: &Row,
        other: &Row,
        after: bool,
    ) -> Option<Order> {
        use QSOValueCriterion as C;
        let first_who = |is: &dyn Fn(&Row) -> bool| Some(is(other).cmp(&is(one)));
        if let Some(new) = New::of(criterion) {
            return first_who(&|row| self.standing(new, row, after) == Some(Standing::New));
        }
        let (keys, _) = self.keys_and_colours();
        let other_station = |row: &Row| &self.other_stations[row.other_station];
        let facts = |row: &Row| world().facts(&other_station(row).callsign);
        let farther_by = |km_more: f64| {
            let is_same_place = match (one.grid(self), other.grid(self)) {
                (Some(one), Some(other)) => one == other,
                (None, None) => facts(one).country == facts(other).country,
                _ => false,
            };
            if is_same_place {
                return Some(Order::Equal);
            }
            let own = middle_of(SHACKS[self.shack].1);
            let km =
                |row: &Row| km_between(own, row.grid(self).map_or(facts(row).middle, middle_of));
            let more = km(one) - km(other);
            (more.abs() > km_more + FARTHER_BY_KM).then(|| 0f64.total_cmp(&more))
        };
        match criterion {
            // No Most Wanted list is in use.
            C::MostWanted => Some(Order::Equal),
            C::Snr => Some(other_station(other).snr_db.cmp(&other_station(one).snr_db)),
            C::Distance => farther_by(0.0),
            C::DistanceSteps500Km => farther_by(500.0),
            C::DistanceSteps3000Km => farther_by(3000.0),
            C::CqDirectives => first_who(&|row| match row.says {
                Says::Cq(Some(word), _) => has(&keys.cq_directives.included, word),
                _ => false,
            }),
            C::Region => first_who(&|row| match keys.region {
                Some(RegionKind::Dx) => facts(row).continent != self.own_continent(),
                _ => keys.region_continents.contains(&facts(row).continent),
            }),
            C::DxccEntities => first_who(&|row| {
                let mut listed = keys.dxcc_entities.included.iter();
                listed.any(|entry| match entry.kind {
                    st::DXCCEntityEntryKind::DxccEntity => entry.value == facts(row).country,
                    st::DXCCEntityEntryKind::Prefix => {
                        other_station(row).callsign.starts_with(&entry.value)
                    }
                })
            }),
            C::States => {
                let sends = |says: &(Says, u64)| matches!(says.0, Says::State(_));
                let is_open =
                    |row: &Row| row.is_earlier && other_station(row).says.iter().any(sends);
                let is_listed = |row: &Row| {
                    let state = self.state_of(other_station(row));
                    state.is_some_and(|state| has(&keys.states.included, state))
                };
                let is_told = !is_open(one) && !is_open(other);
                is_told.then(|| is_listed(other).cmp(&is_listed(one)))
            }
            other => panic!("inconclusive: no shipped selection had {other:?}"),
        }
    }

    /// The QSOs of the log. `after`: with those after the list.
    fn worked_stations(&self, after: bool) -> Vec<Worked> {
        // A QSO on another band counts for nothing in the contest ('CL-063-09').
        let contest = self.contest();
        let counts = |band| contest.as_ref().is_some_and(|c| has(&c.bands, band));
        let mut worked = Vec::new();
        for other_station in &self.other_stations {
            let facts = world().facts(&other_station.callsign);
            if let Some(l) = &other_station.logged {
                worked.push(Worked {
                    callsign: other_station.callsign.clone(),
                    facts,
                    band: l.band,
                    this_mode: l.this_mode,
                    today: l.today,
                    confirmed: l.confirmed,
                    contest: l.contest && counts(l.band),
                    grid: l.grid,
                });
            }
            if after && other_station.logged_after {
                worked.push(Worked {
                    callsign: other_station.callsign.clone(),
                    facts,
                    band: self.band.unwrap_or("80m"),
                    this_mode: true,
                    today: true,
                    confirmed: false,
                    contest: false,
                    grid: Some(other_station.grid),
                });
            }
        }
        worked
    }

    /// The QSO with an OtherStation that the contest counts.
    fn counted<'a>(
        &self,
        contest: &st::Contest,
        other_station: &'a OtherStation,
    ) -> Option<&'a Logged> {
        let counts = |l: &&Logged| l.contest && l.today && has(&contest.bands, l.band);
        other_station.logged.as_ref().filter(counts)
    }

    fn is_duplicate(&self, contest: &st::Contest, of: &OtherStation, grid: Option<&str>) -> bool {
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

    /// Whether a QSO with an OtherStation of this grid square is a new Multiplier.
    fn is_new_multiplier(&self, of: &OtherStation, grid: Option<&str>) -> bool {
        let (Some(contest), Some(grid)) = (self.contest(), grid) else {
            return false;
        };
        let length = match contest.multiplier_rule {
            MultiplierRule::NoMultiplier => return false,
            MultiplierRule::FieldPerBand => 2,
            MultiplierRule::GridPerBand => 4,
        };
        let mut counted = self.other_stations.iter();
        let is_counted = counted.any(|other_station| {
            self.counted(&contest, other_station).is_some_and(|l| {
                let same = l.grid.is_some_and(|g| g[..length] == grid[..length]);
                Some(l.band) == self.band && same
            })
        });
        !is_counted && !self.is_duplicate(&contest, of, Some(grid))
    }

    /// The colour of a row whose OtherStation Auto may call and that neither goes to the shack nor
    /// names it: that of the first class that is on and applies, by every QSO of the log. `after`:
    /// once the QSOs after the list are in it.
    fn colour(&self, of: &OtherStation, grid: Option<&str>, after: bool) -> Option<String> {
        let worked = self.worked_stations(after);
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
        let (_, colours) = self.keys_and_colours();
        let mut colours = colours.into_iter();
        let first = colours.find(|entry| entry.on && applies(entry.highlight_class));
        first.map(|entry| entry.background)
    }
}

/// A QSO of the log, by what it says of the OtherStation.
struct Worked {
    callsign: String,
    facts: &'static Facts,
    band: &'static str,
    this_mode: bool,
    today: bool,
    confirmed: bool,
    contest: bool,
    grid: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Standing {
    New,
    Worked,
    Confirmed,
}

/// What a criterion "New ..." looks for.
#[derive(Debug, Clone, Copy)]
struct New {
    thing: Thing,
    on_band: bool,
}

#[derive(Debug, Clone, Copy)]
enum Thing {
    Callsign,
    Country,
    /// So many characters of the grid locator.
    Grid(usize),
}

impl New {
    /// Those of the shipped selections.
    fn of(criterion: QSOValueCriterion) -> Option<New> {
        use QSOValueCriterion as C;
        let (thing, on_band) = match criterion {
            C::NotWorkedBeforeCallsignBand => (Thing::Callsign, true),
            C::NotWorkedBeforeDXCCEntity => (Thing::Country, false),
            C::NotWorkedBeforeDXCCEntityBand => (Thing::Country, true),
            C::NotWorkedBeforeGridBand => (Thing::Grid(4), true),
            C::NotWorkedBeforeGridFieldBand => (Thing::Grid(2), true),
            _ => return None,
        };
        Some(New { thing, on_band })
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

/// A row as Band Activity shows it ('periodsOf' in crates/ui/page/lists.mjs): its class, its place,
/// its grey and the reason are those of the last RankedList, its colour that of the RankedMessage last
/// given by itself.
#[derive(Debug, Clone)]
struct Row {
    /// The number of its message.
    number: u32,
    /// Its message is of an earlier period than the list.
    is_earlier: bool,
    other_station: usize,
    says: Says,
    text: String,
    class: Option<RankingClass>,
    rank: Option<u32>,
    grey: bool,
    why: Option<String>,
    colour: Option<String>,
}

impl Row {
    /// The grid locator its message says.
    fn grid(&self, picture: &Picture) -> Option<&'static str> {
        let has_grid = matches!(
            self.says,
            Says::Cq(_, true) | Says::ToShack(GRID) | Says::ToAnother(GRID)
        );
        has_grid.then(|| picture.other_stations[self.other_station].grid)
    }

    fn may_be_called(&self) -> bool {
        self.class.is_some_and(RankingClass::may_be_called)
    }
}

impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let class = match self.class {
            Some(class) => format!("is {class:?}"),
            None => "has no class".into(),
        };
        let grey = if self.grey { "pale" } else { "not pale" };
        let colour = self.colour.as_deref().unwrap_or("no colour");
        let why = self.why.as_deref().unwrap_or("none");
        write!(
            f,
            "\"{}\" {class}, is {grey}, has {colour}; reason: {why}",
            self.text
        )
    }
}

struct RankedPicture {
    b: rb::Bench,
    /// Those of two periods ago.
    before: Vec<bp::DecodedMessage>,
    messages: Vec<bp::DecodedMessage>,
    /// Of each message, by its number, its OtherStation and what it says.
    said: Vec<(usize, Says)>,
}

impl RankedPicture {
    /// The picture to the end of its period.
    fn of(picture: &Picture) -> Self {
        let (callsign, grid_locator, _) = SHACKS[picture.shack];
        let (ranking_keys, highlights) = picture.keys_and_colours();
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
        let mut callsigns = picture.other_stations.iter().map(|s| s.callsign.as_str());
        let uncallable = callsigns.find(|other| !callsign_callable(activity, callsign, other));
        assert_eq!(
            uncallable, None,
            "inconclusive: a callsign that cannot be called"
        );
        let selected_strategy = strategies[strategy].clone();
        let settings = rb::SettingsState {
            callsign: callsign.into(),
            grid_locator: grid_locator.into(),
            cq_words: picture.cq_words.iter().map(|w| w.to_string()).collect(),
            operating_strategies: strategies.to(),
            selected_contest: contest.as_ref().map(|c| c.id.clone()),
            contests: contests.to(),
            contest_selected_at: SELECTED_AT.into(),
            country_file_in_use: rb::Shared::of(world().country_file.clone()),
            most_wanted: None,
            continent: picture.continent.to(),
            miles: false,
        };
        let own_station = rb::StationState {
            auto: false,
            other: None,
            left: None,
            waiting: Vec::new(),
            activity: activity.to(),
            uncallable: None,
            mode,
            selected_strategy: selected_strategy.to(),
            band: picture.band.map(String::from),
        };
        let contest_id = contest.as_ref().map(contest_id);
        let logged = picture.other_stations.iter().filter_map(|other_station| {
            let logged = other_station.logged.as_ref()?;
            let (date, time) = if logged.today {
                (TODAY, "113000")
            } else {
                (YESTERDAY, "120000")
            };
            let mut record = rb::rec(&other_station.callsign, Some(logged.band), date, time);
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
        let mut b = rb::Bench::of(settings, own_station, logged.collect(), true);
        for other_station in picture.other_stations.iter().filter(|s| s.ignored) {
            let ignore = IgnoreCommand {
                ignore_entry: other_station.callsign.clone(),
                ignore: true,
            };
            let taken = b.ranking.ignore_command(ignore);
            taken.expect("inconclusive: an entry of the ignore list");
        }
        // The period in which one was given up and another called.
        b.period_start = T0 - 2 * rb::PERIOD_MS;
        let mut before = Vec::new();
        let mut said = Vec::new();
        for (at, other_station) in picture.other_stations.iter().enumerate() {
            if other_station.past != Past::Called {
                continue;
            }
            let mut call = message(picture, other_station, Says::ToShack(GRID));
            call.message_number = before.len() as u32;
            call.period_start_ms = b.period_start;
            b.give(call.clone().to());
            before.push(call);
            said.push((at, Says::ToShack(GRID)));
        }
        b.end_period();
        let given_up = picture.other_stations.iter();
        for other_station in given_up.filter(|other_station| other_station.past == Past::RetryPause)
        {
            let callsign = other_station.callsign.clone();
            b.own_station(StationAttribute::OtherCallsign, |s| {
                (s.other, s.left) = (Some(callsign.clone()), None);
            });
            b.own_station(StationAttribute::OtherCallsign, |s| {
                s.other = None;
                s.left = Some(rk::qso::Leaving {
                    other_callsign: callsign,
                    leave_reason: rk::qso::LeaveReason::Repetitions,
                });
            });
        }

        b.period_start = T0;
        let mut now = Vec::new();
        for (at, other_station) in picture.other_stations.iter().enumerate() {
            now.extend(
                other_station
                    .says
                    .iter()
                    .map(|(says, place)| (*place, at, *says)),
            );
        }
        now.sort_by_key(|(place, ..)| *place);
        said.extend(now.into_iter().map(|(_, at, says)| (at, says)));
        let mut messages = Vec::new();
        for (number, (at, says)) in said.iter().enumerate().skip(before.len()) {
            let mut message = message(picture, &picture.other_stations[*at], *says);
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
        let new: Vec<_> = picture
            .other_stations
            .iter()
            .filter(|s| s.logged_after)
            .collect();
        for other_station in &new {
            let band = picture.band.unwrap_or("80m");
            let mut record = rb::rec(&other_station.callsign, Some(band), TODAY, "120000");
            if picture.ft4 {
                record = record.ft4();
            }
            self.b
                .log(|log| log.records.push(record.grid(other_station.grid)));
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
            let (other_station, says) = self.said[number as usize];
            Row {
                number,
                is_earlier: (number as usize) < self.before.len(),
                other_station,
                says,
                text: own.decoded_message.content.clone(),
                class: own.ranking_class,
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

fn message(picture: &Picture, of: &OtherStation, says: Says) -> bp::DecodedMessage {
    let tail = |tail| if tail == GRID { of.grid } else { tail };
    let mut message = match says {
        Says::Cq(word, has_grid) => {
            let to = match word {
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
        let mut ranked = RankedPicture::of(self.picture);
        let rows = ranked.rows();
        self.judge_rows(&rows, false)?;
        self.judge_callers(&rows)?;
        self.judge_order(&rows, false)?;
        self.judge_auto(&ranked, &rows)?;
        if ranked.log_after(self.picture) {
            self.saw("a QSO logged after the list");
            let rows = ranked.rows();
            self.judge_rows(&rows, true)?;
            self.judge_order(&rows, true)?;
        }
        Ok(())
    }

    /// The class, the grey and the colour of each row; `after` the QSOs after the list have come into
    /// the log.
    fn judge_rows(&mut self, rows: &[Row], after: bool) -> Holds {
        let own = self.picture.own_callsign();
        for row in rows {
            let other_station = &self.picture.other_stations[row.other_station];
            let when = if after { " once the QSO is logged" } else { "" };
            let seen = || format!("{row}{when}");
            let expected = self.picture.class_of(row, after);
            if !after {
                self.judge_kind(row, expected);
            }
            let has_word = matches!(row.says, Says::Cq(Some(_), _));
            let is_by_word = |class| class == Some(RankingClass::NotSuitable);
            let class = expected.map(|(class, _)| class);
            let rule = match has_word && is_by_word(class) != is_by_word(row.class) {
                true => WORD,
                false => CLASS,
            };
            hold(row.class == class, rule, || match expected {
                Some((class, why)) => format!("{row}{when}; he is {why}: {class:?}"),
                None => format!("{row}{when}; it is the shack's own"),
            })?;

            use RankingClass::{Confirmed, Ignored, NotSuitable};
            let is_pale = matches!(row.class, Some(Confirmed | NotSuitable | Ignored));
            let is_explained = row.why.as_ref().is_some_and(|why| !why.is_empty());
            let is_right = row.grey == is_pale && (is_explained || !is_pale);
            hold(is_right, PALE, seen)?;

            if matches!(row.says, Says::ToShack(_)) || other_station.callsign == own {
                continue;
            }
            let expected = match row.may_be_called() {
                true => self
                    .picture
                    .colour(other_station, row.grid(self.picture), after),
                false => None,
            };
            hold(row.colour == expected, COLOUR, || {
                let expected = expected.as_deref().unwrap_or("none");
                format!("{row}{when}; expected colour: {expected}")
            })?;
        }
        Ok(())
    }

    /// What the row shows the test.
    fn judge_kind(&mut self, row: &Row, expected: Option<(RankingClass, &str)>) {
        let why = expected.map_or("the shack's own", |(_, why)| why);
        if let Says::ToShack(_) = row.says {
            self.saw(format!("a message to the shack of one {why}"));
        } else {
            self.saw(format!("an OtherStation {why}"));
        }
        let Says::Cq(Some(word), has_grid) = row.says else {
            return;
        };
        let plain = Row {
            says: Says::Cq(None, has_grid),
            ..row.clone()
        };
        let plain = self.picture.class_of(&plain, false);
        if plain.is_none_or(|(class, _)| class != RankingClass::CallsCQ) {
            return;
        }
        let other_station = &self.picture.other_stations[row.other_station];
        let names_somebody_else = self.picture.names_somebody_else(word, other_station);
        let kind = match (names_somebody_else, self.picture.accepts(word)) {
            (true, true) => "a word accepted though it names somebody else",
            (true, false) => "a word that names somebody else",
            (false, _) => "a word that leaves nobody out",
        };
        self.saw(format!("{kind}, worth a call without it"));
    }

    fn judge_callers(&mut self, rows: &[Row]) -> Holds {
        let picture = self.picture;
        let other_stations = picture.other_stations.iter();
        let callers: Vec<&OtherStation> = other_stations.filter(|s| picture.waits(s)).collect();
        for other_station in &callers {
            let is_his = |row: &&Row| {
                let is_him =
                    picture.other_stations[row.other_station].callsign == other_station.callsign;
                is_him && matches!(row.says, Says::ToShack(_))
            };
            let times = rows.iter().filter(is_his).count();
            hold(times == 1, CALLERS, || {
                let callsign = &other_station.callsign;
                format!("{callsign} stands in it {times} times:{}", listed(rows))
            })?;
        }
        for (holds, kind) in [
            (
                callers.iter().any(|s| s.past == Past::Called),
                "one who called in an earlier period waits",
            ),
            (
                callers.iter().any(|s| s.past == Past::RetryPause),
                "one in his retry pause waits",
            ),
        ] {
            if holds {
                self.saw(kind);
            }
        }
        Ok(())
    }

    fn judge_order(&mut self, rows: &[Row], after: bool) -> Holds {
        let (keys, _) = self.picture.keys_and_colours();
        let has_class = |row: &Row| row.class.is_some();
        for (at, above) in rows.iter().enumerate() {
            let rank = has_class(above).then_some(at as u32);
            hold(above.rank == rank, ORDER, || {
                format!("{above} has the rank {:?}:{}", above.rank, listed(rows))
            })?;
            for below in &rows[at + 1..] {
                let is_in_order = match (above.class, below.class) {
                    (Some(above), Some(below)) => above <= below,
                    (above, below) => above.is_some() || below.is_none(),
                };
                hold(is_in_order, ORDER, || {
                    format!("{below} belongs before {above}:{}", listed(rows))
                })?;
                if above.class != below.class {
                    continue;
                }
                let order = if has_class(above) { &*keys.order } else { &[] };
                let mut decided = (Some(above.number.cmp(&below.number)), None);
                for criterion in order {
                    let compared = self.picture.compared(*criterion, above, below, after);
                    if compared != Some(Order::Equal) {
                        decided = (compared, Some(*criterion));
                        break;
                    }
                }
                let (order, by) = decided;
                let by = by.map_or("who was decoded first".into(), |by| format!("{by:?}"));
                hold(order != Some(Order::Greater), ORDER, || {
                    format!("{below} belongs before {above} by {by}:{}", listed(rows))
                })?;
                if order.is_some() {
                    self.saw(format!("two of one class in order by {by}"));
                }
            }
        }
        Ok(())
    }

    fn judge_auto(&mut self, ranked: &RankedPicture, rows: &[Row]) -> Holds {
        let top = rows.first().filter(|row| row.may_be_called());
        self.saw(match top {
            Some(_) if self.picture.is_off_the_bands() => "a caller off the bands, whom Auto calls",
            Some(row) => match row.says {
                Says::ToShack(_) => "Auto calls one who calls the shack",
                Says::Cq(..) => "Auto calls one who calls CQ",
                _ => "Auto calls one who ends his QSO",
            },
            None => "nobody to call",
        });
        let called = called_by_auto(self.picture, ranked);
        let expected: Vec<String> = top.map(|row| row.text.clone()).into_iter().collect();
        hold(called == expected, AUTO, || {
            format!("Auto calls on {called:?} with the rows{}", listed(rows))
        })
    }
}

/// The rows of a list, each in a line.
fn listed(rows: &[Row]) -> String {
    rows.iter().map(|row| format!("\n    {row}")).collect()
}

thread_local! {
    /// The settings of the QSO, whose start takes long, and the shack they are of.
    static RUNNING: RefCell<Option<(usize, Rc<RealSettings>)>> = const { RefCell::new(None) };
}

/// The messages on which Auto calls an OtherStation when it gets the list of the picture.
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

impl Setting {
    /// The criterion that puts first what he prefers.
    fn criterion(&self) -> Option<QSOValueCriterion> {
        match self {
            Setting::MinimumSnr(_) | Setting::SignoffIsNoCq => None,
            Setting::PrefersDx | Setting::PrefersContinent(_) => Some(QSOValueCriterion::Region),
            Setting::PrefersCountry(_) | Setting::PrefersPrefix(_) => {
                Some(QSOValueCriterion::DxccEntities)
            }
            Setting::PrefersState(_) => Some(QSOValueCriterion::States),
            Setting::PrefersWord(_) => Some(QSOValueCriterion::CqDirectives),
        }
    }
}

fn country_kind(country: &str) -> String {
    format!("an OtherStation of {country}")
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
        for other_station in &picture.other_stations {
            self.saw(country_kind(
                &world().facts(&other_station.callsign).country,
            ));
            self.saw(
                ANY_SIGNAL[match other_station.snr_db {
                    ..-15 => 0,
                    -15..0 => 1,
                    _ => 2,
                }],
            );
            if other_station.logged.is_some() {
                self.saw("an OtherStation in the log");
            }
            for (says, place) in &other_station.says {
                match says {
                    Says::Cq(Some(word), _) => self.saw(word_kind(word)),
                    Says::Cq(None, _) => self.saw("a CQ without a word"),
                    Says::ToShack(tail) => self.saw(format!("a call to the shack: {tail}")),
                    Says::ToAnother(tail) => self.saw(format!("to another OtherStation: {tail}")),
                    Says::State(_) => {
                        let prefers = |s: &Setting| matches!(s, Setting::PrefersState(_));
                        let cq = other_station
                            .says
                            .iter()
                            .find(|(s, _)| matches!(s, Says::Cq(..)));
                        if let (true, Some((_, cq))) = (picture.settings.iter().any(prefers), cq) {
                            let order = if place > cq { "after" } else { "before" };
                            self.saw(format!("his US state {order} his CQ, one preferred"));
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
        kinds.insert(format!("to another OtherStation: {tail}"));
    }
    kinds.extend(
        st::builtin_operating_strategies()
            .into_iter()
            .map(|s| s.name),
    );
    kinds.extend(st::contest_table().into_iter().map(|c| c.name));
    kinds.extend(ANY_SIGNAL.map(String::from));
    let others = [
        "a CQ without a word",
        "an OtherStation in the log",
        "his US state before his CQ, one preferred",
        "his US state after his CQ, one preferred",
        "a QSO logged after the list",
        "Auto calls one who calls the shack",
        "Auto calls one who calls CQ",
        "Auto calls one who ends his QSO",
        "a caller off the bands, whom Auto calls",
        "nobody to call",
        "one who called in an earlier period waits",
        "one in his retry pause waits",
        "a message to the shack of one waiting for an answer",
        "a message to the shack of one ignored",
        "a word that names somebody else, worth a call without it",
        "a word accepted though it names somebody else, worth a call without it",
        "a word that leaves nobody out, worth a call without it",
        "two of one class in order by who was decoded first",
    ];
    kinds.extend(others.map(String::from));
    let other_stations = [
        "the shack's own",
        "ignored",
        "calling somebody else",
        "off the bands of the contest",
        "too weak",
        "worked in the contest",
        "confirmed",
        "not confirmed",
        "in his retry pause",
        "worth a call",
        "about to be free",
        "in a QSO",
    ];
    kinds.extend(other_stations.map(|why| format!("an OtherStation {why}")));
    // Every criterion of a shipped selection and of what the operator can prefer; no Most Wanted list
    // is in use.
    use QSOValueCriterion::{CqDirectives, DxccEntities, MostWanted, Region, States};
    let strategies = st::builtin_operating_strategies().into_iter();
    let strategies = strategies.flat_map(|s| s.ranking_keys.order);
    let contests = st::contest_table().into_iter();
    let contests = contests.flat_map(|c| c.ranking_keys.order);
    let preferred = [CqDirectives, DxccEntities, Region, States];
    let criteria = strategies.chain(contests).chain(preferred);
    let criteria = criteria.filter(|criterion| *criterion != MostWanted);
    kinds.extend(criteria.map(|criterion| format!("two of one class in order by {criterion:?}")));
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

/// The picture without each thing that can be left out alone, the OtherStations first.
fn with_less(picture: &Picture) -> Vec<Picture> {
    let mut all = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Picture)| {
        let mut less = picture.clone();
        leave_out(&mut less);
        if less != *picture {
            all.push(less);
        }
    };
    if picture.other_stations.len() > 1 {
        for at in 0..picture.other_stations.len() {
            without(&|p| drop(p.other_stations.remove(at)));
        }
    }
    for at in 0..picture.settings.len() {
        without(&|p| drop(p.settings.remove(at)));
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
    for (at, other_station) in picture.other_stations.iter().enumerate() {
        if other_station.says.len() > 1 {
            for one in 0..other_station.says.len() {
                without(&|p| _ = p.other_stations[at].says.remove(one));
            }
        }
        for one in 0..other_station.says.len() {
            without(&|p| {
                if let Says::Cq(word, _) = &mut p.other_stations[at].says[one].0 {
                    *word = None;
                }
            });
        }
        without(&|p| p.other_stations[at].logged = None);
        without(&|p| p.other_stations[at].logged_after = false);
        without(&|p| p.other_stations[at].ignored = false);
        without(&|p| p.other_stations[at].past = Past::Nothing);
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

impl fmt::Display for Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Setting::MinimumSnr(db) => write!(f, "a minimum SNR of {db} dB"),
            Setting::SignoffIsNoCq => write!(f, "an RR73 or 73 is no CQ"),
            Setting::PrefersDx => write!(f, "other continents first"),
            Setting::PrefersContinent(continent) => write!(f, "{} first", code(*continent)),
            Setting::PrefersCountry(name) => write!(f, "{name} first"),
            Setting::PrefersPrefix(prefix) => write!(f, "{prefix}* first"),
            Setting::PrefersState(state) => write!(f, "the US state {state} first"),
            Setting::PrefersWord(word) => write!(f, "\"CQ {word}\" accepted and first"),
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
        for setting in &self.settings {
            writeln!(f, "    with {setting}")?;
        }
        if !self.switched.is_empty() || self.first_class.is_some() {
            let (_, colours) = self.keys_and_colours();
            let on = colours.iter().filter(|c| c.on).map(|c| c.highlight_class);
            writeln!(f, "    with the colours of {:?}", on.collect::<Vec<_>>())?;
        }
        if !self.cq_words.is_empty() {
            writeln!(f, "  the shack accepts the CQ words {:?}", self.cq_words)?;
        }
        let mut said = Vec::new();
        for other_station in &self.other_stations {
            let facts = world().facts(&other_station.callsign);
            write!(
                f,
                "  {}: {}, {}, at {} dB",
                other_station.callsign,
                facts.country,
                code(facts.continent),
                other_station.snr_db
            )?;
            if let Some(l) = &other_station.logged {
                let when = if l.today { "today" } else { "yesterday" };
                let mode = if l.this_mode { "this" } else { "the other" };
                let confirmed = if l.confirmed { ", confirmed" } else { "" };
                let contest = if l.contest { ", in the contest" } else { "" };
                let grid = l.grid.unwrap_or("no grid locator");
                write!(
                    f,
                    "; worked {when} on {} in {mode} mode, {grid}{contest}{confirmed}",
                    l.band
                )?;
                if let Some(state) = l.state {
                    write!(f, ", {state}")?;
                }
            }
            for (holds, text) in [
                (other_station.ignored, "; ignored"),
                (
                    other_station.past == Past::RetryPause,
                    "; in his retry pause",
                ),
                (
                    other_station.past == Past::Called,
                    "; called the shack two periods ago",
                ),
                (other_station.logged_after, "; logged after the list"),
            ] {
                if holds {
                    write!(f, "{text}")?;
                }
            }
            writeln!(f)?;
            let texts = other_station.says.iter();
            said.extend(texts.map(|(s, place)| (*place, message(self, other_station, *s).content)));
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

// The operator trusts the colours: a coloured row is one Auto may call, and a pale one it passes over.
// Auto must neither answer a CQ meant for others nor pass over one meant for the shack, who called and
// has no answer comes before every CQ, and the others stand as the operator's selection orders them.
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

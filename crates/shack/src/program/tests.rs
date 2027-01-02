//! TC-003-013 "In invented courses the open page shows what a page opened now shows".
//!
//! The program changes values, gives items and lets OwnStations come and go, the connection is lost
//! and comes back, and the operator opens tabs of Settings, all in any order. After every step the
//! page that is open must show what a page opened at that moment shows. A course is made from its
//! number, so every run plays the same ones. One that breaks a rule is cut down until nothing more
//! can be left out.
//!
//! Real are the UIs, the hub, the feed of a socket and the code of the page (`tc_003_013_page.mjs`,
//! in node). Ranking and the rest of an OwnStation are invented here: `InventedStation` gives its
//! items as ranking's part does, the RankedMessages of a period before its RankedList, one period
//! after the other, and only the latest RankedList again.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

use wsjt_rust_auto::WaitReason;
use wsjt_rust_bandpicture::{FeedCondition, HearingCondition, OtherStationHearing, SpotReceiver};
use wsjt_rust_qso::{
    FoxCheckResult, FoxVerificationResult, LeaveCount, LeaveReason, Leaving, Message,
    QSOInLogAlready, TxChoice,
};
use wsjt_rust_radiocontroller::{
    AttenuatorRefusal, AudioCondition, BandOffer, BandRefusal, HaltCause, LevelMode, LevelResult,
    LevelWarning, MeterReadings, RadioAbility, RadioNotReady,
};
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::receive::PeriodDecoded;
use wsjt_rust_ranking::settings::HighlightClass;
use wsjt_rust_ranking::{
    ContestRankingResult, ContestTally, DXpeditionAddressee, NotWorkedBeforeFlag,
    OperatorAlertEntry, RankedList, RankedMessage, RankingClass, RankingResultKind, RetryPause,
};
use wsjt_rust_receive::{DetailedSpectrumRow, FreeSlot, FreeSlotStatus, LevelMark, SpectrumRow};
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, Activity, AnswerCallers, AudioDirection,
    AudioEndpointEntry, AudioEndpointFailure, BandLevel, BandPower, CabrilloHeader, Continent,
    CountryFileSource, CountryFileStatus, DecodeDepth, DisplaySettings, Json, LoTWStationLocation,
    OperatingMode, RadioChoice, RadioKind, RunDirectory, SavedPart, SelectionEnd, SettingsQuestion,
    SplitOperation, StationLetter, StationUIPlace, UDPTarget, WaterfallRows, WorkingFrequency,
};
use wsjt_rust_shacklog::{
    LoTWNotSigned, LoTWNotSignedQSO, LoTWUploadCause, LoTWUploadFailure, LogFileRead, LogQSO,
    LogWithoutStationLocation, QSOKept, UDPCondition, UDPTargetCondition,
};
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_transmit::{TransmissionRefusal, TransmitterRefusal};
use wsjt_rust_ui::{
    rx_frequency_rows, MostWantedListDate, OffReason, ShackUI, ShackUISeams, ShackValue,
    ShackValueName, StationAct, StationItem, StationItemName, StationUI, StationUISeams,
    StationValue, StationValueName, TransmitCondition,
};

use super::shared::StationPlace;
use super::uis::{Hub, ShackUiEnds, StationUiEnds, UiEnds};
use crate::convert::Convert;
use crate::operator_link::page_feed::{Next, PageFeed, Shown};
use crate::operator_link::UiChange;
use crate::own_station::letter_name;
use crate::socket::{
    ClientMessage, ClientRequest, ServerMessage, SettingsSection, CONTEST_NAMES, STRATEGY_NAMES,
};
use crate::threads::TransmitValues;

const COURSES: u64 = 2500;

/// The number of a course to play alone, with everything it does in words; none in every commit.
const ALONE: Option<u64> = None;

const LETTERS: [StationLetter; 3] = [StationLetter::A, StationLetter::B, StationLetter::C];

const T0: i64 = 1_797_768_000_000;
const PERIOD_MS: i64 = 15_000;

/// The time in which everything that waits in a feed comes due (WsjtRustShack::SocketProtocol).
const ALL_DUE_MS: i64 = crate::limits::socket_protocol::TICK_THIN_MS;

// The rules, as a failure prints them; those of the page's comparison add what differs.
const SAME: &str = "the open page shows what a page opened now shows";
const ROWS: &str = "an OwnStation that is there gives its waterfall to the page that shows it";
const PANIC: &str = "neither the program nor the test panics";

// ---------------------------------------------------------------------------------------------
// A course.

/// A message an OwnStation decodes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hears {
    /// A DXpedition message, which has two RankedMessages; true: that of the SecondCallsign first.
    dxpedition: Option<bool>,
    /// It gets a row in Rx Frequency too.
    rx_frequency: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Does {
    /// An OwnStation joins the shack; `late`: only then the one before it gives its last change.
    Comes(usize, bool),
    Leaves(usize),
    /// The letters of the attached slices, as bits.
    Attached(u8),
    WaterfallRows(WaterfallRows),
    ShackValue(ShackValueName, u8),
    StationValue(usize, StationValueName, u8),
    Decodes(usize, Vec<Hears>),
    /// The RankedList of the period comes; `changed` has two bits for each message, what has
    /// changed of it since it came; `gap`: the periods without a list behind it.
    PeriodEnds {
        own_station: usize,
        changed: u64,
        late: bool,
        tally: Option<u32>,
        gap: u8,
    },
    /// The OwnStation transmits in a period, and its RankedList comes.
    Transmits(usize),
    /// A QSO is logged: the latest RankedList again and then the RankedMessages.
    LogChanges(usize, Option<u32>),
    HighlightsChange(usize),
    QsoEnds(usize, u64),
    /// The receiver starts anew; true: the clock was set back, and the period just listed comes
    /// again, for which receive then does not know whether the OwnStation transmitted in it.
    NewSource(usize, bool),
    ReceiverStops(usize),
    Band(usize, u8),
    Mode(usize, bool),
    /// So many transmissions follow each other in Rx Frequency.
    Sends(usize, u8),
    QsoKept(usize),
    QsoInLogAlready(usize),
    SpectrumRow(usize),
    ConnectionLost,
    ConnectionBack,
    /// A tab of Settings opens, or closes.
    Tab(Option<SettingsSection>),
    /// The operator has the StationUI in view, or not.
    Looks(usize, bool),
}

/// How much of what waits reaches the page after the change.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reaches {
    /// All, and the pages are compared.
    All,
    /// So many messages, after so many ms.
    Some(u8, i64),
    Nothing,
}

#[derive(Debug, Clone, PartialEq)]
struct Step {
    does: Does,
    /// The OwnStation waits with it, and shows it together with its next change.
    held: bool,
    /// The program has what the page asked for only after the change.
    page_waits: bool,
    reaches: Reaches,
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
    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }
    /// An OwnStation; most is of the first.
    fn own_station(&mut self) -> usize {
        match self.below(10) {
            0..=6 => 0,
            7..=8 => 1,
            _ => 2,
        }
    }
    fn tally(&mut self) -> Option<u32> {
        self.percent(60).then(|| self.below(30) as u32)
    }
}

/// The two names whose values change again and again in a course, one of the ShackUI and one of a
/// StationUI. Over the courses every name has its turn, so that a fault of a single one is found.
struct Often {
    shack: ShackValueName,
    own_station: StationValueName,
    /// The OwnStation whose value it is.
    of: usize,
    /// The values given last.
    shack_v: u8,
    station_v: u8,
}

impl Often {
    fn of_course(number: u64, dice: &mut Dice) -> Self {
        let turn = number as usize;
        Often {
            shack: ShackValueName::ALL[turn % ShackValueName::ALL.len()],
            own_station: StationValueName::ALL[turn % StationValueName::ALL.len()],
            of: dice.own_station(),
            shack_v: 0,
            station_v: 0,
        }
    }

    /// Another value than `v`: 1 differs from 0 and from 2 in nearly every name, those two only in some.
    fn another(v: u8, dice: &mut Dice) -> u8 {
        match v {
            0 => dice.one_of(&[1, 1, 1, 2]),
            1 => dice.one_of(&[0, 0, 0, 2]),
            _ => dice.one_of(&[0, 1]),
        }
    }

    fn shack_changes(&mut self, dice: &mut Dice) -> Does {
        self.shack_v = Self::another(self.shack_v, dice);
        let at = usize::from(self.shack_v);
        match self.shack {
            ShackValueName::AttachedLetters => Does::Attached([0b001, 0b011, 0b101][at]),
            ShackValueName::DisplaySettings => Does::WaterfallRows(
                [
                    WaterfallRows::Detailed,
                    WaterfallRows::Thin,
                    WaterfallRows::Off,
                ][at],
            ),
            name => Does::ShackValue(name, self.shack_v),
        }
    }

    fn station_changes(&mut self, dice: &mut Dice) -> Does {
        self.station_v = Self::another(self.station_v, dice);
        match self.own_station {
            StationValueName::Band => Does::Band(self.of, self.station_v),
            StationValueName::OperatingMode => Does::Mode(self.of, self.station_v == 1),
            name => Does::StationValue(self.of, name, self.station_v),
        }
    }
}

/// A step that reaches the page whole, or not at all yet.
fn plain(does: Does, reaches: Reaches) -> Step {
    Step {
        does,
        held: false,
        page_waits: false,
        reaches,
    }
}

/// The page is connected and shows both values, where it was not or did not.
fn both_are_shown(often: &Often, dice: &mut Dice, steps: &mut Vec<Step>) {
    steps.push(plain(Does::Comes(often.of, false), Reaches::Nothing));
    if let Some(tab) = SettingsSection::of(often.shack).filter(|_| dice.percent(80)) {
        steps.push(plain(Does::Tab(Some(tab)), Reaches::Nothing));
    }
    steps.push(plain(Does::ConnectionBack, Reaches::All));
}

/// Both names change, the connection is lost, and they change again before it is back.
fn changes_while_lost(often: &mut Often, dice: &mut Dice, steps: &mut Vec<Step>) {
    both_are_shown(often, dice, steps);
    steps.extend([
        plain(often.shack_changes(dice), Reaches::Nothing),
        plain(often.station_changes(dice), Reaches::All),
        plain(Does::ConnectionLost, Reaches::Nothing),
        plain(often.shack_changes(dice), Reaches::Nothing),
        plain(often.station_changes(dice), Reaches::Nothing),
    ]);
    if dice.percent(70) {
        steps.push(plain(Does::ConnectionBack, Reaches::All));
    }
}

/// Both names change twice before anything reaches the page.
fn changes_that_wait(often: &mut Often, dice: &mut Dice, steps: &mut Vec<Step>) {
    both_are_shown(often, dice, steps);
    let all = [
        often.shack_changes(dice),
        often.station_changes(dice),
        often.shack_changes(dice),
        often.station_changes(dice),
    ];
    steps.extend(all.into_iter().map(|does| plain(does, Reaches::Nothing)));
}

fn invent(number: u64) -> Vec<Step> {
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let mut often = Often::of_course(number, &mut dice);
    let mut steps = vec![plain(Does::Comes(0, false), Reaches::Nothing)];
    // Some have more rows than an opening gives, and in some much reaches the page late.
    let many_rows = dice.percent(4);
    let lagging = if dice.percent(50) { 15 } else { 50 };
    let count = 8 + dice.below(12);
    let lost_at = dice.percent(65).then(|| dice.below(count));
    let waits_at = dice.percent(65).then(|| dice.below(count));
    for at in 0..count {
        if lost_at == Some(at) {
            changes_while_lost(&mut often, &mut dice, &mut steps);
        }
        if waits_at == Some(at) {
            changes_that_wait(&mut often, &mut dice, &mut steps);
        }
        let does = match dice.below(100) {
            0..=4 => often.shack_changes(&mut dice),
            5..=9 => often.station_changes(&mut dice),
            _ => invent_one(&mut dice, many_rows),
        };
        let reaches = match dice.below(100) {
            n if n >= lagging => Reaches::All,
            n if n % 3 == 0 => Reaches::Nothing,
            _ => Reaches::Some(
                1 + dice.below(12) as u8,
                dice.one_of(&[0, 0, 300, 1000, 5000]),
            ),
        };
        let held = dice.percent(12);
        let page_waits = dice.percent(30);
        steps.push(Step {
            does,
            held,
            page_waits,
            reaches,
        });
    }
    steps.push(plain(Does::ConnectionBack, Reaches::All));
    steps
}

fn invent_one(dice: &mut Dice, many_rows: bool) -> Does {
    let s = dice.own_station();
    match dice.below(100) {
        0..=5 => Does::Comes(s, dice.percent(30)),
        6..=9 => Does::Leaves(s),
        10..=12 => Does::Attached(dice.below(8) as u8),
        13..=15 => Does::WaterfallRows(dice.one_of(&[
            WaterfallRows::Detailed,
            WaterfallRows::Thin,
            WaterfallRows::Off,
        ])),
        16..=21 => Does::ShackValue(dice.one_of(ShackValueName::ALL), dice.below(3) as u8),
        22..=27 => Does::StationValue(s, dice.one_of(StationValueName::ALL), dice.below(3) as u8),
        28..=43 => {
            let count = if many_rows {
                20 + dice.below(15)
            } else {
                1 + dice.below(3)
            };
            let hears = (0..count).map(|_| Hears {
                dxpedition: dice.percent(20).then(|| dice.percent(50)),
                rx_frequency: many_rows || dice.percent(50),
            });
            Does::Decodes(s, hears.collect())
        }
        44..=57 => Does::PeriodEnds {
            own_station: s,
            changed: dice.roll() & dice.roll(),
            late: dice.percent(25),
            tally: dice.tally(),
            gap: dice.one_of(&[0, 0, 0, 0, 1, 5]),
        },
        58..=61 => Does::Transmits(s),
        62..=65 => Does::LogChanges(s, dice.tally()),
        66..=67 => Does::HighlightsChange(s),
        68..=70 => Does::QsoEnds(s, dice.roll()),
        71..=74 => Does::NewSource(s, dice.percent(25)),
        75 => Does::ReceiverStops(s),
        76..=79 => Does::Band(s, dice.below(3) as u8),
        80..=81 => Does::Mode(s, dice.percent(50)),
        82..=83 => {
            let most = if many_rows { 40 } else { 2 };
            Does::Sends(s, 1 + dice.below(most) as u8)
        }
        84 => Does::QsoKept(s),
        85 => Does::QsoInLogAlready(s),
        86 => Does::SpectrumRow(s),
        87..=89 => Does::ConnectionLost,
        90..=93 => Does::ConnectionBack,
        94..=97 => {
            let tab = dice.one_of(&SettingsSection::ALL);
            Does::Tab(dice.percent(75).then_some(tab))
        }
        _ => Does::Looks(s, dice.percent(50)),
    }
}

// ---------------------------------------------------------------------------------------------
// The values, each name with values of its own type; 0 is an absent one where there is one.

fn text(v: u8, what: &str) -> Option<String> {
    (v > 0).then(|| format!("{what} {v}"))
}

fn texts(v: u8, what: &str) -> Vec<String> {
    (0..v).map(|n| format!("{what} {n}")).collect()
}

/// A list with one entry for each text.
fn each<T>(v: u8, what: &str, entry: impl FnMut(String) -> T) -> Vec<T> {
    texts(v, what).into_iter().map(entry).collect()
}

fn number(v: u8) -> Option<i64> {
    (v > 0).then_some(i64::from(v))
}

fn radio(v: u8) -> Option<RadioChoice> {
    Some(RadioChoice {
        model: text(v, "radio")?,
        kind: RadioKind::Cat,
        slices_offered: 1,
    })
}

fn level(v: u8) -> Vec<BandLevel> {
    texts(v, "band")
        .into_iter()
        .map(|band| BandLevel { band, drive_db: -3 })
        .collect()
}

fn log_qso(v: u8) -> LogQSO {
    LogQSO {
        contact_id: format!("contact {v}"),
        station_letter: "A".into(),
        call: "K1ABC".into(),
        qso_date: "20261220".into(),
        time_on: "120000".into(),
    }
}

fn display(waterfall_rows: WaterfallRows) -> DisplaySettings {
    DisplaySettings {
        theme: DisplaySettings::THEME,
        waterfall_rows,
        zero_db: DisplaySettings::ZERO_DB,
        gain_db: DisplaySettings::GAIN_DB,
        speed: DisplaySettings::SPEED,
        flatten: DisplaySettings::FLATTEN,
        spectrum_line: DisplaySettings::SPECTRUM_LINE,
        signal_height_px: None,
        distance_in_miles: DisplaySettings::DISTANCE_IN_MILES,
        alert_sound: DisplaySettings::ALERT_SOUND,
        alert_notification: DisplaySettings::ALERT_NOTIFICATION,
        tx_messages_to_rx_frequency: DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
        show_fox_codes: DisplaySettings::SHOW_FOX_CODES,
        waterfall_callsigns: DisplaySettings::WATERFALL_CALLSIGNS,
    }
}

fn activity(v: u8) -> Activity {
    [Activity::None, Activity::Hound, Activity::FieldDay][usize::from(v)]
}

/// A value of the ShackUI; none for the two that have a step of their own.
fn shack_value(name: ShackValueName, v: u8) -> Option<ShackValue> {
    use ShackValue as V;
    use ShackValueName as N;
    let on = v == 1;
    Some(match name {
        N::AttachedLetters | N::DisplaySettings => return None,
        N::ShackClosing => V::ShackClosing(on),
        N::AudioDrives => V::AudioDrives(level(v)),
        N::ToneLevel => V::ToneLevel(number(v)),
        N::TuneLevels => V::TuneLevels(level(v)),
        N::TxPowers => V::TxPowers(
            texts(v, "band")
                .into_iter()
                .map(|band| BandPower {
                    band,
                    power_pct: 50,
                })
                .collect(),
        ),
        N::LevelMode => V::LevelMode(if on {
            LevelMode::Manual
        } else {
            LevelMode::Automatic
        }),
        N::Finding => V::Finding(on),
        N::Result => V::Result((v > 0).then_some(LevelResult::LevelSet)),
        N::Meters => V::Meters((v > 0).then_some(MeterReadings {
            alc: None,
            po_pct: Some(i64::from(v)),
            swr_times_ten: None,
        })),
        N::Warnings => V::Warnings(vec![LevelWarning::AlcHigh; usize::from(v)]),
        N::RadioNotReady => V::RadioNotReady(vec![RadioNotReady::CannotKey; usize::from(v)]),
        N::RetryAfterMs => V::RetryAfterMs(number(v)),
        N::RadioFound => V::RadioFound(radio(v)),
        N::RadioDiffers => V::RadioDiffers(on),
        N::NoRadio => V::NoRadio(on),
        N::SlicesOffered => V::SlicesOffered(i64::from(v)),
        N::SlicesLost => V::SlicesLost(LETTERS[..usize::from(v)].to_vec()),
        N::CurrentTimeMs => V::CurrentTimeMs(CurrentTimeMs(T0 + i64::from(v))),
        N::TimeCondition => V::TimeCondition(if on {
            ShackTimeCondition::Synchronized
        } else {
            ShackTimeCondition::Unsynchronized
        }),
        N::LotwUploadFailures => {
            V::LotwUploadFailures(each(v, "HB9BL", |callsign| LoTWUploadFailure {
                callsign,
                cause: LoTWUploadCause::TqslNotFound,
                not_sent: 1,
            }))
        }
        N::LogsWithoutStationLocation => {
            V::LogsWithoutStationLocation(each(v, "HB9BL", |callsign| LogWithoutStationLocation {
                callsign,
                not_sent: 1,
            }))
        }
        N::LotwNotSigned => V::LotwNotSigned(each(v, "HB9BL", |callsign| LoTWNotSigned {
            callsign,
            count: 1,
        })),
        N::LotwNotSignedQsos => V::LotwNotSignedQsos(each(v, "K1ABC", |call| LoTWNotSignedQSO {
            callsign: "HB9BLA".into(),
            call,
            qso_date: "20261220".into(),
            time_on: "120000".into(),
            band: None,
            mode: "FT8".into(),
        })),
        N::LogFileRead => V::LogFileRead((v > 0).then_some(LogFileRead::RecordsRead)),
        N::UnreadableCallsignLogs => V::UnreadableCallsignLogs(texts(v, "log")),
        N::NotLoggedQsos => V::NotLoggedQsos((0..v).map(log_qso).collect()),
        N::Callsign => V::Callsign(format!("HB9BL{v}")),
        N::GridLocator => V::GridLocator(format!("JN4{v}")),
        N::OperatingStrategies => V::OperatingStrategies(
            builtin_operating_strategies()
                .into_iter()
                .take(usize::from(v))
                .collect(),
        ),
        N::Contests => V::Contests(contest_table().into_iter().take(usize::from(v)).collect()),
        N::SelectedContest => V::SelectedContest(Box::new(
            (v > 0)
                .then(|| contest_table().into_iter().nth(usize::from(v)))
                .flatten(),
        )),
        N::ContestSelectedAt => V::ContestSelectedAt(text(v, "time")),
        N::SelectionEnd => V::SelectionEnd((v > 0).then_some(SelectionEnd::ContestLeftOut)),
        N::WorkingFrequencies => V::WorkingFrequencies(each(v, "band", |band| WorkingFrequency {
            operating_mode: OperatingMode::Ft8,
            band,
            dial_frequency_hz: 14_074_000,
        })),
        N::AnswerCallers => V::AnswerCallers(if on {
            AnswerCallers::Always
        } else {
            AnswerCallers::AfterCq
        }),
        N::FoxVerificationUrl => V::FoxVerificationUrl(format!("url {v}")),
        N::EnableAp => V::EnableAp(on),
        N::DecodeDepth => V::DecodeDepth(if on {
            DecodeDepth::Deep
        } else {
            DecodeDepth::Fast
        }),
        N::SuperFoxTolerance => V::SuperFoxTolerance(i64::from(v)),
        N::Split => V::Split(if on {
            SplitOperation::Rig
        } else {
            SplitOperation::NoSplit
        }),
        N::RememberTuneLevel => V::RememberTuneLevel(on),
        N::MostWantedListInUse => {
            V::MostWantedListInUse(text(v, "date").map(|date| MostWantedListDate { date }))
        }
        N::ShackContinent => V::ShackContinent((v > 0).then_some(Continent::Eu)),
        N::CqWords => V::CqWords(texts(v, "word")),
        N::CabrilloHeader => V::CabrilloHeader(Box::new(CabrilloHeader {
            location: text(v, "location"),
            contest_name: None,
            header_callsign: None,
            category_operator: None,
            category_transmitter: None,
            category_power: None,
            category_assisted: None,
            category_band: None,
            claimed_score: None,
            operators: None,
            club: None,
            operator_name: None,
            address1: None,
            address2: None,
        })),
        N::OperatorCallsign => V::OperatorCallsign(text(v, "operator")),
        N::QsoComment => V::QsoComment(text(v, "comment")),
        N::RetainQsoComment => V::RetainQsoComment(on),
        N::RetainTxPower => V::RetainTxPower(on),
        N::RetainPropagationMode => V::RetainPropagationMode(on),
        N::Radio => V::Radio(radio(v)),
        N::SliceCount => V::SliceCount(i64::from(v)),
        N::GuiClient => V::GuiClient(text(v, "client")),
        N::StationUIPlaces => V::StationUIPlaces(
            (0..v)
                .map(|at| StationUIPlace {
                    station_letter: letter_name(LETTERS[usize::from(at)]).into(),
                    detached: true,
                    window_place: None,
                })
                .collect(),
        ),
        N::StationUIShown => V::StationUIShown(text(v, "station")),
        N::SettingsDirectory => V::SettingsDirectory(text(v, "directory")),
        N::RunDirectory => V::RunDirectory(RunDirectory {
            path: text(v, "directory"),
            missing: false,
        }),
        N::SettingsQuestion => V::SettingsQuestion(if on {
            SettingsQuestion::Open
        } else {
            SettingsQuestion::None
        }),
        N::QuestionDirectory => V::QuestionDirectory(text(v, "directory")),
        N::PskSpotsRead => V::PskSpotsRead(on),
        N::PskSpotsBroker => V::PskSpotsBroker(text(v, "broker")),
        N::ReceptionReportsSent => V::ReceptionReportsSent(on),
        N::Revision => V::Revision(i64::from(v)),
        N::StrategiesRevision => V::StrategiesRevision(i64::from(v)),
        N::UnusableSaved => V::UnusableSaved(vec![SavedPart::ContestFile; usize::from(v)]),
        N::MostWantedAttribution => V::MostWantedAttribution(format!("attribution {v}")),
        N::CountryFileStatus => V::CountryFileStatus(CountryFileStatus {
            source: CountryFileSource::Bundled,
            version: text(v, "version"),
            dxcc_entity_count: i64::from(v),
            dxcc_entity_names: texts(v, "entity"),
        }),
        N::InputAudioEndpoint => V::InputAudioEndpoint(text(v, "input")),
        N::OutputAudioEndpoint => V::OutputAudioEndpoint(text(v, "output")),
        N::AudioEndpoints => V::AudioEndpoints(each(v, "endpoint", |id| AudioEndpointEntry {
            label: id.clone(),
            id,
            name: None,
            direction: AudioDirection::Input,
            present: true,
            radio_model: None,
        })),
        N::AudioEndpointFailure => {
            V::AudioEndpointFailure((v > 0).then_some(AudioEndpointFailure::AudioUnavailable))
        }
        N::FlexRadioAddress => V::FlexRadioAddress(text(v, "address")),
        N::FlexDiscoveryAddress => V::FlexDiscoveryAddress(text(v, "address")),
        N::FlexRegisterPort => V::FlexRegisterPort(number(v)),
        N::UdpTargets => V::UdpTargets(each(v, "address", |address| UDPTarget {
            address,
            port: 2237,
            enabled: true,
            messages: Vec::new(),
            multicast_ttl: 1,
            multicast_interface: None,
        })),
        N::TqslPath => V::TqslPath(text(v, "path")),
        N::LotwStationLocations => {
            V::LotwStationLocations(each(v, "location", |name| LoTWStationLocation {
                callsign: "HB9BLA".into(),
                name,
            }))
        }
        N::WebBind => V::WebBind(format!("bind {v}")),
        N::WebOrigin => V::WebOrigin(text(v, "origin")),
    })
}

/// A value of a StationUI; none for those that have a step of their own or never change.
fn station_value(name: StationValueName, v: u8) -> Option<StationValue> {
    use StationValue as V;
    use StationValueName as N;
    let on = v == 1;
    Some(match name {
        N::StationLetter | N::Band | N::OperatingMode => return None,
        N::ActivityInForce => V::ActivityInForce(activity(v)),
        N::AutoOn => V::AutoOn(on),
        N::OffReason => V::OffReason((v > 0).then_some(OffReason::OffByOperator)),
        N::EmergencyHaltCause => V::EmergencyHaltCause((v > 0).then_some(HaltCause::OperatorAsked)),
        N::TransmitCondition => V::TransmitCondition(if on {
            TransmitCondition::On
        } else {
            TransmitCondition::Off
        }),
        N::SliceLive => V::SliceLive(on),
        N::OnAir => V::OnAir(on),
        N::HoundVerified => V::HoundVerified(on),
        N::FoxVerificationResult => {
            V::FoxVerificationResult(each(v, "call", |fox_callsign| FoxVerificationResult {
                result: FoxCheckResult::Verified,
                fox_callsign,
                period_start_ms: T0,
                offset_hz: 750,
            }))
        }
        N::MessageToSend => V::MessageToSend(text(v, "message")),
        N::CallsCq => V::CallsCq(on),
        N::OtherCallsign => V::OtherCallsign(text(v, "call")),
        N::BusyWith => V::BusyWith(text(v, "call")),
        N::HoundLimitReached => V::HoundLimitReached(on),
        N::SelectedStrategy => V::SelectedStrategy(Box::new(
            builtin_operating_strategies().remove(usize::from(v)),
        )),
        N::SpecialActivity => V::SpecialActivity(activity(v)),
        N::QsoExchange => V::QsoExchange(text(v, "exchange")),
        N::TxPower => V::TxPower(text(v, "power")),
        N::PropagationMode => V::PropagationMode(text(v, "mode")),
        N::IgnoreList => V::IgnoreList(texts(v, "call")),
        N::OwnContinent => V::OwnContinent((v > 0).then_some(Continent::Eu)),
        N::OperatorAlertHistory => {
            V::OperatorAlertHistory(each(v, "call", |callsign| OperatorAlertEntry {
                id: 1,
                period_start_ms: T0,
                message_text: format!("CQ {callsign}"),
                callsign,
                selection_name: "selection".into(),
                band: None,
                operating_mode: wsjt_rust_ranking::settings::OperatingMode::Ft8,
                calls_own_station: false,
                snr_db: -7,
                dxcc_entity_name: None,
                sound: None,
            }))
        }
        N::HeardBy => V::HeardBy(texts(v, "call")),
        N::HeardByCount => V::HeardByCount((v > 0).then_some(usize::from(v))),
        N::HeardByReceivers => V::HeardByReceivers(
            texts(v, "call")
                .into_iter()
                .map(|callsign| SpotReceiver {
                    callsign,
                    grid_square: None,
                    spot_seconds: T0 / 1000,
                    snr_db: None,
                })
                .collect(),
        ),
        N::OtherStationHearing => {
            V::OtherStationHearing(text(v, "call").map(|callsign| OtherStationHearing {
                callsign,
                condition: HearingCondition::Heard,
                spot_seconds: None,
                snr_db: None,
            }))
        }
        N::FeedCondition => V::FeedCondition(if on {
            FeedCondition::Connected
        } else {
            FeedCondition::Connecting
        }),
        N::ReceptionReportLost => V::ReceptionReportLost(on),
        N::FreeSlotStatus => V::FreeSlotStatus((v > 0).then(|| FreeSlotStatus {
            slots: vec![FreeSlot {
                lo_hz: 500,
                hi_hz: 500 + i64::from(v),
            }],
            grid_offsets: Vec::new(),
        })),
        N::RxOffset => V::RxOffset(1500 + i64::from(v)),
        N::ReceiveLevelDb => V::ReceiveLevelDb((v > 0).then_some(i32::from(v))),
        N::LevelMark => V::LevelMark((v > 0).then_some(LevelMark::Low)),
        N::ReceiveReady => V::ReceiveReady(on),
        N::TxOffset => V::TxOffset(1500.0 + f64::from(v)),
        N::TuneOn => V::TuneOn(on),
        N::TuneRemainingSeconds => V::TuneRemainingSeconds(i64::from(v)),
        N::Refusal => V::Refusal((v > 0).then_some(TransmissionRefusal::AutoOn)),
        N::TransmitterRefusal => {
            V::TransmitterRefusal((v > 0).then_some(TransmitterRefusal::RadioNotReady))
        }
        N::PeriodGonePct => V::PeriodGonePct(i64::from(v)),
        N::WaitReason => V::WaitReason((v > 0).then_some(WaitReason::OffBand)),
        N::Left => V::Left(text(v, "call").map(|other_callsign| Leaving {
            other_callsign,
            leave_reason: LeaveReason::Repetitions,
        })),
        N::RetryPauses => V::RetryPauses(
            texts(v, "call")
                .into_iter()
                .map(|other_callsign| RetryPause {
                    other_callsign,
                    band: None,
                    operating_mode: wsjt_rust_ranking::settings::OperatingMode::Ft8,
                    end_ms: T0,
                })
                .collect(),
        ),
        N::LeaveCount => V::LeaveCount((v > 0).then_some(LeaveCount {
            remaining: i64::from(v),
        })),
        N::CqPauseLeft => V::CqPauseLeft(number(v)),
        N::TxChoice => V::TxChoice(number(v).map(|tx_offset_hz| TxChoice {
            tx_offset_hz,
            level_db: i32::from(v),
        })),
        N::UdpConditions => V::UdpConditions(each(v, "address", |address| UDPTargetCondition {
            address,
            port: 2237,
            condition: UDPCondition::SendFailed,
        })),
        N::ActualDialFrequency => {
            V::ActualDialFrequency((v > 0).then_some(14_074_000.0 + f64::from(v)))
        }
        N::ActualAttenuatorDb => V::ActualAttenuatorDb(number(v)),
        N::ActualPreamp => V::ActualPreamp(number(v)),
        N::ValueNotSetBack => V::ValueNotSetBack(on),
        N::AttenuatorRefusal => {
            V::AttenuatorRefusal((v > 0).then_some(AttenuatorRefusal::NotTaken))
        }
        N::BandRefusal => V::BandRefusal((v > 0).then_some(BandRefusal::OnAir)),
        N::BandOffers => V::BandOffers(
            texts(v, "band")
                .into_iter()
                .map(|band| BandOffer {
                    band,
                    dial_frequency_hz: 14_074_000,
                    desired: false,
                })
                .collect(),
        ),
        N::RadioAbilities => V::RadioAbilities(vec![RadioAbility::Split; usize::from(v)]),
        N::AudioCondition => V::AudioCondition(if on {
            AudioCondition::AudioRunning
        } else {
            AudioCondition::AudioOpening
        }),
    })
}

/// A band; it is absent where the radio names none.
fn band(v: u8) -> StationValue {
    StationValue::Band([None, Some("20m".into()), Some("40m".into())][usize::from(v)].clone())
}

fn mode(ft4: bool) -> StationValue {
    StationValue::OperatingMode(if ft4 {
        OperatingMode::Ft4
    } else {
        OperatingMode::Ft8
    })
}

// ---------------------------------------------------------------------------------------------
// An OwnStation, with what ranking gives its StationUI.

/// A decoded message as ranking keeps it, with what it says of it now.
struct Heard {
    message: DecodedMessage,
    /// Its RankedMessages in the order in which they are given by themselves.
    order: Vec<Option<DXpeditionAddressee>>,
    /// Counts the changes of its grey and its highlight.
    look: u32,
    /// Counts the changes that ranking does not give by themselves.
    facts: u32,
}

struct InventedStation {
    letter: StationLetter,
    ui: StationUI,
    ends: Rc<UiEnds<StationAct, UiChange>>,
    place: StationPlace,
    begun: bool,
    /// It has shown its first values.
    given: bool,
    items_changed: bool,
    /// The number of the period it receives now.
    period: i64,
    next_number: u32,
    first_number: u32,
    kept: Vec<Heard>,
    /// Kept is what it hears while the receiver is ready.
    ready: bool,
    drops: u32,
    /// The latest PeriodDecoded, with the drops before it.
    latest: Option<(PeriodDecoded, u32)>,
    tally: Option<u32>,
    highlight: u32,
    /// The rows it has given Rx Frequency since the last change to another band.
    rows: usize,
    /// The last band it had, as `band` takes it; 0 until the first one.
    last_band: u8,
    /// When it came to that band from another one.
    band_since_ms: Option<i64>,
    /// What of OCCURS it has given.
    notes: Vec<&'static str>,
}

impl InventedStation {
    fn new(letter: StationLetter) -> Self {
        let ends = Rc::<UiEnds<StationAct, UiChange>>::default();
        let transmit = TransmitValues {
            halts: 0,
            tx_offset_hz: 1500.0,
            on_air: false,
            refusal: None,
            transmitter_refusal: None,
            tune_on: false,
            tune_remaining_seconds: 0,
            period_gone_pct: 0,
        };
        InventedStation {
            letter,
            ui: StationUI::new(StationUISeams {
                owners: Box::new(StationUiEnds(letter, Rc::clone(&ends))),
                links: Box::new(StationUiEnds(letter, Rc::clone(&ends))),
            }),
            ends,
            place: StationPlace::new(channel().0, transmit),
            begun: false,
            given: false,
            items_changed: false,
            period: 0,
            next_number: 0,
            first_number: 0,
            kept: Vec::new(),
            ready: true,
            drops: 0,
            latest: None,
            tally: None,
            highlight: 0,
            rows: 0,
            last_band: 0,
            band_since_ms: None,
            notes: Vec::new(),
        }
    }

    /// Its first values, as StationThread::begin gives them; the others are not given yet.
    fn begin(&mut self) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        self.value(StationValue::StationLetter(self.letter));
        self.value(mode(false));
        self.rx_frequency_band(1);
        self.value(band(1));
        for name in [
            StationValueName::AutoOn,
            StationValueName::BusyWith,
            StationValueName::PeriodGonePct,
        ] {
            station_value(name, 0)
                .into_iter()
                .for_each(|v| self.value(v));
        }
        self.new_source(false);
    }

    /// Gives the StationUI a value where it is another than before, as StationThread does.
    fn value(&mut self, value: StationValue) {
        if self.ui.shown().0.contains(&&value) {
            return;
        }
        self.items_changed |= matches!(
            value,
            StationValue::Band(_) | StationValue::OperatingMode(_)
        );
        self.ui.value(value);
    }

    /// Tells Rx Frequency the band where it is another than before, as StationThread::own_changed does:
    /// before the items and the value that come of the change. It changes within the period being
    /// received, so that what is decoded of that period later is of the former band.
    fn rx_frequency_band(&mut self, v: u8) {
        let value = band(v);
        if self.ui.shown().0.contains(&&value) {
            return;
        }
        let StationValue::Band(name) = value else {
            unreachable!("`band` gives a band");
        };
        let now = self.start_ms() + PERIOD_MS / 3;
        if v > 0 {
            if self.last_band > 0 && self.last_band != v {
                if self.rows > 0 {
                    self.notes
                        .push("a change of band with rows in Rx Frequency");
                }
                self.rows = 0;
                self.band_since_ms = Some(now);
            }
            self.last_band = v;
        }
        self.items_changed = true;
        self.ui
            .rx_frequency_band(name.as_deref(), CurrentTimeMs(now));
    }

    /// Whether the item gets a row in Rx Frequency.
    fn has_row(&mut self, item: &StationItem) -> bool {
        match item {
            StationItem::DecodedMessage(message) => {
                let since = self.band_since_ms;
                let is_late = since.is_some_and(|since| message.period_start_ms < since);
                if is_late {
                    self.notes
                        .push("a message of the former band decoded after the change");
                }
                !is_late
            }
            StationItem::SentMessage(_) => true,
            _ => false,
        }
    }

    fn item(&mut self, item: StationItem) {
        self.items_changed |= !matches!(
            item,
            StationItem::QsoKept(_) | StationItem::QsoInLogAlready(_) | StationItem::SpectrumRow(_)
        );
        if self.has_row(&item) {
            self.rows += 1;
            if self.rows > rx_frequency_rows::AT_OPENING {
                self.notes.push("more rows than an opening gives");
            }
        }
        self.ui.item(item);
    }

    /// What the program gives the pages of it, as StationThread::show does.
    fn show(&mut self, hub: &Hub) {
        let changes = self.ends.shown.take();
        let items = std::mem::take(&mut self.items_changed)
            .then(|| self.ui.shown().1.into_iter().cloned().collect());
        if !changes.is_empty() || items.is_some() {
            self.given = true;
            hub.station_changed(self.letter, &self.place, changes, items);
        }
    }

    fn start_ms(&self) -> i64 {
        T0 + PERIOD_MS * self.period
    }

    fn ranked(
        &self,
        heard: &Heard,
        dxpedition_addressee: Option<DXpeditionAddressee>,
    ) -> RankedMessage {
        let grey = heard.look % 3 == 1;
        RankedMessage {
            decoded_message: heard.message.clone(),
            dxpedition_addressee,
            ranking_class: Some(if grey {
                RankingClass::Confirmed
            } else {
                RankingClass::CallsCQ
            }),
            rank: None,
            result_kind: None,
            grey,
            why: grey.then(|| format!("worked before, {}", heard.look)),
            contest_result: None,
            dxcc_entity: None,
            grid_distance: None,
            grid_square: (heard.facts % 2 == 1).then(|| "JO62".into()),
            flags: vec![NotWorkedBeforeFlag::NotWorkedBeforeGrid; heard.facts as usize % 3],
            callsign_standing: None,
            highlight: (heard.look.is_multiple_of(2))
                .then(|| format!("#ff66{:02}", self.highlight % 100)),
            highlight_class: (heard.look.is_multiple_of(2)).then_some(HighlightClass::Cq),
        }
    }

    fn by_itself(&mut self, at: usize) {
        let heard = &self.kept[at];
        let order = heard.order.iter();
        let given: Vec<_> = order.map(|a| self.ranked(heard, *a)).collect();
        for ranked in given {
            self.item(StationItem::RankedMessage(Box::new(ranked)));
        }
    }

    fn decodes(&mut self, hears: &[Hears]) {
        use DXpeditionAddressee::{FirstCallsign, SecondCallsign};
        let from = self.kept.len();
        for hears in hears {
            let number = self.next_number;
            self.next_number += 1;
            let content = match hears.dxpedition {
                Some(_) => format!("K1ABC RR73; W9XYZ <KH1/KH7Z> {:+03}", number % 20),
                None => format!("CQ K{number}ABC FN42"),
            };
            let order = match hears.dxpedition {
                Some(false) => vec![Some(FirstCallsign), Some(SecondCallsign)],
                Some(true) => vec![Some(SecondCallsign), Some(FirstCallsign)],
                None => vec![None],
            };
            let message = DecodedMessage {
                content,
                frequency_hz: 600.0,
                period_start_ms: self.start_ms(),
                snr_db: -7,
                dt_s: 0.2,
                a_priori: None,
                low_confidence: false,
                family: None,
                fields: None,
                message_number: number,
                for_rx_frequency: hears.rx_frequency,
            };
            if hears.dxpedition == Some(true) {
                self.notes
                    .push("a DXpedition message with the SecondCallsign first");
            }
            if hears.rx_frequency {
                let row = message.clone().convert();
                self.item(StationItem::DecodedMessage(Box::new(row)));
            }
            self.kept.push(Heard {
                message,
                order,
                look: number,
                facts: 0,
            });
        }
        for at in from..self.kept.len() {
            self.by_itself(at);
        }
        if !self.ready {
            self.kept.truncate(from);
        }
    }

    /// The kept messages of the latest period, by their places.
    fn span(&self) -> Vec<usize> {
        let Some((period, _)) = self.latest.filter(|(_, drops)| *drops == self.drops) else {
            return Vec::new();
        };
        let numbers = period.first_number..period.next_number;
        let is_in = |heard: &Heard| numbers.contains(&heard.message.message_number);
        (0..self.kept.len())
            .filter(|at| is_in(&self.kept[*at]))
            .collect()
    }

    /// Two bits for each message of the latest period say what is another of it now: 1 its grey or
    /// its highlight, 3 only what ranking does not give by itself.
    fn change(&mut self, changed: u64) {
        for (nth, at) in self.span().into_iter().enumerate() {
            match (changed >> (2 * nth as u32 % 64)) & 3 {
                1 => {
                    self.kept[at].look += 1;
                    self.by_itself(at);
                }
                3 => self.kept[at].facts += 1,
                _ => {}
            }
        }
    }

    /// The RankedList of the latest period, in the order of the rank; none before the first one.
    fn list(&mut self) {
        let Some((period_decoded, drops)) = self.latest else {
            return;
        };
        if drops != self.drops {
            self.notes.push("a RankedList again without its messages");
        }
        let tally = self.tally.map(|qsos| ContestTally {
            qsos,
            multipliers: 1,
            points: u64::from(qsos),
            score: u64::from(qsos),
        });
        let mut ranked_messages = Vec::new();
        for at in self.span() {
            let heard = &self.kept[at];
            ranked_messages.extend(heard.order.iter().map(|a| self.ranked(heard, *a)));
        }
        // An order of its own, which alters with the messages.
        ranked_messages.sort_by_key(|ranked| {
            let number = ranked.decoded_message.message_number;
            let second = ranked.dxpedition_addressee == Some(DXpeditionAddressee::SecondCallsign);
            (ranked.grey, number * 7 % 5, second != (number % 2 == 0))
        });
        for (rank, ranked) in (0..).zip(&mut ranked_messages) {
            ranked.rank = Some(rank);
            if ranked.grey {
                continue;
            }
            ranked.result_kind = Some(RankingResultKind::Candidate);
            ranked.why = Some(format!("new grid, {rank}"));
            ranked.contest_result = tally.map(|_| ContestRankingResult {
                duplicate_qso: false,
                new_multiplier: rank == 0,
                points: Some(1),
            });
        }
        self.item(StationItem::RankedList(Box::new(RankedList {
            period_decoded,
            ranked_messages,
            off_band: false,
            tally,
        })));
    }

    fn period_ends(&mut self, transmit_period: bool, decoded_late: bool, changed: u64, gap: u8) {
        if !self.ready {
            // Receive gives no PeriodDecoded without a source; the next one begins anew.
            self.period += 1 + i64::from(gap);
            return;
        }
        let period = PeriodDecoded {
            period_start_ms: self.start_ms(),
            first_number: self.first_number,
            next_number: self.next_number,
            complete: true,
            transmit_period,
            decoded_late,
        };
        self.latest = Some((period, self.drops));
        for (occurs, what) in [
            (transmit_period, "a period transmitted in"),
            (decoded_late, "a period decoded late"),
            (
                !transmit_period && self.span().is_empty(),
                "a period without a row",
            ),
        ] {
            if occurs {
                self.notes.push(what);
            }
        }
        self.change(changed);
        self.list();
        self.kept
            .retain(|heard| heard.message.message_number >= period.first_number);
        self.first_number = self.next_number;
        self.period += 1 + i64::from(gap);
    }

    fn drop_kept(&mut self) {
        self.kept.clear();
        self.drops += 1;
    }

    fn new_source(&mut self, same_period: bool) {
        self.drop_kept();
        self.ready = true;
        self.next_number = 0;
        self.first_number = 0;
        if same_period && self.period > 0 {
            self.period -= 1;
        }
        self.ui.new_source();
        self.items_changed = true;
    }

    /// A row of the waterfall.
    fn row(detailed: bool) -> StationItem {
        if detailed {
            StationItem::DetailedSpectrumRow(Box::new(DetailedSpectrumRow {
                first_sample: 0,
                levels: [0; 1024],
                transmit_period: false,
                period_start_ms: T0,
            }))
        } else {
            StationItem::SpectrumRow(SpectrumRow {
                first_sample: 0,
                levels: [0; 128],
                transmit_period: false,
            })
        }
    }
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// A value that waits in a feed, as it was when it began to wait and as it is now.
struct Waits {
    own_station: Option<StationLetter>,
    name: &'static str,
    of_tab: bool,
    first: Json,
    latest: Json,
}

/// The socket of a page, as page_socket::run keeps it.
struct Socket {
    feed: PageFeed,
    changes: Receiver<Arc<UiChange>>,
    now: i64,
    tab: Option<SettingsSection>,
    waits: Vec<Waits>,
    /// The values that went after they had changed while they waited.
    newer_went: Vec<(Option<StationLetter>, &'static str)>,
}

impl Socket {
    fn open(hub: &Hub) -> Self {
        let (sender, changes) = channel();
        let shown = hub.follow(sender);
        let shown = shown.iter().flat_map(|change| Shown::of(change)).collect();
        Socket {
            feed: PageFeed::new("1", "build", shown),
            changes,
            now: 0,
            tab: None,
            waits: Vec::new(),
            newer_went: Vec::new(),
        }
    }

    /// Notes a value that begins to wait, or changes while it waits.
    fn note_waits(&mut self, shown: &Shown) {
        let (own_station, name, of_tab, value) = match shown {
            Shown::Value(own_station, name, value) => (*own_station, *name, false, value),
            Shown::OfTab(section, name, value) if self.tab == Some(*section) => {
                (None, *name, true, value)
            }
            Shown::OwnStation(letter, false) => {
                self.waits.retain(|one| one.own_station != Some(*letter));
                return;
            }
            _ => return,
        };
        let mut waits = self.waits.iter_mut();
        match waits.find(|one| (one.own_station, one.name) == (own_station, name)) {
            Some(one) => one.latest = value.clone(),
            None => self.waits.push(Waits {
                own_station,
                name,
                of_tab,
                first: value.clone(),
                latest: value.clone(),
            }),
        }
    }

    /// Notes the values that go with a message.
    fn note_goes(&mut self, message: &ServerMessage) {
        let mut newer_went = Vec::new();
        self.waits.retain(|one| {
            let goes = match message {
                ServerMessage::Values {
                    own_station,
                    values,
                } => {
                    *own_station == one.own_station
                        && values.iter().any(|(name, _)| *name == one.name)
                }
                ServerMessage::StationTick { .. } => [
                    ShackValueName::CurrentTimeMs.as_str(),
                    StationValueName::PeriodGonePct.as_str(),
                ]
                .contains(&one.name),
                _ => false,
            };
            if goes && one.first != one.latest {
                newer_went.push((one.own_station, one.name));
            }
            !goes
        });
        self.newer_went.extend(newer_went);
    }

    /// Takes what the page asks for, as page_socket::run does.
    fn take_text(&mut self, text: &str, hub: &Hub) {
        let ClientMessage { id, request } =
            ClientMessage::read(text).expect("the page sends what the program reads");
        match request {
            ClientRequest::Spectrum(own_station, spectrum) => {
                // The refusal of an OwnStation that is not there shows nothing on the page.
                if hub.has_station(own_station) {
                    self.feed.subscribe(id, own_station, spectrum);
                }
            }
            ClientRequest::Settings(section) => {
                self.tab = section;
                self.waits.retain(|one| !one.of_tab);
                self.feed.open_tab(id, section);
            }
        }
    }

    fn take_changes(&mut self) {
        while let Ok(change) = self.changes.try_recv() {
            if !self.feed.passes_over(&change) {
                for shown in Shown::of(&change) {
                    self.note_waits(&shown);
                    self.feed.change(shown);
                }
            }
        }
    }

    /// The messages that are due now, at most so many, each as a line that begins with `mark`. Gives
    /// the OwnStations whose rows are among them.
    fn send(&mut self, most: usize, mark: char, out: &mut String) -> Vec<StationLetter> {
        let mut rows = Vec::new();
        for _ in 0..most {
            let message = match self.feed.next(self.now, || T0) {
                None => break,
                Some(Next::Silent) => panic!("the page answers every ping"),
                Some(Next::Heartbeat) => {
                    self.feed.ping_answered(self.now);
                    ServerMessage::Heartbeat
                }
                Some(Next::Message(message)) => message,
            };
            if let ServerMessage::Item {
                own_station, name, ..
            } = &message
            {
                if [
                    StationItemName::SpectrumRow.as_str(),
                    StationItemName::DetailedSpectrumRow.as_str(),
                ]
                .contains(name)
                {
                    rows.push(*own_station);
                    // The page keeps no row.
                    continue;
                }
            }
            self.note_goes(&message);
            out.push(mark);
            out.push_str(&message.text());
            out.push('\n');
        }
        rows
    }

    /// All that waits, and a station.tick after it.
    fn send_all(&mut self, mark: char, out: &mut String) -> Vec<StationLetter> {
        self.take_changes();
        let mut rows = self.send(usize::MAX, mark, out);
        self.now += ALL_DUE_MS;
        rows.extend(self.send(usize::MAX, mark, out));
        rows
    }
}

/// A rule that does not hold, and what was seen.
#[derive(Debug, Clone)]
struct Broken {
    rule: String,
    what: String,
}

/// How often there was something to judge, by its name.
type Seen = BTreeMap<&'static str, u64>;

const WHILE_LOST: &str = "changed while the connection was lost";
const WHILE_WAITING: &str = "changed while an older change of it waited to go";

/// How often a comparison could show a fault of one value: how it changed, the UI and its name.
type Judged = BTreeMap<(&'static str, String), u64>;

/// A value by its UI and its name, as node writes it too.
fn value_of(is_station: bool, name: &str) -> String {
    let ui = if is_station { "StationUI" } else { "ShackUI" };
    format!("{ui} {name}")
}

struct Play<'a> {
    id: usize,
    steps: &'a [Step],
    at: usize,
    hub: Hub,
    shack: ShackUI,
    shack_ends: Rc<UiEnds<wsjt_rust_ui::ShackAct, ShackValue>>,
    own_stations: [Option<InventedStation>; 3],
    /// The one that had the letter before.
    gone: [Option<InventedStation>; 3],
    open: Option<Socket>,
    /// The page opened now; there while the two are compared.
    opened_now: Option<Socket>,
    /// What the open page and the one opened now have sent, not taken yet.
    asks: Vec<String>,
    asks_now: Vec<String>,
    tab: Option<SettingsSection>,
    attached: u8,
    rows: WaterfallRows,
    in_view: [bool; 3],
    /// What goes to node with the next batch.
    waits: String,
    broken: Option<Broken>,
    done: bool,
    seen: Seen,
    judged: Judged,
    /// The course in plain words, where asked for.
    tells: bool,
    log: Vec<String>,
}

impl<'a> Play<'a> {
    fn new(id: usize, steps: &'a [Step], tells: bool) -> Self {
        let ends = Rc::<UiEnds<wsjt_rust_ui::ShackAct, ShackValue>>::default();
        let mut play = Play {
            id,
            steps,
            at: 0,
            hub: Hub::default(),
            shack: ShackUI::new(ShackUISeams {
                owners: Box::new(ShackUiEnds(Rc::clone(&ends))),
                links: Box::new(ShackUiEnds(Rc::clone(&ends))),
            }),
            shack_ends: ends,
            own_stations: Default::default(),
            gone: Default::default(),
            open: None,
            opened_now: None,
            asks: Vec::new(),
            asks_now: Vec::new(),
            tab: None,
            attached: 0b001,
            rows: WaterfallRows::Detailed,
            in_view: [true; 3],
            waits: String::new(),
            broken: None,
            done: false,
            seen: Seen::new(),
            judged: Judged::new(),
            tells,
            log: Vec::new(),
        };
        // Of the other values none is given yet.
        for name in [
            ShackValueName::CurrentTimeMs,
            ShackValueName::RetryAfterMs,
            ShackValueName::QsoComment,
        ] {
            let value = shack_value(name, 0).expect("a value of a name without a step of its own");
            play.shack.value(value);
        }
        play.shack
            .value(ShackValue::DisplaySettings(display(play.rows)));
        play.attach();
        play.open = Some(Socket::open(&play.hub));
        play
    }

    fn saw(&mut self, what: &'static str) {
        *self.seen.entry(what).or_default() += 1;
    }

    fn show_shack(&mut self) {
        self.hub.shack_changed(self.shack_ends.shown.take());
    }

    fn attach(&mut self) {
        let letters = LETTERS
            .iter()
            .enumerate()
            .filter(|(at, _)| self.attached >> at & 1 == 1);
        let letters = letters.map(|(_, letter)| letter_name(*letter).to_owned());
        self.shack
            .value(ShackValue::AttachedLetters(letters.collect()));
        self.show_shack();
    }

    /// The feed of the open page takes what the page has sent.
    fn take_asks(&mut self) {
        for text in std::mem::take(&mut self.asks) {
            if let Some(open) = &mut self.open {
                open.take_text(&text, &self.hub);
            }
        }
    }

    /// The part of the next batch that is of this course.
    fn send(&mut self, out: &mut String) {
        out.push_str(&format!("@{}\n", self.id));
        out.push_str(&std::mem::take(&mut self.waits));
        if self.opened_now.is_some() {
            self.take_asks();
            self.compare(out);
            return;
        }
        let steps = self.steps;
        let Some(step) = steps.get(self.at) else {
            out.push_str("x\n");
            self.done = true;
            return;
        };
        self.at += 1;
        if !step.page_waits {
            self.take_asks();
        }
        if self.tells {
            self.log.push(in_words(step));
        }
        self.does(step, out);
        self.take_asks();
        let Some(open) = &mut self.open else {
            return;
        };
        match step.reaches {
            Reaches::Nothing => {}
            Reaches::Some(messages, ms) => {
                open.take_changes();
                open.now += ms;
                open.send(usize::from(messages), '>', out);
            }
            Reaches::All => {
                self.opened_now = Some(Socket::open(&self.hub));
                let tab = self.tab.map_or("", SettingsSection::as_str);
                out.push_str(&format!("f{tab}\n"));
                self.compare(out);
            }
        }
    }

    /// Hands both pages all that waits; they are compared where neither sends anything more.
    fn compare(&mut self, out: &mut String) {
        if let Some(open) = &mut self.open {
            open.send_all('>', out);
        }
        if let Some(now) = &mut self.opened_now {
            for text in std::mem::take(&mut self.asks_now) {
                now.take_text(&text, &self.hub);
            }
            now.send_all('<', out);
        }
        out.push_str("?\n");
    }

    /// The answer of node to `send`.
    fn takes(&mut self, line: &str) {
        let (mark, rest) = line.split_at(1);
        match mark {
            ">" => self.asks.push(rest.to_owned()),
            "<" => self.asks_now.push(rest.to_owned()),
            "+" => *self.judged.entry((WHILE_LOST, rest.into())).or_default() += 1,
            "=" => {
                self.saw("comparisons");
                let newer_went = self.open.as_mut().map(|open| open.newer_went.split_off(0));
                for (own_station, name) in newer_went.into_iter().flatten() {
                    let value = value_of(own_station.is_some(), name);
                    *self.judged.entry((WHILE_WAITING, value)).or_default() += 1;
                }
                if self.tab.is_some() {
                    self.saw("a tab of Settings open at a comparison");
                }
                self.opened_now = None;
                self.rows_arrive();
            }
            "!" => {
                let mut parts = rest.split('\t');
                let mut next = || parts.next().unwrap_or_default();
                let (what, place, open, now) = (next(), next(), next(), next());
                let rule = format!("{SAME}: {what}");
                let seen = format!(
                    "{place}\n     the open page:       {open}\n     a page opened now:   {now}"
                );
                let broken = self.broken.get_or_insert(Broken {
                    rule,
                    what: String::new(),
                });
                broken.what.push_str("\n  => ");
                broken.what.push_str(&seen);
                self.done = true;
            }
            _ => panic!("node answers with a line of the course: {line}"),
        }
    }

    /// Whether each OwnStation that is there gives its rows to the page, where the page shows it.
    fn rows_arrive(&mut self) {
        let detailed = match self.rows {
            WaterfallRows::Off => return,
            WaterfallRows::Detailed => true,
            WaterfallRows::Thin => false,
        };
        let mut wanted = Vec::new();
        for (at, own_station) in self.own_stations.iter().enumerate() {
            let is_shown = self.attached >> at & 1 == 1 && self.in_view[at];
            if let Some(own_station) = own_station.as_ref().filter(|s| s.given && is_shown) {
                let row = wsjt_rust_ui::SourcedItem {
                    source: None,
                    hidden: false,
                    sources: Vec::new(),
                    item: InventedStation::row(detailed),
                };
                let change = UiChange::StationItem(own_station.letter, row);
                self.hub.station_changed(
                    own_station.letter,
                    &own_station.place,
                    vec![change],
                    None,
                );
                wanted.push(own_station.letter);
            }
        }
        let Some(open) = self.open.as_mut().filter(|_| !wanted.is_empty()) else {
            return;
        };
        let arrived = open.send_all('>', &mut self.waits);
        self.saw("a row of the waterfall asked for");
        let missing: Vec<&str> = wanted
            .into_iter()
            .filter(|letter| !arrived.contains(letter))
            .map(letter_name)
            .collect();
        if !missing.is_empty() {
            self.broken = Some(Broken {
                rule: ROWS.into(),
                what: format!(
                    "\n  => no row of OwnStation {} reaches the open page",
                    missing.join(", ")
                ),
            });
            self.done = true;
        }
    }

    /// The OwnStation acts, where it is there, and shows it.
    fn own_station(&mut self, s: usize, held: bool, acts: impl FnOnce(&mut InventedStation)) {
        if let Some(own_station) = &mut self.own_stations[s] {
            own_station.begin();
            acts(own_station);
            for what in std::mem::take(&mut own_station.notes) {
                *self.seen.entry(what).or_default() += 1;
            }
            if !held {
                own_station.show(&self.hub);
            }
        }
    }

    fn does(&mut self, step: &Step, out: &mut String) {
        let held = step.held;
        match &step.does {
            Does::Comes(s, late) => {
                if self.own_stations[*s].is_none() {
                    self.hub.own_station(LETTERS[*s], true);
                    if let Some(gone) = self.gone[*s].as_mut().filter(|_| *late) {
                        gone.value(station_value(StationValueName::RxOffset, 2).expect("a value"));
                        gone.item(StationItem::SentMessage(sent(0)));
                        gone.show(&self.hub);
                    }
                    if self.gone[*s].is_some() {
                        self.saw("an OwnStation back");
                    }
                    self.own_stations[*s] = Some(InventedStation::new(LETTERS[*s]));
                    self.own_station(*s, held, |_| {});
                }
            }
            Does::Leaves(s) => {
                if let Some(own_station) = self.own_stations[*s].take() {
                    own_station.place.end();
                    self.hub.own_station(own_station.letter, false);
                    self.gone[*s] = Some(own_station);
                    self.saw("an OwnStation gone");
                }
            }
            Does::Attached(attached) => {
                self.attached = *attached;
                self.attach();
            }
            Does::WaterfallRows(rows) => {
                self.rows = *rows;
                self.shack
                    .value(ShackValue::DisplaySettings(display(*rows)));
                self.show_shack();
            }
            Does::ShackValue(name, v) => {
                if let Some(value) = shack_value(*name, *v) {
                    self.shack.value(value);
                    self.show_shack();
                }
            }
            Does::StationValue(s, name, v) => {
                if let Some(value) = station_value(*name, *v) {
                    self.own_station(*s, held, |own_station| own_station.value(value));
                }
            }
            Does::Decodes(s, hears) => {
                self.own_station(*s, held, |own_station| own_station.decodes(hears));
            }
            Does::PeriodEnds {
                own_station,
                changed,
                late,
                tally,
                gap,
            } => self.own_station(*own_station, held, |own_station| {
                own_station.tally = *tally;
                own_station.period_ends(false, *late, *changed, *gap);
            }),
            Does::Transmits(s) => self.own_station(*s, held, |own_station| {
                own_station.item(StationItem::SentMessage(sent(own_station.period)));
                own_station.period_ends(true, false, 0, 0);
            }),
            Does::LogChanges(s, tally) => self.own_station(*s, held, |own_station| {
                own_station.tally = *tally;
                own_station
                    .kept
                    .iter_mut()
                    .for_each(|heard| heard.look += 1);
                own_station.list();
                (0..own_station.kept.len()).for_each(|at| own_station.by_itself(at));
            }),
            Does::HighlightsChange(s) => self.own_station(*s, held, |own_station| {
                own_station.highlight += 1;
                if !own_station.span().is_empty() {
                    own_station.list();
                }
                (0..own_station.kept.len()).for_each(|at| own_station.by_itself(at));
            }),
            Does::QsoEnds(s, changed) => self.own_station(*s, held, |own_station| {
                own_station.change(*changed);
                own_station.list();
            }),
            Does::NewSource(s, same) => {
                self.own_station(*s, held, |own_station| own_station.new_source(*same));
            }
            Does::ReceiverStops(s) => self.own_station(*s, held, |own_station| {
                own_station.drop_kept();
                own_station.ready = false;
            }),
            Does::Band(s, v) => self.own_station(*s, held, |own_station| {
                if own_station.next_number > own_station.first_number {
                    own_station
                        .notes
                        .push("a band changed before the RankedList of the period");
                }
                own_station.rx_frequency_band(*v);
                own_station
                    .kept
                    .iter_mut()
                    .for_each(|heard| heard.look += 1);
                (0..own_station.kept.len()).for_each(|at| own_station.by_itself(at));
                own_station.value(band(*v));
            }),
            Does::Mode(s, ft4) => {
                self.own_station(*s, held, |own_station| own_station.value(mode(*ft4)));
            }
            Does::Sends(s, count) => self.own_station(*s, held, |own_station| {
                for nth in 0..*count {
                    own_station.item(StationItem::SentMessage(sent(i64::from(nth))));
                }
            }),
            Does::QsoKept(s) => self.own_station(*s, held, |own_station| {
                own_station.item(StationItem::QsoKept(QSOKept { qso: log_qso(1) }));
            }),
            Does::QsoInLogAlready(s) => self.own_station(*s, held, |own_station| {
                let other_callsign = "K1ABC".into();
                own_station.item(StationItem::QsoInLogAlready(QSOInLogAlready {
                    other_callsign,
                }));
            }),
            Does::SpectrumRow(s) => {
                self.own_station(*s, held, |own_station| {
                    own_station.item(InventedStation::row(false))
                });
            }
            Does::ConnectionLost => {
                if self.open.take().is_some() {
                    self.asks.clear();
                    out.push_str("o\n");
                }
            }
            Does::ConnectionBack => {
                if self.open.is_none() {
                    self.open = Some(Socket::open(&self.hub));
                    out.push_str("b\n");
                    self.saw("a connection back");
                }
            }
            Does::Tab(tab) => {
                self.tab = *tab;
                out.push_str(&format!("t{}\n", tab.map_or("", SettingsSection::as_str)));
            }
            Does::Looks(s, in_view) => {
                self.in_view[*s] = *in_view;
                let letter = letter_name(LETTERS[*s]);
                out.push_str(&format!("l{letter}{}\n", u8::from(*in_view)));
            }
        }
    }
}

fn sent(period: i64) -> Message {
    Message {
        content: format!("K1ABC HB9BLA {period}"),
        frequency_hz: 1500.0,
        period_start_ms: T0 + PERIOD_MS * period,
        snr_db: None,
    }
}

// ---------------------------------------------------------------------------------------------
// A course in plain words.

fn in_words(step: &Step) -> String {
    let name = |s: &usize| format!("OwnStation {}", letter_name(LETTERS[*s]));
    let tallied = |tally: &Option<u32>| match tally {
        Some(qsos) => format!("a tally of {qsos}"),
        None => "no tally".into(),
    };
    let does = match &step.does {
        Does::Comes(s, late) => {
            let last = if *late {
                "; only now the one before it gives its last change"
            } else {
                ""
            };
            format!("{} joins the shack{last}", name(s))
        }
        Does::Leaves(s) => format!("{} leaves the shack", name(s)),
        Does::Attached(bits) => {
            let letters = (0..3).filter(|at| bits >> at & 1 == 1);
            let letters: Vec<_> = letters.map(|at| letter_name(LETTERS[at])).collect();
            format!("the attached letters are [{}]", letters.join(", "))
        }
        Does::WaterfallRows(rows) => format!("the setting for the waterfall becomes {rows:?}"),
        Does::ShackValue(name, v) => match shack_value(*name, *v) {
            Some(value) => format!("the ShackUI gets {value:?}"),
            None => "nothing happens".into(),
        },
        Does::StationValue(s, value, v) => match station_value(*value, *v) {
            Some(value) => format!("{} gets {value:?}", name(s)),
            None => "nothing happens".into(),
        },
        Does::Decodes(s, hears) => {
            let hears: Vec<String> = hears
                .iter()
                .map(|hears| {
                    let kind = match hears.dxpedition {
                        None => "a CQ",
                        Some(false) => "a DXpedition message, the FirstCallsign first",
                        Some(true) => "a DXpedition message, the SecondCallsign first",
                    };
                    let rx = if hears.rx_frequency {
                        " (also in Rx Frequency)"
                    } else {
                        ""
                    };
                    format!("{kind}{rx}")
                })
                .collect();
            format!("{} decodes {}", name(s), hears.join(" and "))
        }
        Does::PeriodEnds {
            own_station,
            changed,
            late,
            tally,
            gap,
        } => format!(
            "the RankedList of the period of {} comes, {}{}{}{}",
            name(own_station),
            tallied(tally),
            if *late { ", decoded late" } else { "" },
            if *changed != 0 {
                format!(", its messages changed by {changed:#x}")
            } else {
                String::new()
            },
            if *gap > 0 {
                format!(", then {gap} periods without one")
            } else {
                String::new()
            }
        ),
        Does::Transmits(s) => format!("{} transmits in a period", name(s)),
        Does::LogChanges(s, tally) => format!(
            "the log changes: {} gives the latest RankedList again, {}, then its messages",
            name(s),
            tallied(tally)
        ),
        Does::HighlightsChange(s) => format!("the highlights of {} change", name(s)),
        Does::QsoEnds(s, changed) => format!(
            "a QSO of {} ends: its latest RankedList again, its messages changed by {changed:#x}",
            name(s)
        ),
        Does::NewSource(s, same) => format!(
            "the receiver of {} starts anew{}",
            name(s),
            if *same {
                ", the clock set back into the period just listed"
            } else {
                ""
            }
        ),
        Does::ReceiverStops(s) => format!("the receiver of {} stops", name(s)),
        Does::Band(s, v) => format!("{} gets {:?}", name(s), band(*v)),
        Does::Mode(s, ft4) => format!("{} gets {:?}", name(s), mode(*ft4)),
        Does::Sends(s, count) => format!("{} sends {count} messages", name(s)),
        Does::QsoKept(s) => format!("a QSO of {} is in the log", name(s)),
        Does::QsoInLogAlready(s) => format!("a QSO of {} was in the log already", name(s)),
        Does::SpectrumRow(s) => format!("a row of the waterfall of {} comes", name(s)),
        Does::ConnectionLost => "the connection is lost".into(),
        Does::ConnectionBack => "the connection is there (again)".into(),
        Does::Tab(Some(tab)) => format!("the operator opens the tab {} of Settings", tab.as_str()),
        Does::Tab(None) => "the operator closes Settings".into(),
        Does::Looks(s, true) => format!("the operator brings {} into view", name(s)),
        Does::Looks(s, false) => format!("the operator takes {} out of view", name(s)),
    };
    let held = if step.held {
        " [shown only with its next change]"
    } else {
        ""
    };
    let waits = if step.page_waits {
        " [the program reads what the page asked before only after this]"
    } else {
        ""
    };
    let reaches = match step.reaches {
        Reaches::All => String::new(),
        Reaches::Some(messages, ms) => {
            format!(" [{messages} messages at most reach the page, {ms} ms later]")
        }
        Reaches::Nothing => " [nothing reaches the page yet]".into(),
    };
    format!("{does}{held}{waits}{reaches}")
}

// ---------------------------------------------------------------------------------------------
// Node.

/// The one node process, which runs the page's code for all courses.
struct Node {
    process: Child,
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    /// The number of the next course there, which none has twice.
    next_id: usize,
}

impl Node {
    fn start() -> Self {
        let crate_directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut process = Command::new("node")
            .arg(crate_directory.join("src/program/tc_003_013_page.mjs"))
            .arg(crate_directory.join("../ui/page"))
            .arg(rx_frequency_rows::AT_OPENING.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap_or_else(|error| {
                panic!("node does not start, and without it no page can be compared: {error}")
            });
        let to = process.stdin.take();
        let from = BufReader::new(process.stdout.take().expect("its output is piped"));
        let mut node = Node {
            process,
            to,
            from,
            next_id: 0,
        };
        let mut names = String::new();
        for name in ShackValueName::ALL {
            if let Some(section) = SettingsSection::of(*name) {
                names.push_str(&format!("k{} {}\n", name.as_str(), section.as_str()));
            }
        }
        node.exchange(&names, |line| panic!("no answer to a name: {line}"));
        node
    }

    /// Gives a batch and takes the lines of the answer.
    fn exchange(&mut self, batch: &str, mut take: impl FnMut(&str)) {
        let to = self.to.as_mut().expect("open until the end");
        let written = to
            .write_all(batch.as_bytes())
            .and_then(|()| to.write_all(b".\n"))
            .and_then(|()| to.flush());
        written.expect("node ended; its own message stands above");
        loop {
            let mut line = String::new();
            let read = self.from.read_line(&mut line).expect("text of node");
            assert!(read > 0, "node ended; its own message stands above");
            match line.trim_end_matches('\n') {
                "." => return,
                line => take(line),
            }
        }
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        drop(self.to.take());
        let _ = self.process.wait();
    }
}

struct Played {
    broken: Option<Broken>,
    seen: Seen,
    judged: Judged,
    log: Vec<String>,
}

/// Plays the courses side by side, so that one exchange with node takes a step of each.
fn play(node: &Mutex<Node>, courses: &[Vec<Step>], tells: bool) -> Vec<Played> {
    let locked = || node.lock().expect("no thread stops within the lock");
    let first_id = {
        let mut node = locked();
        node.next_id += courses.len();
        node.next_id - courses.len()
    };
    let plays = courses.iter().enumerate();
    let mut plays: Vec<Play> = plays
        .map(|(at, steps)| Play::new(first_id + at, steps, tells))
        .collect();
    while plays.iter().any(|play| !play.done) {
        let mut batch = String::new();
        for play in plays.iter_mut().filter(|play| !play.done) {
            let before = batch.len();
            let sent = catch_unwind(AssertUnwindSafe(|| play.send(&mut batch)));
            if let Err(panic) = sent {
                batch.truncate(before);
                batch.push_str(&format!("@{}\nx\n", play.id));
                let text = panic.downcast_ref::<String>().map(String::as_str);
                let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
                play.broken = Some(Broken {
                    rule: PANIC.into(),
                    what: format!("\n  => {}", text.unwrap_or("a panic without a text")),
                });
                play.done = true;
            }
        }
        let mut at = 0;
        let mut lines = Vec::new();
        locked().exchange(&batch, |line| lines.push(line.to_owned()));
        for line in lines {
            match line.strip_prefix('@') {
                Some(id) => at = id.parse::<usize>().expect("the number of a course") - first_id,
                None => plays[at].takes(&line),
            }
        }
    }
    let played = plays.into_iter().map(|play| Played {
        broken: play.broken,
        seen: play.seen,
        judged: play.judged,
        log: play.log,
    });
    played.collect()
}

/// Plays the courses on several threads, which share the one node.
fn play_all(node: &Mutex<Node>, courses: &[Vec<Step>]) -> Vec<Played> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let share = courses.len().div_ceil(threads).max(1);
    let mut played = Vec::new();
    std::thread::scope(|scope| {
        let shares = courses.chunks(share);
        let threads: Vec<_> = shares
            .map(|courses| scope.spawn(move || play(node, courses, false)))
            .collect();
        for thread in threads {
            played.extend(thread.join().expect("a panic of a course is caught"));
        }
    });
    played
}

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The step with each thing left out that can be left out of it alone.
fn simpler(step: &Step) -> Vec<Step> {
    let mut all = Vec::new();
    let mut with = |alter: &dyn Fn(&mut Step)| {
        let mut other = step.clone();
        alter(&mut other);
        if other != *step {
            all.push(other);
        }
    };
    with(&|step| step.reaches = Reaches::All);
    with(&|step| step.held = false);
    with(&|step| step.page_waits = false);
    match &step.does {
        Does::Comes(s, _) => with(&|step| step.does = Does::Comes(*s, false)),
        Does::Decodes(s, hears) => {
            for left_out in 0..hears.len() {
                if hears.len() > 1 {
                    let mut hears = hears.clone();
                    hears.remove(left_out);
                    with(&|step| step.does = Does::Decodes(*s, hears.clone()));
                }
                for plain in [
                    Hears {
                        dxpedition: None,
                        ..hears[left_out]
                    },
                    Hears {
                        rx_frequency: false,
                        ..hears[left_out]
                    },
                ] {
                    let mut hears = hears.clone();
                    hears[left_out] = plain;
                    with(&|step| step.does = Does::Decodes(*s, hears.clone()));
                }
            }
        }
        Does::PeriodEnds { .. } => {
            with(&|step| {
                if let Does::PeriodEnds { changed, .. } = &mut step.does {
                    *changed = 0;
                }
            });
            with(&|step| {
                if let Does::PeriodEnds { late, .. } = &mut step.does {
                    *late = false;
                }
            });
            with(&|step| {
                if let Does::PeriodEnds { tally, .. } = &mut step.does {
                    *tally = None;
                }
            });
            with(&|step| {
                if let Does::PeriodEnds { gap, .. } = &mut step.does {
                    *gap = 0;
                }
            });
        }
        Does::LogChanges(s, _) => with(&|step| step.does = Does::LogChanges(*s, None)),
        Does::QsoEnds(s, _) => with(&|step| step.does = Does::QsoEnds(*s, 0)),
        Does::NewSource(s, _) => with(&|step| step.does = Does::NewSource(*s, false)),
        Does::Sends(s, count) => {
            for fewer in [1, count / 2, count - 1] {
                with(&|step| step.does = Does::Sends(*s, fewer.max(1)));
            }
        }
        _ => {}
    }
    all
}

/// The courses with less in them than this one, those with the most left out first.
fn with_less(course: &[Step]) -> Vec<Vec<Step>> {
    let mut all = Vec::new();
    let mut size = course.len().div_ceil(2);
    while size > 0 {
        for from in (0..course.len()).step_by(size) {
            let mut less = course.to_vec();
            less.drain(from..(from + size).min(course.len()));
            all.push(less);
        }
        size /= 2;
    }
    for (at, step) in course.iter().enumerate() {
        for other in simpler(step) {
            let mut less = course.to_vec();
            less[at] = other;
            all.push(less);
        }
    }
    all
}

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(node: &Mutex<Node>, mut course: Vec<Step>, rule: &str) -> Vec<Step> {
    loop {
        let mut less = with_less(&course);
        let played = play(node, &less, false);
        let breaks = |one: &Played| one.broken.as_ref().is_some_and(|b| b.rule == rule);
        match played.iter().position(breaks) {
            Some(at) => course = less.swap_remove(at),
            None => return course,
        }
    }
}

/// The course in words, one step a line, and what was seen at its end.
fn told(node: &Mutex<Node>, course: Vec<Step>) -> String {
    let played = play(node, &[course], true).remove(0);
    let end = match played.broken {
        Some(broken) => format!("{}{}", broken.rule, broken.what),
        None => "every rule holds".into(),
    };
    format!("  {}\n  {end}", played.log.join("\n  "))
}

/// What the courses must show, since they judge nothing where it is lacking.
const OCCURS: [&str; 15] = [
    "comparisons",
    "a row of the waterfall asked for",
    "an OwnStation gone",
    "an OwnStation back",
    "a connection back",
    "a tab of Settings open at a comparison",
    "a RankedList again without its messages",
    "a period without a row",
    "a period transmitted in",
    "a period decoded late",
    "a DXpedition message with the SecondCallsign first",
    "a band changed before the RankedList of the period",
    "a change of band with rows in Rx Frequency",
    "a message of the former band decoded after the change",
    "more rows than an opening gives",
];

/// Each value that must have changed in each of the two ways before a comparison: every one that is
/// compared, but for those in which no page can keep an old value.
fn to_judge() -> Vec<(&'static str, String)> {
    let shack = ShackValueName::ALL.iter().map(|name| name.as_str());
    let shack = shack.chain([STRATEGY_NAMES, CONTEST_NAMES]);
    // The letter of an OwnStation never changes.
    let own_station = StationValueName::ALL
        .iter()
        .filter(|name| **name != StationValueName::StationLetter)
        .map(|name| name.as_str());
    let values: Vec<_> = shack
        .map(|name| (false, name))
        .chain(own_station.map(|name| (true, name)))
        .collect();
    // These two come anew with every station.tick, and both pages have had one at a comparison.
    let of_tick = [
        ShackValueName::CurrentTimeMs.as_str(),
        StationValueName::PeriodGonePct.as_str(),
    ];
    let lost = values.iter().filter(|(_, name)| !of_tick.contains(name));
    let lost = lost.map(|(is_station, name)| (WHILE_LOST, value_of(*is_station, name)));
    let waiting = values.iter();
    let waiting = waiting.map(|(is_station, name)| (WHILE_WAITING, value_of(*is_station, name)));
    lost.chain(waiting).collect()
}

// A page left open all day must not show another shack than one opened now: the operator would call
// an OwnStation that is gone, or miss the one that is there. The faults met so far came from an
// order of changes nobody had thought of.
// Proves: TC-003-013
#[test]
fn in_invented_courses_the_open_page_shows_what_a_page_opened_now_shows() {
    let node = Mutex::new(Node::start());
    if let Some(number) = ALONE {
        panic!("course {number} alone:\n{}", told(&node, invent(number)));
    }
    let courses: Vec<Vec<Step>> = (1..=COURSES).map(invent).collect();
    let played = play_all(&node, &courses);

    let mut seen = Seen::new();
    let mut judged = Judged::new();
    // For each broken rule the first course that breaks it and how many do.
    let mut broken: BTreeMap<String, (u64, usize)> = BTreeMap::new();
    for (number, played) in (1..).zip(played) {
        for (what, times) in played.seen {
            *seen.entry(what).or_default() += times;
        }
        for (what, times) in played.judged {
            *judged.entry(what).or_default() += times;
        }
        if let Some(Broken { rule, .. }) = played.broken {
            broken.entry(rule).or_insert((number, 0)).1 += 1;
        }
    }
    println!("{seen:#?}");
    let to_judge = to_judge();
    let times = |value: &(&'static str, String)| judged.get(value).copied().unwrap_or(0);
    if let Some(least) = to_judge.iter().min_by_key(|value| times(value)) {
        println!("the value judged least: {least:?}, {} times", times(least));
    }
    let reports = broken.iter().map(|(rule, (number, times))| {
        let course = cut_down(&node, invent(*number), rule);
        format!(
            "BROKEN RULE: {rule}\nby {times} of {COURSES} courses; the first, course {number}, cut \
             down:\n{}\n(ALONE = Some({number}) plays the whole course again)\n",
            told(&node, course)
        )
    });
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "whatever happens, the page that is open must show what a page opened now shows, or the \
         operator acts on what is no longer so\n\n{}",
        reports.join("\n")
    );
    let lacking = OCCURS.iter().filter(|what| !seen.contains_key(*what));
    let lacking: Vec<_> = lacking.collect();
    assert!(
        lacking.is_empty(),
        "inconclusive: no course has {lacking:?}, so the rules are not judged there"
    );
    let unjudged: Vec<_> = to_judge.iter().filter(|value| times(value) == 0).collect();
    assert!(
        unjudged.is_empty(),
        "inconclusive: a fault of one of these values alone would stay unseen: {unjudged:#?}"
    );
}

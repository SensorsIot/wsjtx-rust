//! TestFakes and fixtures of the tests of ranking's VerificationCases.
//!
//! Each TestFake fills one CodeSeam of the ModuleAPI and is built from the interface the
//! SysmlModel gives that port: SettingsPort, BandPicturePort, WorkedBeforePort, the station's
//! binds, RankedListPort, RankingPort and RankedMessagePort. A fake holds its values in a shared
//! cell, so that a test sets them while ranking runs and reads what ranking sent.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

use std::cell::RefCell;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use wsjt_rust_ranking::band_picture::{
    CallsignField, CallsignFieldKind, DXpeditionFields, DecodedMessage, FieldDayFields,
    FreeTextFields, MessageFamily, NonstandardFields, PayloadFields, RTTYRoundupFields,
    StandardFields, TelemetryFields,
};
use wsjt_rust_ranking::qso::{Activity, KeptCallsign, QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::receive::{NewSource, PeriodDecoded};
use wsjt_rust_ranking::settings::{
    AutoKeys, CQDirectiveList, Contest, Continent, CountedModes, CountryFile, CountryFileEntry,
    DXCCEntity, DXCCEntityList, DisplaySettings, DuplicateQSORule, HighlightClass, HighlightEntry,
    LeaveMode, MostWantedList, MostWantedRow, MultiplierRule, OperatingMode, OperatingStrategy,
    OperatorAlertSound, PointsRule, RankingKeys, RegionKind, Theme, USStateFilter, WantedEntry,
    WantedWorked, WaterfallRows, WindowKind, WorkedBeforeBasis, WorkedBeforeScope,
    WorkedBeforeThing, WorkedSince,
};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::{
    AutoSeam, BandActivitySeam, BandPictureAttribute, BandPictureSeam, QSOValueOrder, RankedList,
    RankedMessage, Ranking, RankingSeams, RxFrequencySeam, SettingsAttribute, SettingsSeam,
    StationAttribute, StationSeam, WorkedBeforeSeam,
};

/// 2026-12-14T12:00:00Z in ms of UTC: the start of the first period of a test.
pub const T0: i64 = 1_797_249_600_000;
/// The UTC date of T0 as ADIF writes it.
pub const T0_DATE: &str = "20261214";
/// The length of an FT8 period, a value of the test.
pub const PERIOD_MS: i64 = 15_000;
pub const MINUTE_MS: i64 = 60_000;
pub const SHACK_CALL: &str = "HB9BLA";
pub const SHACK_GRID: &str = "JN47";
pub const STRATEGY_NAME: &str = "Test strategy";
pub const CONTEST_NAME: &str = "Test contest";
/// The Contest ID the test contest's QSOs are logged with ('CL-085-02').
pub const CONTEST_ADIF_ID: &str = "TEST-DIGI";
/// The moment the test contest was selected, as the station writes it.
pub const CONTEST_SELECTED_AT: &str = "2026-12-14T11:00:00Z";
/// A background no list ships.
pub const OTHER: &str = "#12345a";

// ---------------------------------------------------------------------------------------------
// The words of WhyText::noOtherStation, newText, thingSeparator and onText, of
// WorkedBeforeThingNames and of OperatingModeNames, as the SysmlModel states them
// (docs/sysml/ranking/Ranking.sysml); the values are the SysmlModel's.

pub const NO_OTHER_STATION: &str = "names no other station";
pub const NEW_TEXT: &str = "new ";
pub const THING_SEPARATOR: &str = ", ";
pub const ON_TEXT: &str = " on ";

/// WorkedBeforeThingNames, in its order of declaration.
pub const WORKED_BEFORE_THING_NAMES: [(WorkedBeforeThing, &str); 7] = [
    (WorkedBeforeThing::Dxcc, "DXCC"),
    (WorkedBeforeThing::CallsignKey, "call"),
    (WorkedBeforeThing::GridKey, "grid"),
    (WorkedBeforeThing::CqZone, "CQ zone"),
    (WorkedBeforeThing::ItuZone, "ITU zone"),
    (WorkedBeforeThing::Continent, "continent"),
    (WorkedBeforeThing::Prefix, "prefix"),
];

/// OperatingModeNames.
pub fn operating_mode_name(mode: OperatingMode) -> &'static str {
    match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    }
}

/// The names of these WorkedBeforeThings in a candidate's why: in the order of declaration of
/// WorkedBeforeThingNames, joined by thingSeparator, after newText ('CL-097-02').
pub fn new_things(things: &[WorkedBeforeThing]) -> String {
    let names: Vec<&str> = WORKED_BEFORE_THING_NAMES
        .iter()
        .filter(|(t, _)| things.contains(t))
        .map(|(_, n)| *n)
        .collect();
    format!("{NEW_TEXT}{}", names.join(THING_SEPARATOR))
}

// ---------------------------------------------------------------------------------------------
// The TestFakes.

/// A value a fake gives by the same `Arc` while the test leaves it alone. Changing it while
/// ranking holds that `Arc` makes another.
#[derive(Debug, Clone)]
pub struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    pub fn arc(&self) -> Arc<T> {
        self.0.clone()
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Shared(Arc::new(value))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

/// The values of SettingsPort, and the WantedWorked the settings received.
#[derive(Debug, Clone)]
pub struct SettingsState {
    pub callsign: String,
    pub grid_locator: String,
    pub operating_strategies: Vec<OperatingStrategy>,
    pub contests: Vec<Contest>,
    /// The id of the contest selected for the shack.
    pub selected_contest: Option<String>,
    pub contest_selected_at: Option<String>,
    pub most_wanted_list_in_use: Option<MostWantedList>,
    pub country_file_in_use: Shared<CountryFile>,
    pub wanted_list: Vec<WantedEntry>,
    pub shack_continent: Option<Continent>,
    pub cq_words: Vec<String>,
    pub display_settings: DisplaySettings,
    pub wanted_worked: Vec<WantedWorked>,
}

pub struct FakeSettings(pub Rc<RefCell<SettingsState>>);

impl SettingsSeam for FakeSettings {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.clone()
    }
    fn grid_locator(&self) -> String {
        self.0.borrow().grid_locator.clone()
    }
    fn operating_strategies(&self) -> Vec<OperatingStrategy> {
        self.0.borrow().operating_strategies.clone()
    }
    fn contests(&self) -> Vec<Contest> {
        self.0.borrow().contests.clone()
    }
    /// The selected contest as contests holds it now.
    fn selected_contest(&self) -> Option<Contest> {
        let state = self.0.borrow();
        let id = state.selected_contest.as_ref()?;
        state.contests.iter().find(|c| c.id == *id).cloned()
    }
    fn contest_selected_at(&self) -> Option<String> {
        self.0.borrow().contest_selected_at.clone()
    }
    fn most_wanted_list_in_use(&self) -> Option<MostWantedList> {
        self.0.borrow().most_wanted_list_in_use.clone()
    }
    fn country_file_in_use(&self) -> Arc<CountryFile> {
        self.0.borrow().country_file_in_use.arc()
    }
    fn wanted_list(&self) -> Vec<WantedEntry> {
        self.0.borrow().wanted_list.clone()
    }
    fn shack_continent(&self) -> Option<Continent> {
        self.0.borrow().shack_continent
    }
    fn cq_words(&self) -> Vec<String> {
        self.0.borrow().cq_words.clone()
    }
    fn display_settings(&self) -> DisplaySettings {
        self.0.borrow().display_settings
    }
    fn wanted_worked(&mut self, wanted_worked: WantedWorked) {
        self.0.borrow_mut().wanted_worked.push(wanted_worked);
    }
}

/// The attributes of BandPicturePort.
#[derive(Debug, Clone)]
pub struct BandPictureState {
    pub receive_ready: bool,
    pub psk_spots_in_use: bool,
    pub heard_by: Vec<String>,
    pub sending_psk_spots: Vec<String>,
}

pub struct FakeBandPicture(pub Rc<RefCell<BandPictureState>>);

impl BandPictureSeam for FakeBandPicture {
    fn receive_ready(&self) -> bool {
        self.0.borrow().receive_ready
    }
    fn psk_spots_in_use(&self) -> bool {
        self.0.borrow().psk_spots_in_use
    }
    fn heard_by(&self) -> Vec<String> {
        self.0.borrow().heard_by.clone()
    }
    fn sending_psk_spots(&self) -> Vec<String> {
        self.0.borrow().sending_psk_spots.clone()
    }
}

/// The attributes of WorkedBeforePort.
#[derive(Debug, Clone)]
pub struct LogState {
    pub records: Shared<Vec<ShackLogRecord>>,
}

pub struct FakeWorkedBefore(pub Rc<RefCell<LogState>>);

impl WorkedBeforeSeam for FakeWorkedBefore {
    fn records(&self) -> Arc<Vec<ShackLogRecord>> {
        self.0.borrow().records.arc()
    }
}

/// The attributes of Ranking the station binds.
#[derive(Debug, Clone)]
pub struct StationState {
    pub selected_strategy: OperatingStrategy,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub auto_on: bool,
    pub other_callsign: Option<String>,
    pub kept_callsigns: Vec<KeptCallsign>,
}

pub struct FakeStation(pub Rc<RefCell<StationState>>);

impl StationSeam for FakeStation {
    fn selected_strategy(&self) -> OperatingStrategy {
        self.0.borrow().selected_strategy.clone()
    }
    fn band(&self) -> Option<String> {
        self.0.borrow().band.clone()
    }
    fn operating_mode(&self) -> OperatingMode {
        self.0.borrow().operating_mode
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto_on
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other_callsign.clone()
    }
    /// The operator has set no special activity.
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn kept_callsigns(&self) -> Vec<KeptCallsign> {
        self.0.borrow().kept_callsigns.clone()
    }
    /// The QSO can make its messages for every callsign the tests name.
    fn callsign_callable(&self, _: &str) -> bool {
        true
    }
}

/// What ranking gave at one port, without its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    ListToAuto,
    ListToBandActivity,
    MessageToBandActivity,
    MessageToRxFrequency,
}

/// What ranking sent: to Auto (RankedListPort), to Band Activity (RankingPort) and to Rx
/// Frequency (RankedMessagePort), each in the order sent.
#[derive(Debug, Default)]
pub struct Outputs {
    /// The order over the three ports.
    pub order: Vec<Given>,
    pub auto_lists: Vec<RankedList>,
    pub band_activity_lists: Vec<RankedList>,
    pub band_activity_messages: Vec<RankedMessage>,
    pub rx_frequency_messages: Vec<RankedMessage>,
}

pub struct RecordingAuto(pub Rc<RefCell<Outputs>>);

impl AutoSeam for RecordingAuto {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        let mut out = self.0.borrow_mut();
        out.order.push(Given::ListToAuto);
        out.auto_lists.push(ranked_list);
    }
}

pub struct RecordingBandActivity(pub Rc<RefCell<Outputs>>);

impl BandActivitySeam for RecordingBandActivity {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        let mut out = self.0.borrow_mut();
        out.order.push(Given::ListToBandActivity);
        out.band_activity_lists.push(ranked_list);
    }
    fn ranked_message(&mut self, ranked_message: RankedMessage) {
        let mut out = self.0.borrow_mut();
        out.order.push(Given::MessageToBandActivity);
        out.band_activity_messages.push(ranked_message);
    }
}

pub struct RecordingRxFrequency(pub Rc<RefCell<Outputs>>);

impl RxFrequencySeam for RecordingRxFrequency {
    fn ranked_message(&mut self, ranked_message: RankedMessage) {
        let mut out = self.0.borrow_mut();
        out.order.push(Given::MessageToRxFrequency);
        out.rx_frequency_messages.push(ranked_message);
    }
}

// ---------------------------------------------------------------------------------------------
// The set-up of the shack and of the station, before ranking starts.

#[derive(Debug, Clone)]
pub struct Setup {
    pub callsign: String,
    pub grid_locator: String,
    /// The rankingKeys of the selected strategy STRATEGY_NAME.
    pub keys: RankingKeys,
    /// The highlights of the selected strategy STRATEGY_NAME.
    pub highlights: Vec<HighlightEntry>,
    pub sound: Option<OperatorAlertSound>,
    /// Some: this contest is selected for the shack at `contest_selected_at`.
    pub contest: Option<Contest>,
    /// The moment of the contest's selection as the settings write it; CONTEST_SELECTED_AT.
    pub contest_selected_at: String,
    pub other_strategies: Vec<OperatingStrategy>,
    pub most_wanted: Option<MostWantedList>,
    pub country_file: CountryFile,
    pub wanted: Vec<WantedEntry>,
    pub shack_continent: Option<Continent>,
    pub cq_words: Vec<String>,
    pub miles: bool,
    pub receive_ready: bool,
    pub psk_spots_in_use: bool,
    pub heard_by: Vec<String>,
    pub records: Vec<ShackLogRecord>,
    pub band: Option<String>,
    pub mode: OperatingMode,
    pub auto_on: bool,
    pub other_callsign: Option<String>,
    /// The stations whose QSO goes on at a start now ('CL-010-34').
    pub kept_callsigns: Vec<KeptCallsign>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            callsign: SHACK_CALL.into(),
            grid_locator: SHACK_GRID.into(),
            keys: strategy_keys(),
            highlights: strategy_highlights(),
            sound: Some(OperatorAlertSound::Bell),
            contest: None,
            contest_selected_at: CONTEST_SELECTED_AT.into(),
            other_strategies: Vec::new(),
            most_wanted: None,
            country_file: country_file(),
            wanted: Vec::new(),
            shack_continent: None,
            cq_words: Vec::new(),
            miles: false,
            receive_ready: true,
            psk_spots_in_use: false,
            heard_by: Vec::new(),
            records: Vec::new(),
            band: Some("20m".into()),
            mode: OperatingMode::Ft8,
            auto_on: false,
            other_callsign: None,
            kept_callsigns: Vec::new(),
        }
    }
}

impl Setup {
    /// The selected strategy as the settings hold it.
    pub fn strategy(&self) -> OperatingStrategy {
        OperatingStrategy {
            highlights: self.highlights.clone(),
            ..strategy(STRATEGY_NAME, self.keys.clone(), self.sound)
        }
    }
}

/// Ranking with its TestFakes, and the periods it is given.
pub struct Bench {
    pub ranking: Ranking,
    pub settings: Rc<RefCell<SettingsState>>,
    pub band_picture: Rc<RefCell<BandPictureState>>,
    pub log: Rc<RefCell<LogState>>,
    pub station: Rc<RefCell<StationState>>,
    pub out: Rc<RefCell<Outputs>>,
    /// The start of the period whose messages are given next.
    pub period_start: i64,
    /// The messageNumber of the first message given since the last PeriodDecoded.
    pub period_first: u32,
    /// The messageNumber the next message given gets: 0 for the first of a source
    /// ('CL-007-01').
    pub next_number: u32,
}

impl Bench {
    pub fn new() -> Self {
        Self::start(Setup::default())
    }

    pub fn start(setup: Setup) -> Self {
        let mut strategies = vec![setup.strategy()];
        strategies.extend(setup.other_strategies.iter().cloned());
        let settings = Rc::new(RefCell::new(SettingsState {
            callsign: setup.callsign.clone(),
            grid_locator: setup.grid_locator.clone(),
            operating_strategies: strategies,
            contests: setup.contest.iter().cloned().collect(),
            selected_contest: setup.contest.as_ref().map(|c| c.id.clone()),
            contest_selected_at: setup
                .contest
                .as_ref()
                .map(|_| setup.contest_selected_at.clone()),
            most_wanted_list_in_use: setup.most_wanted.clone(),
            country_file_in_use: setup.country_file.clone().into(),
            wanted_list: setup.wanted.clone(),
            shack_continent: setup.shack_continent,
            cq_words: setup.cq_words.clone(),
            display_settings: display_settings(setup.miles),
            wanted_worked: Vec::new(),
        }));
        let band_picture = Rc::new(RefCell::new(BandPictureState {
            receive_ready: setup.receive_ready,
            psk_spots_in_use: setup.psk_spots_in_use,
            heard_by: setup.heard_by.clone(),
            sending_psk_spots: Vec::new(),
        }));
        let log = Rc::new(RefCell::new(LogState {
            records: setup.records.clone().into(),
        }));
        let station = Rc::new(RefCell::new(StationState {
            selected_strategy: setup.strategy(),
            band: setup.band.clone(),
            operating_mode: setup.mode,
            auto_on: setup.auto_on,
            other_callsign: setup.other_callsign.clone(),
            kept_callsigns: setup.kept_callsigns.clone(),
        }));
        let out = Rc::new(RefCell::new(Outputs::default()));
        let ranking = Ranking::new(RankingSeams {
            settings: Box::new(FakeSettings(settings.clone())),
            band_picture: Box::new(FakeBandPicture(band_picture.clone())),
            worked_before: Box::new(FakeWorkedBefore(log.clone())),
            station: Box::new(FakeStation(station.clone())),
            auto: Box::new(RecordingAuto(out.clone())),
            band_activity: Box::new(RecordingBandActivity(out.clone())),
            rx_frequency: Box::new(RecordingRxFrequency(out.clone())),
        });
        Bench {
            ranking,
            settings,
            band_picture,
            log,
            station,
            out,
            period_start: T0,
            period_first: 0,
            next_number: 0,
        }
    }

    /// Gives one decoded message of the current period, with the next messageNumber.
    pub fn give(&mut self, mut message: DecodedMessage) -> DecodedMessage {
        message.message_number = self.next_number;
        self.next_number += 1;
        message.period_start_ms = self.period_start;
        self.ranking.decoded_message(message.clone());
        message
    }

    /// The PeriodDecoded of the current period: its span is every message given since the last.
    pub fn period_decoded(&self) -> PeriodDecoded {
        PeriodDecoded {
            period_start_ms: self.period_start,
            first_number: self.period_first,
            next_number: self.next_number,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        }
    }

    /// Ends the current period: gives its PeriodDecoded and returns the RankedList Band
    /// Activity got last, after asserting that Auto got the same one.
    pub fn end_period(&mut self) -> RankedList {
        let period = self.period_decoded();
        self.ranking.period_decoded(period);
        self.period_start += PERIOD_MS;
        self.period_first = self.next_number;
        let list = self.last_list();
        assert_eq!(
            list.period_decoded, period,
            "the RankedList names its PeriodDecoded"
        );
        list
    }

    /// Gives the messages as one period and returns its RankedList.
    pub fn period(&mut self, messages: Vec<DecodedMessage>) -> RankedList {
        for m in messages {
            self.give(m);
        }
        self.end_period()
    }

    /// Moves the next period to the given start, leaving periods out.
    pub fn skip_to(&mut self, period_start: i64) {
        self.period_start = period_start;
    }

    /// Gives a NewSource; the new source numbers its messages from 0 ('CL-007-01').
    pub fn new_source(&mut self) {
        self.ranking.new_source(NewSource);
        self.next_number = 0;
        self.period_first = 0;
    }

    pub fn settings(&mut self, changed: SettingsAttribute, f: impl FnOnce(&mut SettingsState)) {
        f(&mut self.settings.borrow_mut());
        self.ranking.settings_changed(changed);
    }

    pub fn station(&mut self, changed: StationAttribute, f: impl FnOnce(&mut StationState)) {
        f(&mut self.station.borrow_mut());
        self.ranking.station_changed(changed);
    }

    pub fn log(&mut self, f: impl FnOnce(&mut LogState)) {
        f(&mut self.log.borrow_mut());
        self.ranking.worked_before_changed();
    }

    pub fn band_picture(
        &mut self,
        changed: BandPictureAttribute,
        f: impl FnOnce(&mut BandPictureState),
    ) {
        f(&mut self.band_picture.borrow_mut());
        self.ranking.band_picture_changed(changed);
    }

    /// The RankedLists only Band Activity got, after those both ports got, as after a change of the
    /// highlights alone ('CL-055-02'). It takes them out of the record, so that `lists` holds for
    /// every other occasion before and after them.
    pub fn given_to_band_activity_alone(&self) -> Vec<RankedList> {
        let mut out = self.out.borrow_mut();
        let both = out.auto_lists.len();
        assert!(
            out.band_activity_lists.len() >= both,
            "Auto gets no RankedList that Band Activity does not get"
        );
        let alone = out.band_activity_lists.split_off(both);
        assert_eq!(
            out.auto_lists, out.band_activity_lists,
            "the RankedLists before are the same at both ports"
        );
        alone
    }

    /// The RankedLists Band Activity got, after asserting that Auto got the same ones.
    pub fn lists(&self) -> Vec<RankedList> {
        let out = self.out.borrow();
        assert_eq!(
            out.auto_lists, out.band_activity_lists,
            "Auto and Band Activity get the same RankedLists"
        );
        out.band_activity_lists.clone()
    }

    pub fn last_list(&self) -> RankedList {
        self.lists()
            .last()
            .cloned()
            .expect("a RankedList was given")
    }

    /// The RankedMessages given to Band Activity on their own, after asserting that Rx
    /// Frequency got the same ones.
    pub fn direct(&self) -> Vec<RankedMessage> {
        let out = self.out.borrow();
        assert_eq!(
            out.band_activity_messages, out.rx_frequency_messages,
            "Band Activity and Rx Frequency get the same RankedMessages"
        );
        out.band_activity_messages.clone()
    }

    pub fn wanted_worked(&self) -> Vec<WantedWorked> {
        self.settings.borrow().wanted_worked.clone()
    }
}

impl Default for Bench {
    fn default() -> Self {
        Self::new()
    }
}

/// The RankedMessage of the list whose decoded message has this content; exactly one.
pub fn ranked<'a>(list: &'a RankedList, content: &str) -> &'a RankedMessage {
    let found: Vec<&RankedMessage> = list
        .ranked_messages
        .iter()
        .filter(|r| r.decoded_message.content == content)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "one RankedMessage of {content:?} in {list:#?}"
    );
    found[0]
}

/// The contents of the list in its order, each with its rank.
pub fn order(list: &RankedList) -> Vec<(String, Option<u32>)> {
    list.ranked_messages
        .iter()
        .map(|r| (r.decoded_message.content.clone(), r.rank))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Settings.

/// The minimumSnrDb of the test strategy, which an operating strategy always has: below every
/// SNR the tests give unless a test sets its own; a value of the test.
pub const TEST_MINIMUM_SNR_DB: i32 = -30;

/// The keys of the test strategy: every band, the callsign not WorkedBefore on the band by the
/// basis notConfirmed, a station worked on the band in the OperatingMode skipped, every region,
/// every record, a minimum SNR below every SNR the tests give, no filter list, no order.
pub fn strategy_keys() -> RankingKeys {
    RankingKeys {
        bands: None,
        skip_worked: Some(true),
        worked_before_thing: vec![WorkedBeforeThing::CallsignKey],
        worked_before_scope: Some(WorkedBeforeScope::ThisBand),
        worked_before_basis: Some(WorkedBeforeBasis::NotConfirmed),
        region: Some(RegionKind::All),
        region_continents: Vec::new(),
        minimum_snr_db: Some(TEST_MINIMUM_SNR_DB),
        worked_since: Some(WorkedSince {
            kind: WindowKind::All,
            first_date: None,
            last_date: None,
        }),
        treat73_as_cq: Some(false),
        dxcc_entities: DXCCEntityList {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        states: USStateFilter {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        cq_directives: CQDirectiveList {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        order: Vec::new(),
    }
}

/// The keys of a contest: only bands and the lists count (Settings,
/// Contest::rankingKeys); the others absent and empty.
pub fn contest_keys() -> RankingKeys {
    RankingKeys {
        bands: None,
        skip_worked: None,
        worked_before_thing: Vec::new(),
        worked_before_scope: None,
        worked_before_basis: None,
        region: None,
        region_continents: Vec::new(),
        minimum_snr_db: None,
        worked_since: None,
        treat73_as_cq: None,
        dxcc_entities: DXCCEntityList {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        states: USStateFilter {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        cq_directives: CQDirectiveList {
            included: Vec::new(),
            excluded: Vec::new(),
        },
        order: Vec::new(),
    }
}

pub fn auto_keys() -> AutoKeys {
    AutoKeys {
        leave_mode: LeaveMode::Calls,
        leave_calls: Some(3),
        leave_calls_heard: None,
        gone_minutes: None,
        tx_changes: None,
        move_every_heard: 0,
        move_every_not_heard: 0,
        move_every_no_reports: 0,
        cq_when_idle: false,
        cq_wait_periods: 0,
        retry_minutes: 0,
        cq_quiet_periods: 0,
        cq_calls: 0,
        leave_for_calling_stations: true,
    }
}

pub fn strategy(
    name: &str,
    keys: RankingKeys,
    sound: Option<OperatorAlertSound>,
) -> OperatingStrategy {
    OperatingStrategy {
        name: name.into(),
        ranking_keys: keys,
        auto_keys: auto_keys(),
        operator_alert_sound: sound,
        highlights: strategy_highlights(),
    }
}

/// The test contest on these bands: duplicates per band, onePlusPer3000Km, a Multiplier per
/// field and band, FT8 and FT4 counted, its sound chime.
pub fn contest(bands: &[&str]) -> Contest {
    Contest {
        id: "TESTC".into(),
        adif_contest_id: Some(CONTEST_ADIF_ID.into()),
        name: CONTEST_NAME.into(),
        contest_special_activity: Activity::WwDigi,
        cq_words: vec!["TEST".into()],
        bands: bands.iter().map(|b| b.to_string()).collect(),
        duplicate_qso_rule: DuplicateQSORule::PerBand,
        points_rule: PointsRule::OnePlusPer3000Km,
        multiplier_rule: MultiplierRule::FieldPerBand,
        counted_modes: CountedModes::Ft8Ft4,
        automation_text: String::new(),
        notes: Vec::new(),
        ranking_keys: contest_keys(),
        auto_keys: auto_keys(),
        operator_alert_sound: Some(OperatorAlertSound::Chime),
        highlights: contest_highlights(),
    }
}

// ---------------------------------------------------------------------------------------------
// The highlights, as docs/sysml/settings/Settings.sysml ships them.

/// Every HighlightClass by its name in the SysmlModel.
pub const HIGHLIGHT_CLASSES: [(&str, HighlightClass); 16] = {
    use HighlightClass::*;
    [
        ("toOwnCallsign", ToOwnCallsign),
        ("namesOwnCallsign", NamesOwnCallsign),
        ("notWorkedBeforeContinent", NotWorkedBeforeContinent),
        ("notWorkedBeforeContinentBand", NotWorkedBeforeContinentBand),
        ("notWorkedBeforeCQZone", NotWorkedBeforeCQZone),
        ("notWorkedBeforeCQZoneBand", NotWorkedBeforeCQZoneBand),
        ("notWorkedBeforeItuZone", NotWorkedBeforeItuZone),
        ("notWorkedBeforeItuZoneBand", NotWorkedBeforeItuZoneBand),
        ("notWorkedBeforeDXCCEntity", NotWorkedBeforeDXCCEntity),
        (
            "notWorkedBeforeDXCCEntityBand",
            NotWorkedBeforeDXCCEntityBand,
        ),
        ("notWorkedBeforeGrid", NotWorkedBeforeGrid),
        ("notWorkedBeforeGridBand", NotWorkedBeforeGridBand),
        ("notWorkedBeforeCallsign", NotWorkedBeforeCallsign),
        ("notWorkedBeforeCallsignBand", NotWorkedBeforeCallsignBand),
        ("cq", Cq),
        ("newMultiplier", NewMultiplier),
    ]
};

/// BuiltinOperatingStrategies::base, its highlights.
pub fn strategy_highlights() -> Vec<HighlightEntry> {
    model_highlights("attribute base : OperatingStrategy", ":>> highlights = (")
}

/// ContestTable::contestHighlights.
pub fn contest_highlights() -> Vec<HighlightEntry> {
    model_highlights("attribute contestHighlights : HighlightEntry", "= (")
}

/// The HighlightEntries Settings.sysml writes in the first list `list` begins after `owner`.
fn model_highlights(owner: &str, list: &str) -> Vec<HighlightEntry> {
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(|| {
        let path = format!(
            "{}/../../docs/sysml/settings/Settings.sysml",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    });
    let (_, rest) = text.split_once(owner).expect(owner);
    let (_, rest) = rest.split_once(list).expect(list);
    let (entries, _) = rest.split_once(';').expect("the end of the list");
    entries
        .split("new HighlightEntry(")
        .skip(1)
        .map(|entry| {
            let after = |name: &str| {
                let (_, value) = entry.split_once(name).expect(name);
                value.split([',', ')']).next().expect(name).trim()
            };
            let name = after("highlightClass = HighlightClass::");
            HighlightEntry {
                highlight_class: HIGHLIGHT_CLASSES
                    .iter()
                    .find(|(n, _)| *n == name)
                    .unwrap_or_else(|| panic!("no HighlightClass {name}"))
                    .1,
                on: after("on = ").parse().expect("on"),
                background: after("background = ").trim_matches('"').into(),
            }
        })
        .collect()
}

/// The entry of this class.
pub fn entry_of(highlights: &mut [HighlightEntry], class: HighlightClass) -> &mut HighlightEntry {
    highlights
        .iter_mut()
        .find(|e| e.highlight_class == class)
        .unwrap_or_else(|| panic!("no {class:?} in the highlights"))
}

/// The highlight a message has when the entry of this class decides.
pub fn background(highlights: &[HighlightEntry], class: HighlightClass) -> Option<String> {
    let entry = highlights.iter().find(|e| e.highlight_class == class);
    Some(entry.expect("the class in the list").background.clone())
}

pub fn display_settings(miles: bool) -> DisplaySettings {
    DisplaySettings {
        theme: Theme::Day,
        waterfall_rows: WaterfallRows::Detailed,
        zero_db: 0,
        gain_db: 0,
        speed: 1.0,
        flatten: false,
        spectrum_line: false,
        signal_height_px: None,
        distance_in_miles: miles,
        alert_sound: true,
        alert_notification: false,
        tx_messages_to_rx_frequency: false,
        show_fox_codes: false,
    }
}

pub fn most_wanted(rows: &[(u32, u32)]) -> MostWantedList {
    MostWantedList {
        date: "2026-11-01".into(),
        rows: rows
            .iter()
            .map(|&(rank, adif)| MostWantedRow {
                most_wanted_rank: rank,
                adif_number: adif,
            })
            .collect(),
    }
}

pub fn wanted(pattern: &str, added_utc_ms: i64) -> WantedEntry {
    WantedEntry {
        pattern: pattern.into(),
        added_utc_ms,
    }
}

// ---------------------------------------------------------------------------------------------
// The CountryFile of the tests: one entry for each key, none exact, none with a value of its own.

/// (name, keys, continent, CQ zone, ITU zone, latitude, longitude east, ADIF number)
type EntityRow = (
    &'static str,
    &'static [&'static str],
    Continent,
    u32,
    u32,
    f64,
    f64,
    Option<u32>,
);

const ENTITIES: &[EntityRow] = &[
    (
        "Switzerland",
        &["HB"],
        Continent::Eu,
        14,
        28,
        47.0,
        8.0,
        Some(287),
    ),
    (
        "Germany",
        &["DL", "DK"],
        Continent::Eu,
        14,
        28,
        51.0,
        10.0,
        Some(230),
    ),
    (
        "France",
        &["F"],
        Continent::Eu,
        14,
        27,
        46.0,
        2.0,
        Some(227),
    ),
    (
        "Italy",
        &["I"],
        Continent::Eu,
        15,
        28,
        42.0,
        12.0,
        Some(248),
    ),
    (
        "Sicily",
        &["IT9"],
        Continent::Eu,
        15,
        28,
        37.5,
        14.0,
        Some(248),
    ),
    (
        "Vienna Intl Ctr",
        &["4U1V"],
        Continent::Eu,
        15,
        28,
        48.2,
        16.4,
        None,
    ),
    (
        "Japan",
        &["JA"],
        Continent::As,
        25,
        45,
        36.0,
        138.0,
        Some(339),
    ),
    (
        "Ogasawara",
        &["JD1"],
        Continent::As,
        27,
        45,
        27.0,
        142.0,
        Some(192),
    ),
    (
        "Republic of Korea",
        &["HL"],
        Continent::As,
        25,
        44,
        37.5,
        127.0,
        Some(137),
    ),
    (
        "Asiatic Russia",
        &["UA9"],
        Continent::As,
        17,
        30,
        55.0,
        73.0,
        Some(15),
    ),
    (
        "United States",
        &["K", "W", "N"],
        Continent::Na,
        5,
        8,
        37.0,
        -91.0,
        Some(291),
    ),
    (
        "Alaska",
        &["KL"],
        Continent::Na,
        1,
        1,
        61.0,
        -150.0,
        Some(6),
    ),
    ("Canada", &["VE"], Continent::Na, 5, 9, 45.0, -75.0, Some(1)),
    (
        "Brazil",
        &["PY"],
        Continent::Sa,
        11,
        15,
        -10.0,
        -53.0,
        Some(108),
    ),
    (
        "Baker & Howland Islands",
        &["KH1"],
        Continent::Oc,
        31,
        61,
        0.0,
        -176.0,
        Some(20),
    ),
];

pub fn entity(name: &str) -> DXCCEntity {
    let row = ENTITIES
        .iter()
        .find(|r| r.0 == name)
        .unwrap_or_else(|| panic!("no entity {name} in the test CountryFile"));
    DXCCEntity {
        name: row.0.into(),
        shown_name: row.0.into(),
        primary_prefix: row.1[0].into(),
        continent: row.2,
        cq_zone: row.3,
        itu_zone: row.4,
        latitude_deg: row.5,
        longitude_deg: row.6,
        dxcc_number: row.7,
    }
}

pub fn country_file() -> CountryFile {
    let dxcc_entities: Vec<DXCCEntity> = ENTITIES.iter().map(|r| entity(r.0)).collect();
    let mut entries = Vec::new();
    for row in ENTITIES {
        for key in row.1 {
            entries.push(entry(key, entity(row.0)));
        }
    }
    CountryFile {
        dxcc_entities,
        entries,
    }
}

pub fn entry(key: &str, dxcc_entity: DXCCEntity) -> CountryFileEntry {
    CountryFileEntry {
        key: key.into(),
        exact: false,
        dxcc_entity,
        cq_zone: None,
        itu_zone: None,
        continent: None,
        latitude_deg: None,
        longitude_deg: None,
    }
}

/// The test CountryFile without the entries of this entity.
pub fn country_file_without(name: &str) -> CountryFile {
    let mut file = country_file();
    file.entries.retain(|e| e.dxcc_entity.name != name);
    file
}

// ---------------------------------------------------------------------------------------------
// Decoded messages, as the band picture gives them (WsjtRustBandPicture::DecodedMessage).

pub fn call(c: &str) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsCallsign,
        text: Some(c.into()),
        hash_bits: None,
        hash_value: None,
    }
}

pub fn token(t: &str) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsToken,
        text: Some(t.into()),
        hash_bits: None,
        hash_value: None,
    }
}

/// A hashed callsign receive has filled in: its text is the callsign in angle brackets
/// ('CL-024-01').
pub fn hash_filled(c: &str) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsHash,
        text: Some(format!("<{c}>")),
        hash_bits: Some(22),
        hash_value: Some(0x2A_BCDE),
    }
}

/// A hashed callsign not resolved: no text ('CL-024-01').
pub fn hash_unresolved() -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsHash,
        text: None,
        hash_bits: Some(22),
        hash_value: Some(0x15_4321),
    }
}

fn field_text(f: &CallsignField) -> String {
    match (&f.callsign_kind, &f.text) {
        (_, Some(t)) => t.clone(),
        (CallsignFieldKind::IsHash, None) => "<...>".into(),
        (_, None) => String::new(),
    }
}

pub fn exch_grid(g: &str) -> QSOExchange {
    QSOExchange {
        exchange_kind: QSOExchangeKind::Grid,
        text_value: Some(g.into()),
        numeric_value: None,
    }
}

pub fn exch_report(db: i32) -> QSOExchange {
    QSOExchange {
        exchange_kind: QSOExchangeKind::Report,
        text_value: None,
        numeric_value: Some(db),
    }
}

/// RRR, RR73 or 73.
pub fn exch_roger(word: &str) -> QSOExchange {
    QSOExchange {
        exchange_kind: QSOExchangeKind::RogerOr73,
        text_value: Some(word.into()),
        numeric_value: None,
    }
}

pub fn exch_blank() -> QSOExchange {
    QSOExchange {
        exchange_kind: QSOExchangeKind::Blank,
        text_value: None,
        numeric_value: None,
    }
}

pub fn exch_state(state: &str) -> QSOExchange {
    QSOExchange {
        exchange_kind: QSOExchangeKind::StateOrProvince,
        text_value: Some(state.into()),
        numeric_value: None,
    }
}

fn exch_text(e: &QSOExchange) -> String {
    match e.exchange_kind {
        QSOExchangeKind::Blank => String::new(),
        QSOExchangeKind::Report => {
            let v = e.numeric_value.unwrap_or(0);
            if v < 0 {
                format!("-{:02}", -v)
            } else {
                format!("+{v:02}")
            }
        }
        _ => e.text_value.clone().unwrap_or_default(),
    }
}

pub fn decoded(
    content: &str,
    family: Option<MessageFamily>,
    fields: Option<PayloadFields>,
) -> DecodedMessage {
    DecodedMessage {
        content: content.into(),
        frequency_hz: 1500.0,
        period_start_ms: T0,
        snr_db: -10,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family,
        fields,
        message_number: 0,
        for_rx_frequency: false,
    }
}

/// A standard message of these fields; its text as WSJT-X shows it.
pub fn std_fields(to: CallsignField, from: CallsignField, exchange: QSOExchange) -> DecodedMessage {
    let mut text = format!("{} {}", field_text(&to), field_text(&from));
    let tail = exch_text(&exchange);
    if !tail.is_empty() {
        text.push(' ');
        text.push_str(&tail);
    }
    decoded(
        &text,
        Some(MessageFamily::Standard),
        Some(PayloadFields::Standard(StandardFields {
            to_callsign: to,
            from_callsign: from,
            ack: false,
            exchange,
        })),
    )
}

/// A standard message from one callsign to another.
pub fn std_msg(to: &str, from: &str, exchange: QSOExchange) -> DecodedMessage {
    std_fields(call(to), call(from), exchange)
}

/// "CQ <from> [grid]".
pub fn cq(from: &str, grid: Option<&str>) -> DecodedMessage {
    std_fields(
        token("CQ"),
        call(from),
        grid.map(exch_grid).unwrap_or_else(exch_blank),
    )
}

/// "CQ <word> <from> [grid]": a CQ with a CQ directive.
pub fn cq_word(word: &str, from: &str, grid: Option<&str>) -> DecodedMessage {
    std_fields(
        token(&format!("CQ {word}")),
        call(from),
        grid.map(exch_grid).unwrap_or_else(exch_blank),
    )
}

/// An RTTY Roundup message with a state as its QSO exchange.
pub fn rtty_roundup(to: &str, from: &str, state: &str) -> DecodedMessage {
    decoded(
        &format!("{to} {from} 579 {state}"),
        Some(MessageFamily::RttyRoundup),
        Some(PayloadFields::RttyRoundup(RTTYRoundupFields {
            tu: false,
            to_callsign: call(to),
            from_callsign: call(from),
            ack: false,
            rst: 579,
            exchange: exch_state(state),
        })),
    )
}

pub fn field_day(to: &str, from: &str, class: &str, section: &str) -> DecodedMessage {
    decoded(
        &format!("{to} {from} 1{class} {section}"),
        Some(MessageFamily::FieldDay),
        Some(PayloadFields::FieldDay(FieldDayFields {
            to_callsign: call(to),
            from_callsign: call(from),
            ack: false,
            transmitters: 1,
            class: class.into(),
            section: section.into(),
        })),
    )
}

/// "CQ <full>": a nonstandard callsign calling CQ.
pub fn nonstandard_cq(full: &str) -> DecodedMessage {
    decoded(
        &format!("CQ {full}"),
        Some(MessageFamily::Nonstandard),
        Some(PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: call(full),
            hashed_callsign: hash_unresolved(),
            hash_second: false,
            cq: true,
            roger_word: String::new(),
        })),
    )
}

/// "<first> RR73; <second> <fox> <report>": a DXpedition message with the Fox's hashed
/// callsign filled in.
pub fn dxpedition(first: &str, second: &str, fox: &str, report_db: i32) -> DecodedMessage {
    decoded(
        &format!("{first} RR73; {second} <{fox}> {report_db:+03}"),
        Some(MessageFamily::Dxpedition),
        Some(PayloadFields::Dxpedition(DXpeditionFields {
            first_callsign: call(first),
            second_callsign: call(second),
            hashed_callsign: hash_filled(fox),
            report_db,
        })),
    )
}

pub fn free_text(text: &str) -> DecodedMessage {
    decoded(
        text,
        Some(MessageFamily::FreeText),
        Some(PayloadFields::FreeText(FreeTextFields {
            value: text.into(),
        })),
    )
}

pub fn telemetry(hex: &str) -> DecodedMessage {
    decoded(
        hex,
        Some(MessageFamily::Telemetry),
        Some(PayloadFields::Telemetry(TelemetryFields {
            value: hex.into(),
        })),
    )
}

/// A message of the family wspr, which has no fields.
pub fn wspr(text: &str) -> DecodedMessage {
    decoded(text, Some(MessageFamily::Wspr), None)
}

pub trait MessageExt {
    fn snr(self, db: i32) -> Self;
    fn hz(self, hz: f64) -> Self;
}

impl MessageExt for DecodedMessage {
    fn snr(mut self, db: i32) -> Self {
        self.snr_db = db;
        self
    }
    fn hz(mut self, hz: f64) -> Self {
        self.frequency_hz = hz;
        self
    }
}

// ---------------------------------------------------------------------------------------------
// Records of the shack log (WsjtRustShackLog::ShackLogRecord).

static CONTACT_ID: AtomicU64 = AtomicU64::new(1);

/// A record of an FT8 QSO, not confirmed, without grid locator.
pub fn rec(callsign: &str, band: Option<&str>, qso_date: &str, time_on: &str) -> ShackLogRecord {
    ShackLogRecord {
        call: callsign.into(),
        gridsquare: None,
        mode: "FT8".into(),
        submode: None,
        rst_sent: Some("-10".into()),
        rst_rcvd: Some("-12".into()),
        qso_date: qso_date.into(),
        time_on: time_on.into(),
        qso_date_off: None,
        time_off: None,
        band: band.map(|b| b.to_string()),
        freq: None,
        station_callsign: Some(SHACK_CALL.into()),
        my_gridsquare: Some(SHACK_GRID.into()),
        tx_pwr: None,
        comment: None,
        name: None,
        operator: None,
        prop_mode: None,
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: None,
        stx_string: None,
        srx: None,
        contest_id: None,
        srx_string: None,
        class: None,
        arrl_sect: None,
        state: None,
        lotw_qsl_sent: "N".into(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: format!("test-{}", CONTACT_ID.fetch_add(1, Ordering::Relaxed)),
    }
}

pub trait RecordExt {
    /// Confirmed by LoTW (Y).
    fn confirmed(self) -> Self;
    fn grid(self, g: &str) -> Self;
    fn mode(self, mode: &str, submode: Option<&str>) -> Self;
    /// An FT4 QSO: ADIF mode MFSK, submode FT4.
    fn ft4(self) -> Self;
    fn state(self, s: &str) -> Self;
    /// Logged under the test contest's Contest ID.
    fn in_contest(self) -> Self;
    fn contest_id(self, id: &str) -> Self;
    /// The QSO ended at this date and time of UTC, as ADIF writes them.
    fn ended(self, qso_date_off: &str, time_off: &str) -> Self;
}

impl RecordExt for ShackLogRecord {
    fn confirmed(mut self) -> Self {
        self.lotw_qsl_rcvd = Some("Y".into());
        self
    }
    fn grid(mut self, g: &str) -> Self {
        self.gridsquare = Some(g.into());
        self
    }
    fn mode(mut self, mode: &str, submode: Option<&str>) -> Self {
        self.mode = mode.into();
        self.submode = submode.map(|s| s.to_string());
        self
    }
    fn ft4(self) -> Self {
        self.mode("MFSK", Some("FT4"))
    }
    fn state(mut self, s: &str) -> Self {
        self.state = Some(s.into());
        self
    }
    fn in_contest(self) -> Self {
        self.contest_id(CONTEST_ADIF_ID)
    }
    fn contest_id(mut self, id: &str) -> Self {
        self.contest_id = Some(id.into());
        self
    }
    fn ended(mut self, qso_date_off: &str, time_off: &str) -> Self {
        self.qso_date_off = Some(qso_date_off.into());
        self.time_off = Some(time_off.into());
        self
    }
}

// ---------------------------------------------------------------------------------------------
// The reference of the distances: a sphere of QSOValueOrder::earthRadiusKm between the centres
// of four-character squares ('CL-097-03', 'CL-055-02', 'CL-063-09'), computed here independently
// of ranking by the haversine formula.

/// The centre of the four-character square of a grid locator: (latitude, longitude east).
pub fn grid_centre(grid: &str) -> (f64, f64) {
    let b = grid.as_bytes();
    let lon = (b[0] - b'A') as f64 * 20.0 - 180.0 + (b[2] - b'0') as f64 * 2.0 + 1.0;
    let lat = (b[1] - b'A') as f64 * 10.0 - 90.0 + (b[3] - b'0') as f64 + 0.5;
    (lat, lon)
}

/// The centre of a grid locator of four or six characters: of its square, or of its subsquare
/// (2/24 degree of longitude by 1/24 degree of latitude).
pub fn locator_centre(grid: &str) -> (f64, f64) {
    let (lat, lon) = grid_centre(grid);
    let b = grid.as_bytes();
    if b.len() < 6 {
        return (lat, lon);
    }
    let sub_lon = (b[4].to_ascii_uppercase() - b'A') as f64;
    let sub_lat = (b[5].to_ascii_uppercase() - b'A') as f64;
    (
        lat - 0.5 + sub_lat / 24.0 + 1.0 / 48.0,
        lon - 1.0 + sub_lon / 12.0 + 1.0 / 24.0,
    )
}

/// The ms of UTC of a civil date and time, by counting the days of every year and month since
/// 1970-01-01: a reference independent of ranking's conversion of dates.
pub fn utc_ms(year: i64, month: usize, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    let leap = |y: i64| (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let mut days: i64 = (1970..year).map(|y| if leap(y) { 366 } else { 365 }).sum();
    let month_days = [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    days += month_days[..month - 1].iter().sum::<i64>();
    days += day - 1;
    (((days * 24 + hour) * 60 + minute) * 60 + second) * 1000
}

/// The great-circle angle in radians.
pub fn angle_rad(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (la1, lo1) = (a.0.to_radians(), a.1.to_radians());
    let (la2, lo2) = (b.0.to_radians(), b.1.to_radians());
    let h = ((la2 - la1) / 2.0).sin().powi(2)
        + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * h.sqrt().asin()
}

/// The distance in km, not rounded.
pub fn km_raw(a: (f64, f64), b: (f64, f64)) -> f64 {
    angle_rad(a, b) * QSOValueOrder::EARTH_RADIUS_KM as f64
}

/// Rounded to the nearest, a half up.
pub fn round_half_up(x: f64) -> u32 {
    (x + 0.5).floor() as u32
}

/// The initial bearing from a to b in whole degrees, 0 to 359.
pub fn azimuth_deg(a: (f64, f64), b: (f64, f64)) -> u32 {
    let (la1, lo1) = (a.0.to_radians(), a.1.to_radians());
    let (la2, lo2) = (b.0.to_radians(), b.1.to_radians());
    let y = (lo2 - lo1).sin() * la2.cos();
    let x = la1.cos() * la2.sin() - la1.sin() * la2.cos() * (lo2 - lo1).cos();
    let deg = (y.atan2(x).to_degrees() + 360.0) % 360.0;
    round_half_up(deg) % 360
}

/// The miles of a distance in km before it is rounded ('CL-055-02').
pub fn miles(km_raw: f64) -> u32 {
    round_half_up(km_raw / 1.609344)
}

/// The position of a DXCCEntity of the test CountryFile.
pub fn position(name: &str) -> (f64, f64) {
    let e = entity(name);
    (e.latitude_deg, e.longitude_deg)
}

/// The list with OTHER as every highlight.
pub fn with_other_highlights(mut list: RankedList) -> RankedList {
    for ranked in &mut list.ranked_messages {
        ranked.highlight = Some(OTHER.into());
    }
    list
}

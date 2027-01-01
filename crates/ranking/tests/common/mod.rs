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
    CallsignField, CallsignFieldKind, DXpeditionFields, DecodedMessage, FreeTextFields,
    MessageFamily, NonstandardFields, PayloadFields, RTTYRoundupFields, StandardFields,
    TelemetryFields,
};
use wsjt_rust_ranking::qso::{Activity, Leaving, QSOExchange, QSOExchangeKind, WaitingCaller};
use wsjt_rust_ranking::receive::{NewSource, PeriodDecoded};
use wsjt_rust_ranking::settings::{
    AutoKeys, CQDirectiveList, Contest, Continent, CountedModes, CountryFile, CountryFileEntry,
    DXCCEntity, DXCCEntityList, DisplaySettings, DuplicateQSORule, HighlightClass, HighlightEntry,
    LeaveMode, MostWantedList, MultiplierRule, OperatingMode, OperatingStrategy,
    OperatorAlertSound, PointsRule, RankingKeys, RegionKind, Theme, USStateFilter, WantedEntry,
    WantedWorked, WaterfallRows, WindowKind, WorkedBeforeBasis, WorkedBeforeScope,
    WorkedBeforeThing, WorkedSince,
};
use wsjt_rust_ranking::shack_log::{ShackLogRecord, StationLoggedLast};
use wsjt_rust_ranking::{
    AutoSeam, BandActivitySeam, BandPictureSeam, RankedList, RankedMessage, Ranking, RankingSeams,
    RxFrequencySeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    WorkedBeforeSeam,
};

/// 2026-12-14T12:00:00Z in ms of UTC: the start of the first period of a test.
pub const T0: i64 = 1_797_249_600_000;
/// The UTC date of T0 as ADIF writes it.
pub const T0_DATE: &str = "20261214";
/// The length of an FT8 period, a value of the test.
pub const PERIOD_MS: i64 = 15_000;
pub const SHACK_CALL: &str = "HB9BLA";
pub const SHACK_GRID: &str = "JN47";
pub const STRATEGY_NAME: &str = "Test strategy";
pub const CONTEST_NAME: &str = "Test contest";
/// The Contest ID the test contest's QSOs are logged with ('CL-085-02').
pub const CONTEST_ADIF_ID: &str = "TEST-DIGI";
/// The moment the test contest was selected, as the station writes it.
pub const CONTEST_SELECTED_AT: &str = "2026-12-14T11:00:00Z";

// ---------------------------------------------------------------------------------------------
// The tip expected when no sender can be identified.
pub const NO_OTHER_STATION: &str = "names no other station";

// ---------------------------------------------------------------------------------------------
// The TestFakes.

/// A value a fake gives by the same `Arc` while the test leaves it alone. Changing it while
/// ranking holds that `Arc` makes another.
#[derive(Debug, Clone)]
pub struct Shared<T>(Arc<T>);

impl<T> Shared<T> {
    /// A value that others share too.
    pub fn of(arc: Arc<T>) -> Self {
        Shared(arc)
    }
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

/// The values of SettingsPort a test sets or changes.
#[derive(Debug, Clone)]
pub struct SettingsState {
    pub callsign: String,
    pub grid_locator: String,
    /// The CQ words the shack accepts.
    pub cq_words: Vec<String>,
    pub operating_strategies: Vec<OperatingStrategy>,
    pub contests: Vec<Contest>,
    /// The id of the contest selected for the shack.
    pub selected_contest: Option<String>,
    /// The moment it was selected.
    pub contest_selected_at: String,
    pub country_file_in_use: Shared<CountryFile>,
    pub wanted: Vec<WantedEntry>,
    pub worked: Vec<WantedWorked>,
    pub most_wanted: Option<MostWantedList>,
    pub continent: Option<Continent>,
    pub miles: bool,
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
        let state = self.0.borrow();
        state
            .selected_contest
            .as_ref()
            .map(|_| state.contest_selected_at.clone())
    }
    fn most_wanted_list_in_use(&self) -> Option<MostWantedList> {
        self.0.borrow().most_wanted.clone()
    }
    fn country_file_in_use(&self) -> Arc<CountryFile> {
        self.0.borrow().country_file_in_use.arc()
    }
    fn wanted_list(&self) -> Vec<WantedEntry> {
        self.0.borrow().wanted.clone()
    }
    fn shack_continent(&self) -> Option<Continent> {
        self.0.borrow().continent
    }
    fn cq_words(&self) -> Vec<String> {
        self.0.borrow().cq_words.clone()
    }
    fn display_settings(&self) -> DisplaySettings {
        DisplaySettings {
            distance_in_miles: self.0.borrow().miles,
            ..display_settings()
        }
    }
    fn wanted_worked(&mut self, entry: WantedWorked) {
        self.0.borrow_mut().worked.push(entry);
    }
}

/// The attribute of BandPicturePort a test sets or changes.
#[derive(Debug, Clone)]
pub struct BandPictureState {
    pub spots: bool,
    pub heard: Vec<String>,
    pub receive_ready: bool,
}

pub struct FakeBandPicture(pub Rc<RefCell<BandPictureState>>);

impl BandPictureSeam for FakeBandPicture {
    fn receive_ready(&self) -> bool {
        self.0.borrow().receive_ready
    }
    fn psk_spots_in_use(&self) -> bool {
        self.0.borrow().spots
    }
    fn heard_by(&self) -> Vec<String> {
        self.0.borrow().heard.clone()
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

/// The attributes of Ranking the station binds, as far as a test sets or changes them.
#[derive(Debug, Clone)]
pub struct StationState {
    pub auto: bool,
    pub other: Option<String>,
    pub left: Option<Leaving>,
    /// Who waits for an answer. `Bench::give` adds each who calls, as the QSO does before ranking
    /// gets his message; the test takes off whoever has his answer.
    pub waiting: Vec<WaitingCaller>,
    pub logged_last: Option<StationLoggedLast>,
    pub activity: Activity,
    pub uncallable: Option<String>,
    pub mode: OperatingMode,
    pub selected_strategy: OperatingStrategy,
    pub band: Option<String>,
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
        self.0.borrow().mode
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other.clone()
    }
    fn left(&self) -> Option<Leaving> {
        self.0.borrow().left.clone()
    }
    fn activity_in_force(&self) -> Activity {
        self.0.borrow().activity
    }
    fn waiting_callers(&self) -> Vec<WaitingCaller> {
        self.0.borrow().waiting.clone()
    }
    fn station_logged_last(&self) -> Option<StationLoggedLast> {
        self.0.borrow().logged_last.clone()
    }
    fn callsign_callable(&self, call: &str) -> bool {
        self.0.borrow().uncallable.as_deref() != Some(call)
    }
}

/// The RankedLists ranking sent to Auto (RankedListPort) and to Band Activity (RankingPort), and the
/// RankedMessages it sent Band Activity by themselves, each in the order sent.
#[derive(Debug, Default)]
pub struct Outputs {
    pub auto_lists: Vec<RankedList>,
    pub band_activity_lists: Vec<RankedList>,
    pub band_activity_messages: Vec<RankedMessage>,
    pub rx_messages: Vec<RankedMessage>,
}

pub struct RecordingAuto(pub Rc<RefCell<Outputs>>);

impl AutoSeam for RecordingAuto {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        self.0.borrow_mut().auto_lists.push(ranked_list);
    }
}

pub struct RecordingBandActivity(pub Rc<RefCell<Outputs>>);

impl BandActivitySeam for RecordingBandActivity {
    fn ranked_list(&mut self, ranked_list: RankedList) {
        self.0.borrow_mut().band_activity_lists.push(ranked_list);
    }
    fn ranked_message(&mut self, ranked_message: RankedMessage) {
        self.0
            .borrow_mut()
            .band_activity_messages
            .push(ranked_message);
    }
}

/// Rx Frequency (RankedMessagePort).
pub struct FakeRxFrequency(pub Rc<RefCell<Outputs>>);

impl RxFrequencySeam for FakeRxFrequency {
    fn ranked_message(&mut self, message: RankedMessage) {
        self.0.borrow_mut().rx_messages.push(message);
    }
}

// ---------------------------------------------------------------------------------------------
// The set-up of the shack and of the station, before ranking starts.

#[derive(Debug, Clone)]
pub struct Setup {
    /// The rankingKeys of the selected strategy STRATEGY_NAME.
    pub keys: RankingKeys,
    /// Some: this contest is selected for the shack at CONTEST_SELECTED_AT.
    pub contest: Option<Contest>,
    pub country_file: CountryFile,
    pub receive_ready: bool,
    pub records: Vec<ShackLogRecord>,
    pub band: Option<String>,
}

impl Default for Setup {
    fn default() -> Self {
        Setup {
            keys: strategy_keys(),
            contest: None,
            country_file: country_file(),
            receive_ready: true,
            records: Vec::new(),
            band: Some("20m".into()),
        }
    }
}

impl Setup {
    /// The selected strategy as the settings hold it.
    pub fn strategy(&self) -> OperatingStrategy {
        OperatingStrategy {
            name: STRATEGY_NAME.into(),
            ranking_keys: self.keys.clone(),
            auto_keys: auto_keys(),
            operator_alert_sound: Some(OperatorAlertSound::Bell),
            highlights: strategy_highlights(),
        }
    }
}

/// The contents of the CQs of a RankedList, in its order.
pub fn cqs(list: &RankedList) -> Vec<&str> {
    let contents = list.ranked_messages.iter();
    let contents = contents.map(|r| r.decoded_message.content.as_str());
    contents.filter(|c| c.starts_with("CQ ")).collect()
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
        let settings = SettingsState {
            callsign: SHACK_CALL.into(),
            grid_locator: SHACK_GRID.into(),
            cq_words: Vec::new(),
            operating_strategies: vec![setup.strategy()],
            contests: setup.contest.iter().cloned().collect(),
            selected_contest: setup.contest.as_ref().map(|c| c.id.clone()),
            contest_selected_at: CONTEST_SELECTED_AT.into(),
            country_file_in_use: setup.country_file.clone().into(),
            wanted: Vec::new(),
            worked: Vec::new(),
            most_wanted: None,
            continent: None,
            miles: false,
        };
        let station = StationState {
            selected_strategy: setup.strategy(),
            auto: false,
            other: None,
            left: None,
            waiting: Vec::new(),
            logged_last: None,
            activity: Activity::None,
            uncallable: None,
            mode: OperatingMode::Ft8,
            band: setup.band.clone(),
        };
        Self::of(settings, station, setup.records, setup.receive_ready)
    }

    /// Ranking started with these values of its neighbours.
    pub fn of(
        settings: SettingsState,
        station: StationState,
        records: Vec<ShackLogRecord>,
        receive_ready: bool,
    ) -> Self {
        let settings = Rc::new(RefCell::new(settings));
        let band_picture = Rc::new(RefCell::new(BandPictureState {
            receive_ready,
            spots: false,
            heard: Vec::new(),
        }));
        let log = Rc::new(RefCell::new(LogState {
            records: records.into(),
        }));
        let station = Rc::new(RefCell::new(station));
        let out = Rc::new(RefCell::new(Outputs::default()));
        let ranking = Ranking::new(RankingSeams {
            settings: Box::new(FakeSettings(settings.clone())),
            band_picture: Box::new(FakeBandPicture(band_picture.clone())),
            worked_before: Box::new(FakeWorkedBefore(log.clone())),
            station: Box::new(FakeStation(station.clone())),
            auto: Box::new(RecordingAuto(out.clone())),
            band_activity: Box::new(RecordingBandActivity(out.clone())),
            rx_frequency: Box::new(FakeRxFrequency(out.clone())),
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
        self.may_wait(&message);
        self.ranking.decoded_message(message.clone());
        message
    }

    /// Whoever sends the shack a message that needs an answer waits with it until he sends 73 or a
    /// message to another station, unless he is the QSO's other station; nobody does under the Hound
    /// ('CL-010-55').
    fn may_wait(&mut self, message: &DecodedMessage) {
        let mut station = self.station.borrow_mut();
        let (to, from, says_73) = match &message.fields {
            Some(PayloadFields::Standard(fields)) => (
                &fields.to_callsign,
                &fields.from_callsign,
                fields.exchange.text_value.as_deref() == Some("73"),
            ),
            Some(PayloadFields::RttyRoundup(fields)) => {
                (&fields.to_callsign, &fields.from_callsign, false)
            }
            _ => return,
        };
        let to = to.text.as_deref();
        let to_shack = to == Some(self.settings.borrow().callsign.as_str());
        let is_cq = to.is_none_or(|to| to.starts_with("CQ"));
        let Some(from) = from.text.as_deref() else {
            return;
        };
        let callsign = from.trim_matches(['<', '>']).to_string();
        let is_other = station.other.as_deref() == Some(callsign.as_str());
        if is_cq || is_other || station.activity == Activity::Hound {
            return;
        }
        station.waiting.retain(|w| w.callsign != callsign);
        if !to_shack || says_73 {
            return;
        }
        station.waiting.push(WaitingCaller {
            callsign,
            received_message: message.clone(),
        });
    }

    /// This caller has got his answer: he waits no more, and ranking is told of it.
    pub fn answered(&mut self, callsign: &str) {
        self.station(StationAttribute::WaitingCallers, |s| {
            s.waiting.retain(|w| w.callsign != callsign)
        });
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

    pub fn set_receive_ready(&mut self, receive_ready: bool) {
        self.band_picture.borrow_mut().receive_ready = receive_ready;
        self.ranking.receive_ready_changed();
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

// ---------------------------------------------------------------------------------------------
// Settings.

/// The minimumSnrDb of the test strategy, which an operating strategy always has: below every
/// SNR the tests give unless a test sets its own; a value of the test.
pub const TEST_MINIMUM_SNR_DB: i32 = -30;

/// The keys of the test strategy: the callsign not WorkedBefore on the band by the
/// basis notConfirmed, a station worked on the band in the OperatingMode skipped, every region,
/// every record, a minimum SNR below every SNR the tests give, no filter list, no order.
pub fn strategy_keys() -> RankingKeys {
    RankingKeys {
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

/// The keys of a contest: only the lists count (Settings,
/// Contest::rankingKeys); the others absent and empty.
pub fn contest_keys() -> RankingKeys {
    RankingKeys {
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
        tx_changes: None,
        leave_when_working_another: false,
        move_every_psk_heard: 0,
        move_every_psk_not_heard: 0,
        move_every_no_psk_spots: 0,
        cq_when_idle: false,
        cq_wait_periods: 0,
        retry_minutes: 0,
        cq_quiet_periods: 0,
        cq_calls: 0,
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

pub fn display_settings() -> DisplaySettings {
    DisplaySettings {
        theme: Theme::Day,
        waterfall_rows: WaterfallRows::Detailed,
        zero_db: 0,
        gain_db: 0,
        speed: 1.0,
        flatten: false,
        spectrum_line: false,
        signal_height_px: None,
        distance_in_miles: false,
        alert_sound: true,
        alert_notification: false,
        tx_messages_to_rx_frequency: false,
        show_fox_codes: false,
        waterfall_callsigns: true,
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
        "Australia",
        &["VK"],
        Continent::Oc,
        30,
        59,
        -23.7,
        132.3,
        Some(150),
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

/// The end of a QSO: RRR, RR73 or 73.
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

/// "CQ <from> [grid]".
pub fn cq(from: &str, grid: Option<&str>) -> DecodedMessage {
    std_fields(
        token("CQ"),
        call(from),
        grid.map(exch_grid).unwrap_or_else(exch_blank),
    )
}

/// "W1AW <from> 579 <state>": a message to another station that tells the sender's US state.
pub fn state_sent(from: &str, state: &str) -> DecodedMessage {
    decoded(
        &format!("W1AW {from} 579 {state}"),
        Some(MessageFamily::RttyRoundup),
        Some(PayloadFields::RttyRoundup(RTTYRoundupFields {
            tu: false,
            to_callsign: call("W1AW"),
            from_callsign: call(from),
            ack: false,
            rst: 579,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::StateOrProvince,
                text_value: Some(state.into()),
                numeric_value: None,
            },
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
}

impl MessageExt for DecodedMessage {
    fn snr(mut self, db: i32) -> Self {
        self.snr_db = db;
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
}

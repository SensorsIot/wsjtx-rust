use crate::band_picture::DecodedMessage;
use crate::receive::PeriodDecoded;
use crate::settings::{
    Continent, HighlightClass, HighlightEntry, OperatingMode, OperatorAlertSound,
};

#[derive(Debug, Clone, PartialEq)]
pub struct RankedList {
    pub period_decoded: PeriodDecoded,
    pub ranked_messages: Vec<RankedMessage>,
    pub off_band: bool,
    pub tally: Option<ContestTally>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankedMessage {
    pub decoded_message: DecodedMessage,
    pub dxpedition_addressee: Option<DXpeditionAddressee>,
    pub rank: Option<u32>,
    pub result_kind: Option<RankingResultKind>,
    pub grey: bool,
    pub why: Option<String>,
    pub contest_result: Option<ContestRankingResult>,
    pub dxcc_entity: Option<DisplayedDXCCEntity>,
    pub grid_distance: Option<GridDistance>,
    pub grid_square: Option<String>,
    pub flags: Vec<NotWorkedBeforeFlag>,
    pub callsign_standing: Option<WorkedBeforeResult>,
    /// Of the form of HighlightEntry::background.
    pub highlight: Option<String>,
    /// The class whose background the highlight is.
    pub highlight_class: Option<HighlightClass>,
}

impl RankedMessage {
    /// Takes the highlight and its class from one entry, or neither ('CL-055-07').
    pub(crate) fn set_highlight(&mut self, entry: Option<&HighlightEntry>) {
        self.highlight = entry.map(|entry| entry.background.clone());
        self.highlight_class = entry.map(|entry| entry.highlight_class);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DXpeditionAddressee {
    FirstCallsign,
    SecondCallsign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RankingResultKind {
    CallsOwnCallsign,
    Wanted,
    Candidate,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RetryPause {
    pub other_callsign: String,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub end_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestRankingResult {
    pub duplicate_qso: bool,
    pub new_multiplier: bool,
    pub points: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestTally {
    pub qsos: u32,
    pub multipliers: u32,
    pub points: u64,
    pub score: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotWorkedBeforeFlag {
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DisplayedDXCCEntity {
    pub shown_name: String,
    pub continent: Continent,
    pub cq_zone: u32,
    pub itu_zone: u32,
    pub km: Option<u32>,
    pub miles: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridDistance {
    pub km: u32,
    pub azimuth_deg: u32,
    pub miles: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WhyText;

impl WhyText {
    pub const OWN_MESSAGE: &str = "my own message";
    pub const UNKNOWN_BAND: &str = "band unknown";
    pub const BAND_NOT_IN_OPERATING_STRATEGY: &str = "band not in the strategy";
    pub const BAND_NOT_IN_CONTEST: &str = "band not in the contest";
    pub const CALLSIGN_GUARD: &str = "callsign guard";
    pub const NOT_CQ: &str = "not a CQ";
    pub const REGION_TEXT: &str = "region";
    pub const BELOW_MIN_SNR: &str = "below min SNR";
    pub const NOT_NEW: &str = "not new";
    pub const WORKED: &str = "worked on this band and in this mode";
    pub const DXCC_ENTITY_LIST: &str = "country list";
    pub const STATE_LIST: &str = "state list";
    pub const CQ_DIRECTIVE: &str = "CQ target";
    pub const CALLS_OWN_CALLSIGN_TEXT: &str = "calls my call";
    pub const CANNOT_BE_CALLED: &str = "cannot be called";
    pub const RETRY_PAUSE_TEXT: &str = "retry pause";
    pub const WORKS_ANOTHER_TEXT: &str = "works another station";
    pub const DUPLICATE_QSO_TEXT: &str = "dupe";
    pub const NEW_MULTIPLIER_TEXT: &str = "new multiplier";
    pub const WANTED_TEXT: &str = "wanted (";
    pub const POINTS_TEXT: &str = " points";
    pub const JOINER: &str = " · ";
    pub const MOST_WANTED_MARK: &str = " · Most Wanted #";
    pub const NOT_FOR: &str = " — not for ";
    pub const THIS_STATION: &str = "this station";
    pub const CONTEST_NOT_SELECTED: &str = " — contest not selected";
    pub const LISTENS_ELSEWHERE: &str = " — listens on another frequency";
    pub const IGNORED_TEXT: &str = " is ignored (ignore list)";
    pub const IGNORED_BY: &str = " is ignored (ignore list: ";
    pub const CQ_PREFIX: &str = "CQ ";
    pub const CLOSE: &str = ")";
    pub const NO_OTHER_STATION: &str = "names no other station";
    pub const NEW_TEXT: &str = "new ";
    pub const THING_SEPARATOR: &str = ", ";
    pub const ON_TEXT: &str = " on ";
}

/// The names in a candidate's tip, in the order set by thing_order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkedBeforeThingNames;

impl WorkedBeforeThingNames {
    pub const DXCC: &str = "DXCC";
    pub const CALLSIGN_KEY: &str = "call";
    pub const GRID_KEY: &str = "grid";
    pub const CQ_ZONE: &str = "CQ zone";
    pub const ITU_ZONE: &str = "ITU zone";
    pub const CONTINENT: &str = "continent";
    pub const PREFIX: &str = "prefix";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeNames;

impl OperatingModeNames {
    pub const FT8: &str = "FT8";
    pub const FT4: &str = "FT4";
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OperatorAlertEntry {
    pub id: u64,
    pub period_start_ms: i64,
    pub callsign: String,
    pub message_text: String,
    pub selection_name: String,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub calls_own_station: bool,
    pub snr_db: i32,
    pub dxcc_entity_name: Option<String>,
    pub sound: Option<OperatorAlertSound>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RankingLimits;

impl RankingLimits {
    // Dropping an old entry to make room would let Auto call a station the operator excluded.
    pub const IGNORE_LIST_MAX: usize = 20;
    pub const OPERATOR_ALERT_HISTORY_MAX: usize = 100;
    // A shorter interval repeats alerts for a continuing CQ. A longer one can hide a return.
    pub const OPERATOR_ALERT_DEDUPE_MINUTES: i64 = 10;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOValueOrder;

impl QSOValueOrder {
    pub const SNR_BUCKET_UPPER_DB: i32 = 0;
    pub const SNR_BUCKET_LOWER_DB: i32 = -10;
    pub const EARTH_RADIUS_KM: u32 = 6371;
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RankingRequest {
    IgnoreCommand(IgnoreCommand),
    ClearIgnoreList(ClearIgnoreList),
    ClearOperatorAlerts(ClearOperatorAlerts),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IgnoreCommand {
    pub ignore_entry: String,
    pub ignore: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClearIgnoreList;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClearOperatorAlerts;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RankingRefused {
    pub request: RankingRequest,
    pub refusal_reason: RankingRefusalReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RankingRefusalReason {
    AutoIsOn,
    InvalidEntry,
    IgnoreListFull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeResult {
    NotWorked,
    WorkedOtherBandOrOperatingMode,
    WorkedThisBandAndOperatingMode,
}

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
    pub ranking_class: Option<RankingClass>,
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

/// RankedMessage::rankingClass: the classes of 'FR-064' by their numbers, which sort the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RankingClass {
    CallsUs = 0,
    CallsCQ = 1,
    Finishing = 2,
    Wait = 3,
    WorkedBefore = 4,
    Confirmed = 5,
    NotSuitable = 6,
    Ignored = 7,
}

impl RankingClass {
    /// Auto may call an OtherStation of this class by its own choice ('FR-046').
    pub fn may_be_called(self) -> bool {
        self <= RankingClass::Finishing
    }

    /// Its messages are shown in grey ('FR-067').
    pub(crate) fn is_grey(self) -> bool {
        self >= RankingClass::Confirmed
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
    /// The name under which it stands on Ranking::ignore_list, whether it is on it or not.
    pub ignore_entry: String,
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
    pub const BAND_NOT_IN_CONTEST: &str = "band not in the contest";
    pub const NOT_CQ: &str = "not a CQ";
    pub const BELOW_MIN_SNR: &str = "below min SNR";
    pub const WORKED_TEXT: &str = "worked before: ";
    pub const CONFIRMED_TEXT: &str = "confirmed: ";
    /// Behind the name of what is not known of an OtherStation.
    pub const UNKNOWN_TEXT: &str = " unknown";
    pub const CALLS_OWN_CALLSIGN_TEXT: &str = "calls my call";
    pub const CANNOT_BE_CALLED: &str = "cannot be called";
    pub const RETRY_PAUSE_TEXT: &str = "retry pause";
    pub const DUPLICATE_QSO_TEXT: &str = "dupe";
    pub const NEW_MULTIPLIER_TEXT: &str = "new multiplier";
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

/// The names of what can be new, worked or confirmed of an OtherStation, in a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkedBeforeThingNames;

impl WorkedBeforeThingNames {
    pub const DXCC: &str = "DXCC";
    pub const CALLSIGN_KEY: &str = "call";
    pub const GRID_KEY: &str = "grid";
    pub const GRID_FIELD: &str = "grid field";
    pub const CQ_ZONE: &str = "CQ zone";
    pub const ITU_ZONE: &str = "ITU zone";
    pub const CONTINENT: &str = "continent";
    pub const PREFIX: &str = "prefix";
    pub const US_STATE: &str = "US state";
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
    // Dropping an old entry to make room would let Auto call an OtherStation the operator excluded.
    pub const IGNORE_LIST_MAX: usize = 400;
    pub const OPERATOR_ALERT_HISTORY_MAX: usize = 100;
    // A shorter interval repeats alerts for a continuing CQ. A longer one can hide a return.
    pub const OPERATOR_ALERT_DEDUPE_MINUTES: i64 = 10;
    /// How long an OtherStation halted or given up waits ('FR-064', class 3).
    pub const RETRY_PAUSE_MINUTES: i64 = 10;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOValueOrder;

impl QSOValueOrder {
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
    /// A callsign, a pattern, or a DXCCEntity by any of its shown names.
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

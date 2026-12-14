use crate::band_picture::DecodedMessage;
use crate::receive::PeriodDecoded;
use crate::settings::{Continent, OperatingMode, OperatorAlertSound};

/// WstxRanking::RankedList.
#[derive(Debug, Clone, PartialEq)]
pub struct RankedList {
    /// periodDecoded.
    pub period_decoded: PeriodDecoded,
    /// rankedMessages.
    pub ranked_messages: Vec<RankedMessage>,
    /// offBand.
    pub off_band: bool,
    /// tally.
    pub tally: Option<ContestTally>,
}

/// WstxRanking::RankedMessage.
#[derive(Debug, Clone, PartialEq)]
pub struct RankedMessage {
    /// decodedMessage.
    pub decoded_message: DecodedMessage,
    /// dxpeditionAddressee.
    pub dxpedition_addressee: Option<DXpeditionAddressee>,
    /// rank.
    pub rank: Option<u32>,
    /// resultKind.
    pub result_kind: Option<RankingResultKind>,
    /// grey.
    pub grey: bool,
    /// why.
    pub why: Option<String>,
    /// contestResult.
    pub contest_result: Option<ContestRankingResult>,
    /// dxccEntity.
    pub dxcc_entity: Option<DisplayedDXCCEntity>,
    /// gridDistance.
    pub grid_distance: Option<GridDistance>,
    /// flags.
    pub flags: Vec<NotWorkedBeforeFlag>,
    /// callsignStanding.
    pub callsign_standing: Option<WorkedBeforeResult>,
    /// highlight.
    pub highlight: Option<Highlight>,
    /// operatorAlert.
    pub operator_alert: Option<OperatorAlertEntry>,
}

/// WstxRanking::DXpeditionAddressee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DXpeditionAddressee {
    /// firstCallsign.
    FirstCallsign,
    /// secondCallsign.
    SecondCallsign,
}

/// WstxRanking::RankingResultKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RankingResultKind {
    /// wanted.
    Wanted,
    /// callsOwnCallsign.
    CallsOwnCallsign,
    /// candidate.
    Candidate,
}

/// WstxRanking::ContestRankingResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestRankingResult {
    /// duplicateQSO.
    pub duplicate_qso: bool,
    /// newMultiplier.
    pub new_multiplier: bool,
    /// points.
    pub points: Option<u32>,
}

/// WstxRanking::ContestTally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContestTally {
    /// qsos.
    pub qsos: u32,
    /// multipliers.
    pub multipliers: u32,
    /// points.
    pub points: u64,
    /// score.
    pub score: u64,
}

/// WstxRanking::NotWorkedBeforeFlag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
pub enum NotWorkedBeforeFlag {
    /// notWorkedBeforeCallsign.
    NotWorkedBeforeCallsign,
    /// notWorkedBeforeCallsignBand.
    NotWorkedBeforeCallsignBand,
    /// notWorkedBeforeGrid.
    NotWorkedBeforeGrid,
    /// notWorkedBeforeGridBand.
    NotWorkedBeforeGridBand,
    /// notWorkedBeforeDXCCEntity.
    NotWorkedBeforeDXCCEntity,
    /// notWorkedBeforeDXCCEntityBand.
    NotWorkedBeforeDXCCEntityBand,
    /// notWorkedBeforeContinent.
    NotWorkedBeforeContinent,
    /// notWorkedBeforeContinentBand.
    NotWorkedBeforeContinentBand,
    /// notWorkedBeforeCQZone.
    NotWorkedBeforeCQZone,
    /// notWorkedBeforeCQZoneBand.
    NotWorkedBeforeCQZoneBand,
    /// notWorkedBeforeItuZone.
    NotWorkedBeforeItuZone,
    /// notWorkedBeforeItuZoneBand.
    NotWorkedBeforeItuZoneBand,
}

/// WstxRanking::Highlight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Highlight {
    /// myCall.
    MyCall,
    /// tx.
    Tx,
    /// continent.
    Continent,
    /// continentBand.
    ContinentBand,
    /// cqZone.
    CqZone,
    /// cqZoneBand.
    CqZoneBand,
    /// dxcc.
    Dxcc,
    /// dxccBand.
    DxccBand,
    /// cq.
    Cq,
}

/// WstxRanking::DisplayedDXCCEntity.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DisplayedDXCCEntity {
    /// shownName.
    pub shown_name: String,
    /// continent.
    pub continent: Continent,
    /// cqZone.
    pub cq_zone: u32,
    /// ituZone.
    pub itu_zone: u32,
    /// km.
    pub km: Option<u32>,
    /// miles.
    pub miles: Option<u32>,
}

/// WstxRanking::GridDistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridDistance {
    /// km.
    pub km: u32,
    /// azimuthDeg.
    pub azimuth_deg: u32,
    /// miles.
    pub miles: Option<u32>,
}

/// WstxRanking::WhyText.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WhyText;

impl WhyText {
    /// ownMessage.
    pub const OWN_MESSAGE: &str = "my own message";
    /// unknownBand.
    pub const UNKNOWN_BAND: &str = "band unknown";
    /// bandNotInOperatingStrategy.
    pub const BAND_NOT_IN_OPERATING_STRATEGY: &str = "band not in the strategy";
    /// bandNotInContest.
    pub const BAND_NOT_IN_CONTEST: &str = "band not in the contest";
    /// callsignGuard.
    pub const CALLSIGN_GUARD: &str = "callsign guard";
    /// notCQ.
    pub const NOT_CQ: &str = "not a CQ";
    /// regionText.
    pub const REGION_TEXT: &str = "region";
    /// belowMinSnr.
    pub const BELOW_MIN_SNR: &str = "below min SNR";
    /// notNew.
    pub const NOT_NEW: &str = "not new";
    /// worked.
    pub const WORKED: &str = "worked on this band";
    /// dxccEntityList.
    pub const DXCC_ENTITY_LIST: &str = "country list";
    /// stateList.
    pub const STATE_LIST: &str = "state list";
    /// cqDirective.
    pub const CQ_DIRECTIVE: &str = "CQ target";
    /// callsOwnCallsignText.
    pub const CALLS_OWN_CALLSIGN_TEXT: &str = "calls my call";
    /// notAnswered.
    pub const NOT_ANSWERED: &str = "not answered";
    /// logUnreadable.
    pub const LOG_UNREADABLE: &str = "log unreadable";
    /// duplicateQSOText.
    pub const DUPLICATE_QSO_TEXT: &str = "dupe";
    /// newMultiplierText.
    pub const NEW_MULTIPLIER_TEXT: &str = "new multiplier";
    /// wantedText.
    pub const WANTED_TEXT: &str = "wanted (";
    /// pointsText.
    pub const POINTS_TEXT: &str = " points";
    /// joiner.
    pub const JOINER: &str = " · ";
    /// mostWantedMark.
    pub const MOST_WANTED_MARK: &str = " · Most Wanted #";
    /// notFor.
    pub const NOT_FOR: &str = " — not for ";
    /// thisStation.
    pub const THIS_STATION: &str = "this station";
    /// ignoredText.
    pub const IGNORED_TEXT: &str = " is ignored (ignore list)";
    /// ignoredBy.
    pub const IGNORED_BY: &str = " is ignored (ignore list: ";
    /// cqPrefix.
    pub const CQ_PREFIX: &str = "CQ ";
    /// close.
    pub const CLOSE: &str = ")";
    /// noOtherStation.
    pub const NO_OTHER_STATION: &str = "names no other station";
    /// newText.
    pub const NEW_TEXT: &str = "new ";
    /// thingSeparator.
    pub const THING_SEPARATOR: &str = ", ";
    /// onText.
    pub const ON_TEXT: &str = " on ";
}

/// WstxRanking::WorkedBeforeThingNames; the order of the constants is the order of the
/// names in a candidate's why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkedBeforeThingNames;

impl WorkedBeforeThingNames {
    /// dxcc.
    pub const DXCC: &str = "DXCC";
    /// callsignKey.
    pub const CALLSIGN_KEY: &str = "call";
    /// gridKey.
    pub const GRID_KEY: &str = "grid";
    /// cqZone.
    pub const CQ_ZONE: &str = "CQ zone";
    /// ituZone.
    pub const ITU_ZONE: &str = "ITU zone";
    /// continent.
    pub const CONTINENT: &str = "continent";
    /// prefix.
    pub const PREFIX: &str = "prefix";
}

/// WstxRanking::OperatingModeNames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperatingModeNames;

impl OperatingModeNames {
    /// ft8.
    pub const FT8: &str = "FT8";
    /// ft4.
    pub const FT4: &str = "FT4";
}

/// WstxRanking::OperatorAlertEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OperatorAlertEntry {
    /// id.
    pub id: u64,
    /// periodStartMs.
    pub period_start_ms: i64,
    /// callsign.
    pub callsign: String,
    /// messageText.
    pub message_text: String,
    /// selectionName.
    pub selection_name: String,
    /// band.
    pub band: Option<String>,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// callsOwnStation.
    pub calls_own_station: bool,
    /// snrDb.
    pub snr_db: i32,
    /// dxccEntityName.
    pub dxcc_entity_name: Option<String>,
    /// sound.
    pub sound: Option<OperatorAlertSound>,
}

/// WstxRanking::RankingLimits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RankingLimits;

impl RankingLimits {
    /// ignoreListMax.
    pub const IGNORE_LIST_MAX: usize = 20;
    /// operatorAlertHistoryMax.
    pub const OPERATOR_ALERT_HISTORY_MAX: usize = 100;
    /// operatorAlertDedupeMinutes.
    pub const OPERATOR_ALERT_DEDUPE_MINUTES: i64 = 10;
}

/// WstxRanking::QSOValueOrder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QSOValueOrder;

impl QSOValueOrder {
    /// snrBucketUpperDb.
    pub const SNR_BUCKET_UPPER_DB: i32 = 0;
    /// snrBucketLowerDb.
    pub const SNR_BUCKET_LOWER_DB: i32 = -10;
    /// earthRadiusKm.
    pub const EARTH_RADIUS_KM: u32 = 6371;
}

/// WstxRanking::RankingRequest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RankingRequest {
    /// IgnoreCommand.
    IgnoreCommand(IgnoreCommand),
    /// ClearIgnoreList.
    ClearIgnoreList(ClearIgnoreList),
    /// ClearOperatorAlerts.
    ClearOperatorAlerts(ClearOperatorAlerts),
}

/// WstxRanking::IgnoreCommand.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IgnoreCommand {
    /// ignoreEntry.
    pub ignore_entry: String,
    /// ignore.
    pub ignore: bool,
}

/// WstxRanking::ClearIgnoreList.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClearIgnoreList;

/// WstxRanking::ClearOperatorAlerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClearOperatorAlerts;

/// WstxRanking::RankingRefused.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RankingRefused {
    /// request.
    pub request: RankingRequest,
    /// refusalReason.
    pub refusal_reason: RankingRefusalReason,
}

/// WstxRanking::RankingRefusalReason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RankingRefusalReason {
    /// autoIsOn.
    AutoIsOn,
    /// invalidEntry.
    InvalidEntry,
    /// ignoreListFull.
    IgnoreListFull,
}

/// WstxRanking::WorkedBeforeResult.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeResult {
    /// notWorked.
    NotWorked,
    /// workedOtherBandOrOperatingMode.
    WorkedOtherBandOrOperatingMode,
    /// workedThisBandAndOperatingMode.
    WorkedThisBandAndOperatingMode,
}

//! WsjtRustSettings: the definitions that cross Ranking::settingsPort.

use crate::qso::Activity;

/// WsjtRustSettings::OperatingStrategy.
#[derive(Debug, Clone, PartialEq)]
pub struct OperatingStrategy {
    /// name.
    pub name: String,
    /// rankingKeys.
    pub ranking_keys: RankingKeys,
    /// autoKeys.
    pub auto_keys: AutoKeys,
    /// operatorAlertSound.
    pub operator_alert_sound: Option<OperatorAlertSound>,
    /// highlights.
    pub highlights: Vec<HighlightEntry>,
}

/// WsjtRustSettings::Contest.
#[derive(Debug, Clone, PartialEq)]
pub struct Contest {
    /// id.
    pub id: String,
    /// adifContestId.
    pub adif_contest_id: Option<String>,
    /// name.
    pub name: String,
    /// contestSpecialActivity.
    pub contest_special_activity: Activity,
    /// cqWords.
    pub cq_words: Vec<String>,
    /// bands.
    pub bands: Vec<String>,
    /// duplicateQSORule.
    pub duplicate_qso_rule: DuplicateQSORule,
    /// pointsRule.
    pub points_rule: PointsRule,
    /// multiplierRule.
    pub multiplier_rule: MultiplierRule,
    /// countedModes.
    pub counted_modes: CountedModes,
    /// automationText.
    pub automation_text: String,
    /// notes.
    pub notes: Vec<String>,
    /// rankingKeys.
    pub ranking_keys: RankingKeys,
    /// autoKeys.
    pub auto_keys: AutoKeys,
    /// operatorAlertSound.
    pub operator_alert_sound: Option<OperatorAlertSound>,
    /// highlights.
    pub highlights: Vec<HighlightEntry>,
}

/// WsjtRustSettings::RankingKeys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RankingKeys {
    /// bands.
    pub bands: Option<OperatingStrategyBands>,
    /// skipWorked.
    pub skip_worked: Option<bool>,
    /// workedBeforeThing.
    pub worked_before_thing: Vec<WorkedBeforeThing>,
    /// workedBeforeScope.
    pub worked_before_scope: Option<WorkedBeforeScope>,
    /// workedBeforeBasis.
    pub worked_before_basis: Option<WorkedBeforeBasis>,
    /// region.
    pub region: Option<RegionKind>,
    /// regionContinents.
    pub region_continents: Vec<Continent>,
    /// minimumSnrDb.
    pub minimum_snr_db: Option<i32>,
    /// workedSince.
    pub worked_since: Option<WorkedSince>,
    /// treat73AsCQ.
    pub treat73_as_cq: Option<bool>,
    /// dxccEntities.
    pub dxcc_entities: DXCCEntityList,
    /// states.
    pub states: USStateFilter,
    /// cqDirectives.
    pub cq_directives: CQDirectiveList,
    /// order.
    pub order: Vec<QSOValueCriterion>,
    /// callingStationsFirst.
    pub calling_stations_first: bool,
}

/// WsjtRustSettings::WorkedBeforeThing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeThing {
    /// dxcc.
    Dxcc,
    /// callsignKey.
    CallsignKey,
    /// gridKey.
    GridKey,
    /// cqZone.
    CqZone,
    /// ituZone.
    ItuZone,
    /// continent.
    Continent,
    /// prefix.
    Prefix,
}

/// WsjtRustSettings::WorkedBeforeScope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeScope {
    /// ever.
    Ever,
    /// thisBand.
    ThisBand,
    /// bandOperatingMode.
    BandOperatingMode,
}

/// WsjtRustSettings::WorkedBeforeBasis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeBasis {
    /// notWorked.
    NotWorked,
    /// notConfirmed.
    NotConfirmed,
}

/// WsjtRustSettings::RegionKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    /// all.
    All,
    /// dx.
    Dx,
    /// selected.
    Selected,
}

/// WsjtRustSettings::WindowKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKind {
    /// all.
    All,
    /// today.
    Today,
    /// fromTo.
    FromTo,
}

/// WsjtRustSettings::WorkedSince.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorkedSince {
    /// kind.
    pub kind: WindowKind,
    /// firstDate.
    pub first_date: Option<String>,
    /// lastDate.
    pub last_date: Option<String>,
}

/// WsjtRustSettings::OperatingStrategyBands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OperatingStrategyBands {
    /// bands.
    pub bands: Vec<String>,
}

/// WsjtRustSettings::DXCCEntityEntryKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DXCCEntityEntryKind {
    /// prefix.
    Prefix,
    /// dxccEntity.
    DxccEntity,
}

/// WsjtRustSettings::DXCCEntityEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityEntry {
    /// kind.
    pub kind: DXCCEntityEntryKind,
    /// value.
    pub value: String,
    /// bands.
    pub bands: Option<OperatingStrategyBands>,
}

/// WsjtRustSettings::DXCCEntityList.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityList {
    /// included.
    pub included: Vec<DXCCEntityEntry>,
    /// excluded.
    pub excluded: Vec<DXCCEntityEntry>,
}

/// WsjtRustSettings::USStateFilter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct USStateFilter {
    /// included.
    pub included: Vec<String>,
    /// excluded.
    pub excluded: Vec<String>,
}

/// WsjtRustSettings::CQDirectiveList.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CQDirectiveList {
    /// included.
    pub included: Vec<String>,
    /// excluded.
    pub excluded: Vec<String>,
}

/// WsjtRustSettings::QSOValueCriterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOValueCriterion {
    /// mostWanted.
    MostWanted,
    /// notWorkedBeforeDXCCEntity.
    NotWorkedBeforeDXCCEntity,
    /// notWorkedBeforeDXCCEntityBand.
    NotWorkedBeforeDXCCEntityBand,
    /// notWorkedBeforeDXCCEntityBandOperatingMode.
    NotWorkedBeforeDXCCEntityBandOperatingMode,
    /// notWorkedBeforeCallsign.
    NotWorkedBeforeCallsign,
    /// notWorkedBeforeCallsignBand.
    NotWorkedBeforeCallsignBand,
    /// notWorkedBeforeGrid.
    NotWorkedBeforeGrid,
    /// notWorkedBeforeGridBand.
    NotWorkedBeforeGridBand,
    /// notWorkedBeforeCQZone.
    NotWorkedBeforeCQZone,
    /// notWorkedBeforeItuZone.
    NotWorkedBeforeItuZone,
    /// notWorkedBeforeContinent.
    NotWorkedBeforeContinent,
    /// notWorkedBeforePrefix.
    NotWorkedBeforePrefix,
    /// snrBucket.
    SnrBucket,
    /// snr.
    Snr,
    /// distance.
    Distance,
    /// hearsUs.
    HearsUs,
    /// cq.
    Cq,
}

/// WsjtRustSettings::AutoKeys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AutoKeys {
    /// leaveMode.
    pub leave_mode: LeaveMode,
    /// leaveCalls.
    pub leave_calls: Option<u32>,
    /// leaveCallsHeard.
    pub leave_calls_heard: Option<u32>,
    /// goneMinutes.
    pub gone_minutes: Option<u32>,
    /// txChanges.
    pub tx_changes: Option<u32>,
    /// moveEveryHeard.
    pub move_every_heard: u32,
    /// moveEveryNotHeard.
    pub move_every_not_heard: u32,
    /// moveEveryNoReports.
    pub move_every_no_reports: u32,
    /// cqWhenIdle.
    pub cq_when_idle: bool,
    /// cqWaitPeriods.
    pub cq_wait_periods: u32,
    /// retryMinutes.
    pub retry_minutes: u32,
    /// cqQuietPeriods.
    pub cq_quiet_periods: u32,
    /// cqCalls.
    pub cq_calls: u32,
    /// leaveForCallingStations.
    pub leave_for_calling_stations: bool,
}

/// WsjtRustSettings::LeaveMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveMode {
    /// calls.
    Calls,
    /// untilLogged.
    UntilLogged,
    /// contest.
    Contest,
}

/// WsjtRustSettings::OperatorAlertSound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatorAlertSound {
    /// oldPhone.
    OldPhone,
    /// bell.
    Bell,
    /// chime.
    Chime,
    /// beep.
    Beep,
}

/// WsjtRustSettings::HighlightClass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightClass {
    /// toOwnCallsign.
    ToOwnCallsign,
    /// namesOwnCallsign.
    NamesOwnCallsign,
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
    /// notWorkedBeforeDXCCEntity.
    NotWorkedBeforeDXCCEntity,
    /// notWorkedBeforeDXCCEntityBand.
    NotWorkedBeforeDXCCEntityBand,
    /// notWorkedBeforeGrid.
    NotWorkedBeforeGrid,
    /// notWorkedBeforeGridBand.
    NotWorkedBeforeGridBand,
    /// notWorkedBeforeCallsign.
    NotWorkedBeforeCallsign,
    /// notWorkedBeforeCallsignBand.
    NotWorkedBeforeCallsignBand,
    /// cq.
    Cq,
    /// newMultiplier.
    NewMultiplier,
}

/// WsjtRustSettings::HighlightEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HighlightEntry {
    /// highlightClass.
    pub highlight_class: HighlightClass,
    /// on.
    pub on: bool,
    /// background.
    pub background: String,
}

/// WsjtRustSettings::DuplicateQSORule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
pub enum DuplicateQSORule {
    /// perBand.
    PerBand,
    /// perBandClassMode.
    PerBandClassMode,
    /// perCallsign.
    PerCallsign,
    /// perBandGrid.
    PerBandGrid,
}

/// WsjtRustSettings::PointsRule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointsRule {
    /// onePlusPer3000Km.
    OnePlusPer3000Km,
    /// onePlusPer500KmUp.
    OnePlusPer500KmUp,
    /// fieldDayPoints.
    FieldDayPoints,
    /// vhfJanuary.
    VhfJanuary,
    /// vhfJuneSeptember.
    VhfJuneSeptember,
    /// kilometres.
    Kilometres,
    /// onePerCallsign.
    OnePerCallsign,
}

/// WsjtRustSettings::MultiplierRule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultiplierRule {
    /// noMultiplier.
    NoMultiplier,
    /// fieldPerBand.
    FieldPerBand,
    /// gridPerBand.
    GridPerBand,
}

/// WsjtRustSettings::CountedModes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountedModes {
    /// ft8FT4.
    Ft8Ft4,
    /// digital.
    Digital,
    /// digitalNoRTTY.
    DigitalNoRtty,
    /// any.
    Any,
}

/// WsjtRustSettings::MostWantedList.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedList {
    /// date.
    pub date: String,
    /// rows.
    pub rows: Vec<MostWantedRow>,
}

/// WsjtRustSettings::MostWantedRow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MostWantedRow {
    /// mostWantedRank.
    pub most_wanted_rank: u32,
    /// adifNumber.
    pub adif_number: u32,
}

/// WsjtRustSettings::CountryFile.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryFile {
    /// dxccEntities.
    pub dxcc_entities: Vec<DXCCEntity>,
    /// entries.
    pub entries: Vec<CountryFileEntry>,
}

/// WsjtRustSettings::CountryFileEntry.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryFileEntry {
    /// key.
    pub key: String,
    /// exact.
    pub exact: bool,
    /// dxccEntity.
    pub dxcc_entity: DXCCEntity,
    /// cqZone.
    pub cq_zone: Option<u32>,
    /// ituZone.
    pub itu_zone: Option<u32>,
    /// continent.
    pub continent: Option<Continent>,
    /// latitude.
    pub latitude_deg: Option<f64>,
    /// longitude.
    pub longitude_deg: Option<f64>,
}

/// WsjtRustSettings::DXCCEntity.
#[derive(Debug, Clone, PartialEq)]
pub struct DXCCEntity {
    /// name.
    pub name: String,
    /// shownName.
    pub shown_name: String,
    /// primaryPrefix.
    pub primary_prefix: String,
    /// continent.
    pub continent: Continent,
    /// cqZone.
    pub cq_zone: u32,
    /// ituZone.
    pub itu_zone: u32,
    /// latitude.
    pub latitude_deg: f64,
    /// longitude.
    pub longitude_deg: f64,
    /// dxccNumber.
    pub dxcc_number: Option<u32>,
}

/// WsjtRustSettings::Continent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Continent {
    /// AF.
    Af,
    /// AN.
    An,
    /// AS.
    As,
    /// EU.
    Eu,
    /// NA.
    Na,
    /// OC.
    Oc,
    /// SA.
    Sa,
}

/// WsjtRustSettings::WantedEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedEntry {
    /// pattern.
    pub pattern: String,
    /// addedUTCMs.
    pub added_utc_ms: i64,
}

/// WsjtRustSettings::WantedWorked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedWorked {
    /// pattern.
    pub pattern: String,
}

/// WsjtRustSettings::DisplaySettings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplaySettings {
    /// theme.
    pub theme: Theme,
    /// waterfallRows.
    pub waterfall_rows: WaterfallRows,
    /// zeroDb.
    pub zero_db: i32,
    /// gainDb.
    pub gain_db: i32,
    /// speed.
    pub speed: f64,
    /// flatten.
    pub flatten: bool,
    /// spectrumLine.
    pub spectrum_line: bool,
    /// signalHeightPx.
    pub signal_height_px: Option<u32>,
    /// distanceInMiles.
    pub distance_in_miles: bool,
    /// alertSound.
    pub alert_sound: bool,
    /// alertNotification.
    pub alert_notification: bool,
    /// txMessagesToRxFrequency.
    pub tx_messages_to_rx_frequency: bool,
    /// showFoxCodes.
    pub show_fox_codes: bool,
}

/// WsjtRustSettings::Theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    /// day.
    Day,
    /// dark.
    Dark,
    /// night.
    Night,
}

/// WsjtRustSettings::WaterfallRows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterfallRows {
    /// detailed.
    Detailed,
    /// thin.
    Thin,
    /// off.
    Off,
}

/// WsjtRustSettings::OperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    /// ft8.
    Ft8,
    /// ft4.
    Ft4,
}

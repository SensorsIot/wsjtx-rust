//! WsjtRustSettings: the definitions that cross Ranking::settingsPort.

use crate::qso::Activity;

#[derive(Debug, Clone, PartialEq)]
pub struct OperatingStrategy {
    pub name: String,
    pub ranking_keys: RankingKeys,
    pub auto_keys: AutoKeys,
    pub operator_alert_sound: Option<OperatorAlertSound>,
    pub highlights: Vec<HighlightEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contest {
    pub id: String,
    pub adif_contest_id: Option<String>,
    pub name: String,
    pub contest_special_activity: Activity,
    pub cq_words: Vec<String>,
    pub bands: Vec<String>,
    pub duplicate_qso_rule: DuplicateQSORule,
    pub points_rule: PointsRule,
    pub multiplier_rule: MultiplierRule,
    pub counted_modes: CountedModes,
    pub automation_text: String,
    pub notes: Vec<String>,
    pub ranking_keys: RankingKeys,
    pub auto_keys: AutoKeys,
    pub operator_alert_sound: Option<OperatorAlertSound>,
    pub highlights: Vec<HighlightEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RankingKeys {
    pub bands: Option<OperatingStrategyBands>,
    pub skip_worked: Option<bool>,
    pub worked_before_thing: Vec<WorkedBeforeThing>,
    pub worked_before_scope: Option<WorkedBeforeScope>,
    pub worked_before_basis: Option<WorkedBeforeBasis>,
    pub region: Option<RegionKind>,
    pub region_continents: Vec<Continent>,
    pub minimum_snr_db: Option<i32>,
    pub worked_since: Option<WorkedSince>,
    pub treat73_as_cq: Option<bool>,
    pub dxcc_entities: DXCCEntityList,
    pub states: USStateFilter,
    pub cq_directives: CQDirectiveList,
    pub order: Vec<QSOValueCriterion>,
    pub calling_stations_first: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeThing {
    Dxcc,
    CallsignKey,
    GridKey,
    CqZone,
    ItuZone,
    Continent,
    Prefix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeScope {
    Ever,
    ThisBand,
    BandOperatingMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkedBeforeBasis {
    NotWorked,
    NotConfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionKind {
    All,
    Dx,
    Selected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WindowKind {
    All,
    Today,
    FromTo,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorkedSince {
    pub kind: WindowKind,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OperatingStrategyBands {
    pub bands: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DXCCEntityEntryKind {
    Prefix,
    DxccEntity,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityEntry {
    pub kind: DXCCEntityEntryKind,
    pub value: String,
    pub bands: Option<OperatingStrategyBands>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityList {
    pub included: Vec<DXCCEntityEntry>,
    pub excluded: Vec<DXCCEntityEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct USStateFilter {
    pub included: Vec<String>,
    pub excluded: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CQDirectiveList {
    pub included: Vec<String>,
    pub excluded: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOValueCriterion {
    MostWanted,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeDXCCEntityBandOperatingMode,
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeContinent,
    NotWorkedBeforePrefix,
    SnrBucket,
    Snr,
    Distance,
    HearsUs,
    Cq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AutoKeys {
    pub leave_mode: LeaveMode,
    pub leave_calls: Option<u32>,
    pub leave_calls_heard: Option<u32>,
    pub gone_minutes: Option<u32>,
    pub tx_changes: Option<u32>,
    pub move_every_heard: u32,
    pub move_every_not_heard: u32,
    pub move_every_no_reports: u32,
    pub cq_when_idle: bool,
    pub cq_wait_periods: u32,
    pub retry_minutes: u32,
    pub cq_quiet_periods: u32,
    pub cq_calls: u32,
    pub leave_for_calling_stations: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveMode {
    Calls,
    UntilLogged,
    Contest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatorAlertSound {
    OldPhone,
    Bell,
    Chime,
    Beep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightClass {
    ToOwnCallsign,
    NamesOwnCallsign,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    Cq,
    NewMultiplier,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HighlightEntry {
    pub highlight_class: HighlightClass,
    pub on: bool,
    pub background: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
pub enum DuplicateQSORule {
    PerBand,
    PerBandClassMode,
    PerCallsign,
    PerBandGrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointsRule {
    OnePlusPer3000Km,
    OnePlusPer500KmUp,
    FieldDayPoints,
    VhfJanuary,
    VhfJuneSeptember,
    Kilometres,
    OnePerCallsign,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultiplierRule {
    NoMultiplier,
    FieldPerBand,
    GridPerBand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountedModes {
    Ft8Ft4,
    Digital,
    DigitalNoRtty,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedList {
    pub date: String,
    pub rows: Vec<MostWantedRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MostWantedRow {
    pub most_wanted_rank: u32,
    pub adif_number: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountryFile {
    pub dxcc_entities: Vec<DXCCEntity>,
    pub entries: Vec<CountryFileEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CountryFileEntry {
    pub key: String,
    pub exact: bool,
    pub dxcc_entity: DXCCEntity,
    pub cq_zone: Option<u32>,
    pub itu_zone: Option<u32>,
    pub continent: Option<Continent>,
    /// latitude.
    pub latitude_deg: Option<f64>,
    /// longitude.
    pub longitude_deg: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DXCCEntity {
    pub name: String,
    pub shown_name: String,
    pub primary_prefix: String,
    pub continent: Continent,
    pub cq_zone: u32,
    pub itu_zone: u32,
    /// latitude.
    pub latitude_deg: f64,
    /// longitude.
    pub longitude_deg: f64,
    pub dxcc_number: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Continent {
    Af,
    An,
    As,
    Eu,
    Na,
    Oc,
    Sa,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedEntry {
    pub pattern: String,
    pub added_utc_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedWorked {
    pub pattern: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplaySettings {
    pub theme: Theme,
    pub waterfall_rows: WaterfallRows,
    pub zero_db: i32,
    pub gain_db: i32,
    pub speed: f64,
    pub flatten: bool,
    pub spectrum_line: bool,
    pub signal_height_px: Option<u32>,
    pub distance_in_miles: bool,
    pub alert_sound: bool,
    pub alert_notification: bool,
    pub tx_messages_to_rx_frequency: bool,
    pub show_fox_codes: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    Day,
    Dark,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterfallRows {
    Detailed,
    Thin,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    Ft8,
    Ft4,
}

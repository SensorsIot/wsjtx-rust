//! WsjtRustSettings: the operating strategies, their keys and their limits.

use crate::values::Continent;

/// WsjtRustSettings::OperatingStrategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
    pub minimum_snr_db: Option<i64>,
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
    pub leave_calls: Option<i64>,
    /// leaveCallsHeard.
    pub leave_calls_heard: Option<i64>,
    /// goneMinutes.
    pub gone_minutes: Option<i64>,
    /// txChanges.
    pub tx_changes: Option<i64>,
    /// moveEveryHeard.
    pub move_every_heard: i64,
    /// moveEveryNotHeard.
    pub move_every_not_heard: i64,
    /// moveEveryNoReports.
    pub move_every_no_reports: i64,
    /// cqWhenIdle.
    pub cq_when_idle: bool,
    /// cqWaitPeriods.
    pub cq_wait_periods: i64,
    /// retryMinutes.
    pub retry_minutes: i64,
    /// cqQuietPeriods.
    pub cq_quiet_periods: i64,
    /// cqCalls.
    pub cq_calls: i64,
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

/// WsjtRustSettings::StrategyLimits.
pub mod strategy_limits {
    /// operatingStrategiesMax.
    pub const OPERATING_STRATEGIES_MAX: usize = 16;
    /// nameMax.
    pub const NAME_MAX: usize = 32;
    /// orderMax.
    pub const ORDER_MAX: usize = 16;
    /// bandsMax.
    pub const BANDS_MAX: usize = 32;
    /// dxccEntitiesMax.
    pub const DXCC_ENTITIES_MAX: usize = 64;
    /// cqDirectivesMax.
    pub const CQ_DIRECTIVES_MAX: usize = 32;
    /// wantedListMax.
    pub const WANTED_LIST_MAX: usize = 100;
}

/// WsjtRustSettings::BuiltinOperatingStrategies.
pub mod builtin_operating_strategies {
    use super::HighlightClass::{self, *};

    /// defaultName.
    pub const DEFAULT_NAME: &str = "Default";
    /// base: rankingKeys.minimumSnrDb, also of a kept strategy without it.
    pub const MINIMUM_SNR_DB: i64 = -15;
    /// base: rankingKeys.skipWorked, also of a kept strategy without it.
    pub const SKIP_WORKED: bool = true;
    /// base: highlights, each as its class, on and background.
    pub(crate) const HIGHLIGHTS: [(HighlightClass, bool, &str); 15] = [
        (ToOwnCallsign, true, "#ff6666"),
        (NamesOwnCallsign, true, "#ffff00"),
        (NotWorkedBeforeContinent, true, "#ff9900"),
        (NotWorkedBeforeContinentBand, true, "#ffcc88"),
        (NotWorkedBeforeCQZone, true, "#00ccff"),
        (NotWorkedBeforeCQZoneBand, true, "#99e6ff"),
        (NotWorkedBeforeItuZone, false, "#a6ff00"),
        (NotWorkedBeforeItuZoneBand, false, "#ddff99"),
        (NotWorkedBeforeDXCCEntity, true, "#ff00ff"),
        (NotWorkedBeforeDXCCEntityBand, true, "#ffaaff"),
        (NotWorkedBeforeGrid, false, "#ff0063"),
        (NotWorkedBeforeGridBand, false, "#ff99c2"),
        (NotWorkedBeforeCallsign, false, "#ffbf00"),
        (NotWorkedBeforeCallsignBand, false, "#ffe499"),
        (Cq, true, "#66ff66"),
    ];
}

/// The highlights of BuiltinOperatingStrategies::base, also of an operating strategy read without
/// them.
pub(crate) fn shipped_highlights() -> Vec<HighlightEntry> {
    builtin_operating_strategies::HIGHLIGHTS
        .iter()
        .map(|&entry| highlight_entry(entry))
        .collect()
}

pub(crate) fn highlight_entry(
    (highlight_class, on, background): (HighlightClass, bool, &str),
) -> HighlightEntry {
    HighlightEntry {
        highlight_class,
        on,
        background: background.to_owned(),
    }
}

/// WsjtRustSettings::BuiltinOperatingStrategies: every built-in with its shipped values, in its
/// order, Default first.
pub fn builtin_operating_strategies() -> Vec<OperatingStrategy> {
    let base = |name: &str,
                thing: &[WorkedBeforeThing],
                scope: WorkedBeforeScope,
                basis: WorkedBeforeBasis,
                order: &[QSOValueCriterion]| OperatingStrategy {
        name: name.to_owned(),
        ranking_keys: RankingKeys {
            bands: None,
            skip_worked: Some(builtin_operating_strategies::SKIP_WORKED),
            worked_before_thing: thing.to_vec(),
            worked_before_scope: Some(scope),
            worked_before_basis: Some(basis),
            region: Some(RegionKind::All),
            region_continents: Vec::new(),
            minimum_snr_db: Some(builtin_operating_strategies::MINIMUM_SNR_DB),
            worked_since: Some(WorkedSince {
                kind: WindowKind::All,
                first_date: None,
                last_date: None,
            }),
            treat73_as_cq: Some(true),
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
            order: order.to_vec(),
            calling_stations_first: true,
        },
        auto_keys: AutoKeys {
            leave_mode: LeaveMode::Calls,
            leave_calls: Some(4),
            leave_calls_heard: Some(4),
            gone_minutes: None,
            tx_changes: None,
            move_every_heard: 0,
            move_every_not_heard: 1,
            move_every_no_reports: 2,
            cq_when_idle: false,
            cq_wait_periods: 2,
            retry_minutes: 10,
            cq_quiet_periods: 8,
            cq_calls: 6,
            leave_for_calling_stations: true,
        },
        operator_alert_sound: None,
        highlights: shipped_highlights(),
    };
    let default = base(
        builtin_operating_strategies::DEFAULT_NAME,
        &[],
        WorkedBeforeScope::BandOperatingMode,
        WorkedBeforeBasis::NotConfirmed,
        &[
            QSOValueCriterion::Cq,
            QSOValueCriterion::Distance,
            QSOValueCriterion::Snr,
        ],
    );
    let dxcc = |name: &str, scope: WorkedBeforeScope| {
        let mut s = base(
            name,
            &[WorkedBeforeThing::Dxcc],
            scope,
            WorkedBeforeBasis::NotConfirmed,
            &[QSOValueCriterion::MostWanted, QSOValueCriterion::Snr],
        );
        s.auto_keys.leave_mode = LeaveMode::UntilLogged;
        s.auto_keys.leave_calls = None;
        s.auto_keys.leave_calls_heard = None;
        s.auto_keys.gone_minutes = Some(10);
        s
    };
    let casual = |name: &str| {
        let mut s = base(
            name,
            &[WorkedBeforeThing::CallsignKey],
            WorkedBeforeScope::ThisBand,
            WorkedBeforeBasis::NotWorked,
            &[QSOValueCriterion::SnrBucket, QSOValueCriterion::Distance],
        );
        s.auto_keys.cq_when_idle = true;
        s
    };
    let mut pota_sota = casual("POTA/SOTA");
    if let Some(since) = pota_sota.ranking_keys.worked_since.as_mut() {
        since.kind = WindowKind::Today;
    }
    pota_sota.ranking_keys.cq_directives.included = vec!["POTA".to_owned(), "SOTA".to_owned()];
    pota_sota.auto_keys.cq_when_idle = false;
    vec![
        default,
        dxcc("DXCC all", WorkedBeforeScope::BandOperatingMode),
        dxcc("New DXCC on band", WorkedBeforeScope::ThisBand),
        dxcc("New DXCC", WorkedBeforeScope::Ever),
        casual("Casual"),
        pota_sota,
    ]
}

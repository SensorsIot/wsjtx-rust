//! WsjtRustSettings: the operating strategies, their keys and their limits.

use crate::values::Continent;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OperatingStrategy {
    pub name: String,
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
    pub minimum_snr_db: Option<i64>,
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
    pub leave_calls: Option<i64>,
    pub leave_calls_heard: Option<i64>,
    pub gone_minutes: Option<i64>,
    pub tx_changes: Option<i64>,
    pub move_every_heard: i64,
    pub move_every_not_heard: i64,
    pub move_every_no_reports: i64,
    pub cq_when_idle: bool,
    pub cq_wait_periods: i64,
    pub retry_minutes: i64,
    pub cq_quiet_periods: i64,
    pub cq_calls: i64,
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

pub mod strategy_limits {
    pub const OPERATING_STRATEGIES_MAX: usize = 16;
    pub const NAME_MAX: usize = 32;
    pub const ORDER_MAX: usize = 16;
    pub const BANDS_MAX: usize = 32;
    pub const DXCC_ENTITIES_MAX: usize = 64;
    pub const CQ_DIRECTIVES_MAX: usize = 32;
    pub const WANTED_LIST_MAX: usize = 100;
}

pub mod builtin_operating_strategies {
    use super::HighlightClass::{self, *};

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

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
    pub region: Option<RegionKind>,
    pub region_continents: Vec<Continent>,
    pub minimum_snr_db: Option<i64>,
    pub worked_since: Option<WorkedSince>,
    pub treat73_as_cq: Option<bool>,
    pub dxcc_entities: DXCCEntityList,
    pub states: USStateList,
    pub cq_directives: CQDirectiveList,
    pub order: Vec<QSOValueCriterion>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DXCCEntityEntryKind {
    Prefix,
    DxccEntity,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityEntry {
    pub kind: DXCCEntityEntryKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DXCCEntityList {
    pub included: Vec<DXCCEntityEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct USStateList {
    pub included: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CQDirectiveList {
    pub included: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QSOValueCriterion {
    MostWanted,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeGridField,
    NotWorkedBeforeGridFieldBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforePrefix,
    NotWorkedBeforePrefixBand,
    NotWorkedBeforeUSState,
    NotWorkedBeforeUSStateBand,
    CqDirectives,
    DxccEntities,
    States,
    Region,
    Snr,
    Distance,
    DistanceSteps3000Km,
    DistanceSteps500Km,
    HearsUs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AutoKeys {
    pub leave_mode: LeaveMode,
    pub leave_calls: Option<i64>,
    pub tx_changes: Option<i64>,
    /// He is also given up as soon as he begins with another OtherStation ('CL-010-45').
    pub leave_when_working_another: bool,
    pub move_every_psk_heard: i64,
    pub move_every_psk_not_heard: i64,
    pub move_every_no_psk_spots: i64,
    pub cq_when_idle: bool,
    pub cq_wait_periods: i64,
    pub cq_quiet_periods: i64,
    pub cq_calls: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LeaveMode {
    Calls,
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
    pub const BANDS_MAX: usize = 32;
    pub const DXCC_ENTITIES_MAX: usize = 64;
    pub const CQ_DIRECTIVES_MAX: usize = 32;
}

pub mod builtin_operating_strategies {
    use super::HighlightClass::{self, *};

    pub const DEFAULT_NAME: &str = "Default";
    /// base: rankingKeys.minimumSnrDb, also of a kept strategy without it.
    pub const MINIMUM_SNR_DB: i64 = -15;
    // WSJT-X offers program-wide presets in DecodeHighlightingModel.cpp. Each shack
    // strategy and contest needs its own order, colours and switches so a factory reset
    // can restore just that selection. Contests add the multiplier in contest_highlights.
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
/// order, Default first ('FR-073').
pub fn builtin_operating_strategies() -> Vec<OperatingStrategy> {
    let base = |name: &str, order: &[QSOValueCriterion]| OperatingStrategy {
        name: name.to_owned(),
        ranking_keys: RankingKeys {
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
            },
            states: USStateList {
                included: Vec::new(),
            },
            cq_directives: CQDirectiveList {
                included: Vec::new(),
            },
            order: order.to_vec(),
        },
        auto_keys: AutoKeys {
            leave_mode: LeaveMode::Calls,
            leave_calls: Some(4),
            tx_changes: None,
            leave_when_working_another: false,
            move_every_psk_heard: 0,
            move_every_psk_not_heard: 1,
            move_every_no_psk_spots: 2,
            cq_when_idle: false,
            cq_wait_periods: 2,
            cq_quiet_periods: 8,
            cq_calls: 6,
        },
        operator_alert_sound: None,
        highlights: shipped_highlights(),
    };
    let mut default = base(
        builtin_operating_strategies::DEFAULT_NAME,
        &[
            QSOValueCriterion::NotWorkedBeforeDXCCEntity,
            QSOValueCriterion::NotWorkedBeforeDXCCEntityBand,
            QSOValueCriterion::NotWorkedBeforeCallsignBand,
            QSOValueCriterion::Distance,
            QSOValueCriterion::Snr,
        ],
    );
    default.auto_keys.leave_when_working_another = true;
    let mut new_dxcc = base(
        "New DXCC on Band and Mode",
        &[
            QSOValueCriterion::NotWorkedBeforeDXCCEntity,
            QSOValueCriterion::NotWorkedBeforeDXCCEntityBand,
            QSOValueCriterion::MostWanted,
            QSOValueCriterion::Snr,
        ],
    );
    new_dxcc.auto_keys.leave_calls = Some(10);
    let mut pota_sota = base(
        "POTA/SOTA",
        &[
            QSOValueCriterion::NotWorkedBeforeCallsignBand,
            QSOValueCriterion::CqDirectives,
            QSOValueCriterion::Snr,
        ],
    );
    if let Some(since) = pota_sota.ranking_keys.worked_since.as_mut() {
        since.kind = WindowKind::Today;
    }
    pota_sota.ranking_keys.cq_directives.included = vec!["POTA".to_owned(), "SOTA".to_owned()];
    vec![default, new_dxcc, pota_sota]
}

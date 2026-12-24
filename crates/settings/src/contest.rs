//! WsjtRustSettings: the contests of a ContestFile and the keys the operator gives them.

use crate::neighbours::Activity;
use crate::strategy::{
    highlight_entry, shipped_highlights, AutoKeys, HighlightClass, HighlightEntry,
    OperatorAlertSound, RankingKeys,
};

/// WsjtRustSettings::Contest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

/// WsjtRustSettings::ContestKeys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContestKeys {
    /// rankingKeys.
    pub ranking_keys: RankingKeys,
    /// autoKeys.
    pub auto_keys: AutoKeys,
    /// operatorAlertSound.
    pub operator_alert_sound: Option<OperatorAlertSound>,
    /// highlights.
    pub highlights: Vec<HighlightEntry>,
}

/// WsjtRustSettings::KeptContestKeys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeptContestKeys {
    /// contestId.
    pub contest_id: String,
    /// keys.
    pub keys: ContestKeys,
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

/// WsjtRustSettings::ContestTable::contestHighlights, also of a contest or its keys read without
/// them: those of an operating strategy, with newMultiplier right after the classes of the shack's
/// callsign.
pub(crate) fn contest_highlights() -> Vec<HighlightEntry> {
    let mut highlights = shipped_highlights();
    highlights.insert(
        2,
        highlight_entry((HighlightClass::NewMultiplier, true, "#0066ff")),
    );
    highlights
}

/// WsjtRustSettings::ContestTable: the contests of the ContestFile the shack ships, in their
/// order, with their shipped keys.
pub fn contest_table() -> Vec<Contest> {
    use crate::strategy::{CQDirectiveList, DXCCEntityList, LeaveMode, USStateFilter};
    let ranking_keys = RankingKeys {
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
        calling_stations_first: true,
    };
    let auto_keys = AutoKeys {
        leave_mode: LeaveMode::Contest,
        leave_calls: None,
        leave_calls_heard: None,
        gone_minutes: None,
        tx_changes: Some(2),
        move_every_heard: 0,
        move_every_not_heard: 2,
        move_every_no_reports: 2,
        cq_when_idle: true,
        cq_wait_periods: 2,
        retry_minutes: 10,
        cq_quiet_periods: 8,
        cq_calls: 6,
        leave_for_calling_stations: true,
    };
    let strings = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let hf = ["160m", "80m", "40m", "20m", "15m", "10m"];
    let vhf = [
        "6m", "5m", "4m", "2m", "1.25m", "70cm", "33cm", "23cm", "13cm", "9cm", "6cm", "3cm",
        "1.25cm", "6mm", "4mm", "2.5mm", "2mm", "1mm", "submm",
    ];
    let contest =
        |id: &str,
         adif: Option<&str>,
         name: &str,
         activity: Activity,
         cq_words: &[&str],
         bands: Vec<String>,
         rules: (DuplicateQSORule, PointsRule, MultiplierRule, CountedModes)| Contest {
            id: id.to_owned(),
            adif_contest_id: adif.map(str::to_owned),
            name: name.to_owned(),
            contest_special_activity: activity,
            cq_words: strings(cq_words),
            bands,
            duplicate_qso_rule: rules.0,
            points_rule: rules.1,
            multiplier_rule: rules.2,
            counted_modes: rules.3,
            automation_text: String::new(),
            notes: Vec::new(),
            ranking_keys: ranking_keys.clone(),
            auto_keys,
            operator_alert_sound: None,
            highlights: contest_highlights(),
        };
    let mut arrl_digi_bands = strings(&hf);
    arrl_digi_bands.push("6m".to_owned());
    let mut field_day_bands = strings(&hf);
    field_day_bands.extend(strings(&vhf));
    use CountedModes as M;
    use DuplicateQSORule as D;
    use MultiplierRule as X;
    use PointsRule as P;
    vec![
        contest(
            "ww_digi",
            Some("WW-DIGI"),
            "WW Digi",
            Activity::WwDigi,
            &["WW"],
            strings(&hf),
            (D::PerBand, P::OnePlusPer3000Km, X::FieldPerBand, M::Ft8Ft4),
        ),
        contest(
            "arrl_digi",
            Some("ARRL-DIGI"),
            "ARRL Digi",
            Activity::ArrlDigi,
            &["TEST"],
            arrl_digi_bands,
            (
                D::PerBand,
                P::OnePlusPer500KmUp,
                X::NoMultiplier,
                M::DigitalNoRtty,
            ),
        ),
        contest(
            "arrl_field_day",
            Some("ARRL-FIELD-DAY"),
            "ARRL Field Day",
            Activity::FieldDay,
            &["FD"],
            field_day_bands,
            (
                D::PerBandClassMode,
                P::FieldDayPoints,
                X::NoMultiplier,
                M::Any,
            ),
        ),
        contest(
            "arrl_vhf_jan",
            Some("ARRL-VHF-JAN"),
            "ARRL January VHF",
            Activity::NaVhf,
            &["TEST"],
            strings(&vhf),
            (D::PerBandGrid, P::VhfJanuary, X::GridPerBand, M::Any),
        ),
        contest(
            "arrl_vhf_jun",
            Some("ARRL-VHF-JUN"),
            "ARRL June VHF",
            Activity::NaVhf,
            &["TEST"],
            strings(&vhf),
            (D::PerBandGrid, P::VhfJuneSeptember, X::GridPerBand, M::Any),
        ),
        contest(
            "arrl_vhf_sep",
            Some("ARRL-VHF-SEP"),
            "ARRL September VHF",
            Activity::NaVhf,
            &["TEST"],
            strings(&vhf),
            (D::PerBandGrid, P::VhfJuneSeptember, X::GridPerBand, M::Any),
        ),
        contest(
            "iaru_50_mgm",
            None,
            "IARU R1 50 MHz MGM",
            Activity::None,
            &[],
            strings(&["6m"]),
            (D::PerBand, P::Kilometres, X::GridPerBand, M::Digital),
        ),
        contest(
            "iaru_70_mgm",
            None,
            "IARU R1 70 MHz MGM",
            Activity::None,
            &[],
            strings(&["4m"]),
            (D::PerBand, P::Kilometres, X::GridPerBand, M::Digital),
        ),
        contest(
            "ft8_activity",
            None,
            "FT8 Activity",
            Activity::None,
            &[],
            strings(&["2m", "70cm", "23cm"]),
            (
                D::PerCallsign,
                P::OnePerCallsign,
                X::GridPerBand,
                M::Digital,
            ),
        ),
    ]
}

/// A contest with the keys `kept` holds for its id, else with its own.
pub(crate) fn with_kept_keys(contest: &Contest, kept: &[KeptContestKeys]) -> Contest {
    let mut contest = contest.clone();
    if let Some(k) = kept.iter().find(|k| k.contest_id == contest.id) {
        contest.ranking_keys = k.keys.ranking_keys.clone();
        contest.auto_keys = k.keys.auto_keys;
        contest.operator_alert_sound = k.keys.operator_alert_sound;
        contest.highlights = k.keys.highlights.clone();
    }
    contest
}

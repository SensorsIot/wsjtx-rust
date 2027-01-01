//! WsjtRustSettings: the contests of a ContestFile and the keys the operator gives them.

use crate::neighbours::Activity;
use crate::strategy::{
    highlight_entry, shipped_highlights, AutoKeys, HighlightClass, HighlightEntry,
    OperatorAlertSound, QSOValueCriterion, RankingKeys,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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
pub struct ContestKeys {
    pub ranking_keys: RankingKeys,
    pub auto_keys: AutoKeys,
    pub operator_alert_sound: Option<OperatorAlertSound>,
    pub highlights: Vec<HighlightEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeptContestKeys {
    pub contest_id: String,
    pub keys: ContestKeys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// The criteria that find first what counts by the rules of a contest: a new Multiplier, then the
/// points of the distance, then the signal. The shipped contests have them ('FR-074').
pub(crate) fn order_by_rules(
    points_rule: PointsRule,
    multiplier_rule: MultiplierRule,
) -> Vec<QSOValueCriterion> {
    let multiplier = match multiplier_rule {
        MultiplierRule::NoMultiplier => None,
        MultiplierRule::FieldPerBand => Some(QSOValueCriterion::NotWorkedBeforeGridFieldBand),
        MultiplierRule::GridPerBand => Some(QSOValueCriterion::NotWorkedBeforeGridBand),
    };
    let distance = match points_rule {
        PointsRule::OnePlusPer3000Km => Some(QSOValueCriterion::DistanceSteps3000Km),
        PointsRule::OnePlusPer500KmUp => Some(QSOValueCriterion::DistanceSteps500Km),
        PointsRule::Kilometres => Some(QSOValueCriterion::Distance),
        PointsRule::FieldDayPoints
        | PointsRule::VhfJanuary
        | PointsRule::VhfJuneSeptember
        | PointsRule::OnePerCallsign => None,
    };
    let signal = Some(QSOValueCriterion::Snr);
    [multiplier, distance, signal]
        .into_iter()
        .flatten()
        .collect()
}

/// The shipped contests in offer order, before the operator's saved keys are applied.
pub fn contest_table() -> Vec<Contest> {
    use crate::strategy::{CQDirectiveList, DXCCEntityList, LeaveMode, USStateList};
    let ranking_keys = RankingKeys {
        region: None,
        region_continents: Vec::new(),
        minimum_snr_db: None,
        worked_since: None,
        treat73_as_cq: None,
        dxcc_entities: DXCCEntityList {
            included: Vec::new(),
        },
        states: USStateList {
            included: Vec::new(),
        },
        cq_directives: CQDirectiveList {
            included: Vec::new(),
        },
        order: Vec::new(),
    };
    let auto_keys = AutoKeys {
        leave_mode: LeaveMode::Contest,
        leave_calls: None,
        tx_changes: Some(2),
        leave_when_working_another: false,
        move_every_psk_heard: 0,
        move_every_psk_not_heard: 2,
        move_every_no_psk_spots: 2,
        cq_when_idle: true,
        cq_wait_periods: 2,
        cq_quiet_periods: 8,
        cq_calls: 6,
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
            ranking_keys: RankingKeys {
                order: order_by_rules(rules.1, rules.2),
                ..ranking_keys.clone()
            },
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

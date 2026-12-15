//! WstxSettings: the contests of a ContestFile and the keys the operator gives them.

use crate::neighbours::Activity;
use crate::strategy::{AutoKeys, OperatorAlertSound, RankingKeys};

/// WstxSettings::Contest.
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
}

/// WstxSettings::ContestKeys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ContestKeys {
    /// rankingKeys.
    pub ranking_keys: RankingKeys,
    /// autoKeys.
    pub auto_keys: AutoKeys,
    /// operatorAlertSound.
    pub operator_alert_sound: Option<OperatorAlertSound>,
}

/// WstxSettings::KeptContestKeys.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeptContestKeys {
    /// contestId.
    pub contest_id: String,
    /// keys.
    pub keys: ContestKeys,
}

/// WstxSettings::DuplicateQSORule.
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

/// WstxSettings::PointsRule.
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

/// WstxSettings::MultiplierRule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultiplierRule {
    /// noMultiplier.
    NoMultiplier,
    /// fieldPerBand.
    FieldPerBand,
    /// gridPerBand.
    GridPerBand,
}

/// WstxSettings::CountedModes.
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

/// WstxSettings::ContestTable: the contests of the ContestFile the shack ships, in their
/// order, with their shipped keys.
pub fn contest_table() -> Vec<Contest> {
    todo!()
}

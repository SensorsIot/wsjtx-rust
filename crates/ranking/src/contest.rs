//! The count of the selected contest ('CL-063-09') and what a QSO with an OtherStation would
//! bring by it ('CL-063-04').

use std::collections::{HashMap, HashSet};

use crate::geo::{angle_deg, distance_km, grid4, square_centre, whole_steps};
use crate::settings::{Contest, CountedModes, DuplicateQSORule, MultiplierRule, PointsRule};
use crate::shack_log::ShackLogRecord;
use crate::types::ContestTally;
use crate::worked::{moment_ms, record_mode, record_start_ms};

/// The ADIF modes that are phone (CountedModes).
const PHONE_MODES: [&str; 6] = ["SSB", "USB", "LSB", "AM", "FM", "DIGITALVOICE"];

/// The kilometres of a degree of PointsRule::kilometres.
const KM_PER_DEGREE: f64 = 111.2;

/// The points of PointsRule::kilometres within one four-character square.
const KILOMETRES_SAME_SQUARE: u32 = 50;

/// The class of modes of DuplicateQSORule::perBandClassMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ModeClass {
    Phone,
    Cw,
    Digital,
}

/// Which records of the shack log a contest counts ('CL-063-09').
pub(crate) struct ContestQSOs {
    contest_id: String,
    since: Option<i64>,
    bands: Vec<String>,
    modes: CountedModes,
}

impl ContestQSOs {
    /// Those of the contest selected at `selected_at`; none without a usable time.
    pub(crate) fn new(contest: &Contest, selected_at: Option<&str>) -> Self {
        let id = contest.adif_contest_id.as_deref().unwrap_or(&contest.id);
        let bands = contest.bands.iter();
        Self {
            contest_id: id.trim().to_ascii_uppercase(),
            since: selected_at.and_then(moment_ms),
            bands: bands.map(|b| b.trim().to_ascii_lowercase()).collect(),
            modes: contest.counted_modes,
        }
    }

    /// The start and the band of a record the contest counts; none for any other.
    pub(crate) fn of(&self, record: &ShackLogRecord) -> Option<(i64, String)> {
        let id = record.contest_id.as_deref()?.trim().to_ascii_uppercase();
        let start = record_start_ms(record)?;
        let band = record.band.as_deref()?.trim().to_ascii_lowercase();
        let counts = id == self.contest_id
            && self.since.is_some_and(|since| start >= since)
            && self.bands.contains(&band)
            && counted_mode(self.modes, record);
        counts.then_some((start, band))
    }
}

/// One QSO the count holds, of its callsign.
#[derive(Debug, Clone)]
struct Counted {
    band: String,
    class: ModeClass,
    grid: Option<String>,
}

/// The QSOs of the selected contest since its selection, counted by its rules.
#[derive(Debug)]
pub(crate) struct Count {
    duplicate_rule: DuplicateQSORule,
    multiplier_rule: MultiplierRule,
    points_rule: PointsRule,
    /// The QSOs counted of each callsign.
    counted: HashMap<String, Vec<Counted>>,
    multipliers: HashSet<String>,
    pub tally: ContestTally,
}

// The WSJT-X Cabrillo log shows a QSO count until reset and checks duplicates by call
// and band. Our OwnStations need a common score. Apply the selected contest's scoring
// and duplicate rules to the shared log from selection time so earlier events do not count.
impl Count {
    /// The count of the records under the contest selected at `selected_at`.
    pub(crate) fn new(
        records: &[ShackLogRecord],
        contest: &Contest,
        selected_at: Option<&str>,
        shack_grid: &str,
    ) -> Self {
        let of_contest = ContestQSOs::new(contest, selected_at);
        let mut taken: Vec<(i64, String, &ShackLogRecord)> = records
            .iter()
            .filter_map(|r| of_contest.of(r).map(|(start, band)| (start, band, r)))
            .collect();
        // A stable sort keeps records of the same start in the order of the shack log.
        taken.sort_by_key(|(start, ..)| *start);
        let mut count = Self {
            duplicate_rule: contest.duplicate_qso_rule,
            multiplier_rule: contest.multiplier_rule,
            points_rule: contest.points_rule,
            counted: HashMap::new(),
            multipliers: HashSet::new(),
            tally: ContestTally {
                qsos: 0,
                multipliers: 0,
                points: 0,
                score: 0,
            },
        };
        for (_, band, record) in taken {
            let call = record.call.trim().to_ascii_uppercase();
            let grid = record.gridsquare.as_deref().and_then(grid4);
            let class = mode_class(&record.mode);
            if count.duplicate(&call, &band, class, grid.as_deref()) {
                continue;
            }
            if let Some(key) = count.multiplier_key(grid.as_deref(), &band) {
                count.multipliers.insert(key);
            }
            let points = count
                .points(shack_grid, grid.as_deref(), &band, class)
                .unwrap_or(0);
            count.tally.qsos += 1;
            count.tally.points += u64::from(points);
            count
                .counted
                .entry(call)
                .or_default()
                .push(Counted { band, class, grid });
        }
        count.tally.multipliers = u32::try_from(count.multipliers.len()).unwrap_or(u32::MAX);
        count.tally.score = match count.multiplier_rule {
            MultiplierRule::NoMultiplier => count.tally.points,
            _ => count
                .tally
                .points
                .saturating_mul(u64::from(count.tally.multipliers)),
        };
        count
    }

    /// A QSO with the callsign would be a DuplicateQSO of one counted.
    pub(crate) fn duplicate(
        &self,
        call: &str,
        band: &str,
        class: ModeClass,
        grid: Option<&str>,
    ) -> bool {
        let Some(counted) = self.counted.get(call) else {
            return false;
        };
        let mut on_band = counted.iter().filter(|c| c.band == band);
        match self.duplicate_rule {
            DuplicateQSORule::PerCallsign => true,
            DuplicateQSORule::PerBand => on_band.next().is_some(),
            DuplicateQSORule::PerBandClassMode => on_band.any(|c| c.class == class),
            DuplicateQSORule::PerBandGrid => match grid {
                None => on_band.next().is_some(),
                Some(g) => on_band.any(|c| c.grid.as_deref().is_none_or(|cg| cg == g)),
            },
        }
    }

    /// The key of the MultiplierRule of a QSO; none without a grid locator and under
    /// noMultiplier.
    pub(crate) fn multiplier_key(&self, grid: Option<&str>, band: &str) -> Option<String> {
        let grid = grid?;
        match self.multiplier_rule {
            MultiplierRule::NoMultiplier => None,
            MultiplierRule::FieldPerBand => Some(format!("{}@{band}", &grid[..2])),
            MultiplierRule::GridPerBand => Some(format!("{grid}@{band}")),
        }
    }

    /// A QSO with this key brings a new Multiplier.
    pub(crate) fn new_multiplier(&self, grid: Option<&str>, band: &str) -> bool {
        self.multiplier_key(grid, band)
            .is_some_and(|k| !self.multipliers.contains(&k))
    }

    /// The points of a QSO by the PointsRule; none when they need a grid locator that is
    /// not known.
    pub(crate) fn points(
        &self,
        shack_grid: &str,
        grid: Option<&str>,
        band: &str,
        class: ModeClass,
    ) -> Option<u32> {
        let distance = || {
            let a = square_centre(shack_grid)?;
            let b = square_centre(grid?)?;
            Some((a, b))
        };
        match self.points_rule {
            PointsRule::OnePerCallsign => Some(1),
            PointsRule::FieldDayPoints => Some(match class {
                ModeClass::Phone => 1,
                ModeClass::Cw | ModeClass::Digital => 2,
            }),
            PointsRule::VhfJanuary => Some([1, 2, 4, 8][vhf_tier(band)]),
            PointsRule::VhfJuneSeptember => Some([1, 2, 3, 4][vhf_tier(band)]),
            PointsRule::OnePlusPer3000Km => {
                let (a, b) = distance()?;
                Some(1 + whole_steps(distance_km(a, b), 3000.0))
            }
            PointsRule::OnePlusPer500KmUp => {
                let (a, b) = distance()?;
                Some((1 + whole((distance_km(a, b) / 500.0).ceil())).max(1))
            }
            PointsRule::Kilometres => {
                let (a, b) = distance()?;
                if grid4(shack_grid).as_deref() == grid {
                    Some(KILOMETRES_SAME_SQUARE)
                } else {
                    Some(1 + whole(angle_deg(a, b) * KM_PER_DEGREE))
                }
            }
        }
    }
}

/// A non-negative value below a great circle's length, rounded down.
fn whole(x: f64) -> u32 {
    // The values are kilometres and their parts on the earth: far below u32::MAX.
    x.floor().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The tier of a band for the VHF points rules: 6m to 2m, 1.25m and 70cm, 33cm and 23cm,
/// above.
fn vhf_tier(band: &str) -> usize {
    match band {
        "1.25m" | "70cm" => 1,
        "33cm" | "23cm" => 2,
        "13cm" | "9cm" | "6cm" | "3cm" | "1.25cm" | "6mm" | "4mm" | "2.5mm" | "2mm" | "1mm"
        | "submm" => 3,
        _ => 0,
    }
}

/// The class of modes of an ADIF mode.
pub(crate) fn mode_class(mode: &str) -> ModeClass {
    let mode = mode.trim().to_ascii_uppercase();
    if mode == "CW" {
        ModeClass::Cw
    } else if PHONE_MODES.contains(&mode.as_str()) {
        ModeClass::Phone
    } else {
        ModeClass::Digital
    }
}

fn counted_mode(modes: CountedModes, record: &ShackLogRecord) -> bool {
    let mode = record_mode(record);
    let base = record.mode.trim().to_ascii_uppercase();
    match modes {
        CountedModes::Any => true,
        CountedModes::Ft8Ft4 => mode == "FT8" || mode == "FT4",
        CountedModes::Digital => mode_class(&base) == ModeClass::Digital,
        CountedModes::DigitalNoRtty => {
            mode_class(&base) == ModeClass::Digital && base != "RTTY" && mode != "RTTY"
        }
    }
}

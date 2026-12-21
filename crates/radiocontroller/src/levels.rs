//! The audio drive and the output power of the bands, and what the meters' readings make of them
//! ('CL-044-12', 'CL-044-14', 'CL-044-21', 'CL-044-23').

use wstx_settings::{BandLevel, BandPower, SettingChange};
use wstx_transmit::TransmitterRefusal;

use crate::limits::tx_level::{LEVEL_MAX_DB, LEVEL_MIN_DB, STEP_DB};
use crate::limits::{level_finding, level_monitor};
use crate::port::{SetTxLevel, SetTxPower};
use crate::values::{
    ALCKnown, LevelMode, LevelResult, LevelWarning, MeterReadings, RadioControllerSettings,
};

pub(crate) struct Levels {
    remember_tx_level: bool,
    remember_tune_level: bool,
    pub(crate) tx_levels: Vec<BandLevel>,
    pub(crate) common_tx_level: i64,
    pub(crate) tune_levels: Vec<BandLevel>,
    pub(crate) tx_powers: Vec<BandPower>,
    pub(crate) alc_known: ALCKnown,
    pub(crate) finding: bool,
    /// levelFindingDue: the bands whose level finding is due ('CL-044-23').
    level_finding_due: Vec<String>,
    pub(crate) result: Option<LevelResult>,
    pub(crate) meters: Option<MeterReadings>,
    pub(crate) meter_read_failed: bool,
    pub(crate) swr_fault: bool,
    /// The readings in a row with the condition of alcHigh, poLow and swrHigh.
    rows: [i64; 3],
    /// The level of a band that a correction does not go up to again.
    ceilings: Vec<BandLevel>,
    /// What the last reading of a transmission raised, and to which level.
    raised: Option<BandLevel>,
    tone: Option<ToneLevel>,
    to_keep: ToKeep,
}

/// The entries the settings are to keep.
#[derive(Default)]
struct ToKeep {
    tx_levels: bool,
    common: bool,
    tune_levels: bool,
    tx_powers: bool,
}

/// The Tune tone that plays.
struct ToneLevel {
    of_finding: bool,
    band: Option<String>,
    level_db: i64,
    /// Under an SWR fault: the level the tone goes up to, at which a clean reading ends the fault.
    up_to_db: Option<i64>,
}

/// What follows a reading of a tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToneGoes {
    /// On; the next reading comes by its pace.
    On,
    /// On; the next reading comes levelFinding::SETTLE_MS after this answer.
    OnSettling,
    /// It ends: the approval is taken back with this reason.
    Ends(TransmitterRefusal),
    /// An SWR fault: the transmitter is halted.
    SwrFault,
}

/// The entry of a band in levels kept by band alone: tuneLevels and the ceilings.
fn entry<'a>(levels: &'a [BandLevel], band: &str) -> Option<&'a BandLevel> {
    at_power(levels, band, None)
}

fn put(levels: &mut Vec<BandLevel>, band: &str, drive_db: i64) {
    put_at_power(levels, band, None, drive_db);
}

/// The entry of a band and powerPct (txLevels).
fn at_power<'a>(
    levels: &'a [BandLevel],
    band: &str,
    power_pct: Option<i64>,
) -> Option<&'a BandLevel> {
    levels
        .iter()
        .find(|e| e.band == band && e.power_pct == power_pct)
}

fn put_at_power(levels: &mut Vec<BandLevel>, band: &str, power_pct: Option<i64>, drive_db: i64) {
    match levels
        .iter_mut()
        .find(|e| e.band == band && e.power_pct == power_pct)
    {
        Some(entry) => entry.drive_db = drive_db,
        None => levels.push(BandLevel {
            band: band.to_owned(),
            drive_db,
            power_pct,
        }),
    }
}

/// An output power is below the power target of a band with this output power ('CL-044-12').
fn below_target(po_pct: i64, band_power: Option<i64>) -> bool {
    po_pct * 100 < level_monitor::TARGET_PCT * band_power.unwrap_or(100)
}

impl Levels {
    pub(crate) fn new(settings: &RadioControllerSettings) -> Self {
        let kept = |on: bool, levels: &Vec<BandLevel>| if on { levels.clone() } else { Vec::new() };
        Levels {
            remember_tx_level: settings.remember_tx_level,
            remember_tune_level: settings.remember_tune_level,
            tx_levels: kept(settings.remember_tx_level, &settings.kept_tx_levels),
            common_tx_level: settings.kept_common_tx_level,
            tune_levels: kept(settings.remember_tune_level, &settings.kept_tune_levels),
            tx_powers: if settings.remember_tx_level {
                settings.kept_tx_powers.clone()
            } else {
                Vec::new()
            },
            alc_known: ALCKnown::Unknown,
            finding: false,
            level_finding_due: Vec::new(),
            result: None,
            meters: None,
            meter_read_failed: false,
            swr_fault: false,
            rows: [0; 3],
            ceilings: Vec::new(),
            raised: None,
            tone: None,
            to_keep: ToKeep::default(),
        }
    }

    /// The settings have changed. A setting that comes on has the entries kept as they are now.
    pub(crate) fn remember(&mut self, tx_level: bool, tune_level: bool) {
        if tx_level && !self.remember_tx_level {
            self.to_keep.tx_levels = true;
            self.to_keep.tx_powers = true;
        }
        if tune_level && !self.remember_tune_level {
            self.to_keep.tune_levels = true;
        }
        self.remember_tx_level = tx_level;
        self.remember_tune_level = tune_level;
    }

    /// What the settings are asked to keep since the last call.
    pub(crate) fn changes_to_keep(&mut self) -> Vec<SettingChange> {
        let keep = std::mem::take(&mut self.to_keep);
        let mut changes = Vec::new();
        if keep.tx_levels && self.remember_tx_level {
            changes.push(SettingChange::KeptTxLevels(self.tx_levels.clone()));
        }
        if keep.tune_levels && self.remember_tune_level {
            changes.push(SettingChange::KeptTuneLevels(self.tune_levels.clone()));
        }
        if keep.tx_powers && self.remember_tx_level {
            changes.push(SettingChange::KeptTxPowers(self.tx_powers.clone()));
        }
        if keep.common {
            changes.push(SettingChange::KeptCommonTxLevel(self.common_tx_level));
        }
        changes
    }

    pub(crate) fn level_mode(&self) -> LevelMode {
        if self.alc_known == ALCKnown::Unavailable {
            LevelMode::Manual
        } else {
            LevelMode::Automatic
        }
    }

    pub(crate) fn warnings(&self) -> Vec<LevelWarning> {
        let last = |row: i64| row >= level_monitor::CONSECUTIVE_READINGS;
        [
            (LevelWarning::AlcHigh, last(self.rows[0])),
            (LevelWarning::PoLow, last(self.rows[1])),
            (
                LevelWarning::PowerNotReached,
                self.result == Some(LevelResult::AlcBeforeTarget),
            ),
            (LevelWarning::SwrHigh, last(self.rows[2])),
            (LevelWarning::SwrFault, self.swr_fault),
        ]
        .into_iter()
        .filter_map(|(warning, applies)| applies.then_some(warning))
        .collect()
    }

    pub(crate) fn power_pct(&self, band: Option<&str>) -> Option<i64> {
        let band = band?;
        let entry = self.tx_powers.iter().find(|e| e.band == band)?;
        Some(entry.power_pct)
    }

    /// The entry of txLevels of the band at its present output power.
    fn tx_entry(&self, band: &str) -> Option<&BandLevel> {
        at_power(&self.tx_levels, band, self.power_pct(Some(band)))
    }

    /// Where rememberTxLevel is on and the band has no entry at its present output power, it takes
    /// commonTxLevel as that entry.
    fn take_common(&mut self, band: &str) {
        if self.remember_tx_level && self.tx_entry(band).is_none() {
            let power = self.power_pct(Some(band));
            put_at_power(&mut self.tx_levels, band, power, self.common_tx_level);
            self.to_keep.tx_levels = true;
        }
    }

    /// The level that counts for a station on the band, outside a tone.
    pub(crate) fn counting_db(&self, band: Option<&str>) -> i64 {
        band.filter(|_| self.remember_tx_level)
            .and_then(|band| self.tx_entry(band))
            .map_or(self.common_tx_level, |e| e.drive_db)
    }

    /// toneLevel.
    pub(crate) fn tone_db(&self) -> Option<i64> {
        self.tone.as_ref().map(|t| t.level_db)
    }

    /// A station's band has become this one. Without an entry at its present output power, and
    /// while rememberTxLevel is off, its finding becomes due.
    pub(crate) fn band_became(&mut self, band: &str) {
        if !self.remember_tx_level || self.tx_entry(band).is_none() {
            self.make_due(band);
        }
        self.take_common(band);
    }

    fn make_due(&mut self, band: &str) {
        if !self.finding_due(Some(band)) {
            self.level_finding_due.push(band.to_owned());
        }
    }

    /// The level finding of the band is due.
    pub(crate) fn finding_due(&self, band: Option<&str>) -> bool {
        band.is_some_and(|band| self.level_finding_due.iter().any(|b| b == band))
    }

    /// A Tune on the band runs as a level finding.
    pub(crate) fn tune_finds(&self, band: Option<&str>) -> bool {
        self.finding_due(band) && self.level_mode() == LevelMode::Automatic && !self.swr_fault
    }

    fn set_level(&mut self, band: Option<&str>, drive_db: i64) {
        if self.common_tx_level != drive_db {
            self.common_tx_level = drive_db;
            self.to_keep.common = true;
        }
        if let Some(band) = band.filter(|_| self.remember_tx_level) {
            if self.tx_entry(band).map(|e| e.drive_db) != Some(drive_db) {
                let power = self.power_pct(Some(band));
                put_at_power(&mut self.tx_levels, band, power, drive_db);
                self.to_keep.tx_levels = true;
            }
        }
    }

    pub(crate) fn set_tx_level(&mut self, set: &SetTxLevel) {
        if self.level_mode() != LevelMode::Manual
            || !(LEVEL_MIN_DB..=LEVEL_MAX_DB).contains(&set.drive_db)
        {
            return;
        }
        self.result = None;
        let of_tone = self
            .tone
            .as_ref()
            .is_some_and(|t| !self.remember_tune_level || t.band.as_ref() == Some(&set.band));
        if !of_tone {
            self.set_level(Some(&set.band), set.drive_db);
            return;
        }
        if let Some(tone) = &mut self.tone {
            match &mut tone.up_to_db {
                Some(up_to) => {
                    *up_to = set.drive_db;
                    tone.level_db = tone.level_db.min(set.drive_db);
                }
                None => tone.level_db = set.drive_db,
            }
        }
        if self.remember_tune_level {
            put(&mut self.tune_levels, &set.band, set.drive_db);
            self.to_keep.tune_levels = true;
        } else if !self.remember_tx_level {
            self.set_level(None, set.drive_db);
        }
    }

    pub(crate) fn set_tx_power(&mut self, set: &SetTxPower) {
        if !(1..=100).contains(&set.power_pct)
            || self.power_pct(Some(&set.band)) == Some(set.power_pct)
        {
            return;
        }
        self.ceilings.retain(|c| c.band != set.band);
        match self.tx_powers.iter_mut().find(|e| e.band == set.band) {
            Some(entry) => entry.power_pct = set.power_pct,
            None => self.tx_powers.push(BandPower {
                band: set.band.clone(),
                power_pct: set.power_pct,
            }),
        }
        self.to_keep.tx_powers = true;
        self.make_due(&set.band);
        self.take_common(&set.band);
    }

    /// The tone of a station on the band begins.
    pub(crate) fn tone_begins(&mut self, of_finding: bool, band: Option<String>) {
        let own_db = self.tune_db(band.as_deref());
        let (level_db, up_to_db) = if of_finding {
            (level_finding::START_DB, None)
        } else if self.swr_fault {
            (own_db.min(level_finding::START_DB), Some(own_db))
        } else {
            (own_db, None)
        };
        self.tone = Some(ToneLevel {
            of_finding,
            band,
            level_db,
            up_to_db,
        });
    }

    /// The level of the tone of a SetTune on the band.
    fn tune_db(&self, band: Option<&str>) -> i64 {
        band.filter(|_| self.remember_tune_level)
            .and_then(|band| entry(&self.tune_levels, band))
            .map_or_else(|| self.counting_db(band), |e| e.drive_db)
    }

    /// The tone has ended.
    pub(crate) fn tone_ended(&mut self) {
        let Some(tone) = self.tone.take() else { return };
        let Some(band) = tone.band.filter(|_| self.remember_tune_level) else {
            return;
        };
        if !tone.of_finding && entry(&self.tune_levels, &band).is_none() {
            let level = self.counting_db(Some(&band));
            put(&mut self.tune_levels, &band, level);
            self.to_keep.tune_levels = true;
        }
    }

    pub(crate) fn finding_begins(&mut self) {
        self.finding = true;
        self.result = None;
    }

    /// The finding that runs, if one does, has ended with this result.
    pub(crate) fn finding_ends(&mut self, result: LevelResult) {
        if self.finding {
            self.finding = false;
            self.result = Some(result);
        }
    }

    fn take_meters(&mut self, reading: MeterReadings) -> bool {
        self.meters = Some(reading);
        self.meter_read_failed = false;
        self.alc_known = if reading.alc.is_some() {
            ALCKnown::Available
        } else {
            ALCKnown::Unavailable
        };
        let fault = reading
            .swr_times_ten
            .is_some_and(|swr| swr >= level_finding::SWR_FAULT_X10);
        self.swr_fault |= fault;
        fault
    }

    /// A reading of a transmission on the band. True where it is an SWR fault.
    pub(crate) fn transmission_read(&mut self, reading: MeterReadings, band: Option<&str>) -> bool {
        let fault = self.take_meters(reading);
        let power = self.power_pct(band);
        let below = |pct: i64| matches!((reading.po_pct, power), (Some(po), Some(power)) if po * 100 < pct * power);
        let conditions = [
            reading
                .alc
                .is_some_and(|alc| alc >= level_monitor::ALC_HIGH_PCT),
            below(level_monitor::PO_LOW_PCT),
            reading
                .swr_times_ten
                .is_some_and(|swr| swr >= level_monitor::SWR_HIGH_X10),
        ];
        for (row, applies) in self.rows.iter_mut().zip(conditions) {
            *row = if applies { row.saturating_add(1) } else { 0 };
        }

        let raised = self.raised.take();
        let Some(band) = band else { return fault };
        if self.level_mode() == LevelMode::Manual || self.finding {
            return fault;
        }
        let level = self.counting_db(Some(band));
        let over = matches!((reading.po_pct, power), (Some(po), Some(power)) if po > power);
        let too_high = reading
            .alc
            .is_some_and(|alc| alc > level_monitor::ALC_LIMIT_PCT)
            || over;
        if too_high {
            if level - STEP_DB >= LEVEL_MIN_DB {
                if raised.is_some_and(|r| r.band == band && r.drive_db == level) {
                    put(&mut self.ceilings, band, level);
                }
                self.set_level(Some(band), level - STEP_DB);
            }
        } else if reading
            .alc
            .is_some_and(|alc| alc < level_monitor::ALC_LIMIT_PCT)
            && reading.po_pct.is_some_and(|po| below_target(po, power))
        {
            let up = level + STEP_DB;
            let below_ceiling = entry(&self.ceilings, band).map_or(true, |c| up < c.drive_db);
            if up <= LEVEL_MAX_DB && below_ceiling {
                self.set_level(Some(band), up);
                self.raised = Some(BandLevel {
                    band: band.to_owned(),
                    drive_db: up,
                    power_pct: None,
                });
            }
        }
        fault
    }

    /// A reading of the tone that plays, or of one that has just ended.
    pub(crate) fn tone_read(&mut self, reading: MeterReadings) -> ToneGoes {
        let fault = self.take_meters(reading);
        match &self.tone {
            Some(tone) if tone.of_finding => self.finding_read(reading, fault),
            _ if fault => ToneGoes::SwrFault,
            Some(_) => self.tune_read(reading),
            None => ToneGoes::On,
        }
    }

    fn tune_read(&mut self, reading: MeterReadings) -> ToneGoes {
        let Some((tone, up_to)) = self.tone.as_mut().and_then(|t| t.up_to_db.map(|u| (t, u)))
        else {
            return ToneGoes::On;
        };
        if reading.swr_times_ten.is_none() {
            return ToneGoes::OnSettling;
        }
        if tone.level_db < up_to {
            tone.level_db = (tone.level_db + STEP_DB).min(up_to);
            return ToneGoes::OnSettling;
        }
        tone.up_to_db = None;
        self.swr_fault = false;
        ToneGoes::On
    }

    fn finding_read(&mut self, reading: MeterReadings, fault: bool) -> ToneGoes {
        let Some(tone) = &mut self.tone else {
            return ToneGoes::On;
        };
        let ends = if fault {
            ToneGoes::SwrFault
        } else {
            ToneGoes::Ends(TransmitterRefusal::FindingEnded)
        };
        let Some(alc) = reading.alc else {
            self.finding_ends(LevelResult::NoAlc);
            return ends;
        };
        if fault {
            self.finding_ends(LevelResult::HighSwr);
            return ends;
        }
        let (band, level) = (tone.band.clone(), tone.level_db);
        let power = self.power_pct(band.as_deref());
        let over = matches!((reading.po_pct, power), (Some(po), Some(power)) if po > power);
        let target = reading.po_pct.is_some_and(|po| !below_target(po, power));
        let step_below = (level - STEP_DB).max(LEVEL_MIN_DB);
        let (found, result) = if alc > level_monitor::ALC_LIMIT_PCT {
            (step_below, LevelResult::AlcBeforeTarget)
        } else if over {
            (step_below, LevelResult::LevelSet)
        } else if target {
            (level, LevelResult::LevelSet)
        } else if level >= LEVEL_MAX_DB {
            (level, LevelResult::MaxWithoutAlc)
        } else {
            if let Some(tone) = &mut self.tone {
                tone.level_db += STEP_DB;
            }
            return ToneGoes::OnSettling;
        };
        self.ceilings.retain(|c| Some(&c.band) != band.as_ref());
        self.level_finding_due.retain(|b| Some(b) != band.as_ref());
        self.raised = None;
        self.set_level(band.as_deref(), found);
        self.finding_ends(result);
        ends
    }

    /// A reading of a tone failed.
    pub(crate) fn tone_read_failed(&mut self) -> ToneGoes {
        match &self.tone {
            Some(tone) if tone.of_finding => {
                self.finding_ends(LevelResult::MetersNotRead);
                ToneGoes::Ends(TransmitterRefusal::FindingEnded)
            }
            Some(_) if self.swr_fault => ToneGoes::Ends(TransmitterRefusal::SwrFaultLasts),
            _ => ToneGoes::On,
        }
    }

    /// The tone goes up to its level under an SWR fault.
    pub(crate) fn tone_steps_up(&self) -> bool {
        self.tone
            .as_ref()
            .is_some_and(|t| t.of_finding || t.up_to_db.is_some())
    }
}

#[cfg(test)]
mod tests;

//! The audio drive and the output power of the bands, and what the meters' readings make of them
//! ('CL-044-12', 'CL-044-14', 'CL-044-21', 'CL-044-23').

use wsjt_rust_settings::{BandLevel, BandPower, SettingChange};
use wsjt_rust_transmit::TransmitterRefusal;

use crate::limits::audio_drive::{LEVEL_MAX_DB, LEVEL_MIN_DB, STEP_DB};
use crate::limits::{level_finding, level_monitor};
use crate::port::{SetAudioDrive, SetTxPower};
use crate::values::{LevelMode, LevelResult, LevelWarning, MeterReadings, RadioControllerSettings};

pub(crate) struct Levels {
    remember_tune_level: bool,
    pub(crate) audio_drives: Vec<BandLevel>,
    /// commonAudioDrive: the last level set outside a tone, which a band without an entry starts
    /// from.
    pub(crate) common_audio_drive: i64,
    pub(crate) tune_levels: Vec<BandLevel>,
    /// The output powers the operator entered.
    entered_powers: Vec<BandPower>,
    /// The band the radio was last keyed on, with the output power it had then.
    keyed: Option<BandPower>,
    pub(crate) finding: bool,
    pub(crate) result: Option<LevelResult>,
    pub(crate) meters: Option<MeterReadings>,
    pub(crate) meter_read_failed: bool,
    pub(crate) swr_fault: bool,
    po_low: bool,
    /// The transmissions in a row with the condition of alcHigh and of swrHigh.
    rows: [i64; 2],
    ceilings: Vec<Ceiling>,
    /// What the last good reading of a transmission raised, and to which level.
    raised: Option<BandLevel>,
    tone: Option<ToneLevel>,
    transmission: Option<Transmission>,
    /// Counts the transmissions.
    transmissions: u64,
    to_keep: ToKeep,
}

/// The entries the settings are to keep.
#[derive(Default)]
struct ToKeep {
    audio_drives: bool,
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

/// The transmission whose audio plays.
struct Transmission {
    number: u64,
    band: Option<String>,
    level_db: i64,
    last_good: Option<MeterReadings>,
}

/// The level of a band that a correction does not go up to again.
struct Ceiling {
    band: String,
    drive_db: i64,
    /// The output power by which the reading that made it was judged.
    power_pct: i64,
}

/// What follows a reading of a tone or of a transmission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioGoes {
    /// On; the next reading comes by its pace.
    On,
    /// On; the next reading comes once the meters show the level as it is after this answer.
    OnSettling,
    /// On; the ALC still follows the audio drive down, and the next reading comes soon.
    OnAlcFalling,
    /// It ends: the approval is taken back with this reason.
    Ends(TransmitterRefusal),
    /// An SWR fault: the transmitter is halted.
    SwrFault,
}

/// The entry of a band: audioDrives and tuneLevels hold at most one for a band.
fn entry<'a>(levels: &'a [BandLevel], band: &str) -> Option<&'a BandLevel> {
    levels.iter().find(|e| e.band == band)
}

fn put(levels: &mut Vec<BandLevel>, band: &str, drive_db: i64) {
    match levels.iter_mut().find(|e| e.band == band) {
        Some(entry) => entry.drive_db = drive_db,
        None => levels.push(BandLevel {
            band: band.to_owned(),
            drive_db,
        }),
    }
}

/// An output power is below the power target of a band with this output power ('CL-044-12').
fn below_target(po_pct: i64, band_power: i64) -> bool {
    po_pct * 100 < level_monitor::TARGET_PCT * band_power
}

fn is_swr_fault(reading: MeterReadings) -> bool {
    reading
        .swr_times_ten
        .is_some_and(|swr| swr >= level_finding::SWR_FAULT_X10)
}

fn below_alc_limit(reading: MeterReadings) -> bool {
    reading
        .alc
        .is_some_and(|alc| alc < level_monitor::ALC_LIMIT_PCT)
}

/// The ALC is above its limit and lower than in the reading before it in the same transmission. That
/// one, above the limit too, has lowered the level or waited for the ALC itself.
fn alc_falls(reading: MeterReadings, before: Option<MeterReadings>) -> bool {
    let before = before.and_then(|b| b.alc);
    matches!((before, reading.alc), (Some(before), Some(alc))
        if alc > level_monitor::ALC_LIMIT_PCT && before - alc > level_monitor::ALC_STEADY_PCT)
}

/// How far the level goes down by a reading in a transmission; 0 where nothing is too high. An ALC
/// that falls does not say yet how far it is too high.
fn steps_down(reading: MeterReadings, alc_falls: bool, power: Option<i64>) -> i64 {
    let above = reading.alc.unwrap_or(0) - level_monitor::ALC_LIMIT_PCT;
    if above > 0 && !alc_falls {
        return (above + level_monitor::ALC_PCT_PER_DB - 1) / level_monitor::ALC_PCT_PER_DB;
    }
    let is_over = matches!((reading.po_pct, power), (Some(po), Some(power)) if po > power);
    i64::from(is_over)
}

impl Levels {
    pub(crate) fn new(settings: &RadioControllerSettings) -> Self {
        Levels {
            remember_tune_level: settings.remember_tune_level,
            audio_drives: settings.kept_audio_drives.clone(),
            common_audio_drive: settings.kept_common_audio_drive,
            tune_levels: if settings.remember_tune_level {
                settings.kept_tune_levels.clone()
            } else {
                Vec::new()
            },
            entered_powers: settings.kept_tx_powers.clone(),
            keyed: None,
            finding: false,
            result: None,
            meters: None,
            meter_read_failed: false,
            swr_fault: false,
            po_low: false,
            rows: [0; 2],
            ceilings: Vec::new(),
            raised: None,
            tone: None,
            transmission: None,
            transmissions: 0,
            to_keep: ToKeep::default(),
        }
    }

    /// The settings have changed. rememberTuneLevel that comes on has the entries kept as they are
    /// now.
    pub(crate) fn remember(&mut self, tune_level: bool) {
        if tune_level && !self.remember_tune_level {
            self.to_keep.tune_levels = true;
        }
        self.remember_tune_level = tune_level;
    }

    /// What the settings are asked to keep since the last call.
    pub(crate) fn changes_to_keep(&mut self) -> Vec<SettingChange> {
        let keep = std::mem::take(&mut self.to_keep);
        let mut changes = Vec::new();
        if keep.audio_drives {
            changes.push(SettingChange::KeptAudioDrives(self.audio_drives.clone()));
        }
        if keep.tune_levels && self.remember_tune_level {
            changes.push(SettingChange::KeptTuneLevels(self.tune_levels.clone()));
        }
        if keep.tx_powers {
            changes.push(SettingChange::KeptTxPowers(self.entered_powers.clone()));
        }
        if keep.common {
            changes.push(SettingChange::KeptCommonAudioDrive(self.common_audio_drive));
        }
        changes
    }

    pub(crate) fn level_mode(&self) -> LevelMode {
        if self.meters.is_some_and(|m| m.alc.is_none()) {
            LevelMode::Manual
        } else {
            LevelMode::Automatic
        }
    }

    pub(crate) fn warnings(&self) -> Vec<LevelWarning> {
        let last = |row: i64| row >= level_monitor::CONSECUTIVE_TRANSMISSIONS;
        [
            (LevelWarning::AlcHigh, last(self.rows[0])),
            (LevelWarning::PoLow, self.po_low),
            (
                LevelWarning::PowerNotReached,
                self.result == Some(LevelResult::AlcBeforeTarget),
            ),
            (LevelWarning::SwrHigh, last(self.rows[1])),
            (LevelWarning::SwrFault, self.swr_fault),
        ]
        .into_iter()
        .filter_map(|(warning, applies)| applies.then_some(warning))
        .collect()
    }

    fn entered_power(&self, band: &str) -> Option<i64> {
        let entry = self.entered_powers.iter().find(|e| e.band == band)?;
        Some(entry.power_pct)
    }

    /// Always kept by band; in WSJT-X that is an option, off at its first start.
    /// The output power of the band: the one entered, else the radio's maximum.
    pub(crate) fn power_pct(&self, band: &str) -> i64 {
        self.entered_power(band).unwrap_or(100)
    }

    /// txPowers: an entry for each of these bands, and for each with an entered output power.
    pub(crate) fn tx_powers<'a>(&'a self, bands: impl Iterator<Item = &'a str>) -> Vec<BandPower> {
        let entered = self.entered_powers.iter().map(|e| e.band.as_str());
        let mut powers: Vec<BandPower> = Vec::new();
        for band in bands.chain(entered) {
            if !powers.iter().any(|p| p.band == band) {
                powers.push(BandPower {
                    band: band.to_owned(),
                    power_pct: self.power_pct(band),
                });
            }
        }
        powers
    }

    /// The radio is being keyed for a station on the band: it has the band's output power as it is
    /// now, and gets a change only after the release.
    pub(crate) fn radio_keyed(&mut self, band: Option<&str>) {
        // A new target on the page can precede the actual power change by a whole
        // transmission. Correcting against it now could raise drive at the old power.
        self.keyed = band.map(|band| BandPower {
            band: band.to_owned(),
            power_pct: self.power_pct(band),
        });
        if let Some(keyed) = &self.keyed {
            self.ceilings
                .retain(|c| c.band != keyed.band || c.power_pct == keyed.power_pct);
        }
    }

    /// The output power by which the readings made on the band are judged.
    fn judged_power(&self, band: Option<&str>) -> Option<i64> {
        let band = band?;
        let keyed = self.keyed.as_ref().filter(|k| k.band == band);
        Some(keyed.map_or_else(|| self.power_pct(band), |k| k.power_pct))
    }

    /// The entry of audioDrives of the band.
    fn tx_entry(&self, band: &str) -> Option<&BandLevel> {
        entry(&self.audio_drives, band)
    }

    /// The level that counts for a station on the band, outside a tone.
    pub(crate) fn counting_db(&self, band: Option<&str>) -> i64 {
        band.and_then(|band| self.tx_entry(band))
            .map_or(self.common_audio_drive, |e| e.drive_db)
    }

    pub(crate) fn tone_level(&self) -> Option<i64> {
        self.tone.as_ref().map(|t| t.level_db)
    }

    /// A station's band has become this one: a band without an entry takes commonAudioDrive as its
    /// entry.
    pub(crate) fn band_became(&mut self, band: &str) {
        if self.tx_entry(band).is_none() {
            put(&mut self.audio_drives, band, self.common_audio_drive);
            self.to_keep.audio_drives = true;
        }
    }

    fn set_level(&mut self, band: Option<&str>, drive_db: i64) {
        if self.common_audio_drive != drive_db {
            self.common_audio_drive = drive_db;
            self.to_keep.common = true;
        }
        if let Some(band) = band {
            if self.tx_entry(band).map(|e| e.drive_db) != Some(drive_db) {
                put(&mut self.audio_drives, band, drive_db);
                self.to_keep.audio_drives = true;
            }
        }
    }

    pub(crate) fn set_audio_drive(&mut self, set: &SetAudioDrive) {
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
        }
    }

    pub(crate) fn set_tx_power(&mut self, set: &SetTxPower) {
        if !(1..=100).contains(&set.power_pct)
            || self.entered_power(&set.band) == Some(set.power_pct)
        {
            return;
        }
        match self.entered_powers.iter_mut().find(|e| e.band == set.band) {
            Some(entry) => entry.power_pct = set.power_pct,
            None => self.entered_powers.push(BandPower {
                band: set.band.clone(),
                power_pct: set.power_pct,
            }),
        }
        self.to_keep.tx_powers = true;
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
        let fault = is_swr_fault(reading);
        self.swr_fault |= fault;
        fault
    }

    /// The audio of a transmission of a station on the band starts; gives the number by which its
    /// readings are known.
    pub(crate) fn transmission_begins(&mut self, band: Option<String>) -> u64 {
        self.transmissions += 1;
        self.transmission = Some(Transmission {
            number: self.transmissions,
            level_db: self.counting_db(band.as_deref()),
            band,
            last_good: None,
        });
        self.transmissions
    }

    /// The level the transmission plays at.
    pub(crate) fn transmission_level(&self) -> Option<i64> {
        self.transmission.as_ref().map(|t| t.level_db)
    }

    /// The audio of this transmission plays.
    pub(crate) fn transmits(&self, number: u64) -> bool {
        self.transmission
            .as_ref()
            .is_some_and(|t| t.number == number)
    }

    /// The audio of the transmission has ended. Its last good reading counts for the warnings that
    /// need several transmissions, and may raise the level for the next one.
    pub(crate) fn transmission_ended(&mut self) {
        let Some(transmission) = self.transmission.take() else {
            return;
        };
        let Some(reading) = transmission.last_good else {
            return;
        };
        let conditions = [
            reading
                .alc
                .is_some_and(|alc| alc >= level_monitor::ALC_HIGH_PCT),
            reading
                .swr_times_ten
                .is_some_and(|swr| swr >= level_monitor::SWR_HIGH_X10),
        ];
        for (row, applies) in self.rows.iter_mut().zip(conditions) {
            *row = if applies { row.saturating_add(1) } else { 0 };
        }
        let band = transmission.band.as_deref();
        let Some((band, power)) = band.zip(self.judged_power(band)) else {
            return;
        };
        // Where that reading has raised the level already, it says nothing of the level it is at now;
        // and a level set by the operator meanwhile stays.
        let is_as_read =
            self.raised.is_none() && transmission.level_db == self.counting_db(Some(band));
        if !is_as_read || is_swr_fault(reading) {
            return;
        }
        let is_low = power <= level_monitor::PO_NOT_JUDGED_PCT
            || reading.po_pct.is_some_and(|po| below_target(po, power));
        let room = self.room_up(band, transmission.level_db, reading);
        if is_low && room > 0 {
            self.raise(band, transmission.level_db + STEP_DB);
        }
    }

    /// How far a correction may raise the level of the band after this reading; 0 where the audio
    /// drive cannot go up.
    fn room_up(&self, band: &str, level: i64, reading: MeterReadings) -> i64 {
        if self.level_mode() == LevelMode::Manual || !below_alc_limit(reading) {
            return 0;
        }
        // Do not oscillate between a drive that was just too high and the step below it.
        let ceiling = self.ceilings.iter().find(|c| c.band == band);
        let highest = ceiling.map_or(LEVEL_MAX_DB, |c| LEVEL_MAX_DB.min(c.drive_db - STEP_DB));
        (highest - level).max(0)
    }

    fn raise(&mut self, band: &str, drive_db: i64) {
        self.set_level(Some(band), drive_db);
        self.raised = Some(BandLevel {
            band: band.to_owned(),
            drive_db,
        });
    }

    /// A reading of the transmission with this number. It is a good one while the audio of that
    /// transmission plays; after it, only an SWR fault counts.
    pub(crate) fn transmission_read(&mut self, reading: MeterReadings, number: u64) -> AudioGoes {
        let fault = self.take_meters(reading);
        let Some(transmission) = self.transmission.as_mut().filter(|t| t.number == number) else {
            return if fault {
                AudioGoes::SwrFault
            } else {
                AudioGoes::On
            };
        };
        let falls = alc_falls(reading, transmission.last_good.replace(reading));
        let (band, level) = (transmission.band.clone(), transmission.level_db);
        let raised = self.raised.take();
        self.po_low = false;
        if fault {
            return AudioGoes::SwrFault;
        }
        let band = band.as_deref();
        let Some((band, power)) = band.zip(self.judged_power(band)) else {
            return AudioGoes::On;
        };
        let judged = Some(power).filter(|p| *p > level_monitor::PO_NOT_JUDGED_PCT);

        let down = steps_down(reading, falls, judged) * STEP_DB;
        if down > 0 {
            let lowered = (level - down).max(LEVEL_MIN_DB);
            // In manual the audio drive is the operator's.
            if self.level_mode() == LevelMode::Manual || lowered == level {
                return AudioGoes::On;
            }
            if raised.is_some_and(|r| r.band == band && r.drive_db == level) {
                self.ceilings.retain(|c| c.band != band);
                self.ceilings.push(Ceiling {
                    band: band.to_owned(),
                    drive_db: level,
                    power_pct: power,
                });
            }
            self.set_level(Some(band), lowered);
            self.transmission_follows(lowered);
            return AudioGoes::OnSettling;
        }
        if falls {
            return AudioGoes::OnAlcFalling;
        }

        let much_less = matches!(
            (reading.po_pct, judged),
            (Some(po), Some(power)) if po * 100 < level_monitor::PO_LOW_PCT * power
        );
        if !much_less {
            return AudioGoes::On;
        }
        let up = self
            .room_up(band, level, reading)
            .min(level_monitor::UP_STEP_DB);
        if up == 0 {
            self.po_low = true;
            return AudioGoes::On;
        }
        self.raise(band, level + up);
        self.transmission_follows(level + up);
        AudioGoes::OnSettling
    }

    fn transmission_follows(&mut self, level_db: i64) {
        if let Some(transmission) = &mut self.transmission {
            transmission.level_db = level_db;
        }
    }

    /// A reading of the tone that plays, or of one that has just ended.
    pub(crate) fn tone_read(&mut self, reading: MeterReadings) -> AudioGoes {
        let fault = self.take_meters(reading);
        match &self.tone {
            Some(tone) if tone.of_finding => self.finding_read(reading, fault),
            _ if fault => AudioGoes::SwrFault,
            Some(_) => self.tune_read(reading),
            None => AudioGoes::On,
        }
    }

    fn tune_read(&mut self, reading: MeterReadings) -> AudioGoes {
        let Some((tone, up_to)) = self.tone.as_mut().and_then(|t| t.up_to_db.map(|u| (t, u)))
        else {
            return AudioGoes::On;
        };
        // Missing SWR gives no evidence that a stronger tone is safe.
        if reading.swr_times_ten.is_none() {
            return AudioGoes::OnSettling;
        }
        if tone.level_db < up_to {
            tone.level_db = (tone.level_db + STEP_DB).min(up_to);
            return AudioGoes::OnSettling;
        }
        tone.up_to_db = None;
        self.swr_fault = false;
        AudioGoes::On
    }

    fn finding_read(&mut self, reading: MeterReadings, fault: bool) -> AudioGoes {
        let Some(tone) = &mut self.tone else {
            return AudioGoes::On;
        };
        let ends = if fault {
            AudioGoes::SwrFault
        } else {
            AudioGoes::Ends(TransmitterRefusal::FindingEnded)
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
        let power = self.judged_power(band.as_deref()).unwrap_or(100);
        let is_judged = power > level_monitor::PO_NOT_JUDGED_PCT;
        let judged_po = reading.po_pct.filter(|_| is_judged);
        let over = judged_po.is_some_and(|po| po > power);
        let target = judged_po.is_some_and(|po| !below_target(po, power));
        let step_below = (level - STEP_DB).max(LEVEL_MIN_DB);
        let (found, result) = if alc > level_monitor::ALC_LIMIT_PCT {
            let result = if is_judged {
                LevelResult::AlcBeforeTarget
            } else {
                LevelResult::LevelSet
            };
            (step_below, result)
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
            return AudioGoes::OnSettling;
        };
        self.ceilings.retain(|c| Some(&c.band) != band.as_ref());
        self.raised = None;
        self.set_level(band.as_deref(), found);
        self.finding_ends(result);
        ends
    }

    /// A reading of a tone failed.
    pub(crate) fn tone_read_failed(&mut self) -> AudioGoes {
        match &self.tone {
            Some(tone) if tone.of_finding => {
                self.finding_ends(LevelResult::MetersNotRead);
                AudioGoes::Ends(TransmitterRefusal::FindingEnded)
            }
            Some(_) if self.swr_fault => AudioGoes::Ends(TransmitterRefusal::SwrFaultLasts),
            _ => AudioGoes::On,
        }
    }

    /// The tone goes up to its level under an SWR fault.
    pub(crate) fn tone_steps_up(&self) -> bool {
        self.tone
            .as_ref()
            .is_some_and(|t| t.of_finding || t.up_to_db.is_some())
    }
}

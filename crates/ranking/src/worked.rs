//! The worked set: what the shack log's records say has been worked and confirmed
//! ('CL-010-13').

use std::collections::{HashMap, HashSet};

use crate::callsign::prefix_key;
use crate::country::CountryIndex;
use crate::settings::{
    Continent, OperatingMode, WindowKind, WorkedBeforeBasis, WorkedBeforeScope, WorkedSince,
};
use crate::shack_log::ShackLogRecord;
use crate::types::WorkedBeforeResult;

const MS_PER_DAY: i64 = 86_400_000;

/// Whether a key is worked, and whether confirmed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Standing {
    pub worked: bool,
    pub confirmed: bool,
}

impl Standing {
    /// Counts a record.
    fn count(&mut self, confirmed: bool) {
        self.worked = true;
        self.confirmed |= confirmed;
    }
}

/// A key of a WorkedBeforeThing.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Callsign(String),
    Grid(String),
    Dxcc(String),
    CqZone(u32),
    ItuZone(u32),
    Continent(Continent),
    Prefix(String),
}

/// The worked set of a window. A text that many records share stands once, under its number, so that
/// a log of tens of thousands of records is taken without holding the station up ('FR-034').
#[derive(Debug, Default)]
pub(crate) struct WorkedSet {
    keys: HashMap<Key, usize>,
    /// The number of each band that a record has, and of each of its ADIF modes there.
    bands: HashMap<String, BandNumbers>,
    /// The numbers given to bands and to modes on a band.
    scopes: usize,
    /// Of each key, by its number.
    ever: Vec<Standing>,
    /// Of a key and a band, or a mode on a band, by their numbers.
    scoped: HashMap<(usize, usize), Standing>,
    gridless: HashSet<String>,
    states: HashMap<String, String>,
}

#[derive(Debug)]
struct BandNumbers {
    band: usize,
    modes: HashMap<String, usize>,
}

impl WorkedSet {
    /// The worked set of the records in the window, `period_start_ms` the moment evaluated.
    pub(crate) fn new(
        records: &[ShackLogRecord],
        country: &CountryIndex,
        window: Option<&WorkedSince>,
        period_start_ms: i64,
    ) -> Self {
        let mut set = Self::default();
        let today = date_of_ms(period_start_ms);
        // Of each callsign, the date and confirmation of the record its state comes from; of
        // the same date and confirmation the later in the shack log wins.
        let mut latest_state: HashMap<String, (String, bool)> = HashMap::new();
        for record in records {
            let call = record.call.trim().to_ascii_uppercase();
            let confirmed = is_confirmed(record);
            if let Some(state) = record.state.as_deref().filter(|s| !s.trim().is_empty()) {
                let date = record.qso_date.trim().to_string();
                let newer = latest_state
                    .get(&call)
                    .map_or(true, |(d, c)| (&date, confirmed) >= (d, *c));
                if newer {
                    latest_state.insert(call.clone(), (date, confirmed));
                    set.states
                        .insert(call.clone(), state.trim().to_ascii_uppercase());
                }
            }
            if !in_window(record, window, &today) {
                continue;
            }
            let band = record
                .band
                .as_deref()
                .map(|b| b.trim().to_ascii_lowercase());
            let mode = record_mode(record);
            let grid = record
                .gridsquare
                .as_deref()
                .map(str::trim)
                .filter(|g| g.len() >= 4)
                .map(|g| g[..4].to_ascii_uppercase());
            if grid.is_none() {
                set.gridless.insert(call.clone());
            }
            let scopes = band.map(|band| set.scope_numbers(&band, &mode));
            set.count(Key::Callsign(call.clone()), scopes, confirmed);
            if let Some(grid) = grid {
                set.count(Key::Grid(grid), scopes, confirmed);
            }
            if let Some(entity) = country.entity_of(&call) {
                set.count(Key::Dxcc(entity.name), scopes, confirmed);
                set.count(Key::Continent(entity.continent), scopes, confirmed);
                set.count(Key::CqZone(entity.cq_zone), scopes, confirmed);
                set.count(Key::ItuZone(entity.itu_zone), scopes, confirmed);
            }
            if let Some(prefix) = prefix_key(&call) {
                set.count(Key::Prefix(prefix), scopes, confirmed);
            }
        }
        set
    }

    /// The numbers of a band and of a mode on it.
    fn scope_numbers(&mut self, band: &str, mode: &str) -> [usize; 2] {
        let next = &mut self.scopes;
        let mut number = || {
            *next += 1;
            *next
        };
        if !self.bands.contains_key(band) {
            let numbers = BandNumbers {
                band: number(),
                modes: HashMap::new(),
            };
            self.bands.insert(band.to_string(), numbers);
        }
        let numbers = self.bands.get_mut(band).expect("the band is there");
        let of_mode = match numbers.modes.get(mode) {
            Some(of_mode) => *of_mode,
            None => {
                let of_mode = number();
                numbers.modes.insert(mode.to_string(), of_mode);
                of_mode
            }
        };
        [numbers.band, of_mode]
    }

    /// Counts a record for one of its keys: ever, and in its scopes where it has a band.
    fn count(&mut self, key: Key, scopes: Option<[usize; 2]>, confirmed: bool) {
        let next = self.ever.len();
        let key = *self.keys.entry(key).or_insert(next);
        if key == next {
            self.ever.push(Standing::default());
        }
        self.ever[key].count(confirmed);
        for scope in scopes.into_iter().flatten() {
            self.scoped
                .entry((key, scope))
                .or_default()
                .count(confirmed);
        }
    }

    /// The standing of a key in the scope with this number; none worked for no number.
    fn scoped(&self, key: &Key, scope: Option<usize>) -> Standing {
        self.keys
            .get(key)
            .zip(scope)
            .and_then(|(key, scope)| self.scoped.get(&(*key, scope)))
            .copied()
            .unwrap_or_default()
    }

    /// The number of a mode on a band.
    fn mode_number(&self, band: &str, mode: OperatingMode) -> Option<usize> {
        self.bands.get(band)?.modes.get(mode_name(mode)).copied()
    }

    /// Whether not WorkedBefore is true for a key in a scope by a basis ('CL-042-01'); false
    /// in a band scope while the band is unknown.
    pub(crate) fn not_worked_before(
        &self,
        key: Key,
        scope: WorkedBeforeScope,
        basis: WorkedBeforeBasis,
        band: Option<&str>,
        mode: OperatingMode,
    ) -> bool {
        let standing = match (scope, band) {
            (WorkedBeforeScope::Ever, _) => {
                let ever = self.keys.get(&key).map(|key| self.ever[*key]);
                ever.unwrap_or_default()
            }
            (WorkedBeforeScope::ThisBand, Some(b)) => {
                self.scoped(&key, self.bands.get(b).map(|numbers| numbers.band))
            }
            (WorkedBeforeScope::BandOperatingMode, Some(b)) => {
                self.scoped(&key, self.mode_number(b, mode))
            }
            (_, None) => return false,
        };
        match basis {
            WorkedBeforeBasis::NotWorked => !standing.worked,
            WorkedBeforeBasis::NotConfirmed => !standing.worked || !standing.confirmed,
        }
    }

    /// The WorkedBeforeResult of a callsign for a band and an OperatingMode.
    pub(crate) fn result(
        &self,
        callsign: &str,
        band: Option<&str>,
        mode: OperatingMode,
    ) -> WorkedBeforeResult {
        let key = Key::Callsign(callsign.to_ascii_uppercase());
        if !self.keys.contains_key(&key) {
            return WorkedBeforeResult::NotWorked;
        }
        let here = band.and_then(|band| self.mode_number(band, mode));
        if self.scoped(&key, here).worked {
            WorkedBeforeResult::WorkedThisBandAndOperatingMode
        } else {
            WorkedBeforeResult::WorkedOtherBandOrOperatingMode
        }
    }

    /// A record with the callsign has no grid locator.
    pub(crate) fn has_gridless(&self, callsign: &str) -> bool {
        self.gridless.contains(callsign)
    }

    /// The US state of the callsign's latest record that names one, from every record.
    pub(crate) fn state(&self, callsign: &str) -> Option<&str> {
        self.states.get(callsign).map(String::as_str)
    }
}

/// The ADIF mode of a record ('CL-010-04'): its submode in capitals when its mode is MFSK and
/// it has a submode, else its mode in capitals.
pub(crate) fn record_mode(record: &ShackLogRecord) -> String {
    let mode = record.mode.trim().to_ascii_uppercase();
    match record.submode.as_deref().map(str::trim) {
        Some(submode) if mode == "MFSK" && !submode.is_empty() => submode.to_ascii_uppercase(),
        _ => mode,
    }
}

/// The ADIF mode of an OperatingMode.
pub(crate) fn mode_name(mode: OperatingMode) -> &'static str {
    match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    }
}

/// A record is confirmed with Y or V in one of its three QSL fields.
fn is_confirmed(record: &ShackLogRecord) -> bool {
    [
        &record.lotw_qsl_rcvd,
        &record.qsl_rcvd,
        &record.eqsl_qsl_rcvd,
    ]
    .into_iter()
    .flatten()
    .any(|v| matches!(v.trim().to_ascii_uppercase().as_str(), "Y" | "V"))
}

fn in_window(record: &ShackLogRecord, window: Option<&WorkedSince>, today: &str) -> bool {
    let Some(window) = window else {
        return true;
    };
    let date = record.qso_date.trim();
    match window.kind {
        WindowKind::All => true,
        WindowKind::Today => date == today,
        WindowKind::FromTo => {
            let first = window.first_date.as_deref().map(compact_date);
            let last = window.last_date.as_deref().map(compact_date);
            first.map_or(true, |f| date >= f.as_str()) && last.map_or(true, |l| date <= l.as_str())
        }
    }
}

/// YYYY-MM-DD as YYYYMMDD.
fn compact_date(date: &str) -> String {
    date.trim().chars().filter(char::is_ascii_digit).collect()
}

/// The UTC date of a moment in ms, as YYYYMMDD.
pub(crate) fn date_of_ms(ms: i64) -> String {
    let (y, m, d) = civil_from_days(ms.div_euclid(MS_PER_DAY));
    format!("{y:04}{m:02}{d:02}")
}

/// The start of a record ('qso_date' and 'time_on') in ms of UTC; none when unreadable.
pub(crate) fn record_start_ms(record: &ShackLogRecord) -> Option<i64> {
    adif_moment_ms(&record.qso_date, &record.time_on)
}

/// The end of a record ('qso_date_off' and 'time_off') in ms of UTC, its start where it lacks one
/// ('CL-124-02').
pub(crate) fn record_end_ms(record: &ShackLogRecord) -> Option<i64> {
    let (date, time) = (record.qso_date_off.as_deref(), record.time_off.as_deref());
    date.zip(time)
        .and_then(|(date, time)| adif_moment_ms(date, time))
        .or_else(|| record_start_ms(record))
}

/// An ADIF date and time in ms of UTC; none when unreadable.
fn adif_moment_ms(date: &str, time: &str) -> Option<i64> {
    let (date, time) = (date.trim(), time.trim());
    if date.len() != 8 || !date.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !(time.len() == 4 || time.len() == 6) || !time.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num = |s: &str| s.parse::<i64>().ok();
    let days = days_from_civil(num(&date[..4])?, num(&date[4..6])?, num(&date[6..8])?);
    let secs = num(&time[..2])? * 3600
        + num(&time[2..4])? * 60
        + if time.len() == 6 {
            num(&time[4..6])?
        } else {
            0
        };
    Some(days * MS_PER_DAY + secs * 1000)
}

/// A moment written YYYY-MM-DDTHH:MM:SSZ in ms of UTC.
pub(crate) fn moment_ms(text: &str) -> Option<i64> {
    let digits = compact_date(text);
    if digits.len() < 14 {
        return None;
    }
    let num = |s: &str| s.parse::<i64>().ok();
    let days = days_from_civil(num(&digits[..4])?, num(&digits[4..6])?, num(&digits[6..8])?);
    let secs = num(&digits[8..10])? * 3600 + num(&digits[10..12])? * 60 + num(&digits[12..14])?;
    Some(days * MS_PER_DAY + secs * 1000)
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a count of days since 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
pub(crate) mod tests;

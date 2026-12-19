//! What ranking forms of the shack log's records and the CountryFile and keeps between its
//! evaluations. The records and the CountryFile themselves are shared, not copied. Each part is
//! formed anew only when something it rests on has changed ('CL-010-13').

use std::collections::HashMap;
use std::sync::Arc;

use crate::contest::Count;
use crate::country::CountryIndex;
use crate::evaluate::{Inputs, Selection};
use crate::settings::{Contest, CountryFile, WindowKind, WorkedSince};
use crate::shack_log::ShackLogRecord;
use crate::worked::{date_of_ms, record_start_ms, WorkedSet};

/// The sets as they are since the latest `renew`.
pub(crate) struct Sets {
    country: CountryIndex,
    log: LogSets,
}

/// What is formed of one state of the records.
struct LogSets {
    records: Arc<Vec<ShackLogRecord>>,
    /// Of each callsign in upper case, the start of its latest QSO.
    latest_start: HashMap<String, i64>,
    /// The worked set of every record of the shack log.
    all: WorkedSet,
    window: Option<(WindowBasis, WorkedSet)>,
    count: Option<(CountBasis, Count)>,
}

/// What the worked set of a window rests on beside the records and the CountryFile.
#[derive(PartialEq)]
struct WindowBasis {
    window: WorkedSince,
    /// The UTC date of the period evaluated, for the window today.
    today: Option<String>,
}

/// What the count of a contest rests on beside the records.
#[derive(PartialEq)]
struct CountBasis {
    contest: Contest,
    selected_at: Option<String>,
    shack_grid: String,
}

impl Sets {
    /// The sets without a record, until the records are taken.
    pub(crate) fn new(country_file: &Arc<CountryFile>) -> Self {
        let country = CountryIndex::new(country_file);
        let log = LogSets::new(Arc::default(), &country);
        Self { country, log }
    }

    /// Takes the CountryFile as it is now.
    pub(crate) fn renew_country(&mut self, country_file: &Arc<CountryFile>) {
        if !self.country.is_of(country_file) {
            *self = Self::new(country_file);
        }
    }

    /// Takes the CountryFile and the records as they are now.
    pub(crate) fn renew_log(
        &mut self,
        country_file: &Arc<CountryFile>,
        records: Arc<Vec<ShackLogRecord>>,
    ) {
        self.renew_country(country_file);
        if !Arc::ptr_eq(&self.log.records, &records) {
            self.log = LogSets::new(records, &self.country);
        }
    }

    /// Takes all an evaluation at the moment `period_start_ms` rests on as it is now.
    pub(crate) fn renew(
        &mut self,
        country_file: &Arc<CountryFile>,
        records: Arc<Vec<ShackLogRecord>>,
        inputs: &Inputs,
        period_start_ms: i64,
    ) {
        self.renew_log(country_file, records);
        let (window, contest) = match &inputs.selection {
            Some(Selection::Strategy(s)) => (s.ranking_keys.worked_since.as_ref(), None),
            Some(Selection::Contest {
                contest,
                selected_at,
            }) => (None, Some((contest, selected_at))),
            None => (None, None),
        };
        self.log
            .renew_window(&self.country, window, period_start_ms);
        match contest {
            Some((contest, selected_at)) => self.log.renew_count(CountBasis {
                contest: contest.clone(),
                selected_at: selected_at.clone(),
                shack_grid: inputs.my_grid.clone(),
            }),
            None => self.log.count = None,
        }
    }

    pub(crate) fn country(&self) -> &CountryIndex {
        &self.country
    }

    /// The worked set of every record of the shack log.
    pub(crate) fn all(&self) -> &WorkedSet {
        &self.log.all
    }

    /// The worked set of the window of the selected strategy; that of every record without one.
    pub(crate) fn window(&self) -> &WorkedSet {
        let log = &self.log;
        log.window.as_ref().map_or(&log.all, |(_, set)| set)
    }

    /// The count of the selected contest; absent without one.
    pub(crate) fn count(&self) -> Option<&Count> {
        self.log.count.as_ref().map(|(_, count)| count)
    }

    /// Whether a QSO with the callsign started at `since_ms` or later, without regard to letter
    /// case.
    pub(crate) fn worked_since(&self, callsign: &str, since_ms: i64) -> bool {
        self.log
            .latest_start
            .get(&callsign.trim().to_ascii_uppercase())
            .is_some_and(|start| *start >= since_ms)
    }
}

impl LogSets {
    fn new(records: Arc<Vec<ShackLogRecord>>, country: &CountryIndex) -> Self {
        Self {
            latest_start: latest_starts(&records),
            // Without a window the moment does not matter.
            all: WorkedSet::new(&records, country, None, 0),
            window: None,
            count: None,
            records,
        }
    }

    fn renew_window(
        &mut self,
        country: &CountryIndex,
        window: Option<&WorkedSince>,
        period_start_ms: i64,
    ) {
        // The window all is the worked set of every record.
        let Some(window) = window.filter(|w| w.kind != WindowKind::All) else {
            self.window = None;
            return;
        };
        let basis = WindowBasis {
            window: window.clone(),
            today: (window.kind == WindowKind::Today).then(|| date_of_ms(period_start_ms)),
        };
        if !matches!(&self.window, Some((kept, _)) if *kept == basis) {
            let set = WorkedSet::new(&self.records, country, Some(window), period_start_ms);
            self.window = Some((basis, set));
        }
    }

    fn renew_count(&mut self, basis: CountBasis) {
        if !matches!(&self.count, Some((kept, _)) if *kept == basis) {
            let count = Count::new(
                &self.records,
                &basis.contest,
                basis.selected_at.as_deref(),
                &basis.shack_grid,
            );
            self.count = Some((basis, count));
        }
    }
}

fn latest_starts(records: &[ShackLogRecord]) -> HashMap<String, i64> {
    let mut latest = HashMap::new();
    for record in records {
        if let Some(start) = record_start_ms(record) {
            let of_call = latest
                .entry(record.call.trim().to_ascii_uppercase())
                .or_insert(start);
            *of_call = start.max(*of_call);
        }
    }
    latest
}

#[cfg(test)]
mod tests;

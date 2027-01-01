//! What ranking forms of the shack log's records and the CountryFile and keeps between its
//! evaluations. The records and the CountryFile themselves are shared, not copied. Each part is
//! formed anew only when something it rests on has changed ('CL-010-13').

use std::collections::HashMap;
use std::sync::Arc;

use crate::contest::{ContestQSOs, Count};
use crate::country::CountryIndex;
use crate::evaluate::{Inputs, Selection};
use crate::settings::{Contest, CountryFile, WindowKind, WorkedSince};
use crate::shack_log::ShackLogRecord;
use crate::worked::{date_of_ms, in_window, record_end_ms, WorkedSet};

/// The sets as they are since the latest `renew`.
pub(crate) struct Sets {
    country: CountryIndex,
    log: LogSets,
}

/// What is formed of one state of the records.
struct LogSets {
    records: Arc<Vec<ShackLogRecord>>,
    /// Of each callsign in upper case, the latest end of a QSO.
    latest_end: HashMap<String, i64>,
    /// The worked set of every record of the shack log.
    all: WorkedSet,
    window: Option<(WindowBasis, WorkedSet)>,
    /// The count of the contest and the worked set of the QSOs it counts.
    contest: Option<(CountBasis, Count, WorkedSet)>,
}

/// What the worked set of a window rests on beside the records and the CountryFile.
#[derive(PartialEq)]
struct WindowBasis {
    window: WorkedSince,
    /// The UTC date of the period evaluated, for the window today.
    today: Option<String>,
}

/// What the sets of a contest rest on beside the records and the CountryFile.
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
            Selection::Strategy(s) => (s.ranking_keys.worked_since.as_ref(), None),
            Selection::Contest {
                contest,
                selected_at,
            } => (None, Some((contest, selected_at))),
        };
        self.log
            .renew_window(&self.country, window, period_start_ms);
        match contest {
            Some((contest, selected_at)) => {
                let basis = CountBasis {
                    contest: contest.clone(),
                    selected_at: selected_at.clone(),
                    shack_grid: inputs.my_grid.clone(),
                };
                self.log.renew_contest(&self.country, basis);
            }
            None => self.log.contest = None,
        }
    }

    pub(crate) fn country(&self) -> &CountryIndex {
        &self.country
    }

    /// The worked set of every record of the shack log.
    pub(crate) fn all(&self) -> &WorkedSet {
        &self.log.all
    }

    /// The worked set of what counts for the selection ('CL-010-13'): of the window of the strategy,
    /// or of the QSOs the contest counts.
    pub(crate) fn of_selection(&self) -> &WorkedSet {
        let log = &self.log;
        let of_contest = log.contest.as_ref().map(|(_, _, set)| set);
        of_contest
            .or_else(|| log.window.as_ref().map(|(_, set)| set))
            .unwrap_or(&log.all)
    }

    /// The count of the selected contest; absent without one.
    pub(crate) fn count(&self) -> Option<&Count> {
        self.log.contest.as_ref().map(|(_, count, _)| count)
    }

    /// Whether a QSO with the callsign ended at `since_ms` or later, without regard to letter case
    /// ('CL-124-03').
    pub(crate) fn worked_since(&self, callsign: &str, since_ms: i64) -> bool {
        self.log
            .latest_end
            .get(&callsign.trim().to_ascii_uppercase())
            .is_some_and(|end| *end >= since_ms)
    }
}

impl LogSets {
    fn new(records: Arc<Vec<ShackLogRecord>>, country: &CountryIndex) -> Self {
        Self {
            latest_end: latest_ends(&records),
            all: WorkedSet::new(&records, country, |_| true),
            window: None,
            contest: None,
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
            let today = date_of_ms(period_start_ms);
            let set = WorkedSet::new(&self.records, country, |r| in_window(r, window, &today));
            self.window = Some((basis, set));
        }
    }

    fn renew_contest(&mut self, country: &CountryIndex, basis: CountBasis) {
        if !matches!(&self.contest, Some((kept, ..)) if *kept == basis) {
            let selected_at = basis.selected_at.as_deref();
            let count = Count::new(
                &self.records,
                &basis.contest,
                selected_at,
                &basis.shack_grid,
            );
            let of_contest = ContestQSOs::new(&basis.contest, selected_at);
            let set = WorkedSet::new(&self.records, country, |r| of_contest.of(r).is_some());
            self.contest = Some((basis, count, set));
        }
    }
}

fn latest_ends(records: &[ShackLogRecord]) -> HashMap<String, i64> {
    let mut latest = HashMap::new();
    for record in records {
        if let Some(end) = record_end_ms(record) {
            let of_call = latest
                .entry(record.call.trim().to_ascii_uppercase())
                .or_insert(end);
            *of_call = end.max(*of_call);
        }
    }
    latest
}

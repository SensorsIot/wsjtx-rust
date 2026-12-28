//! The callsign logs of the shack ('CL-010-37'): what the shack log holds of each file, their read
//! at the shack's start ('CL-010-23') and the taking over of the log file without a callsign
//! ('CL-010-38').

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use wsjt_rust_ranking::shack_log::ShackLogRecord;

use crate::dates;
use crate::kept::{self, Kept};
use crate::limits::log_limits::{
    FILE_WAIT_SECONDS, LOTW_FIRST_PART_QSOS_MAX, LOTW_NOT_SIGNED_SHOWN_MAX, LOTW_PART_QSOS_MAX,
};
use crate::seams::{PassedTimeMs, ShackLogFile, StoreError, StoreSeam};

/// FILE_WAIT_SECONDS in ms.
pub(crate) const FILE_WAIT_MS: i64 = FILE_WAIT_SECONDS * 1000;
/// The most characters of CallsignLog::callsign.
const CALLSIGN_CHARACTERS_MAX: usize = 32;

/// The callsign `text` is, in capitals; absent where it is not of the form of
/// CallsignLog::callsign.
pub(crate) fn callsign_of(text: &str) -> Option<String> {
    let of_a_callsign = |c: char| c.is_ascii_alphanumeric() || c == '/';
    let is_callsign =
        (1..=CALLSIGN_CHARACTERS_MAX).contains(&text.len()) && text.chars().all(of_a_callsign);
    is_callsign.then(|| text.to_ascii_uppercase())
}

/// The 'station_callsign' of a record; absent where it has none or an empty one.
pub(crate) fn station_callsign(record: &ShackLogRecord) -> Option<&str> {
    record.station_callsign.as_deref().filter(|c| !c.is_empty())
}

/// Whether a record is sent to LoTW: 'lotw_qsl_sent' Y, or 'lotw_qsl_rcvd' Y or V, by which LoTW
/// has confirmed it, each in either case ('CL-010-33').
pub(crate) fn is_sent(record: &ShackLogRecord) -> bool {
    let received = record.lotw_qsl_rcvd.as_deref().unwrap_or_default();
    record.lotw_qsl_sent.eq_ignore_ascii_case("Y")
        || ["Y", "V"].iter().any(|v| received.eq_ignore_ascii_case(v))
}

/// What stands in the runDirectory of a callsign log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// No file, and no write has succeeded: the write that does creates it.
    NoFile,
    Present,
    /// A file of the earlier form of this number: the write that succeeds keeps its copy
    /// ('CL-010-39').
    EarlierForm(i64),
}

/// WsjtRustShackLog::CallsignLog, but for its callsign.
#[derive(Debug)]
pub(crate) struct CallsignLog {
    /// What its file holds, with the selections and the contest serial a write error kept out of
    /// it.
    kept: Kept,
    not_sent: usize,
    /// Its records not yet sent with the mark not signed: their number, and the places of the first
    /// LOTW_NOT_SIGNED_SHOWN_MAX of them, the latest start first.
    not_signed: (usize, Vec<usize>),
    standing: Standing,
}

impl CallsignLog {
    fn new(kept: Kept, standing: Standing) -> Self {
        let mut log = CallsignLog {
            kept: Kept::default(),
            not_sent: 0,
            not_signed: (0, Vec::new()),
            standing,
        };
        log.keep(kept);
        log
    }

    /// The log of a callsign without a file.
    pub(crate) fn without_file() -> Self {
        CallsignLog::new(Kept::default(), Standing::NoFile)
    }

    pub(crate) fn kept(&self) -> &Kept {
        &self.kept
    }

    pub(crate) fn keep(&mut self, kept: Kept) {
        self.kept = kept;
        let [unmarked, mut marked] = self.places_not_sent();
        self.not_sent = unmarked.len() + marked.len();
        let count = marked.len();
        marked.truncate(LOTW_NOT_SIGNED_SHOWN_MAX);
        self.not_signed = (count, marked);
    }

    /// The places of its records not yet sent, first of those without the mark not signed, then of
    /// those with it, each the latest start first and those of the same start in its order.
    fn places_not_sent(&self) -> [Vec<usize>; 2] {
        let records = &self.kept.records;
        let not_sent = (0..records.len()).filter(|at| !is_sent(&records[*at]));
        let (mut marked, mut unmarked): (Vec<usize>, Vec<usize>) = not_sent.partition(|at| {
            self.kept
                .not_signed
                .contains(&records[*at].app_wsjtrust_contact_id)
        });
        for places in [&mut unmarked, &mut marked] {
            places.sort_by_cached_key(|at| {
                Reverse(dates::moment_ms(
                    &records[*at].qso_date,
                    &records[*at].time_on,
                ))
            });
        }
        [unmarked, marked]
    }

    /// The parts of an upload to LoTW that begins now, each the places of its records. Those with
    /// the mark not signed come last, in parts of their own, and the latest QSO first: neither a
    /// QSO TQSL cannot sign nor a large old log holds back a new QSO.
    pub(crate) fn upload_parts(&self) -> VecDeque<Vec<usize>> {
        let mut parts = VecDeque::new();
        for places in self.places_not_sent() {
            let mut left = &places[..];
            while !left.is_empty() {
                let most = if parts.is_empty() {
                    LOTW_FIRST_PART_QSOS_MAX
                } else {
                    LOTW_PART_QSOS_MAX
                };
                let (part, after) = left.split_at(most.min(left.len()));
                parts.push_back(part.to_vec());
                left = after;
            }
        }
        parts
    }

    /// The number of its records not yet sent to LoTW.
    pub(crate) fn not_sent(&self) -> usize {
        self.not_sent
    }

    /// The number of its records not yet sent to LoTW that have the mark not signed.
    pub(crate) fn not_signed(&self) -> usize {
        self.not_signed.0
    }

    /// Of these the first LOTW_NOT_SIGNED_SHOWN_MAX, the latest start first.
    pub(crate) fn not_signed_shown(&self) -> impl Iterator<Item = &ShackLogRecord> {
        self.not_signed.1.iter().map(|at| &self.kept.records[*at])
    }

    pub(crate) fn has_file(&self) -> bool {
        self.standing != Standing::NoFile
    }

    /// Makes `content` the whole content of its file, that of `callsign`.
    pub(crate) fn write(
        &mut self,
        store: &mut dyn StoreSeam,
        callsign: &str,
        content: &[u8],
    ) -> Result<(), StoreError> {
        let file = ShackLogFile::OfCallsign(callsign.to_owned());
        match self.standing {
            Standing::NoFile => store.create(&file, content)?,
            Standing::Present => store.replace(&file, content)?,
            Standing::EarlierForm(form) => store.replace_with_copy(&file, content, form)?,
        }
        self.standing = Standing::Present;
        Ok(())
    }
}

/// The wait for a file another program has locked, from its first StoreError::Locked on.
#[derive(Debug, Default)]
pub(crate) struct FileWait {
    since: Option<PassedTimeMs>,
}

impl FileWait {
    /// The end of a call of the store at `now`: `answer`, but nothing while it waits for a locked
    /// file. The next call waits anew.
    pub(crate) fn end<T>(
        &mut self,
        answer: Result<T, StoreError>,
        now: PassedTimeMs,
    ) -> Option<Result<T, StoreError>> {
        if matches!(answer, Err(StoreError::Locked)) {
            let since = *self.since.get_or_insert(now);
            if now.0.saturating_sub(since.0) < FILE_WAIT_MS {
                return None;
            }
        }
        self.since = None;
        Some(answer)
    }
}

/// The callsign logs of a run, as its start leaves them.
#[derive(Debug, Default)]
pub(crate) struct CallsignLogs {
    /// By callsign, the present one among them also without a file.
    pub(crate) logs: BTreeMap<String, CallsignLog>,
    /// The files that could not be used, by the callsign of their name.
    pub(crate) unreadable: BTreeMap<String, PathBuf>,
}

/// The read of the log files at the shack's start and the taking over of the one without a
/// callsign, as far as it has come.
pub(crate) struct Start {
    /// The callsign of the present callsign log.
    present: Option<String>,
    logs: CallsignLogs,
    step: Step,
}

/// What the start does next.
enum Step {
    List,
    /// The callsigns whose files are still to be read.
    Read(VecDeque<String>),
    ReadWithoutCallsign,
    /// Writes the callsign logs left that took records over, then keeps the file aside. In this
    /// order a run that ends in between loses no record, and the next start finds those already
    /// taken by their 'app_wsjtrust_contact_id'.
    Write {
        left: BTreeSet<String>,
        waiting: Option<Vec<u8>>,
    },
    /// Keeps the file without a callsign aside, the file of the waiting records in its place.
    KeepAside {
        waiting: Option<Vec<u8>>,
    },
    End,
}

impl Start {
    pub(crate) fn new(present: Option<String>) -> Self {
        Start {
            present,
            logs: CallsignLogs::default(),
            step: Step::List,
        }
    }

    /// Goes on as far as the store lets it: absent while it waits for a locked file, then the
    /// callsign logs, or the file for which the start ends with a read error.
    pub(crate) fn go_on(
        &mut self,
        store: &mut dyn StoreSeam,
        wait: &mut FileWait,
        now: PassedTimeMs,
    ) -> Option<Result<CallsignLogs, ShackLogFile>> {
        loop {
            let next = match &mut self.step {
                Step::List => match (store.callsigns(), &self.present) {
                    (Ok(found), present) => {
                        let all: BTreeSet<String> =
                            found.into_iter().chain(present.clone()).collect();
                        Step::Read(all.into_iter().collect())
                    }
                    (Err(_), Some(present)) => {
                        return Some(Err(ShackLogFile::OfCallsign(present.clone())));
                    }
                    (Err(_), None) => Step::End,
                },
                Step::Read(left) => match left.front().cloned() {
                    Some(callsign) => {
                        let file = ShackLogFile::OfCallsign(callsign.clone());
                        let read = wait.end(store.read(&file), now)?;
                        left.pop_front();
                        let is_present = self.present.as_ref() == Some(&callsign);
                        let log = match read {
                            Ok(Some(bytes)) => log_in(&bytes, &callsign),
                            Ok(None) if is_present => Some(CallsignLog::without_file()),
                            // It went between the list and its read.
                            Ok(None) => continue,
                            Err(_) => None,
                        };
                        match log {
                            Some(log) => {
                                self.logs.logs.insert(callsign, log);
                            }
                            None if is_present => return Some(Err(file)),
                            None => {
                                self.logs.unreadable.insert(callsign, store.path(&file));
                            }
                        }
                        continue;
                    }
                    None if self.present.is_some() => Step::ReadWithoutCallsign,
                    None => Step::End,
                },
                Step::ReadWithoutCallsign => {
                    let file = ShackLogFile::WithoutCallsign;
                    let read = wait.end(store.read(&file), now)?;
                    let next = match read {
                        Ok(Some(bytes)) => kept::parse(&bytes).and_then(|r| self.divide(r.kept)),
                        Ok(None) => Some(Step::End),
                        Err(_) => None,
                    };
                    match next {
                        Some(next) => next,
                        None => return Some(Err(file)),
                    }
                }
                Step::Write { left, waiting } => match left.first().cloned() {
                    Some(callsign) => {
                        let log = self.logs.logs.get_mut(&callsign);
                        let log = log.expect("a log that took records over is there");
                        let content = kept::render(&log.kept).into_bytes();
                        if wait
                            .end(log.write(store, &callsign, &content), now)?
                            .is_err()
                        {
                            return Some(Err(ShackLogFile::OfCallsign(callsign)));
                        }
                        left.pop_first();
                        continue;
                    }
                    None => Step::KeepAside {
                        waiting: waiting.take(),
                    },
                },
                Step::KeepAside { waiting } => {
                    let kept_aside = store.keep_aside(waiting.as_deref());
                    if wait.end(kept_aside, now)?.is_err() {
                        return Some(Err(ShackLogFile::WithoutCallsign));
                    }
                    Step::End
                }
                Step::End => return Some(Ok(std::mem::take(&mut self.logs))),
            };
            self.step = next;
        }
    }

    /// Takes what the file without a callsign holds into the callsign logs, not yet written, and
    /// gives the next step; absent where a record of it names what is no callsign.
    fn divide(&mut self, file: Kept) -> Option<Step> {
        let present = self.present.clone()?;
        let CallsignLogs { logs, unreadable } = &mut self.logs;
        let has_only_records = file.selections.is_empty() && file.next_contest_serial.is_none();
        let records = file.records.len();
        let mut changed = BTreeSet::new();
        let mut waiting = Vec::new();
        let mut added: HashMap<String, Vec<ShackLogRecord>> = HashMap::new();
        let mut ids: HashMap<String, HashSet<String>> = HashMap::new();
        for mut record in file.records {
            let callsign = match station_callsign(&record) {
                Some(named) => callsign_of(named)?,
                None => {
                    record.station_callsign = Some(present.clone());
                    present.clone()
                }
            };
            if unreadable.contains_key(&callsign) {
                waiting.push(record);
                continue;
            }
            let ids = ids.entry(callsign.clone()).or_insert_with(|| {
                let records = logs.get(&callsign).map(|log| &log.kept.records);
                records.into_iter().flatten().map(id_of).collect()
            });
            if ids.insert(id_of(&record)) {
                added.entry(callsign).or_default().push(record);
            }
        }
        // Nothing to take: the file stays, so that no start keeps one more copy of it aside.
        if has_only_records && !waiting.is_empty() && waiting.len() == records {
            return Some(Step::End);
        }
        for (callsign, records) in added {
            let log = logs
                .entry(callsign.clone())
                .or_insert_with(CallsignLog::without_file);
            let mut kept = log.kept.clone();
            kept.records.extend(records);
            log.keep(kept);
            changed.insert(callsign);
        }
        let log = logs.get_mut(&present)?;
        for selection in file.selections {
            let of_contest = |s: &kept::ContestSelection| s.contest_id == selection.contest_id;
            if !log.kept.selections.iter().any(of_contest) {
                log.kept.selections.push(selection);
                changed.insert(present.clone());
            }
        }
        if log.kept.next_contest_serial.is_none() && file.next_contest_serial.is_some() {
            log.kept.next_contest_serial = file.next_contest_serial;
            changed.insert(present);
        }
        let waiting = (!waiting.is_empty()).then(|| {
            let kept = Kept {
                records: waiting,
                ..Kept::default()
            };
            kept::render(&kept).into_bytes()
        });
        Some(Step::Write {
            left: changed,
            waiting,
        })
    }
}

/// An 'app_wsjtrust_contact_id' as it is compared.
fn id_of(record: &ShackLogRecord) -> String {
    record.app_wsjtrust_contact_id.to_ascii_lowercase()
}

/// The log of `callsign` that the bytes of its file hold; absent where they are not as the shack
/// log keeps it.
fn log_in(bytes: &[u8], callsign: &str) -> Option<CallsignLog> {
    let read = kept::parse(bytes)?;
    let names_it = |record: &ShackLogRecord| {
        station_callsign(record).is_some_and(|c| c.eq_ignore_ascii_case(callsign))
    };
    let standing = read
        .earlier_form
        .map_or(Standing::Present, Standing::EarlierForm);
    let all_name_it = read.kept.records.iter().all(names_it);
    all_name_it.then(|| CallsignLog::new(read.kept, standing))
}

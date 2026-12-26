//! The steps of the start: what each reads and writes, its wait for a locked file, and what an end
//! in between leaves for the next start.

use std::io;

use super::*;
use crate::kept::ContestSelection;
use crate::record::tests::record;

/// The log files in memory, with the call that is refused.
#[derive(Default)]
struct Store {
    files: BTreeMap<ShackLogFile, Vec<u8>>,
    aside: Vec<Vec<u8>>,
    /// The calls made, but for `path`.
    calls: Vec<String>,
    /// The call that is answered with an error, Locked where the flag says so.
    refused: Option<(String, bool)>,
}

impl Store {
    fn call(&mut self, name: &str, file: &ShackLogFile) -> Result<(), StoreError> {
        let call = format!("{name} {}", name_of(file));
        let answer = match &self.refused {
            Some((refused, true)) if *refused == call => Err(StoreError::Locked),
            Some((refused, false)) if *refused == call => {
                Err(StoreError::Failed(io::Error::other("refused")))
            }
            _ => Ok(()),
        };
        self.calls.push(call);
        answer
    }

    fn put(&mut self, file: ShackLogFile, kept: &Kept) {
        self.files.insert(file, kept::render(kept).into_bytes());
    }

    fn kept(&self, file: &ShackLogFile) -> Kept {
        kept::parse(&self.files[file]).unwrap().kept
    }

    /// The writes and the keeping aside made.
    fn writes(&self) -> Vec<&str> {
        let calls = self.calls.iter().map(String::as_str);
        calls.filter(|c| !c.starts_with("read")).collect()
    }
}

fn name_of(file: &ShackLogFile) -> &str {
    match file {
        ShackLogFile::OfCallsign(callsign) => callsign,
        ShackLogFile::WithoutCallsign => "-",
    }
}

impl StoreSeam for Store {
    fn path(&self, file: &ShackLogFile) -> PathBuf {
        PathBuf::from(name_of(file))
    }
    fn callsigns(&mut self) -> Result<Vec<String>, StoreError> {
        self.call("list", &ShackLogFile::WithoutCallsign)?;
        self.calls.pop();
        let of = |file: &ShackLogFile| match file {
            ShackLogFile::OfCallsign(callsign) => Some(callsign.clone()),
            ShackLogFile::WithoutCallsign => None,
        };
        Ok(self.files.keys().filter_map(of).collect())
    }
    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError> {
        self.call("read", file)?;
        Ok(self.files.get(file).cloned())
    }
    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        assert!(!self.files.contains_key(file), "{file:?} stands there");
        self.call("create", file)?;
        self.files.insert(file.clone(), content.to_vec());
        Ok(())
    }
    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.call("replace", file)?;
        self.files.insert(file.clone(), content.to_vec());
        Ok(())
    }
    fn replace_with_copy(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        form: i64,
    ) -> Result<(), StoreError> {
        self.call(&format!("copy-{form}"), file)?;
        self.files.insert(file.clone(), content.to_vec());
        Ok(())
    }
    fn keep_aside(&mut self, waiting: Option<&[u8]>) -> Result<(), StoreError> {
        self.call("aside", &ShackLogFile::WithoutCallsign)?;
        let whole = self.files.remove(&ShackLogFile::WithoutCallsign).unwrap();
        self.aside.push(whole);
        if let Some(waiting) = waiting {
            let file = ShackLogFile::WithoutCallsign;
            self.files.insert(file, waiting.to_vec());
        }
        Ok(())
    }
}

const PRESENT: &str = "W1AW";

fn of(callsign: &str) -> ShackLogFile {
    ShackLogFile::OfCallsign(callsign.into())
}

/// A record of `callsign`; empty: it names none.
fn qso(id: &str, callsign: &str) -> ShackLogRecord {
    let mut record = record("DL1ABC", "20240101", "1200", id);
    record.station_callsign = (!callsign.is_empty()).then(|| callsign.to_owned());
    record
}

fn records(records: &[(&str, &str)]) -> Kept {
    Kept {
        records: records.iter().map(|(id, of)| qso(id, of)).collect(),
        ..Kept::default()
    }
}

fn selection(contest_id: &str, hour: u8) -> ContestSelection {
    ContestSelection {
        contest_id: contest_id.into(),
        logged_contest_id: contest_id.into(),
        selected_at: format!("2024-01-01T{hour:02}:00:00Z"),
    }
}

/// A whole start with the callsign PRESENT.
fn start(store: &mut Store) -> Result<CallsignLogs, ShackLogFile> {
    Start::new(Some(PRESENT.into()))
        .go_on(store, &mut FileWait::default(), PassedTimeMs(0))
        .expect("nothing is locked")
}

/// The ids of the records of a log.
fn ids(kept: &Kept) -> Vec<&str> {
    let records = kept.records.iter();
    records
        .map(|r| r.app_wsjtrust_contact_id.as_str())
        .collect()
}

#[test]
fn a_callsign_has_1_to_32_characters_of_its_form_and_is_in_capitals() {
    assert_eq!(callsign_of("ea8/w1aw").as_deref(), Some("EA8/W1AW"));
    assert!(callsign_of(&"A".repeat(32)).is_some());
    for text in ["", &"A".repeat(33), "W1 AW", "W1AW_P", "W1ÄW", "../W1AW"] {
        assert_eq!(callsign_of(text), None, "{text}");
    }
}

#[test]
fn a_wait_ends_with_the_time_or_another_answer_and_the_next_begins_anew() {
    let locked = || Err::<(), _>(StoreError::Locked);
    let mut wait = FileWait::default();
    assert!(wait.end(locked(), PassedTimeMs(100)).is_none());
    let last = PassedTimeMs(100 + FILE_WAIT_MS);
    assert!(wait.end(locked(), PassedTimeMs(last.0 - 1)).is_none());
    assert!(matches!(wait.end(locked(), last), Some(Err(_))));
    assert!(wait.end(locked(), last).is_none());
    assert!(matches!(wait.end(Ok(()), last), Some(Ok(()))));
    let late = PassedTimeMs(last.0 + FILE_WAIT_MS);
    assert!(wait.end(locked(), late).is_none());
}

#[test]
fn only_a_file_of_another_callsign_may_be_unusable() {
    let newer = kept::render(&Kept::default()).replace("number:1>4", "number:1>5");
    let of_another = kept::render(&records(&[("id-1", "DL1ABC")]));
    for content in ["damaged", &newer, &of_another] {
        let mut store = Store::default();
        store.put(of(PRESENT), &records(&[("id-0", PRESENT)]));
        store.files.insert(of("K1ABC"), content.into());
        let logs = start(&mut store).unwrap();
        assert_eq!(logs.logs.keys().collect::<Vec<_>>(), [PRESENT]);
        assert_eq!(logs.unreadable["K1ABC"], PathBuf::from("K1ABC"));
        assert_eq!(store.writes(), [""; 0]);

        store.files.insert(of(PRESENT), content.into());
        assert_eq!(start(&mut store).unwrap_err(), of(PRESENT));
        assert_eq!(store.files[&of(PRESENT)], content.as_bytes());
    }
}

#[test]
fn a_directory_that_cannot_be_listed_ends_the_start_only_with_a_callsign() {
    let mut store = Store {
        refused: Some(("list -".into(), false)),
        ..Store::default()
    };
    assert_eq!(start(&mut store).unwrap_err(), of(PRESENT));
    let mut without = Start::new(None);
    let ended = without.go_on(&mut store, &mut FileWait::default(), PassedTimeMs(0));
    assert!(ended.unwrap().unwrap().logs.is_empty());
}

#[test]
fn without_a_callsign_the_file_without_one_is_left_unread() {
    let mut store = Store::default();
    store.put(ShackLogFile::WithoutCallsign, &records(&[("id-1", "")]));
    store.put(of("K1ABC"), &records(&[("id-2", "K1ABC")]));
    let mut start = Start::new(None);
    let ended = start.go_on(&mut store, &mut FileWait::default(), PassedTimeMs(0));
    assert_eq!(ended.unwrap().unwrap().logs.len(), 1);
    assert_eq!(store.calls, ["read K1ABC"]);
}

#[test]
fn a_locked_read_waits_and_goes_on_where_it_stood() {
    let mut store = Store::default();
    store.put(of("DL1ABC"), &records(&[("id-1", "DL1ABC")]));
    store.put(of(PRESENT), &records(&[("id-2", PRESENT)]));
    store.refused = Some(("read W1AW".into(), true));
    let (mut start, mut wait) = (Start::new(Some(PRESENT.into())), FileWait::default());
    assert!(start
        .go_on(&mut store, &mut wait, PassedTimeMs(0))
        .is_none());
    store.refused = None;
    let logs = start.go_on(&mut store, &mut wait, PassedTimeMs(1));
    assert_eq!(logs.unwrap().unwrap().logs.len(), 2);
    let calls = ["read DL1ABC", "read W1AW", "read W1AW", "read -"];
    assert_eq!(store.calls, calls);
}

#[test]
fn the_file_without_a_callsign_is_divided_and_kept_aside_as_it_was() {
    let mut store = Store::default();
    store.put(of(PRESENT), &{
        let mut present = records(&[("id-0", PRESENT)]);
        present.selections = vec![selection("ww_digi", 5)];
        present
    });
    let mut old = records(&[
        ("ID-0", PRESENT),
        ("id-1", ""),
        ("id-2", "k1abc"),
        ("id-3", PRESENT),
    ]);
    old.selections = vec![selection("ww_digi", 1), selection("field_day", 2)];
    old.next_contest_serial = Some(17);
    store.put(ShackLogFile::WithoutCallsign, &old);
    let whole = store.files[&ShackLogFile::WithoutCallsign].clone();

    let logs = start(&mut store).unwrap();
    assert_eq!(store.writes(), ["create K1ABC", "replace W1AW", "aside -"]);
    assert_eq!(store.aside, [whole]);
    assert!(!store.files.contains_key(&ShackLogFile::WithoutCallsign));
    let present = store.kept(&of(PRESENT));
    assert_eq!(ids(&present), ["id-0", "id-1", "id-3"]);
    assert_eq!(
        present.records[1].station_callsign.as_deref(),
        Some(PRESENT)
    );
    // The selection the callsign log already has stays; the other one and the serial come over.
    assert_eq!(
        present.selections,
        [selection("ww_digi", 5), selection("field_day", 2)]
    );
    assert_eq!(present.next_contest_serial, Some(17));
    let other = store.kept(&of("K1ABC"));
    assert_eq!(ids(&other), ["id-2"]);
    assert!(other.selections.is_empty() && other.next_contest_serial.is_none());
    assert_eq!(*logs.logs[PRESENT].kept(), present);
    assert_eq!(*logs.logs["K1ABC"].kept(), other);
}

#[test]
fn an_end_at_any_step_of_the_division_loses_and_doubles_no_record() {
    let old = records(&[("id-1", "DL1ABC"), ("id-2", "K1ABC"), ("id-3", PRESENT)]);
    for ends_at in ["create DL1ABC", "create K1ABC", "create W1AW", "aside -"] {
        let mut store = Store::default();
        store.put(ShackLogFile::WithoutCallsign, &old);
        store.refused = Some((ends_at.into(), false));
        assert!(start(&mut store).is_err(), "{ends_at}");
        assert_eq!(store.kept(&ShackLogFile::WithoutCallsign), old, "{ends_at}");
        store.refused = None;
        start(&mut store).unwrap();
        for (callsign, id) in [("DL1ABC", "id-1"), ("K1ABC", "id-2"), (PRESENT, "id-3")] {
            assert_eq!(ids(&store.kept(&of(callsign))), [id], "{ends_at}");
        }
        assert_eq!(store.aside.len(), 1, "{ends_at}");
    }
}

#[test]
fn records_for_an_unusable_file_wait_until_it_can_be_used() {
    let mut store = Store::default();
    store.files.insert(of("K1ABC"), b"damaged".to_vec());
    let old = records(&[("id-1", "K1ABC"), ("id-2", PRESENT)]);
    store.put(ShackLogFile::WithoutCallsign, &old);
    start(&mut store).unwrap();
    assert_eq!(ids(&store.kept(&ShackLogFile::WithoutCallsign)), ["id-1"]);
    assert_eq!(ids(&store.kept(&of(PRESENT))), ["id-2"]);
    assert_eq!(store.aside.len(), 1);

    // With nothing else to take over it stays as it is.
    store.calls.clear();
    start(&mut store).unwrap();
    assert_eq!(store.writes(), [""; 0]);
    assert_eq!(store.files[&of("K1ABC")], b"damaged");

    store.put(of("K1ABC"), &Kept::default());
    start(&mut store).unwrap();
    assert_eq!(ids(&store.kept(&of("K1ABC"))), ["id-1"]);
    assert!(!store.files.contains_key(&ShackLogFile::WithoutCallsign));
    assert_eq!(store.aside.len(), 2);
}

#[test]
fn a_file_without_a_callsign_that_is_not_as_kept_ends_the_start_and_stays() {
    let faulty_callsign = kept::render(&records(&[("id-1", PRESENT), ("id-2", "?")]));
    for content in ["damaged", &faulty_callsign] {
        let mut store = Store::default();
        let file = ShackLogFile::WithoutCallsign;
        store.files.insert(file.clone(), content.into());
        assert_eq!(start(&mut store).unwrap_err(), file);
        assert_eq!(store.writes(), [""; 0]);
        assert_eq!(store.files[&file], content.as_bytes());
    }
}

#[test]
fn a_file_without_a_callsign_that_holds_nothing_is_kept_aside() {
    let mut store = Store::default();
    store.put(ShackLogFile::WithoutCallsign, &Kept::default());
    start(&mut store).unwrap();
    assert_eq!(store.writes(), ["aside -"]);
}

/// A log of the records at these times of a day, those of `marked` with the mark not signed.
fn log_at(times: &[String], marked: &[usize]) -> CallsignLog {
    let at = |(n, time): (usize, &String)| record("DL1ABC", "20240101", time, &format!("id-{n}"));
    let kept = Kept {
        records: times.iter().enumerate().map(at).collect(),
        not_signed: marked.iter().map(|n| format!("id-{n}")).collect(),
        ..Kept::default()
    };
    CallsignLog::new(kept, Standing::Present)
}

#[test]
fn an_upload_takes_the_latest_start_first_and_those_not_signed_after_all_others() {
    let times = ["1200", "1301", "120000", "1300", "1400", "1500"].map(str::to_owned);
    let mut log = log_at(&times, &[1, 4]);
    assert_eq!(log.upload_parts(), [vec![5, 3, 0, 2], vec![4, 1]]);
    assert_eq!((log.not_sent(), log.not_signed()), (6, 2));

    let mut kept = log.kept().clone();
    kept.records[4].lotw_qsl_rcvd = Some("V".into());
    kept.records[5].lotw_qsl_sent = "y".into();
    log.keep(kept);
    assert_eq!(log.upload_parts(), [vec![3, 0, 2], vec![1]]);
    assert_eq!((log.not_sent(), log.not_signed()), (4, 1));
}

#[test]
fn only_the_first_part_of_an_upload_is_small() {
    let (first, further) = (LOTW_FIRST_PART_QSOS_MAX, LOTW_PART_QSOS_MAX);
    let sizes = |count: usize, marked: &[usize]| -> Vec<usize> {
        let log = log_at(&vec!["1200".to_owned(); count], marked);
        log.upload_parts().iter().map(Vec::len).collect()
    };
    assert_eq!(sizes(0, &[]), [0; 0]);
    assert_eq!(sizes(first, &[]), [first]);
    assert_eq!(sizes(first + further, &[]), [first, further]);
    assert_eq!(sizes(first + further + 1, &[]), [first, further, 1]);
    let all: Vec<usize> = (0..first + 1).collect();
    assert_eq!(sizes(first + 1, &all), [first, 1]);
    let log = log_at(&vec!["1200".to_owned(); first + 1], &all);
    assert_eq!(log.not_signed(), first + 1);
    assert_eq!(log.not_signed_shown().count(), LOTW_NOT_SIGNED_SHOWN_MAX);
}

#[test]
fn a_callsign_file_of_an_earlier_form_is_copied_at_its_first_change() {
    let mut store = Store::default();
    let text = kept::render(&records(&[("id-0", PRESENT)]));
    let earlier = text.replace("number:1>4", "number:1>2");
    store.files.insert(of(PRESENT), earlier.into_bytes());
    let mut logs = start(&mut store).unwrap();
    assert_eq!(store.writes(), [""; 0]);
    let log = logs.logs.get_mut(PRESENT).unwrap();
    for _ in 0..2 {
        log.write(&mut store, PRESENT, text.as_bytes()).unwrap();
    }
    assert_eq!(store.writes(), ["copy-2 W1AW", "replace W1AW"]);
}

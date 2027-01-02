//! TC-011-034 "Invented courses of the shack log lose and change no QSO".
//!
//! QSOs are logged, files imported, logs uploaded, log files held and the program ended, in any
//! order, and after every step and every start the rules must hold. A course is made from its
//! number, so every run plays the same ones. One that breaks a rule is cut down until nothing more
//! can be left out.
//!
//! What the rules expect comes from the course and from what the shack log gives out (QSOKept,
//! notLoggedQSOs, ImportResult, ImportRefused), never from its state. The logs are read from their
//! files.

#![cfg(windows)]

mod support;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use support::adif::*;
use support::*;
use wsjt_rust_settings::LoTWStationLocation;
use wsjt_rust_shacklog::*;

const COURSES: u64 = 2000;
/// Every so many courses one runs on the product's LogFolder, the others on a store in memory,
/// which is faster. Only the LogFolder can show a write that is cut off.
const ON_THE_DISK: u64 = 10;

const CALLSIGNS: [&str; 2] = [SHACK_CALL, "HB9BLA/P"];
const OWN_STATIONS: [&str; 3] = ["A", "B", "C"];
/// The QSOs that can be worked under each callsign.
const QSOS: u32 = 18;

// The rules, as a failure prints them.
const LOST: &str = "a QSO that was logged stays in the log of its callsign";
const ONCE: &str = "a QSO stands once in the log";
const CHANGED: &str = "a QSO in the log keeps every field; only a confirmation it lacked and the \
                       mark of a successful upload are added, and neither goes away again";
const OTHER_LOG: &str = "the log of one callsign holds no QSO of another";
const NOTHING_ELSE: &str = "only what was handed over or imported comes into the log, and nothing \
                            that was named as not logged";
const HANDED: &str = "a QSO handed over is either logged or named as not logged, never both and \
                      never neither, once its write no longer waits";
const IMPORTED: &str = "an import that is taken adds each QSO and each confirmation of its file \
                        that the log lacks";
const ANSWERED: &str = "an import is taken, or refused where a log file cannot be written";
const STARTS: &str = "the logs can be read at each start";
const ENDS: &str = "the uploads at the shack's end come to an end";

// What must come up in the courses, or they test nothing.
const STATION_LOGS: [&str; 3] = [
    "a QSO of OwnStation A is logged",
    "a QSO of OwnStation B is logged",
    "a QSO of OwnStation C is logged",
];
const NOT_LOGGED: &str = "a QSO is named as not logged";
const TWO_CALLSIGNS: &str = "a file with QSOs of two callsigns is taken";
const SAME_FILE: &str = "a file is taken a second time";
const OTHER_REPORTS: &str = "a file has other reports for a QSO in the log";
const CONFIRMS: &str = "a file confirms a QSO in the log";
const MARKED: &str = "a QSO in the log is marked as uploaded";
const SIGNS_SOME: &str = "TQSL signs only some QSOs";
const UPLOAD_FAILS: &str = "an upload fails";
const UPLOAD_CUT_OFF: &str = "an upload is cut off";
const THERE_AND_BACK: &str = "the callsign is changed and changed back";
const HELD_SHORT: &str = "a log file cannot be written for a short time";
const HELD_LONG: &str = "a log file cannot be written for a long time";
const ENDS_BETWEEN: &str = "the program ends between two steps";
const ENDS_BEFORE: &str = "the program ends right before a write";
const ENDS_AFTER: &str = "the program ends right after a write";
const ENDS_WITHIN: &str = "the program ends within a write to a log file on the disk";
const MUST_COME_UP: [&str; 19] = [
    STATION_LOGS[0],
    STATION_LOGS[1],
    STATION_LOGS[2],
    NOT_LOGGED,
    TWO_CALLSIGNS,
    SAME_FILE,
    OTHER_REPORTS,
    CONFIRMS,
    MARKED,
    SIGNS_SOME,
    UPLOAD_FAILS,
    UPLOAD_CUT_OFF,
    THERE_AND_BACK,
    HELD_SHORT,
    HELD_LONG,
    ENDS_BETWEEN,
    ENDS_BEFORE,
    ENDS_AFTER,
    ENDS_WITHIN,
];

/// A rule that does not hold, and what was seen.
struct Broken {
    rule: String,
    what: String,
}

type Holds = Result<(), Broken>;

fn broken(rule: &str, what: impl Into<String>) -> Holds {
    Err(Broken {
        rule: rule.into(),
        what: what.into(),
    })
}

// ---------------------------------------------------------------------------------------------
// A course.

/// Where in a call of the shack log to the PC the program ends.
#[derive(Clone, Copy, PartialEq)]
enum Moment {
    Before,
    /// With this many percent of the content written.
    Within(u64),
    After,
}

#[derive(Clone, Copy, PartialEq)]
enum Confirmed {
    No,
    /// By this one of CONFIRMATIONS.
    By(usize),
    /// The file says that LoTW has not confirmed it.
    NotByLotw,
}

/// One QSO of a file of another log program.
#[derive(Clone, PartialEq)]
struct Line {
    qso: u32,
    /// The callsign it names; none: it names none.
    callsign: Option<usize>,
    /// How far off its start is.
    seconds: i64,
    other_reports: bool,
    confirmed: Confirmed,
    /// Tells two confirmations apart.
    day: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Tqsl {
    UploadsAll,
    SignsSome,
    SigningFails,
    SignedFileCutOff,
    UploadFails,
    NeverEnds,
}

#[derive(Clone, PartialEq)]
enum Does {
    Complete {
        own_station: usize,
        callsign: usize,
        qso: u32,
    },
    Import(Vec<Line>),
    /// The shack ends, which uploads its logs, and starts with this callsign.
    ShackEnds {
        tqsl: Tqsl,
        next: usize,
    },
    /// The program ends without the shack's end and starts with this callsign.
    ProgramEnds {
        next: usize,
    },
    /// Another program holds the log file of this callsign.
    Hold {
        callsign: usize,
        seconds: i64,
    },
    Wait {
        seconds: i64,
    },
    NextWriteFails,
}

#[derive(Clone, PartialEq)]
struct Step {
    does: Does,
    /// The program ends at this call to the PC within the step, counted from 0.
    ends: Option<(u64, Moment)>,
}

type Course = Vec<Step>;

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.roll() % n
    }
    fn percent(&mut self, n: u64) -> bool {
        self.below(100) < n
    }
    fn of<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize].clone()
    }
    fn callsign(&mut self, present: usize) -> usize {
        if self.percent(85) {
            present
        } else {
            1 - present
        }
    }
}

/// The QSOs that came up in the course, each as its callsign and its number.
type Used = Vec<Key>;

fn invent(number: u64) -> Course {
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let length = 8 + dice.below(13);
    let deadly = 5 + dice.below(20);
    let mut present = 0;
    let mut used = Used::new();
    let mut files: Vec<Vec<Line>> = Vec::new();
    let mut course = Course::new();
    for _ in 0..length {
        let does = match dice.below(100) {
            0..=37 => {
                let callsign = dice.callsign(present);
                // A QSO that an import may have brought in is not handed over after it: it would
                // stand in the log twice, once with the id the import gave it. No user meets that,
                // since the QSO part hands each QSO over once, with a new id, when it is complete.
                let first = dice.below(QSOS.into()) as u32;
                let mut free = (first..first + QSOS).map(|n| n % QSOS);
                let Some(qso) = free.find(|n| !used.contains(&(callsign, *n))) else {
                    continue;
                };
                used.push((callsign, qso));
                Does::Complete {
                    own_station: dice.below(3) as usize,
                    callsign,
                    qso,
                }
            }
            38..=55 => {
                let lines = invent_file(&mut dice, present, &mut used);
                files.push(lines.clone());
                Does::Import(lines)
            }
            56..=61 if !files.is_empty() => Does::Import(dice.of(&files)),
            62..=70 => {
                if dice.percent(30) {
                    present = 1 - present;
                }
                let tqsl = dice.of(&[
                    Tqsl::UploadsAll,
                    Tqsl::UploadsAll,
                    Tqsl::SignsSome,
                    Tqsl::SigningFails,
                    Tqsl::SignedFileCutOff,
                    Tqsl::UploadFails,
                    Tqsl::NeverEnds,
                ]);
                Does::ShackEnds {
                    tqsl,
                    next: present,
                }
            }
            71..=77 => {
                if dice.percent(60) {
                    present = 1 - present;
                }
                Does::ProgramEnds { next: present }
            }
            78..=86 => Does::Hold {
                callsign: dice.callsign(present),
                seconds: dice.of(&[1, 3, 6, 14]),
            },
            87..=94 => Does::Wait {
                seconds: dice.of(&[1, 5, 7]),
            },
            95..=99 => Does::NextWriteFails,
            _ => continue,
        };
        // A step makes a call or two; the uploads make many.
        let calls = match does {
            Does::ShackEnds { .. } => 16,
            _ => 2,
        };
        let ends = dice.percent(deadly).then(|| {
            let moment = match dice.below(4) {
                0 => Moment::Before,
                1 => Moment::After,
                _ => Moment::Within(dice.below(100)),
            };
            (dice.below(calls), moment)
        });
        course.push(Step { does, ends });
    }
    course
}

fn invent_file(dice: &mut Dice, present: usize, used: &mut Used) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for _ in 0..=dice.below(5) {
        let (callsign, qso) = match !used.is_empty() && dice.percent(65) {
            true => dice.of(used),
            false => (dice.below(2) as usize, dice.below(QSOS.into()) as u32),
        };
        if lines.iter().any(|line| line.qso == qso) {
            continue;
        }
        let names_none = callsign == present && dice.percent(15);
        used.push((callsign, qso));
        if names_none {
            // It goes to the log of whatever callsign is the present one then.
            used.push((1 - callsign, qso));
        }
        lines.push(Line {
            qso,
            callsign: (!names_none).then_some(callsign),
            seconds: if dice.percent(50) {
                dice.below(119) as i64 - 59
            } else {
                0
            },
            other_reports: dice.percent(50),
            confirmed: match dice.below(10) {
                0..=2 => Confirmed::By(0),
                3 => Confirmed::By(1),
                4 => Confirmed::By(2),
                5 => Confirmed::NotByLotw,
                _ => Confirmed::No,
            },
            day: dice.below(4) as u32,
        });
    }
    lines
}

// ---------------------------------------------------------------------------------------------
// The QSOs.

/// A QSO of the course: its callsign and its number.
type Key = (usize, u32);

/// The fields of a QSO that have a value, by their names in ADIF.
type Record = BTreeMap<String, String>;

/// Who can confirm a QSO, and the fields that say so, the first with Y.
const CONFIRMATIONS: [(&str, &[&str]); 3] = [
    ("LoTW", &["lotw_qsl_rcvd", "lotw_qslrdate"]),
    ("a QSL card", &["qsl_rcvd", "qslrdate", "qsl_rcvd_via"]),
    ("eQSL", &["eqsl_qsl_rcvd", "eqsl_qslrdate"]),
];

fn is_confirmed(r: &Record, by: usize) -> bool {
    r.get(CONFIRMATIONS[by].1[0])
        .is_some_and(|value| value == "Y")
}

/// The seconds between the starts of two QSOs. An import takes two starts for one QSO that are up
/// to two minutes apart ('CL-010-18'), and those of a file are up to one minute off.
const APART: i64 = 300;

/// The QSO of this callsign and number. Its neighbours are with the same OtherStation on another
/// band or in another mode.
fn completed((callsign, n): Key) -> CompletedQSO {
    let start = T0 + i64::from(n) * APART * 1000;
    let (qso_date, time_on) = adif_date_time(start);
    let (qso_date_off, time_off) = adif_date_time(start + 45_000);
    let (band, freq, mode, submode) = [
        ("20m", "14.075500", "FT8", None),
        ("40m", "7.075500", "FT8", None),
        ("20m", "14.081500", "MFSK", Some("FT4")),
    ][n as usize % 3];
    CompletedQSO {
        app_wsjtrust_contact_id: uuid(100 * callsign as u32 + n),
        call: ["DL1ABC", "K1ABC", "JA3DEF"][n as usize / 3 % 3].into(),
        band: Some(band.into()),
        freq: Some(freq.into()),
        mode: mode.into(),
        submode: submode.map(String::from),
        rst_sent: Some(format!("-{:02}", n + 1)),
        rst_rcvd: Some(format!("+{:02}", n + 1)),
        comment: Some(format!("QSO {n} für uns")),
        qso_date,
        time_on,
        qso_date_off,
        time_off,
        ..qso_as(CALLSIGNS[callsign], 0)
    }
}

/// The number of the QSO that starts when this one does.
fn number_of(r: &Record) -> Option<u32> {
    let time: i64 = r.get("time_on")?.parse().ok()?;
    let second = time / 10_000 * 3600 + time / 100 % 100 * 60 + time % 100;
    let since_first = second - T0 / 1000 % 86_400;
    let n = u32::try_from((since_first + APART / 2).div_euclid(APART)).ok()?;
    (n < QSOS).then_some(n)
}

/// A time HHMMSS as a person reads it.
fn hour_and_minute(time: &str) -> String {
    let of = |at: usize| time.get(at..at + 2).unwrap_or("??");
    format!("{}:{}", of(0), of(2))
}

/// A QSO in plain words, without its callsign.
fn plain(n: u32) -> String {
    let q = completed((0, n));
    let time = hour_and_minute(&q.time_on);
    let mode = q.submode.unwrap_or(q.mode);
    let band = q.band.unwrap_or_default();
    format!("the {band} {mode} QSO with {} at {time}", q.call)
}

fn named((callsign, n): Key) -> String {
    format!("{} under {}", plain(n), CALLSIGNS[callsign])
}

/// The record the log gets of a QSO that is handed over.
fn record_of_qso(key: Key) -> Record {
    let fields = fields_of(&record_of(&completed(key))).into_iter();
    let fields = fields.filter_map(|(name, value)| Some((name.into(), value?)));
    fields.collect()
}

/// The day of the confirmation of a line, YYYYMMDD.
fn day_of(line: &Line) -> String {
    format!("202612{}", 16 + line.day)
}

/// A line as it stands in its file.
fn record_in_file(line: &Line) -> Record {
    const FIELDS: [&str; 10] = [
        "call",
        "band",
        "freq",
        "mode",
        "submode",
        "qso_date",
        "time_on",
        "rst_sent",
        "rst_rcvd",
        "station_callsign",
    ];
    let mut r = record_of_qso((line.callsign.unwrap_or(0), line.qso));
    r.retain(|name, _| FIELDS.contains(&name.as_str()));
    if line.callsign.is_none() {
        r.remove("station_callsign");
    }
    let mut set = |name: &str, value: &str| r.insert(name.into(), value.into());
    let start = T0 + (i64::from(line.qso) * APART + line.seconds) * 1000;
    set("time_on", &adif_date_time(start).1);
    set("qso_date", &adif_date_time(start).0);
    if line.other_reports {
        set("rst_sent", "599");
        set("rst_rcvd", "579");
    }
    match line.confirmed {
        Confirmed::No => {}
        Confirmed::NotByLotw => {
            set("lotw_qsl_rcvd", "N");
        }
        Confirmed::By(by) => {
            let day = day_of(line);
            let values = ["Y", &day, "B"];
            for (name, value) in CONFIRMATIONS[by].1.iter().zip(values) {
                set(name, value);
            }
        }
    }
    r
}

fn file_of(lines: &[Line]) -> String {
    let line = |line: &Line| {
        let fields = record_in_file(line);
        let fields: String = fields.iter().map(|(n, v)| field(n, v)).collect();
        fields + "<eor>\n"
    };
    import::file(&lines.iter().map(line).collect::<Vec<_>>())
}

/// The QSOs a log file holds, without one that is cut off.
fn records_in(content: &[u8]) -> Vec<Record> {
    let text = String::from_utf8_lossy(content);
    let mut rest = text.split_once("<eoh>").map_or("", |(_, records)| records);
    let mut records = Vec::new();
    let mut record = Record::new();
    while let Some((tag, after)) = rest.split_once('<').and_then(|(_, r)| r.split_once('>')) {
        rest = after;
        if tag == "eor" {
            records.push(std::mem::take(&mut record));
        } else if let Some((name, length)) = tag.split_once(':') {
            let value: String = rest.chars().take(length.parse().unwrap_or(0)).collect();
            rest = &rest[value.len()..];
            if !value.is_empty() {
                record.insert(name.into(), value);
            }
        }
    }
    records
}

// ---------------------------------------------------------------------------------------------
// The PC: the log files, the program that holds them, TQSL, and the program's end.

/// What ends the program inside a call; the course catches it.
struct ProgramEnded;

/// The time until which a log file is held, and on the disk the file as the other program has it.
type Held = (i64, Option<fs::File>);

struct Pc {
    folder: PathBuf,
    /// The log files where the course does not run on the disk.
    memory: Option<RefCell<BTreeMap<ShackLogFile, Vec<u8>>>>,
    /// The calls until the program ends.
    ends: Cell<Option<(u64, Moment)>>,
    /// How it ended last.
    ended: Cell<&'static str>,
    next_write_fails: Cell<bool>,
    /// The last answer of the store was that the file is held: what was asked still waits.
    waits: Cell<bool>,
    held: RefCell<BTreeMap<usize, Held>>,
    tqsl: Cell<Tqsl>,
    /// The files for TQSL and the signed files.
    files: RefCell<BTreeMap<PathBuf, Vec<u8>>>,
    /// The QSOs LoTW has taken.
    uploaded: RefCell<Vec<Record>>,
    came_up: RefCell<BTreeMap<&'static str, u64>>,
}

impl Pc {
    fn count(&self, what: &'static str) {
        *self.came_up.borrow_mut().entry(what).or_default() += 1;
    }

    fn end_program(&self, how: &'static str) -> ! {
        self.count(how);
        self.ended.set(how);
        resume_unwind(Box::new(ProgramEnded))
    }

    /// Counts a call; the moment at which it ends the program, if it does.
    fn called(&self) -> Option<Moment> {
        let (left, moment) = self.ends.get()?;
        self.ends.set((left > 0).then(|| (left - 1, moment)));
        (left == 0).then_some(moment)
    }

    /// A call that writes no log file.
    fn other_call<T>(&self, call: impl FnOnce() -> T) -> T {
        let ends = self.called();
        if matches!(ends, Some(Moment::Before | Moment::Within(_))) {
            self.end_program("the program ends before it reads a file or uses TQSL");
        }
        let answer = call();
        if ends.is_some() {
            self.end_program("the program ends after it has read a file or used TQSL");
        }
        answer
    }

    fn log_folder(&self) -> LogFolder {
        LogFolder::new(self.folder.clone())
    }

    /// What the log file of this callsign holds; none where there is none.
    fn content(&self, callsign: usize) -> Option<Vec<u8>> {
        let file = ShackLogFile::OfCallsign(CALLSIGNS[callsign].into());
        if let Some(files) = &self.memory {
            return files.borrow().get(&file).cloned();
        }
        match fs::read(self.log_folder().path(&file)) {
            Ok(content) => Some(content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => panic!("inconclusive: the test cannot read the log file: {error}"),
        }
    }

    /// Another program holds the log file until then; whether there is one to hold.
    fn hold(&self, callsign: usize, until: i64) -> bool {
        if self.held.borrow().contains_key(&callsign) || self.content(callsign).is_none() {
            return false;
        }
        let file = ShackLogFile::OfCallsign(CALLSIGNS[callsign].into());
        let path = self.log_folder().path(&file);
        let open = self
            .memory
            .is_none()
            .then(|| open_in_another_program(&path));
        self.held.borrow_mut().insert(callsign, (until, open));
        true
    }
}

struct Store(Rc<Pc>);

impl Store {
    /// A write of a log file: `on_the_disk` makes it on the LogFolder.
    fn write(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        on_the_disk: impl FnOnce(&mut LogFolder) -> Result<(), StoreError>,
    ) -> Result<(), StoreError> {
        let pc = self.0.clone();
        let ends = pc.called();
        if ends == Some(Moment::Before) {
            pc.end_program(ENDS_BEFORE);
        }
        let write = || {
            let Some(files) = &pc.memory else {
                return on_the_disk(&mut pc.log_folder());
            };
            let is_it = |c: &usize| *file == ShackLogFile::OfCallsign(CALLSIGNS[*c].into());
            if pc.held.borrow().keys().any(is_it) {
                return Err(StoreError::Locked);
            }
            files.borrow_mut().insert(file.clone(), content.to_vec());
            Ok(())
        };
        if let Some(Moment::Within(percent)) = ends {
            if pc.memory.is_none() {
                let path = pc.log_folder().path(file);
                pc.end_program(cut_off(&path, content.len() as u64 * percent / 100, write));
            }
            // In memory a write is made in one step: it is there, or it is not.
            if percent >= 50 {
                let _ = write();
            }
            pc.end_program("the program ends within a write");
        }
        let answer = match pc.next_write_fails.take() {
            true => Err(StoreError::Failed(io::Error::other("the disk is full"))),
            false => write(),
        };
        if ends == Some(Moment::After) {
            pc.end_program(ENDS_AFTER);
        }
        pc.waits.set(matches!(answer, Err(StoreError::Locked)));
        answer
    }
}

/// Makes `write` and leaves what a write that is cut off after `length` bytes leaves. The old file
/// gets a second name before. Where the write went into that file, it is cut off there. Where it
/// put a new file in the place of the old one, no cut leaves a part.
fn cut_off(
    path: &Path,
    length: u64,
    write: impl FnOnce() -> Result<(), StoreError>,
) -> &'static str {
    let second_name = path.with_extension("before");
    let _ = fs::remove_file(&second_name);
    let is_there = path.exists();
    if is_there {
        fs::hard_link(path, &second_name)
            .unwrap_or_else(|e| panic!("inconclusive: the disk gives a file no second name: {e}"));
    }
    match write() {
        Ok(()) if is_there => {}
        // A cut would not be seen, and no logged QSO is in that file yet.
        Ok(()) => return "the program ends within the first write of a log file",
        Err(StoreError::Locked) => return "the program ends within a write to a held log file",
        Err(StoreError::Failed(e)) => panic!("inconclusive: the disk takes no write: {e}"),
    }
    // One byte more under the second name shows whether both names are still of one file.
    let length_of = |path: &Path| fs::metadata(path).expect("a file of the test").len();
    let before = length_of(path);
    let old = fs::OpenOptions::new().append(true).open(&second_name);
    old.and_then(|mut old| old.write_all(b"\n"))
        .expect("the second name");
    if length_of(path) != before {
        let file = fs::OpenOptions::new().write(true).open(path);
        file.and_then(|file| file.set_len(length)).expect("the cut");
    }
    ENDS_WITHIN
}

impl StoreSeam for Store {
    fn path(&self, file: &ShackLogFile) -> PathBuf {
        self.0.log_folder().path(file)
    }
    fn callsigns(&mut self) -> Result<Vec<String>, StoreError> {
        let pc = &self.0;
        pc.other_call(|| {
            let Some(files) = &pc.memory else {
                return pc.log_folder().callsigns();
            };
            let files = files.borrow();
            let callsigns = files.keys().filter_map(|file| match file {
                ShackLogFile::OfCallsign(callsign) => Some(callsign.clone()),
                ShackLogFile::WithoutCallsign => None,
            });
            Ok(callsigns.collect())
        })
    }
    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError> {
        let pc = &self.0;
        pc.other_call(|| match &pc.memory {
            None => pc.log_folder().read(file),
            Some(files) => Ok(files.borrow().get(file).cloned()),
        })
    }
    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.write(file, content, |folder| folder.create(file, content))
    }
    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.write(file, content, |folder| folder.replace(file, content))
    }
    fn replace_with_copy(&mut self, _: &ShackLogFile, _: &[u8], _: i64) -> Result<(), StoreError> {
        panic!("no course has a log file of an earlier form")
    }
    fn keep_aside(&mut self, _: Option<&[u8]>) -> Result<(), StoreError> {
        panic!("no course has a log file without a callsign")
    }
}

/// In place of TQSL and of the files for it, with the exit codes ARRL gives for its command line
/// (lotw.arrl.org/lotw-help/cmdline).
struct Lotw(Rc<Pc>);

struct TqslRun {
    pc: Rc<Pc>,
    /// None: it never ends.
    exit_code: Option<i32>,
    /// What LoTW has once it ends.
    uploads: Vec<Record>,
}

impl TqslSeam for Lotw {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let pc = &self.0;
        let file = PathBuf::from(command.arguments.last().expect("the file for TQSL"));
        let uploads = command.arguments.iter().any(|a| a == "-u");
        pc.other_call(|| {
            let text = pc.files.borrow()[&file].clone();
            let mut qsos = qsos_for_tqsl(&String::from_utf8(text).expect("UTF-8"));
            let run = |exit_code, uploads: Vec<Fields>| {
                let uploads = uploads.into_iter().map(|qso| qso.into_iter().collect());
                let run = TqslRun {
                    pc: pc.clone(),
                    exit_code,
                    uploads: uploads.collect(),
                };
                Ok(Box::new(run) as Box<dyn TqslProcess>)
            };
            match pc.tqsl.get() {
                Tqsl::UploadFails if uploads => {
                    pc.count(UPLOAD_FAILS);
                    return run(Some(11), Vec::new());
                }
                _ if uploads => return run(Some(0), qsos),
                Tqsl::SigningFails => return run(Some(4), Vec::new()),
                Tqsl::NeverEnds => {
                    pc.count(UPLOAD_CUT_OFF);
                    return run(None, Vec::new());
                }
                _ => {}
            }
            let mut exit_code = 0;
            if pc.tqsl.get() == Tqsl::SignsSome && qsos.len() > 1 {
                pc.count(SIGNS_SOME);
                qsos.truncate(qsos.len() / 2);
                exit_code = 9;
            }
            let mut signed = signed_file(&qsos);
            if pc.tqsl.get() == Tqsl::SignedFileCutOff {
                signed.truncate(signed.len() / 2);
            }
            let path = file.with_extension("tq8");
            pc.files.borrow_mut().insert(path, signed);
            run(Some(exit_code), Vec::new())
        })
    }
}

impl TqslProcess for TqslRun {
    fn exit_code(&mut self) -> Option<i32> {
        let uploads = std::mem::take(&mut self.uploads);
        self.pc.uploaded.borrow_mut().extend(uploads);
        self.pc.other_call(|| self.exit_code)
    }
    fn end(&mut self) {}
}

/// The signed file of these QSOs, in the form of TQSL (simulators/tqsl_simulator.md).
fn signed_file(qsos: &[Fields]) -> Vec<u8> {
    let mut content = String::from("<TQSL_IDENT:4>test\n<Rec_Type:5>tCERT\n<CERT_UID:1>1\n<eor>\n");
    for qso in qsos {
        let qso: Record = qso.iter().cloned().collect();
        let (date, time) = (&qso["qso_date"], &qso["time_on"]);
        for (name, value) in [
            ("Rec_Type", "tCONTACT".to_string()),
            ("CALL", qso["call"].clone()),
            ("BAND", qso["band"].to_uppercase()),
            (
                "QSO_DATE",
                format!("{}-{}-{}", &date[..4], &date[4..6], &date[6..]),
            ),
            (
                "QSO_TIME",
                format!("{}:{}:{}Z", &time[..2], &time[2..4], &time[4..]),
            ),
        ] {
            content.push_str(&format!("<{name}:{}>{value}\n", value.len()));
        }
        content.push_str("<eor>\n");
    }
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(content.as_bytes()).expect("in memory");
    gzip.finish().expect("in memory")
}

impl UploadFileSeam for Lotw {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        self.0.other_call(|| {
            let mut files = self.0.files.borrow_mut();
            let path = PathBuf::from(format!("upload-{}.adi", files.len()));
            files.insert(path.clone(), text.into());
            Ok(path)
        })
    }
    fn read_signed(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.other_call(|| {
            let files = self.0.files.borrow();
            files
                .get(path)
                .cloned()
                .ok_or(io::ErrorKind::NotFound.into())
        })
    }
    fn remove(&mut self, _: &Path) -> io::Result<()> {
        // It stays, so that the next one gets another name.
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// The number of what was handed to the shack log.
type Source = u32;

/// What the course and the answers of the shack log say of one QSO.
#[derive(Default)]
struct Known {
    /// The shack log said that it is logged.
    logged: bool,
    /// An import that has it was taken.
    imported: bool,
    /// By whom an import that was taken confirms it.
    confirmed: BTreeSet<usize>,
    /// LoTW has taken it.
    uploaded: bool,
    /// As it last stood in the log.
    in_log: Option<Record>,
    /// What can bring it in or confirm it: a QSO handed over and the files that have it.
    given: Vec<(Source, Record)>,
}

impl Known {
    /// Whether the log has made of `was` nothing but what it may; else what is wrong.
    fn may_become(&self, was: &Record, is: &Record) -> Result<(), String> {
        if was == is {
            return Ok(());
        }
        let mut may = was.clone();
        let mut take = |names: &[&str]| {
            for name in names {
                may.extend(is.get(*name).map(|value| (name.to_string(), value.clone())));
            }
        };
        // The shack log gives an imported QSO its id.
        let id = "app_wsjtrust_contact_id";
        if !was.contains_key(id) && is.get(id).is_some_and(|id| is_lower_case_uuid(id)) {
            take(&[id]);
        }
        for (by, (_, names)) in CONFIRMATIONS.iter().enumerate() {
            let gives = |(_, given): &(Source, Record)| {
                is_confirmed(given, by) && names.iter().all(|n| given.get(*n) == is.get(*n))
            };
            if !is_confirmed(was, by) && self.given.iter().any(gives) {
                take(names);
            }
        }
        let is_marked = |r: &Record| r.get("lotw_qsl_sent").is_some_and(|sent| sent == "Y");
        let today = adif_date_time(T0).0;
        if self.uploaded && !is_marked(was) && is.get("lotw_qslsdate") == Some(&today) {
            take(&["lotw_qsl_sent", "lotw_qslsdate"]);
        }
        let names = may.keys().chain(is.keys());
        for name in names {
            if may.get(name) != is.get(name) {
                let shown = |r: &Record| r.get(name).cloned().unwrap_or("missing".into());
                let name = match name.as_str() {
                    "rst_sent" => "report sent",
                    "rst_rcvd" => "report received",
                    "lotw_qsl_sent" => "mark of the upload to LoTW",
                    "lotw_qsl_rcvd" => "confirmation by LoTW",
                    "qsl_rcvd" => "confirmation by a QSL card",
                    "eqsl_qsl_rcvd" => "confirmation by eQSL",
                    name => name,
                };
                return Err(format!("its {name} is {}, not {}", shown(is), shown(&may)));
            }
        }
        Ok(())
    }
}

struct Imported {
    source: Source,
    /// Each QSO of the file, and who confirms it there.
    qsos: Vec<(Key, Confirmed)>,
    /// The file was taken before.
    again: bool,
}

struct Play {
    pc: Rc<Pc>,
    bench: Bench,
    /// The callsign of the settings, which counts from the next start.
    callsign: usize,
    /// The callsigns the program ran with, one for each change.
    ran_with: Vec<usize>,
    /// The seconds that have passed.
    now: i64,
    known: BTreeMap<Key, Known>,
    last_source: Source,
    waiting_qsos: Vec<(Source, Key)>,
    waiting_imports: Vec<Imported>,
    /// The files imported until now.
    files: Vec<Vec<u8>>,
    /// How many QSOKepts of the course and how many QSOs not logged of the run were taken.
    kept_taken: usize,
    not_logged_taken: usize,
    /// The course in plain words.
    log: Vec<String>,
}

impl Play {
    fn new(on_the_disk: bool) -> Play {
        let mut bench = Bench::unstarted();
        let pc = Rc::new(Pc {
            folder: bench.folder.path().into(),
            memory: (!on_the_disk).then(RefCell::default),
            ends: Cell::new(None),
            ended: Cell::new(""),
            next_write_fails: Cell::new(false),
            waits: Cell::new(false),
            held: RefCell::default(),
            tqsl: Cell::new(Tqsl::UploadsAll),
            files: RefCell::default(),
            uploaded: RefCell::default(),
            came_up: RefCell::default(),
        });
        let of_pc = pc.clone();
        bench.pc.own = Some(Rc::new(move || {
            (
                Box::new(Store(of_pc.clone())),
                Box::new(Lotw(of_pc.clone())),
                Box::new(Lotw(of_pc.clone())),
            )
        }));
        let location = |callsign: &str| LoTWStationLocation {
            callsign: callsign.into(),
            name: format!("Test {callsign}"),
        };
        bench.settings.0.borrow_mut().lotw_station_locations = CALLSIGNS.map(location).into();
        Play {
            pc,
            bench,
            callsign: 0,
            ran_with: Vec::new(),
            now: 0,
            known: BTreeMap::new(),
            last_source: 0,
            waiting_qsos: Vec::new(),
            waiting_imports: Vec::new(),
            files: Vec::new(),
            kept_taken: 0,
            not_logged_taken: 0,
            log: Vec::new(),
        }
    }

    fn says(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    /// An operation of the shack log and what it gives; whether the program still runs.
    fn operation(&mut self, act: impl FnOnce(&mut Bench)) -> Result<bool, Broken> {
        self.pc.waits.set(false);
        let done = catch_unwind(AssertUnwindSafe(|| act(&mut self.bench)));
        let runs = match done {
            Ok(()) => true,
            Err(what) if what.is::<ProgramEnded>() => false,
            Err(what) => resume_unwind(what),
        };
        self.take_kept()?;
        self.take_import_answers()?;
        self.take_uploads();
        if runs {
            self.take_not_logged()?;
            return Ok(true);
        }
        self.says(format!("  {}", self.pc.ended.get()));
        self.program_ended()?;
        self.start()?;
        Ok(false)
    }

    /// Takes the QSO an answer names out of those that wait.
    fn answered(&mut self, qso: &LogQSO, answer: &str) -> Result<(Source, Key), Broken> {
        let is_it = |(_, key): &(Source, Key)| uuid(100 * key.0 as u32 + key.1) == qso.contact_id;
        let Some(at) = self.waiting_qsos.iter().position(is_it) else {
            let (call, time) = (&qso.call, hour_and_minute(&qso.time_on));
            let what = format!("the QSO with {call} at {time} is {answer}, but none waits");
            return Err(Broken {
                rule: HANDED.into(),
                what,
            });
        };
        let (source, key) = self.waiting_qsos.remove(at);
        self.says(format!("  -> {answer}: {}", named(key)));
        Ok((source, key))
    }

    fn take_kept(&mut self) -> Holds {
        let kept = self.bench.kept().split_off(self.kept_taken);
        self.kept_taken += kept.len();
        for qso in kept {
            let (_, key) = self.answered(&qso, "logged")?;
            self.known.entry(key).or_default().logged = true;
            let own_station = OWN_STATIONS.iter().position(|s| *s == qso.station_letter);
            self.pc
                .count(STATION_LOGS[own_station.expect("an OwnStation")]);
        }
        Ok(())
    }

    /// Takes the QSOs named as not logged. Once nothing waits, each QSO and each import must have
    /// its answer.
    fn take_not_logged(&mut self) -> Holds {
        let not_logged = self.bench.log().not_logged_qsos()[self.not_logged_taken..].to_vec();
        self.not_logged_taken += not_logged.len();
        for qso in not_logged {
            let (source, _) = self.answered(&qso, "named as not logged")?;
            self.pc.count(NOT_LOGGED);
            self.forget(source, |_| true);
        }
        if self.pc.waits.get() {
            return Ok(());
        }
        if let Some((_, key)) = self.waiting_qsos.first() {
            return broken(HANDED, format!("{} is neither", named(*key)));
        }
        match self.waiting_imports.is_empty() {
            true => Ok(()),
            false => broken(ANSWERED, "it got no answer"),
        }
    }

    fn take_import_answers(&mut self) -> Holds {
        for item in self.bench.ui.take() {
            if self.waiting_imports.is_empty() {
                return broken(ANSWERED, "an answer came without an import");
            }
            let import = self.waiting_imports.remove(0);
            // An import that is refused at a write error has done its work in the logs it names.
            let written = match item {
                UiItem::Result(_) => {
                    self.says("  -> the import is taken");
                    if import.again {
                        self.pc.count(SAME_FILE);
                    }
                    CALLSIGNS.map(String::from).to_vec()
                }
                UiItem::Refused(refused) if refused.reason == ImportRefusalReason::WriteError => {
                    let logs = refused.callsign_log_counts.into_iter();
                    let logs: Vec<String> = logs.map(|count| count.callsign).collect();
                    let but = match logs.is_empty() {
                        true => String::new(),
                        false => format!(", but for the log of {}", logs.join(" and ")),
                    };
                    self.says(format!("  -> the import is refused{but}"));
                    logs
                }
                _ => {
                    return broken(
                        ANSWERED,
                        "it is refused, though its file is without a fault",
                    )
                }
            };
            let is_written = |key: &Key| written.iter().any(|log| log == CALLSIGNS[key.0]);
            for (key, confirmed) in import.qsos.iter().filter(|(key, _)| is_written(key)) {
                let known = self.known.entry(*key).or_default();
                known.imported = true;
                if let Confirmed::By(by) = confirmed {
                    known.confirmed.insert(*by);
                }
            }
            self.forget(import.source, |key| !is_written(key));
            let of = |callsign| import.qsos.iter().any(|(key, _)| key.0 == callsign);
            if written.len() == 2 && of(0) && of(1) {
                self.pc.count(TWO_CALLSIGNS);
            }
        }
        Ok(())
    }

    fn take_uploads(&mut self) {
        for qso in self.pc.uploaded.take() {
            let callsign = CALLSIGNS.iter().position(|c| qso["station_callsign"] == *c);
            let key = callsign.zip(number_of(&qso)).expect("a QSO of the course");
            self.known.entry(key).or_default().uploaded = true;
        }
    }

    /// Takes away what this source gave: from now on it cannot bring a QSO into the log.
    fn forget(&mut self, source: Source, of: impl Fn(&Key) -> bool) {
        for (_, known) in self.known.iter_mut().filter(|(key, _)| of(key)) {
            known.given.retain(|(s, _)| *s != source);
        }
    }

    /// The program has ended. What still waited then may be in the log or not, but it does not
    /// come in later.
    fn program_ended(&mut self) -> Holds {
        self.bench.stop();
        self.not_logged_taken = 0;
        self.check()?;
        let mut waited: Vec<Source> = self.waiting_qsos.drain(..).map(|(s, _)| s).collect();
        waited.extend(self.waiting_imports.drain(..).map(|import| import.source));
        for source in waited {
            self.forget(source, |_| true);
        }
        Ok(())
    }

    fn start(&mut self) -> Holds {
        if self.ran_with.last() != Some(&self.callsign) {
            self.ran_with.push(self.callsign);
            if self.ran_with.len() == 3 {
                self.pc.count(THERE_AND_BACK);
            }
        }
        let callsign = CALLSIGNS[self.callsign];
        self.says(format!("the program is started with {callsign}"));
        self.bench.set_callsign(callsign);
        if !self.operation(Bench::start)? {
            return Ok(());
        }
        let log = self.bench.log();
        let is_read = match log.log_file_read() {
            Some(LogFileRead::RecordsRead | LogFileRead::NoLogFile) => true,
            Some(LogFileRead::ReadError) | None => false,
        };
        match is_read && log.unreadable_callsign_logs().is_empty() {
            true => self.check(),
            false => broken(
                STARTS,
                "a log cannot be read, and none of its QSOs is there",
            ),
        }
    }

    /// Lets time pass; whether the program has run through.
    fn pass(&mut self, seconds: i64) -> Result<bool, Broken> {
        let mut runs_through = true;
        for _ in 0..seconds {
            self.now += 1;
            let now = self.now;
            self.pc
                .held
                .borrow_mut()
                .retain(|_, (until, _)| *until > now);
            runs_through &= self.operation(|b| b.wait(1000))?;
        }
        Ok(runs_through)
    }

    fn step(&mut self, step: &Step) -> Holds {
        self.says(told(&step.does));
        self.pc.ends.set(step.ends);
        match &step.does {
            Does::Complete {
                own_station,
                callsign,
                qso,
            } => {
                let key = (*callsign, *qso);
                let source = self.source();
                let known = self.known.entry(key).or_default();
                known.given.push((source, record_of_qso(key)));
                self.waiting_qsos.push((source, key));
                self.operation(|b| b.complete(OWN_STATIONS[*own_station], completed(key)))?;
            }
            Does::Import(lines) => self.import(lines)?,
            Does::ShackEnds { tqsl, next } => {
                self.pc.tqsl.set(*tqsl);
                self.callsign = *next;
                self.shack_ends()?;
            }
            Does::ProgramEnds { next } => {
                self.pc.count(ENDS_BETWEEN);
                self.callsign = *next;
                self.program_ended()?;
                self.start()?;
            }
            Does::Hold { callsign, seconds } => {
                if self.pc.hold(*callsign, self.now + seconds) {
                    self.pc.count(match seconds * 1000 < FILE_WAIT_MS {
                        true => HELD_SHORT,
                        false => HELD_LONG,
                    });
                }
            }
            Does::Wait { seconds } => {
                self.pass(*seconds)?;
            }
            Does::NextWriteFails => self.pc.next_write_fails.set(true),
        }
        self.pc.ends.set(None);
        self.check()
    }

    fn source(&mut self) -> Source {
        self.last_source += 1;
        self.last_source
    }

    fn import(&mut self, lines: &[Line]) -> Holds {
        let source = self.source();
        let mut qsos = Vec::new();
        for line in lines {
            let key = (line.callsign.unwrap_or(self.callsign), line.qso);
            let mut record = record_in_file(line);
            record.insert("station_callsign".into(), CALLSIGNS[key.0].into());
            record.insert("lotw_qsl_sent".into(), "N".into());
            let known = self.known.entry(key).or_default();
            if let Some(in_log) = &known.in_log {
                if in_log["rst_sent"] != record["rst_sent"] {
                    self.pc.count(OTHER_REPORTS);
                }
                if matches!(line.confirmed, Confirmed::By(by) if !is_confirmed(in_log, by)) {
                    self.pc.count(CONFIRMS);
                }
            }
            known.given.push((source, record));
            qsos.push((key, line.confirmed));
        }
        let file = file_of(lines).into_bytes();
        self.waiting_imports.push(Imported {
            source,
            qsos,
            again: self.files.contains(&file),
        });
        self.files.push(file.clone());
        self.operation(|b| b.log().log_import(LogImport { file }))?;
        Ok(())
    }

    fn shack_ends(&mut self) -> Holds {
        if !self.operation(|b| b.log().shack_ends())? {
            return Ok(());
        }
        // Two logs, each bounded in time, and what waits before them.
        let mut left = 4 * log_limits::LOTW_UPLOAD_MAX_SECONDS;
        while !self.bench.log().lotw_upload_done() {
            if left == 0 {
                return broken(ENDS, "they still run after minutes");
            }
            left -= 1;
            if !self.pass(1)? {
                return Ok(());
            }
        }
        self.program_ended()?;
        self.start()
    }

    /// Holds the log files against the rules.
    fn check(&mut self) -> Holds {
        for (callsign, own) in CALLSIGNS.iter().enumerate() {
            let content = self.pc.content(callsign).unwrap_or_default();
            let mut in_log = BTreeSet::new();
            for r in records_in(&content) {
                let of = |name: &str| r.get(name).map_or("no callsign", String::as_str);
                let (call, time, worked) = (of("call"), of("time_on"), of("station_callsign"));
                let found = || {
                    let time = hour_and_minute(time);
                    format!("the log of {own} has a QSO with {call} at {time}")
                };
                if worked != *own {
                    return broken(OTHER_LOG, format!("{}, worked under {worked}", found()));
                }
                // One that no QSO of the course is gets a number that none has.
                let key = (callsign, number_of(&r).unwrap_or(QSOS));
                let Some(known) = self.known.get_mut(&key) else {
                    return broken(NOTHING_ELSE, found());
                };
                if !in_log.insert(key) {
                    return broken(ONCE, format!("{} stands there twice", named(key)));
                }
                let becomes = match &known.in_log {
                    Some(was) => known.may_become(was, &r),
                    None => {
                        let given = known.given.iter().map(|(_, given)| given);
                        let given = given.map(|given| known.may_become(given, &r));
                        let Some(becomes) = given.reduce(Result::or) else {
                            return broken(NOTHING_ELSE, found());
                        };
                        becomes
                    }
                };
                if let Err(what) = becomes {
                    return broken(CHANGED, format!("{}: {what}", named(key)));
                }
                for by in &known.confirmed {
                    if !is_confirmed(&r, *by) {
                        let who = CONFIRMATIONS[*by].0;
                        let what = format!("{} lacks its confirmation by {who}", named(key));
                        return broken(IMPORTED, what);
                    }
                }
                let sent = |r: &Record| r.get("lotw_qsl_sent").cloned();
                if known
                    .in_log
                    .as_ref()
                    .is_some_and(|was| sent(was) != sent(&r))
                {
                    self.pc.count(MARKED);
                }
                known.in_log = Some(r);
            }
            let missing = self.known.iter().filter(|(key, _)| key.0 == callsign);
            for (key, known) in missing.filter(|(key, _)| !in_log.contains(key)) {
                if known.logged || known.in_log.is_some() {
                    return broken(LOST, format!("{} is gone", named(*key)));
                }
                if known.imported {
                    return broken(IMPORTED, format!("{} is missing", named(*key)));
                }
            }
        }
        Ok(())
    }

    fn course(&mut self, course: &Course) -> Holds {
        self.start()?;
        for step in course {
            self.step(step)?;
        }
        self.says("the log files can be written again, and time passes");
        self.pc.next_write_fails.set(false);
        self.pc.held.borrow_mut().clear();
        self.pass(1)?;
        self.program_ended()?;
        self.start()
    }
}

/// A step in plain words.
fn told(does: &Does) -> String {
    match does {
        Does::Complete {
            own_station,
            callsign,
            qso,
        } => {
            let own_station = OWN_STATIONS[*own_station];
            format!(
                "OwnStation {own_station} completes {}",
                named((*callsign, *qso))
            )
        }
        Does::Import(lines) => {
            let mut text = String::from("a file of another log is imported, with");
            for line in lines {
                let callsign = line.callsign.map_or("no callsign", |c| CALLSIGNS[c]);
                text.push_str(&format!("\n      {} under {callsign}", plain(line.qso)));
                if line.seconds != 0 {
                    text.push_str(&format!(", its start {:+} s off", line.seconds));
                }
                if line.other_reports {
                    text.push_str(", with other reports");
                }
                match line.confirmed {
                    Confirmed::No => {}
                    Confirmed::By(by) => {
                        let (who, day) = (CONFIRMATIONS[by].0, day_of(line));
                        text.push_str(&format!(", confirmed by {who} on {day}"));
                    }
                    Confirmed::NotByLotw => text.push_str(", not confirmed by LoTW"),
                }
            }
            text
        }
        Does::ShackEnds { tqsl, .. } => {
            let tqsl = match tqsl {
                Tqsl::UploadsAll => "uploads every QSO",
                Tqsl::SignsSome => "signs only some of the QSOs",
                Tqsl::SigningFails => "cannot sign",
                Tqsl::SignedFileCutOff => "leaves half a signed file",
                Tqsl::UploadFails => "cannot upload",
                Tqsl::NeverEnds => "never ends",
            };
            format!("the shack is ended, and TQSL {tqsl}")
        }
        Does::ProgramEnds { .. } => "the program ends at once".into(),
        Does::Hold { callsign, seconds } => {
            let own = CALLSIGNS[*callsign];
            format!("another program holds the log file of {own} for {seconds} s")
        }
        Does::Wait { seconds } => format!("{seconds} s pass"),
        Does::NextWriteFails => "the disk is full at the next write".into(),
    }
}

struct Played {
    broken: Option<Broken>,
    came_up: BTreeMap<&'static str, u64>,
    log: Vec<String>,
}

fn played(course: &Course, on_the_disk: bool) -> Played {
    let mut play = Play::new(on_the_disk);
    let holds = catch_unwind(AssertUnwindSafe(|| play.course(course)));
    // A panic is one of the shack log or of this test; its message has been printed with its place.
    // It counts as a broken rule, so that its course is seen too.
    let holds = holds.unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        broken(text.unwrap_or("a panic without a text"), "a panic")
    });
    Played {
        broken: holds.err(),
        came_up: play.pc.came_up.take(),
        log: play.log,
    }
}

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The course without each thing of its step `i` that can be left out alone, and first without
/// four steps, which is faster.
fn with_less(course: &Course, i: usize) -> Vec<Course> {
    let mut all: Vec<Course> = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Course)| {
        let mut less = course.clone();
        leave_out(&mut less);
        if less != *course {
            all.push(less);
        }
    };
    without(&|c| drop(c.drain(i..(i + 4).min(c.len()))));
    without(&|c| drop(c.remove(i)));
    without(&|c| c[i].ends = None);
    match &course[i].does {
        Does::Import(lines) => {
            let mut with_lines = |alter: &dyn Fn(&mut Vec<Line>)| {
                let mut lines = lines.clone();
                alter(&mut lines);
                without(&|c| c[i].does = Does::Import(lines.clone()));
            };
            for k in 0..lines.len() {
                with_lines(&|l| {
                    l.remove(k);
                });
                with_lines(&|l| l[k].seconds = 0);
                with_lines(&|l| l[k].other_reports = false);
                with_lines(&|l| l[k].confirmed = Confirmed::No);
            }
        }
        Does::ShackEnds { next, .. } => {
            let (next, tqsl) = (*next, Tqsl::UploadsAll);
            without(&|c| c[i].does = Does::ProgramEnds { next });
            without(&|c| c[i].does = Does::ShackEnds { tqsl, next });
        }
        _ => {}
    }
    all
}

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut course: Course, rule: &str, on_the_disk: bool) -> Course {
    let still_breaks = |less: &Course| {
        let broken = played(less, on_the_disk).broken;
        broken.is_some_and(|broken| broken.rule == rule)
    };
    loop {
        let before = course.clone();
        let mut i = 0;
        while i < course.len() {
            match with_less(&course, i).into_iter().find(still_breaks) {
                Some(less) => course = less,
                None => i += 1,
            }
        }
        if course == before {
            return course;
        }
    }
}

fn is_on_the_disk(number: u64) -> bool {
    number.is_multiple_of(ON_THE_DISK)
}

/// The broken rule, and the course of this number cut down to what breaks it.
fn report(rule: &str, number: u64, times: usize) -> String {
    let course = cut_down(invent(number), rule, is_on_the_disk(number));
    let Played { broken, log, .. } = played(&course, is_on_the_disk(number));
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} of {COURSES} courses; the first, course {number}, cut down:\n  \
         {}\n  => {what}\n",
        log.join("\n  ")
    )
}

/// The log is the one thing the operator cannot make again. Whatever he, his OwnStations, another
/// program, TQSL and the end of the program do, and in whatever order, no QSO in his log may be lost
/// or changed or stand in the log of another callsign.
// Proves: TC-011-034
#[test]
fn whatever_happens_no_qso_in_the_log_is_lost_or_changed() {
    /// What came up in all courses, and for each broken rule the first course that breaks it and
    /// how many do.
    #[derive(Default)]
    struct All {
        came_up: BTreeMap<&'static str, u64>,
        broken: BTreeMap<String, (u64, usize)>,
    }
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(1);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let number = next.fetch_add(1, Ordering::Relaxed);
                if number > COURSES {
                    return;
                }
                let Played {
                    broken, came_up, ..
                } = played(&invent(number), is_on_the_disk(number));
                let mut all = all.lock().expect("no thread stops within the lock");
                for (what, times) in came_up {
                    *all.came_up.entry(what).or_default() += times;
                }
                if let Some(broken) = broken {
                    let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
                    *first = number.min(*first);
                    *times += 1;
                }
            });
        }
    });
    let All { came_up, broken } = all.into_inner().expect("no thread stops within the lock");
    let reports = broken.iter();
    let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times));
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "whatever happens, no QSO in the log may be lost or changed\n\n{}",
        reports.join("\n")
    );
    let mut too_seldom = MUST_COME_UP.to_vec();
    too_seldom.retain(|what| came_up.get(what).is_none_or(|times| *times < 20));
    assert!(
        too_seldom.is_empty(),
        "inconclusive: the courses test too little; fewer than 20 times came up: {}",
        too_seldom.join("; ")
    );
}

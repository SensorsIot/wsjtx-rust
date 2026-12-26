//! The inside of ShackLog's changes: their order, their waits for a locked file, and what a write
//! error leaves.

use std::cell::{Cell, RefCell};
use std::io::{self, Write};
use std::path::Path;
use std::rc::Rc;

use wsjt_rust_bandpicture::StationStatus;
use wsjt_rust_settings::{contest_table, CabrilloHeader, LoTWStationLocation, UDPTarget};
use wsjt_rust_shacktime::CurrentTimeMs;

use super::*;
use crate::adif_read;
use crate::callsign_logs::FILE_WAIT_MS;
use crate::limits::log_limits::LOTW_FIRST_PART_QSOS_MAX;
use crate::record::tests::record;
use crate::seams::{FileNotWritten, LinkOpening, ShackLogFile, UdpOpening};

#[derive(Clone, Copy, Default, PartialEq)]
enum Answer {
    #[default]
    Takes,
    Locked,
    Fails,
}

/// What the fakes answer and what they saw.
#[derive(Default)]
struct World {
    now: Cell<i64>,
    answer: Cell<Answer>,
    files: RefCell<BTreeMap<ShackLogFile, Vec<u8>>>,
    /// The callsign whose file refuses every write.
    refused: RefCell<Option<String>>,
    /// The writes taken: whether each created its file, and what it holds.
    writes: RefCell<Vec<(bool, Kept)>>,
    /// The form number of each write asked to keep a copy.
    copies: RefCell<Vec<i64>>,
    selected: RefCell<Option<(Contest, String)>>,
    /// The callsign of each station location, "Home".
    locations: RefCell<Vec<String>>,
    /// The arguments of each start of TQSL from its "-l" on.
    uploads: RefCell<Vec<Vec<OsString>>>,
    exit_code: Cell<Option<i32>>,
    /// The file TQSL was given last. It signs each QSO of it but those with a call of `left_out`.
    given: RefCell<String>,
    left_out: RefCell<Vec<String>>,
    /// What went out: QSOKept, the answers and the values told.
    out: RefCell<Vec<String>>,
}

#[derive(Clone)]
struct Fake(Rc<World>);

impl Fake {
    fn answer(&self) -> Result<(), StoreError> {
        match self.0.answer.get() {
            Answer::Takes => Ok(()),
            Answer::Locked => Err(StoreError::Locked),
            Answer::Fails => Err(StoreError::Failed(io::Error::other("refused"))),
        }
    }

    fn written(
        &self,
        created: bool,
        file: &ShackLogFile,
        content: &[u8],
    ) -> Result<(), StoreError> {
        self.answer()?;
        if self
            .0
            .refused
            .borrow()
            .clone()
            .map(ShackLogFile::OfCallsign)
            .as_ref()
            == Some(file)
        {
            return Err(StoreError::Failed(io::Error::other("refused")));
        }
        let mut files = self.0.files.borrow_mut();
        files.insert(file.clone(), content.to_vec());
        let read = kept::parse(content).expect("the log file as it is kept");
        self.0.writes.borrow_mut().push((created, read.kept));
        Ok(())
    }

    fn out(&self, text: String) {
        self.0.out.borrow_mut().push(text);
    }
}

impl StoreSeam for Fake {
    fn path(&self, file: &ShackLogFile) -> PathBuf {
        PathBuf::from(format!("{file:?}"))
    }
    fn callsigns(&mut self) -> Result<Vec<String>, StoreError> {
        let files = self.0.files.borrow();
        let of = |file: &ShackLogFile| match file {
            ShackLogFile::OfCallsign(callsign) => Some(callsign.clone()),
            ShackLogFile::WithoutCallsign => None,
        };
        Ok(files.keys().filter_map(of).collect())
    }
    fn read(&mut self, file: &ShackLogFile) -> Result<Option<Vec<u8>>, StoreError> {
        self.answer()?;
        Ok(self.0.files.borrow().get(file).cloned())
    }
    fn create(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.written(true, file, content)
    }
    fn replace(&mut self, file: &ShackLogFile, content: &[u8]) -> Result<(), StoreError> {
        self.written(false, file, content)
    }
    fn replace_with_copy(
        &mut self,
        file: &ShackLogFile,
        content: &[u8],
        form: i64,
    ) -> Result<(), StoreError> {
        self.0.copies.borrow_mut().push(form);
        self.replace(file, content)
    }
    fn keep_aside(&mut self, _: Option<&[u8]>) -> Result<(), StoreError> {
        unreachable!("no file without a callsign stands here")
    }
}

impl SettingsSeam for Fake {
    fn callsign(&self) -> String {
        CALLSIGN.into()
    }
    fn cabrillo_header(&self) -> CabrilloHeader {
        unreachable!("no Cabrillo file is asked for here")
    }
    fn udp_targets(&self) -> Vec<UDPTarget> {
        Vec::new()
    }
    fn tqsl_path(&self) -> Option<String> {
        None
    }
    fn lotw_station_locations(&self) -> Vec<LoTWStationLocation> {
        let of = |callsign: &String| LoTWStationLocation {
            callsign: callsign.clone(),
            name: "Home".into(),
        };
        self.0.locations.borrow().iter().map(of).collect()
    }
    fn selected_contest(&self) -> Option<Contest> {
        let selected = self.0.selected.borrow();
        selected.as_ref().map(|(contest, _)| contest.clone())
    }
    fn contest_selected_at(&self) -> Option<String> {
        let selected = self.0.selected.borrow();
        selected.as_ref().map(|(_, at)| at.clone())
    }
}

impl ShackSeam for Fake {
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
}

impl StationReportsSeam for Fake {
    fn station_statuses(&self) -> Vec<StationStatus> {
        Vec::new()
    }
}

impl ShackTimeSeam for Fake {
    fn current_time(&self) -> CurrentTimeMs {
        CurrentTimeMs(1_704_153_600_000)
    }
}

impl PassedTimeSeam for Fake {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.now.get())
    }
}

impl ControlsSeam for Fake {
    fn log_again_answer(&mut self, answer: LogAgainAnswer) {
        self.out(format!("again {}", answer.given));
    }
    fn qso_kept(&mut self, kept: QSOKept) {
        self.out(format!("kept {}", kept.qso.contact_id));
    }
}

impl ShackUISeam for Fake {
    fn cabrillo_file(&mut self, _: CabrilloFile) {}
    fn cabrillo_refused(&mut self, _: CabrilloRefused) {}
    fn adif_file(&mut self, file: ADIFFile) {
        self.out(format!("adif {}", file.text.matches("<eor>").count()));
    }
    fn import_result(&mut self, result: ImportResult) {
        let logs = counts(&result.callsign_log_counts);
        self.out(format!(
            "imported {} {}{logs}",
            result.added, result.present
        ));
    }
    fn import_refused(&mut self, refused: ImportRefused) {
        let logs = counts(&refused.callsign_log_counts);
        self.out(format!("import refused {:?}{logs}", refused.reason));
    }
}

impl ReadersSeam for Fake {
    fn changed(&mut self, value: ShackLogValue) {
        self.out(format!("{value:?}"));
    }
}

impl UdpSeam for Fake {
    fn open(&mut self, _: &LinkOpening) -> Box<dyn UdpOpening> {
        unreachable!("no UDPTarget is set here")
    }
}

impl TqslSeam for Fake {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        let mut from_location = command.arguments.clone();
        let at = from_location.iter().position(|a| a == "-l");
        from_location.drain(..at.expect("a station location"));
        self.0.uploads.borrow_mut().push(from_location);
        Ok(Box::new(self.clone()))
    }
}

impl TqslProcess for Fake {
    fn exit_code(&mut self) -> Option<i32> {
        self.0.exit_code.get()
    }
    fn end(&mut self) {}
}

impl UploadFileSeam for Fake {
    fn write(&mut self, text: &str) -> Result<PathBuf, FileNotWritten> {
        *self.0.given.borrow_mut() = text.to_owned();
        Ok(PathBuf::from("upload.adi"))
    }
    fn read_signed(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        assert_eq!(path, Path::new("upload.tq8"));
        let given = adif_read::read(self.0.given.borrow().as_bytes()).expect("the file given");
        let mut content = String::new();
        for fields in &given.records {
            let of = |name| adif_read::value(fields, name).unwrap_or_default();
            if !self
                .0
                .left_out
                .borrow()
                .iter()
                .any(|call| call == of("call"))
            {
                let (date, time) = (of("qso_date"), of("time_on"));
                content.push_str(&format!(
                    "<Rec_Type:8>tCONTACT<CALL:{}>{}<BAND:3>20M<QSO_DATE:8>{date}<QSO_TIME:{}>{time}<eor>",
                    of("call").len(),
                    of("call"),
                    time.len()
                ));
            }
        }
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        encoder.write_all(content.as_bytes())?;
        encoder.finish()
    }
    fn remove(&mut self, _: &Path) -> io::Result<()> {
        Ok(())
    }
}

impl RandomSeam for Fake {
    fn random_u32(&mut self) -> u32 {
        7
    }
}

/// The counts of each callsign log, as " <callsign> <added> <present>".
fn counts(counts: &[CallsignLogCount]) -> String {
    let of = |c: &CallsignLogCount| format!(" {} {} {}", c.callsign, c.added, c.present);
    counts.iter().map(of).collect()
}

/// The callsign of the shack.
const CALLSIGN: &str = "W1AW";

/// Puts the file of the callsign log of `callsign`, one record for each of `ids`.
fn put(world: &World, callsign: &str, ids: &[&str]) {
    let of = |id: &&str| {
        let mut record = record("DL1ABC", "20240101", "1200", id);
        record.station_callsign = Some(callsign.into());
        record
    };
    let kept = Kept {
        records: ids.iter().map(of).collect(),
        ..Kept::default()
    };
    put_text(world, callsign, &kept::render(&kept));
}

fn put_text(world: &World, callsign: &str, text: &str) {
    let file = ShackLogFile::OfCallsign(callsign.into());
    world.files.borrow_mut().insert(file, text.into());
}

/// The QSO of `qso` worked under `callsign`.
fn qso_of(callsign: &str, id: &str) -> CompletedQSO {
    let station_callsign = callsign.into();
    CompletedQSO {
        station_callsign,
        ..qso(id)
    }
}

/// A shack log at its start on `world`, its present file created.
fn started(world: &Rc<World>) -> ShackLog {
    let log = start(world);
    assert_eq!(writes(world), [(true, 0, 0, 1)]);
    world.writes.borrow_mut().clear();
    out(world);
    log
}

/// A shack log at its start on `world`.
fn start(world: &Rc<World>) -> ShackLog {
    let fake = Fake(world.clone());
    ShackLog::new(ShackLogSeams {
        settings: Box::new(fake.clone()),
        shack: Box::new(fake.clone()),
        station_reports: Box::new(fake.clone()),
        shack_time: Box::new(fake.clone()),
        passed_time: Box::new(fake.clone()),
        controls: Box::new(fake.clone()),
        shack_ui: Box::new(fake.clone()),
        readers: Box::new(fake.clone()),
        store: Box::new(fake.clone()),
        udp: Box::new(fake.clone()),
        tqsl: Box::new(fake.clone()),
        upload_file: Box::new(fake.clone()),
        random: Box::new(fake),
        program_version: "0.1".into(),
    })
}

/// `run` at `ms` of the passed time.
fn run_at(world: &World, log: &mut ShackLog, ms: i64) {
    world.now.set(ms);
    log.run();
}

/// A CompletedQSO of a contest, with a QSO exchange.
fn qso(id: &str) -> CompletedQSO {
    CompletedQSO {
        app_wsjtrust_contact_id: id.into(),
        call: "K1ABC".into(),
        gridsquare: None,
        mode: "FT8".into(),
        submode: None,
        rst_sent: None,
        rst_rcvd: None,
        qso_date: "20240101".into(),
        time_on: "120000".into(),
        qso_date_off: "20240101".into(),
        time_off: "120100".into(),
        band: Some("20m".into()),
        freq: None,
        station_callsign: "W1AW".into(),
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        operator: None,
        prop_mode: None,
        stx: Some("0001".into()),
        stx_string: Some("0001".into()),
        srx: None,
        srx_string: None,
        contest_id: None,
        class: None,
        arrl_sect: None,
        state: None,
    }
}

/// A log import of the QSO of `qso`, without its identity.
fn import() -> LogImport {
    LogImport {
        file: b"<call:5>K1ABC <qso_date:8>20240101 <time_on:4>1200 <mode:3>FT8 <band:3>20m <eor>"
            .to_vec(),
    }
}

/// The first shipped contest, selected at the hour `hour`.
fn selected(hour: u8) -> Option<(Contest, String)> {
    let contest = contest_table().remove(0);
    Some((contest, format!("2024-01-01T{hour:02}:00:00Z")))
}

fn select(world: &World, log: &mut ShackLog, selected: Option<(Contest, String)>) {
    *world.selected.borrow_mut() = selected;
    log.contest_selection_changed();
}

fn sent(log: &mut ShackLog, serial: i64) {
    log.contest_serial_sent(ContestSerialSent { serial });
}

/// The answers and values that went out since the last call.
fn out(world: &World) -> Vec<String> {
    std::mem::take(&mut *world.out.borrow_mut())
}

/// Of each write taken whether it created the file, its records, its contestSelections and its
/// nextContestSerial.
fn writes(world: &World) -> Vec<(bool, usize, usize, i64)> {
    let writes = world.writes.borrow();
    writes
        .iter()
        .map(|(created, kept)| {
            let serial = kept.next_contest_serial.expect("every write keeps it");
            (*created, kept.records.len(), kept.selections.len(), serial)
        })
        .collect()
}

#[test]
fn changes_that_wait_are_written_in_their_order_each_as_it_leaves_the_file() {
    let world = Rc::new(World::default());
    let mut log = started(&world);
    world.answer.set(Answer::Locked);
    log.completed_qso("A".into(), qso("id-1"));
    log.log_import(import());
    select(&world, &mut log, selected(0));
    sent(&mut log, 1);
    log.completed_qso("B".into(), qso("id-2"));
    assert_eq!(log.next_contest_serial(), 2);
    assert!(log.records().is_empty());
    world.answer.set(Answer::Takes);
    log.run();
    // The import finds the record before it present, so it writes nothing.
    assert_eq!(
        writes(&world),
        [
            (false, 1, 0, 1),
            (false, 1, 1, 1),
            (false, 1, 1, 2),
            (false, 2, 1, 2)
        ]
    );
    assert_eq!(
        out(&world),
        [
            "NextContestSerial",
            "kept id-1",
            "imported 0 1 W1AW 0 1",
            "kept id-2",
            "Records",
            "LogsWithoutStationLocation"
        ]
    );
}

#[test]
fn each_change_waits_for_the_locked_file_on_its_own() {
    let world = Rc::new(World::default());
    let mut log = started(&world);
    world.answer.set(Answer::Locked);
    log.completed_qso("A".into(), qso("id-1"));
    log.completed_qso("A".into(), qso("id-2"));
    run_at(&world, &mut log, FILE_WAIT_MS - 1);
    assert_eq!(log.not_logged_qsos().len(), 0);
    run_at(&world, &mut log, FILE_WAIT_MS);
    assert_eq!(log.not_logged_qsos().len(), 1);
    run_at(&world, &mut log, 2 * FILE_WAIT_MS - 1);
    assert_eq!(log.not_logged_qsos().len(), 1);
    world.answer.set(Answer::Takes);
    log.run();
    assert_eq!(log.not_logged_qsos().len(), 1);
    assert_eq!(log.records()[0].app_wsjtrust_contact_id, "id-2");
}

#[test]
fn what_comes_while_the_read_waits_is_taken_after_it() {
    let world = Rc::new(World::default());
    put(&world, CALLSIGN, &["id-0"]);
    world.answer.set(Answer::Locked);
    let mut log = start(&world);
    log.export_log(ExportLog);
    log.completed_qso("A".into(), qso("id-0"));
    log.completed_qso("A".into(), qso("id-1"));
    assert!(log.log_file_read().is_none() && out(&world).is_empty());
    world.answer.set(Answer::Takes);
    log.run();
    assert_eq!(log.log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(writes(&world), [(false, 2, 0, 1)]);
    assert_eq!(
        out(&world),
        [
            "adif 1",
            "kept id-1",
            "LogFileRead",
            "Records",
            "LogsWithoutStationLocation"
        ]
    );
}

#[test]
fn the_writes_of_a_file_of_an_earlier_form_ask_for_its_copy_until_one_succeeds() {
    let world = Rc::new(World::default());
    let text = kept::render(&Kept::default());
    let first_form = text.replace("<app_wsjtrust_form_number:1>4\n", "");
    assert_ne!(first_form, text);
    put_text(&world, CALLSIGN, &first_form);
    let mut log = start(&world);
    world.answer.set(Answer::Fails);
    log.completed_qso("A".into(), qso("id-1"));
    world.answer.set(Answer::Takes);
    log.completed_qso("A".into(), qso("id-2"));
    log.completed_qso("A".into(), qso("id-3"));
    assert_eq!(*world.copies.borrow(), [1, 1]);
    assert_eq!(writes(&world), [(false, 1, 0, 1), (false, 2, 0, 1)]);
}

#[test]
fn a_selection_and_a_serial_not_written_are_kept_with_the_next_write_which_creates_the_file() {
    let world = Rc::new(World::default());
    *world.refused.borrow_mut() = Some(CALLSIGN.into());
    let mut log = start(&world);
    select(&world, &mut log, selected(0));
    sent(&mut log, 4);
    *world.refused.borrow_mut() = None;
    log.run();
    assert_eq!(writes(&world), []);
    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(writes(&world), [(true, 1, 1, 5)]);
}

#[test]
fn a_serial_sent_below_the_next_one_changes_and_writes_nothing() {
    let world = Rc::new(World::default());
    *world.selected.borrow_mut() = selected(0);
    let mut log = start(&world);
    sent(&mut log, 8);
    sent(&mut log, 8);
    sent(&mut log, 3);
    assert_eq!(log.next_contest_serial(), 9);
    assert_eq!(
        writes(&world),
        [(true, 0, 0, 1), (false, 0, 1, 1), (false, 0, 1, 9)]
    );
}

#[test]
fn the_serial_begins_anew_at_a_selection_and_not_at_its_end_or_when_taken_up_at_the_start() {
    let world = Rc::new(World::default());
    let mut log = start(&world);
    select(&world, &mut log, selected(0));
    sent(&mut log, 6);
    log.contest_selection_changed();
    assert_eq!(log.next_contest_serial(), 7);
    let taken_up = start(&world);
    assert_eq!(taken_up.next_contest_serial(), 7);
    let writes_before = writes(&world).len();
    select(&world, &mut log, None);
    assert_eq!(log.next_contest_serial(), 7);
    assert_eq!(writes(&world).len(), writes_before, "an end writes nothing");
    assert_eq!(
        start(&world).next_contest_serial(),
        1,
        "no contest selected"
    );
    select(&world, &mut log, selected(1));
    assert_eq!(log.next_contest_serial(), 1);
    assert_eq!(writes(&world).last(), Some(&(false, 0, 1, 1)));
}

#[test]
fn a_contest_selected_at_the_start_counts_only_where_the_log_does_not_know_its_moment() {
    let world = Rc::new(World::default());
    *world.selected.borrow_mut() = selected(0);
    let mut log = start(&world);
    sent(&mut log, 6);
    assert_eq!(start(&world).next_contest_serial(), 7);
    *world.selected.borrow_mut() = selected(1);
    assert_eq!(start(&world).next_contest_serial(), 1);
}

#[test]
fn a_qso_handed_again_while_its_first_waits_is_judged_at_its_turn() {
    for (answer, logged, not_logged) in [(Answer::Takes, 1, 0), (Answer::Fails, 0, 2)] {
        let world = Rc::new(World::default());
        let mut log = start(&world);
        world.answer.set(Answer::Locked);
        log.completed_qso("A".into(), qso("id-1"));
        log.completed_qso("A".into(), qso("id-1"));
        world.answer.set(answer);
        log.run();
        assert_eq!(log.records().len(), logged);
        assert_eq!(log.not_logged_qsos().len(), not_logged);
    }
}

#[test]
fn a_marking_not_written_leaves_the_records_not_yet_sent() {
    for (answer, sent) in [(Answer::Takes, "Y"), (Answer::Fails, "N")] {
        let world = Rc::new(World::default());
        world.locations.borrow_mut().push(CALLSIGN.into());
        let mut log = start(&world);
        log.completed_qso("A".into(), qso("id-1"));
        log.shack_ends();
        assert!(!log.lotw_upload_done());
        world.answer.set(answer);
        world.exit_code.set(Some(0));
        log.run();
        assert!(!log.lotw_upload_done(), "the second run goes on");
        log.run();
        assert!(log.lotw_upload_done());
        assert_eq!(log.records()[0].lotw_qsl_sent, sent);
    }
}

#[test]
fn a_failed_upload_tells_no_change_of_the_records() {
    let world = Rc::new(World::default());
    world.locations.borrow_mut().push(CALLSIGN.into());
    let mut log = start(&world);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    out(&world);
    world.exit_code.set(Some(1));
    log.run();
    assert_eq!(out(&world), ["LotwUploadDone", "LotwUploadFailures"]);
}

#[test]
fn a_qso_goes_to_the_log_of_the_callsign_it_was_worked_under() {
    let world = Rc::new(World::default());
    let mut log = started(&world);
    log.completed_qso("A".into(), qso_of("k1abc", "id-1"));
    log.completed_qso("A".into(), qso_of("", "id-2"));
    assert!(log.records().is_empty());
    let not_logged = log.not_logged_qsos();
    assert_eq!(not_logged.len(), 1);
    assert_eq!(not_logged[0].contact_id, "id-2");
    let files = world.files.borrow();
    let other = &files[&ShackLogFile::OfCallsign("K1ABC".into())];
    assert_eq!(kept::parse(other).unwrap().kept.records.len(), 1);
}

#[test]
fn each_log_with_a_station_location_is_uploaded_once_the_one_before_it_has_ended() {
    let world = Rc::new(World::default());
    put(&world, CALLSIGN, &["id-1"]);
    put(&world, "DL1ABC", &["id-2", "id-3"]);
    put(&world, "K1ABC", &["id-4"]);
    *world.locations.borrow_mut() = vec!["w1aw".into(), "DL1ABC".into()];
    let mut log = start(&world);
    log.shack_ends();
    let of = |callsign: &str| -> Vec<OsString> {
        [
            "-l",
            "Home",
            "-c",
            callsign,
            "-o",
            "upload.tq8",
            "upload.adi",
        ]
        .map(OsString::from)
        .to_vec()
    };
    assert_eq!(*world.uploads.borrow(), [of("DL1ABC")]);
    world.exit_code.set(Some(1));
    log.run();
    assert_eq!(*world.uploads.borrow(), [of("DL1ABC"), of(CALLSIGN)]);
    assert!(!log.lotw_upload_done());
    log.run();
    assert!(log.lotw_upload_done());
    let failures = log.lotw_upload_failures();
    let of: Vec<_> = failures
        .iter()
        .map(|f| (&f.callsign[..], f.not_sent))
        .collect();
    assert_eq!(of, [("DL1ABC", 2), (CALLSIGN, 1)]);
    let without = log.logs_without_station_location();
    assert_eq!(without.len(), 1);
    assert_eq!(
        (&without[0].callsign[..], without[0].not_sent),
        ("K1ABC", 1)
    );
}

/// A world with a station location for the shack's callsign and these QSOs in its log, all of the
/// same start.
fn world_with(ids: usize) -> Rc<World> {
    let world = Rc::new(World::default());
    let ids: Vec<String> = (0..ids).map(|n| format!("id-{n}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    put(&world, CALLSIGN, &ids);
    world.locations.borrow_mut().push(CALLSIGN.into());
    world
}

/// Runs the shack log until the uploads are done, at most `runs` times.
fn finish(log: &mut ShackLog, runs: usize) {
    for _ in 0..runs {
        log.run();
    }
    assert!(log.lotw_upload_done());
}

#[test]
fn a_part_not_written_ends_its_upload_alone() {
    let world = world_with(LOTW_FIRST_PART_QSOS_MAX + 1);
    put(&world, "DL1ABC", &["id-a", "id-b"]);
    world.locations.borrow_mut().push("DL1ABC".into());
    *world.refused.borrow_mut() = Some("DL1ABC".into());
    let mut log = start(&world);
    log.shack_ends();
    world.exit_code.set(Some(0));
    // Two runs of TQSL for DL1ABC, and two for each of the two parts of the other log.
    finish(&mut log, 6);
    assert_eq!(world.uploads.borrow().len(), 6);
    assert!(log.records().iter().all(is_sent));
    assert_eq!(log.lotw_upload_failures(), []);
}

#[test]
fn the_time_of_an_upload_counts_from_its_first_run_and_the_parts_before_its_end_stay_sent() {
    let world = world_with(LOTW_FIRST_PART_QSOS_MAX + 1);
    let mut log = start(&world);
    log.shack_ends();
    world.exit_code.set(Some(0));
    run_at(&world, &mut log, 1000);
    run_at(&world, &mut log, LOTW_UPLOAD_MAX_MS - 1);
    world.exit_code.set(None);
    log.run();
    assert!(!log.lotw_upload_done());
    run_at(&world, &mut log, LOTW_UPLOAD_MAX_MS);
    assert!(log.lotw_upload_done());
    let failures = log.lotw_upload_failures();
    assert_eq!(failures[0].cause, LoTWUploadCause::TimeLimit);
    assert_eq!(failures[0].not_sent, 1);
}

#[test]
fn no_run_begins_once_the_time_of_the_upload_is_over() {
    let world = world_with(LOTW_FIRST_PART_QSOS_MAX + 1);
    let mut log = start(&world);
    log.shack_ends();
    world.exit_code.set(Some(0));
    log.run();
    // LoTW took the first part, but its end is seen late, as after a sleep of the PC.
    run_at(&world, &mut log, LOTW_UPLOAD_MAX_MS);
    assert!(log.lotw_upload_done());
    assert_eq!(world.uploads.borrow().len(), 2);
    assert_eq!(log.lotw_upload_failures()[0].not_sent, 1);
}

#[test]
fn a_qso_left_out_is_told_only_while_its_callsign_has_a_station_location() {
    let world = world_with(1);
    world.left_out.borrow_mut().push("DL1ABC".into());
    let mut log = start(&world);
    log.completed_qso("A".into(), qso("id-b"));
    log.shack_ends();
    out(&world);
    world.exit_code.set(Some(9));
    log.run();
    world.exit_code.set(Some(0));
    log.run();
    let told = ["LotwUploadDone", "LotwNotSigned", "LotwNotSignedQSOs"];
    assert_eq!(out(&world), [&["Records"][..], &told].concat());
    assert_eq!(log.lotw_not_signed()[0].count, 1);
    let shown = log.lotw_not_signed_qsos();
    assert_eq!(
        (&shown[0].call[..], shown[0].band.as_deref()),
        ("DL1ABC", Some("20m"))
    );

    world.locations.borrow_mut().clear();
    log.run();
    let told = [
        "LogsWithoutStationLocation",
        "LotwNotSigned",
        "LotwNotSignedQSOs",
    ];
    assert_eq!(out(&world), told);
    assert!(log.lotw_not_signed().is_empty() && log.lotw_not_signed_qsos().is_empty());
}

#[test]
fn a_write_error_of_an_import_names_the_logs_written_before_it() {
    let world = Rc::new(World::default());
    *world.refused.borrow_mut() = Some("K1ABC".into());
    let mut log = started(&world);
    let file = ["DL1ABC", "K1ABC", "W1AW"]
        .map(|callsign| {
            let text = String::from_utf8(import().file).unwrap();
            let named = format!("<station_callsign:{}>{callsign} <eor>", callsign.len());
            text.replace("<eor>", &named)
        })
        .concat();
    log.log_import(LogImport { file: file.into() });
    assert_eq!(
        out(&world),
        [
            "import refused WriteError DL1ABC 1 0",
            "LogsWithoutStationLocation"
        ]
    );
    assert!(log.records().is_empty());
}

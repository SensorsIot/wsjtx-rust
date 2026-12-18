//! The inside of ShackLog's changes: their order, their waits for a locked file, and what a write
//! error leaves.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::Path;
use std::rc::Rc;

use wstx_bandpicture::StationStatus;
use wstx_settings::{contest_table, CabrilloHeader, Contest, RunDirectory, UDPTarget};
use wstx_shacktime::CurrentTimeMs;

use super::*;
use crate::record::tests::record;
use crate::seams::{FileNotWritten, LinkOpening, UdpOpening};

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
    file: RefCell<Option<Vec<u8>>>,
    /// The writes taken: whether each created the file, and what it holds.
    writes: RefCell<Vec<(bool, Kept)>>,
    selected: RefCell<Vec<(Contest, String)>>,
    exit_code: Cell<Option<i32>>,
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

    fn written(&self, created: bool, content: &[u8]) -> Result<(), StoreError> {
        self.answer()?;
        *self.0.file.borrow_mut() = Some(content.to_vec());
        let kept = kept::parse(content).expect("the log file as it is kept");
        self.0.writes.borrow_mut().push((created, kept));
        Ok(())
    }

    fn out(&self, text: String) {
        self.0.out.borrow_mut().push(text);
    }
}

impl StoreSeam for Fake {
    fn read(&mut self) -> Result<Option<Vec<u8>>, StoreError> {
        self.answer()?;
        Ok(self.0.file.borrow().clone())
    }
    fn create(&mut self, content: &[u8]) -> Result<(), StoreError> {
        self.written(true, content)
    }
    fn replace(&mut self, content: &[u8]) -> Result<(), StoreError> {
        self.written(false, content)
    }
}

impl SettingsSeam for Fake {
    fn callsign(&self) -> String {
        "W1AW".into()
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
    fn lotw_station_location(&self) -> Option<String> {
        Some("Home".into())
    }
    fn run_directory(&self) -> RunDirectory {
        unreachable!("the entry point alone reads it")
    }
}

impl ShackSeam for Fake {
    fn selected_contests(&self) -> Vec<Contest> {
        let selected = self.0.selected.borrow();
        selected
            .iter()
            .map(|(contest, _)| contest.clone())
            .collect()
    }
    fn contest_selected_at(&self) -> Vec<String> {
        let selected = self.0.selected.borrow();
        selected.iter().map(|(_, at)| at.clone()).collect()
    }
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
        self.out(format!("imported {} {}", result.added, result.present));
    }
    fn import_refused(&mut self, refused: ImportRefused) {
        self.out(format!("import refused {:?}", refused.reason));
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
    fn start(&mut self, _: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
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
    fn write(&mut self, _: &str) -> Result<PathBuf, FileNotWritten> {
        Ok(PathBuf::from("upload.adi"))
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
        app_wstxrust_contact_id: id.into(),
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

fn select(world: &World, log: &mut ShackLog) {
    let contest = contest_table().remove(0);
    *world.selected.borrow_mut() = vec![(contest, "2024-01-01T00:00:00Z".into())];
    log.contest_selection_changed();
}

/// The answers and values that went out since the last call.
fn out(world: &World) -> Vec<String> {
    std::mem::take(&mut *world.out.borrow_mut())
}

/// The records and the contestSelections of each write taken, and whether it created the file.
fn writes(world: &World) -> Vec<(bool, usize, usize)> {
    let writes = world.writes.borrow();
    writes
        .iter()
        .map(|(created, kept)| (*created, kept.records.len(), kept.selections.len()))
        .collect()
}

#[test]
fn changes_that_wait_are_written_in_their_order_each_as_it_leaves_the_file() {
    let world = Rc::new(World::default());
    let mut log = start(&world);
    out(&world);
    world.answer.set(Answer::Locked);
    log.completed_qso("A".into(), qso("id-1"));
    log.log_import(import());
    select(&world, &mut log);
    log.completed_qso("B".into(), qso("id-2"));
    assert!(log.records().is_empty());
    world.answer.set(Answer::Takes);
    log.run();
    // The import finds the record before it present, so it writes nothing.
    assert_eq!(writes(&world), [(true, 1, 0), (false, 1, 1), (false, 2, 1)]);
    assert_eq!(
        out(&world),
        [
            "NextContestSerial",
            "NextContestSerial",
            "NextContestSerial",
            "kept id-1",
            "imported 0 1",
            "kept id-2",
            "Records"
        ]
    );
}

#[test]
fn each_change_waits_for_the_locked_file_on_its_own() {
    let world = Rc::new(World::default());
    let mut log = start(&world);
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
    assert_eq!(log.records()[0].app_wstxrust_contact_id, "id-2");
}

#[test]
fn what_comes_while_the_read_waits_is_taken_after_it() {
    let world = Rc::new(World::default());
    let kept = Kept {
        records: vec![record("DL1ABC", "20240101", "1200", "id-0")],
        ..Kept::default()
    };
    *world.file.borrow_mut() = Some(kept::render(&kept).into_bytes());
    world.answer.set(Answer::Locked);
    let mut log = start(&world);
    log.export_log(ExportLog);
    log.completed_qso("A".into(), qso("id-0"));
    log.completed_qso("A".into(), qso("id-1"));
    assert!(log.log_file_read().is_none() && out(&world).is_empty());
    world.answer.set(Answer::Takes);
    log.run();
    assert_eq!(log.log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(writes(&world), [(false, 2, 0)]);
    assert_eq!(
        out(&world),
        [
            "adif 1",
            "kept id-1",
            "LogFileRead",
            "Records",
            "NextContestSerial"
        ]
    );
}

#[test]
fn a_read_locked_beyond_the_wait_is_a_read_error() {
    let world = Rc::new(World::default());
    world.answer.set(Answer::Locked);
    let mut log = start(&world);
    run_at(&world, &mut log, FILE_WAIT_MS - 1);
    assert_eq!(log.log_file_read(), None);
    run_at(&world, &mut log, FILE_WAIT_MS);
    assert_eq!(log.log_file_read(), Some(LogFileRead::ReadError));
}

#[test]
fn a_selection_not_written_is_kept_with_the_next_write_which_creates_the_file() {
    let world = Rc::new(World::default());
    let mut log = start(&world);
    world.answer.set(Answer::Fails);
    select(&world, &mut log);
    world.answer.set(Answer::Takes);
    log.run();
    assert_eq!(writes(&world), []);
    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(writes(&world), [(true, 1, 1)]);
}

#[test]
fn a_qso_handed_again_while_its_first_waits_counts_once_and_is_judged_at_its_turn() {
    for (answer, logged, not_logged) in [(Answer::Takes, 1, 0), (Answer::Fails, 0, 2)] {
        let world = Rc::new(World::default());
        let mut log = start(&world);
        world.answer.set(Answer::Locked);
        log.completed_qso("A".into(), qso("id-1"));
        log.completed_qso("A".into(), qso("id-1"));
        assert_eq!(log.next_contest_serial(), 2);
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
        let mut log = start(&world);
        log.completed_qso("A".into(), qso("id-1"));
        log.shack_ends();
        assert!(!log.lotw_upload_done());
        world.answer.set(answer);
        world.exit_code.set(Some(0));
        log.run();
        assert!(log.lotw_upload_done());
        assert_eq!(log.records()[0].lotw_qsl_sent, sent);
    }
}

#[test]
fn a_failed_upload_tells_no_change_of_the_records() {
    let world = Rc::new(World::default());
    let mut log = start(&world);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    out(&world);
    world.exit_code.set(Some(1));
    log.run();
    assert_eq!(out(&world), ["LotwUploadDone", "LotwUploadFailure"]);
}

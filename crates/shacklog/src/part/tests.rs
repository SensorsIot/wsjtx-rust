//! The inside of ShackLog's keeping: how the kept file is written, tried again and given up, and
//! the upload's end.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wstx_bandpicture::StationStatus;
use wstx_settings::{CabrilloHeader, Contest, RunDirectory, UDPTarget};
use wstx_shacktime::CurrentTimeMs;

use super::*;
use crate::port::{ADIFFile, CabrilloFile, ImportRefused, ImportResult, LogAgainAnswer};
use crate::seams::{FileNotWritten, LinkOpening, UdpLink, UdpOpening};

/// What the fakes saw and how they answer.
#[derive(Default)]
struct World {
    now: Cell<i64>,
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    refuse_store: Cell<bool>,
    calls: RefCell<Vec<String>>,
    kept: RefCell<Vec<QSOKept>>,
    results: RefCell<Vec<String>>,
    location: RefCell<Option<String>>,
    exit_code: Cell<Option<i32>>,
    tqsl_ended: Cell<bool>,
    told: RefCell<Vec<ShackLogValue>>,
}

type Shared = Rc<World>;

struct Settings(Shared, bool);
impl SettingsSeam for Settings {
    fn callsign(&self) -> String {
        "W1AW".into()
    }
    fn cabrillo_header(&self) -> CabrilloHeader {
        unreachable!("no contest is selected here")
    }
    fn udp_targets(&self) -> Vec<UDPTarget> {
        Vec::new()
    }
    fn tqsl_path(&self) -> Option<String> {
        None
    }
    fn lotw_station_location(&self) -> Option<String> {
        self.0.location.borrow().clone()
    }
    fn run_directory(&self) -> RunDirectory {
        RunDirectory {
            path: None,
            missing: self.1,
        }
    }
}

struct Shack;
impl ShackSeam for Shack {
    fn selected_contests(&self) -> Vec<Contest> {
        Vec::new()
    }
    fn contest_selected_at(&self) -> Vec<String> {
        Vec::new()
    }
    fn auto_on_at_stations(&self) -> Vec<bool> {
        vec![false]
    }
}

struct Reports;
impl StationReportsSeam for Reports {
    fn station_statuses(&self) -> Vec<StationStatus> {
        Vec::new()
    }
}

struct Clock(Shared);
impl ShackTimeSeam for Clock {
    fn current_time(&self) -> CurrentTimeMs {
        // Midnight UTC at the start of the UTC day 20240102.
        CurrentTimeMs(1_704_153_600_000)
    }
}
impl PassedTimeSeam for Clock {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.now.get())
    }
}

struct Controls(Shared);
impl ControlsSeam for Controls {
    fn log_again_answer(&mut self, answer: LogAgainAnswer) {
        self.0
            .results
            .borrow_mut()
            .push(format!("again {}", answer.given));
    }
    fn qso_kept(&mut self, qso_kept: QSOKept) {
        self.0.kept.borrow_mut().push(qso_kept);
    }
}

struct Ui(Shared);
impl ShackUISeam for Ui {
    fn cabrillo_file(&mut self, _: CabrilloFile) {
        self.0.results.borrow_mut().push("cabrillo".into());
    }
    fn cabrillo_refused(&mut self, refused: CabrilloRefused) {
        self.0
            .results
            .borrow_mut()
            .push(format!("refused {:?}", refused.refusal_reason));
    }
    fn adif_file(&mut self, file: ADIFFile) {
        let records = file.text.matches("<eor>").count();
        self.0.results.borrow_mut().push(format!("adif {records}"));
    }
    fn import_result(&mut self, r: ImportResult) {
        self.0.results.borrow_mut().push(format!(
            "imported {} {} {}",
            r.added, r.present, r.confirmed
        ));
    }
    fn import_refused(&mut self, r: ImportRefused) {
        self.0
            .results
            .borrow_mut()
            .push(format!("import refused {:?}", r.reason));
    }
    fn log_failed(&mut self, failed: LogFailed) {
        let what = match failed.request {
            LogFileRequest::ExportLog(_) => "export",
            LogFileRequest::LogImport(_) => "import",
        };
        self.0.results.borrow_mut().push(format!("failed {what}"));
    }
}

struct Readers(Shared);
impl ReadersSeam for Readers {
    fn changed(&mut self, value: ShackLogValue) {
        self.0.told.borrow_mut().push(value);
    }
}

struct Store(Shared);
impl Store {
    fn call(&self, call: String) -> io::Result<()> {
        self.0.calls.borrow_mut().push(call);
        if self.0.refuse_store.get() {
            Err(io::Error::other("refused"))
        } else {
            Ok(())
        }
    }
}
impl StoreSeam for Store {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.call(format!("read {name}"))?;
        Ok(self.0.files.borrow().get(name).cloned())
    }
    fn write(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        self.call(format!("write {name}"))?;
        self.0
            .files
            .borrow_mut()
            .insert(name.into(), content.to_vec());
        Ok(())
    }
    fn append(&mut self, name: &str, content: &[u8]) -> io::Result<()> {
        self.call(format!("append {name}"))?;
        match self.0.files.borrow_mut().get_mut(name) {
            Some(file) => {
                file.extend_from_slice(content);
                Ok(())
            }
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }
    fn replace(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.call(format!("replace {from}"))?;
        let mut files = self.0.files.borrow_mut();
        let content = files.remove(from).expect("written before");
        files.insert(to.into(), content);
        Ok(())
    }
    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.call(format!("remove {name}"))?;
        self.0.files.borrow_mut().remove(name);
        Ok(())
    }
}

struct NoUdp;
impl UdpSeam for NoUdp {
    fn open(&mut self, _: &LinkOpening) -> Box<dyn UdpOpening> {
        Box::new(NoUdp)
    }
}
impl UdpOpening for NoUdp {
    fn ended(&mut self) -> Option<io::Result<Box<dyn UdpLink>>> {
        Some(Err(io::Error::other("no network here")))
    }
}

struct Tqsl(Shared);
struct Process(Shared);
impl TqslSeam for Tqsl {
    fn start(&mut self, command: &TqslCommand) -> io::Result<Box<dyn TqslProcess>> {
        assert_eq!(command.program, TqslProgram::SearchPath);
        Ok(Box::new(Process(self.0.clone())))
    }
}
impl TqslProcess for Process {
    fn exit_code(&mut self) -> Option<i32> {
        self.0.exit_code.get()
    }
    fn end(&mut self) {
        self.0.tqsl_ended.set(true);
    }
}

struct UploadFile(Shared);
impl UploadFileSeam for UploadFile {
    fn write(&mut self, _: &str) -> Result<PathBuf, FileNotWritten> {
        self.0.calls.borrow_mut().push("upload written".into());
        Ok(PathBuf::from("upload.adi"))
    }
    fn remove(&mut self, _: &Path) -> io::Result<()> {
        self.0.calls.borrow_mut().push("upload removed".into());
        Ok(())
    }
}

struct Random;
impl RandomSeam for Random {
    fn random_u32(&mut self) -> u32 {
        7
    }
}

fn shack_log(world: &Shared, missing: bool) -> ShackLog {
    ShackLog::new(ShackLogSeams {
        settings: Box::new(Settings(world.clone(), missing)),
        shack: Box::new(Shack),
        station_reports: Box::new(Reports),
        shack_time: Box::new(Clock(world.clone())),
        passed_time: Box::new(Clock(world.clone())),
        controls: Box::new(Controls(world.clone())),
        shack_ui: Box::new(Ui(world.clone())),
        readers: Box::new(Readers(world.clone())),
        store: Box::new(Store(world.clone())),
        udp: Box::new(NoUdp),
        tqsl: Box::new(Tqsl(world.clone())),
        upload_file: Box::new(UploadFile(world.clone())),
        random: Box::new(Random),
        program_version: "0.1".into(),
    })
}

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
        freq: Some("14.074".into()),
        station_callsign: "W1AW".into(),
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        operator: None,
        prop_mode: None,
        stx: None,
        stx_string: None,
        srx: None,
        srx_string: None,
        contest_id: None,
        class: None,
        arrl_sect: None,
        state: None,
    }
}

fn calls(world: &Shared) -> Vec<String> {
    std::mem::take(&mut *world.calls.borrow_mut())
}

fn results(world: &Shared) -> Vec<String> {
    std::mem::take(&mut *world.results.borrow_mut())
}

fn advance(world: &Shared, log: &mut ShackLog, ms: i64) {
    world.now.set(world.now.get() + ms);
    log.run();
}

#[test]
fn the_first_record_writes_the_file_whole_then_records_are_appended() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    assert!(log.log_ready());
    assert_eq!(
        calls(&world),
        ["read wstx-shacklog.adi", "read wstx-shacklog.kept"]
    );
    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(
        calls(&world),
        [
            "read wstx-shacklog.adi",
            "write wstx-shacklog.adi.new",
            "replace wstx-shacklog.adi.new",
            "write wstx-shacklog.kept"
        ]
    );
    log.completed_qso("A".into(), qso("id-2"));
    log.completed_qso("B".into(), qso("ID-2"));
    assert_eq!(calls(&world), ["append wstx-shacklog.adi"]);
    assert_eq!(world.kept.borrow().len(), 2);
    assert_eq!(log.records().len(), 2);

    // The next run reads back what was kept.
    let again = shack_log(&world, false);
    assert_eq!(again.records(), log.records());
    assert_eq!(again.records()[0].lotw_qsl_sent, "N");
}

fn told(world: &Shared) -> Vec<ShackLogValue> {
    std::mem::take(&mut *world.told.borrow_mut())
}

#[test]
fn the_values_new_changes_go_out_to_the_readers() {
    // A read that ends in `new`, also in a run without a runDirectory.
    for missing in [false, true] {
        let world = Shared::default();
        shack_log(&world, missing);
        assert_eq!(
            told(&world),
            [ShackLogValue::LogReady, ShackLogValue::Records]
        );
    }
    // A kept file that cannot be used.
    let world = Shared::default();
    world
        .files
        .borrow_mut()
        .insert(KEPT_MARK.into(), KEPT_MARK_TEXT.to_vec());
    shack_log(&world, false);
    assert_eq!(told(&world), [ShackLogValue::FileUsable]);
    // A read the store refuses changes nothing in `new`; its end is told in the `run` that
    // ends it.
    let world = Shared::default();
    world.refuse_store.set(true);
    let mut log = shack_log(&world, false);
    assert!(told(&world).is_empty());
    world.refuse_store.set(false);
    advance(&world, &mut log, 100);
    assert_eq!(
        told(&world),
        [ShackLogValue::LogReady, ShackLogValue::Records]
    );
}

#[test]
fn a_refused_keeping_delays_then_gives_up_after_the_retry_time() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    world.refuse_store.set(true);
    log.completed_qso("A".into(), qso("id-1"));
    assert!(log.saving());
    assert_eq!(
        log.blocked_qso().map(|q| q.contact_id.as_str()),
        Some("id-1")
    );
    advance(&world, &mut log, RETRY_MS - 1);
    assert!(log.given_up_qsos().is_empty());
    advance(&world, &mut log, 1);
    assert!(!log.saving());
    assert_eq!(log.given_up_qsos().len(), 1);
    log.close_not_logged(CloseNotLogged {
        contact_id: "id-1".into(),
    });
    assert!(log.given_up_qsos().is_empty());
}

#[test]
fn a_refused_append_is_followed_by_a_whole_write() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    world.refuse_store.set(true);
    log.completed_qso("A".into(), qso("id-2"));
    world.refuse_store.set(false);
    calls(&world);
    advance(&world, &mut log, 100);
    assert_eq!(
        calls(&world),
        [
            "read wstx-shacklog.adi",
            "write wstx-shacklog.adi.new",
            "replace wstx-shacklog.adi.new"
        ]
    );
    assert_eq!(log.records().len(), 2);
    assert!(log.blocked_qso().is_none());
}

#[test]
fn a_read_refused_for_the_retry_time_leaves_the_file_unusable() {
    let world = Shared::default();
    world.refuse_store.set(true);
    let mut log = shack_log(&world, false);
    assert!(!log.log_ready() && log.file_usable());
    advance(&world, &mut log, RETRY_MS);
    assert!(!log.log_ready() && !log.file_usable());
    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(log.given_up_qsos().len(), 1);
}

#[test]
fn a_kept_file_gone_from_a_marked_folder_is_unusable() {
    let world = Shared::default();
    world
        .files
        .borrow_mut()
        .insert(KEPT_MARK.into(), KEPT_MARK_TEXT.to_vec());
    let log = shack_log(&world, false);
    assert!(!log.file_usable());
}

#[test]
fn a_missing_run_directory_calls_no_store() {
    let world = Shared::default();
    let mut log = shack_log(&world, true);
    assert!(log.log_ready());
    log.completed_qso("A".into(), qso("id-1"));
    log.export_log(ExportLog);
    assert_eq!(log.given_up_qsos().len(), 1);
    assert_eq!(results(&world), ["failed export"]);
    assert!(calls(&world).is_empty());
}

#[test]
fn log_again_gives_the_stations_last_record() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.log_again(LogAgain {
        station_letter: "A".into(),
    });
    log.completed_qso("A".into(), qso("id-1"));
    log.log_again(LogAgain {
        station_letter: "A".into(),
    });
    assert_eq!(results(&world), ["again false", "again true"]);
}

#[test]
fn an_export_reads_the_kept_file() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.export_log(ExportLog);
    assert_eq!(results(&world), ["adif 1"]);
}

#[test]
fn an_import_waits_for_nothing_when_nothing_is_saved() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.log_import(LogImport {
        file: b"<call:5>K1ABC <qso_date:8>20240101 <time_on:4>1201 <mode:3>FT8 \
                <band:3>20m <lotw_qsl_rcvd:1>Y <eor>"
            .to_vec(),
    });
    assert_eq!(results(&world), ["imported 0 1 1"]);
    assert_eq!(log.records()[0].lotw_qsl_rcvd.as_deref(), Some("Y"));
    log.shack_ends();
    log.log_import(LogImport { file: Vec::new() });
    assert_eq!(results(&world), ["import refused ShackClosing"]);
}

#[test]
fn the_upload_marks_the_records_sent_when_tqsl_takes_them() {
    let world = Shared::default();
    *world.location.borrow_mut() = Some("Home".into());
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    assert!(!log.lotw_upload_done());
    world.exit_code.set(Some(9));
    advance(&world, &mut log, 100);
    assert!(log.lotw_upload_done());
    assert_eq!(log.lotw_upload_failure(), None);
    assert_eq!(log.records()[0].lotw_qsl_sent, "Y");
    assert_eq!(log.records()[0].lotw_qslsdate.as_deref(), Some("20240102"));
    assert!(calls(&world).contains(&"upload removed".to_owned()));
}

#[test]
fn an_upload_beyond_its_time_limit_is_ended_and_kept_as_failed() {
    let world = Shared::default();
    *world.location.borrow_mut() = Some("Home".into());
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    advance(&world, &mut log, LOTW_UPLOAD_MAX_MS - 1);
    assert!(!log.lotw_upload_done());
    advance(&world, &mut log, 1);
    assert!(world.tqsl_ended.get());
    assert!(log.lotw_upload_done());
    let failure = Some(LoTWUploadFailure {
        cause: LoTWUploadCause::TimeLimit,
        not_sent: 1,
    });
    assert_eq!(log.lotw_upload_failure(), failure);
    assert_eq!(shack_log(&world, false).lotw_upload_failure(), failure);
}

#[test]
fn no_location_ends_the_upload_at_once() {
    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    assert!(log.lotw_upload_done());
}

/// A log import of one record the shack log does not hold.
fn new_record_import() -> LogImport {
    LogImport {
        file: b"<call:5>G4XYZ <qso_date:8>20240105 <time_on:4>1201 <mode:3>FT8 <eor>".to_vec(),
    }
}

/// A shack log that holds one record, whose records kept are then removed from the folder.
fn records_kept_gone(world: &Shared) -> ShackLog {
    let mut log = shack_log(world, false);
    log.completed_qso("A".into(), qso("id-1"));
    world.files.borrow_mut().remove(LOG_FILE);
    calls(world);
    log
}

/// A shack log kept without a record, whose records kept are then removed from the folder.
fn empty_records_kept_gone(world: &Shared) -> ShackLog {
    world
        .files
        .borrow_mut()
        .insert(LOG_FILE.into(), kept::render(&[], &[], None).into_bytes());
    world
        .files
        .borrow_mut()
        .insert(KEPT_MARK.into(), KEPT_MARK_TEXT.to_vec());
    let log = shack_log(world, false);
    assert!(log.log_ready() && log.records().is_empty());
    world.files.borrow_mut().remove(LOG_FILE);
    calls(world);
    log
}

/// The calls that create, write or replace the records kept.
fn writes(world: &Shared) -> Vec<String> {
    calls(world)
        .into_iter()
        .filter(|c| !c.starts_with("read ") && c != "append wstx-shacklog.adi")
        .collect()
}

#[test]
fn records_kept_gone_delay_a_record_added_then_give_it_up_and_write_nothing() {
    let world = Shared::default();
    let mut log = records_kept_gone(&world);
    log.completed_qso("A".into(), qso("id-2"));
    assert_eq!(
        log.blocked_qso().map(|q| q.contact_id.as_str()),
        Some("id-2")
    );
    advance(&world, &mut log, RETRY_MS - 1);
    assert!(log.given_up_qsos().is_empty());
    advance(&world, &mut log, 1);
    assert_eq!(log.given_up_qsos().len(), 1);
    assert_eq!(world.kept.borrow().len(), 1);
    assert_eq!(writes(&world), Vec::<String>::new());
    assert!(!world.files.borrow().contains_key(LOG_FILE));
}

#[test]
fn records_kept_gone_fail_an_export_after_the_tries_and_give_it_when_they_are_back() {
    let world = Shared::default();
    let mut log = records_kept_gone(&world);
    log.export_log(ExportLog);
    advance(&world, &mut log, RETRY_MS - 1);
    assert_eq!(results(&world), Vec::<String>::new());
    advance(&world, &mut log, 1);
    assert_eq!(results(&world), ["failed export"]);

    let world = Shared::default();
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    let kept_file = world.files.borrow_mut().remove(LOG_FILE).unwrap();
    log.export_log(ExportLog);
    advance(&world, &mut log, RETRY_MS - 1);
    world.files.borrow_mut().insert(LOG_FILE.into(), kept_file);
    advance(&world, &mut log, 0);
    assert_eq!(results(&world), ["adif 1"]);
}

#[test]
fn records_kept_gone_fail_a_log_import_after_the_tries_and_write_nothing() {
    let world = Shared::default();
    let mut log = records_kept_gone(&world);
    log.log_import(new_record_import());
    advance(&world, &mut log, RETRY_MS - 1);
    assert_eq!(results(&world), Vec::<String>::new());
    advance(&world, &mut log, 1);
    assert_eq!(results(&world), ["failed import"]);
    assert_eq!(log.records().len(), 1);
    assert_eq!(writes(&world), Vec::<String>::new());
    assert!(!world.files.borrow().contains_key(LOG_FILE));
}

#[test]
fn records_kept_gone_while_none_is_held_count_as_kept_without_a_record() {
    let world = Shared::default();
    let mut log = empty_records_kept_gone(&world);
    log.export_log(ExportLog);
    assert_eq!(results(&world), ["adif 0"]);

    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(world.kept.borrow().len(), 1);
    let kept = kept::parse(&world.files.borrow()[LOG_FILE]).unwrap().kept;
    assert_eq!(kept.records, log.records());
    assert_eq!(log.records().len(), 1);

    let world = Shared::default();
    let mut log = empty_records_kept_gone(&world);
    log.log_import(new_record_import());
    assert_eq!(results(&world), ["imported 1 0 0"]);
    let kept = kept::parse(&world.files.borrow()[LOG_FILE]).unwrap().kept;
    assert_eq!(kept.records.len(), 1);
    assert_eq!(kept.records[0].call, "G4XYZ");
}

#[test]
fn a_run_whose_read_made_the_file_unusable_calls_the_store_no_more() {
    let world = Shared::default();
    *world.location.borrow_mut() = Some("Home".into());
    world
        .files
        .borrow_mut()
        .insert(KEPT_MARK.into(), KEPT_MARK_TEXT.to_vec());
    let mut log = shack_log(&world, false);
    assert!(!log.file_usable());
    calls(&world);
    log.completed_qso("A".into(), qso("id-1"));
    log.export_log(ExportLog);
    log.log_import(new_record_import());
    log.shack_ends();
    assert_eq!(log.given_up_qsos().len(), 1);
    assert!(world.kept.borrow().is_empty());
    assert_eq!(results(&world), ["failed export", "failed import"]);
    assert!(log.lotw_upload_done());
    assert_eq!(calls(&world), Vec::<String>::new());
}

#[test]
fn a_marking_refused_after_the_tries_leaves_what_is_kept_as_it_was() {
    let world = Shared::default();
    *world.location.borrow_mut() = Some("Home".into());
    // A failure kept from the run before.
    let mut log = shack_log(&world, false);
    log.completed_qso("A".into(), qso("id-1"));
    log.shack_ends();
    world.exit_code.set(Some(1));
    advance(&world, &mut log, 100);
    let before = Some(LoTWUploadFailure {
        cause: LoTWUploadCause::TqslFailed { exit_code: 1 },
        not_sent: 1,
    });
    assert_eq!(log.lotw_upload_failure(), before);

    let mut log = shack_log(&world, false);
    assert_eq!(log.lotw_upload_failure(), before);
    log.shack_ends();
    world.exit_code.set(Some(0));
    world.refuse_store.set(true);
    advance(&world, &mut log, 100);
    assert_eq!(log.lotw_upload_failure(), None);
    advance(&world, &mut log, RETRY_MS - 1);
    assert!(!log.lotw_upload_done());
    advance(&world, &mut log, 1);
    assert!(log.lotw_upload_done());
    assert_eq!(log.lotw_upload_failure(), None);
    assert_eq!(log.records()[0].lotw_qsl_sent, "N");

    world.refuse_store.set(false);
    let next = shack_log(&world, false);
    assert_eq!(next.lotw_upload_failure(), before);
    assert_eq!(next.records()[0].lotw_qsl_sent, "N");
}

/// Whether a start on the folder as it is now counts the log as kept here before: with the
/// records kept removed, it finds the file unusable.
fn start_counts_it_kept(world: &Shared) -> bool {
    let mut files = world.files.borrow().clone();
    files.remove(LOG_FILE);
    let next = Shared::default();
    *next.files.borrow_mut() = files;
    !shack_log(&next, false).file_usable()
}

#[test]
fn records_kept_written_again_after_the_folder_was_emptied_mark_it_again() {
    // Found gone by the rewrite of a record added.
    let world = Shared::default();
    let mut log = empty_records_kept_gone(&world);
    world.files.borrow_mut().remove(KEPT_MARK);
    log.completed_qso("A".into(), qso("id-1"));
    assert_eq!(world.kept.borrow().len(), 1);
    assert!(start_counts_it_kept(&world));

    // Found gone by an export, then written again by a log import.
    let world = Shared::default();
    let mut log = empty_records_kept_gone(&world);
    world.files.borrow_mut().remove(KEPT_MARK);
    log.export_log(ExportLog);
    assert_eq!(results(&world), ["adif 0"]);
    log.log_import(new_record_import());
    assert_eq!(results(&world), ["imported 1 0 0"]);
    assert!(start_counts_it_kept(&world));
}

#[test]
fn records_kept_put_back_alone_while_records_are_held_mark_the_folder_again() {
    // Found gone by an append, which the rewrite then refuses.
    let world = Shared::default();
    let mut log = records_kept_gone(&world);
    let kept_file = log_file_of(&log);
    world.files.borrow_mut().remove(KEPT_MARK);
    log.completed_qso("A".into(), qso("id-2"));
    assert!(log.blocked_qso().is_some());
    world.files.borrow_mut().insert(LOG_FILE.into(), kept_file);
    advance(&world, &mut log, 100);
    assert_eq!(log.records().len(), 2);
    assert!(start_counts_it_kept(&world));

    // Found gone by an export.
    let world = Shared::default();
    let mut log = records_kept_gone(&world);
    let kept_file = log_file_of(&log);
    world.files.borrow_mut().remove(KEPT_MARK);
    log.export_log(ExportLog);
    world.files.borrow_mut().insert(LOG_FILE.into(), kept_file);
    advance(&world, &mut log, 100);
    assert_eq!(results(&world), ["adif 1"]);
    log.completed_qso("A".into(), qso("id-2"));
    assert_eq!(log.records().len(), 2);
    assert!(start_counts_it_kept(&world));
}

/// The kept file of the records `log` holds.
fn log_file_of(log: &ShackLog) -> Vec<u8> {
    kept::render(log.records(), &[], None).into_bytes()
}

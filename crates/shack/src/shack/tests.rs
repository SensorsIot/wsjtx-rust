//! Tests of the inside of `Shack`: what its loop does in one call, and how often.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_settings::StationLetter;
use wsjt_rust_shacklog::LogFileRead;
use wsjt_rust_ui::ShackCloseAnswer;

use super::*;

/// What the fakes of the shack's parts say, and what the shack told them, in order.
#[derive(Default)]
struct Parts {
    told: RefCell<Vec<String>>,
    slices_offered: Cell<i64>,
    link_closed: Cell<bool>,
    all_in_shutdown: Cell<bool>,
    saving: Cell<bool>,
    callsign: RefCell<String>,
    log_file_read: Cell<Option<LogFileRead>>,
    lotw_upload_done: Cell<bool>,
    session_ends: Cell<bool>,
    other_shack: Cell<bool>,
}

struct Fake(Rc<Parts>);

impl Fake {
    fn told(&self, what: impl Into<String>) {
        self.0.told.borrow_mut().push(what.into());
    }
}

impl RadioControllerSeam for Fake {
    fn halt_transmitter(&mut self) {
        self.told("haltTransmitter");
    }
    fn shack_ends(&mut self) {
        self.told("radio ends");
    }
    fn slices_offered(&self) -> i64 {
        self.0.slices_offered.get()
    }
    fn link_closed(&self) -> bool {
        self.0.link_closed.get()
    }
}

impl StationsSeam for Fake {
    fn add_station(&mut self, letter: StationLetter) {
        self.told(format!("add {letter:?}"));
    }
    fn end_station(&mut self, letter: StationLetter) {
        self.told(format!("end {letter:?}"));
    }
    fn emergency_halt(&mut self, halt_cause: HaltCause) {
        self.told(format!("halt {halt_cause:?}"));
    }
    fn shut_down_station(&mut self) {
        self.told("shut down");
    }
    fn all_in_shutdown(&self) -> bool {
        self.0.all_in_shutdown.get()
    }
}

impl SettingsSeam for Fake {
    fn saving(&self) -> bool {
        self.0.saving.get()
    }
    fn callsign(&self) -> String {
        self.0.callsign.borrow().clone()
    }
}

impl ShackLogSeam for Fake {
    fn log_file_read(&self) -> Option<LogFileRead> {
        self.0.log_file_read.get()
    }
    fn unusable_log_file(&self) -> Option<PathBuf> {
        Some(PathBuf::from("wsjt-rust-shacklog-W1AW.adi"))
    }
    fn lotw_upload_done(&self) -> bool {
        self.0.lotw_upload_done.get()
    }
    fn shack_ends(&mut self) {
        self.told("log ends");
    }
}

impl OtherShackSeam for Fake {
    fn claim(&mut self) -> bool {
        !self.0.other_shack.get()
    }
}

impl PcSessionSeam for Fake {
    fn ends(&self) -> bool {
        self.0.session_ends.get()
    }
    fn released(&mut self) {
        self.told("released");
    }
}

impl StartErrorSeam for Fake {
    fn log_file_read_error(&mut self, log_file: &Path) {
        self.told(format!("read error {}", log_file.display()));
    }
    fn data_folder_not_ready(&mut self, path: &Path) {
        self.told(format!("not ready {}", path.display()));
    }
}

struct FakeTime(Arc<AtomicI64>);

impl PassedTimeSeam for FakeTime {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.load(Ordering::Relaxed))
    }
}

fn shack(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
    let time = Arc::new(AtomicI64::new(0));
    let fake = || Box::new(Fake(Rc::clone(parts)));
    let shack = Shack::new(ShackSeams {
        radio_controller: fake(),
        stations: fake(),
        settings: fake(),
        shack_log: fake(),
        pc: PcSeams {
            other_shack: fake(),
            pc_session: fake(),
            start_error: fake(),
        },
        passed_time: Box::new(FakeTime(Arc::clone(&time))),
    });
    (shack, time)
}

fn in_service(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    let (mut shack, time) = shack(parts);
    assert_eq!(shack.run(), [ShackValue::ShackInService(true)]);
    parts.told.borrow_mut().clear();
    (shack, time)
}

#[test]
fn a_session_end_seen_in_startup_closes_in_the_call_that_leaves_startup() {
    let parts = Rc::new(Parts::default());
    parts.session_ends.set(true);
    parts.slices_offered.set(1);
    let (mut shack, _) = shack(&parts);
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Startup);
    parts.log_file_read.set(Some(LogFileRead::NoLogFile));
    assert_eq!(
        shack.run(),
        [
            ShackValue::ShackInService(true),
            ShackValue::ShackClosing(true)
        ]
    );
    assert_eq!(shack.life(), ShackLife::Ending);
    assert_eq!(
        *parts.told.borrow(),
        ["add A", "shut down", "haltTransmitter", "radio ends"]
    );
}

#[test]
fn the_stations_start_in_startup_while_the_read_waits() {
    let parts = Rc::new(Parts::default());
    parts.slices_offered.set(2);
    let (mut shack, _) = shack(&parts);
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Startup);
    assert_eq!(*parts.told.borrow(), ["add A", "add B"]);
}

#[test]
fn stations_follow_the_slices_offered_up_to_six_and_the_last_letter_ends_first() {
    let parts = Rc::new(Parts::default());
    let (mut shack, _) = in_service(&parts);
    parts.slices_offered.set(9);
    shack.run();
    parts.slices_offered.set(4);
    shack.run();
    shack.run();
    assert_eq!(
        *parts.told.borrow(),
        ["add A", "add B", "add C", "add D", "add E", "add F", "end F", "end E"]
    );
}

#[test]
fn a_start_ended_at_once_starts_no_station() {
    let parts = Rc::new(Parts::default());
    parts.slices_offered.set(2);
    let (mut shack, _) = shack(&parts);
    shack.listener_refused();
    shack.run();
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Ended);
    assert_eq!(*parts.told.borrow(), ["released"]);
}

#[test]
fn a_data_directory_not_ready_is_told_once_and_ends_the_start() {
    let parts = Rc::new(Parts::default());
    let (mut shack, _) = shack(&parts);
    shack.data_directory_not_ready(Path::new("data"));
    shack.data_directory_not_ready(Path::new("data"));
    assert_eq!(shack.life(), ShackLife::Ended);
    assert_eq!(
        shack.start_refusal(),
        Some(ShackStartRefusal::DataDirectoryNotReady)
    );
    assert_eq!(*parts.told.borrow(), ["not ready data", "released"]);
}

#[test]
fn the_shack_finishes_at_the_close_wait_and_not_before() {
    let parts = Rc::new(Parts::default());
    let (mut shack, time) = in_service(&parts);
    time.store(500, Ordering::Relaxed);
    shack.shack_close_answer(ShackCloseAnswer);
    assert_eq!(shack.run(), [ShackValue::ShackClosing(true)]);
    parts.all_in_shutdown.set(true);
    parts.lotw_upload_done.set(true);
    time.store(2499, Ordering::Relaxed);
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Finishing);
    time.store(2500, Ordering::Relaxed);
    assert_eq!(shack.run(), [ShackValue::ShackInService(false)]);
    assert_eq!(shack.life(), ShackLife::Ended);
    shack.run();
    let told = parts.told.borrow();
    assert_eq!(told.iter().filter(|what| *what == "released").count(), 1);
    assert_eq!(told.iter().filter(|what| *what == "log ends").count(), 1);
}

/// A shack in service that began with W1AW and whose settings have kept K1ABC since.
fn callsign_changed(parts: &Rc<Parts>) -> Shack {
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    *parts.callsign.borrow_mut() = "W1AW".into();
    let (mut shack, _) = shack(parts);
    shack.settings_read();
    shack.run();
    assert!(shack.run().is_empty());
    *parts.callsign.borrow_mut() = "K1ABC".into();
    assert_eq!(shack.run(), [ShackValue::ShackClosing(true)]);
    assert!(shack.starts_again());
    shack
}

fn finish(parts: &Parts, shack: &mut Shack) {
    parts.link_closed.set(true);
    parts.lotw_upload_done.set(true);
    assert_eq!(shack.run(), [ShackValue::ShackInService(false)]);
    assert_eq!(shack.life(), ShackLife::Ended);
}

#[test]
fn a_changed_callsign_closes_the_shack_in_its_order_and_keeps_the_pc_for_the_next_start() {
    let parts = Rc::new(Parts::default());
    let mut shack = callsign_changed(&parts);
    parts.all_in_shutdown.set(true);
    finish(&parts, &mut shack);
    assert!(shack.starts_again());
    assert_eq!(
        *parts.told.borrow(),
        ["shut down", "haltTransmitter", "radio ends", "log ends"]
    );
}

#[test]
fn a_callsign_set_back_while_the_shack_closes_starts_it_again_all_the_same() {
    let parts = Rc::new(Parts::default());
    let mut shack = callsign_changed(&parts);
    *parts.callsign.borrow_mut() = "W1AW".into();
    parts.all_in_shutdown.set(true);
    finish(&parts, &mut shack);
    assert!(shack.starts_again());
}

#[test]
fn a_confirmed_closing_or_the_end_of_the_session_takes_the_next_start_away() {
    for session_ends in [false, true] {
        for finishing in [false, true] {
            let parts = Rc::new(Parts::default());
            let mut shack = callsign_changed(&parts);
            if finishing {
                parts.all_in_shutdown.set(true);
                assert!(shack.run().is_empty());
                assert_eq!(shack.life(), ShackLife::Finishing);
            }
            if session_ends {
                parts.session_ends.set(true);
                shack.run();
            } else {
                shack.shack_close_answer(ShackCloseAnswer);
            }
            assert!(!shack.starts_again());
            parts.all_in_shutdown.set(true);
            finish(&parts, &mut shack);
            let told = parts.told.borrow();
            assert_eq!(told.last().map(String::as_str), Some("released"));
        }
    }
}

#[test]
fn a_callsign_changed_in_startup_closes_the_shack_once_it_is_in_service() {
    let parts = Rc::new(Parts::default());
    let (mut shack, _) = shack(&parts);
    shack.settings_read();
    *parts.callsign.borrow_mut() = "W1AW".into();
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Startup);
    parts.log_file_read.set(Some(LogFileRead::NoLogFile));
    assert_eq!(
        shack.run(),
        [
            ShackValue::ShackInService(true),
            ShackValue::ShackClosing(true)
        ]
    );
    assert!(shack.starts_again());
}

#[test]
fn another_shack_ends_the_start_in_new_and_a_read_error_is_told_once() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    let (other, _) = shack(&parts);
    assert_eq!(other.life(), ShackLife::Ended);
    assert_eq!(other.start_refusal(), Some(ShackStartRefusal::OtherShack));

    let parts = Rc::new(Parts::default());
    parts.log_file_read.set(Some(LogFileRead::ReadError));
    let (mut unusable, _) = shack(&parts);
    unusable.run();
    unusable.run();
    assert_eq!(
        unusable.start_refusal(),
        Some(ShackStartRefusal::ShackLogUnusable)
    );
    assert_eq!(
        *parts.told.borrow(),
        ["read error wsjt-rust-shacklog-W1AW.adi", "released"]
    );
}

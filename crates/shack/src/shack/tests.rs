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
<<<<<<< HEAD
    callsign: RefCell<String>,
=======
    asks: Cell<bool>,
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
    log_file_read: Cell<Option<LogFileRead>>,
    lotw_upload_done: Cell<bool>,
    session_ends: Cell<bool>,
    other_shack: Cell<bool>,
    /// The origin the other shack gives.
    origin: RefCell<Option<String>>,
    no_browser: Cell<bool>,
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
<<<<<<< HEAD
    fn callsign(&self) -> String {
        self.0.callsign.borrow().clone()
=======
    fn settings_question(&self) -> SettingsQuestion {
        match self.0.asks.get() {
            true => SettingsQuestion::Open,
            false => SettingsQuestion::None,
        }
>>>>>>> 4964562c29acc4cb2ec1a14553081bed1205b465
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
    fn origin(&self) -> Option<String> {
        self.0.origin.borrow().clone()
    }
    fn give_origin(&mut self, origin: Option<&str>) {
        self.told(format!("origin {origin:?}"));
    }
}

impl AppWindowSeam for Fake {
    fn open(&mut self, origin: &str) -> bool {
        self.told(format!("page {origin}"));
        !self.0.no_browser.get()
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
    fn tell(&mut self, text: &str) {
        self.told(text);
    }
}

struct FakeTime(Arc<AtomicI64>);

impl PassedTimeSeam for FakeTime {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.load(Ordering::Relaxed))
    }
}

/// A shack that holds the PC.
fn shack(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
    let (mut shack, time) = start(parts);
    assert!(!shack.waits_for_pc());
    assert_eq!(shack.life(), ShackLife::Startup);
    (shack, time)
}

fn start(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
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
            app_window: fake(),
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
fn a_session_end_seen_in_startup_closes_a_shack_that_asks_without_service() {
    let parts = Rc::new(Parts::default());
    parts.session_ends.set(true);
    parts.asks.set(true);
    let (mut shack, _) = shack(&parts);
    assert!(shack.run().is_empty());
    parts.log_file_read.set(Some(LogFileRead::NoLogFile));
    assert_eq!(shack.run(), [ShackValue::ShackClosing(true)]);
    parts.all_in_shutdown.set(true);
    parts.link_closed.set(true);
    parts.lotw_upload_done.set(true);
    assert!(shack.run().is_empty(), "it was never in service");
    assert_eq!(shack.life(), ShackLife::Ended);
}

#[test]
fn a_shack_that_asks_halts_and_comes_into_service_once_the_settings_ask_nothing() {
    let parts = Rc::new(Parts::default());
    parts.asks.set(true);
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    let (mut shack, _) = shack(&parts);
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::AwaitingSettings);
    shack.emergency_halt_request();
    shack.halt_cause_seen(HaltCause::RadioError);
    assert_eq!(
        *parts.told.borrow(),
        ["haltTransmitter", "halt OperatorAsked", "halt RadioError"]
    );
    parts.asks.set(false);
    assert_eq!(shack.run(), [ShackValue::ShackInService(true)]);
    assert_eq!(shack.life(), ShackLife::InService);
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

/// The slices may be offered only after the read has ended ('CL-005-09', stationsAsSlices).
#[test]
fn the_stations_start_also_while_the_settings_ask() {
    let parts = Rc::new(Parts::default());
    parts.asks.set(true);
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    let (mut shack, _) = shack(&parts);
    assert!(shack.run().is_empty());
    parts.slices_offered.set(1);
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::AwaitingSettings);
    assert_eq!(*parts.told.borrow(), ["add A"]);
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
    shack.listener_refused(ListenRefusalCode::EndpointInUse, "127.0.0.1:1");
    shack.run();
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    assert!(shack.run().is_empty());
    assert_eq!(shack.life(), ShackLife::Ended);
    let text = "Page not served \u{b7} another program uses the address \u{b7} 127.0.0.1:1";
    assert_eq!(*parts.told.borrow(), [text, "released"]);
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
    assert_eq!(
        *parts.told.borrow(),
        ["Data folder not ready \u{b7} data", "released"]
    );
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
fn a_second_start_opens_the_page_once_and_ends_without_an_error() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    let (mut second, _) = start(&parts);
    assert!(second.waits_for_pc());
    parts.origin.replace(Some("http://a".to_owned()));
    assert!(!second.waits_for_pc());
    assert!(!second.waits_for_pc());
    assert_eq!(second.life(), ShackLife::Ended);
    assert_eq!(second.start_refusal(), Some(ShackStartRefusal::OtherShack));
    assert!(!second.ends_with_error());
    assert_eq!(*parts.told.borrow(), ["page http://a", "released"]);
}

#[test]
fn a_second_start_gives_up_at_its_limit_and_not_before() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    let (mut second, time) = start(&parts);
    time.store(Shack::ORIGIN_WAIT_MS - 1, Ordering::Relaxed);
    assert!(second.waits_for_pc());
    time.store(Shack::ORIGIN_WAIT_MS, Ordering::Relaxed);
    assert!(!second.waits_for_pc());
    assert!(second.ends_with_error());
    assert_eq!(*parts.told.borrow(), [NO_ADDRESS, "released"]);
}

#[test]
fn a_pc_that_is_free_at_the_limit_is_taken() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    let (mut second, time) = start(&parts);
    assert!(second.waits_for_pc());
    time.store(Shack::ORIGIN_WAIT_MS, Ordering::Relaxed);
    parts.other_shack.set(false);
    assert!(!second.waits_for_pc());
    assert_eq!(second.life(), ShackLife::Startup);
    assert!(parts.told.borrow().is_empty());
}

#[test]
fn a_shack_whose_page_does_not_open_gives_its_origin_and_goes_on() {
    let parts = Rc::new(Parts::default());
    parts.no_browser.set(true);
    let (mut shack, _) = shack(&parts);
    shack.listens("http://a", true);
    assert_eq!(shack.life(), ShackLife::Startup);
    assert!(!shack.ends_with_error());
    let given = r#"origin Some("http://a")"#;
    let text = "Page not opened \u{b7} http://a";
    assert_eq!(*parts.told.borrow(), [given, "page http://a", text]);
}

#[test]
fn a_new_start_gives_its_origin_and_opens_no_page() {
    let parts = Rc::new(Parts::default());
    let (mut shack, _) = shack(&parts);
    shack.listens("http://a", false);
    assert_eq!(*parts.told.borrow(), [r#"origin Some("http://a")"#]);
}

#[test]
fn a_read_error_is_told_once() {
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
        [
            "Log file read error \u{b7} wsjt-rust-shacklog-W1AW.adi",
            "released"
        ]
    );
}

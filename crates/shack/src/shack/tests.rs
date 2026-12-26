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
use crate::operator_link::MainWindow;

/// What the fakes of the shack's parts say, and what the shack told them, in order.
#[derive(Default)]
struct Parts {
    told: RefCell<Vec<String>>,
    slices_offered: Cell<i64>,
    link_closed: Cell<bool>,
    all_in_shutdown: Cell<bool>,
    saving: Cell<bool>,
    callsign: RefCell<String>,
    asks: Cell<bool>,
    log_file_read: Cell<Option<LogFileRead>>,
    lotw_upload_done: Cell<bool>,
    session_ends: Cell<bool>,
    other_shack: Cell<bool>,
    /// The origin the other shack gives.
    origin: RefCell<Option<String>>,
    /// What the desktop shows at the next look.
    windows: RefCell<AppWindowsThere>,
    /// Another program asks for a main window.
    other_asks: Cell<bool>,
    asks_for_window: Cell<bool>,
    place: Cell<Option<WindowPlace>>,
    no_browser: Cell<bool>,
}

impl Parts {
    /// These main windows stand from now on, by their numbers, and whether each is connected.
    fn main(&self, windows: &[(isize, bool)]) {
        let windows = windows.iter().map(|&(id, connected)| MainWindow {
            id: AppWindowId(id),
            connected,
        });
        self.windows.borrow_mut().main = windows.collect();
    }

    fn unloaded(&self, windows: &[isize]) {
        self.windows.borrow_mut().unloaded = windows.iter().copied().map(AppWindowId).collect();
    }

    /// What the shack has told since the last call.
    fn take_told(&self) -> Vec<String> {
        self.told.take()
    }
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
    fn settings_question(&self) -> SettingsQuestion {
        match self.0.asks.get() {
            true => SettingsQuestion::Open,
            false => SettingsQuestion::None,
        }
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
    fn look(&mut self, _origin: &str) -> AppWindowsThere {
        AppWindowsThere {
            asked_for: self.0.asks_for_window.get() || self.0.other_asks.get(),
            ..self.0.windows.borrow().clone()
        }
    }
    fn ask(&mut self, _origin: &str) -> bool {
        let is_free = !self.0.other_asks.get();
        self.0.asks_for_window.set(is_free);
        is_free
    }
    fn ask_over(&mut self) {
        self.0.asks_for_window.set(false);
    }
    fn open(&mut self, origin: &str) -> PageOpening {
        self.told(format!("page {origin}"));
        match self.0.no_browser.get() {
            true => PageOpening::NotOpened,
            false => PageOpening::AppWindow,
        }
    }
    fn bring_to_front(&mut self, window: AppWindowId) {
        self.told(format!("front {}", window.0));
    }
    fn close(&mut self, window: AppWindowId) {
        self.told(format!("close {}", window.0));
    }
    fn place(&self, _window: AppWindowId) -> Option<WindowPlace> {
        self.0.place.get()
    }
    fn set_place(&mut self, window: AppWindowId, place: WindowPlace) {
        self.told(format!("put {} at {}", window.0, place.left));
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

/// A folder that is not there: no place is kept, and one written is lost.
fn folder() -> PathBuf {
    std::env::temp_dir().join("wsjt-rust-shack-no-such-folder")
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
            windows: ShackWindows::new(fake(), &folder()),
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
    assert!(!parts.told.borrow().contains(&"released".to_owned()));
    assert!(!shack.closes_windows());
    assert!(!shack.closes_windows());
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
            assert!(!shack.closes_windows());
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
fn a_second_start_opens_the_page_once_and_ends_once_its_window_stands() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    let (mut second, _) = start(&parts);
    assert!(second.waits_for_pc());
    parts.origin.replace(Some("http://a".to_owned()));
    assert!(second.waits_for_pc());
    // The shack ends meanwhile: this start has shown its window and does not go on.
    parts.other_shack.set(false);
    assert!(second.waits_for_pc());
    parts.main(&[(1, false)]);
    assert!(!second.waits_for_pc());
    assert!(!second.waits_for_pc());
    assert!(!parts.asks_for_window.get());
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

/// A shack that listens at 0 ms.
fn listening(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
    let (mut shack, time) = shack(parts);
    shack.listens("http://a", true);
    assert_eq!(parts.take_told()[0], r#"origin Some("http://a")"#);
    (shack, time)
}

/// The shack looks at this time; gives what it told.
fn at(shack: &mut Shack, time: &AtomicI64, ms: i64, parts: &Parts) -> Vec<String> {
    time.store(ms, Ordering::Relaxed);
    shack.run();
    parts.take_told()
}

#[test]
fn of_several_windows_left_the_first_connected_stays() {
    let parts = Rc::new(Parts::default());
    parts.main(&[(1, false), (2, false), (3, false)]);
    let (mut shack, time) = listening(&parts);
    let before = app_window_limits::RETURN_MS - 1;
    assert!(at(&mut shack, &time, before, &parts).is_empty());
    parts.main(&[(1, false), (2, true), (3, false)]);
    let told = at(&mut shack, &time, before + 1, &parts);
    assert_eq!(told, ["close 1", "close 3"]);
    assert!(at(&mut shack, &time, 60_000, &parts).is_empty());
}

#[test]
fn windows_left_that_do_not_connect_close_and_one_opens_at_the_edges() {
    let parts = Rc::new(Parts::default());
    parts.main(&[(1, false), (2, false)]);
    let (mut shack, time) = listening(&parts);
    let over = app_window_limits::RETURN_MS;
    assert!(at(&mut shack, &time, over - 1, &parts).is_empty());
    assert_eq!(at(&mut shack, &time, over, &parts), ["close 1", "close 2"]);
    parts.main(&[(2, false)]);
    let closed = over + app_window_limits::CLOSES_MS;
    assert!(at(&mut shack, &time, closed - 1, &parts).is_empty());
    assert_eq!(at(&mut shack, &time, closed, &parts), ["page http://a"]);
    // The one that did not close stays beside the new one, connected or not.
    parts.main(&[(3, false), (2, true)]);
    assert!(at(&mut shack, &time, closed + 100, &parts).is_empty());
    parts.main(&[(3, true), (2, true)]);
    assert!(at(&mut shack, &time, closed + 200, &parts).is_empty());
}

/// One of an earlier version has no origin in its title until it has loaded itself again.
#[test]
fn a_window_that_comes_beside_the_new_one_leaves_one_of_them() {
    let parts = Rc::new(Parts::default());
    let (mut shack, time) = listening(&parts);
    parts.main(&[(1, true)]);
    assert!(at(&mut shack, &time, 1000, &parts).is_empty());
    parts.main(&[(2, true), (1, true)]);
    assert_eq!(at(&mut shack, &time, 2000, &parts), ["close 2"]);
    assert!(at(&mut shack, &time, 2100, &parts).is_empty());
    parts.main(&[(3, true), (1, true)]);
    let late = app_window_limits::OPENS_MS;
    assert!(at(&mut shack, &time, late, &parts).is_empty());
}

#[test]
fn a_window_asked_for_counts_as_standing_until_its_limit() {
    let parts = Rc::new(Parts::default());
    let (mut shack, time) = listening(&parts);
    assert!(parts.asks_for_window.get());
    at(&mut shack, &time, app_window_limits::OPENS_MS - 1, &parts);
    assert!(parts.asks_for_window.get());
    let told = at(&mut shack, &time, app_window_limits::OPENS_MS, &parts);
    assert!(!parts.asks_for_window.get());
    assert!(told.is_empty(), "it opens none by itself");
}

#[test]
fn a_start_awaits_the_window_another_start_asks_for() {
    let parts = Rc::new(Parts::default());
    parts.other_asks.set(true);
    let (mut shack, time) = listening(&parts);
    assert!(at(&mut shack, &time, 100, &parts).is_empty());
    parts.main(&[(1, true)]);
    parts.other_asks.set(false);
    assert!(at(&mut shack, &time, 200, &parts).is_empty());
    assert!(at(&mut shack, &time, 60_000, &parts).is_empty());
}

#[test]
fn a_second_start_awaits_the_window_another_asks_for_and_opens_one_at_the_limit() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    parts.other_asks.set(true);
    parts.origin.replace(Some("http://a".to_owned()));
    let (mut second, time) = start(&parts);
    assert!(second.waits_for_pc());
    time.store(app_window_limits::OPENS_MS - 1, Ordering::Relaxed);
    assert!(second.waits_for_pc());
    assert!(parts.take_told().is_empty());
    time.store(app_window_limits::OPENS_MS, Ordering::Relaxed);
    assert!(second.waits_for_pc());
    assert_eq!(parts.take_told(), ["page http://a"]);
}

#[test]
fn a_second_start_shows_the_connected_window_and_opens_none() {
    let parts = Rc::new(Parts::default());
    parts.other_shack.set(true);
    parts.origin.replace(Some("http://a".to_owned()));
    parts.main(&[(1, false), (2, true)]);
    let (mut second, _) = start(&parts);
    assert!(!second.waits_for_pc());
    assert!(!second.ends_with_error());
    assert_eq!(parts.take_told(), ["front 2", "released"]);
}

const PLACE: WindowPlace = WindowPlace {
    left: 10,
    top: 20,
    right: 900,
    bottom: 700,
    maximised: false,
};

/// Where Edge puts a window is not taken for the place it is to have.
#[test]
fn a_new_window_is_put_to_the_place_the_one_before_had() {
    let parts = Rc::new(Parts::default());
    let (mut shack, time) = listening(&parts);
    parts.main(&[(1, true)]);
    assert!(
        at(&mut shack, &time, 100, &parts).is_empty(),
        "none is kept"
    );
    parts.place.set(Some(PLACE));
    at(&mut shack, &time, 200, &parts);
    parts.main(&[]);
    at(&mut shack, &time, 300, &parts);

    let edges = WindowPlace { left: 0, ..PLACE };
    for (id, comes) in [(2, 400), (3, 3000)] {
        parts.main(&[(id, true)]);
        parts.place.set(Some(edges));
        let told = at(&mut shack, &time, comes, &parts);
        assert_eq!(told, [format!("put {id} at 10")]);
        at(&mut shack, &time, comes + 100, &parts);
        at(&mut shack, &time, comes + 200, &parts);
        parts.main(&[]);
        at(&mut shack, &time, comes + 300, &parts);
    }
}

#[test]
fn a_window_left_stays_where_it_is_and_its_place_is_kept() {
    let parts = Rc::new(Parts::default());
    parts.main(&[(1, false)]);
    parts.place.set(Some(PLACE));
    let (mut shack, time) = listening(&parts);
    parts.main(&[(1, true)]);
    assert!(at(&mut shack, &time, 100, &parts).is_empty());
    parts.main(&[]);
    at(&mut shack, &time, 200, &parts);
    parts.main(&[(2, true)]);
    assert_eq!(at(&mut shack, &time, 300, &parts), ["put 2 at 10"]);
}

/// A shack in service whose closing is confirmed and whose life has ended, at the time it began.
fn ended(parts: &Rc<Parts>) -> (Shack, Arc<AtomicI64>) {
    parts.log_file_read.set(Some(LogFileRead::RecordsRead));
    parts.all_in_shutdown.set(true);
    parts.link_closed.set(true);
    parts.lotw_upload_done.set(true);
    let (mut shack, time) = listening(parts);
    shack.run();
    shack.shack_close_answer(ShackCloseAnswer);
    shack.run();
    assert_eq!(shack.life(), ShackLife::Ended);
    parts.take_told();
    (shack, time)
}

#[test]
fn the_end_closes_every_window_once_and_waits_for_them_up_to_its_limit() {
    let parts = Rc::new(Parts::default());
    parts.main(&[(1, false)]);
    parts.windows.borrow_mut().detached = vec![AppWindowId(2)];
    let (mut shack, time) = ended(&parts);
    assert!(shack.closes_windows());
    assert_eq!(parts.take_told(), ["close 1", "close 2"]);
    time.store(app_window_limits::CLOSES_MS - 1, Ordering::Relaxed);
    assert!(shack.closes_windows());
    assert!(parts.take_told().is_empty());
    time.store(app_window_limits::CLOSES_MS, Ordering::Relaxed);
    assert!(!shack.closes_windows());
    assert_eq!(parts.take_told(), ["released"]);
}

/// Before that the browser could still ask about a typed change.
#[test]
fn a_main_window_closes_once_its_page_has_lost_the_link_or_at_the_limit() {
    for (loses_at, closes_at) in [(300, 300), (i64::MAX, PAGE_SEES_END_MS)] {
        let parts = Rc::new(Parts::default());
        parts.main(&[(1, true)]);
        let (mut shack, time) = ended(&parts);
        for now in [0, closes_at - 1, closes_at] {
            time.store(now, Ordering::Relaxed);
            parts.main(&[(1, now < loses_at)]);
            assert!(shack.closes_windows());
            let closes = parts.take_told() == ["close 1"];
            assert_eq!(closes, now == closes_at, "at {now}");
        }
    }
}

/// The listener has gone, so the page of the window asked for does not load.
#[test]
fn the_end_awaits_the_window_asked_for_and_closes_it_also_unloaded() {
    let parts = Rc::new(Parts::default());
    parts.unloaded(&[7]);
    let (mut shack, time) = ended(&parts);
    assert!(shack.closes_windows());
    parts.unloaded(&[8, 7]);
    time.store(500, Ordering::Relaxed);
    assert!(shack.closes_windows());
    assert_eq!(parts.take_told(), ["close 8"], "7 stood there before");
    parts.unloaded(&[7]);
    time.store(600, Ordering::Relaxed);
    assert!(!shack.closes_windows());
    assert_eq!(parts.take_told(), ["released"]);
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

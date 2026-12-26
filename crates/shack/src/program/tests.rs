//! DetailTests of the program's start and end, and what the tests of its threads share.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use wsjt_rust_shacktime::{OperatingSystemPcTime, ShackTime, ShackTimeSeams};

use super::shared::{
    letter_named, take_waiting, Clock, EndsAllAtPanic, Queues, Seen, Shared, StationPlace, Told,
    PAUSE,
};
use super::{data_directory, product, program_directory, NeverHolds, ProgramSeams, ShackProgram};
use crate::operating_system::OperatingSystemPassedTime;
use crate::operator_link::{AppWindowId, AppWindowSeam, AppWindowsThere, PageOpening, WindowPlace};
use crate::shack::{
    OtherShackSeam, PassedTimeMs, PassedTimeSeam, PcSessionSeam, ShackLife, ShackStartRefusal,
    StartErrorSeam, STATION_LETTERS,
};
use crate::station::letter_name;
use crate::threads::{Published, ShackEvent, StationEvent, TransmitValues};

/// A `Shared` of which no thread runs, with the events of the shack's.
pub(super) fn shared() -> (Arc<Shared>, Receiver<ShackEvent>) {
    let (to_shack, events) = channel();
    let (to_radio, _) = channel();
    let (to_log, _) = channel();
    let shack_time = ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(OperatingSystemPcTime),
    });
    let shared = Shared::new(
        PathBuf::new(),
        Clock::new(shack_time, Arc::new(OperatingSystemPassedTime::new())),
        Arc::new(NeverHolds),
        Queues {
            to_shack,
            to_radio,
            to_log,
        },
    );
    (Arc::new(shared), events)
}

/// A station without a thread, with its events.
pub(super) fn place() -> (StationPlace, Receiver<StationEvent>) {
    let (to_station, events) = channel();
    let transmit = TransmitValues {
        halts: 0,
        tx_offset_hz: 1500.0,
        on_air: false,
        refusal: None,
        transmitter_refusal: None,
        tune_on: false,
        tune_remaining_seconds: 0,
        period_gone_pct: 0,
    };
    (StationPlace::new(to_station, transmit), events)
}

const ORIGIN: &str = "http://127.0.0.1:1";

/// Another shack has the PC and listens.
struct Taken;

impl OtherShackSeam for Taken {
    fn claim(&mut self) -> bool {
        false
    }

    fn origin(&self) -> Option<String> {
        Some(ORIGIN.to_owned())
    }

    fn give_origin(&mut self, _origin: Option<&str>) {
        unreachable!("a second start does not listen");
    }
}

/// The browser, which opens the page or not.
struct Browser {
    opens: bool,
}

impl AppWindowSeam for Browser {
    fn look(&mut self, _origin: &str) -> AppWindowsThere {
        AppWindowsThere::default()
    }

    fn ask(&mut self, _origin: &str) -> bool {
        true
    }

    fn ask_over(&mut self) {}

    fn open(&mut self, origin: &str) -> PageOpening {
        assert_eq!(origin, ORIGIN);
        match self.opens {
            true => PageOpening::DefaultBrowser,
            false => PageOpening::NotOpened,
        }
    }

    fn bring_to_front(&mut self, _window: AppWindowId) {
        unreachable!("no window stands");
    }

    fn close(&mut self, _window: AppWindowId) {
        unreachable!("a second start closes none");
    }

    fn place(&self, _window: AppWindowId) -> Option<WindowPlace> {
        None
    }

    fn set_place(&mut self, _window: AppWindowId, _place: WindowPlace) {
        unreachable!("a second start places none");
    }
}

/// Counts in `released` that the PC may go on.
struct Session(Arc<Mutex<u32>>);

impl PcSessionSeam for Session {
    fn ends(&self) -> bool {
        false
    }

    fn released(&mut self) {
        *self.0.lock().unwrap() += 1;
    }
}

struct Texts(Arc<Mutex<Vec<String>>>);

impl StartErrorSeam for Texts {
    fn tell(&mut self, text: &str) {
        self.0.lock().unwrap().push(text.to_owned());
    }
}

#[test]
fn a_second_start_opens_the_page_and_starts_nothing_else() {
    second_start(true, ExitCode::SUCCESS, &[]);
}

#[test]
fn a_second_start_whose_page_does_not_open_ends_with_an_error() {
    let text = format!("Page not opened \u{b7} {ORIGIN}");
    second_start(false, ExitCode::FAILURE, &[text]);
}

#[track_caller]
fn second_start(page_opens: bool, exit_code: ExitCode, texts: &[String]) {
    let told = Arc::new(Mutex::new(Vec::new()));
    let teller = Arc::clone(&told);
    let released = Arc::new(Mutex::new(0));
    let session = Arc::clone(&released);
    // Never the one of the PC's user, also where the shack should come to make it ready.
    let data = std::env::temp_dir().join(format!(
        "wsjt-rust-shack-beside-{}-{page_opens}",
        std::process::id()
    ));
    let program = ShackProgram::start(ProgramSeams {
        other_shack: Arc::new(|| Box::new(Taken)),
        pc_session: Arc::new(move || Box::new(Session(Arc::clone(&session)))),
        start_error: Arc::new(move || Box::new(Texts(Arc::clone(&teller)))),
        data_directory: data.clone(),
        program_directory: data.clone(),
        file_move: Arc::new(|| unreachable!()),
        app_window: Arc::new(move || Box::new(Browser { opens: page_opens })),
        settings_timer: Arc::new(|_| unreachable!()),
        settings_storage: Arc::new(|_| unreachable!()),
        pc_audio: Arc::new(|_| unreachable!()),
        most_wanted_list: Arc::new(|_| unreachable!()),
        country_file: Arc::new(|_| unreachable!()),
        hamlib: Arc::new(|| unreachable!()),
        serial_ports: Arc::new(|| unreachable!()),
        flex_session: Arc::new(|| unreachable!()),
        audio_input: Arc::new(|| unreachable!()),
        audio_output: Arc::new(|| unreachable!()),
        fox_verification: Arc::new(|| unreachable!()),
        udp: Arc::new(|| unreachable!()),
        tqsl: Arc::new(|| unreachable!()),
        standard_output: Box::new(std::io::sink()),
        standard_error: Box::new(std::io::sink()),
        ..product()
    });
    let uis = program.uis();
    let (to_test, changes) = channel();
    uis.follow(to_test);
    let shared = program.shared();
    assert_eq!(program.wait(), exit_code);
    assert_eq!(*told.lock().unwrap(), texts);
    assert_eq!(
        *shared.life.read(),
        (ShackLife::Ended, Some(ShackStartRefusal::OtherShack))
    );
    assert!(!shared.failed());
    assert_eq!(*shared.origin.read(), None);
    assert!(!data.exists(), "the dataDirectory comes after the claim");
    assert_eq!(*released.lock().unwrap(), 1);
    assert!(uis.radio_list().is_empty());
    drop(changes);
}

#[test]
fn the_program_directory_is_that_of_the_running_file() {
    let program = std::env::current_exe().unwrap();
    assert_eq!(Some(program_directory().as_path()), program.parent());
}

#[test]
fn the_data_directory_is_a_folder_of_the_users_local_application_data() {
    let data = data_directory();
    assert!(
        data.is_absolute() && data.ends_with("wsjt-rust"),
        "{data:?}"
    );
    assert!(data.parent().unwrap().is_dir());
    assert_eq!(product().data_directory, data);
}

/// The environment names the TLS files ('CL-003-07'); what the listener does with them, the tests
/// of TC-003-002 in tests/program and tests/operator_link show. The environment belongs to a
/// process, so the test runs itself again in one of its own.
// Factor: setup=tls
// Proves: TC-003-002-P
#[test]
fn the_tls_files_are_those_the_environment_names() {
    const CHILD: &str = "WSJT_RUST_TEST_READS_TLS";
    if std::env::var_os(CHILD).is_some() {
        let seams = product();
        assert_eq!(seams.tls_cert, Some("cert.pem".into()));
        assert_eq!(seams.tls_key, Some("key.pem".into()));
        return;
    }
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "program::tests::the_tls_files_are_those_the_environment_names",
        ])
        .env(CHILD, "1")
        .env("WSJT_RUST_TLS_CERT", "cert.pem")
        .env("WSJT_RUST_TLS_KEY", "key.pem")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the test ran again: {said}");
}

#[test]
fn a_thread_that_panics_ends_the_program_as_failed() {
    let (shared, _queues) = shared();
    let panics = Arc::clone(&shared);
    let thread = std::thread::spawn(move || {
        let _ends_all = EndsAllAtPanic(panics);
        std::panic::resume_unwind(Box::new(()));
    });
    assert!(thread.join().is_err());
    assert!(shared.ended());
    assert!(shared.failed());

    let (whole, _queues) = self::shared();
    drop(EndsAllAtPanic(Arc::clone(&whole)));
    assert!(!whole.ended());
}

#[test]
fn every_event_that_waits_is_taken_at_once_and_in_order() {
    let (to_test, events) = channel();
    for event in 0..3 {
        to_test.send(event).unwrap();
    }
    assert_eq!(take_waiting(&events, PAUSE), [0, 1, 2]);
    drop(to_test);
    assert_eq!(take_waiting(&events, PAUSE), Vec::<i32>::new());
}

#[test]
fn a_thread_without_events_waits_the_pause_before_its_next_round() {
    let (_to_test, events) = channel::<i32>();
    let begun = Instant::now();
    assert_eq!(take_waiting(&events, PAUSE), Vec::<i32>::new());
    assert!(begun.elapsed() >= PAUSE);
}

#[test]
fn a_value_published_once_is_new_once() {
    let published = Published::new(1);
    let mut seen = Seen::default();
    assert!(seen.is_new(&published.read()));
    assert!(!seen.is_new(&published.read()));
    // Also the same value, published again, is looked at again.
    published.publish(1);
    assert!(seen.is_new(&published.read()));
    assert!(!seen.is_new(&published.read()));
}

#[test]
fn only_the_values_that_changed_are_told() {
    let mut told = Told::default();
    assert_eq!(told.changes(vec![1, 2, 3]), [1, 2, 3]);
    assert_eq!(told.changes(vec![1, 5, 3]), [5]);
    assert_eq!(told.changes(vec![1, 5, 3]), Vec::<i32>::new());
    assert_eq!(told.find(|value| (*value > 2).then_some(*value)), Some(5));
}

#[test]
fn every_letter_is_found_by_its_name() {
    for letter in STATION_LETTERS {
        assert_eq!(letter_named(letter_name(letter)), Some(letter));
    }
    assert_eq!(letter_named("G"), None);
}

/// A passed time that stands.
struct Stands(i64);

impl PassedTimeSeam for Stands {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0)
    }
}

#[test]
fn every_part_reads_the_one_passed_time() {
    let shack_time = ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(OperatingSystemPcTime),
    });
    let clock = Clock::new(shack_time, Arc::new(Stands(4711)));
    let transmit: &dyn wsjt_rust_transmit::PassedTimeSeam = &clock;
    let log: &dyn wsjt_rust_shacklog::PassedTimeSeam = &clock;
    let band_picture: &dyn wsjt_rust_bandpicture::ShackTimeSeam = &clock;
    assert_eq!(transmit.read().0, 4711);
    assert_eq!(wsjt_rust_receive::PassedTimeSeam::read(&clock).0, 4711);
    assert_eq!(log.read().0, 4711);
    assert_eq!(band_picture.read().monotonic.0, 4711);
}

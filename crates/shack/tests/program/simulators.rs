//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time. `OnSimulators` starts the program on COM4 with the radio named
//! and station A on 20 m, and closes it with COM4 free and the simulator receiving; a loss of the
//! band's sound on its way fails the test. `qso_on_the_simulators` puts one whole QSO between the
//! two, from StartCQ until it is kept. The output shows what station A receives and sends.

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{stderr, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{
    AudioInputEvent, AudioInputSeam, ChooseBand, HamlibAnswer, HamlibExchange,
};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_shacklog::{LogQSO, QSOKept};
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, ShackValueName,
    SourcedItem, StationAct, StationItem, StationValue, StationValueName,
};

use crate::common::band_sound::{BandSound, ADDRESS_VARIABLE};
use crate::common::program::{
    first_settings, free_port, on_the_pc, put_settings, save_anew_on_the_pc, taken, HamlibEnd,
    INPUT,
};
use crate::common::TestFolder;

/// What the run needs, all of it on this PC, under the reservation `simulator`. It stands in the
/// messages for the band's address or sound that is missing and for the looks before the program starts.
fn prepare(mode: OperatingMode) -> String {
    let band_mode = match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    format!(
        "inconclusive: prepare, under the reservation simulator, the IC-7300 simulator on COM5 of \
         the com0com pair COM4/COM5 at 115200 baud and CI-V address 94; the FT-8 Band Simulator \
         in {band_mode} with the callsign K1ABC and one station that answers a CQ, and the address of \
         its sound in {ADDRESS_VARIABLE}, as project-settings/tools/band_simulator.py gives it"
    )
}

/// The band's sound, as the tool that plays the band offers it.
fn joined(prepare: &str) -> BandSound {
    let address = std::env::var(ADDRESS_VARIABLE)
        .unwrap_or_else(|_| panic!("{prepare}. Missing: {ADDRESS_VARIABLE}"));
    BandSound::join(&address).unwrap_or_else(|e| panic!("{prepare}. No sound at {address}: {e}"))
}

/// Fails the test where a block of the sound was lost on its way.
#[track_caller]
fn assert_whole(sound: &BandSound) {
    let lost = sound.lost();
    assert_eq!(lost, None, "the sound between the band and the program");
}

/// The time the band simulator and the IC-7300 simulator take at most to answer for a step.
pub const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);

/// HH:MM:SS.mmm in UTC of a time in ms since the Unix epoch.
fn utc(ms: i64) -> String {
    let (s, ms) = (ms.div_euclid(1000).rem_euclid(86_400), ms.rem_euclid(1000));
    format!("{:02}:{:02}:{:02}.{ms:03}", s / 3600, s / 60 % 60, s % 60)
}

/// The test's output of what station A receives and sends, as it comes.
#[derive(Default)]
struct Printed {
    /// The source and the message number of each decoded message printed.
    messages: HashSet<(Option<u64>, u32)>,
    /// The start of each period whose decoding is printed as done.
    periods: HashSet<i64>,
}

/// Prints the line after the PC's time of day. The test program holds the output back until the
/// test ends, so the line itself says when it came.
fn print_now(line: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now_ms = now.expect("after 1970").as_millis() as i64;
    println!("{} {line}", utc(now_ms));
}

/// Prints a decoded message. The band picture and ranking have a type each for it, with the same
/// fields.
macro_rules! print_decoded {
    ($printed:expr, $source:expr, $message:expr) => {
        let m = $message;
        if $printed.messages.insert(($source, m.message_number)) {
            print_now(&format!(
                "decoded: period {}, SNR {} dB, dt {:.1} s, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.snr_db,
                m.dt_s,
                m.frequency_hz,
                m.content,
            ));
        }
    };
}

impl Printed {
    /// Prints the change where it has a line.
    fn print(&mut self, change: &UiChange) {
        match change {
            UiChange::StationValue(A, value) => match value {
                StationValue::AudioCondition(condition) => {
                    print_now(&format!("slice audio: {condition:?}"));
                }
                StationValue::ReceiveReady(true) => print_now("receive ready"),
                // ReceiveReady(false) comes with its reason, which has the line.
                StationValue::NotReadyReason(Some(reason)) => {
                    print_now(&format!("receive not ready: {reason:?}"));
                }
                _ => {}
            },
            UiChange::StationItem(A, sourced) => self.print_item(sourced),
            _ => {}
        }
    }

    /// No item alone has every decoded message: DecodedMessage only those for the Rx frequency,
    /// RankedMessage only those that name another station, and RankedList all, but only once the
    /// period's decoding is done. Each is printed where it comes first.
    fn print_item(&mut self, sourced: &SourcedItem) {
        let source = sourced.source;
        match &sourced.item {
            StationItem::DecodedMessage(message) => {
                print_decoded!(self, source, message);
            }
            StationItem::RankedMessage(ranked) => {
                print_decoded!(self, source, &ranked.decoded_message);
            }
            StationItem::RankedList(list) => {
                for ranked in &list.ranked_messages {
                    print_decoded!(self, source, &ranked.decoded_message);
                }
                // Ranking gives the latest list again when a worked set changes.
                let period = &list.period_decoded;
                if self.periods.insert(period.period_start_ms) {
                    let mark = |holds: bool, mark: &'static str| if holds { mark } else { "" };
                    print_now(&format!(
                        "decoding done: period {}, {} messages, {}complete{}{}",
                        utc(period.period_start_ms),
                        period.next_number.wrapping_sub(period.first_number),
                        mark(!period.complete, "in"),
                        mark(period.transmit_period, ", transmit period"),
                        mark(period.decoded_late, ", decoded late"),
                    ));
                }
            }
            StationItem::SentMessage(m) => print_now(&format!(
                "sent: period {}, {:.0} Hz, {}",
                utc(m.period_start_ms),
                m.frequency_hz,
                m.content,
            )),
            _ => {}
        }
    }
}

/// Everything the UIs were given, in order.
pub struct Shown(Arc<Mutex<Vec<Arc<UiChange>>>>);

impl Shown {
    fn follow(uis: &Arc<dyn UisSeam>) -> Shown {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let (changes, coming) = mpsc::channel();
        let mut printed = Printed::default();
        let first = uis.follow(changes);
        first.iter().for_each(|change| printed.print(change));
        shown.lock().expect("shown").extend(first);
        let kept = Arc::clone(&shown);
        thread::spawn(move || {
            for change in coming {
                printed.print(&change);
                kept.lock().expect("shown").push(change);
            }
        });
        Shown(shown)
    }

    /// How many changes were shown: the place from which a test looks on.
    pub fn mark(&self) -> usize {
        self.0.lock().expect("shown").len()
    }

    /// What `found` takes of each change from the mark on, in order.
    pub fn all_from<T>(&self, mark: usize, found: impl Fn(&UiChange) -> Option<T>) -> Vec<T> {
        let shown = self.0.lock().expect("shown");
        shown[mark..].iter().filter_map(|c| found(c)).collect()
    }

    fn find<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        self.0.lock().expect("shown").iter().find_map(|c| found(c))
    }

    pub fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        let shown = self.0.lock().expect("shown");
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    pub fn last_shack_value(&self, name: ShackValueName) -> Option<ShackValue> {
        let shown = self.0.lock().expect("shown");
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::ShackValue(value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    fn revision(&self) -> Option<i64> {
        match self.last_shack_value(ShackValueName::Revision)? {
            ShackValue::Revision(revision) => Some(revision),
            _ => None,
        }
    }
}

/// Whether it holds before the time is up.
fn comes_within(max: Duration, mut holds: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + max;
    while !holds() {
        if Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Waits for what the product owes: that it does not come is its fail.
#[track_caller]
fn holds_within(what: &str, max: Duration, holds: impl Fn() -> bool) {
    let came = comes_within(max, holds);
    assert!(came, "{what}: did not come within {max:?}");
}

/// How the wait for the logged QSO stands.
#[derive(Debug, PartialEq, Eq)]
enum QsoWait {
    GoesOn,
    /// The QSO with this callsign is kept.
    Kept(String),
    /// The repetition limit has halted the sending, and no QSO is kept.
    HaltedByLimit,
}

/// A limit reached that is gone again, as after an answer that came late, ends nothing.
fn qso_wait(shown: &Shown) -> QsoWait {
    let limit = shown.last_station_value(StationValueName::RepetitionLimitReached);
    let kept = shown.find(|c| match c {
        UiChange::StationItem(A, sourced) => match &sourced.item {
            StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
            _ => None,
        },
        _ => None,
    });
    match kept {
        Some(call) => QsoWait::Kept(call),
        None if limit == Some(StationValue::RepetitionLimitReached(true)) => QsoWait::HaltedByLimit,
        None => QsoWait::GoesOn,
    }
}

#[test]
fn the_wait_for_the_logged_qso_ends_at_the_repetition_limit_that_stands() {
    let limit = |reached| UiChange::StationValue(A, StationValue::RepetitionLimitReached(reached));
    let kept = || {
        let qso = LogQSO {
            contact_id: "c-0001".into(),
            station_letter: "A".into(),
            call: "W9XYZ".into(),
            qso_date: "20261220".into(),
            time_on: "120130".into(),
        };
        let item = StationItem::QsoKept(QSOKept { qso });
        UiChange::StationItem(A, SourcedItem { source: None, item })
    };
    let waits = |changes: Vec<UiChange>| {
        let changes = changes.into_iter().map(Arc::new).collect();
        qso_wait(&Shown(Arc::new(Mutex::new(changes))))
    };
    assert_eq!(waits(vec![]), QsoWait::GoesOn);
    assert_eq!(waits(vec![limit(false)]), QsoWait::GoesOn);
    let reached = vec![limit(false), limit(true)];
    assert_eq!(waits(reached), QsoWait::HaltedByLimit);
    let gone = vec![limit(true), limit(false)];
    assert_eq!(waits(gone), QsoWait::GoesOn, "the last one counts");
    let logged = vec![limit(true), kept()];
    assert_eq!(waits(logged), QsoWait::Kept("W9XYZ".into()));
}

#[track_caller]
fn act(uis: &Arc<dyn UisSeam>, act: UiAct) -> ActAnswer {
    let (answer, answered) = mpsc::channel();
    uis.act(
        act,
        Box::new(move |a| {
            let _ = answer.send(a);
        }),
    );
    answered
        .recv_timeout(Duration::from_secs(30))
        .expect("an answer")
}

/// Windows' COMMTIMEOUTS.
#[repr(C)]
struct CommTimeouts {
    read_interval: u32,
    read_multiplier: u32,
    read_constant: u32,
    write_multiplier: u32,
    write_constant: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn SetCommTimeouts(file: *mut c_void, timeouts: *const CommTimeouts) -> i32;
}

/// The test's own end of COM4, open for nobody else; a reading ends after 50 ms with nothing.
/// It opens only where no other holds the port: before the program starts and once it has ended.
fn open_com4() -> std::io::Result<File> {
    let options = &mut OpenOptions::new();
    let options = options.read(true).write(true).share_mode(0);
    let port = options.open(r"\\.\COM4")?;
    let timeouts = CommTimeouts {
        read_interval: 0,
        read_multiplier: 0,
        read_constant: 50,
        write_multiplier: 0,
        write_constant: 50,
    };
    // SAFETY: the handle is open, and Windows only reads the structure during the call.
    let set = unsafe { SetCommTimeouts(port.as_raw_handle(), &timeouts) };
    assert_ne!(set, 0, "the timeouts of COM4");
    Ok(port)
}

/// The IC-7300 simulator's own answer to a CI-V command, asked by the test at COM4: the data after
/// the command, empty for a command taken. It is asked `tries` times for 1 s each; a failed write
/// or read is no answer.
#[track_caller]
fn answer_within(port: &mut File, command: &[u8], tries: u64) -> Option<Vec<u8>> {
    let ask = [&[0xFE, 0xFE, 0x94, 0xE0], command, &[0xFD]].concat();
    for _ in 0..tries {
        let _ = port.write_all(&ask);
        let until = Instant::now() + Duration::from_secs(1);
        let mut frame = Vec::new();
        let mut byte = [0];
        while Instant::now() < until {
            match port.read(&mut byte) {
                Ok(0) => continue,
                Ok(_) => {}
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                }
            }
            frame.push(byte[0]);
            if byte[0] != 0xFD {
                continue;
            }
            if let [0xFE, 0xFE, 0xE0, 0x94, body @ .., 0xFD] = &frame[..] {
                if body == [0xFB] {
                    return Some(Vec::new());
                }
                assert_ne!(body, [0xFA], "the simulator refused {command:02X?}");
                if let Some(data) = body.strip_prefix(command) {
                    return Some(data.to_vec());
                }
            }
            frame.clear();
        }
    }
    None
}

/// Whether a sample of the band is not zero within STEP_MAX, heard at an input of the test's own
/// that is closed again. The band has noise at all times, so silence is the simulator's fault.
#[track_caller]
fn band_heard(sound: &BandSound) -> bool {
    let mut input = AudioInputSeam::open(&mut sound.clone(), INPUT);
    let not_zero = |data: &[u8]| {
        let mut samples = data.chunks_exact(4);
        samples.any(|s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]) != 0.0)
    };
    comes_within(STEP_MAX, || {
        assert_whole(sound);
        let events = input.events();
        events
            .iter()
            .any(|e| matches!(e, AudioInputEvent::Buffer(b) if not_zero(&b.data)))
    })
}

/// CI-V 1C 00: whether the radio transmits.
const TRANSMITS: [u8; 2] = [0x1C, 0x00];

/// The test's own end of COM4 before the program starts, where the IC-7300 simulator answers:
/// without it the TestRun can judge nothing.
#[track_caller]
pub fn ic_7300_before_the_start(band_mode: OperatingMode) -> File {
    let prepare = prepare(band_mode);
    let mut port =
        open_com4().unwrap_or_else(|e| panic!("{prepare}. COM4 is not there or not free: {e}"));
    assert!(
        answer_within(&mut port, &TRANSMITS, STEP_MAX.as_secs()).is_some(),
        "{prepare}. The IC-7300 simulator did not answer at COM4 within {STEP_MAX:?}"
    );
    port
}

/// The simulator's answer to a CI-V command; where it gives none, the TestRun can judge nothing.
#[track_caller]
pub fn simulator_answers(port: &mut File, command: &[u8]) -> Vec<u8> {
    answer_within(port, command, 10).unwrap_or_else(|| {
        panic!("inconclusive: the IC-7300 simulator did not answer {command:02X?} at COM4")
    })
}

/// Whether the simulator transmits, by its own answer.
#[track_caller]
pub fn simulator_transmits(port: &mut File) -> bool {
    match simulator_answers(port, &TRANSMITS)[..] {
        [on] => on == 1,
        ref other => panic!("whether the simulator transmits: {other:02X?}"),
    }
}

/// An order to the simulator, in the words `ic7300_simulator.py` (class Tester) knows. The line
/// goes past the capture of the test's output, in one piece.
pub fn tester(does: &str) {
    let _ = stderr().write_all(format!("TESTER: {does}\n").as_bytes());
}

/// The program in service on the simulators, with the IC-7300 named and station A on 20 m. One
/// that is dropped without `close`, by a test that fails, is closed then, so that the next test
/// finds COM4 free.
pub struct OnSimulators {
    program: Option<ShackProgram>,
    uis: Arc<dyn UisSeam>,
    ends: Arc<Mutex<Vec<HamlibEnd>>>,
    sound: BandSound,
    pub shown: Shown,
    pub data_directory: PathBuf,
    folder: Option<TestFolder>,
}

impl OnSimulators {
    /// `band_mode` is the OperatingMode of the band simulator. Both simulators are looked at before
    /// the program starts.
    #[track_caller]
    pub fn start(band_mode: OperatingMode) -> OnSimulators {
        let prepare = prepare(band_mode);
        let sound = joined(&prepare);
        drop(ic_7300_before_the_start(band_mode));
        assert!(
            band_heard(&sound),
            "{prepare}. The band gave nothing but silence for {STEP_MAX:?}"
        );
        let folder = TestFolder::new();
        let directory = folder.join("data");
        // The test's own settings: PSK Reporter off, no UDPTarget, no LoTW station location.
        let settings = first_settings(format!("127.0.0.1:{}", free_port()));
        assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
        assert!(settings.udp_targets.is_empty() && settings.lotw_station_location.is_none());
        put_settings(&directory, settings);

        let lock_file = folder.join("shack.lock");
        let on = on_the_pc(&sound, directory.clone(), lock_file, || {
            Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
        });
        let ends = Arc::clone(&on.hamlib_ends);
        let program = ShackProgram::start(on.seams);
        let uis = program.uis();
        let shown = Shown::follow(&uis);
        let run = OnSimulators {
            program: Some(program),
            uis,
            ends,
            sound,
            shown,
            data_directory: directory,
            folder: Some(folder),
        };
        run.until("the shack in service", Duration::from_secs(60), || {
            run.life() == ShackLife::InService
        });

        // The link comes up: the IC-7300 named as the radio list offers it.
        let ic_7300 = || {
            let list = run.uis.radio_list();
            list.into_iter()
                .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
        };
        run.until("the IC-7300 in the radio list", STEP_MAX, || {
            ic_7300().is_some()
        });
        let choice = ic_7300();
        let answer = save_anew_on_the_pc(
            || run.shown.revision(),
            |save| run.act(UiAct::Shack(ShackAct::SaveShack(save))),
            vec![SettingChange::Radio(choice), SettingChange::SliceCount(1)],
        );
        assert!(taken(&answer), "the radio named: {answer:?}");
        run.until("the link up and station A active", STEP_MAX, || {
            run.slice_live()
        });
        let choose = StationAct::ChooseBand(ChooseBand {
            band: "20m".into(),
            dial_frequency_hz: None,
        });
        assert!(taken(&run.act(UiAct::Station(A, choose))));
        run
    }

    fn life(&self) -> ShackLife {
        self.program.as_ref().expect("the program runs").life()
    }

    #[track_caller]
    pub fn until(&self, what: &str, max: Duration, holds: impl Fn() -> bool) {
        holds_within(what, max, || {
            assert_whole(&self.sound);
            holds()
        });
    }

    #[track_caller]
    pub fn act(&self, asked: UiAct) -> ActAnswer {
        act(&self.uis, asked)
    }

    pub fn slice_live(&self) -> bool {
        self.shown.last_station_value(StationValueName::SliceLive)
            == Some(StationValue::SliceLive(true))
    }

    /// A message of the band simulator decoded and ranked at station A since the mark.
    pub fn decoded_since(&self, mark: usize) -> bool {
        let decoded = |c: &UiChange| match c {
            UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::RankedMessage(_)) =>
            {
                Some(())
            }
            _ => None,
        };
        !self.shown.all_from(mark, decoded).is_empty()
    }

    /// Every exchange with the radio that has ended, in order.
    pub fn exchanges(&self) -> Vec<HamlibEnd> {
        self.ends.lock().expect("the exchanges").clone()
    }

    /// The close: the program ends, COM4 is free and the simulator receives. The port is the
    /// test's then.
    #[track_caller]
    pub fn close(&mut self) -> File {
        let _closing = self.act(UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)));
        self.until("the shack ended", Duration::from_secs(60), || {
            self.life() == ShackLife::Ended
        });
        let _ = self.program.take().expect("the program").wait();
        assert_whole(&self.sound);
        let mut port = open_com4().expect("COM4 is free once the program has ended");
        let transmits = simulator_transmits(&mut port);
        assert!(!transmits, "the simulator still transmits");
        port
    }
}

impl Drop for OnSimulators {
    fn drop(&mut self) {
        let Some(program) = self.program.take() else {
            return;
        };
        let close = UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer));
        self.uis.act(close, Box::new(|_| {}));
        let end = Instant::now() + Duration::from_secs(60);
        while program.life() != ShackLife::Ended {
            if Instant::now() > end {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = program.wait();
    }
}

/// What a run on the simulators leaves for its test: the dataDirectory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub data_directory: PathBuf,
    pub call: String,
}

/// One run of the frame with a QSO. `set_mode` is the OperatingMode the operator sets at station A
/// before the CQ; `None` leaves the one the settings start with.
pub fn qso_on_the_simulators(set_mode: Option<OperatingMode>) -> RunOnSimulators {
    let mut run = OnSimulators::start(set_mode.unwrap_or(OperatingMode::Ft8));

    // The operator sets the OperatingMode, which the station shows.
    if let Some(operating_mode) = set_mode {
        let set = StationAct::SetOperatingMode(SetOperatingMode { operating_mode });
        let answer = run.act(UiAct::Station(A, set));
        assert!(taken(&answer), "the OperatingMode set: {answer:?}");
        run.until("the OperatingMode shown", STEP_MAX, || {
            run.shown
                .last_station_value(StationValueName::OperatingMode)
                == Some(StationValue::OperatingMode(operating_mode))
        });
    }

    // Receive decodes the band.
    run.until("a message of the band decoded", STEP_MAX, || {
        run.decoded_since(0)
    });

    // One QSO runs: the CQ, the answer of the band simulator's station, and the QSO logged.
    let cq = run.act(UiAct::Station(A, StationAct::StartCq(StartCQ)));
    assert!(taken(&cq), "StartCQ: {cq:?}");
    run.until("the QSO logged", QSO_MAX, || {
        let wait = qso_wait(&run.shown);
        assert_ne!(
            wait,
            QsoWait::HaltedByLimit,
            "no QSO logged: the repetition limit halted the sending"
        );
        wait != QsoWait::GoesOn
    });
    let QsoWait::Kept(call) = qso_wait(&run.shown) else {
        panic!("the QSO kept");
    };

    // The end: the release before the close, and the port free.
    let _port = run.close();
    let ends = run.exchanges();
    let keyed = ends
        .iter()
        .rposition(|(x, a)| matches!(x, HamlibExchange::Key { .. }) && a.is_ok());
    let released = ends
        .iter()
        .rposition(|(x, a)| *x == HamlibExchange::Release && a == &Ok(HamlibAnswer::Done));
    let closed = ends.iter().rposition(|(x, _)| *x == HamlibExchange::Close);
    let (Some(keyed), Some(released), Some(closed)) = (keyed, released, closed) else {
        panic!("keyed, released and closed: {ends:?}");
    };
    assert!(keyed < released && released < closed, "{ends:?}");
    RunOnSimulators {
        _folder: run.folder.take().expect("the folder"),
        data_directory: run.data_directory.clone(),
        call,
    }
}

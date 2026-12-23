//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time. `OnSimulators` starts the program on COM4 with the radio named
//! and station A on 20 m, and closes it with COM4 free and the simulator receiving.
//! `qso_on_the_simulators` puts one whole QSO between the two, from StartCQ until it is kept.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{stderr, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{ChooseBand, HamlibAnswer, HamlibExchange};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, ShackValueName,
    StationAct, StationItem, StationValue, StationValueName,
};

use crate::common::program::{
    first_settings, free_port, on_the_pc, put_settings, save_anew_on_the_pc, taken, HamlibEnd,
};
use crate::common::TestFolder;

/// What the run needs, all of it on this PC, under the reservation `simulator`.
fn prepare(mode: OperatingMode) -> String {
    let band_mode = match mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    format!(
        "inconclusive: prepare, under the reservation simulator, the IC-7300 simulator on COM5 of \
         the com0com pair COM4/COM5 at 115200 baud and CI-V address 94; the FT-8 Band Simulator \
         in {band_mode} with the callsign K1ABC and one station that answers a CQ, started on two \
         virtual audio cables; and the AudioEndpoint ids the product uses: WSJT_RUST_TEST_BAND_RECORD, \
         from which it records the band, and WSJT_RUST_TEST_BAND_PLAY, to which it plays"
    )
}

fn prepared(name: &str, prepare: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{prepare}. Missing: {name}"))
}

/// The time the band simulator and the IC-7300 simulator take at most to answer for a step.
pub const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);

/// Everything the UIs were given, in order.
pub struct Shown(Arc<Mutex<Vec<Arc<UiChange>>>>);

impl Shown {
    fn follow(uis: &Arc<dyn UisSeam>) -> Shown {
        let shown = Arc::new(Mutex::new(Vec::new()));
        let (changes, coming) = mpsc::channel();
        shown.lock().expect("shown").extend(uis.follow(changes));
        let kept = Arc::clone(&shown);
        thread::spawn(move || {
            for change in coming {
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

#[track_caller]
fn holds_within(what: &str, max: Duration, prepare: &str, holds: impl Fn() -> bool) {
    let end = Instant::now() + max;
    while !holds() {
        assert!(Instant::now() < end, "{what} within {max:?}; {prepare}");
        thread::sleep(Duration::from_millis(100));
    }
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
pub fn open_com4() -> File {
    let options = &mut OpenOptions::new();
    let port = options
        .read(true)
        .write(true)
        .share_mode(0)
        .open(r"\\.\COM4")
        .expect("COM4 is free while no program runs");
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
    port
}

/// The IC-7300 simulator's own answer to a CI-V command, asked by the test at COM4: the data after
/// the command, empty for a command taken; none where it does not answer.
pub fn simulator_answers(port: &mut File, command: &[u8]) -> Option<Vec<u8>> {
    let ask = [&[0xFE, 0xFE, 0x94, 0xE0], command, &[0xFD]].concat();
    for _ in 0..10 {
        port.write_all(&ask).ok()?;
        let until = Instant::now() + Duration::from_secs(1);
        let mut frame = Vec::new();
        let mut byte = [0];
        while Instant::now() < until {
            if port.read(&mut byte).ok()? == 0 {
                continue;
            }
            frame.push(byte[0]);
            if byte[0] != 0xFD {
                continue;
            }
            if let [0xFE, 0xFE, 0xE0, 0x94, body @ .., 0xFD] = &frame[..] {
                if body == [0xFB] {
                    return Some(Vec::new());
                }
                if let Some(data) = body.strip_prefix(command) {
                    return Some(data.to_vec());
                }
            }
            frame.clear();
        }
    }
    None
}

/// Whether the simulator transmits, by its answer to CI-V 1C 00.
pub fn simulator_transmits(port: &mut File) -> Option<bool> {
    match simulator_answers(port, &[0x1C, 0x00])?[..] {
        [on] => Some(on == 1),
        _ => None,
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
    pub shown: Shown,
    pub program_directory: PathBuf,
    pub prepare: String,
    folder: Option<TestFolder>,
}

impl OnSimulators {
    /// `band_mode` is the OperatingMode of the band simulator.
    #[track_caller]
    pub fn start(band_mode: OperatingMode) -> OnSimulators {
        let prepare = prepare(band_mode);
        let record_from = prepared("WSJT_RUST_TEST_BAND_RECORD", &prepare);
        let play_to = prepared("WSJT_RUST_TEST_BAND_PLAY", &prepare);
        let folder = TestFolder::new();
        let directory = folder.join("program");
        std::fs::create_dir_all(&directory).expect("the program's directory");
        // The test's own settings: PSK Reporter off, no UDPTarget, no LoTW station location.
        let mut settings = first_settings(format!("127.0.0.1:{}", free_port()));
        settings.input_audio_endpoint = Some(record_from);
        settings.output_audio_endpoint = Some(play_to);
        assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
        assert!(settings.udp_targets.is_empty() && settings.lotw_station_location.is_none());
        put_settings(&directory, settings);

        let on = on_the_pc(directory.clone(), folder.join("shack.lock"), || {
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
            shown,
            program_directory: directory,
            prepare,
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
        holds_within(what, max, &self.prepare, holds);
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
        let mut port = open_com4();
        assert_eq!(
            simulator_transmits(&mut port),
            Some(false),
            "the simulator receives"
        );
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

/// What a run on the simulators leaves for its test: the program's directory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub program_directory: PathBuf,
    pub call: String,
    pub prepare: String,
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
    let kept_call = || {
        run.shown.find(|c| match c {
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
                _ => None,
            },
            _ => None,
        })
    };
    run.until("the QSO logged", QSO_MAX, || kept_call().is_some());
    let call = kept_call().expect("the QSO kept");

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
        program_directory: run.program_directory.clone(),
        call,
        prepare: run.prepare.clone(),
    }
}

//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time: the program started on COM4, the radio named, station A on
//! 20 m in the OperatingMode asked for, one QSO from StartCQ until it is kept, then the close with
//! the release before it and COM4 free.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{
    audio_packet, AudioInputEvent, AudioInputSeam, ChooseBand, HamlibAnswer, HamlibExchange,
    WindowsAudio,
};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_shacktime::TimeOfDayMs;
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, StationAct, StationItem,
    StationValue, StationValueName,
};

use crate::common::program::{
    first_settings, free_port, on_the_pc, put_settings, save_anew_on_the_pc, taken,
};
use crate::common::TestFolder;

/// What the run needs, all of it on this PC, under the reservation `simulator`. It stands in the
/// messages for a variable that is missing and for the looks before the program starts.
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
const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);

struct Shown(Arc<Mutex<Vec<Arc<UiChange>>>>);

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

    fn any(&self, matches: impl Fn(&UiChange) -> bool) -> bool {
        self.0.lock().expect("shown").iter().any(|c| matches(c))
    }

    fn find<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        self.0.lock().expect("shown").iter().find_map(|c| found(c))
    }

    fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        let shown = self.0.lock().expect("shown");
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    fn revision(&self) -> Option<i64> {
        let shown = self.0.lock().expect("shown");
        shown.iter().rev().find_map(|change| match &**change {
            UiChange::ShackValue(ShackValue::Revision(revision)) => Some(*revision),
            _ => None,
        })
    }
}

/// Waits for what the product owes: that it does not come is its fail.
#[track_caller]
fn holds_within(what: &str, max: Duration, holds: impl Fn() -> bool) {
    let end = Instant::now() + max;
    while !holds() {
        assert!(Instant::now() < end, "{what}: did not come within {max:?}");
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
/// It opens only where no other holds the port.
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

/// The IC-7300 simulator's own answer to CI-V 1C 00, asked by the test at COM4: whether it
/// transmits. It is asked `tries` times for 1 s each; a failed write or read is no answer.
fn simulator_transmits(port: &mut File, tries: u64) -> Option<bool> {
    const ASK: [u8; 7] = [0xFE, 0xFE, 0x94, 0xE0, 0x1C, 0x00, 0xFD];
    for _ in 0..tries {
        let _ = port.write_all(&ASK);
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
            if let [0xFE, 0xFE, 0xE0, 0x94, 0x1C, 0x00, on, 0xFD] = frame[..] {
                return Some(on == 1);
            }
            frame.clear();
        }
    }
    None
}

/// The sample on full scale 1 from which the band counts as heard.
const BAND_HEARD: f32 = 0.001;

/// Why the band is not heard at the AudioEndpoint the product will record it from, which the test
/// opens itself and closes again; none when it is.
fn band_missing(record_from: &str) -> Option<String> {
    let mut stream = WindowsAudio.open(record_from);
    let mut format = None;
    let end = Instant::now() + STEP_MAX;
    while Instant::now() < end {
        for event in stream.events() {
            match (event, format) {
                (AudioInputEvent::Opened(opened), _) => format = Some(opened),
                (AudioInputEvent::Buffer(buffer), Some(format)) => {
                    let packet = audio_packet(format, &buffer, TimeOfDayMs(0));
                    let mut samples = packet.iter().flat_map(|p| &p.samples);
                    if samples.any(|s| s.abs() >= BAND_HEARD) {
                        return None;
                    }
                }
                (AudioInputEvent::BuffersLost, _) => {}
                (other, _) => return Some(format!("it does not open: {other:?}")),
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    Some(match format {
        Some(_) => format!("no sample reached {BAND_HEARD} within {STEP_MAX:?}"),
        None => format!("it did not open within {STEP_MAX:?}"),
    })
}

/// The looks at the simulators before the program starts: without them the TestRun can judge
/// nothing.
#[track_caller]
fn simulators_answer_before_the_start(record_from: &str, prepare: &str) {
    let mut port =
        open_com4().unwrap_or_else(|e| panic!("{prepare}. COM4 is not there or not free: {e}"));
    assert!(
        simulator_transmits(&mut port, STEP_MAX.as_secs()).is_some(),
        "{prepare}. The IC-7300 simulator did not answer at COM4 within {STEP_MAX:?}"
    );
    drop(port);
    if let Some(why) = band_missing(record_from) {
        panic!("{prepare}. The band at WSJT_RUST_TEST_BAND_RECORD: {why}");
    }
}

/// What a run on the simulators leaves for its test: the program's directory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub program_directory: PathBuf,
    pub call: String,
}

/// One run of the frame. `set_mode` is the OperatingMode the operator sets at station A before
/// the CQ; `None` leaves the one the settings start with.
pub fn qso_on_the_simulators(set_mode: Option<OperatingMode>) -> RunOnSimulators {
    let prepare = prepare(set_mode.unwrap_or(OperatingMode::Ft8));
    let until = |what: &str, max: Duration, holds: &dyn Fn() -> bool| {
        holds_within(what, max, holds);
    };
    let record_from = prepared("WSJT_RUST_TEST_BAND_RECORD", &prepare);
    let play_to = prepared("WSJT_RUST_TEST_BAND_PLAY", &prepare);
    simulators_answer_before_the_start(&record_from, &prepare);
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
    until("the shack in service", Duration::from_secs(60), &|| {
        program.life() == ShackLife::InService
    });

    // The link comes up: the IC-7300 named as the radio list offers it.
    let ic_7300 = || {
        let list = uis.radio_list();
        list.into_iter()
            .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
    };
    until("the IC-7300 in the radio list", STEP_MAX, &|| {
        ic_7300().is_some()
    });
    let choice = ic_7300();
    let answer = save_anew_on_the_pc(
        || shown.revision(),
        |save| act(&uis, UiAct::Shack(ShackAct::SaveShack(save))),
        vec![SettingChange::Radio(choice), SettingChange::SliceCount(1)],
    );
    assert!(taken(&answer), "the radio named: {answer:?}");
    until("the link up and station A active", STEP_MAX, &|| {
        shown.last_station_value(StationValueName::SliceLive) == Some(StationValue::SliceLive(true))
    });
    let choose = StationAct::ChooseBand(ChooseBand {
        band: "20m".into(),
        dial_frequency_hz: None,
    });
    assert!(taken(&act(&uis, UiAct::Station(A, choose))));

    // The operator sets the OperatingMode, which the station shows.
    if let Some(operating_mode) = set_mode {
        let set = StationAct::SetOperatingMode(SetOperatingMode { operating_mode });
        let answer = act(&uis, UiAct::Station(A, set));
        assert!(taken(&answer), "the OperatingMode set: {answer:?}");
        until("the OperatingMode shown", STEP_MAX, &|| {
            shown.last_station_value(StationValueName::OperatingMode)
                == Some(StationValue::OperatingMode(operating_mode))
        });
    }

    // Receive decodes the band.
    until("a message of the band decoded", STEP_MAX, &|| {
        shown.any(|c| {
            matches!(c, UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::RankedMessage(_)))
        })
    });

    // One QSO runs: the CQ, the answer of the band simulator's station, and the QSO logged.
    let cq = act(&uis, UiAct::Station(A, StationAct::StartCq(StartCQ)));
    assert!(taken(&cq), "StartCQ: {cq:?}");
    let kept_call = || {
        shown.find(|c| match c {
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
                _ => None,
            },
            _ => None,
        })
    };
    until("the QSO logged", QSO_MAX, &|| kept_call().is_some());
    let call = kept_call().expect("the QSO kept");

    // The end: the release before the close, and the port free.
    let _closing = act(
        &uis,
        UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)),
    );
    until("the shack ended", Duration::from_secs(60), &|| {
        program.life() == ShackLife::Ended
    });
    let _ = program.wait();
    let ends = ends.lock().expect("the exchanges").clone();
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
    let mut port = open_com4().expect("COM4 is free once the program has ended");
    let transmits = simulator_transmits(&mut port, 10)
        .expect("inconclusive: the IC-7300 simulator did not answer at COM4 after the program");
    assert!(!transmits, "the simulator still transmits");
    RunOnSimulators {
        _folder: folder,
        program_directory: directory,
        call,
    }
}

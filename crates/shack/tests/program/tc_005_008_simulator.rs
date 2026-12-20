//! TC-005-008 'The program on the simulators', on the assembled program in the PC's own time.
//!
//! radioKind cat runs here; radioKind flexRadio stays outstanding until the FlexRadio's real link
//! and a FlexRadio simulator are there ('flex-waits'): a TestFake at FlexSessionSeam does not prove
//! the connection.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wstx_qso::StartCQ;
use wstx_radiocontroller::{ChooseBand, HamlibAnswer, HamlibExchange};
use wstx_settings::StationLetter::A;
use wstx_settings::{RadioKind, SaveShack, SettingChange};
use wstx_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wstx_ui::{
    ActAnswer, ShackAct, ShackCloseAnswer, ShackValue, StationAct, StationItem, StationValue,
    StationValueName,
};

use crate::common::program::{first_settings, free_port, on_the_pc, put_settings, taken};
use crate::common::TestFolder;

/// What the run needs, all of it on this PC, under the reservation `simulator`.
const PREPARE: &str = "inconclusive: prepare, under the reservation simulator, the IC-7300 \
    simulator on COM5 of the com0com pair COM4/COM5 at 115200 baud and CI-V address 94; the FT-8 \
    Band Simulator in FT8 with the callsign K1ABC and one station that answers a CQ, started on \
    two virtual audio cables; and the AudioEndpoint ids the product uses: WSTX_TEST_BAND_RECORD, \
    from which it records the band, and WSTX_TEST_BAND_PLAY, to which it plays";

fn prepared(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{PREPARE}. Missing: {name}"))
}

/// The time the band simulator and the IC-7300 simulator take at most to answer for a step.
const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO of FT8 with one answer: CQ, report, RR73 and the 73 heard, with periods missed.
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

#[track_caller]
fn until(what: &str, max: Duration, holds: impl Fn() -> bool) {
    let end = Instant::now() + max;
    while !holds() {
        assert!(Instant::now() < end, "{what} within {max:?}; {PREPARE}");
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
fn open_com4() -> File {
    let options = &mut OpenOptions::new();
    let port = options
        .read(true)
        .write(true)
        .share_mode(0)
        .open(r"\\.\COM4")
        .expect("COM4 is free once the program has ended");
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

/// The IC-7300 simulator's own answer to CI-V 1C 00, asked by the test at COM4: whether it
/// transmits.
fn simulator_transmits(port: &mut File) -> Option<bool> {
    const ASK: [u8; 7] = [0xFE, 0xFE, 0x94, 0xE0, 0x1C, 0x00, 0xFD];
    for _ in 0..10 {
        port.write_all(&ASK).ok()?;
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
            if let [0xFE, 0xFE, 0xE0, 0x94, 0x1C, 0x00, on, 0xFD] = frame[..] {
                return Some(on == 1);
            }
            frame.clear();
        }
    }
    None
}

// Proves: TC-005-008-P
// Factor: radioKind=cat
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator; runs in the suite shack-simulator"]
fn the_program_on_the_simulators_runs_a_qso_and_frees_the_port() {
    let record_from = prepared("WSTX_TEST_BAND_RECORD");
    let play_to = prepared("WSTX_TEST_BAND_PLAY");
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

    let on = on_the_pc(directory, folder.join("shack.lock"), || {
        Box::new(wstx_hamlib::LinkedHamlib::new())
    });
    let ends = Arc::clone(&on.hamlib_ends);
    let program = ShackProgram::start(on.seams);
    let uis = program.uis();
    let shown = Shown::follow(&uis);
    until("the shack in service", Duration::from_secs(60), || {
        program.life() == ShackLife::InService
    });

    // The link comes up: the IC-7300 named as the radio list offers it.
    let ic_7300 = || {
        let list = uis.radio_list();
        list.into_iter()
            .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
    };
    until("the IC-7300 in the radio list", STEP_MAX, || {
        ic_7300().is_some()
    });
    let choice = ic_7300();
    let save = SaveShack {
        expected_revision: shown.revision(),
        changes: vec![SettingChange::Radio(choice), SettingChange::SliceCount(1)],
    };
    let answer = act(&uis, UiAct::Shack(ShackAct::SaveShack(save)));
    assert!(taken(&answer), "the radio named: {answer:?}");
    until("the link up and station A active", STEP_MAX, || {
        shown.last_station_value(StationValueName::SliceLive) == Some(StationValue::SliceLive(true))
    });
    let choose = StationAct::ChooseBand(ChooseBand { band: "20m".into() });
    assert!(taken(&act(&uis, UiAct::Station(A, choose))));

    // Receive decodes the band.
    until("a message of the band decoded", STEP_MAX, || {
        shown.any(|c| {
            matches!(c, UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::RankedMessage(_)))
        })
    });

    // One QSO runs: the CQ, the answer of the band simulator's station, and the QSO logged.
    let cq = act(&uis, UiAct::Station(A, StationAct::StartCq(StartCQ)));
    assert!(taken(&cq), "StartCQ: {cq:?}");
    until("the QSO logged", QSO_MAX, || {
        shown.any(|c| {
            matches!(c, UiChange::StationItem(A, sourced)
                if matches!(sourced.item, StationItem::QsoKept(_)))
        })
    });

    // The end: the release before the close, and the port free.
    let _closing = act(
        &uis,
        UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)),
    );
    until("the shack ended", Duration::from_secs(60), || {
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
    let mut port = open_com4();
    assert_eq!(
        simulator_transmits(&mut port),
        Some(false),
        "the simulator receives"
    );
}

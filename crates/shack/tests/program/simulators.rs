//! The frame of the runs of the assembled program on the IC-7300 simulator and the FT-8 Band
//! Simulator, in the PC's own time: the program started on COM4, the radio named, station A on
//! 20 m in the OperatingMode asked for, one QSO from StartCQ until it is kept, where the test asks
//! for it another callsign and the new start after it, then the close with the release before it
//! and COM4 free.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_qso::StartCQ;
use wsjt_rust_radiocontroller::{ChooseBand, HamlibAnswer, HamlibExchange};
use wsjt_rust_ranking::WorkedBeforeResult;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, StationAct, StationItem,
    StationValue, StationValueName,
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
const STEP_MAX: Duration = Duration::from_secs(180);
/// A QSO with one answer: CQ, report, RRR and the 73 heard, with periods of FT8 missed; a period
/// of FT4 is shorter.
const QSO_MAX: Duration = Duration::from_secs(8 * 60);
/// The time in which the band simulator's stations, which work each other, let each be heard.
const HEARD_MAX: Duration = Duration::from_secs(10 * 60);
/// The longest a run of the shack takes to start or to end.
const LIFE_MAX: Duration = Duration::from_secs(60);

/// What the UIs of one run of the shack have shown.
struct Shown {
    changes: Arc<Mutex<Vec<Arc<UiChange>>>>,
    /// The run has ended and dropped its followers.
    ended: Arc<AtomicBool>,
}

impl Shown {
    /// Follows the UIs of a run; none where that run has ended, which keeps no follower.
    fn follow(uis: &Arc<dyn UisSeam>) -> Option<Shown> {
        let (changes, coming) = mpsc::channel();
        let mut first = uis.follow(changes);
        match coming.try_recv() {
            Ok(change) => first.push(change),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return None,
        }
        let shown = Arc::new(Mutex::new(first));
        let ended = Arc::new(AtomicBool::new(false));
        let (kept, over) = (Arc::clone(&shown), Arc::clone(&ended));
        thread::spawn(move || {
            for change in coming {
                kept.lock().expect("shown").push(change);
            }
            over.store(true, Ordering::SeqCst);
        });
        Some(Shown {
            changes: shown,
            ended,
        })
    }

    fn any(&self, matches: impl Fn(&UiChange) -> bool) -> bool {
        self.find(|c| matches(c).then_some(())).is_some()
    }

    fn find<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        let shown = self.changes.lock().expect("shown");
        shown.iter().find_map(|c| found(c))
    }

    fn last<T>(&self, found: impl Fn(&UiChange) -> Option<T>) -> Option<T> {
        let shown = self.changes.lock().expect("shown");
        shown.iter().rev().find_map(|c| found(c))
    }

    fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        self.last(|change| match change {
            UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
            _ => None,
        })
    }

    fn revision(&self) -> Option<i64> {
        self.last(|change| match change {
            UiChange::ShackValue(ShackValue::Revision(revision)) => Some(*revision),
            _ => None,
        })
    }
}

/// The callsign of the station that sends this message: the word after the addressee, or after the
/// CQ and its directive.
pub fn sender(content: &str) -> Option<&str> {
    let mut words = content.split_whitespace();
    let is_cq = words.next()? == "CQ";
    let second = words.next()?;
    let is_directive = |word: &str| !word.chars().any(|c| c.is_ascii_digit()) || word.len() < 3;
    if is_cq && is_directive(second) {
        return words.next();
    }
    Some(second)
}

#[test]
fn the_sender_of_a_message_is_found() {
    assert_eq!(sender("CQ W9XYZ EN37"), Some("W9XYZ"));
    assert_eq!(sender("CQ DX W9XYZ EN37"), Some("W9XYZ"));
    assert_eq!(sender("CQ W9XYZ"), Some("W9XYZ"));
    assert_eq!(sender("K1ABC W9XYZ -10"), Some("W9XYZ"));
    assert_eq!(sender("CQ"), None);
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

/// What a run on the simulators leaves for its test: the dataDirectory, in a folder kept
/// as long as this, and the call of the QSO kept.
pub struct RunOnSimulators {
    _folder: TestFolder,
    pub data_directory: PathBuf,
    pub call: String,
    pub prepare: String,
}

/// The program on the simulators while it runs. Dropped before `ends`, as after a failure, it is
/// ended by the end of the PC's session, so that the next test finds COM4 free.
pub struct OnSimulators {
    folder: Option<TestFolder>,
    pub data_directory: PathBuf,
    program: Option<ShackProgram>,
    uis: Arc<dyn UisSeam>,
    shown: Shown,
    ends: Arc<Mutex<Vec<HamlibEnd>>>,
    session_ends: Arc<AtomicBool>,
    prepare: String,
}

impl OnSimulators {
    /// The program started, the IC-7300 named and station A on 20 m, decoding the band. `set_mode`
    /// is the OperatingMode the operator sets at station A; `None` leaves the one the settings
    /// start with.
    pub fn start(set_mode: Option<OperatingMode>) -> OnSimulators {
        let prepare = prepare(set_mode.unwrap_or(OperatingMode::Ft8));
        let record_from = prepared("WSJT_RUST_TEST_BAND_RECORD", &prepare);
        let play_to = prepared("WSJT_RUST_TEST_BAND_PLAY", &prepare);
        let folder = TestFolder::new();
        let data_directory = folder.join("data");
        // The test's own settings: PSK Reporter off, no UDPTarget, no LoTW station location.
        let mut settings = first_settings(format!("127.0.0.1:{}", free_port()));
        settings.input_audio_endpoint = Some(record_from);
        settings.output_audio_endpoint = Some(play_to);
        assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
        assert!(settings.udp_targets.is_empty() && settings.lotw_station_locations.is_empty());
        put_settings(&data_directory, settings);

        let on = on_the_pc(data_directory.clone(), folder.join("shack.lock"), || {
            Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
        });
        let ends = Arc::clone(&on.hamlib_ends);
        let session_ends = Arc::clone(&on.pc_session_ends);
        let program = ShackProgram::start(on.seams);
        let uis = program.uis();
        let shown = Shown::follow(&uis).expect("the run goes on");
        let run = OnSimulators {
            folder: Some(folder),
            data_directory,
            program: Some(program),
            uis,
            shown,
            ends,
            session_ends,
            prepare,
        };
        run.wait_in_service();

        // The link comes up: the IC-7300 named as the radio list offers it.
        let ic_7300 = || {
            let list = run.uis.radio_list();
            list.into_iter()
                .find(|c| c.kind == RadioKind::Cat && c.model.contains("IC-7300"))
        };
        run.until("the IC-7300 in the radio list", STEP_MAX, || {
            ic_7300().is_some()
        });
        let answer = run.save(vec![
            SettingChange::Radio(ic_7300()),
            SettingChange::SliceCount(1),
        ]);
        assert!(taken(&answer), "the radio named: {answer:?}");
        run.wait_active();
        let choose = StationAct::ChooseBand(ChooseBand {
            band: "20m".into(),
            dial_frequency_hz: None,
        });
        assert!(taken(&act(&run.uis, UiAct::Station(A, choose))));

        // The operator sets the OperatingMode, which the station shows.
        if let Some(operating_mode) = set_mode {
            let set = StationAct::SetOperatingMode(SetOperatingMode { operating_mode });
            let answer = act(&run.uis, UiAct::Station(A, set));
            assert!(taken(&answer), "the OperatingMode set: {answer:?}");
            run.until("the OperatingMode shown", STEP_MAX, || {
                run.shown
                    .last_station_value(StationValueName::OperatingMode)
                    == Some(StationValue::OperatingMode(operating_mode))
            });
        }

        // Receive decodes the band.
        run.until("a message of the band decoded", STEP_MAX, || {
            run.shown.any(|c| {
                matches!(c, UiChange::StationItem(A, sourced)
                    if matches!(sourced.item, StationItem::RankedMessage(_)))
            })
        });
        run
    }

    #[track_caller]
    fn until(&self, what: &str, max: Duration, holds: impl Fn() -> bool) {
        holds_within(what, max, &self.prepare, holds);
    }

    fn program(&self) -> &ShackProgram {
        self.program.as_ref().expect("the program")
    }

    fn save(&self, changes: Vec<SettingChange>) -> ActAnswer {
        save_anew_on_the_pc(
            || self.shown.revision(),
            |save| act(&self.uis, UiAct::Shack(ShackAct::SaveShack(save))),
            changes,
        )
    }

    fn wait_in_service(&self) {
        self.until("the shack in service", LIFE_MAX, || {
            self.program().life() == ShackLife::InService
        });
    }

    fn wait_active(&self) {
        self.until("the link up and station A active", STEP_MAX, || {
            self.shown.last_station_value(StationValueName::SliceLive)
                == Some(StationValue::SliceLive(true))
        });
    }

    /// One QSO: the CQ, the answer of the band simulator's station, and the QSO logged. Its call.
    pub fn qso(&self) -> String {
        let cq = act(&self.uis, UiAct::Station(A, StationAct::StartCq(StartCQ)));
        assert!(taken(&cq), "StartCQ: {cq:?}");
        let kept_call = || {
            self.shown.find(|c| match c {
                UiChange::StationItem(A, sourced) => match &sourced.item {
                    StationItem::QsoKept(kept) => Some(kept.qso.call.clone()),
                    _ => None,
                },
                _ => None,
            })
        };
        self.until("the QSO logged", QSO_MAX, || kept_call().is_some());
        kept_call().expect("the QSO kept")
    }

    /// How many exchanges with the simulator have ended so far, over every run of the shack.
    fn exchanges(&self) -> usize {
        self.ends.lock().expect("the exchanges").len()
    }

    /// Nothing has transmitted since: no key was given, and the simulator answered no reading of
    /// its transmission with on.
    #[track_caller]
    pub fn nothing_transmitted_since(&self, from: usize) {
        let ends = self
            .ends
            .lock()
            .expect("the exchanges")
            .split_at(from)
            .1
            .to_vec();
        let transmits = |(x, a): &HamlibEnd| {
            matches!(x, HamlibExchange::Key { .. })
                || (*x == HamlibExchange::ReadTransmitting && *a == Ok(HamlibAnswer::Switch(true)))
        };
        let on = ends.iter().find(|end| transmits(end));
        assert_eq!(on, None, "nothing transmits");
        let read = |(x, a): &HamlibEnd| {
            *x == HamlibExchange::ReadTransmitting && *a == Ok(HamlibAnswer::Switch(false))
        };
        assert!(ends.iter().any(read), "the simulator says that it receives");
        assert!(!self.shown.any(|c| matches!(
            c,
            UiChange::StationValue(
                A,
                StationValue::OnAir(true) | StationValue::TuneOn(true) | StationValue::AutoOn(true)
            )
        )));
    }

    /// The operator gives the shack another callsign: the shack ends, the release before the close
    /// of the link, and starts again. Returns once station A is active in the new run, with the
    /// exchanges that had ended when the run before had.
    pub fn callsign_changed(&mut self, callsign: &str) -> usize {
        let from = self.exchanges();
        let answer = self.save(vec![SettingChange::Callsign(callsign.into())]);
        assert!(taken(&answer), "the callsign {callsign}: {answer:?}");
        self.until("the end of the run before", LIFE_MAX, || {
            self.shown.ended.load(Ordering::SeqCst)
        });
        let closed = self.released_before_closed(from);
        let started = Instant::now();
        loop {
            assert_eq!(self.program().start_refusal(), None);
            let uis = self.program().uis();
            if let Some(shown) = Shown::follow(&uis) {
                (self.uis, self.shown) = (uis, shown);
                break;
            }
            assert!(started.elapsed() < LIFE_MAX, "no new start of the shack");
            thread::sleep(Duration::from_millis(20));
        }
        self.wait_in_service();
        self.wait_active();
        let shown = self.shown.last(|c| match c {
            UiChange::ShackValue(ShackValue::Callsign(callsign)) => Some(callsign.clone()),
            _ => None,
        });
        assert_eq!(shown.as_deref(), Some(callsign));
        closed + 1
    }

    /// The link's release and close since `from`, in this order; the place of the close.
    #[track_caller]
    fn released_before_closed(&self, from: usize) -> usize {
        let ends = self.ends.lock().expect("the exchanges").clone();
        let since = &ends[from..];
        // The first close: a new run may have opened the link already.
        let closed = since.iter().position(|(x, _)| *x == HamlibExchange::Close);
        let closed = closed.unwrap_or_else(|| panic!("closed: {since:?}"));
        let released =
            |(x, a): &HamlibEnd| *x == HamlibExchange::Release && *a == Ok(HamlibAnswer::Done);
        assert!(
            since[..closed].iter().any(released),
            "released, then closed: {since:?}"
        );
        from + closed
    }

    /// The standing of the station of this call, as the first message it sends in this run of the
    /// shack is ranked.
    pub fn standing_of(&self, call: &str) -> WorkedBeforeResult {
        let ranked = || {
            self.shown.find(|c| match c {
                UiChange::StationItem(A, sourced) => match &sourced.item {
                    StationItem::RankedMessage(ranked)
                        if sender(&ranked.decoded_message.content) == Some(call) =>
                    {
                        Some((**ranked).clone())
                    }
                    _ => None,
                },
                _ => None,
            })
        };
        let what = format!("inconclusive: {call} heard again");
        self.until(&what, HEARD_MAX, || ranked().is_some());
        let ranked = ranked().expect("its message");
        let content = &ranked.decoded_message.content;
        println!(
            "{call} heard again: {content}: {:?}",
            ranked.callsign_standing
        );
        ranked
            .callsign_standing
            .unwrap_or_else(|| panic!("a standing for {content}"))
    }

    /// The end: the release before the close, the port free and the simulator receiving.
    pub fn ends(mut self, call: String) -> RunOnSimulators {
        let _closing = act(
            &self.uis,
            UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)),
        );
        self.until("the shack ended", LIFE_MAX, || {
            self.program().life() == ShackLife::Ended
        });
        let _ = self.program.take().expect("the program").wait();
        let ends = self.ends.lock().expect("the exchanges").clone();
        let keyed = ends
            .iter()
            .rposition(|(x, a)| matches!(x, HamlibExchange::Key { .. }) && a.is_ok());
        let keyed = keyed.unwrap_or_else(|| panic!("keyed for the QSO: {ends:?}"));
        self.released_before_closed(keyed);
        let mut port = open_com4();
        assert_eq!(
            simulator_transmits(&mut port),
            Some(false),
            "the simulator receives"
        );
        RunOnSimulators {
            _folder: self.folder.take().expect("the folder"),
            data_directory: self.data_directory.clone(),
            call,
            prepare: self.prepare.clone(),
        }
    }
}

impl Drop for OnSimulators {
    fn drop(&mut self) {
        let Some(program) = self.program.take() else {
            return;
        };
        self.session_ends.store(true, Ordering::SeqCst);
        let end = Instant::now() + LIFE_MAX;
        while program.life() != ShackLife::Ended && Instant::now() < end {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// One run of the frame with one QSO, `set_mode` as `OnSimulators::start` takes it.
pub fn qso_on_the_simulators(set_mode: Option<OperatingMode>) -> RunOnSimulators {
    let run = OnSimulators::start(set_mode);
    let call = run.qso();
    run.ends(call)
}

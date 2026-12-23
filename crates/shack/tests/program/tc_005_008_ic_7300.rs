//! TC-005-008 'Every part up with the shack and ended before it ends', radioKind cat, on the real
//! IC-7300: the assembled program in the PC's own time, receiving only.
//!
//! A LiveTest, run by the tester under the reservation `IC-7300` with the principal present. The
//! program is given COM3 alone as its serial ports and the radio's USB Audio CODEC as the band's
//! input and output. It keys nothing: Auto stays off and Hold Tx on, no CQ and no Tune is given.
//! It lets four FT8 periods on 20 m pass and prints each decode, so that the run can be compared
//! with another receiver (the principal's WSJT-X).
//!
//! DeviceFeedback: the radio's own answers - those the program's Hamlib got (dial, RadioMode,
//! transmitting) and those the test reads itself on COM3 before and after the program. The dial,
//! the RadioMode, split, VOX and RF POWER are set back to what the test read before, also after a
//! failure, and read back.
//!
//! Nothing reaches the network: no logbook but the program's own in the test's folder, no logger
//! over UDP, no Club Log, no PSK Reporter, no LoTW.
//!
//! The radio's CI-V rate is `WSJT_RUST_TEST_RADIO_BAUD` (115200 when unset; the principal's IC-7300
//! answers at 9600), set before the command with `$env:WSJT_RUST_TEST_RADIO_BAUD = '9600'`.
//!
//! The suite `shack-simulator` runs every ignored test of wsjt-rust-shack; without the variables of
//! the IC-7300 this test opens no port and only says that it was skipped.

use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use wsjt_rust_radiocontroller::{
    ChooseBand, ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, RadioMode,
};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{OperatingMode, RadioKind, SettingChange};
use wsjt_rust_shack::{ShackLife, ShackProgram, UiAct, UiChange, UisSeam};
use wsjt_rust_ui::{
    ActAnswer, SetOperatingMode, ShackAct, ShackCloseAnswer, ShackValue, StationAct, StationItem,
    StationValue, StationValueName,
};

use crate::common::program::{
    first_settings, free_port, on_the_pc_at, put_settings, save_anew_on_the_pc, taken, HamlibEnd,
    DIAL_20M_FT8, PERIOD_MS, USB_DATA,
};
use crate::common::TestFolder;

/// The real IC-7300: its serial port, the variable of its CI-V rate with the rate where it is
/// unset, and its name in Hamlib's list.
const PORT: &str = "COM3";
const BAUD: &str = "WSJT_RUST_TEST_RADIO_BAUD";
const DEFAULT_BAUD: i64 = 115_200;
const MANUFACTURER: &str = "Icom";
const MODEL: &str = "IC-7300";

/// The variables of the run: the folder the live run writes below, and the AudioEndpoint ids of
/// the IC-7300's USB Audio CODEC.
const LIVE_FOLDER: &str = "WSJT_RUST_TEST_LIVE_FOLDER";
const RECORD: &str = "WSJT_RUST_TEST_IC7300_RECORD";
const PLAY: &str = "WSJT_RUST_TEST_IC7300_PLAY";

const PREPARE: &str = "inconclusive: prepare, under the reservation IC-7300 and with the \
    principal present, the IC-7300 switched on at COM3 (CI-V at WSJT_RUST_TEST_RADIO_BAUD baud, 115200 \
    when unset), nothing else holding COM3, and the variables WSJT_RUST_TEST_LIVE_FOLDER (an existing folder the live run may write \
    below), WSJT_RUST_TEST_IC7300_RECORD (the capture AudioEndpoint id of its USB Audio CODEC) and \
    WSJT_RUST_TEST_IC7300_PLAY (its render AudioEndpoint id)";

/// The periods the test lets pass.
const PERIODS: i64 = 4;
/// The time the radio and the program take at most for one step of the start.
const STEP_MAX: Duration = Duration::from_secs(180);
/// The latest a period's decodes come after its end: a period decoded late still counts.
const DECODED_MAX: Duration = Duration::from_secs(2 * PERIOD_MS as u64 / 1000);
/// The longest the program takes to end after the closing.
const END_MAX: Duration = Duration::from_secs(60);
/// The times of each exchange of the test's own on COM3.
const TIMES: ExchangeTimes = ExchangeTimes {
    answer_max_ms: 1000,
    exchange_max_ms: 5000,
};
/// RF POWER is a step of 1/255 of the radio's control; what is read back may differ by one.
const POWER_STEP: f64 = 1.0 / 255.0;

/// The variables of the run; none when none is set (the test is skipped), a panic when only some
/// are.
fn prepared() -> Option<(PathBuf, String, String)> {
    let read = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    let (folder, record, play) = (read(LIVE_FOLDER), read(RECORD), read(PLAY));
    if folder.is_none() && record.is_none() && play.is_none() {
        return None;
    }
    let missing =
        |v: Option<String>, name| v.unwrap_or_else(|| panic!("{PREPARE}. Missing: {name}"));
    let folder = PathBuf::from(missing(folder, LIVE_FOLDER));
    assert!(
        folder.is_dir(),
        "{PREPARE}. Not a folder: {}",
        folder.display()
    );
    Some((folder, missing(record, RECORD), missing(play, PLAY)))
}

/// The radio's CI-V rate in baud: `WSJT_RUST_TEST_RADIO_BAUD`, DEFAULT_BAUD when unset.
fn serial_rate() -> i64 {
    match std::env::var(BAUD) {
        Ok(rate) => rate
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{PREPARE}. {BAUD} = {rate:?}, no rate")),
        Err(_) => DEFAULT_BAUD,
    }
}

// ---------------------------------------------------------------------------------------------
// The test's own exchanges with the radio, while the program does not run.

/// One exchange on the linked Hamlib, waited for.
fn exchange(
    hamlib: &mut dyn HamlibSeam,
    exchange: HamlibExchange,
) -> Result<HamlibAnswer, ExchangeFailure> {
    let hangs = Instant::now() + Duration::from_millis(3 * TIMES.exchange_max_ms as u64);
    while !hamlib.ready() {
        assert!(Instant::now() < hangs, "Hamlib ready for {exchange:?}");
        thread::sleep(Duration::from_millis(10));
    }
    hamlib.begin(exchange.clone(), TIMES);
    loop {
        if let Some(end) = hamlib.ended() {
            return end;
        }
        assert!(Instant::now() < hangs, "the end of {exchange:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// The test's own link to the IC-7300 on COM3, closed when it goes.
struct OwnLink(Box<dyn HamlibSeam>);

impl OwnLink {
    fn open() -> OwnLink {
        let mut hamlib: Box<dyn HamlibSeam> = Box::new(wsjt_rust_hamlib::LinkedHamlib::new());
        let rig = hamlib
            .rigs()
            .into_iter()
            .find(|r| r.rig.manufacturer == MANUFACTURER && r.rig.model_name == MODEL)
            .expect("the IC-7300 in Hamlib's list");
        let open = HamlibExchange::Open {
            model: rig.model,
            serial_port: PORT.into(),
            serial_rate: serial_rate(),
        };
        let opened = exchange(&mut *hamlib, open);
        let link = OwnLink(hamlib);
        assert!(
            matches!(opened, Ok(HamlibAnswer::Opened(_))),
            "{PREPARE}. The IC-7300 at {PORT}: {opened:?}"
        );
        link
    }

    fn ask(&mut self, x: HamlibExchange) -> Result<HamlibAnswer, ExchangeFailure> {
        exchange(&mut *self.0, x)
    }

    fn read(&mut self) -> RadioState {
        let dial_hz = match self.ask(HamlibExchange::ReadFrequency) {
            Ok(HamlibAnswer::Frequency(hz)) => hz,
            other => panic!("the dial read: {other:?}"),
        };
        let radio_mode = match self.ask(HamlibExchange::ReadRadioMode) {
            Ok(HamlibAnswer::RadioMode(mode)) => mode,
            other => panic!("the RadioMode read: {other:?}"),
        };
        let switch = |answer| match answer {
            Ok(HamlibAnswer::Switch(on)) => Some(on),
            _ => None,
        };
        let split = switch(self.ask(HamlibExchange::ReadSplit));
        let vox = switch(self.ask(HamlibExchange::ReadVox));
        let output_power = match self.ask(HamlibExchange::ReadOutputPower) {
            Ok(HamlibAnswer::Level(level)) => Some(level),
            _ => None,
        };
        let transmitting = switch(self.ask(HamlibExchange::ReadTransmitting));
        RadioState {
            dial_hz,
            radio_mode,
            split,
            vox,
            output_power,
            transmitting,
        }
    }

    /// Sets back what differs from `was`; the setting of the mode before the dial, since a mode
    /// can move it.
    fn set_back(&mut self, was: &RadioState) {
        let now = self.read();
        if let (Some(split), true) = (was.split, was.split != now.split) {
            let _ = self.ask(HamlibExchange::SetSplit(split));
        }
        if was.radio_mode != now.radio_mode {
            // Without a width: the radio keeps the one it has.
            let _ = self.ask(HamlibExchange::SetRadioMode {
                mode: was.radio_mode,
                passband_hz: None,
            });
        }
        let _ = self.ask(HamlibExchange::SetFrequency(was.dial_hz));
        if let (Some(vox), true) = (was.vox, was.vox != now.vox) {
            let _ = self.ask(HamlibExchange::SetVox(vox));
        }
        if let (Some(power), Some(read)) = (was.output_power, now.output_power) {
            if (power - read).abs() > POWER_STEP / 2.0 {
                let _ = self.ask(HamlibExchange::SetOutputPower(power));
            }
        }
    }
}

impl Drop for OwnLink {
    fn drop(&mut self) {
        let _ = exchange(&mut *self.0, HamlibExchange::Close);
    }
}

/// What the test reads of the radio, by the radio's own answers; a value the radio does not give
/// is none.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RadioState {
    dial_hz: f64,
    radio_mode: RadioMode,
    split: Option<bool>,
    vox: Option<bool>,
    output_power: Option<f64>,
    transmitting: Option<bool>,
}

impl RadioState {
    /// Whether `now` is `self` again, RF POWER within one step of the radio's control.
    fn is_back(&self, now: &RadioState) -> bool {
        let power = match (self.output_power, now.output_power) {
            (Some(was), Some(now)) => (was - now).abs() <= POWER_STEP + 1e-9,
            (was, now) => was.is_none() || now.is_none(),
        };
        self.dial_hz == now.dial_hz
            && self.radio_mode == now.radio_mode
            && (self.split.is_none() || self.split == now.split)
            && (self.vox.is_none() || self.vox == now.vox)
            && power
    }
}

// ---------------------------------------------------------------------------------------------
// What the UIs show.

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

    fn all(&self) -> Vec<Arc<UiChange>> {
        self.0.lock().expect("shown").clone()
    }

    fn any(&self, matches: impl Fn(&UiChange) -> bool) -> bool {
        self.all().iter().any(|c| matches(c))
    }

    fn station_values(&self, name: StationValueName) -> Vec<StationValue> {
        self.all()
            .iter()
            .filter_map(|change| match &**change {
                UiChange::StationValue(A, value) if value.name() == name => Some(value.clone()),
                _ => None,
            })
            .collect()
    }

    fn last_station_value(&self, name: StationValueName) -> Option<StationValue> {
        self.station_values(name).pop()
    }

    fn revision(&self) -> Option<i64> {
        self.all().iter().rev().find_map(|change| match &**change {
            UiChange::ShackValue(ShackValue::Revision(revision)) => Some(*revision),
            _ => None,
        })
    }

    fn hold_tx(&self) -> Option<bool> {
        self.all().iter().rev().find_map(|change| match &**change {
            UiChange::ShackValue(ShackValue::HoldTx(on)) => Some(*on),
            _ => None,
        })
    }

    /// The last RankedList of station A for the period that starts at `period_start_ms`.
    fn ranked_list(&self, period_start_ms: i64) -> Option<Arc<UiChange>> {
        self.all().into_iter().rev().find(|change| {
            matches!(&**change, UiChange::StationItem(A, sourced)
                if matches!(&sourced.item, StationItem::RankedList(list)
                    if list.period_decoded.period_start_ms == period_start_ms))
        })
    }
}

#[track_caller]
fn until(what: &str, max: Duration, holds: impl Fn() -> bool) {
    let end = Instant::now() + max;
    while !holds() {
        assert!(Instant::now() < end, "{what} within {max:?}");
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

/// The PC's time of day, in ms since the Unix epoch.
fn pc_now_ms() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970");
    since.as_millis() as i64
}

/// HHMMSS of a time of day, as WSJT-X writes a period's start.
fn utc(ms: i64) -> String {
    let s = ms.div_euclid(1000).rem_euclid(86_400);
    format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60)
}

// ---------------------------------------------------------------------------------------------
// The run.

/// What the program and the radio show during the four periods: the decodes printed, each
/// period's checked.
fn receive_four_periods(uis: &Arc<dyn UisSeam>, shown: &Shown, ends: &Mutex<Vec<HamlibEnd>>) {
    // Hold Tx on and Auto off from the start ('CL-081-01').
    until("Hold Tx shown", STEP_MAX, || shown.hold_tx().is_some());
    assert_eq!(shown.hold_tx(), Some(true), "Hold Tx on");

    // The link comes up: the IC-7300 named as the radio list offers it.
    let ic_7300 = || {
        let list = uis.radio_list();
        list.into_iter()
            .find(|c| c.kind == RadioKind::Cat && c.model.contains(MODEL))
    };
    until("the IC-7300 in the radio list", STEP_MAX, || {
        ic_7300().is_some()
    });
    let answer = save_anew_on_the_pc(
        || shown.revision(),
        |save| act(uis, UiAct::Shack(ShackAct::SaveShack(save))),
        vec![
            SettingChange::Radio(ic_7300()),
            SettingChange::SliceCount(1),
        ],
    );
    assert!(taken(&answer), "the radio named: {answer:?}");
    until("the slice live and station A active", STEP_MAX, || {
        shown.last_station_value(StationValueName::SliceLive) == Some(StationValue::SliceLive(true))
    });

    // 20 m FT8.
    let ft8 = SetOperatingMode {
        operating_mode: OperatingMode::Ft8,
    };
    let answer = act(uis, UiAct::Station(A, StationAct::SetOperatingMode(ft8)));
    assert!(taken(&answer), "FT8: {answer:?}");
    let choose = StationAct::ChooseBand(ChooseBand {
        band: "20m".into(),
        dial_frequency_hz: None,
    });
    let answer = act(uis, UiAct::Station(A, choose));
    assert!(taken(&answer), "20 m: {answer:?}");
    until("20 m FT8 shown", STEP_MAX, || {
        shown.last_station_value(StationValueName::Band)
            == Some(StationValue::Band(Some("20m".into())))
            && shown.last_station_value(StationValueName::OperatingMode)
                == Some(StationValue::OperatingMode(OperatingMode::Ft8))
    });
    // DeviceFeedback: the radio itself answers 14.074 MHz, USB-D.
    until("the radio's dial at 14.074 MHz and USB-D", STEP_MAX, || {
        let ends = ends.lock().expect("the exchanges");
        let at = |answer: HamlibAnswer| {
            ends.iter().rev().find_map(|(x, a)| match (x, a) {
                (HamlibExchange::ReadFrequency, Ok(a @ HamlibAnswer::Frequency(_)))
                    if matches!(answer, HamlibAnswer::Frequency(_)) =>
                {
                    Some(*a == answer)
                }
                (HamlibExchange::ReadRadioMode, Ok(a @ HamlibAnswer::RadioMode(_)))
                    if matches!(answer, HamlibAnswer::RadioMode(_)) =>
                {
                    Some(*a == answer)
                }
                _ => None,
            }) == Some(true)
        };
        at(HamlibAnswer::Frequency(DIAL_20M_FT8)) && at(HamlibAnswer::RadioMode(USB_DATA))
    });
    assert!(
        shown
            .station_values(StationValueName::AutoOn)
            .iter()
            .all(|v| *v == StationValue::AutoOn(false)),
        "Auto off"
    );

    // Four whole periods from the next one on.
    let first = (pc_now_ms() / PERIOD_MS + 1) * PERIOD_MS;
    println!(
        "IC-7300 at {PORT}, 20 m FT8, dial {DIAL_20M_FT8} Hz: {PERIODS} periods from {}",
        utc(first)
    );
    println!("UTC     dB   DT Freq    Message");
    let mut decodes = 0;
    for n in 0..PERIODS {
        let start = first + n * PERIOD_MS;
        let decoded_by = start + PERIOD_MS + DECODED_MAX.as_millis() as i64;
        let wait = Duration::from_millis((decoded_by - pc_now_ms()).max(0) as u64);
        until(
            &format!("the decodes of {} shown", utc(start)),
            wait,
            || shown.ranked_list(start).is_some(),
        );
        // The RankedList may come again after a change: the last one stands.
        thread::sleep(Duration::from_millis(500));
        let change = shown.ranked_list(start).expect("the period's RankedList");
        let UiChange::StationItem(_, sourced) = &*change else {
            unreachable!()
        };
        let StationItem::RankedList(list) = &sourced.item else {
            unreachable!()
        };
        let period = &list.period_decoded;
        assert!(
            !period.transmit_period,
            "{}: received, not sent",
            utc(start)
        );
        println!(
            "-- {} {} decodes{}{}",
            utc(start),
            list.ranked_messages.len(),
            if period.complete { "" } else { ", partial" },
            if period.decoded_late { ", late" } else { "" },
        );
        for ranked in &list.ranked_messages {
            let m = &ranked.decoded_message;
            let marks = match (m.a_priori, m.low_confidence) {
                (Some(n), true) => format!(" a{n} ?"),
                (Some(n), false) => format!(" a{n}"),
                (None, true) => " ?".into(),
                (None, false) => String::new(),
            };
            println!(
                "{} {:>3} {:>4.1} {:>4} ~  {}{marks}",
                utc(m.period_start_ms),
                m.snr_db,
                m.dt_s,
                m.frequency_hz.round() as i64,
                m.content,
            );
            // The row's columns: UTC, dB, DT, Freq and Message ('CL-010-09', RowColumn).
            assert_eq!(m.period_start_ms, start, "the UTC of {m:?}");
            assert!(m.dt_s.is_finite(), "the DT of {m:?}");
            assert!(
                m.frequency_hz.is_finite() && m.frequency_hz > 0.0,
                "the Freq of {m:?}"
            );
            assert!(!m.content.trim().is_empty(), "the Message of {m:?}");
        }
        decodes += list.ranked_messages.len();
    }
    println!("{decodes} decodes in {PERIODS} periods");
    assert!(
        decodes > 0,
        "no decode in {PERIODS} periods on 20 m FT8: is the band open and the radio's audio there?"
    );

    // Nothing was sent: no transmission, no Tune, nothing to send, no QSO logged.
    assert!(
        !shown.any(|c| matches!(
            c,
            UiChange::StationValue(A, StationValue::OnAir(true))
                | UiChange::StationValue(A, StationValue::TuneOn(true))
                | UiChange::StationValue(A, StationValue::AutoOn(true))
        )),
        "never on the air, never Tune, never Auto"
    );
    assert!(
        !shown.any(|c| matches!(c, UiChange::StationItem(A, s)
            if matches!(s.item, StationItem::SentMessage(_) | StationItem::QsoKept(_)))),
        "nothing sent and nothing logged"
    );
}

// Proves: TC-005-008-P
// Factor: radioKind=cat
#[test]
#[ignore = "needs the real IC-7300 at COM3 and the principal; skipped without WSJT_RUST_TEST_IC7300_*"]
fn the_program_on_the_real_ic_7300_receives_four_periods_and_keys_nothing() {
    let Some((live_folder, record_from, play_to)) = prepared() else {
        println!("skipped: not the real IC-7300's run (no {LIVE_FOLDER}, {RECORD}, {PLAY}); COM3 untouched");
        return;
    };

    // What the radio is before the program: read by the test, and set back at the end.
    let before = OwnLink::open().read();
    println!("the IC-7300 before: {before:?}");
    assert_eq!(
        before.transmitting,
        Some(false),
        "the IC-7300 transmits before the run: the principal operates it"
    );

    let folder = TestFolder::below(&live_folder);
    let directory = folder.join("program");
    std::fs::create_dir_all(&directory).expect("the program's directory");
    // The test's own settings: Hold Tx on; PSK Reporter off, no UDPTarget, no LoTW.
    let mut settings = first_settings(format!("127.0.0.1:{}", free_port()));
    settings.input_audio_endpoint = Some(record_from);
    settings.output_audio_endpoint = Some(play_to);
    settings.hold_tx = true;
    assert!(!settings.reception_reports_sent && !settings.psk_spots_read);
    assert!(!settings.psk_spots_used && settings.psk_spots_broker.is_none());
    assert!(settings.udp_targets.is_empty() && settings.lotw_station_location.is_none());
    assert!(settings.tqsl_path.is_none());
    put_settings(&directory, settings);

    let on = on_the_pc_at(PORT, directory, folder.join("shack.lock"), || {
        Box::new(wsjt_rust_hamlib::LinkedHamlib::new())
    });
    let ends = Arc::clone(&on.hamlib_ends);
    let session_ends = Arc::clone(&on.pc_session_ends);
    let program = ShackProgram::start(on.seams);
    let uis = program.uis();
    let shown = Shown::follow(&uis);

    let run = panic::catch_unwind(AssertUnwindSafe(|| {
        until("the shack in service", Duration::from_secs(60), || {
            program.life() == ShackLife::InService
        });
        receive_four_periods(&uis, &shown, &ends);
    }));

    // The end, also after a failure: the closing; the PC's session ends where it does not end.
    let _closing = panic::catch_unwind(AssertUnwindSafe(|| {
        act(
            &uis,
            UiAct::Shack(ShackAct::ShackCloseAnswer(ShackCloseAnswer)),
        )
    }));
    let ended = |max: Duration| {
        let end = Instant::now() + max;
        while program.life() != ShackLife::Ended && Instant::now() < end {
            thread::sleep(Duration::from_millis(100));
        }
        program.life() == ShackLife::Ended
    };
    if !ended(END_MAX) {
        session_ends.store(true, Ordering::SeqCst);
        assert!(
            ended(END_MAX),
            "left over: the program does not end and holds COM3; the IC-7300 is not set back \
             (before: {before:?}); first failure: {:?}",
            run.as_ref().err().map(panic_text)
        );
    }
    let _ = program.wait();

    // Set back, and read back: the radio's own answers.
    let mut link = OwnLink::open();
    link.set_back(&before);
    let after = link.read();
    drop(link);
    println!("the IC-7300 after: {after:?}");
    println!("set back: {}", before.is_back(&after));
    if let Err(failure) = run {
        panic::resume_unwind(failure);
    }
    assert!(
        before.is_back(&after),
        "set back: before {before:?}, after {after:?}"
    );
    assert_eq!(after.transmitting, Some(false), "the IC-7300 receives");

    // DeviceFeedback of the run: the program opened COM3 alone, keyed nothing, every reading of
    // transmitting the radio answered was off, and it closed the link.
    let ends = ends.lock().expect("the exchanges").clone();
    assert!(
        ends.iter()
            .all(|(x, _)| !matches!(x, HamlibExchange::Key { .. })),
        "nothing keyed: {ends:?}"
    );
    assert!(
        ends.iter()
            .all(|(x, a)| *x != HamlibExchange::ReadTransmitting
                || !matches!(a, Ok(HamlibAnswer::Switch(true)))),
        "the radio never transmitted: {ends:?}"
    );
    assert!(
        ends.iter()
            .any(|(x, a)| *x == HamlibExchange::Close && a.is_ok()),
        "the link closed: {ends:?}"
    );
}

fn panic_text(failure: &Box<dyn std::any::Any + Send>) -> String {
    failure
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| failure.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

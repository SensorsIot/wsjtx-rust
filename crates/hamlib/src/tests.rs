//! The binding against Hamlib's dummy radio, which opens nothing, and against NET rigctl with a
//! listener of these tests on 127.0.0.1.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_radiocontroller::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, Meter, RadioAbility,
    RadioMode, RigModel, Sideband,
};

use crate::{exchange_end, ffi, locked, rig, Call, LinkedHamlib};

const DUMMY: RigModel = RigModel(1);
const NET_RIGCTL: RigModel = RigModel(2);
const IC_7300: RigModel = RigModel(3073);
/// Long enough for a busy PC; a test that meets it has failed.
const PATIENCE: Duration = Duration::from_secs(20);
/// The answer_max_ms of a call whose answer the listener keeps back: far longer than its test takes,
/// and still an end where the test never lets it go.
const KEPT_BACK_MS: i64 = 120_000;

const DATA_USB: RadioMode = RadioMode {
    sideband: Some(Sideband::Usb),
    data: true,
};

/// A LinkedHamlib that has Hamlib to itself: the next one is made when the thread of this one has made
/// its last call and closed its rig.
struct HamlibTurn {
    /// None once it is dropped.
    hamlib: Option<LinkedHamlib>,
    /// The thread of the LinkedHamlib holds it until its rig is gone.
    call: Weak<Mutex<Call>>,
    _turn: MutexGuard<'static, ()>,
}

impl HamlibTurn {
    fn new() -> Self {
        static TURN: Mutex<()> = Mutex::new(());
        // A test that failed in its turn has ended it like any other.
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let hamlib = LinkedHamlib::new();
        HamlibTurn {
            call: Arc::downgrade(&hamlib.call),
            hamlib: Some(hamlib),
            _turn: turn,
        }
    }
}

impl Deref for HamlibTurn {
    type Target = LinkedHamlib;

    fn deref(&self) -> &LinkedHamlib {
        self.hamlib.as_ref().expect("not dropped yet")
    }
}

impl DerefMut for HamlibTurn {
    fn deref_mut(&mut self) -> &mut LinkedHamlib {
        self.hamlib.as_mut().expect("not dropped yet")
    }
}

impl Drop for HamlibTurn {
    fn drop(&mut self) {
        drop(self.hamlib.take());
        // Without a limit: beside a call that still runs the next test could get a wrong value.
        while self.call.strong_count() > 0 {
            thread::sleep(Duration::from_millis(1));
        }
    }
}

fn open(model: RigModel, serial_port: &str) -> HamlibExchange {
    HamlibExchange::Open {
        model,
        serial_port: serial_port.to_owned(),
        serial_rate: 9600,
    }
}

fn wait_ready(hamlib: &LinkedHamlib) {
    let start = Instant::now();
    while !hamlib.ready() {
        assert!(start.elapsed() < PATIENCE, "Hamlib's call does not return");
        thread::sleep(Duration::from_millis(1));
    }
}

fn exchange(
    hamlib: &mut LinkedHamlib,
    exchange: HamlibExchange,
    answer_max_ms: i64,
    exchange_max_ms: i64,
) -> Result<HamlibAnswer, ExchangeFailure> {
    wait_ready(hamlib);
    hamlib.begin(
        exchange,
        ExchangeTimes {
            answer_max_ms,
            exchange_max_ms,
        },
    );
    let start = Instant::now();
    loop {
        if let Some(end) = hamlib.ended() {
            return end;
        }
        assert!(start.elapsed() < PATIENCE, "the exchange does not end");
        thread::sleep(Duration::from_millis(1));
    }
}

/// An exchange whose end is judged and not its time: a listener of these tests may answer late.
fn quick(hamlib: &mut LinkedHamlib, next: HamlibExchange) -> Result<HamlibAnswer, ExchangeFailure> {
    exchange(hamlib, next, 10_000, 15_000)
}

#[test]
fn the_registered_rigs_have_their_names_ports_rates_and_times() {
    let hamlib = HamlibTurn::new();
    let rigs = hamlib.rigs();
    let of = |model| rigs.iter().find(|r| r.model == model).expect("registered");
    let icom = of(IC_7300);
    assert_eq!(icom.rig.manufacturer, "Icom");
    assert_eq!(icom.rig.model_name, "IC-7300");
    assert!(icom.rig.on_serial_port);
    assert_eq!(
        (icom.lowest_serial_rate, icom.highest_serial_rate),
        (4800, 115_200)
    );
    assert_eq!(icom.timeout_ms, 1000);
    assert!(!of(DUMMY).rig.on_serial_port);
    assert!(!of(NET_RIGCTL).rig.on_serial_port);
    assert_eq!(rigs.iter().filter(|r| r.rig.on_serial_port).count(), 278);
    assert_eq!(rigs.len(), 313);
}

#[test]
fn the_dummy_radio_takes_and_gives_each_value() {
    let mut hamlib = HamlibTurn::new();
    let hamlib = &mut hamlib;
    let HamlibAnswer::Opened(can) = quick(hamlib, open(DUMMY, "none")).expect("opened") else {
        panic!("Open gives the capabilities");
    };
    for ability in [
        RadioAbility::KeyOverLink,
        RadioAbility::SetPower,
        RadioAbility::Split,
        RadioAbility::ReadAlc,
        RadioAbility::ReadSwr,
    ] {
        assert!(can.abilities.contains(&ability), "{ability:?}");
    }
    assert!(!can.abilities.contains(&RadioAbility::DataRadioMode));
    assert!(!can.rx_range_lists[0].is_empty());

    let done = Ok(HamlibAnswer::Done);
    let pairs = [
        (
            HamlibExchange::SetFrequency(14_074_000.0),
            HamlibExchange::ReadFrequency,
            HamlibAnswer::Frequency(14_074_000.0),
        ),
        (
            HamlibExchange::SetRadioMode {
                mode: DATA_USB,
                passband_hz: Some(3000),
            },
            HamlibExchange::ReadRadioMode,
            HamlibAnswer::RadioMode(DATA_USB),
        ),
        (
            HamlibExchange::SetRadioMode {
                mode: DATA_USB,
                passband_hz: None,
            },
            HamlibExchange::ReadRadioMode,
            HamlibAnswer::RadioMode(DATA_USB),
        ),
        (
            HamlibExchange::SetSplit(true),
            HamlibExchange::ReadSplit,
            HamlibAnswer::Switch(true),
        ),
        (
            HamlibExchange::SetSecondVfo(14_075_500.0),
            HamlibExchange::ReadSecondVfo,
            HamlibAnswer::Frequency(14_075_500.0),
        ),
        (
            HamlibExchange::SetSplit(false),
            HamlibExchange::ReadSplit,
            HamlibAnswer::Switch(false),
        ),
        (
            HamlibExchange::SetVox(true),
            HamlibExchange::ReadVox,
            HamlibAnswer::Switch(true),
        ),
        (
            HamlibExchange::SetOutputPower(0.35),
            HamlibExchange::ReadOutputPower,
            HamlibAnswer::Level(0.35),
        ),
        (
            HamlibExchange::Key { data_input: true },
            HamlibExchange::ReadTransmitting,
            HamlibAnswer::Switch(true),
        ),
        (
            HamlibExchange::Release,
            HamlibExchange::ReadTransmitting,
            HamlibAnswer::Switch(false),
        ),
    ];
    for (set, read, value) in pairs {
        let name = format!("{set:?}");
        assert_eq!(quick(hamlib, set), done, "{name}");
        assert_eq!(quick(hamlib, read), Ok(value), "after {name}");
    }
    for passband_hz in [Some(3000), None] {
        let mode = HamlibExchange::SetSecondVfoRadioMode {
            mode: DATA_USB,
            passband_hz,
        };
        assert_eq!(quick(hamlib, mode), done, "{passband_hz:?}");
    }
    for meter in [Meter::Alc, Meter::Swr] {
        assert!(matches!(
            quick(hamlib, HamlibExchange::ReadMeter(meter)),
            Ok(HamlibAnswer::Level(_))
        ));
    }
    assert_eq!(quick(hamlib, HamlibExchange::Close), done);
    // Nothing is open now: a reading fails, and a further close has nothing to do.
    assert_eq!(
        quick(hamlib, HamlibExchange::ReadFrequency),
        Err(ExchangeFailure::PortFailed)
    );
    assert_eq!(quick(hamlib, HamlibExchange::Close), done);
}

/// What rigctld tells of itself at the opening.
const DUMP: &str = "1\n2\n0\n\
    150000.000000 1500000000.000000 0x1ff -1 -1 0x17e00007 0xf\n0 0 0 0 0 0 0\n\
    150000.000000 1500000000.000000 0x1ff 5000 100000 0x17e00007 0xf\n0 0 0 0 0 0 0\n\
    0x1ff 1\n0 0\n0x1ff 2400\n0 0\n0\n0\n0\n0\n0 0 0 0 0 0 0\n0 0 0 0 0 0 0\n\
    0xffffffffffffffff\n0xffffffffffffffff\n0xffffffffffffffff\n0xffffffffffffffff\n0x0\n0x0\n\
    vfo_ops=0x0\nptt_type=0x1\ntargetable_vfo=0x0\nhas_set_vfo=1\nhas_get_vfo=1\nhas_set_freq=1\n\
    has_get_freq=1\ntimeout=0\nrig_model=1\nrigctld_version=Hamlib 4.7.2\ndone\n";

fn rigctld_answer(line: &str) -> &'static str {
    match line.split_whitespace().next().unwrap_or("") {
        "\\chk_vfo" | "\\get_lock_mode" | "t" | "\\get_ptt" => "0\n",
        "\\dump_state" => DUMP,
        "\\get_powerstat" => "1\n",
        "f" | "\\get_freq" => "14074000\n",
        "m" | "\\get_mode" => "USB\n2400\n",
        "v" | "\\get_vfo" => "VFOA\n",
        "s" | "\\get_split_vfo" => "0\nVFOA\n",
        _ => "RPRT 0\n",
    }
}

/// What becomes of the listener's answers.
#[derive(Clone, Copy, PartialEq)]
enum Answers {
    Given,
    /// None is given, also later.
    Never,
    /// Each waits until they are Given.
    KeptBack,
}

/// The answers now, and whether one is kept back.
struct Answering {
    now: Mutex<(Answers, bool)>,
    changed: Condvar,
}

impl Answering {
    fn now(&self) -> MutexGuard<'_, (Answers, bool)> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the next answer is given; waits while it is kept back.
    fn is_given(&self) -> bool {
        let mut now = self.now();
        while now.0 == Answers::KeptBack {
            now.1 = true;
            let changed = self.changed.wait(now);
            now = changed.unwrap_or_else(PoisonError::into_inner);
        }
        now.0 == Answers::Given
    }
}

/// A listener on 127.0.0.1 that answers as rigctld while its answers are given. A test that keeps
/// them back makes it after its HamlibTurn: dropped first, also by a failure, it lets go the call
/// that the turn waits for.
struct Listener {
    address: String,
    answering: Arc<Answering>,
}

impl Listener {
    fn new(answers: Answers) -> Self {
        let socket = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = socket.local_addr().expect("its address").to_string();
        let answering = Arc::new(Answering {
            now: Mutex::new((answers, false)),
            changed: Condvar::new(),
        });
        let for_thread = Arc::clone(&answering);
        thread::spawn(move || {
            while let Ok((mut stream, _)) = socket.accept() {
                let answering = Arc::clone(&for_thread);
                thread::spawn(move || {
                    let (mut waiting, mut buffer) = (String::new(), [0; 512]);
                    while let Ok(n @ 1..) = stream.read(&mut buffer) {
                        waiting.push_str(&String::from_utf8_lossy(&buffer[..n]));
                        while let Some(end) = waiting.find('\n') {
                            let line: String = waiting.drain(..=end).collect();
                            if answering.is_given() {
                                let _ = stream.write_all(rigctld_answer(&line).as_bytes());
                            }
                        }
                    }
                });
            }
        });
        Listener { address, answering }
    }

    fn set(&self, answers: Answers) {
        *self.answering.now() = (answers, false);
        self.answering.changed.notify_all();
    }

    /// Waits until a call of Hamlib waits for an answer that is kept back.
    fn wait_kept_back(&self) {
        let start = Instant::now();
        while !self.answering.now().1 {
            assert!(start.elapsed() < PATIENCE, "Hamlib asks nothing");
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.set(Answers::Given);
    }
}

#[test]
fn a_radio_that_falls_silent_ends_the_exchange_with_timeout() {
    let radio = Listener::new(Answers::Given);
    let mut hamlib = HamlibTurn::new();
    let hamlib = &mut hamlib;
    assert!(matches!(
        quick(hamlib, open(NET_RIGCTL, &radio.address)),
        Ok(HamlibAnswer::Opened(_))
    ));
    assert_eq!(
        quick(hamlib, HamlibExchange::ReadFrequency),
        Ok(HamlibAnswer::Frequency(14_074_000.0))
    );
    radio.set(Answers::Never);
    assert_eq!(
        exchange(hamlib, HamlibExchange::ReadFrequency, 100, 10_000),
        Err(ExchangeFailure::Timeout)
    );
    wait_ready(hamlib);
}

#[test]
fn the_exchange_ends_at_its_latest_end_while_the_call_still_runs() {
    let mut hamlib = HamlibTurn::new();
    let hamlib = &mut hamlib;
    let radio = Listener::new(Answers::Given);
    assert!(quick(hamlib, open(NET_RIGCTL, &radio.address)).is_ok());
    radio.set(Answers::KeptBack);
    let end = exchange(hamlib, HamlibExchange::ReadFrequency, KEPT_BACK_MS, 100);
    assert_eq!(end, Err(ExchangeFailure::Timeout));
    assert!(!hamlib.ready(), "the call waits for its answer");
    assert_eq!(hamlib.ended(), None, "an end is given once");
    radio.set(Answers::Given);
    wait_ready(hamlib);
    assert_eq!(hamlib.ended(), None, "what the call returned late is gone");
}

/// The listener says RPRT 0 to a setting and changes nothing: what Hamlib keeps of it is not what the
/// radio has.
#[test]
fn a_command_the_radio_did_not_carry_out_is_read_so() {
    let radio = Listener::new(Answers::Given);
    let mut hamlib = HamlibTurn::new();
    let hamlib = &mut hamlib;
    assert!(quick(hamlib, open(NET_RIGCTL, &radio.address)).is_ok());
    for _ in 0..50 {
        let done = Ok(HamlibAnswer::Done);
        assert_eq!(quick(hamlib, HamlibExchange::SetFrequency(7.0e6)), done);
        assert_eq!(
            quick(hamlib, HamlibExchange::ReadFrequency),
            Ok(HamlibAnswer::Frequency(14_074_000.0))
        );
        let key = HamlibExchange::Key { data_input: false };
        assert_eq!(quick(hamlib, key), done);
        assert_eq!(
            quick(hamlib, HamlibExchange::ReadTransmitting),
            Ok(HamlibAnswer::Switch(false))
        );
    }
}

#[test]
fn dropping_it_waits_for_no_call() {
    let mut hamlib = HamlibTurn::new();
    let radio = Listener::new(Answers::KeptBack);
    hamlib.begin(
        open(NET_RIGCTL, &radio.address),
        ExchangeTimes {
            answer_max_ms: KEPT_BACK_MS,
            exchange_max_ms: KEPT_BACK_MS,
        },
    );
    radio.wait_kept_back();
    drop(hamlib.hamlib.take());
    let runs = |call: Arc<Mutex<Call>>| locked(&call).running;
    assert!(hamlib.call.upgrade().is_some_and(runs), "the call runs");
    radio.set(Answers::Given);
    let call = Weak::clone(&hamlib.call);
    drop(hamlib);
    assert_eq!(call.strong_count(), 0, "the turn lasts as long as the call");
}

#[test]
fn a_port_that_cannot_be_opened_fails_and_is_closed() {
    let mut hamlib = HamlibTurn::new();
    // Port 1 of this PC: nothing listens there.
    let end = quick(&mut hamlib, open(NET_RIGCTL, "127.0.0.1:1"));
    assert!(matches!(
        end,
        Err(ExchangeFailure::PortFailed | ExchangeFailure::Timeout)
    ));
    assert_eq!(
        quick(&mut hamlib, HamlibExchange::Close),
        Ok(HamlibAnswer::Done)
    );
}

#[test]
fn each_return_code_ends_the_exchange_as_the_seam_names_it() {
    let read = HamlibExchange::ReadFrequency;
    let set = HamlibExchange::SetFrequency(1.0);
    let open = open(DUMMY, "none");
    let rejected = Err(ExchangeFailure::Rejected);
    let protocol = Err(ExchangeFailure::Protocol);
    for (code, end) in [
        (0, Ok(())),
        (-1, rejected),
        (-2, Err(ExchangeFailure::PortFailed)),
        (-3, protocol),
        (-4, Err(ExchangeFailure::Unavailable)),
        (-5, Err(ExchangeFailure::Timeout)),
        (-6, Err(ExchangeFailure::PortFailed)),
        (-7, protocol),
        (-8, protocol),
        (-9, rejected),
        (-11, Err(ExchangeFailure::Unavailable)),
        (-12, rejected),
        (-13, protocol),
        (-14, protocol),
        (-16, rejected),
        (-17, rejected),
        (-18, Err(ExchangeFailure::Unavailable)),
        (-21, rejected),
        (-22, Err(ExchangeFailure::PortFailed)),
        (-99, protocol),
        (i32::MIN, protocol),
        (1, protocol),
    ] {
        for exchange in [&read, &set, &open] {
            assert_eq!(exchange_end(exchange, code), end, "{exchange:?} {code}");
        }
    }
    assert_eq!(exchange_end(&read, -10), rejected);
    assert_eq!(exchange_end(&set, -10), Ok(()));
    assert_eq!(exchange_end(&open, -10), protocol);
}

#[test]
fn a_passband_width_goes_to_hamlib_as_its_width_or_as_no_change() {
    assert_eq!(rig::passband_width(Some(3000)), Ok(3000));
    assert_eq!(rig::passband_width(None), Ok(-1), "RIG_PASSBAND_NOCHANGE");
    for no_width in [0, -1] {
        assert_eq!(
            rig::passband_width(Some(no_width)),
            Err(ExchangeFailure::Rejected),
            "{no_width}"
        );
    }
}

#[test]
fn a_radio_mode_and_a_transmit_state_are_read_from_hamlibs_constants() {
    assert_eq!(rig::radio_mode(ffi::MODE_PKTUSB), DATA_USB);
    let cw = rig::radio_mode(1 << 1);
    assert_eq!((cw.sideband, cw.data), (None, false));
    assert_eq!(rig::transmitting(0), Ok(false));
    for on in 1..=3 {
        assert_eq!(rig::transmitting(on), Ok(true));
    }
    assert_eq!(rig::transmitting(4), Err(ExchangeFailure::Protocol));
}

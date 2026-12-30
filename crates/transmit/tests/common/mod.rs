//! What the tests of the part Transmit share: the Bench, which runs the part with the real
//! ShackTime and the real Receive, wired as docs/sysml/shack/Shack.sysml connects them.
//!
//! TestFakes stand at the PC clock, at the passed time, and at the parts that stand above: the
//! transmitter twin, the QSO and Rx Frequency. They write to one record, so the order of all calls
//! is visible; a test plays the transmitter twin's answers itself.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

mod around_receive;
pub mod audio;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wsjt_rust_qso::{Message, PeriodParity, TransmissionCompleted, TransmissionStarted};
use wsjt_rust_receive as rx;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_shacktime as sh;
use wsjt_rust_transmit::*;

use around_receive::StationNow;

pub use wsjt_rust_settings::OperatingMode::{Ft4, Ft8};

/// The start of an even period in FT8 and in FT4, in ms since the Unix epoch.
pub const T0: i64 = 1_755_000_000_000;
pub const OWN: &str = "HB9BLA";
pub const HIS: &str = "K1ABC";
/// The message to send of a QSO, and the next one.
pub const TEXT: &str = "K1ABC HB9BLA JN47";
/// The Tx offset the station's StationRecord keeps.
pub const STORED_HZ: i64 = 1234;
/// The samples of one ms of a waveform, which is sampled at 48 kHz.
pub const SAMPLES_PER_MS: i64 = 48;

/// One call Transmit made, in the order of all of them. The samples of a Waveform stand in
/// `Bench::waveforms`.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Need(Option<TransmitterNeed>),
    Request(RequestTransmitter),
    Release { at_halt: bool },
    Waveform { skip_samples: usize },
    Tone { hz: f64 },
    HaltAudio,
    Started(Message),
    Completed(Message),
    Packed(String),
    Sent(Message),
}

#[derive(Clone, Default)]
struct Record {
    calls: Rc<RefCell<Vec<Call>>>,
    journal: Rc<RefCell<Vec<Entry>>>,
    waveforms: Rc<RefCell<Vec<Waveform>>>,
    packed: Rc<RefCell<VecDeque<rx::PackedText>>>,
}

impl Record {
    fn push(&self, call: Call) {
        self.calls.borrow_mut().push(call);
    }
}

impl QsoSeam for Record {
    fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        self.push(Call::Started(transmission_started.sent_message));
    }
    fn transmission_completed(&mut self, transmission_completed: TransmissionCompleted) {
        self.push(Call::Completed(transmission_completed.sent_message));
    }
}

impl ReceiveSeam for Record {
    fn packed_text(&mut self, packed_text: rx::PackedText) {
        self.push(Call::Packed(packed_text.text.clone()));
        self.packed.borrow_mut().push_back(packed_text);
    }
}

impl TransmitterTwinSeam for Record {
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>) {
        self.push(Call::Need(transmitter_need));
    }
    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter) {
        self.push(Call::Request(request_transmitter));
    }
    fn release_transmitter(&mut self, release_transmitter: ReleaseTransmitter) {
        self.push(Call::Release {
            at_halt: release_transmitter.at_halt,
        });
    }
    fn waveform(&mut self, waveform: Waveform) {
        self.push(Call::Waveform {
            skip_samples: waveform.skip_samples,
        });
        self.waveforms.borrow_mut().push(waveform);
    }
    fn tone(&mut self, tone: Tone) {
        self.push(Call::Tone {
            hz: tone.played_frequency_hz,
        });
    }
    fn halt_audio(&mut self, _: HaltAudio) {
        self.push(Call::HaltAudio);
    }
}

impl RxFrequencySeam for Record {
    fn sent_message(&mut self, sent_message: Message) {
        self.push(Call::Sent(sent_message));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Approved(TransmitterUse),
    Sent(Message),
    Ended(TransmitEnded),
}

impl JournalSeam for Record {
    fn transmit_started(&mut self, start: TransmitStarted) {
        self.journal
            .borrow_mut()
            .push(Entry::Approved(start.transmitter_use));
    }
    fn sent_message(&mut self, message: Message) {
        self.journal.borrow_mut().push(Entry::Sent(message));
    }
    fn transmit_ended(&mut self, end: TransmitEnded) {
        self.journal.borrow_mut().push(Entry::Ended(end));
    }
}

pub fn ended(transmitter_use: TransmitterUse, end_cause: TransmitEndCause) -> Entry {
    Entry::Ended(TransmitEnded {
        transmitter_use,
        end_cause,
        refusal: None,
        transmitter_refusal: None,
    })
}

pub fn denied(transmitter_use: TransmitterUse, reason: TransmitterRefusal) -> Entry {
    Entry::Ended(TransmitEnded {
        transmitter_use,
        end_cause: TransmitEndCause::Refused,
        refusal: None,
        transmitter_refusal: Some(reason),
    })
}

pub fn refused(transmitter_use: TransmitterUse, reason: TransmissionRefusal) -> Entry {
    Entry::Ended(TransmitEnded {
        transmitter_use,
        end_cause: TransmitEndCause::Refused,
        refusal: Some(reason),
        transmitter_refusal: None,
    })
}

/// The TestFake of the PC clock.
struct PcClock(Arc<AtomicI64>);

impl sh::PcTimeSeam for PcClock {
    fn time_of_day(&self) -> sh::TimeOfDayMs {
        sh::TimeOfDayMs(self.0.load(SeqCst))
    }
}

/// The TestFake of the passed time, which no change of the PC clock moves.
#[derive(Clone)]
struct Passed {
    now: Rc<Cell<i64>>,
    advance_after_read: Rc<Cell<i64>>,
}

impl PassedTimeSeam for Passed {
    fn read(&self) -> PassedTimeMs {
        let now = self.now.get();
        self.now.set(now + self.advance_after_read.take());
        PassedTimeMs(now)
    }
}

/// The real ShackTime, shared by the parts of the shack.
#[derive(Clone)]
pub struct ShackClock(Rc<RefCell<sh::ShackTime>>);

impl ShackTimeSeam for ShackClock {
    fn read(&self) -> sh::TxBeginValues {
        self.0.borrow().read_tx_begin()
    }
}

impl wsjt_rust_qso::ShackTimeSeam for ShackClock {
    fn current_time(&self) -> sh::CurrentTimeMs {
        self.0.borrow().read_shack_time()
    }
}

/// The real Receive of a station at rest that may transmit.
fn receive(shack_time: &ShackClock, passed: &Passed, mode: OperatingMode) -> rx::Receive {
    let passed = passed.clone();
    let station = move || StationNow {
        callsign: OWN.into(),
        operating_mode: of_receive(mode),
        activity_in_force: rx::Activity::None,
        transmit_allowed: true,
        auto_on: false,
        own_parity: PeriodParity::Even,
        last_transmission_start_ms: None,
        tx_offset_hz: STORED_HZ as f64,
        dial_frequency_hz: None,
        latest_start_pct: transmit::LATEST_START_PCT,
        a_priori_context: rx::APrioriContext {
            other_callsign: None,
            other_grid: None,
            step: 0,
            qso_active: false,
        },
    };
    around_receive::receive(&shack_time.0, move || passed.now.get(), station)
}

/// The OperatingMode as receive's crate defines it.
pub fn of_receive(mode: OperatingMode) -> rx::OperatingMode {
    match mode {
        Ft8 => rx::OperatingMode::Ft8,
        Ft4 => rx::OperatingMode::Ft4,
    }
}

/// The length of a period.
pub fn period_ms(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => rx::operating_mode_figures::FT8_PERIOD_MS,
        Ft4 => rx::operating_mode_figures::FT4_PERIOD_MS,
    }
}

/// The audio delay after the period start.
pub fn audio_delay_ms(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => start_window::FT8_AUDIO_DELAY_MS,
        Ft4 => start_window::FT4_AUDIO_DELAY_MS,
    }
}

/// How long after the period start its start window closes.
pub fn window_end_ms(mode: OperatingMode) -> i64 {
    period_ms(mode) * transmit::LATEST_START_PCT / 100
}

/// The length of a waveform: the 79 symbols of 160 ms of FT8, the 105 of 48 ms of FT4 with its
/// ramps (docs/reference/Protocol.md 2.6, 2.7).
pub fn waveform_ms(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => 79 * 160,
        Ft4 => 105 * 48,
    }
}

/// A request for a transmission at this Tx offset.
pub fn request(tx_offset_hz: f64) -> Call {
    request_for(tx_offset_hz, TransmitterUse::ForMessage)
}

pub fn request_for(tx_offset_hz: f64, transmitter_use: TransmitterUse) -> Call {
    Call::Request(RequestTransmitter {
        tx_offset_hz,
        transmitter_use,
    })
}

pub const RELEASE: Call = Call::Release { at_halt: false };

/// Transmit with its neighbours. Times are ms after T0.
pub struct Bench {
    pub transmit: Transmit,
    pub mode: OperatingMode,
    record: Record,
    receive: rx::Receive,
    pub shack_time: ShackClock,
    pc_clock: Arc<AtomicI64>,
    passed: Passed,
    /// The moment of the passed time.
    now: i64,
}

impl Bench {
    /// Transmit at the shack's start, 1 s before T0 and so in a period that is not its own, with
    /// nothing told to it yet.
    pub fn at_start(mode: OperatingMode, tx_offset_hz: Option<i64>) -> Bench {
        let now = -1000;
        let pc_clock = Arc::new(AtomicI64::new(T0 + now));
        let passed = Passed {
            now: Rc::new(Cell::new(5_000_000 + now)),
            advance_after_read: Rc::default(),
        };
        let shack_time = ShackClock(Rc::new(RefCell::new(sh::ShackTime::new(
            sh::ShackTimeSeams {
                pc_time: Box::new(PcClock(pc_clock.clone())),
            },
        ))));
        let record = Record::default();
        let transmit = Transmit::new(
            TransmitSeams {
                shack_time: Box::new(shack_time.clone()),
                passed_time: Box::new(passed.clone()),
                qso: Box::new(record.clone()),
                receive: Box::new(record.clone()),
                transmitter_twin: Box::new(record.clone()),
                rx_frequency: Box::new(record.clone()),
                journal: Box::new(record.clone()),
            },
            mode,
            tx_offset_hz,
        );
        Bench {
            transmit,
            mode,
            record,
            receive: receive(&shack_time, &passed, mode),
            shack_time,
            pc_clock,
            passed,
            now,
        }
    }

    /// The same with its slice live, its own periods the even ones and transmitting allowed.
    pub fn new(mode: OperatingMode) -> Bench {
        let mut b = Bench::at_start(mode, Some(STORED_HZ));
        b.tell(|t| t.slice_live_changed(true));
        b.tell(|t| t.own_parity_changed(PeriodParity::Even));
        b.tell(|t| t.transmit_allowed_changed(true));
        b.take();
        b
    }

    /// The same with TEXT to send.
    pub fn sending(mode: OperatingMode) -> Bench {
        let mut b = Bench::new(mode);
        b.message(TEXT);
        b.take();
        b
    }

    /// The same taken on until TEXT is on the air in the period at T0.
    pub fn on_the_air(mode: OperatingMode) -> Bench {
        let mut b = Bench::sending(mode);
        b.to(0);
        b.approve(0);
        b.to(audio_delay_ms(mode));
        assert!(
            b.take().contains(&Call::Waveform { skip_samples: 0 }),
            "the audio of the test's transmission is given"
        );
        b.tell(|t| t.audio_started(AudioStarted));
        b
    }

    /// One call of Transmit alone; then what it packed goes to receive, whose table comes back.
    pub fn only(&mut self, call: impl FnOnce(&mut Transmit)) {
        call(&mut self.transmit);
        let packed = std::mem::take(&mut *self.record.packed.borrow_mut());
        if packed.is_empty() {
            return;
        }
        for text in packed {
            self.receive.packed_text(text);
        }
        let table = self.receive.hashed_callsign_table();
        self.transmit.hashed_callsign_table_changed(table);
    }

    /// One call of Transmit, followed by its `run`.
    pub fn tell(&mut self, call: impl FnOnce(&mut Transmit)) {
        self.only(call);
        self.only(Transmit::run);
    }

    /// Time passes until `ms` after T0, with a `run` at least every RUN_INTERVAL_MS and one at
    /// that moment.
    pub fn to(&mut self, ms: i64) {
        assert!(ms >= self.now, "inconclusive: time does not go back");
        while self.now < ms {
            let step = (ms - self.now).min(Transmit::RUN_INTERVAL_MS as i64);
            self.pass(step);
            self.only(Transmit::run);
        }
    }

    /// Time passes without a `run`.
    pub fn pass(&mut self, ms: i64) {
        self.now += ms;
        self.pc_clock.fetch_add(ms, SeqCst);
        self.passed.now.set(self.passed.now.get() + ms);
    }

    /// The decoded signals show that the shack time is off: it is unsynchronized.
    pub fn unsynchronize(&mut self) {
        let mut shack_time = self.shack_time.0.borrow_mut();
        let band_timing = sh::BandTiming {
            evidence: sh::TimingEvidence::RhythmOff,
        };
        shack_time.band_timing(sh::StationLetter::A, band_timing);
        let condition = shack_time.read_tx_begin().time_condition;
        assert_eq!(
            condition,
            sh::ShackTimeCondition::Unsynchronized,
            "inconclusive: the shack time of the test"
        );
    }

    /// The QSO's message to send, to HIS.
    pub fn message(&mut self, text: &str) {
        self.tell(|t| t.message_to_send_changed(Some(text.into()), false, Some(HIS.into())));
    }

    /// The transmitter twin approves.
    pub fn approve(&mut self, shift_hz: i64) {
        self.tell(|t| t.approval_changed(true, shift_hz));
    }

    /// Move the PC clock without advancing the time measured since the request.
    pub fn adjust_clock(&self, ms: i64) {
        self.pc_clock.fetch_add(ms, SeqCst);
    }

    pub fn journal(&self) -> Vec<Entry> {
        std::mem::take(&mut *self.record.journal.borrow_mut())
    }

    /// Let time pass between the first window check and handing over the samples.
    pub fn approve_with_work(&mut self, shift_hz: i64, work_ms: i64) {
        self.passed.advance_after_read.set(work_ms);
        self.only(|t| t.approval_changed(true, shift_hz));
        self.pc_clock.fetch_add(work_ms, SeqCst);
        self.now += work_ms;
    }

    /// The calls since the last take.
    pub fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *self.record.calls.borrow_mut())
    }

    /// The same without what receive learns, for a test of the transmitter's course.
    pub fn take_course(&self) -> Vec<Call> {
        let mut calls = self.take();
        calls.retain(|c| !matches!(c, Call::Packed(_)));
        calls
    }

    /// Every Waveform given since the start.
    pub fn waveforms(&self) -> Vec<Waveform> {
        self.record.waveforms.borrow().clone()
    }

    /// The table of hashed callsigns that the real Receive has.
    pub fn table(&self) -> rx::HashedCallsignTable {
        self.receive.hashed_callsign_table()
    }
}

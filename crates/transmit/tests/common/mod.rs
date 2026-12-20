//! What the tests of the part Transmit share: the Bench, which runs the part with the real
//! ShackTime and the real Receive, wired as docs/sysml/shack/Shack.sysml connects them.
//!
//! TestFakes stand at the PC clock, at the passed time, and at the parts that stand above: the
//! transmitter twin, the QSO and Rx Frequency. They write to one record, so the order of all calls
//! is visible; a test plays the transmitter twin's answers itself. real_qso.rs joins the real QSO.

// Each test file compiles this module for itself and uses a part of it.
#![allow(dead_code)]

pub mod audio;
pub mod real_qso;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;

use wstx_qso::{Message, PeriodParity, TransmissionStarted};
use wstx_receive as rx;
use wstx_settings::OperatingMode;
use wstx_shacktime as sh;
use wstx_transmit::*;

pub use wstx_settings::OperatingMode::{Ft4, Ft8};

/// The start of an even period in FT8 and in FT4, in ms since the Unix epoch.
pub const T0: i64 = 1_755_000_000_000;
pub const HOUR_MS: i64 = 3_600_000;
pub const OWN: &str = "HB9BLA";
pub const HIS: &str = "K1ABC";
/// The message to send of a QSO, and the next one.
pub const TEXT: &str = "K1ABC HB9BLA JN47";
pub const NEXT_TEXT: &str = "K1ABC HB9BLA R-11";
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
    Packed(String),
    Sent(Message),
}

#[derive(Clone, Default)]
struct Record {
    calls: Rc<RefCell<Vec<Call>>>,
    waveforms: Rc<RefCell<Vec<Waveform>>>,
    packed: Rc<RefCell<VecDeque<rx::PackedText>>>,
    started: Rc<RefCell<VecDeque<TransmissionStarted>>>,
}

impl Record {
    fn push(&self, call: Call) {
        self.calls.borrow_mut().push(call);
    }
}

impl QsoSeam for Record {
    fn transmission_started(&mut self, transmission_started: TransmissionStarted) {
        self.push(Call::Started(transmission_started.sent_message.clone()));
        self.started.borrow_mut().push_back(transmission_started);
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

/// The TestFake of the PC clock.
struct PcClock(Arc<AtomicI64>);

impl sh::PcTimeSeam for PcClock {
    fn time_of_day(&self) -> sh::TimeOfDayMs {
        sh::TimeOfDayMs(self.0.load(SeqCst))
    }
}

/// The TestFake of the passed time, which no change of the PC clock moves.
#[derive(Clone)]
struct Passed(Rc<Cell<i64>>);

impl PassedTimeSeam for Passed {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.get())
    }
}

impl rx::PassedTimeSeam for Passed {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.get())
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

impl wstx_qso::ShackTimeSeam for ShackClock {
    fn current_time(&self) -> sh::CurrentTimeMs {
        self.0.borrow().read_shack_time()
    }
}

/// What the real Receive needs beside the shack time: the radio's slice without audio, the
/// station at rest, and readers of which none stands in these tests.
struct AroundReceive(ShackClock, rx::OperatingMode);

impl rx::ShackTimeSeam for AroundReceive {
    fn read(&self) -> rx::ShackTimeReading {
        let values = self.0 .0.borrow().read_receive_shack_time();
        rx::ShackTimeReading {
            current_time: rx::CurrentTimeMs(values.current_time.0),
            clock_correction: rx::ClockCorrectionMs(values.clock_correction.0),
        }
    }
    fn band_timing(&mut self, _: rx::BandTiming) {}
    fn clock_correction_request(&mut self, _: rx::ClockCorrectionRequest) {}
}

impl rx::SliceAudioSeam for AroundReceive {
    fn audio_ready(&self) -> bool {
        false
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        None
    }
}

impl rx::SettingsSeam for AroundReceive {
    fn callsign(&self) -> String {
        OWN.into()
    }
    fn enable_ap(&self) -> bool {
        false
    }
    fn decode_depth(&self) -> rx::DecodeDepth {
        rx::DecodeDepth::Fast
    }
    fn flatten(&self) -> bool {
        false
    }
}

impl rx::StationSeam for AroundReceive {
    fn operating_mode(&self) -> rx::OperatingMode {
        self.1
    }
    fn activity_in_force(&self) -> rx::Activity {
        rx::Activity::None
    }
    fn transmit_allowed(&self) -> bool {
        true
    }
    fn auto_on(&self) -> bool {
        false
    }
    fn own_parity(&self) -> PeriodParity {
        PeriodParity::Even
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        None
    }
    fn tx_offset_hz(&self) -> f64 {
        STORED_HZ as f64
    }
    fn on_air(&self) -> bool {
        false
    }
    fn latest_start_pct(&self) -> i64 {
        transmit::LATEST_START_PCT
    }
}

impl rx::QsoSeam for AroundReceive {
    fn a_priori_context(&self) -> rx::APrioriContext {
        rx::APrioriContext {
            other_callsign: None,
            other_grid: None,
            step: 0,
            qso_active: false,
        }
    }
}

impl rx::BandPictureSeam for AroundReceive {
    fn receive_ready_changed(&mut self, _: bool) {}
    fn decoder_run_in_work_changed(&mut self, _: bool) {}
    fn new_source(&mut self, _: rx::NewSource) {}
    fn decoded_message(&mut self, _: rx::DecodedMessage) {}
    fn period_decoded(&mut self, _: rx::PeriodDecoded) {}
}

impl rx::WaterfallSeam for AroundReceive {
    fn spectrum_row(&mut self, _: rx::SpectrumRow) {}
    fn detailed_spectrum_row(&mut self, _: rx::DetailedSpectrumRow) {}
}

fn receive(shack_time: &ShackClock, passed: &Passed, mode: OperatingMode) -> rx::Receive {
    let around = || Box::new(AroundReceive(shack_time.clone(), of_receive(mode)));
    let seams = rx::ReceiveSeams {
        slice_audio: around(),
        shack_time: around(),
        settings: around(),
        station: around(),
        qso: around(),
        band_picture: around(),
        waterfall: around(),
        passed_time: Box::new(passed.clone()),
        decoder_pace: Arc::new(rx::OperatingSystemDecoderPace),
    };
    rx::Receive::new(seams, None)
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
/// ramps (docs/sysml/shared/Protocol.md 2.6, 2.7).
pub fn waveform_ms(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => 79 * 160,
        Ft4 => 105 * 48,
    }
}

/// The passed time from the period start to the release deadline of a transmission whose audio
/// starts on time.
pub fn deadline_ms(mode: OperatingMode) -> i64 {
    let bound = match mode {
        Ft8 => release_limits::RELEASE_BOUND_FT8_MS,
        Ft4 => release_limits::RELEASE_BOUND_FT4_MS,
    };
    (audio_delay_ms(mode) + waveform_ms(mode) + release_limits::RELEASE_MARGIN_MS).min(bound)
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
pub const HALT_RELEASE: Call = Call::Release { at_halt: true };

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
        let passed = Passed(Rc::new(Cell::new(5_000_000 + now)));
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

    /// How long after its period start a transmission on time ends.
    pub fn mode_end(&self) -> i64 {
        audio_delay_ms(self.mode) + waveform_ms(self.mode)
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
        self.passed.0.set(self.passed.0.get() + ms);
    }

    /// The PC clock is set back by an hour; the time that has passed stays.
    pub fn set_pc_clock_back(&mut self) {
        self.pc_clock.fetch_sub(HOUR_MS, SeqCst);
        self.only(Transmit::run);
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
        self.tell(|t| t.message_to_send_changed(Some(text.into()), Some(HIS.into())));
    }

    /// The QSO takes its message away.
    pub fn no_message(&mut self) {
        self.tell(|t| t.message_to_send_changed(None, None));
    }

    /// The transmitter twin approves.
    pub fn approve(&mut self, shift_hz: i64) {
        self.tell(|t| t.approval_changed(true, shift_hz));
    }

    /// The transmitter twin refuses or takes its approval back.
    pub fn refuse(&mut self, reason: TransmitterRefusal) {
        self.tell(|t| t.transmitter_refused(TransmitterRefused { reason }));
    }

    /// The audio has ended; the transmitter twin then has the release it waits for.
    pub fn end_audio(&mut self) {
        self.tell(|t| t.audio_ended(AudioEnded));
    }

    /// The operator's Tune on, at this offset, or off.
    pub fn tune(&mut self, enabled: bool, tx_offset_hz: Option<f64>) {
        self.tell(|t| {
            t.set_tune(SetTune {
                enabled,
                tx_offset_hz,
            })
        });
    }

    /// Transmit in a Tune tone that plays since now.
    pub fn tone_plays(&mut self) {
        self.tune(true, None);
        self.approve(0);
        let hz = tune_tone::TONE_HZ as f64;
        assert!(
            self.take().contains(&Call::Tone { hz }),
            "the test's tone is given"
        );
        self.tell(|t| t.audio_started(AudioStarted));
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

    /// The TransmissionStarted items not yet given to the QSO.
    pub fn take_started(&self) -> Vec<TransmissionStarted> {
        self.record.started.borrow_mut().drain(..).collect()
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

/// The Message of a transmission in the period that starts `period_start` ms after T0.
pub fn sent(content: &str, frequency_hz: f64, period_start: i64) -> Message {
    Message {
        content: content.into(),
        frequency_hz,
        period_start_ms: T0 + period_start,
        snr_db: None,
    }
}

//! The real Transmit of station A on the radio thread of the radio controller's tests, with the
//! linked Hamlib, the IC-7300 simulator and a virtual cable, in the PC's own time.
//!
//! The product's list of serial ports holds COM4 alone (Setup::cat), so no other radio is asked.
//! What the radio says is read from the answers Hamlib gives, which come from the simulator.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_hamlib::LinkedHamlib;
use wsjt_rust_qso::{Message, PeriodParity, TransmissionStarted};
use wsjt_rust_radiocontroller::{
    ExchangeFailure, ExchangeTimes, HamlibAnswer, HamlibExchange, HamlibSeam, RegisteredRig,
    SplitOperation, WindowsAudio,
};
use wsjt_rust_shacktime::{PcTimeSeam, ShackTime, ShackTimeSeams, TimeOfDayMs, TxBeginValues};
use wsjt_rust_transmit::*;

use crate::ear::Ear;
use crate::world::radio::COM4;
use crate::world::{Event, Setup, World, A, DIAL_20M_FT8, FT8_PERIOD_MS};

/// Why the tests skip on the real IC-7300.
pub const ON_THE_CABLE: &str = "hears the transmitted audio on the virtual cable";

/// What these tests need, all of it on this PC.
pub const PREPARE: &str =
    "inconclusive: prepare the IC-7300 simulator on COM5 of the com0com pair \
    COM4/COM5 at 115200 baud, with an SWR near 1; a virtual audio cable at 48 kHz; and the \
    AudioEndpoint ids of its two ends: WSJT_RUST_TEST_CABLE_PLAY, to which the product plays, and \
    WSJT_RUST_TEST_CABLE_RECORD, from which the test records";

fn prepared(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{PREPARE}. Missing: {name}"))
}

/// The test's own recording end of the cable, open, with nothing to hear on it before the product
/// starts. From here on it has to be listened to: the stream drops what waits longer than
/// captureStream::QUEUE_MS.
#[track_caller]
fn ear_at_a_silent_cable(record_from: &str) -> Ear {
    let mut ear = Ear::at(record_from);
    let begun = Instant::now();
    while !ear.is_open() {
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "inconclusive: the recording end of the cable did not open within 5 s"
        );
        thread::sleep(Duration::from_millis(10));
        ear.listen();
    }
    // An idle cable first gives the rest of what was played on it last: it has to become silent.
    let begun = Instant::now();
    loop {
        ear.starts_anew();
        let anew = Instant::now();
        while anew.elapsed() < Duration::from_millis(500) {
            thread::sleep(Duration::from_millis(10));
            ear.listen();
        }
        let heard = crate::ear::sound(&ear.samples);
        if heard.is_none() {
            return ear;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(5),
            "inconclusive: there is sound on the cable before the product starts: {heard:?}"
        );
    }
}

pub type Answer = (HamlibExchange, Result<HamlibAnswer, ExchangeFailure>);

/// The linked Hamlib; every answer is written down.
struct WrittenDown {
    hamlib: LinkedHamlib,
    running: Option<HamlibExchange>,
    answers: Rc<RefCell<Vec<Answer>>>,
}

impl HamlibSeam for WrittenDown {
    fn rigs(&self) -> Vec<RegisteredRig> {
        self.hamlib.rigs()
    }
    fn begin(&mut self, exchange: HamlibExchange, times: ExchangeTimes) {
        if let HamlibExchange::Open { serial_port, .. } = &exchange {
            assert_eq!(serial_port, COM4, "no other port is opened");
        }
        self.running = Some(exchange.clone());
        self.hamlib.begin(exchange, times);
    }
    fn ended(&mut self) -> Option<Result<HamlibAnswer, ExchangeFailure>> {
        let end = self.hamlib.ended()?;
        let exchange = self.running.take().expect("an exchange begun");
        self.answers.borrow_mut().push((exchange, end.clone()));
        Some(end)
    }
    fn ready(&self) -> bool {
        self.hamlib.ready()
    }
}

struct PcClock(Arc<AtomicI64>);

impl PcTimeSeam for PcClock {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.0.load(SeqCst))
    }
}

struct Time(ShackTime);

impl ShackTimeSeam for Time {
    fn read(&self) -> TxBeginValues {
        self.0.read_tx_begin()
    }
}

enum ToTwin {
    Need(Option<TransmitterNeed>),
    Request(RequestTransmitter),
    Release(ReleaseTransmitter),
    Waveform(Waveform),
    Tone(Tone),
    HaltAudio(HaltAudio),
}

#[derive(Clone, Default)]
struct End(Rc<RefCell<VecDeque<ToTwin>>>);

impl End {
    fn give(&self, item: ToTwin) {
        self.0.borrow_mut().push_back(item);
    }
}

impl TransmitterTwinSeam for End {
    fn transmitter_need_changed(&mut self, transmitter_need: Option<TransmitterNeed>) {
        self.give(ToTwin::Need(transmitter_need));
    }
    fn request_transmitter(&mut self, request_transmitter: RequestTransmitter) {
        self.give(ToTwin::Request(request_transmitter));
    }
    fn release_transmitter(&mut self, release_transmitter: ReleaseTransmitter) {
        self.give(ToTwin::Release(release_transmitter));
    }
    fn waveform(&mut self, waveform: Waveform) {
        self.give(ToTwin::Waveform(waveform));
    }
    fn tone(&mut self, tone: Tone) {
        self.give(ToTwin::Tone(tone));
    }
    fn halt_audio(&mut self, halt_audio: HaltAudio) {
        self.give(ToTwin::HaltAudio(halt_audio));
    }
}

impl QsoSeam for End {
    fn transmission_started(&mut self, _: TransmissionStarted) {}
}

impl ReceiveSeam for End {
    fn packed_text(&mut self, _: wsjt_rust_receive::PackedText) {}
}

impl RxFrequencySeam for End {
    fn sent_message(&mut self, _: Message) {}
}

pub struct Bench {
    pub transmit: Transmit,
    pub w: World,
    pub ear: Ear,
    answers: Rc<RefCell<Vec<Answer>>>,
    to_twin: End,
    pc: Arc<AtomicI64>,
    /// The events of the radio controller already given to transmit.
    given: usize,
    /// When the last waveform was given to the transmitter twin, and its skipSamples.
    waveform_given: Option<(i64, usize)>,
    /// When the radio was seen to transmit by until_keyed_before_any_audio.
    keyed_ms: Option<i64>,
}

impl Bench {
    /// The radio linked and released on 20 m with this split operation, the station's slice live,
    /// its Tx offset as given, and the cable silent. The looks at the simulator and at the cable
    /// come before the product starts; the simulator first, which may take long to answer.
    #[track_caller]
    pub fn new(split: SplitOperation, tx_offset_hz: i64) -> Bench {
        let play = prepared("WSJT_RUST_TEST_CABLE_PLAY");
        let record_from = prepared("WSJT_RUST_TEST_CABLE_RECORD");
        crate::civ::the_simulator_answers_before_the_start();
        let mut ear = ear_at_a_silent_cable(&record_from);
        let mut setup = Setup::cat().direct().with(|s| {
            s.split = split;
            s.output_audio_endpoint = Some(play);
        });
        setup.real_time = true;
        assert_eq!(setup.serial_ports, [COM4], "the product sees COM4 alone");
        let answers = Rc::default();
        let hamlib = WrittenDown {
            hamlib: LinkedHamlib::new(),
            running: None,
            answers: Rc::clone(&answers),
        };
        let w = World::filled(setup, |seams| {
            seams.hamlib = Box::new(hamlib);
            seams.audio_output = Box::new(WindowsAudio);
        });
        ear.listen();
        let pc = Arc::new(AtomicI64::new(w.clock.pc_ms()));
        let pc_time = Box::new(PcClock(Arc::clone(&pc)));
        let to_twin = End::default();
        let transmit = Transmit::new(
            TransmitSeams {
                shack_time: Box::new(Time(ShackTime::new(ShackTimeSeams { pc_time }))),
                passed_time: Box::new(w.clock.clone()),
                qso: Box::new(to_twin.clone()),
                receive: Box::new(to_twin.clone()),
                transmitter_twin: Box::new(to_twin.clone()),
                rx_frequency: Box::new(to_twin.clone()),
            },
            wsjt_rust_settings::OperatingMode::Ft8,
            Some(tx_offset_hz),
        );
        let mut b = Bench {
            transmit,
            w,
            ear,
            answers,
            to_twin,
            pc,
            given: 0,
            waveform_given: None,
            keyed_ms: None,
        };
        b.w.in_service();
        b.hand_on();
        b.until("a radio ready to transmit", 180_000, |b| {
            b.w.not_ready().is_empty() && b.w.slice(A).slice_live
        });
        b.w.choose_band(A, "20m");
        b.until("the radio on 20 m and released", 10_000, |b| {
            let dial = b.w.slice(A).actual_dial_frequency_hz;
            dial == Some(DIAL_20M_FT8) && b.w.twin().transmitting == Some(false)
        });
        b.ear.starts_anew();
        b.run_ms(500);
        // It was silent before the product started.
        assert_eq!(
            crate::ear::sound(&b.ear.samples),
            None,
            "sound on the cable with the radio linked and at rest"
        );
        b.answers.borrow_mut().clear();
        b
    }

    /// One step of the radio thread in the PC's own time.
    fn step(&mut self) {
        self.w.step();
        self.pc.store(self.w.clock.pc_ms(), SeqCst);
        self.hand_on();
        self.transmit.run();
        self.hand_on();
        self.ear.listen();
    }

    pub fn run_ms(&mut self, ms: i64) {
        let end = self.w.clock.passed_ms() + ms;
        while self.w.clock.passed_ms() < end {
            self.step();
        }
    }

    #[track_caller]
    pub fn until(&mut self, what: &str, max_ms: i64, so: impl Fn(&Bench) -> bool) {
        let end = self.w.clock.passed_ms() + max_ms;
        while !so(self) {
            assert!(self.w.clock.passed_ms() < end, "{what} within {max_ms} ms");
            self.step();
        }
    }

    /// Hands on what each has for the other, until neither has anything.
    fn hand_on(&mut self) {
        loop {
            let item = self.to_twin.0.borrow_mut().pop_front();
            if let Some(item) = item {
                match item {
                    ToTwin::Need(need) => self.w.rc.transmitter_need_changed(A, need),
                    ToTwin::Request(request) => self.w.rc.request_transmitter(A, request),
                    ToTwin::Release(release) => self.w.rc.release_transmitter(A, release),
                    ToTwin::Waveform(waveform) => {
                        let at_ms = self.w.clock.passed_ms();
                        self.waveform_given = Some((at_ms, waveform.skip_samples));
                        self.w.rc.waveform(A, waveform);
                    }
                    ToTwin::Tone(tone) => self.w.rc.tone(A, tone),
                    ToTwin::HaltAudio(halt_audio) => self.w.rc.halt_audio(A, halt_audio),
                }
                self.w.pump();
                continue;
            }
            let events = self.w.since(self.given, |_, e| Some(e.clone()));
            self.given = self.w.mark();
            if events.is_empty() {
                return;
            }
            for event in events {
                self.give_transmit(event);
            }
        }
    }

    fn give_transmit(&mut self, event: Event) {
        let transmit = &mut self.transmit;
        match event {
            Event::Approval(_, approved, shift_hz) => transmit.approval_changed(approved, shift_hz),
            Event::Refused(_, reason) => {
                transmit.transmitter_refused(TransmitterRefused { reason });
            }
            Event::AudioStarted(_) => transmit.audio_started(AudioStarted),
            Event::AudioEnded(_) => transmit.audio_ended(AudioEnded),
            Event::SliceAudio(_, values) => transmit.slice_live_changed(values.slice_live),
            Event::Halt(_) => transmit.transmit_allowed_changed(false),
            _ => {}
        }
    }

    /// The station's QSO has this message to send in the next period alone.
    pub fn message(&mut self, text: &str) {
        let next = self.w.clock.pc_ms().div_euclid(FT8_PERIOD_MS) + 1;
        let own_parity = match next % 2 {
            0 => PeriodParity::Even,
            _ => PeriodParity::Odd,
        };
        self.transmit.own_parity_changed(own_parity);
        self.transmit.transmit_allowed_changed(true);
        let text = Some(text.into());
        self.transmit.message_to_send_changed(text, None);
        self.hand_on();
    }

    /// The operator's Tune on, at this offset, or off.
    pub fn tune(&mut self, enabled: bool, tx_offset_hz: Option<f64>) {
        self.transmit.set_tune(SetTune {
            enabled,
            tx_offset_hz,
        });
        if enabled {
            self.transmit.transmit_allowed_changed(true);
        }
        self.hand_on();
    }

    /// Until the radio says that it transmits, with no AudioStarted before and the cable silent
    /// until then; gives how many samples the cable had recorded at that moment. Audio that
    /// reaches the cable later than that may still have been played before it by less than the
    /// cable's delay: the length of the sound tells that apart.
    #[track_caller]
    pub fn until_keyed_before_any_audio(&mut self) -> usize {
        self.until("the radio transmits or the audio starts", 32_000, |b| {
            let started = b.w.happened(0, &Event::AudioStarted(A)) > 0;
            b.w.twin().transmitting == Some(true) || started
        });
        assert_eq!(
            self.w.twin().transmitting,
            Some(true),
            "AudioStarted before the radio reported that it transmits"
        );
        assert_eq!(
            crate::ear::sound(&self.ear.samples),
            None,
            "audio on the cable before the radio reported that it transmits"
        );
        self.keyed_ms = Some(self.w.clock.passed_ms());
        self.ear.samples.len()
    }

    /// The samples at the start of the last waveform that do not play ('CL-009-06'): its
    /// skipSamples, and those that passed from the moment it was given to the key that
    /// until_keyed_before_any_audio saw, none when the key came first. The key is seen at most
    /// one step after the transmitter twin took it.
    #[track_caller]
    pub fn missed_at_key(&self) -> usize {
        let (given_ms, skip) = self.waveform_given.expect("a waveform given");
        let keyed_ms = self.keyed_ms.expect("the key seen");
        let waited_ms = usize::try_from(keyed_ms - given_ms).unwrap_or(0);
        skip + waited_ms * crate::ear::RATE_HZ / 1000
    }

    /// Until the radio says that it receives, and 1 s more, in which every value is set back.
    #[track_caller]
    pub fn until_released(&mut self) {
        self.until("the radio receives", 20_000, |b| {
            b.w.twin().transmitting == Some(false)
        });
        self.run_ms(1000);
    }

    /// What the radio answered that succeeded, as `of` takes it, since the Bench was ready.
    pub fn answered<T>(&self, of: impl Fn(&HamlibExchange, &HamlibAnswer) -> Option<T>) -> Vec<T> {
        let answers = self.answers.borrow();
        let good = answers
            .iter()
            .filter_map(|(x, a)| Some((x, a.as_ref().ok()?)));
        good.filter_map(|(x, a)| of(x, a)).collect()
    }

    /// The radio transmitted on its one key, between the two ends of it, where the split operation
    /// puts it: `moved_hz` above the dial. It then has the dial it had.
    #[track_caller]
    pub fn assert_course(&self, split: SplitOperation, moved_hz: f64) {
        use HamlibAnswer::{Frequency, Switch};
        use HamlibExchange as X;
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum Said {
            Dial(f64),
            SecondVfo(f64),
            Split(bool),
            Transmits(bool),
            Keyed,
        }
        let said = self.answered(|x, a| match (x, a) {
            (X::ReadFrequency, Frequency(hz)) => Some(Said::Dial(*hz)),
            (X::ReadSecondVfo, Frequency(hz)) => Some(Said::SecondVfo(*hz)),
            (X::ReadSplit, Switch(on)) => Some(Said::Split(*on)),
            (X::ReadTransmitting, Switch(on)) => Some(Said::Transmits(*on)),
            (X::Key { .. }, _) => Some(Said::Keyed),
            _ => None,
        });
        let keys: Vec<usize> = (0..said.len())
            .filter(|n| said[*n] == Said::Keyed)
            .collect();
        let [key] = keys[..] else {
            panic!("keyed once: {said:?}");
        };
        let (before, after) = (&said[..key], &said[key + 1..]);
        assert!(!before.contains(&Said::Transmits(true)), "{said:?}");
        assert!(after.contains(&Said::Transmits(true)), "{said:?}");
        let mut transmits = after.iter().filter(|s| matches!(s, Said::Transmits(_)));
        let last = transmits.next_back().copied();
        assert_eq!(last, Some(Said::Transmits(false)), "{said:?}");
        let moved = DIAL_20M_FT8 + moved_hz;
        let dials = said.iter().filter_map(|s| match s {
            Said::Dial(hz) => Some(*hz),
            _ => None,
        });
        let mut dials: Vec<f64> = dials.collect();
        match split {
            SplitOperation::Rig => {
                assert!(before.contains(&Said::SecondVfo(moved)), "{said:?}");
                assert!(!said.contains(&Said::Split(false)), "{said:?}");
                assert!(dials.iter().all(|hz| *hz == DIAL_20M_FT8), "{dials:?}");
            }
            SplitOperation::FakeIt => {
                assert!(before.contains(&Said::Dial(moved)), "{said:?}");
                assert_eq!(dials.last(), Some(&DIAL_20M_FT8));
                dials.dedup();
                dials.retain(|hz| *hz != DIAL_20M_FT8);
                assert_eq!(dials, [moved], "one way there and back");
            }
            SplitOperation::NoSplit => {
                assert!(dials.iter().all(|hz| *hz == DIAL_20M_FT8), "{dials:?}");
                assert!(!said.contains(&Said::Split(true)), "{said:?}");
            }
        }
    }
}

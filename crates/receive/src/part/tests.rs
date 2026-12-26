use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::Duration;

use super::*;
use crate::neighbours::{CurrentTimeMs, DecodeDepth};
use crate::operating_system::OperatingSystemDecoderPace;
use crate::port::APrioriContext;
use crate::seams::{DecoderPoint, DecoderStep};

/// A period start on the shack time.
const START_MS: i64 = 1_700_000_010_000;

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Ready(bool),
    InWork(bool),
    NewSource,
    Message(String, u32),
    Decoded(PeriodDecoded),
    Timing(TimingEvidence),
    Request(i64),
}

/// What the seams of Receive give and take.
struct World {
    now_ms: i64,
    correction_ms: i64,
    passed_ms: i64,
    audio_ready: bool,
    on_air: bool,
    auto_on: bool,
    events: Vec<Event>,
}

#[derive(Clone)]
struct Seams(Rc<RefCell<World>>);

impl SliceAudioSeam for Seams {
    fn audio_ready(&self) -> bool {
        self.0.borrow().audio_ready
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        Some(14_074_000.0)
    }
}

impl ShackTimeSeam for Seams {
    fn read(&self) -> ShackTimeReading {
        let world = self.0.borrow();
        ShackTimeReading {
            current_time: CurrentTimeMs(world.now_ms),
            clock_correction: ClockCorrectionMs(world.correction_ms),
        }
    }
    fn band_timing(&mut self, band_timing: BandTiming) {
        let event = Event::Timing(band_timing.evidence);
        self.0.borrow_mut().events.push(event);
    }
    fn clock_correction_request(&mut self, request: ClockCorrectionRequest) {
        let event = Event::Request(request.clock_correction.0);
        self.0.borrow_mut().events.push(event);
    }
}

impl SettingsSeam for Seams {
    fn callsign(&self) -> String {
        "W9XYZ".to_string()
    }
    fn enable_ap(&self) -> bool {
        true
    }
    fn decode_depth(&self) -> DecodeDepth {
        DecodeDepth::Deep
    }
    fn flatten(&self) -> bool {
        false
    }
}

impl StationSeam for Seams {
    fn operating_mode(&self) -> OperatingMode {
        OperatingMode::Ft8
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn transmit_allowed(&self) -> bool {
        false
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto_on
    }
    fn own_parity(&self) -> PeriodParity {
        PeriodParity::Even
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        None
    }
    fn tx_offset_hz(&self) -> f64 {
        1500.0
    }
    fn on_air(&self) -> bool {
        self.0.borrow().on_air
    }
    fn latest_start_pct(&self) -> i64 {
        50
    }
}

impl QsoSeam for Seams {
    fn a_priori_context(&self) -> APrioriContext {
        APrioriContext {
            other_callsign: None,
            other_grid: None,
            step: 0,
            qso_active: false,
        }
    }
}

impl BandPictureSeam for Seams {
    fn receive_ready_changed(&mut self, receive_ready: bool) {
        self.0.borrow_mut().events.push(Event::Ready(receive_ready));
    }
    fn decoder_run_in_work_changed(&mut self, decoder_run_in_work: bool) {
        let event = Event::InWork(decoder_run_in_work);
        self.0.borrow_mut().events.push(event);
    }
    fn new_source(&mut self, _: NewSource) {
        self.0.borrow_mut().events.push(Event::NewSource);
    }
    fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let event = Event::Message(decoded_message.content, decoded_message.message_number);
        self.0.borrow_mut().events.push(event);
    }
    fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        let event = Event::Decoded(period_decoded);
        self.0.borrow_mut().events.push(event);
    }
}

impl WaterfallSeam for Seams {
    fn spectrum_row(&mut self, _: SpectrumRow) {}
    fn detailed_spectrum_row(&mut self, _: DetailedSpectrumRow) {}
}

impl PassedTimeSeam for Seams {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.borrow().passed_ms)
    }
}

fn receive(rx_offset_hz: Option<i64>) -> (Receive, Rc<RefCell<World>>) {
    receive_at_pace(rx_offset_hz, Arc::new(OperatingSystemDecoderPace))
}

fn receive_at_pace(
    rx_offset_hz: Option<i64>,
    decoder_pace: Arc<dyn DecoderPaceSeam>,
) -> (Receive, Rc<RefCell<World>>) {
    let world = Rc::new(RefCell::new(World {
        now_ms: START_MS - 100,
        correction_ms: 0,
        passed_ms: 0,
        audio_ready: true,
        on_air: false,
        auto_on: false,
        events: Vec::new(),
    }));
    let seams = Seams(Rc::clone(&world));
    let receive = Receive::new(
        ReceiveSeams {
            slice_audio: Box::new(seams.clone()),
            shack_time: Box::new(seams.clone()),
            settings: Box::new(seams.clone()),
            station: Box::new(seams.clone()),
            qso: Box::new(seams.clone()),
            band_picture: Box::new(seams.clone()),
            waterfall: Box::new(seams.clone()),
            passed_time: Box::new(seams),
            decoder_pace,
        },
        rx_offset_hz,
    );
    (receive, world)
}

/// The simulated transmission CQ K1ABC FN42 at 1500 Hz, a period long.
fn period_audio() -> Vec<f32> {
    let wav = include_bytes!("../../../../fixtures/transmit/ft8sim-cq-k1abc-fn42-1500.wav");
    const HEADER: usize = 44;
    let pairs = wav[HEADER..].as_chunks::<2>().0.iter();
    let mut audio: Vec<f32> = pairs
        .map(|p| f32::from(i16::from_le_bytes([p[0], p[1]])) / 32_768.0)
        .collect();
    audio.resize(180_000, 0.0);
    audio
}

/// Gives the audio in blocks of 0.1 s from a shack time on, the clocks going with it, and lets
/// each decoder run end before the next block.
fn feed(receive: &mut Receive, world: &Rc<RefCell<World>>, audio: &[f32], first_ms: i64) {
    for (number, block) in audio.chunks(1200).enumerate() {
        let first_sample_time_ms = (first_ms + 100 * number as i64) as f64;
        {
            let mut world = world.borrow_mut();
            world.now_ms = first_ms + 100 * (number as i64 + 1);
            world.passed_ms += 100;
        }
        receive.audio_block(AudioBlock {
            samples: block.to_vec(),
            first_sample_time_ms,
            gap_samples: 0,
            new_start: number == 0,
        });
        while receive.decoder_run_in_work() {
            thread::sleep(Duration::from_millis(1));
            receive.run();
        }
    }
}

/// Holds the final decoder run of the period at START_MS before its end until it is let go.
#[derive(Default)]
struct HeldPace {
    let_go: Mutex<bool>,
    changed: Condvar,
}

impl DecoderPaceSeam for HeldPace {
    fn reached(&self, step: DecoderStep) {
        let held = step.period_start_ms == START_MS
            && step.ft8_decoder_run == Some(FT8DecoderRun::Final)
            && step.point == DecoderPoint::BeforeEnd;
        if held {
            let let_go = self.let_go.lock().unwrap();
            drop(self.changed.wait_while(let_go, |let_go| !*let_go).unwrap());
        }
    }
}

/// Whether a first and a second period are complete, when samples are missing between two places
/// counted from the start of the first. The final decoder run of the first ends after the gap.
fn complete_with_gap(from: usize, to: usize) -> [bool; 2] {
    const FINAL: usize = crate::limits::decoder_run_schedule::FT8_FINAL_SAMPLES as usize;
    let pace = Arc::new(HeldPace::default());
    let (mut receive, world) = receive_at_pace(None, pace.clone());
    let mut gap_samples = 0;
    let mut place = 0;
    while place < 360_000 {
        if place == from {
            gap_samples = (to - from) as u64;
            place = to;
        }
        {
            let mut world = world.borrow_mut();
            world.now_ms = START_MS + place as i64 / 12 + 100;
            world.passed_ms += 100;
        }
        receive.audio_block(AudioBlock {
            samples: vec![0.0; 1200],
            first_sample_time_ms: (START_MS + place as i64 / 12) as f64,
            gap_samples: std::mem::take(&mut gap_samples),
            new_start: place == 0,
        });
        place += 1200;
        if place > to {
            *pace.let_go.lock().unwrap() = true;
            pace.changed.notify_all();
        }
        let held = (FINAL..=to).contains(&place);
        while !held && receive.decoder_run_in_work() {
            thread::sleep(Duration::from_millis(1));
            receive.run();
        }
    }
    let decoded = period_decoded(&world);
    let starts = decoded.iter().map(|period| period.period_start_ms);
    assert!(starts.eq([START_MS, START_MS + 15_000]));
    [decoded[0].complete, decoded[1].complete]
}

#[test]
fn a_gap_counts_for_each_period_it_covers() {
    assert_eq!(complete_with_gap(177_600, 180_000), [false, true]);
    assert_eq!(complete_with_gap(177_600, 182_400), [false, false]);
    assert_eq!(complete_with_gap(180_000, 182_400), [true, false]);
}

fn period_decoded(world: &Rc<RefCell<World>>) -> Vec<PeriodDecoded> {
    let events = &world.borrow().events;
    let decoded = events.iter().filter_map(|event| match event {
        Event::Decoded(decoded) => Some(*decoded),
        _ => None,
    });
    decoded.collect()
}

#[test]
fn a_period_is_decoded_in_its_three_runs() {
    let (mut receive, world) = receive(None);
    feed(&mut receive, &world, &period_audio(), START_MS);
    let events = world.borrow().events.clone();
    assert_eq!(events[0], Event::NewSource);
    let in_work = events.iter().filter(|e| **e == Event::InWork(true)).count();
    assert_eq!(in_work, 3);
    let messages: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::Message(..)))
        .collect();
    assert_eq!(messages, [&Event::Message("CQ K1ABC FN42".to_string(), 0)]);
    assert_eq!(
        period_decoded(&world),
        [PeriodDecoded {
            period_start_ms: START_MS,
            first_number: 0,
            next_number: 1,
            complete: true,
            transmit_period: false,
            decoded_late: false,
        }]
    );
    assert!(events.contains(&Event::Timing(TimingEvidence::StationDecoded)));
    assert!(receive.receive_level_db().is_some());
    let status = receive.free_slot_status().expect("free slots");
    // Of the parity of the period in progress none counts yet, so those of this period are judged.
    assert!(status.grid_offsets.iter().all(|o| o.level_db.is_some()));
    assert!(status.grid_offsets.iter().any(|o| o.decoded));
}

#[test]
fn a_transmit_period_is_not_decoded() {
    let (mut receive, world) = receive(None);
    world.borrow_mut().on_air = true;
    feed(&mut receive, &world, &period_audio(), START_MS);
    let events = world.borrow().events.clone();
    assert!(!events.contains(&Event::InWork(true)));
    assert_eq!(
        period_decoded(&world),
        [PeriodDecoded {
            period_start_ms: START_MS,
            first_number: 0,
            next_number: 0,
            complete: false,
            transmit_period: true,
            decoded_late: false,
        }]
    );
    assert_eq!(receive.receive_level_db(), None);
}

#[test]
fn a_period_joined_after_its_last_run_is_never_done() {
    let (mut receive, world) = receive(None);
    let audio = period_audio();
    feed(&mut receive, &world, &audio[175_200..], START_MS + 14_600);
    assert_eq!(period_decoded(&world), []);
    assert!(!world.borrow().events.contains(&Event::InWork(true)));
}

#[test]
fn the_loss_of_the_audio_ends_the_source() {
    let (mut receive, world) = receive(None);
    feed(&mut receive, &world, &period_audio()[..12_000], START_MS);
    world.borrow_mut().audio_ready = false;
    receive.slice_audio_changed(SliceAudioAttribute::AudioReady);
    assert!(!receive.receive_ready());
    assert_eq!(
        receive.not_ready_reason(),
        Some(ReceiveNotReady::NoSliceAudio)
    );
    assert_eq!(receive.free_slot_status(), None);
    let events = world.borrow().events.clone();
    assert_eq!(
        events[events.len() - 2..],
        [
            Event::Ready(false),
            Event::Timing(TimingEvidence::NoEvidence)
        ]
    );
}

#[test]
fn the_rx_offset_is_kept_within_its_range() {
    let (mut receive, world) = receive(Some(9000));
    assert_eq!(receive.rx_offset_hz(), 5000);
    receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: 1234.5,
    });
    assert_eq!(receive.rx_offset_hz(), 1235);
    receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: 199.4,
    });
    assert_eq!(receive.rx_offset_hz(), 1235);
    world.borrow_mut().auto_on = true;
    receive.set_rx_offset_by_waterfall(SetRxOffset {
        frequency_hz: 800.0,
    });
    assert_eq!(receive.rx_offset_hz(), 1235);
    receive.set_rx_offset_by_qso(SetRxOffset {
        frequency_hz: 800.0,
    });
    assert_eq!(receive.rx_offset_hz(), 800);
    assert_eq!(self::receive(Some(100)).0.rx_offset_hz(), 200);
}

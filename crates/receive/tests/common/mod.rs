//! What the tests of the part Receive share: the TestFakes of its neighbours, built from the
//! SysmlModel's interfaces, and the Bench that runs the part on them.
//!
//! The clocks stand still but where a test moves them. The PC clock's time of day is the shack
//! time less the clock correction, and the passed time goes on its own ('CL-043-01',
//! 'CL-007-05'). The slice audio comes in blocks, each taken LATENCY_MS after its last sample, so
//! that a block, a period start and a time limit never fall together.
//!
//! Receive's own decoder decodes, on its own thread. The TestFake of its pace holds it at a step
//! a test names; while nothing holds it, the Bench waits for the end of each decoder run before
//! time goes on.

#![allow(
    dead_code,
    reason = "each test file compiles this module for itself and uses a part of it"
)]

pub mod apriori;
pub mod band;
pub mod child;
pub mod corpus;
pub mod export;
pub mod families;
pub mod model;
pub mod reference;
pub mod signal;
pub mod spectrum;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::operating_mode_figures as figures;
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::*;

use signal::RATE;

/// A noon in ms of UTC: the start of an even period of FT8 and of FT4.
pub const T0: i64 = 1_797_249_600_000;
/// The passed time at the shack's start: an origin of its own.
const PASSED0: i64 = 7_000_000;
/// How long after its last sample a block of the slice audio is taken.
pub const LATENCY_MS: f64 = 30.0;
/// The samples of a block, where a test names no other.
pub const BLOCK: usize = 1200;
/// The longest a test waits for the decoder: a protection against hanging.
const HANGS: Duration = Duration::from_secs(300);

pub const SHACK: &str = "HB9BLA";
pub const DIAL: f64 = 14_074_000.0;
pub const DIAL_2: f64 = 14_090_000.0;

pub fn samples_of_ms(ms: i64) -> usize {
    usize::try_from(ms * RATE as i64 / 1000).expect("a time forward")
}

pub fn ms_of_samples(samples: i64) -> i64 {
    samples * 1000 / RATE as i64
}

pub fn period_ms(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => figures::FT8_PERIOD_MS,
        Ft4 => figures::FT4_PERIOD_MS,
    }
}

/// The place of the last decoder run of a period.
pub fn last_place(mode: OperatingMode) -> usize {
    let place = match mode {
        Ft8 => schedule::FT8_FINAL_SAMPLES,
        Ft4 => figures::FT4_DECODE_SAMPLES,
    };
    usize::try_from(place).unwrap()
}

pub fn place(run: FT8DecoderRun) -> usize {
    let place = match run {
        FT8DecoderRun::First => schedule::FT8_FIRST_SAMPLES,
        FT8DecoderRun::Second => schedule::FT8_SECOND_SAMPLES,
        FT8DecoderRun::Final => schedule::FT8_FINAL_SAMPLES,
    };
    usize::try_from(place).unwrap()
}

// ---------------------------------------------------------------------------------------------
// The TestFakes.

/// What receive gave its neighbours, in the order given.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "a test keeps few events, so their size does not matter"
)]
pub enum Event {
    ReadyChanged(bool),
    InWork(bool),
    NewSource,
    Message(DecodedMessage),
    PeriodDecoded(PeriodDecoded),
    Row(SpectrumRow),
    DetailedRow(DetailedSpectrumRow),
    Timing(TimingEvidence),
    /// The clock correction asked for.
    Request(i64),
}

/// The neighbours' values, which the test sets, and what receive gave them.
#[derive(Debug, Clone)]
pub struct World {
    /// The PC clock's time of day.
    pub pc_ms: f64,
    pub clock_correction_ms: i64,
    pub passed_ms: f64,
    /// The shack time takes each request at once.
    pub takes_requests: bool,
    pub audio_ready: bool,
    pub dial: Option<f64>,
    pub callsign: String,
    pub enable_ap: bool,
    pub decode_depth: DecodeDepth,
    pub flatten: bool,
    pub mode: OperatingMode,
    pub activity: Activity,
    pub transmit_allowed: bool,
    pub auto_on: bool,
    pub own_parity: PeriodParity,
    pub last_transmission_start_ms: Option<i64>,
    pub tx_offset_hz: f64,
    pub on_air: bool,
    pub latest_start_pct: i64,
    pub context: APrioriContext,
    pub events: Vec<Event>,
}

impl Default for World {
    fn default() -> Self {
        World {
            pc_ms: (T0 - 2000) as f64,
            clock_correction_ms: 0,
            passed_ms: PASSED0 as f64,
            takes_requests: false,
            audio_ready: false,
            dial: Some(DIAL),
            callsign: SHACK.into(),
            enable_ap: true,
            decode_depth: DecodeDepth::Deep,
            flatten: false,
            mode: Ft8,
            activity: Activity::None,
            transmit_allowed: true,
            auto_on: false,
            own_parity: PeriodParity::Even,
            last_transmission_start_ms: None,
            tx_offset_hz: 2400.0,
            on_air: false,
            latest_start_pct: 50,
            context: no_qso(),
            events: Vec::new(),
        }
    }
}

/// The a-priori context without a QSO.
pub fn no_qso() -> APrioriContext {
    APrioriContext {
        other_callsign: None,
        other_grid: None,
        step: 0,
        qso_active: false,
    }
}

/// The a-priori context of a QSO with this station.
pub fn qso_with(callsign: &str, grid: Option<&str>, step: u8) -> APrioriContext {
    APrioriContext {
        other_callsign: Some(callsign.into()),
        other_grid: grid.map(String::from),
        step,
        qso_active: true,
    }
}

/// The TestFake of every neighbour: RadioController's slice twin, ShackTime, Settings, the
/// station, the QSO, the band picture, the waterfall and the PC's passed time, on one World.
#[derive(Clone)]
pub struct Neighbours(pub Rc<RefCell<World>>);

impl SliceAudioSeam for Neighbours {
    fn audio_ready(&self) -> bool {
        self.0.borrow().audio_ready
    }
    fn actual_dial_frequency_hz(&self) -> Option<f64> {
        self.0.borrow().dial
    }
}

impl ShackTimeSeam for Neighbours {
    fn read(&self) -> ShackTimeReading {
        let world = self.0.borrow();
        ShackTimeReading {
            current_time: CurrentTimeMs(world.pc_ms.floor() as i64 + world.clock_correction_ms),
            clock_correction: ClockCorrectionMs(world.clock_correction_ms),
        }
    }
    fn band_timing(&mut self, band_timing: BandTiming) {
        let event = Event::Timing(band_timing.evidence);
        self.0.borrow_mut().events.push(event);
    }
    fn clock_correction_request(&mut self, request: ClockCorrectionRequest) {
        let mut world = self.0.borrow_mut();
        let asked = request.clock_correction.0;
        world.events.push(Event::Request(asked));
        if world.takes_requests {
            world.clock_correction_ms = asked;
        }
    }
}

impl SettingsSeam for Neighbours {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.clone()
    }
    fn enable_ap(&self) -> bool {
        self.0.borrow().enable_ap
    }
    fn decode_depth(&self) -> DecodeDepth {
        self.0.borrow().decode_depth
    }
    fn flatten(&self) -> bool {
        self.0.borrow().flatten
    }
}

impl StationSeam for Neighbours {
    fn operating_mode(&self) -> OperatingMode {
        self.0.borrow().mode
    }
    fn activity_in_force(&self) -> Activity {
        self.0.borrow().activity
    }
    fn transmit_allowed(&self) -> bool {
        self.0.borrow().transmit_allowed
    }
    fn auto_on(&self) -> bool {
        self.0.borrow().auto_on
    }
    fn own_parity(&self) -> PeriodParity {
        self.0.borrow().own_parity
    }
    fn last_transmission_start_ms(&self) -> Option<i64> {
        self.0.borrow().last_transmission_start_ms
    }
    fn tx_offset_hz(&self) -> f64 {
        self.0.borrow().tx_offset_hz
    }
    fn on_air(&self) -> bool {
        self.0.borrow().on_air
    }
    fn latest_start_pct(&self) -> i64 {
        self.0.borrow().latest_start_pct
    }
}

impl QsoSeam for Neighbours {
    fn a_priori_context(&self) -> APrioriContext {
        self.0.borrow().context.clone()
    }
}

impl BandPictureSeam for Neighbours {
    fn receive_ready_changed(&mut self, receive_ready: bool) {
        let event = Event::ReadyChanged(receive_ready);
        self.0.borrow_mut().events.push(event);
    }
    fn decoder_run_in_work_changed(&mut self, decoder_run_in_work: bool) {
        let event = Event::InWork(decoder_run_in_work);
        self.0.borrow_mut().events.push(event);
    }
    fn new_source(&mut self, _: NewSource) {
        self.0.borrow_mut().events.push(Event::NewSource);
    }
    fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let event = Event::Message(decoded_message);
        self.0.borrow_mut().events.push(event);
    }
    fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        let event = Event::PeriodDecoded(period_decoded);
        self.0.borrow_mut().events.push(event);
    }
}

impl WaterfallSeam for Neighbours {
    fn spectrum_row(&mut self, spectrum_row: SpectrumRow) {
        self.0.borrow_mut().events.push(Event::Row(spectrum_row));
    }
    fn detailed_spectrum_row(&mut self, detailed_spectrum_row: DetailedSpectrumRow) {
        let event = Event::DetailedRow(detailed_spectrum_row);
        self.0.borrow_mut().events.push(event);
    }
}

impl PassedTimeSeam for Neighbours {
    fn read(&self) -> PassedTimeMs {
        PassedTimeMs(self.0.borrow().passed_ms.floor() as i64)
    }
}

/// A step of the decoder at which the pace holds it once.
#[derive(Debug, Clone, Copy)]
pub struct Hold {
    /// Which decoder run; none: any.
    pub run: Option<FT8DecoderRun>,
    pub point: DecoderPoint,
    /// How many of these steps pass first.
    pub after: usize,
}

pub fn hold(run: FT8DecoderRun, point: DecoderPoint) -> Hold {
    Hold {
        run: Some(run),
        point,
        after: 0,
    }
}

/// Holds the next decoder run, whichever it is.
pub fn hold_any(point: DecoderPoint) -> Hold {
    Hold {
        run: None,
        point,
        after: 0,
    }
}

impl Hold {
    pub fn after(mut self, steps: usize) -> Hold {
        self.after = steps;
        self
    }
}

#[derive(Debug, Default)]
struct PaceState {
    holds: VecDeque<Hold>,
    held: bool,
    /// Every step the decoder has reached.
    steps: Vec<DecoderStep>,
    /// The test is over: from now on nothing is held.
    over: bool,
}

/// The TestFake of the decoder's pace.
#[derive(Debug, Default)]
pub struct Pace {
    state: Mutex<PaceState>,
    changed: Condvar,
}

impl DecoderPaceSeam for Pace {
    fn reached(&self, step: DecoderStep) {
        let mut state = self.state.lock().unwrap();
        state.steps.push(step);
        if state.over {
            return;
        }
        let Some(hold) = state.holds.front_mut() else {
            return;
        };
        let meant = hold.run.is_none() || hold.run == step.ft8_decoder_run;
        if !meant || hold.point != step.point {
            return;
        }
        if hold.after > 0 {
            hold.after -= 1;
            return;
        }
        state.holds.pop_front();
        state.held = true;
        drop(self.changed.wait_while(state, |s| s.held).unwrap());
    }
}

impl Pace {
    /// Holds the decoder at this step, after the holds asked for before.
    pub fn hold(&self, hold: Hold) {
        self.state.lock().unwrap().holds.push_back(hold);
    }
    pub fn is_held(&self) -> bool {
        self.state.lock().unwrap().held
    }
    /// Waits without Receive running, so that nothing takes what the decoder gives.
    #[track_caller]
    pub fn wait_until_held(&self) {
        let begun = Instant::now();
        while !self.is_held() {
            assert!(begun.elapsed() < HANGS, "the decoder never comes there");
            thread::sleep(Duration::from_micros(200));
        }
    }
    pub fn release(&self) {
        self.state.lock().unwrap().held = false;
        self.changed.notify_all();
    }
    pub fn steps(&self) -> Vec<DecoderStep> {
        self.state.lock().unwrap().steps.clone()
    }
    /// The decoder runs made, each by its period start and its FT8DecoderRun.
    pub fn runs(&self) -> Vec<(i64, Option<FT8DecoderRun>)> {
        let steps = self.steps();
        let begun = steps.iter().filter(|s| s.point == DecoderPoint::Begun);
        begun
            .map(|s| (s.period_start_ms, s.ft8_decoder_run))
            .collect()
    }
    fn end(&self) {
        let mut state = self.state.lock().unwrap();
        state.over = true;
        state.held = false;
        self.changed.notify_all();
    }
}

// ---------------------------------------------------------------------------------------------
// The Bench.

/// What the entry point does after each call of Receive: it hands on what Receive has given.
pub type AfterCall = Box<dyn FnMut(&Receive)>;

pub struct Bench {
    pub receive: Receive,
    after_call: AfterCall,
    pub world: Rc<RefCell<World>>,
    pub pace: Arc<Pace>,
    /// The PC clock time of the first sample of the slice audio.
    start_ms: f64,
    /// The samples since then, the missing ones included. The times come from this count, not
    /// from a sum of block lengths, so that no rounding adds up.
    since_start: u64,
    /// The next block is the first of a new start.
    new_start: bool,
    /// The samples of a gap before the next block.
    gap: u64,
    /// The samples of each block.
    pub block: usize,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.pace.end();
    }
}

impl Bench {
    /// The shack's start 2 s before T0, the slice without audio.
    pub fn new() -> Bench {
        Bench::with(|_| ())
    }

    pub fn with(set: impl FnOnce(&mut World)) -> Bench {
        Bench::stored(None, set)
    }

    /// The shack's start with this Rx offset in the StationRecord.
    pub fn stored(rx_offset_hz: Option<i64>, set: impl FnOnce(&mut World)) -> Bench {
        Bench::filled(rx_offset_hz, set, |_, _| Box::new(|_| ()))
    }

    /// The shack's start with CodeSeams `fill` fills otherwise, such as with a real neighbour.
    pub fn filled(
        rx_offset_hz: Option<i64>,
        set: impl FnOnce(&mut World),
        fill: impl FnOnce(&mut ReceiveSeams, &Rc<RefCell<World>>) -> AfterCall,
    ) -> Bench {
        let mut world = World::default();
        set(&mut world);
        let world = Rc::new(RefCell::new(world));
        let pace = Arc::new(Pace::default());
        let neighbours = Neighbours(world.clone());
        let mut seams = ReceiveSeams {
            slice_audio: Box::new(neighbours.clone()),
            shack_time: Box::new(neighbours.clone()),
            settings: Box::new(neighbours.clone()),
            station: Box::new(neighbours.clone()),
            qso: Box::new(neighbours.clone()),
            band_picture: Box::new(neighbours.clone()),
            waterfall: Box::new(neighbours.clone()),
            passed_time: Box::new(neighbours),
            decoder_pace: pace.clone(),
        };
        let after_call = fill(&mut seams, &world);
        let start_ms = world.borrow().pc_ms;
        let mut bench = Bench {
            receive: Receive::new(seams, rx_offset_hz),
            after_call,
            world,
            pace,
            start_ms,
            since_start: 0,
            new_start: true,
            gap: 0,
            block: BLOCK,
        };
        bench.run();
        bench
    }

    /// Receive does what its decoder and the clocks have brought.
    pub fn run(&mut self) {
        self.receive.run();
        self.called();
    }

    /// A call of Receive has returned.
    fn called(&mut self) {
        (self.after_call)(&self.receive);
    }

    /// A Bench whose slice audio starts at T0, the start of a period, at the first sample fed.
    pub fn at_t0(set: impl FnOnce(&mut World)) -> Bench {
        let mut bench = Bench::with(set);
        bench.start_audio_at(T0);
        bench
    }

    // --- The clocks.

    pub fn shack_time_ms(&self) -> i64 {
        let world = self.world.borrow();
        world.pc_ms.floor() as i64 + world.clock_correction_ms
    }

    /// Time passes for every clock.
    fn pass(&mut self, ms: f64) {
        assert!(ms >= 0.0, "time passes forward only: {ms}");
        let mut world = self.world.borrow_mut();
        world.pc_ms += ms;
        world.passed_ms += ms;
    }

    /// Time passes in steps of at most RUN_INTERVAL_MS. The slice audio of that time is taken
    /// only when the test gives it, late and with its own times.
    pub fn wait(&mut self, ms: i64) {
        self.run_for(ms as f64);
    }

    fn run_for(&mut self, ms: f64) {
        let interval = Receive::RUN_INTERVAL_MS as f64;
        let mut left = ms;
        while left > 0.0 {
            let step = left.min(interval);
            self.pass(step);
            self.run();
            left -= step;
        }
    }

    /// Time passes until the shack time is this.
    pub fn wait_until(&mut self, shack_time_ms: i64) {
        let world = self.world.borrow();
        let to = (shack_time_ms - world.clock_correction_ms) as f64;
        let ms = to - world.pc_ms;
        drop(world);
        assert!(ms >= 0.0, "{shack_time_ms} has passed");
        // To the whole ms, so that the clock reads exactly this time.
        let whole = ms.floor();
        self.pass(ms - whole);
        self.wait(whole as i64);
    }

    /// The PC sleeps: the clocks go on and nothing runs meanwhile.
    pub fn sleep(&mut self, ms: i64) {
        self.pass(ms as f64);
    }

    /// The PC clock is moved; the slice audio that runs on gives its times on the moved clock.
    pub fn move_pc_clock(&mut self, ms: i64) {
        self.world.borrow_mut().pc_ms += ms as f64;
        self.start_ms += ms as f64;
        self.run();
    }

    /// Another station's request changed the clock correction.
    pub fn set_clock_correction(&mut self, ms: i64) {
        self.world.borrow_mut().clock_correction_ms = ms;
        self.run();
    }

    // --- The slice audio.

    /// The slice gives audio from now on: the next block is the first of a new start.
    pub fn start_audio(&mut self) {
        self.start_ms = self.world.borrow().pc_ms;
        self.since_start = 0;
        self.new_start = true;
        self.world.borrow_mut().audio_ready = true;
        self.receive
            .slice_audio_changed(SliceAudioAttribute::AudioReady);
        self.called();
    }

    /// The first sample comes at this shack time.
    pub fn start_audio_at(&mut self, shack_time_ms: i64) {
        self.wait_until(shack_time_ms);
        self.start_audio();
    }

    pub fn lose_audio(&mut self) {
        self.world.borrow_mut().audio_ready = false;
        self.receive
            .slice_audio_changed(SliceAudioAttribute::AudioReady);
        self.called();
    }

    /// The slice audio begins a new start without being lost.
    pub fn begin_new_start(&mut self) {
        self.new_start = true;
    }

    /// This many samples are missing, a gap of known length.
    pub fn miss(&mut self, samples: usize) {
        self.gap += samples as u64;
        self.since_start += samples as u64;
    }

    /// The PC clock time of the next sample of the slice audio.
    fn next_ms(&self) -> f64 {
        self.start_ms + self.since_start as f64 * 1000.0 / RATE as f64
    }

    /// Gives the samples in blocks, and after each lets the decoder come to its end or to where
    /// the pace holds it.
    pub fn feed(&mut self, audio: &[f32]) {
        for samples in audio.chunks(self.block) {
            self.give(samples);
            self.settle();
        }
    }

    /// Gives one block, and does not wait for the decoder.
    pub fn give(&mut self, samples: &[f32]) {
        self.give_with_times_of(samples, 0);
    }

    /// As `give`, the block still with the times of a PC clock that has since been moved by this
    /// much.
    pub fn give_with_times_of(&mut self, samples: &[f32], moved_ms: i64) {
        let first_sample_time_ms = self.next_ms() - moved_ms as f64;
        self.since_start += samples.len() as u64;
        let taken = self.next_ms() + LATENCY_MS;
        let ms = taken - self.world.borrow().pc_ms;
        match ms > 0.0 {
            true => self.run_for(ms),
            false => self.run(),
        }
        self.receive.audio_block(AudioBlock {
            samples: samples.to_vec(),
            first_sample_time_ms,
            gap_samples: std::mem::take(&mut self.gap),
            new_start: std::mem::take(&mut self.new_start),
        });
        self.called();
    }

    pub fn feed_silence(&mut self, samples: usize) {
        self.feed(&vec![0.0; samples]);
    }

    /// The decoder goes on, the clocks standing still, until it is at its end or the pace holds
    /// it; what it has given is taken.
    #[track_caller]
    pub fn settle(&mut self) {
        let begun = Instant::now();
        loop {
            let held = self.pace.is_held();
            self.run();
            if held || !self.receive.decoder_run_in_work() {
                return;
            }
            assert!(begun.elapsed() < HANGS, "the decoder run never ends");
            thread::sleep(Duration::from_micros(200));
        }
    }

    /// Lets the decoder go on from where it is held, to its end or to the next hold.
    #[track_caller]
    pub fn release(&mut self) {
        assert!(self.pace.is_held(), "the decoder is held");
        self.pace.release();
        self.settle();
    }

    #[track_caller]
    pub fn assert_held(&self) {
        assert!(
            self.pace.is_held(),
            "the decoder came to the step: {:?}",
            self.pace.steps()
        );
    }

    // --- The neighbours' changes.

    pub fn set(&mut self, set: impl FnOnce(&mut World)) {
        set(&mut self.world.borrow_mut());
    }

    fn tell(&mut self, changed: StationAttribute, set: impl FnOnce(&mut World)) {
        self.set(set);
        self.receive.station_changed(changed);
        self.called();
    }

    pub fn dial(&mut self, hz: Option<f64>) {
        self.set(|w| w.dial = hz);
        self.receive
            .slice_audio_changed(SliceAudioAttribute::ActualDialFrequency);
        self.called();
    }

    pub fn mode(&mut self, mode: OperatingMode) {
        self.tell(StationAttribute::OperatingMode, |w| w.mode = mode);
    }

    pub fn transmit_allowed(&mut self, allowed: bool) {
        self.tell(StationAttribute::TransmitAllowed, |w| {
            w.transmit_allowed = allowed
        });
    }

    pub fn own_parity(&mut self, parity: PeriodParity) {
        self.tell(StationAttribute::OwnParity, |w| w.own_parity = parity);
    }

    pub fn on_air(&mut self, on_air: bool) {
        self.tell(StationAttribute::OnAir, |w| w.on_air = on_air);
    }

    /// A transmission starts now: on the air, and the latest transmission's start is now.
    pub fn transmit(&mut self) {
        let now = self.shack_time_ms();
        self.on_air(true);
        self.tell(StationAttribute::LastTransmissionStartMs, |w| {
            w.last_transmission_start_ms = Some(now)
        });
    }

    pub fn context(&mut self, context: APrioriContext) {
        self.set(|w| w.context = context);
        self.receive.a_priori_context_changed();
        self.called();
    }

    // --- What receive gave.

    pub fn events(&self) -> Vec<Event> {
        self.world.borrow().events.clone()
    }

    /// The events since the last call.
    pub fn take(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.world.borrow_mut().events)
    }

    pub fn messages(&self) -> Vec<DecodedMessage> {
        messages(&self.events())
    }

    pub fn texts(&self) -> Vec<String> {
        texts(&self.events())
    }

    pub fn periods(&self) -> Vec<PeriodDecoded> {
        periods(&self.events())
    }

    pub fn sources(&self) -> usize {
        let events = self.events();
        events.iter().filter(|e| **e == Event::NewSource).count()
    }

    pub fn timings(&self) -> Vec<TimingEvidence> {
        timings(&self.events())
    }

    pub fn requests(&self) -> Vec<i64> {
        requests(&self.events())
    }

    pub fn detailed_rows(&self) -> Vec<DetailedSpectrumRow> {
        let events = self.events().into_iter();
        events
            .filter_map(|e| match e {
                Event::DetailedRow(row) => Some(row),
                _ => None,
            })
            .collect()
    }

    pub fn rows(&self) -> Vec<SpectrumRow> {
        let events = self.events().into_iter();
        events
            .filter_map(|e| match e {
                Event::Row(row) => Some(row),
                _ => None,
            })
            .collect()
    }

    /// The callsign the table of hashed callsigns gives for this hash.
    #[track_caller]
    pub fn hashed(&self, bits: u32, value: u32) -> Option<String> {
        let table = self.receive.hashed_callsign_table().hashed_callsigns;
        let mut found = table
            .into_iter()
            .filter(|h| (h.hash_bits, h.hash_value) == (bits, value));
        let callsign = found.next().map(|h| h.callsign);
        assert_eq!(found.next(), None, "one entry for each hash");
        callsign
    }

    /// The widths of the hashes at which the table knows this callsign.
    pub fn learned(&self, callsign: &str) -> Vec<u32> {
        let table = self.receive.hashed_callsign_table().hashed_callsigns;
        let mut widths: Vec<u32> = table
            .iter()
            .filter(|h| h.callsign == callsign)
            .map(|h| h.hash_bits)
            .collect();
        widths.sort_unstable();
        widths
    }
}

/// The stations of a test that needs any: each calls CQ, loud and 250 Hz above the one before.
const STATIONS: [(&str, &str); 8] = [
    ("DL1ABC", "JO62"),
    ("F5XYZ", "JN18"),
    ("G3ABC", "IO91"),
    ("I2XYZ", "JN45"),
    ("OE3ABC", "JN88"),
    ("PA3XYZ", "JO22"),
    ("SM5ABC", "JO89"),
    ("EA4XYZ", "IN80"),
];

/// The CQ of station n, at 500 Hz and 250 Hz more for each n.
pub fn cq(n: usize) -> signal::Signal {
    let (callsign, grid) = STATIONS[n];
    signal::signal(&format!("CQ {callsign} {grid}"), 500.0 + 250.0 * n as f64)
}

/// The CQs of the first n stations.
pub fn cqs(n: usize) -> Vec<signal::Signal> {
    (0..n).map(cq).collect()
}

/// What these signals say, in alphabetical order.
pub fn said(signals: &[signal::Signal]) -> Vec<String> {
    sorted(signals.iter().map(|s| s.text.clone()).collect())
}

pub fn messages(events: &[Event]) -> Vec<DecodedMessage> {
    let messages = events.iter().filter_map(|e| match e {
        Event::Message(m) => Some(m.clone()),
        _ => None,
    });
    messages.collect()
}

pub fn texts(events: &[Event]) -> Vec<String> {
    messages(events).into_iter().map(|m| m.content).collect()
}

pub fn periods(events: &[Event]) -> Vec<PeriodDecoded> {
    let periods = events.iter().filter_map(|e| match e {
        Event::PeriodDecoded(p) => Some(*p),
        _ => None,
    });
    periods.collect()
}

pub fn timings(events: &[Event]) -> Vec<TimingEvidence> {
    let timings = events.iter().filter_map(|e| match e {
        Event::Timing(t) => Some(*t),
        _ => None,
    });
    timings.collect()
}

pub fn requests(events: &[Event]) -> Vec<i64> {
    let requests = events.iter().filter_map(|e| match e {
        Event::Request(r) => Some(*r),
        _ => None,
    });
    requests.collect()
}

/// The PeriodDecoded of a period received whole and in time.
pub fn received(period_start_ms: i64, first_number: u32, next_number: u32) -> PeriodDecoded {
    PeriodDecoded {
        period_start_ms,
        first_number,
        next_number,
        complete: true,
        transmit_period: false,
        decoded_late: false,
    }
}

pub fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts
}

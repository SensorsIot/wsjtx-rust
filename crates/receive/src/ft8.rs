//! The FT8 decoder (Protocol.md 3.5; lib/ft8_decode.f90 and lib/ft8/ft8b.f90 of WSJT-X).

mod channel;
mod likely_texts;
mod previous_period;
mod search;
mod sole_signal;

use crate::a_priori::{fixed_size, types_of_step, Expected};
use crate::code::{decode, CodeEffort, Codeword, Found, Likelihoods, CODE_BITS};
use crate::decoder_run::{
    quality, DecoderRun, Knowledge, RunHost, RunMessage, SharedCallsigns, SignalValues, SAMPLE_RATE,
};
use crate::fft::{Complex, RealFft};
use crate::limits::{audio_range, decoder_run_schedule, operating_mode_figures};
use crate::math::{decibels, parabola_top};
use crate::neighbours::{Activity, DecodeDepth, OperatingMode};
use crate::port::FT8DecoderRun;
use crate::unpack::Unpacked;
use crate::waveform::{ft8_tones, sample, Keying, Subtractor, FT8_SYMBOLS};

use channel::{Channels, Place};
use previous_period::PreviousPeriods;
use search::{Candidate, Noise, Search};
use sole_signal::SoleSignal;

/// The samples of a period.
const PERIOD_SAMPLES: usize = operating_mode_figures::FT8_PERIOD_MS as usize / 1000 * SAMPLE_RATE;
const SYMBOL_SAMPLES: usize = 1920;
const NOMINAL_START_S: f32 = operating_mode_figures::FT8_NOMINAL_START_MS as f32 / 1000.0;

/// The messages of a period that are kept (MAX_EARLY).
const MOST_MESSAGES: usize = 200;

/// The signal-to-noise ratio given to a weaker signal.
const WEAKEST_DB: f64 = -25.0;

/// A decoded message of the period and its signal.
struct Heard {
    text: String,
    tones: [usize; FT8_SYMBOLS],
    frequency_hz: f64,
    /// The start after the period start, WSJT-X's xdt.
    start_s: f32,
    subtracted: bool,
}

impl Heard {
    /// The first sample of the signal moved by some samples, as subtractft8.f90 reckons it: in
    /// single precision and cut off, which puts some signals one sample aside.
    fn first_sample(&self, shift: i64) -> i64 {
        (self.start_s * SAMPLE_RATE as f32 + 1.0 + shift as f32) as i64 - 1
    }
}

/// What the decoder holds of a period.
struct Period {
    /// The audio without the signals decoded so far.
    audio: Vec<f32>,
    /// The audio of the first or second decoder run, without the signals the second took out.
    early_audio: Vec<f32>,
    has_audio: bool,
    /// The messages of the first decoder run.
    heard: Vec<Heard>,
}

impl Default for Period {
    fn default() -> Self {
        Self {
            audio: vec![0.0; PERIOD_SAMPLES],
            early_audio: vec![0.0; PERIOD_SAMPLES],
            has_audio: false,
            heard: Vec::new(),
        }
    }
}

/// The FT8 decoder and what it holds from one decoder run to the next.
pub struct Ft8Decoder {
    period: Period,
    previous: PreviousPeriods,
    /// Whether nothing is decoded at the Rx offset in this period, so that the list of likely
    /// texts is tried there (ltry_a8).
    rx_offset_open: bool,
    channels: Channels,
    search: Search,
    signals: Signals,
    sole_signal: SoleSignal,
}

/// How a candidate ended.
enum Outcome {
    Nothing,
    Decoded(Box<Decoded>),
}

/// A message decoded from a candidate.
struct Decoded {
    unpacked: Unpacked,
    values: SignalValues,
    tones: [usize; FT8_SYMBOLS],
    start_s: f32,
}

/// What stays the same in one decoder run.
struct InRun<'a> {
    knowledge: &'a Knowledge,
    expected: Expected,
    callsigns: &'a SharedCallsigns,
    is_final: bool,
}

impl Ft8Decoder {
    /// The decoder as it has just started.
    pub fn new() -> Self {
        Self {
            period: Period::default(),
            previous: PreviousPeriods::default(),
            rx_offset_open: false,
            channels: Channels::new(),
            search: Search::new(),
            signals: Signals::new(),
            sole_signal: SoleSignal::new(),
        }
    }

    /// Drops what it holds of the period.
    pub fn drop_period(&mut self) {
        self.period = Period::default();
    }

    /// Decodes one decoder run.
    pub fn run(
        &mut self,
        run: &DecoderRun,
        which: FT8DecoderRun,
        callsigns: &SharedCallsigns,
        host: &mut dyn RunHost,
    ) {
        if which == FT8DecoderRun::First {
            self.rx_offset_open = true;
        }
        self.previous.begin_run(run.period_start_ms, which);
        let knowledge = &run.knowledge;
        let given = |place: usize| run.samples.get(place).map_or(0.0, |&s| f32::from(s));
        let depth = knowledge.depth;
        if depth == DecodeDepth::Fast && which != FT8DecoderRun::Final {
            self.period.heard.clear();
            return;
        }
        let in_run = InRun {
            knowledge,
            expected: Expected::ft8(knowledge, callsigns),
            callsigns,
            is_final: which == FT8DecoderRun::Final,
        };
        let period = &mut self.period;
        let takes_audio = match which {
            FT8DecoderRun::First | FT8DecoderRun::Second => true,
            FT8DecoderRun::Final => depth == DecodeDepth::Fast || !period.has_audio,
        };
        if takes_audio {
            for (place, sample) in period.audio.iter_mut().enumerate() {
                *sample = given(place);
            }
            period.has_audio = true;
        }
        match which {
            FT8DecoderRun::First => {
                period.early_audio.copy_from_slice(&period.audio);
                period.heard.clear();
            }
            FT8DecoderRun::Second => {
                self.take_out_early(depth == DecodeDepth::Deep, host);
                return;
            }
            FT8DecoderRun::Final if !period.heard.is_empty() => {
                const EARLY: usize = decoder_run_schedule::FT8_SECOND_SAMPLES as usize;
                period.audio[..EARLY].copy_from_slice(&period.early_audio[..EARLY]);
                for (place, sample) in period.audio.iter_mut().enumerate().skip(EARLY) {
                    *sample = given(place);
                }
                for heard in period.heard.iter().filter(|heard| !heard.subtracted) {
                    self.signals.take_out_refined(&mut period.audio, heard);
                }
            }
            FT8DecoderRun::Final => {}
        }
        let noise = self.search_and_decode(&in_run, host);
        if in_run.is_final {
            self.period.heard.clear();
            if let Some(noise) = noise {
                self.try_likely_texts(&in_run, &noise, host);
            }
        }
    }

    /// The second decoder run: takes out the signals of the first that lie wholly in its audio.
    fn take_out_early(&mut self, refined: bool, host: &mut dyn RunHost) {
        const LATEST_DT_S: f32 = 0.396;
        let period = &mut self.period;
        for heard in &mut period.heard {
            heard.subtracted = false;
        }
        let mut begun = false;
        for heard in &mut period.heard {
            if heard.start_s - NOMINAL_START_S < LATEST_DT_S {
                // WSJT-X checks time after each early message, even one it skips.
                // Here a halt point separates two actual subtractions.
                if begun && host.halts() {
                    break;
                }
                begun = true;
                if refined {
                    self.signals.take_out_refined(&mut period.audio, heard);
                } else {
                    self.signals.take_out(&mut period.audio, heard);
                }
                heard.subtracted = true;
            }
        }
        period.early_audio.copy_from_slice(&period.audio);
    }

    /// The passes over the audio. The noise of the last one; None where the decoder run ends at a
    /// halt point.
    fn search_and_decode(&mut self, in_run: &InRun<'_>, host: &mut dyn RunHost) -> Option<Noise> {
        let knowledge = in_run.knowledge;
        let passes = match knowledge.depth {
            DecodeDepth::Fast => 2,
            DecodeDepth::Normal | DecodeDepth::Deep => 3,
        };
        let threshold = match knowledge.depth {
            DecodeDepth::Deep => 1.3,
            DecodeDepth::Fast | DecodeDepth::Normal => 2.1,
        };
        let highest = if knowledge.activity == Activity::Hound {
            audio_range::HOUND_HIGH_HZ
        } else {
            audio_range::HIGH_HZ
        };
        let range_hz = audio_range::LOW_HZ as f64..=highest as f64;
        let mut noise = Noise::default();
        for pass in 1..=passes {
            if pass == 3 && self.period.heard.is_empty() {
                continue;
            }
            let (candidates, found_noise) = self.search.candidates(
                &self.period.audio,
                range_hz.clone(),
                threshold,
                knowledge.rx_offset_hz,
            );
            noise = found_noise;
            self.channels.load(&self.period.audio);
            for candidate in candidates {
                let noise_power = noise.power_at(candidate.frequency_hz);
                let outcome = self.decode_candidate(candidate, pass > 1, noise_power, in_run);
                if let Outcome::Decoded(decoded) = outcome {
                    let known = |heard: &Heard| heard.text == decoded.unpacked.text;
                    if !self.period.heard.iter().any(known) {
                        if self.period.heard.len() >= MOST_MESSAGES {
                            continue;
                        }
                        self.take_up(*decoded, knowledge, host);
                    }
                }
                if host.halts() {
                    return None;
                }
            }
        }
        Some(noise)
    }

    /// Gives a new message and keeps it.
    fn take_up(&mut self, decoded: Decoded, knowledge: &Knowledge, host: &mut dyn RunHost) {
        let Decoded {
            unpacked,
            values,
            tones,
            start_s,
        } = decoded;
        self.period.heard.push(Heard {
            text: unpacked.text.clone(),
            tones,
            frequency_hz: values.frequency_hz,
            // WSJT-X keeps its DT made a start again, which rounds it.
            start_s: (start_s - NOMINAL_START_S) + NOMINAL_START_S,
            subtracted: false,
        });
        self.previous
            .keep(&unpacked.text, values.dt_s, values.frequency_hz);
        self.give(unpacked, values, knowledge, host);
    }

    fn give(
        &mut self,
        unpacked: Unpacked,
        values: SignalValues,
        knowledge: &Knowledge,
        host: &mut dyn RunHost,
    ) {
        const AT_OFFSET_HZ: f64 = 3.0;
        if (values.frequency_hz - knowledge.rx_offset_hz).abs() < AT_OFFSET_HZ {
            self.rx_offset_open = false;
        }
        host.give(RunMessage::new(unpacked, values));
    }

    /// One candidate: its place, the likelihoods of its bits and the passes over them.
    fn decode_candidate(
        &mut self,
        candidate: Candidate,
        squared: bool,
        noise_power: f64,
        in_run: &InRun<'_>,
    ) -> Outcome {
        const UNSURE_SYNC: usize = 10;
        let knowledge = in_run.knowledge;
        let place = self
            .channels
            .place(candidate.frequency_hz, f64::from(candidate.dt_s));
        let hard_sync = place.hard_sync();
        let least_sync = match (knowledge.depth, squared) {
            (DecodeDepth::Deep, false) => 7,
            (DecodeDepth::Deep, true) => 8,
            (DecodeDepth::Fast | DecodeDepth::Normal, _) => 9,
        };
        if hard_sync < least_sync {
            return Outcome::Nothing;
        }
        let Some((found, unpacked, a_priori)) = message_of(&place, squared, in_run) else {
            return Outcome::Nothing;
        };
        let tones = ft8_tones(&found.codeword);
        let heard = Heard {
            text: unpacked.text.clone(),
            tones,
            frequency_hz: place.frequency_hz,
            start_s: place.start_s(),
            subtracted: false,
        };
        self.signals.take_out(&mut self.period.audio, &heard);
        const LEAST_RATIO: f64 = 0.1;
        const NO_RATIO: f64 = 0.001;
        let ratio = over_noise(place.power_of(&tones), noise_power);
        let snr_db = in_band_db(if ratio > LEAST_RATIO { ratio } else { NO_RATIO });
        if hard_sync <= UNSURE_SYNC && snr_db < WEAKEST_DB {
            return Outcome::Nothing;
        }
        Outcome::Decoded(Box::new(Decoded {
            unpacked,
            values: SignalValues {
                snr_db: snr_db.max(WEAKEST_DB).round() as i32,
                dt_s: place.dt_s(),
                frequency_hz: place.frequency_hz,
                a_priori,
                quality: quality(found.hard_errors, found.distance),
            },
            tones,
            start_s: place.start_s(),
        }))
    }

    /// The likely texts: those of the stations of the period before, then those of the QSO's
    /// other station at the Rx offset.
    fn try_likely_texts(&mut self, in_run: &InRun<'_>, noise: &Noise, host: &mut dyn RunHost) {
        let knowledge = in_run.knowledge;
        if !knowledge.enable_ap || knowledge.activity == Activity::Hound {
            return;
        }
        let mut other_heard = false;
        self.channels.load(&self.period.audio);
        for number in 0..self.previous.earlier_count() {
            let Some(earlier) = self.previous.earlier(number) else {
                continue;
            };
            let found = earlier.find(&mut self.channels, noise, in_run);
            if let Some((unpacked, values)) = found {
                other_heard |= unpacked.text.contains(&knowledge.other_callsign);
                self.previous
                    .keep(&unpacked.text, values.dt_s, values.frequency_hz);
                self.give(unpacked, values, knowledge, host);
            }
            if host.halts() {
                return;
            }
        }
        if other_heard || !self.rx_offset_open {
            return;
        }
        let found = self.sole_signal.find(&mut self.channels, in_run);
        if let Some((unpacked, values)) = found {
            self.previous
                .keep(&unpacked.text, values.dt_s, knowledge.rx_offset_hz);
            self.give(unpacked, values, knowledge, host);
        }
        host.halts();
    }
}

/// The message of a signal: the first of the passes that gives one which WSJT-X's tests accept,
/// with its a-priori type.
fn message_of(
    place: &Place,
    squared: bool,
    in_run: &InRun<'_>,
) -> Option<(Found, Unpacked, Option<u8>)> {
    const KEPT_SUMS: usize = 2;
    const MOST_HARD_ERRORS: u32 = 36;
    let knowledge = in_run.knowledge;
    let effort = match knowledge.depth {
        DecodeDepth::Fast => CodeEffort::Propagation,
        DecodeDepth::Normal | DecodeDepth::Deep => CodeEffort::OrderedStatistics(KEPT_SUMS),
    };
    let attempt = |likelihoods: &Likelihoods, known: &Codeword| {
        let found = decode(likelihoods, known, effort)
            .filter(|found| found.hard_errors <= MOST_HARD_ERRORS)
            .filter(|found| found.codeword.contains(&true))?;
        let unpacked = in_run.callsigns.unpack(found.payload, knowledge)?;
        let of_contest = unpacked.text.contains("/R") || unpacked.text.starts_with("TU; ");
        let expected = !of_contest
            || knowledge.activity != Activity::None
            || !(1..=3).contains(&found.payload.i3());
        expected.then_some((found, unpacked))
    };
    let likelihoods = place.likelihoods(squared);
    let plain = [
        &likelihoods.one,
        &likelihoods.two,
        &likelihoods.three,
        &likelihoods.by_bit,
        &likelihoods.largest,
    ];
    for likelihoods in plain {
        if let Some((found, unpacked)) = attempt(likelihoods, &[false; CODE_BITS]) {
            return Some((found, unpacked, None));
        }
    }
    let tried = in_run.is_final && (knowledge.enable_ap || knowledge.activity == Activity::Hound);
    let types: &[u8] = if tried {
        types_of_step(OperatingMode::Ft8, knowledge)
    } else {
        &[]
    };
    for &a_priori in types {
        let fixed =
            in_run
                .expected
                .fixed(OperatingMode::Ft8, a_priori, knowledge, place.frequency_hz);
        let Some(fixed) = fixed else {
            continue;
        };
        for likelihoods in [&likelihoods.one, &likelihoods.three] {
            let applied = fixed.applied_to(likelihoods, fixed_size(likelihoods), None);
            if let Some((found, unpacked)) = attempt(&applied, &fixed.known) {
                return Some((found, unpacked, Some(a_priori)));
            }
        }
    }
    None
}

/// The power of a signal's tones over the noise in them.
fn over_noise(signal_power: f64, noise_power: f64) -> f64 {
    const SCALE: f64 = 3.0e6;
    signal_power / noise_power / SCALE - 1.0
}

/// The signal-to-noise ratio in the bandwidth of 2500 Hz.
fn in_band_db(ratio: f64) -> f64 {
    const BAND_DB: f64 = 27.0;
    decibels(ratio) - BAND_DB
}

/// Makes the signals of decoded messages and takes them out of the audio.
struct Signals {
    keying: Keying,
    subtractor: Subtractor,
    transform: RealFft,
    bins: Vec<Complex>,
}

impl Signals {
    fn new() -> Self {
        Self {
            keying: Keying::ft8(SYMBOL_SAMPLES),
            subtractor: Subtractor::ft8(),
            transform: RealFft::new(PERIOD_SAMPLES),
            bins: Vec::new(),
        }
    }

    fn wave(&self, heard: &Heard) -> Vec<Complex> {
        self.keying.waveform(&heard.tones, heard.frequency_hz)
    }

    fn take_out(&self, audio: &mut [f32], heard: &Heard) {
        self.subtractor
            .subtract(audio, heard.first_sample(0), &self.wave(heard));
    }

    /// Takes a signal out at the start that leaves the least of it; not at all where there is
    /// none.
    fn take_out_refined(&mut self, audio: &mut [f32], heard: &Heard) {
        const REACH: i64 = 90;
        let wave = self.wave(heard);
        let [before, middle, after] = [-REACH, 0, REACH]
            .map(|shift| self.rest(audio, heard.first_sample(shift), &wave, heard));
        let top = parabola_top(before, middle, after);
        if top.abs() <= 1.0 {
            let shift = (REACH as f64 * top).round() as i64;
            self.subtractor
                .subtract(audio, heard.first_sample(shift), &wave);
        }
    }

    /// The power that is left in the band of a signal when it is taken out at a start.
    fn rest(&mut self, audio: &[f32], start: i64, wave: &[Complex], heard: &Heard) -> f64 {
        const BIN_HZ: f64 = SAMPLE_RATE as f64 / PERIOD_SAMPLES as f64;
        const BELOW_HZ: f64 = 9.375;
        const ABOVE_HZ: f64 = 53.125;
        let signal = self.subtractor.signal(audio, start, wave);
        let inside = |place: usize| {
            let index = start + place as i64;
            (0..audio.len() as i64).contains(&index)
        };
        let rest = signal.iter().enumerate().map(|(place, signal)| {
            if inside(place) {
                sample(audio, start, place) - signal
            } else {
                0.0
            }
        });
        self.transform.forward(rest, &mut self.bins);
        let first = ((heard.frequency_hz - BELOW_HZ) / BIN_HZ) as usize;
        let last = ((heard.frequency_hz + ABOVE_HZ) / BIN_HZ) as usize;
        let band = self.bins[first..=last].iter();
        band.map(|bin| f64::from(bin.power())).sum()
    }
}

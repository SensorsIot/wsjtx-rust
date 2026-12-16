//! The FT4 decoder (Protocol.md 3.6; lib/ft4_decode.f90 of WSJT-X).

mod channel;
mod search;
#[cfg(test)]
mod tests;

use crate::a_priori::{fixed_size, types_of_step, Expected};
use crate::code::{decode, encode, CodeEffort, Likelihoods, CODE_BITS};
use crate::decoder_run::{
    quality, DecoderRun, Knowledge, RunHost, RunMessage, SharedCallsigns, SignalValues, SAMPLE_RATE,
};
use crate::limits::operating_mode_figures;
use crate::math::decibels;
use crate::neighbours::{Activity, DecodeDepth, OperatingMode};
use crate::payload::Payload;
use crate::waveform::{ft4_tones, Keying, Subtractor};

use channel::{start_s, Channels};
use search::{Candidate, Search};

/// The samples decoded.
const DECODED_SAMPLES: usize = operating_mode_figures::FT4_DECODE_SAMPLES as usize;
const SYMBOL_SAMPLES: usize = 576;
const TONE_SPACING_HZ: f64 = SAMPLE_RATE as f64 / SYMBOL_SAMPLES as f64;

/// The bits that turn the message bits before they are coded (Protocol.md 2.10).
const SCRAMBLING: Payload =
    Payload(0b01001010010111101000100110110100101100001000101001111001010101011011111000101);

/// The FT4 decoder and what it holds from one decoder run to the next.
pub struct Ft4Decoder {
    keying: Keying,
    subtractor: Subtractor,
    channels: Channels,
    search: Search,
    /// What the last knowledge of the callsigns lets expect; WSJT-X packs it only when they
    /// change.
    expected: Option<(String, String, Expected)>,
}

/// What a candidate gives.
enum Outcome {
    Nothing,
    /// A codeword whose message is not given: no further segment is tried.
    Finished,
    Decoded(Box<RunMessage>),
}

/// What stays the same in one decoder run.
struct InRun<'a> {
    knowledge: &'a Knowledge,
    expected: Expected,
    callsigns: &'a SharedCallsigns,
}

impl Ft4Decoder {
    /// The decoder as it has just started.
    pub fn new() -> Self {
        Self {
            keying: Keying::ft4(SYMBOL_SAMPLES),
            subtractor: Subtractor::ft4(),
            channels: Channels::new(),
            search: Search::new(),
            expected: None,
        }
    }

    /// Decodes one decoder run.
    pub fn run(&mut self, run: &DecoderRun, callsigns: &SharedCallsigns, host: &mut dyn RunHost) {
        let knowledge = &run.knowledge;
        let in_run = InRun {
            knowledge,
            expected: self.expected(knowledge, callsigns),
            callsigns,
        };
        let samples = run.samples.iter().map(|&s| f32::from(s));
        let mut audio: Vec<f32> = samples.take(DECODED_SAMPLES).collect();
        audio.resize(DECODED_SAMPLES, 0.0);
        let passes = match knowledge.depth {
            DecodeDepth::Fast => 1,
            DecodeDepth::Normal | DecodeDepth::Deep => 3,
        };
        let mut texts: Vec<String> = Vec::new();
        for _ in 0..passes {
            let before = texts.len();
            let candidates = self.search.candidates(&audio, knowledge.rx_offset_hz);
            self.channels.load(&audio);
            for candidate in candidates {
                let outcome = self.decode_candidate(candidate, &mut audio, &in_run, &texts);
                if let Outcome::Decoded(message) = outcome {
                    texts.push(message.text.clone());
                    host.give(*message);
                }
                if host.halts() {
                    return;
                }
            }
            if texts.len() == before {
                return;
            }
        }
    }

    fn expected(&mut self, knowledge: &Knowledge, callsigns: &SharedCallsigns) -> Expected {
        let (own, other) = (&knowledge.own_callsign, &knowledge.other_callsign);
        match &self.expected {
            Some((known_own, known_other, expected))
                if known_own == own && known_other == other =>
            {
                expected.clone()
            }
            _ => {
                let expected = Expected::ft4(knowledge, callsigns);
                self.expected = Some((own.clone(), other.clone(), expected.clone()));
                expected
            }
        }
    }

    /// One candidate: the segments of the start, and in each the likelihoods and the passes over
    /// them.
    fn decode_candidate(
        &mut self,
        candidate: Candidate,
        audio: &mut [f32],
        in_run: &InRun<'_>,
        texts: &[String],
    ) -> Outcome {
        const SEGMENTS: [(i64, i64); 3] = [(108, 560), (560, 1012), (-344, 108)];
        const LEAST_SYNC: f32 = 1.2;
        const LOWEST_HZ: f64 = 10.0;
        const HIGHEST_HZ: f64 = 4990.0;
        let channel = self.channels.channel(candidate.frequency_hz);
        let mut first_sync = None;
        for (from, to) in SEGMENTS {
            let fit = self.channels.fit(&channel, from..=to);
            let first_sync = *first_sync.get_or_insert(fit.sync);
            let frequency_hz = candidate.frequency_hz + fit.shift_hz as f64;
            if fit.sync < LEAST_SYNC
                || fit.sync < first_sync
                || frequency_hz <= LOWEST_HZ
                || frequency_hz >= HIGHEST_HZ
            {
                continue;
            }
            let channel = self.channels.channel(frequency_hz);
            let Some(likelihoods) = self.channels.likelihoods(&channel, fit.start) else {
                continue;
            };
            let ways = [&likelihoods.one, &likelihoods.two, &likelihoods.four];
            let signal = Signal {
                start: fit.start,
                frequency_hz,
                over_noise: candidate.over_noise,
            };
            match self.decode_signal(&signal, ways, audio, in_run, texts) {
                Outcome::Nothing => {}
                outcome => return outcome,
            }
        }
        Outcome::Nothing
    }

    /// The passes over the likelihoods of a signal.
    fn decode_signal(
        &self,
        signal: &Signal,
        ways: [&Likelihoods; 3],
        audio: &mut [f32],
        in_run: &InRun<'_>,
        texts: &[String],
    ) -> Outcome {
        let knowledge = in_run.knowledge;
        let effort = effort(knowledge, signal.frequency_hz);
        let mut without_message = false;
        let plain = ways
            .into_iter()
            .map(|way| Some((*way, [false; CODE_BITS], None)));
        let types: &[u8] =
            if knowledge.depth == DecodeDepth::Fast || knowledge.activity == Activity::Hound {
                &[]
            } else {
                types_of_step(OperatingMode::Ft4, knowledge)
            };
        let a_priori = types.iter().map(|&a_priori| {
            let fixed = in_run.expected.fixed(
                OperatingMode::Ft4,
                a_priori,
                knowledge,
                signal.frequency_hz,
            )?;
            let [one, _, four] = ways;
            let likelihoods = fixed.applied_to(four, fixed_size(one), Some(SCRAMBLING));
            Some((likelihoods, fixed.known, Some(a_priori)))
        });
        for (likelihoods, known, a_priori) in plain.chain(a_priori).flatten() {
            let found = decode(&likelihoods, &known, effort);
            without_message = found.as_ref().is_some_and(|found| found.payload.0 == 0);
            let Some(found) = found.filter(|found| found.payload.0 != 0) else {
                continue;
            };
            let payload = Payload(found.payload.0 ^ SCRAMBLING.0);
            let Some(unpacked) = in_run.callsigns.unpack(payload, knowledge) else {
                return Outcome::Finished;
            };
            if knowledge.depth != DecodeDepth::Fast {
                self.take_out(audio, signal, found.payload);
            }
            if texts.contains(&unpacked.text) {
                return Outcome::Finished;
            }
            return Outcome::Decoded(Box::new(RunMessage::new(
                unpacked,
                SignalValues {
                    snr_db: snr_db(signal.over_noise),
                    dt_s: start_s(signal.start) - NOMINAL_START_S,
                    frequency_hz: signal.frequency_hz,
                    a_priori,
                    quality: quality(found.hard_errors, found.distance),
                },
            )));
        }
        if without_message {
            Outcome::Finished
        } else {
            Outcome::Nothing
        }
    }

    /// Takes a signal out of the audio; its first ramp lies before its first symbol.
    fn take_out(&self, audio: &mut [f32], signal: &Signal, scrambled: Payload) {
        let first_symbol = start_s(signal.start) * SAMPLE_RATE as f64;
        let start = (first_symbol + 1.0 - SYMBOL_SAMPLES as f64) as i64 - 1;
        let lowest = signal.frequency_hz / SAMPLE_RATE as f64;
        let tones = ft4_tones(&encode(scrambled));
        self.subtractor
            .subtract(audio, start, &self.keying.waveform(&tones, lowest));
    }
}

const NOMINAL_START_S: f64 = operating_mode_figures::FT4_NOMINAL_START_MS as f64 / 1000.0;

/// The place and the strength of a signal.
struct Signal {
    start: i64,
    frequency_hz: f64,
    over_noise: f64,
}

/// How far the code's decoder goes: farther near the Rx offset.
fn effort(knowledge: &Knowledge, frequency_hz: f64) -> CodeEffort {
    const NEAR_HZ: f64 = 50.0;
    match knowledge.depth {
        DecodeDepth::Fast | DecodeDepth::Normal => CodeEffort::Propagation,
        DecodeDepth::Deep if (knowledge.rx_offset_hz - frequency_hz).abs() <= NEAR_HZ => {
            CodeEffort::OrderedStatistics(3)
        }
        DecodeDepth::Deep => CodeEffort::OrderedStatistics(2),
    }
}

/// The signal-to-noise ratio in the bandwidth of 2500 Hz.
fn snr_db(over_noise: f64) -> i32 {
    const BAND_DB: f64 = 14.8;
    const LEAST_DB: f64 = -21.0;
    if over_noise > 0.0 {
        (decibels(over_noise) - BAND_DB).max(LEAST_DB).round() as i32
    } else {
        LEAST_DB as i32
    }
}

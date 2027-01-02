//! The messages of the period before of the same parity, and the decoding of what their
//! OtherStations are likely to send next (a7; Protocol.md 3.5.10, lib/ft8/ft8_a7.f90).

use super::channel::Channels;
use super::likely_texts::{is_plain_callsign, likely_text, Pair, LIKELY_TEXTS};
use super::search::Noise;
use super::{in_band_db, over_noise, InRun, MOST_MESSAGES, WEAKEST_DB};
use crate::code::{distance, encode};
use crate::decoder_run::SignalValues;
use crate::neighbours::OperatingMode;
use crate::pack::is_cq_modifier;
use crate::payload::{grid_number, Payload};
use crate::port::FT8DecoderRun;
use crate::unpack::Unpacked;
use crate::waveform::ft8_tones;

/// The a-priori type of these messages.
const A_PRIORI: u8 = 7;

/// A message kept for the next period of its parity.
#[derive(Debug, Clone, PartialEq)]
pub struct Earlier {
    /// The two callsigns, or CQ and one, and the grid locator.
    words: String,
    dt_s: f64,
    frequency_hz: f64,
    /// Whether its OtherStation is decoded again.
    heard_again: bool,
}

/// The kept messages of the periods of one parity.
#[derive(Debug, Default)]
struct OfParity {
    previous: Vec<Earlier>,
    current: Vec<Earlier>,
}

/// The kept messages of both parities.
#[derive(Debug, Default)]
pub struct PreviousPeriods {
    parities: [OfParity; 2],
    parity: usize,
    period_start_ms: Option<i64>,
}

impl PreviousPeriods {
    /// A DecoderRun begins: in a new period, what was current becomes previous. Only the first
    /// DecoderRun of a period sets the parity.
    pub fn begin_run(&mut self, period_start_ms: i64, which: FT8DecoderRun) {
        let is_first = which == FT8DecoderRun::First;
        if is_first {
            let period = period_start_ms.div_euclid(OperatingMode::Ft8.properties().period_ms);
            self.parity = period.rem_euclid(2) as usize;
        }
        if is_first || self.period_start_ms != Some(period_start_ms) {
            let of_parity = &mut self.parities[self.parity];
            of_parity.previous = std::mem::take(&mut of_parity.current);
            self.period_start_ms = Some(period_start_ms);
        }
    }

    /// Keeps a message, and marks the earlier one of its OtherStation as heard again.
    pub fn keep(&mut self, text: &str, dt_s: f64, frequency_hz: f64) {
        const SAME_STATION_HZ: f64 = 3.0;
        if text.contains(['/', '<']) {
            return;
        }
        let words = words_of(text);
        let first = words.first().map_or("", String::as_str);
        let of_parity = &mut self.parities[self.parity];
        if first.is_empty() || first.starts_with("CQ_") || of_parity.current.len() >= MOST_MESSAGES
        {
            return;
        }
        let word = |place: usize| words.get(place).map_or("", String::as_str);
        let mut kept = if first == "CQ" && word(1).len() <= 2 {
            format!("CQ {} {}", word(1), word(2))
        } else {
            format!("{first} {}", word(1))
        };
        kept.truncate(kept.trim_end().len());
        if let Some(last) = words.last().filter(|last| begins_with_grid(last)) {
            kept = format!("{kept} {last}");
        }
        let kept_words = words_of(&kept);
        let sender = format!(" {}", kept_words.get(1).map_or("", String::as_str));
        for earlier in &mut of_parity.previous {
            let names_it = format!("{} ", earlier.words)
                .find(&sender)
                .is_some_and(|place| place >= 2);
            if names_it && (earlier.frequency_hz - frequency_hz).abs() <= SAME_STATION_HZ {
                earlier.heard_again = true;
            }
        }
        of_parity.current.push(Earlier {
            words: kept,
            dt_s,
            frequency_hz,
            heard_again: false,
        });
    }

    /// The number of the messages kept from the period before.
    pub fn earlier_count(&self) -> usize {
        self.parities[self.parity].previous.len()
    }

    /// A message kept from the period before, where its OtherStation is not decoded again.
    pub fn earlier(&self, number: usize) -> Option<Earlier> {
        let earlier = self.parities[self.parity].previous.get(number)?;
        (!earlier.heard_again).then(|| earlier.clone())
    }
}

impl Earlier {
    /// The likely text that the OtherStation sends now, where one fits clearly better than all
    /// others.
    pub fn find(
        &self,
        channels: &mut Channels,
        noise: &Noise,
        in_run: &InRun<'_>,
    ) -> Option<(Unpacked, SignalValues)> {
        const FARTHEST: f32 = 100.0;
        const CLEARLY: f32 = 1.3;
        let mut words = self.words.splitn(3, ' ');
        let mut word = || words.next().unwrap_or_default();
        let (to, from, last) = (word(), word(), word());
        let last = last.get(..4).unwrap_or(last);
        let grid = if last == "RR73" || last.contains(['+', '-']) {
            ""
        } else {
            last
        };
        let pair = Pair {
            to,
            to_plain: to == "CQ" || is_plain_callsign(to),
            from,
            from_plain: is_plain_callsign(from),
            grid,
        };
        let place = channels.place(self.frequency_hz, self.dt_s);
        let likelihoods = place.likelihoods(false);
        let ways = [
            &likelihoods.one,
            &likelihoods.two,
            &likelihoods.three,
            &likelihoods.by_bit,
        ];
        let mut nearest: Option<(f32, Option<Payload>)> = None;
        let mut second = f32::MAX;
        for number in 1..=LIKELY_TEXTS {
            let text = likely_text(number, &pair);
            let own_callsign = &in_run.knowledge.own_callsign;
            let payload = in_run.callsigns.learn_packed(&text, own_callsign);
            // A text that cannot be sent stands among the others as WSJT-X's empty message.
            let codeword = encode(payload.unwrap_or(Payload(0)));
            let least = ways
                .iter()
                .map(|likelihoods| distance(likelihoods, &codeword))
                .fold(f32::MAX, f32::min);
            match nearest {
                Some((least_before, _)) if least >= least_before => second = second.min(least),
                _ => {
                    second = nearest.map_or(second, |(least_before, _)| least_before);
                    nearest = Some((least, payload));
                }
            }
        }
        let (least, payload) = nearest?;
        let payload = payload?;
        if least > FARTHEST || second / (least + 1e-6) < CLEARLY {
            return None;
        }
        let unpacked = in_run.callsigns.unpack(payload, in_run.knowledge)?;
        let cq_without_grid =
            unpacked.text.starts_with("CQ ") && pair.from_plain && grid.is_empty();
        if cq_without_grid || unpacked.text.starts_with("QU1RK ") {
            return None;
        }
        let power = place.power_of(&ft8_tones(&encode(payload)));
        let ratio = over_noise(power, noise.power_at(self.frequency_hz));
        let snr_db = if ratio > 0.0 {
            in_band_db(ratio).max(WEAKEST_DB)
        } else {
            WEAKEST_DB
        };
        Some((
            unpacked,
            SignalValues {
                snr_db: snr_db as i32,
                dt_s: place.dt_s(),
                frequency_hz: place.frequency_hz,
                a_priori: Some(A_PRIORI),
                quality: 1.0,
            },
        ))
    }
}

fn begins_with_grid(word: &str) -> bool {
    word.get(..4).and_then(grid_number).is_some()
}

/// The words of a text, a CQ with a modifier before a callsign as one word (split77).
fn words_of(text: &str) -> Vec<String> {
    const LONGEST_WORD: usize = 13;
    let mut words: Vec<String> = text
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(|word| word.chars().take(LONGEST_WORD).collect())
        .collect();
    if words.len() >= 3 && words[0] == "CQ" && is_cq_modifier(&words[1]) && is_callsign(&words[2]) {
        let modifier = words.remove(1);
        words[0] = format!("CQ_{modifier}");
    }
    words
}

/// WSJT-X's test for a callsign, with or without an affix (lib/chkcall.f90).
fn is_callsign(word: &str) -> bool {
    const LONGEST: usize = 11;
    const LONGEST_PART: usize = 6;
    if word.len() > LONGEST || word.contains(['.', '+', '-', '?']) || !word.is_ascii() {
        return false;
    }
    let base = match word.split_once('/') {
        None => word,
        Some((before, after)) => {
            if before.len().max(after.len()) > LONGEST_PART {
                return false;
            }
            if before.is_empty() || after.is_empty() {
                &word[..word.len().min(LONGEST_PART)]
            } else if before.len() <= after.len() {
                after
            } else {
                before
            }
        }
    };
    let bytes = base.as_bytes();
    let is = |place: usize, test: fn(&u8) -> bool| bytes.get(place).is_some_and(test);
    let begins_well = (is(0, u8::is_ascii_uppercase) || is(1, u8::is_ascii_uppercase))
        && (!is(0, |&c| c == b'Q') || base.starts_with("QU1RK"));
    let digit = [2, 1]
        .into_iter()
        .find(|&place| is(place, u8::is_ascii_digit));
    base.len() <= LONGEST_PART
        && begins_well
        && digit.is_some_and(|digit| {
            let suffix = &bytes[digit + 1..];
            (1..=3).contains(&suffix.len()) && suffix.iter().all(u8::is_ascii_uppercase)
        })
}

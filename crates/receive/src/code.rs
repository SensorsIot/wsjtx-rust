//! The checksum and the code of FT8 and FT4: CRC-14 and LDPC (174, 91), with the decoder of
//! WSJT-X (Protocol.md 2.3, 2.4 and 3.4; lib/ft8/decode174_91.f90 and osd174_91.f90).

use std::sync::OnceLock;

use crate::code_tables::{CHECKS_OF_BIT, GENERATOR};
use crate::math::tanh;
use crate::payload::{Payload, PAYLOAD_BITS};

#[cfg(test)]
mod tests;

/// The bits of a codeword.
pub const CODE_BITS: usize = 174;
/// The bits of a message with its checksum.
pub const MESSAGE_BITS: usize = 91;
/// The parity bits, and the checks.
pub const PARITY_BITS: usize = CODE_BITS - MESSAGE_BITS;

const CHECKSUM_BITS: u32 = MESSAGE_BITS as u32 - PAYLOAD_BITS;
const BITS_OF_CHECK: usize = 7;

/// The bits of a codeword, bit 1 first.
pub type Codeword = [bool; CODE_BITS];
/// The log-likelihood ratio of each bit of a codeword: above 0 for a 1.
pub type Likelihoods = [f32; CODE_BITS];

/// The 14-bit checksum of a message, over its 77 bits and 5 zeros.
pub fn checksum(payload: Payload) -> u32 {
    const POLYNOMIAL: u128 = 0x6757;
    const ZEROS: u32 = 5;
    let mut rest = payload.0 << (ZEROS + CHECKSUM_BITS);
    for bit in (CHECKSUM_BITS..PAYLOAD_BITS + ZEROS + CHECKSUM_BITS).rev() {
        if rest >> bit & 1 == 1 {
            rest ^= POLYNOMIAL << (bit - CHECKSUM_BITS);
        }
    }
    rest as u32
}

/// The codeword of a message.
pub fn encode(payload: Payload) -> Codeword {
    encode_bits(payload.0 << CHECKSUM_BITS | u128::from(checksum(payload)))
}

/// The codeword of 91 bits, whatever checksum they carry.
fn encode_bits(message: u128) -> Codeword {
    std::array::from_fn(|bit| {
        if bit < MESSAGE_BITS {
            message >> (MESSAGE_BITS - 1 - bit) & 1 == 1
        } else {
            // The lowest bit of a generator row is none of its 91.
            (GENERATOR[bit - MESSAGE_BITS] >> 1 & message).count_ones() % 2 == 1
        }
    })
}

/// The message of a codeword, where its checksum fits.
fn message_of(codeword: &Codeword) -> Option<Payload> {
    let payload = Payload::from_bits(codeword);
    let carried = codeword[PAYLOAD_BITS as usize..MESSAGE_BITS]
        .iter()
        .fold(0, |sum, &bit| sum << 1 | u32::from(bit));
    (checksum(payload) == carried).then_some(payload)
}

/// How far the decoder goes for one set of likelihoods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeEffort {
    /// Belief propagation only.
    Propagation,
    /// After it, ordered statistics on the sums of so many of its first rounds.
    OrderedStatistics(usize),
}

/// A codeword found.
#[derive(Debug, Clone)]
pub struct Found {
    /// The message bits.
    pub payload: Payload,
    /// The codeword.
    pub codeword: Codeword,
    /// The bits whose hard decision differs.
    pub hard_errors: u32,
    /// The sum of the likelihoods of the bits that differ.
    pub distance: f32,
}

/// Finds the codeword of the likelihoods. A bit of `known` is fixed by a-priori knowledge.
pub fn decode(likelihoods: &Likelihoods, known: &Codeword, effort: CodeEffort) -> Option<Found> {
    let sums = match propagate(likelihoods, known, effort) {
        Ok(found) => return Some(found),
        Err(sums) => sums,
    };
    sums.iter().find_map(|sums| {
        let (codeword, hard_errors) = ordered_statistics(sums, known);
        let payload = message_of(&codeword)?;
        (hard_errors > 0).then(|| Found {
            payload,
            hard_errors,
            distance: distance(likelihoods, &codeword),
            codeword,
        })
    })
}

/// The sum of the likelihoods of the bits whose hard decision differs from the codeword.
pub fn distance(likelihoods: &Likelihoods, codeword: &Codeword) -> f32 {
    let bits = likelihoods.iter().zip(codeword);
    bits.filter(|(&likelihood, &bit)| (likelihood >= 0.0) != bit)
        .map(|(likelihood, _)| likelihood.abs())
        .sum()
}

/// The bits of each check, and the place of each check in the lists of its bits.
struct Checks {
    bits: [Vec<usize>; PARITY_BITS],
}

fn checks() -> &'static Checks {
    static CHECKS: OnceLock<Checks> = OnceLock::new();
    CHECKS.get_or_init(|| {
        let mut bits = std::array::from_fn(|_| Vec::with_capacity(BITS_OF_CHECK));
        for (bit, checks) in CHECKS_OF_BIT.iter().enumerate() {
            for &check in checks {
                bits[usize::from(check) - 1].push(bit);
            }
        }
        Checks { bits }
    })
}

/// Belief propagation: the codeword, or the running sums of its first rounds.
fn propagate(
    likelihoods: &Likelihoods,
    known: &Codeword,
    effort: CodeEffort,
) -> Result<Found, Vec<Likelihoods>> {
    const LAST_ROUND: usize = 30;
    const STALLED_ROUNDS: usize = 5;
    const FIRST_STOP: usize = 10;
    const HOPELESS_CHECKS: usize = 15;
    let kept = match effort {
        CodeEffort::Propagation => 0,
        CodeEffort::OrderedStatistics(sums) => sums,
    };
    let checks = checks();
    let mut to_bits = [[0f32; BITS_OF_CHECK]; PARITY_BITS];
    let mut sum = [0f32; CODE_BITS];
    let mut sums = Vec::with_capacity(kept);
    let mut broken_before = 0;
    let mut stalled = 0;
    for round in 0..=LAST_ROUND {
        let mut beliefs = *likelihoods;
        for (check, bits) in checks.bits.iter().enumerate() {
            for (place, &bit) in bits.iter().enumerate() {
                if !known[bit] {
                    beliefs[bit] += to_bits[check][place];
                }
            }
        }
        for (sum, belief) in sum.iter_mut().zip(beliefs) {
            *sum += belief;
        }
        if (1..=kept).contains(&round) {
            sums.push(sum);
        }
        let codeword: Codeword = std::array::from_fn(|bit| beliefs[bit] > 0.0);
        let is_broken =
            |bits: &&Vec<usize>| bits.iter().filter(|&&bit| codeword[bit]).count() % 2 == 1;
        let broken = checks.bits.iter().filter(is_broken).count();
        if broken == 0 {
            if let Some(payload) = message_of(&codeword) {
                let differs = |bit: &usize| {
                    let sign = if codeword[*bit] { 1.0 } else { -1.0 };
                    sign * likelihoods[*bit] < 0.0
                };
                return Ok(Found {
                    payload,
                    hard_errors: (0..CODE_BITS).filter(differs).count() as u32,
                    distance: distance(likelihoods, &codeword),
                    codeword,
                });
            }
        }
        if round > 0 {
            stalled = if broken < broken_before {
                0
            } else {
                stalled + 1
            };
            if stalled >= STALLED_ROUNDS && round >= FIRST_STOP && broken > HOPELESS_CHECKS {
                break;
            }
        }
        broken_before = broken;
        for (bits, to_bits) in checks.bits.iter().zip(&mut to_bits) {
            let mut turned = [0f32; BITS_OF_CHECK];
            for ((turned, &bit), &from_check) in turned.iter_mut().zip(bits).zip(&*to_bits) {
                *turned = tanh(-(beliefs[bit] - from_check) / 2.0);
            }
            for (place, to_bit) in to_bits.iter_mut().enumerate().take(bits.len()) {
                let others = (0..bits.len()).filter(|&other| other != place);
                let product: f32 = others.map(|other| turned[other]).product();
                *to_bit = 2.0 * piecewise_atanh(-product);
            }
        }
    }
    Err(sums)
}

/// WSJT-X's piecewise linear inverse of the hyperbolic tangent (lib/platanh.f90).
fn piecewise_atanh(x: f32) -> f32 {
    let size = x.abs();
    let value = if size <= 0.664 {
        size / 0.83
    } else if size <= 0.9217 {
        (size - 0.4064) / 0.322
    } else if size <= 0.9951 {
        (size - 0.8378) / 0.0524
    } else if size <= 0.9998 {
        (size - 0.9914) / 0.0012
    } else {
        7.0
    };
    value.copysign(x)
}

/// The bits of a codeword in three words, position 0 lowest.
type Row = [u64; 3];

fn bit_of(row: &Row, position: usize) -> bool {
    row[position / 64] >> (position % 64) & 1 == 1
}

fn add(row: &mut Row, other: &Row) {
    for (word, other) in row.iter_mut().zip(other) {
        *word ^= other;
    }
}

fn row_of(bits: impl Iterator<Item = bool>) -> Row {
    let mut row = [0; 3];
    for (position, bit) in bits.enumerate() {
        row[position / 64] |= u64::from(bit) << (position % 64);
    }
    row
}

/// The codeword of each single message bit.
fn unit_codewords() -> &'static [Codeword] {
    static UNITS: OnceLock<Vec<Codeword>> = OnceLock::new();
    UNITS.get_or_init(|| {
        (0..MESSAGE_BITS)
            .map(|bit| encode_bits(1 << (MESSAGE_BITS - 1 - bit)))
            .collect()
    })
}

/// Ordered-statistics decoding of order 2: the nearest of the codewords that differ from the
/// hard decisions of the most reliable bits in one or two of them, and the number of bits in
/// which it differs.
fn ordered_statistics(sums: &Likelihoods, known: &Codeword) -> (Codeword, u32) {
    const SEARCHED_BEYOND: usize = 20;
    const TESTED: usize = 40;
    const MOST_TESTED_ERRORS: u32 = 10;

    // The positions, the most reliable first.
    let mut order: [usize; CODE_BITS] = std::array::from_fn(|bit| bit);
    order.sort_by(|&a, &b| sums[b].abs().total_cmp(&sums[a].abs()));
    let mut rows: Vec<Row> = unit_codewords()
        .iter()
        .map(|codeword| row_of(order.iter().map(|&bit| codeword[bit])))
        .collect();
    for step in 0..MESSAGE_BITS {
        let Some(column) =
            (step..MESSAGE_BITS + SEARCHED_BEYOND).find(|&column| bit_of(&rows[step], column))
        else {
            continue;
        };
        if column != step {
            for row in &mut rows {
                let differs = bit_of(row, step) != bit_of(row, column);
                if differs {
                    row[step / 64] ^= 1 << (step % 64);
                    row[column / 64] ^= 1 << (column % 64);
                }
            }
            order.swap(step, column);
        }
        let pivot = rows[step];
        for (index, row) in rows.iter_mut().enumerate() {
            if index != step && bit_of(row, step) {
                add(row, &pivot);
            }
        }
    }

    let hard = row_of(order.iter().map(|&bit| sums[bit] >= 0.0));
    let sizes: [f32; CODE_BITS] = std::array::from_fn(|position| sums[order[position]].abs());
    let is_known: [bool; CODE_BITS] = std::array::from_fn(|position| known[order[position]]);
    let distance_of = |row: &Row| -> f32 {
        (0..CODE_BITS)
            .filter(|&position| bit_of(row, position))
            .map(|position| sizes[position])
            .sum()
    };
    // Every row below is the difference from the hard decisions.
    let mut nearest = hard;
    for (position, row) in rows.iter().enumerate() {
        if bit_of(&hard, position) {
            add(&mut nearest, row);
        }
    }
    let start = nearest;
    let mut least = distance_of(&start);
    let tested = |row: &Row| -> u32 {
        const FIRST: usize = MESSAGE_BITS - 64;
        let low = row[1] >> FIRST;
        let high = row[2] & ((1 << (FIRST + TESTED - 64)) - 1);
        low.count_ones() + high.count_ones()
    };
    for first in (0..MESSAGE_BITS).rev() {
        if is_known[first] {
            continue;
        }
        let mut one = start;
        add(&mut one, &rows[first]);
        for second in (0..=first).rev() {
            let mut row = one;
            let mut flipped = 1;
            if second != first {
                if is_known[second] {
                    continue;
                }
                add(&mut row, &rows[second]);
                flipped = 2;
            }
            if tested(&row) + flipped <= MOST_TESTED_ERRORS {
                let distance = distance_of(&row);
                if distance < least {
                    least = distance;
                    nearest = row;
                }
            }
        }
    }
    let differing = nearest.iter().map(|word| word.count_ones()).sum();
    let mut codeword = [false; CODE_BITS];
    for (position, &bit) in order.iter().enumerate() {
        codeword[bit] = bit_of(&nearest, position) != bit_of(&hard, position);
    }
    (codeword, differing)
}

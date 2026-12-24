//! The signal maker of the tests: the audio of FT8 and FT4 transmissions in noise, made by parts 1
//! and 2 of docs/sysml/shared/Protocol.md, independently of the product's decoder.
//!
//! A transmission is the noise-free output of WSJT-X's ft8sim or ft4sim for its message, lowest
//! tone and DT, scaled to its level ('CL-007-06'): made in the single-precision order of
//! Protocol.md 2.7. The own tests of this module (fakes.rs) compare it with the vectors and the
//! WAV files of fixtures/transmit/, which those programs made.
//!
//! All audio is rounded to steps of 1/32768 of full scale, so that a WAV file of it holds exactly
//! the samples the product gets.

use std::collections::HashMap;
use std::f32::consts::PI as PI32;
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};

pub const RATE: usize = 12_000;
/// The steps of full scale.
pub const STEPS: f64 = 32_768.0;

/// A file of this repository.
pub fn repository_file(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

pub fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------------------------
// The message: a text and its 77 bits (Protocol.md 1).

const A38: &[u8] = b" 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ/";
const A42: &[u8] = b" 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
const NTOKENS: u32 = 2_063_592;
const MAX22: u32 = 4_194_304;

fn index(alphabet: &[u8], c: u8) -> Option<u64> {
    alphabet.iter().position(|a| *a == c).map(|i| i as u64)
}

/// The hash of a callsign in 10, 12 or 22 bits (Protocol.md 1.6.1).
pub fn hash(callsign: &str, bits: u32) -> u32 {
    let padded = format!("{callsign:<11}");
    let n8 = padded.bytes().take(11).fold(0u64, |n, c| {
        n * 38 + index(A38, c).unwrap_or_else(|| panic!("{callsign}"))
    });
    (n8.wrapping_mul(47_055_833_459) >> (64 - bits)) as u32
}

struct Bits(Vec<u8>);

impl Bits {
    fn put(&mut self, value: u128, width: u32) {
        assert!(value >> width == 0, "{value} in {width} bits");
        for n in (0..width).rev() {
            self.0.push((value >> n & 1) as u8);
        }
    }
    fn done(self) -> [u8; 77] {
        self.0.try_into().expect("77 bits")
    }
}

/// The n28 of a standard callsign (Protocol.md 1.3.2).
fn standard_call(call: &str) -> Option<u32> {
    let b = call.as_bytes();
    if !(3..=6).contains(&b.len()) || b[0] == b'Q' {
        return None;
    }
    let p = b.iter().rposition(u8::is_ascii_digit)?;
    let suffix = &b[p + 1..];
    if !(1..=2).contains(&p)
        || !(1..=3).contains(&suffix.len())
        || !suffix.iter().all(u8::is_ascii_uppercase)
        || !b[..p].iter().any(u8::is_ascii_uppercase)
    {
        return None;
    }
    let mut c = vec![b' '; 2 - p];
    c.extend_from_slice(b);
    c.resize(6, b' ');
    let a37 = &A38[..37];
    let a27 = |c: u8| match c {
        b' ' => Some(0),
        b'A'..=b'Z' => Some(u64::from(c - b'A') + 1),
        _ => None,
    };
    let mut n = index(a37, c[0])?;
    n = n * 36 + index(&A38[1..37], c[1])?;
    n = n * 10 + index(&A38[1..11], c[2])?;
    for c in &c[3..] {
        n = n * 27 + a27(*c)?;
    }
    Some(n as u32 + NTOKENS + MAX22)
}

fn bracketed(word: &str) -> Option<&str> {
    word.strip_prefix('<')?.strip_suffix('>')
}

/// A callsign of types 1 and 2: its n28 and its suffix.
fn call_with_suffix(word: &str) -> Option<(u32, Option<char>)> {
    if let Some(call) = bracketed(word) {
        return Some((NTOKENS + hash(call, 22), None));
    }
    for suffix in ['R', 'P'] {
        if let Some(call) = word.strip_suffix(&format!("/{suffix}")) {
            return Some((standard_call(call)?, Some(suffix)));
        }
    }
    Some((standard_call(word)?, None))
}

fn grid15(word: &str) -> Option<u32> {
    let b = word.as_bytes();
    let letters = |c: u8| (b'A'..=b'R').contains(&c).then(|| u32::from(c - b'A'));
    let digits = |c: u8| c.is_ascii_digit().then(|| u32::from(c - b'0'));
    if b.len() != 4 {
        return None;
    }
    Some(letters(b[0])? * 1800 + letters(b[1])? * 100 + digits(b[2])? * 10 + digits(b[3])?)
}

fn report15(word: &str) -> Option<u32> {
    if word.len() != 3 || !(word.starts_with('+') || word.starts_with('-')) {
        return None;
    }
    let db: i32 = word.parse().ok()?;
    let index = match db {
        -30..=50 => db + 35,
        -50..=-31 => db + 136,
        _ => return None,
    };
    Some(32_400 + index as u32)
}

/// Types 1 and 2 (Protocol.md 1.5.1).
fn standard_message(words: &[&str]) -> Option<[u8; 77]> {
    let mut words = words;
    let is_cq = words.first() == Some(&"CQ");
    let first = match words {
        ["CQ", word, _, ..]
            if word.len() <= 4
                && word.bytes().all(|c| c.is_ascii_uppercase())
                && standard_call(word).is_none() =>
        {
            let padded = format!("{word:>4}");
            let m = padded.bytes().fold(0, |m, c| {
                m * 27
                    + if c == b' ' {
                        0
                    } else {
                        u32::from(c - b'A') + 1
                    }
            });
            words = &words[2..];
            (1003 + m, None)
        }
        ["CQ", word, _, ..] if word.len() == 3 && word.bytes().all(|c| c.is_ascii_digit()) => {
            let n: u32 = word.parse().ok()?;
            words = &words[2..];
            (3 + n, None)
        }
        ["CQ", ..] | ["DE", ..] | ["QRZ", ..] => {
            let n = ["DE", "QRZ", "CQ"].iter().position(|w| *w == words[0])? as u32;
            words = &words[1..];
            (n, None)
        }
        [first, ..] => {
            let first = call_with_suffix(first)?;
            words = &words[1..];
            first
        }
        [] => return None,
    };
    let (second, tail) = words.split_first()?;
    if is_cq && bracketed(second).is_some() {
        return None;
    }
    let second = call_with_suffix(second)?;
    let hashed = |n28: u32| (NTOKENS..NTOKENS + MAX22).contains(&n28);
    if (hashed(first.0) || hashed(second.0)) && (first.1.is_some() || second.1.is_some()) {
        return None;
    }
    let (ack, g15) = match tail {
        [] => (0, 32_401),
        ["RRR"] if !is_cq => (0, 32_402),
        ["RR73"] if !is_cq => (0, 32_403),
        ["73"] if !is_cq => (0, 32_404),
        ["R", grid] if !is_cq => (1, grid15(grid)?),
        [word] => match (grid15(word), is_cq) {
            (Some(grid), _) => (0, grid),
            (None, true) => return None,
            (None, false) => match word.strip_prefix('R') {
                Some(report) => (1, report15(report)?),
                None => (0, report15(word)?),
            },
        },
        _ => return None,
    };
    let portable = first.1 == Some('P') || second.1 == Some('P');
    let mut bits = Bits(Vec::new());
    for (n28, suffix) in [first, second] {
        bits.put(n28.into(), 28);
        bits.put(suffix.is_some().into(), 1);
    }
    bits.put(ack, 1);
    bits.put(g15.into(), 15);
    bits.put(if portable { 2 } else { 1 }, 3);
    Some(bits.done())
}

/// Type 4 (Protocol.md 1.5.2).
fn nonstandard_message(words: &[&str]) -> Option<[u8; 77]> {
    let (hashed, full, flip, tail, cq) = match words {
        ["CQ", full] if full.len() >= 5 => (*full, *full, false, &[][..], true),
        [first, second, tail @ ..] => match (bracketed(first), bracketed(second)) {
            (Some(hashed), None) => (hashed, *second, false, tail, false),
            (None, Some(hashed)) => (hashed, *first, true, tail, false),
            _ => return None,
        },
        _ => return None,
    };
    if full.len() > 11 || standard_call(full).is_some() {
        return None;
    }
    let end = match tail {
        [] => 0,
        ["RRR"] => 1,
        ["RR73"] => 2,
        ["73"] => 3,
        _ => return None,
    };
    let c58 = format!("{full:>11}")
        .bytes()
        .try_fold(0u64, |n, c| Some(n * 38 + index(A38, c)?))?;
    let mut bits = Bits(Vec::new());
    bits.put(hash(hashed, 12).into(), 12);
    bits.put(c58.into(), 58);
    bits.put(flip.into(), 1);
    bits.put(end, 2);
    bits.put(cq.into(), 1);
    bits.put(4, 3);
    Some(bits.done())
}

/// Type 0.0 (Protocol.md 1.4.2).
fn free_text(text: &str) -> Option<[u8; 77]> {
    if text.is_empty() || text.len() > 13 {
        return None;
    }
    let v = format!("{text:>13}")
        .bytes()
        .try_fold(0u128, |v, c| Some(v * 42 + u128::from(index(A42, c)?)))?;
    let mut bits = Bits(Vec::new());
    bits.put(v, 71);
    bits.put(0, 6);
    Some(bits.done())
}

/// The maker's own packer: types 1, 2, 4 and 0.0. A text of another family stands in the vectors.
pub fn pack(text: &str) -> Option<[u8; 77]> {
    let words: Vec<&str> = text.split(' ').collect();
    standard_message(&words)
        .or_else(|| nonstandard_message(&words))
        .or_else(|| free_text(text))
}

/// A vector of fixtures/transmit/: its values by their names.
pub type Vector = HashMap<String, String>;

/// The vectors of a file of fixtures/transmit/: after "vectors" each value stands on a line of its
/// own.
pub fn vectors(file: &str) -> Vec<Vector> {
    let path = repository_file("fixtures/transmit").join(file);
    let text = read_text(&path);
    let (_, list) = text.split_once("\"vectors\": [").expect("the vectors");
    let mut vectors = Vec::new();
    let mut vector = Vector::new();
    for line in list.lines() {
        let line = line.trim().trim_end_matches(',');
        if line == "]" {
            break;
        } else if line == "}" {
            vectors.push(std::mem::take(&mut vector));
        } else if let Some((name, value)) = line.split_once(": ") {
            vector.insert(
                name.trim_matches('"').into(),
                value.trim_matches('"').into(),
            );
        }
    }
    assert!(!vectors.is_empty(), "{}", path.display());
    vectors
}

/// The 77 bits WSJT-X's ft8code gave, by the text given to it.
fn ft8code() -> &'static HashMap<String, [u8; 77]> {
    static BITS: OnceLock<HashMap<String, [u8; 77]>> = OnceLock::new();
    BITS.get_or_init(|| {
        vectors("ft8code-vectors.json")
            .into_iter()
            // A text ft8code does not pack has the type "*." and no bits of its own.
            .filter(|v| v["type"] != "*.")
            .map(|v| {
                let bits = digits(&v["bits77"]).try_into().expect("77 bits");
                (v["message"].clone(), bits)
            })
            .collect()
    })
}

pub fn digits(text: &str) -> Vec<u8> {
    text.bytes().map(|b| b - b'0').collect()
}

/// The 77 bits of a text: those of the vectors, else those of the maker's packer. 77 characters
/// `0` and `1` are the bits themselves, for a payload no text gives.
pub fn bits77(text: &str) -> [u8; 77] {
    if text.len() == 77 {
        return digits(text).try_into().expect("77 bits");
    }
    ft8code()
        .get(text)
        .copied()
        .or_else(|| pack(text))
        .unwrap_or_else(|| panic!("the signal maker does not pack {text:?}"))
}

// ---------------------------------------------------------------------------------------------
// The codeword and the tones (Protocol.md 2.2 to 2.6).

const RVEC: &str = "01001010010111101000100110110100101100001000101001111001010101011011111000101";

pub fn crc14(bits77: &[u8; 77]) -> [u8; 14] {
    let mut rest: u16 = 0;
    for bit in bits77.iter().copied().chain([0; 19]) {
        rest = rest << 1 | u16::from(bit);
        if rest & 0x4000 != 0 {
            rest ^= 0x6757;
        }
    }
    std::array::from_fn(|n| (rest >> (13 - n) & 1) as u8)
}

fn generator() -> &'static Vec<Vec<u8>> {
    static ROWS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let path = repository_file("fixtures/decoder/protocol-data/generator.dat");
        let text = read_text(&path);
        let rows: Vec<Vec<u8>> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.len() == 91 && l.bytes().all(|b| b == b'0' || b == b'1'))
            .map(digits)
            .collect();
        assert_eq!(rows.len(), 83, "{}", path.display());
        rows
    })
}

/// The 174 bits of the 77; with `wrong_crc` the checksum is wrong under a valid code.
pub fn codeword(bits77: &[u8; 77], wrong_crc: bool) -> Vec<u8> {
    let mut word = bits77.to_vec();
    word.extend(crc14(bits77));
    if wrong_crc {
        word[80] ^= 1;
        word[87] ^= 1;
    }
    let parity: Vec<u8> = generator()
        .iter()
        .map(|row| row.iter().zip(&word).fold(0, |sum, (g, w)| sum ^ (g & w)))
        .collect();
    word.extend(parity);
    word
}

/// The tones: FT8 79, FT4 the 103 without the ramp symbols.
pub fn tones(mode: OperatingMode, bits77: &[u8; 77], wrong_crc: bool) -> Vec<u8> {
    match mode {
        Ft8 => {
            const COSTAS: [u8; 7] = [3, 1, 4, 0, 6, 5, 2];
            const GRAY: [u8; 8] = [0, 1, 3, 2, 5, 6, 4, 7];
            let word = codeword(bits77, wrong_crc);
            let data: Vec<u8> = word
                .chunks(3)
                .map(|c| GRAY[usize::from(c[0] << 2 | c[1] << 1 | c[2])])
                .collect();
            [&COSTAS[..], &data[..29], &COSTAS, &data[29..], &COSTAS].concat()
        }
        Ft4 => {
            const GRAY: [u8; 4] = [0, 1, 3, 2];
            let rvec = digits(RVEC);
            let scrambled: [u8; 77] = std::array::from_fn(|n| bits77[n] ^ rvec[n]);
            let word = codeword(&scrambled, wrong_crc);
            let data: Vec<u8> = word
                .chunks(2)
                .map(|c| GRAY[usize::from(c[0] << 1 | c[1])])
                .collect();
            [
                &[0, 1, 3, 2],
                &data[..29],
                &[1, 0, 2, 3],
                &data[29..58],
                &[2, 3, 1, 0],
                &data[58..],
                &[3, 2, 0, 1],
            ]
            .concat()
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The waveform (Protocol.md 2.7).

/// The error function, by its power series near 0 and its continued fraction farther out.
fn erf(x: f64) -> f64 {
    let a = x.abs();
    let value = if a < 3.0 {
        let (mut term, mut sum) = (a, a);
        for n in 1..80 {
            term *= -a * a / f64::from(n);
            sum += term / f64::from(2 * n + 1);
        }
        2.0 / PI.sqrt() * sum
    } else {
        let mut f = 0.0;
        for n in (1..60).rev() {
            f = f64::from(n) / 2.0 / (a + f);
        }
        1.0 - (-a * a).exp() / PI.sqrt() / (a + f)
    };
    value.copysign(x)
}

/// Samples of a symbol.
pub fn symbol_samples(mode: OperatingMode) -> usize {
    match mode {
        Ft8 => 1920,
        Ft4 => 576,
    }
}

/// Samples of a transmission, in FT4 with its two ramp symbols.
pub fn transmission_samples(mode: OperatingMode) -> usize {
    match mode {
        Ft8 => 79 * 1920,
        Ft4 => 105 * 576,
    }
}

/// The samples from the nominal start of a transmission at DT 0 back to its first sample: in FT4
/// the nominal start is that of the first sync symbol, after the ramp.
fn lead_samples(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => 0,
        Ft4 => 576,
    }
}

pub fn tone_spacing_hz(mode: OperatingMode) -> f64 {
    RATE as f64 / symbol_samples(mode) as f64
}

/// The samples of one transmission at full amplitude, in WSJT-X's single-precision order.
pub fn waveform(mode: OperatingMode, tones: &[u8], lowest_tone_hz: f64) -> Vec<f32> {
    let n = symbol_samples(mode);
    let bt = match mode {
        Ft8 => 2.0,
        Ft4 => 1.0,
    };
    let two_pi = 2.0 * PI32;
    let kappa = PI32 * (2.0 / 2f32.ln()).sqrt();
    let pulse: Vec<f32> = (1..=3 * n)
        .map(|i| {
            let t = (i as f32 - 1.5 * n as f32) / n as f32;
            let edge = |t: f32| erf(f64::from(kappa * bt * t)) as f32;
            0.5 * (edge(t + 0.5) - edge(t - 0.5))
        })
        .collect();
    let peak = two_pi / n as f32;
    let symbols = tones.len();
    let mut steps = vec![0f32; (symbols + 2) * n];
    for (j, tone) in tones.iter().enumerate() {
        for (m, p) in pulse.iter().enumerate() {
            steps[j * n + m] += peak * p * f32::from(*tone);
        }
    }
    if mode == Ft8 {
        for m in 0..2 * n {
            steps[m] += peak * f32::from(tones[0]) * pulse[n + m];
            steps[symbols * n + m] += peak * f32::from(tones[symbols - 1]) * pulse[m];
        }
    }
    let carrier = two_pi * lowest_tone_hz as f32 * (1.0 / RATE as f32);
    let (first, length, ramp) = match mode {
        Ft8 => (n, symbols * n, n / 8),
        Ft4 => (0, (symbols + 2) * n, n),
    };
    let mut phase = 0f32;
    let mut wave = Vec::with_capacity(length);
    for k in 0..length {
        wave.push(match mode {
            Ft8 => {
                let entry = (phase * 65_536.0 / two_pi) as usize % 65_536;
                (entry as f32 * two_pi / 65_536.0).sin()
            }
            Ft4 => phase.cos(),
        });
        phase = (phase + (steps[first + k] + carrier)) % two_pi;
    }
    for i in 0..ramp {
        let angle = two_pi * i as f32 / (2.0 * ramp as f32);
        wave[i] *= (1.0 - angle.cos()) / 2.0;
        wave[length - ramp + i] *= (1.0 + angle.cos()) / 2.0;
    }
    wave
}

// ---------------------------------------------------------------------------------------------
// The audio.

/// The generator of the noise: xoshiro256++ seeded by splitmix64, and the polar form of two
/// normal values. Fixed, so that the samples are the same at every run.
pub struct Noise {
    state: [u64; 4],
    spare: Option<f64>,
    std_dev: f64,
}

impl Noise {
    /// White Gaussian noise of this standard deviation, of full scale.
    pub fn new(std_dev: f64, seed: u64) -> Noise {
        let mut z = seed;
        let state = std::array::from_fn(|_| {
            z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut x = z;
            x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^ x >> 31
        });
        Noise {
            state,
            spare: None,
            std_dev,
        }
    }

    fn uniform(&mut self) -> f64 {
        let s = &mut self.state;
        let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        // In (0, 1].
        ((result >> 11) + 1) as f64 / (1u64 << 53) as f64
    }

    pub fn sample(&mut self) -> f64 {
        if let Some(spare) = self.spare.take() {
            return spare * self.std_dev;
        }
        let radius = (-2.0 * self.uniform().ln()).sqrt();
        let (sin, cos) = (2.0 * PI * self.uniform()).sin_cos();
        self.spare = Some(radius * sin);
        radius * cos * self.std_dev
    }
}

/// The standard deviation of the noise of a test that needs no other.
pub const NOISE: f64 = 0.01;

/// The amplitude of a signal whose power is `snr_db` over the power of this noise in 2500 Hz.
pub fn amplitude(snr_db: f64, std_dev: f64) -> f64 {
    (2.0 * 10f64.powf(snr_db / 10.0) * std_dev * std_dev * 2500.0 / (RATE as f64 / 2.0)).sqrt()
}

/// One transmission.
#[derive(Debug, Clone)]
pub struct Signal {
    pub text: String,
    pub hz: f64,
    pub dt: f64,
    /// Its level over the noise NOISE; with `amplitude` that amplitude.
    pub snr_db: f64,
    pub amplitude: Option<f64>,
    pub wrong_crc: bool,
    /// Of the 21 sync symbols of FT8 only 9 have their tone.
    pub bad_sync: bool,
}

/// This text at this lowest tone, loud and at DT 0.
pub fn signal(text: &str, hz: f64) -> Signal {
    Signal {
        text: text.into(),
        hz,
        dt: 0.0,
        snr_db: 0.0,
        amplitude: None,
        wrong_crc: false,
        bad_sync: false,
    }
}

impl Signal {
    pub fn dt(mut self, dt: f64) -> Self {
        self.dt = dt;
        self
    }
    pub fn snr(mut self, db: f64) -> Self {
        self.snr_db = db;
        self
    }
    pub fn amplitude(mut self, amplitude: f64) -> Self {
        self.amplitude = Some(amplitude);
        self
    }
    /// Nobody can decode it: its checksum is wrong under a valid code.
    pub fn undecodable(mut self) -> Self {
        self.wrong_crc = true;
        self
    }
}

/// An FT8 period in which WSJT-X's decoder reads `CQ PJ4/K1ABC` with 9 of its 21 sync symbols
/// right. With the burst before the signal the noise it reckons is so high that the SNR falls
/// below -25 dB, and it rejects the message (Protocol.md 3.1.3, 3.5.8).
pub fn weak_and_badly_synchronized(burst: bool) -> Vec<f32> {
    let mut mix = Mix::noise(period_samples(Ft8), NOISE, 960);
    if burst {
        let mut noise = Noise::new(0.2, 961);
        for y in &mut mix.0[..144 * RATE / 100] {
            *y += noise.sample();
        }
    }
    let cq = Signal {
        bad_sync: true,
        ..signal("CQ PJ4/K1ABC", 1503.0).dt(1.04).snr(-14.0)
    };
    mix.add(Ft8, 0, &cq);
    mix.audio()
}

/// The period after it, in which a message names PJ4/K1ABC by its hash.
pub fn after_weak_and_badly_synchronized() -> Vec<f32> {
    period(Ft8, &[signal("W9XYZ <PJ4/K1ABC> -11", 900.0)], 962)
}

/// The samples of a period.
pub fn period_samples(mode: OperatingMode) -> usize {
    match mode {
        Ft8 => 15 * RATE,
        Ft4 => 15 * RATE / 2,
    }
}

/// Audio being mixed, sample by sample from its start.
pub struct Mix(pub Vec<f64>);

impl Mix {
    pub fn silence(samples: usize) -> Mix {
        Mix(vec![0.0; samples])
    }

    pub fn noise(samples: usize, std_dev: f64, seed: u64) -> Mix {
        let mut noise = Noise::new(std_dev, seed);
        Mix((0..samples).map(|_| noise.sample()).collect())
    }

    /// Adds the signal of a period that starts at this sample; what lies outside is cut.
    pub fn add(&mut self, mode: OperatingMode, period_start: i64, signal: &Signal) {
        let mut tones = tones(mode, &bits77(&signal.text), signal.wrong_crc);
        if signal.bad_sync {
            assert_eq!(mode, Ft8);
            for symbol in [0, 36, 72].iter().flat_map(|a| [0, 2, 4, 6].map(|n| a + n)) {
                tones[symbol] = (tones[symbol] + 4) % 8;
            }
        }
        let wave = waveform(mode, &tones, signal.hz);
        let level = signal
            .amplitude
            .unwrap_or_else(|| amplitude(signal.snr_db, NOISE));
        // Both modes have their nominal start at 0.5 s (Protocol.md 2.8).
        let start = period_start + ((0.5 + signal.dt) * RATE as f64).round() as i64;
        for (k, x) in (start - lead_samples(mode)..).zip(wave) {
            if let Some(y) = usize::try_from(k).ok().and_then(|k| self.0.get_mut(k)) {
                *y += level * f64::from(x);
            }
        }
    }

    /// Adds a steady sine from its phase 0 at sample 0.
    pub fn add_sine(&mut self, hz: f64, amplitude: f64) {
        for (n, y) in self.0.iter_mut().enumerate() {
            *y += amplitude * (2.0 * PI * hz * n as f64 / RATE as f64).sin();
        }
    }

    /// The audio in whole steps of full scale.
    pub fn audio(self) -> Vec<f32> {
        self.0
            .into_iter()
            .map(|x| {
                let step = (x * STEPS).round();
                assert!(step.abs() < STEPS, "beyond full scale");
                (step / STEPS) as f32
            })
            .collect()
    }
}

/// The audio of one period of these signals in noise of NOISE.
pub fn period(mode: OperatingMode, signals: &[Signal], seed: u64) -> Vec<f32> {
    let mut mix = Mix::noise(period_samples(mode), NOISE, seed);
    for s in signals {
        mix.add(mode, 0, s);
    }
    mix.audio()
}

/// The audio of one period of these signals without noise; each has its amplitude.
pub fn clean_period(mode: OperatingMode, signals: &[Signal]) -> Vec<f32> {
    let mut mix = Mix::silence(period_samples(mode));
    for s in signals {
        assert!(s.amplitude.is_some(), "without noise a level has no SNR");
        mix.add(mode, 0, s);
    }
    mix.audio()
}

/// Noise of NOISE.
pub fn noise(samples: usize, seed: u64) -> Vec<f32> {
    Mix::noise(samples, NOISE, seed).audio()
}

// ---------------------------------------------------------------------------------------------
// WAV files: mono, 16 bits, 12000 samples per second.

pub fn read_wav(path: &Path) -> Vec<i16> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(&bytes[..4], b"RIFF", "{}", path.display());
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut at = 12;
    loop {
        let (name, size) = (&bytes[at..at + 4], word(at + 4));
        let body = at + 8;
        if name == b"fmt " {
            assert_eq!(bytes[body..body + 4], [1, 0, 1, 0], "mono, whole numbers");
            assert_eq!(word(body + 4), RATE, "{}", path.display());
            assert_eq!(bytes[body + 14], 16, "16 bits");
        }
        if name == b"data" {
            let end = (body + size).min(bytes.len());
            return bytes[body..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
        }
        at = body + size + size % 2;
    }
}

/// The samples of a WAV file as the slice audio gives them.
pub fn wav_audio(path: &Path) -> Vec<f32> {
    read_wav(path)
        .into_iter()
        .map(|s| f32::from(s) / STEPS as f32)
        .collect()
}

pub fn write_wav(path: &Path, audio: &[f32]) {
    let data = audio.len() as u32 * 2;
    let rate = RATE as u32;
    let mut bytes = Vec::with_capacity(44 + audio.len() * 2);
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16u32.to_le_bytes());
    bytes.extend([1, 0, 1, 0]);
    bytes.extend(rate.to_le_bytes());
    bytes.extend((rate * 2).to_le_bytes());
    bytes.extend([2, 0, 16, 0]);
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for x in audio {
        bytes.extend(((f64::from(*x) * STEPS) as i16).to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

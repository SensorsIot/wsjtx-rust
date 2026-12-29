//! TC-010-055 "Invented messages sent and received".
//!
//! The real Transmit makes the audio of each message and the real Receive of another station reads
//! it, many messages in one period. A message is made from its number, so every run sends the same
//! ones. One that does not come back is cut down until nothing about it can be made simpler.
//!
//! The forms are those of the QSO ('CL-010-12') in the words of docs/reference/Protocol.md 1.5,
//! written here anew, so that a fault in the QSO's own message maker does not hide itself.

mod common;
#[path = "../../receive/tests/common/mod.rs"]
mod receiving;

use std::collections::{HashMap, HashSet};

use common::*;
use receiving::corpus::on_all_processors;
use receiving::signal::{hash, period_samples, Mix, RATE, STEPS};
use wsjt_rust_qso::signal_report_range::{MAXIMUM_DB, MINIMUM_DB};
use wsjt_rust_qso::PeriodParity;
use wsjt_rust_receive::{Activity, PackedText};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_transmit::tx_offset_range::{MAXIMUM_HZ, MINIMUM_HZ};

const MESSAGES: u64 = 3200;

const RULE: &str = "what a station sends, another station receives with the same text";

/// The noise of a period, in steps of full scale: FT4 loses messages in pure silence.
const NOISE_STEPS: f64 = 30.0;

// ---------------------------------------------------------------------------------------------
// A message.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Says {
    Cq,
    Grid,
    Exchange,
    RogerExchange,
    Rrr,
    Rr73,
    SeventyThree,
}

use Says::*;

const ALL_SAYS: [Says; 7] = [Cq, Grid, Exchange, RogerExchange, Rrr, Rr73, SeventyThree];

/// Those a station sends CQ in; the Hound sends none.
const CALLING: [Activity; 7] = [
    Activity::None,
    Activity::NaVhf,
    Activity::EuVhf,
    Activity::WwDigi,
    Activity::ArrlDigi,
    Activity::FieldDay,
    Activity::Rtty,
];

/// Some ARRL sections, and multipliers of the RTTY Roundup (Protocol.md 1.2).
const SECTIONS: [&str; 6] = ["AB", "EMA", "WMA", "NB", "DX", "WI"];
const MULTIPLIERS: [&str; 6] = ["AL", "ON", "PEI", "ZL", "CT", "X01"];

/// The callsigns a message is cut down to, the simplest first: usual, with each addition,
/// compound, special.
const PLAIN_TO: [&str; 5] = ["K1ABC", "K1ABC/P", "K1ABC/R", "PJ4/K1ABC", "YW18FIFA"];
const PLAIN_FROM: [&str; 5] = ["W9XYZ", "W9XYZ/P", "W9XYZ/R", "PJ4/W9XYZ", "TM100ABC"];

#[derive(Debug, Clone, PartialEq)]
struct Message {
    number: u64,
    mode: OperatingMode,
    /// The sender's.
    activity: Activity,
    to: String,
    from: String,
    says: Says,
    grid: String,
    /// The report, or what the contest sends in its place, without the R.
    exchange: String,
    /// "TU; " to the station before.
    thanks: bool,
}

/// The callsign without /P or /R.
fn base(callsign: &str) -> &str {
    let base = callsign.strip_suffix("/P");
    base.or_else(|| callsign.strip_suffix("/R"))
        .unwrap_or(callsign)
}

/// Whether a callsign, but for /P or /R, is a standard one (Protocol.md 1.3.1).
fn is_standard(callsign: &str) -> bool {
    let call = base(callsign);
    let digit = call.rfind(|c: char| c.is_ascii_digit());
    call.len() <= 6
        && !call.contains('/')
        && digit.is_some_and(|at| (1..=2).contains(&at) && (1..=3).contains(&(call.len() - at - 1)))
}

/// Whether the QSO has messages for these two callsigns (Protocol.md 1.5.1, 1.5.5 to 1.5.7).
fn can_work(activity: Activity, to: &str, from: &str) -> bool {
    let added = |callsign: &str| base(callsign).len() < callsign.len();
    let fit = match (is_standard(to), is_standard(from)) {
        (true, true) => !added(to) || !added(from) || to.ends_with("/P") == from.ends_with("/P"),
        (true, false) => !added(to),
        (false, true) => !added(from),
        (false, false) => false,
    };
    let of_contest = |callsign: &str| is_standard(callsign) || callsign.contains('/');
    fit && match activity {
        Activity::EuVhf => from.len() <= 11 && to.len() + from.len() <= 16,
        Activity::FieldDay | Activity::Rtty => of_contest(to) && of_contest(from),
        _ => true,
    }
}

impl Message {
    /// The text the QSO asks to send.
    fn text(&self) -> String {
        let Message {
            to,
            from,
            grid,
            exchange,
            ..
        } = self;
        // The nonstandard callsign is hashed beside a grid or an exchange, else the other one.
        let (with_exchange, with_word) = match (is_standard(to), is_standard(from)) {
            (true, true) => (format!("{to} {from}"), format!("{to} {from}")),
            (false, _) => (format!("<{to}> {from}"), format!("{to} <{from}>")),
            (true, false) => (format!("{to} <{from}>"), format!("<{to}> {from}")),
        };
        let callsigns = match self.activity {
            Activity::EuVhf => format!("<{to}> <{from}>"),
            Activity::FieldDay | Activity::Rtty => format!("{to} {from}"),
            _ => with_exchange.clone(),
        };
        let roger = match self.activity {
            Activity::None | Activity::Hound => "R",
            _ => "R ",
        };
        let word = match self.activity {
            Activity::None | Activity::Hound => "",
            Activity::NaVhf | Activity::EuVhf | Activity::ArrlDigi => "TEST ",
            Activity::WwDigi => "WW ",
            Activity::FieldDay => "FD ",
            Activity::Rtty => "RU ",
        };
        let thanks = if self.thanks { "TU; " } else { "" };
        match self.says {
            Cq if is_standard(from) => format!("CQ {word}{from} {grid}"),
            Cq => format!("CQ {from}"),
            Grid if is_standard(from) => format!("{with_exchange} {grid}"),
            Grid => with_word,
            Exchange => format!("{callsigns} {exchange}"),
            RogerExchange => format!("{thanks}{callsigns} {roger}{exchange}"),
            Rrr => format!("{with_word} RRR"),
            Rr73 => format!("{with_word} RR73"),
            SeventyThree => format!("{with_word} 73"),
        }
    }

    fn callsigns(&self) -> Vec<&str> {
        match self.says {
            Cq => vec![&self.from],
            _ => vec![&self.to, &self.from],
        }
    }

    /// Whether FT8 gives it only under an activity (Protocol.md 3.1.3): "/R" stands anywhere in it,
    /// also in PJ4/R1ABC, and it is no message of type 4, which alone has a nonstandard callsign in
    /// full.
    fn needs_activity(&self) -> bool {
        let text = self.text();
        let in_full = |callsign: &&str| text.split(' ').any(|word| word == *callsign);
        let mut nonstandard = self.callsigns().into_iter().filter(|c| !is_standard(c));
        text.contains("/R") && !nonstandard.any(|callsign| in_full(&callsign))
    }

    /// The activity in force at the station that reads it ('CL-010-52'): the sender's, but no
    /// Hound, and a contest where FT8 gives the message only under an activity.
    fn read_under(&self) -> Activity {
        let no_activity = matches!(self.activity, Activity::None | Activity::Hound);
        match self.activity {
            _ if no_activity && self.mode == Ft8 && self.needs_activity() => Activity::NaVhf,
            Activity::Hound => Activity::None,
            activity => activity,
        }
    }

    /// Whether the QSO makes such a message.
    fn exists(&self) -> bool {
        let hound = self.mode == Ft8 && matches!(self.says, Grid | RogerExchange);
        can_work(self.activity, &self.to, &self.from)
            && (self.activity != Activity::Hound || hound)
            && (!self.thanks || self.says == RogerExchange)
    }
}

/// The text without the angle brackets of a hashed callsign, the only thing that may differ.
fn plain(text: &str) -> String {
    text.replace(['<', '>'], "")
}

// ---------------------------------------------------------------------------------------------
// A message invented.

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }
    fn percent(&mut self, n: u64) -> bool {
        self.below(100) < n
    }
    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len() as u64) as usize]
    }
    /// So many of these characters.
    fn some(&mut self, of: &str, count: u64) -> String {
        (0..count)
            .map(|_| char::from(self.one(of.as_bytes())))
            .collect()
    }
    fn letters(&mut self, count: u64) -> String {
        self.some("ABCDEFGHIJKLMNOPQRSTUVWXYZ", count)
    }
    fn digits(&mut self, count: u64) -> String {
        self.some("0123456789", count)
    }
    /// A letter a callsign can begin with.
    fn first_letter(&mut self) -> String {
        self.some("ABCDEFGHIJKLMNOPRSTUVWXYZ", 1)
    }

    fn grid(&mut self) -> String {
        self.some("ABCDEFGHIJKLMNOPQR", 2) + &self.digits(2)
    }

    fn standard_callsign(&mut self) -> String {
        let prefix = match self.below(6) {
            0 | 1 => self.first_letter(),
            2 | 3 => self.first_letter() + &self.letters(1),
            4 => self.digits(1) + &self.letters(1),
            _ => self.first_letter() + &self.digits(1),
        };
        let area = self.digits(1);
        let count = self.one(&[1, 2, 2, 3, 3, 3]);
        prefix + &area + &self.letters(count)
    }

    fn compound_callsign(&mut self) -> String {
        loop {
            let call = self.standard_callsign();
            let compound = match self.percent(50) {
                true => {
                    let prefix = ["F", "DL", "PJ4", "EA8", "VP2E", "9A", "KH6"];
                    format!("{}/{call}", self.one(&prefix))
                }
                false => {
                    let suffix = ["MM", "QRP", "M", "AM", "A", "7", "LH"];
                    format!("{call}/{}", self.one(&suffix))
                }
            };
            // The most a message can carry (Protocol.md 1.4.3).
            if compound.len() <= 11 {
                return compound;
            }
        }
    }

    /// One without a slash that is no standard callsign, such as YW18FIFA, of 6 to 11 characters.
    fn special_callsign(&mut self) -> String {
        let prefix = self.first_letter() + &self.letters(1);
        let (digits, letters) = match self.percent(70) {
            true => (2 + self.below(3), 2 + self.below(4)),
            false => (1, 4 + self.below(3)),
        };
        prefix + &self.digits(digits) + &self.letters(letters)
    }

    fn callsign(&mut self) -> String {
        match self.below(10) {
            0..=4 => self.standard_callsign(),
            5 => self.standard_callsign() + "/P",
            6 => self.standard_callsign() + "/R",
            7..=8 => self.compound_callsign(),
            _ => self.special_callsign(),
        }
    }

    fn report(&mut self) -> i32 {
        MINIMUM_DB + self.below((MAXIMUM_DB - MINIMUM_DB + 1) as u64) as i32
    }

    fn exchange(&mut self, activity: Activity, report_db: i32) -> String {
        // The digit of a contest's report: 2 to 9 (Protocol.md 1.5.6, 1.5.7).
        let strength = 2 + self.below(8);
        match activity {
            Activity::None | Activity::Hound => format!("{report_db:+03}"),
            Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi => self.grid(),
            Activity::FieldDay => {
                let (transmitters, class) = (1 + self.below(32), self.some("ABCDEF", 1));
                format!("{transmitters}{class} {}", self.one(&SECTIONS))
            }
            Activity::Rtty if self.percent(50) => {
                format!("5{strength}9 {:04}", 1 + self.below(7999))
            }
            Activity::Rtty => format!("5{strength}9 {}", self.one(&MULTIPLIERS)),
            Activity::EuVhf => {
                let (serial, grid) = (1 + self.below(2047), self.grid());
                let square = self.some("ABCDEFGHIJKLMNOPQRSTUVWX", 2);
                format!("5{strength}{serial:04} {grid}{square}")
            }
        }
    }
}

fn invent(number: u64) -> Message {
    let mut dice = Dice(number.wrapping_mul(0xD134_2543_DE82_EF95));
    let reports = (MAXIMUM_DB - MINIMUM_DB + 1) as u64;
    // The first messages are every report without and with R, in both modes.
    let sweep = number - 1;
    let is_report = sweep < 4 * reports;
    let mode = match is_report {
        true if sweep < 2 * reports => Ft8,
        // Fewer than half, as FT8 takes the decoder ten times as long.
        false if dice.percent(35) => Ft8,
        _ => Ft4,
    };
    let activity = match dice.below(12) {
        _ if is_report => Activity::None,
        n @ 0..=6 => CALLING[n as usize],
        7 if mode == Ft8 => Activity::Hound,
        _ => Activity::None,
    };
    let says = match activity {
        _ if is_report && (sweep / reports).is_multiple_of(2) => Exchange,
        _ if is_report => RogerExchange,
        Activity::Hound => dice.one(&[Grid, RogerExchange]),
        _ => dice.one(&ALL_SAYS),
    };
    let report_db = match is_report {
        true => MINIMUM_DB + (sweep % reports) as i32,
        false => dice.report(),
    };
    let (to, from) = loop {
        let (to, from) = (dice.callsign(), dice.callsign());
        if can_work(activity, &to, &from) && are_apart(&to, &from) {
            break (to, from);
        }
    };
    let may_thank = mode == Ft4 && activity == Activity::Rtty && says == RogerExchange;
    Message {
        number,
        mode,
        activity,
        to,
        from,
        says,
        grid: dice.grid(),
        exchange: dice.exchange(activity, report_db),
        thanks: may_thank && dice.percent(50),
    }
}

// ---------------------------------------------------------------------------------------------
// The periods.

/// A message and its Tx offset.
#[derive(Debug, Clone, PartialEq)]
struct Sent {
    hz: i64,
    message: Message,
}

/// One period: messages of one OperatingMode, read under one activity, that of the first.
#[derive(Clone)]
struct Period {
    noise: u64,
    sent: Vec<Sent>,
}

/// The Tx offsets of a period: both ends of the range, and between them one after the other as
/// close as the decoder still reads them all, moved by `shift` from period to period.
fn offsets(mode: OperatingMode, shift: i64) -> Vec<i64> {
    let spacing = spacing_hz(mode);
    let first = MINIMUM_HZ + spacing + shift % spacing;
    let between = (first..=MAXIMUM_HZ - spacing).step_by(spacing as usize);
    [MINIMUM_HZ, MAXIMUM_HZ]
        .into_iter()
        .chain(between)
        .collect()
}

fn spacing_hz(mode: OperatingMode) -> i64 {
    match mode {
        Ft8 => 50,
        Ft4 => 100,
    }
}

/// The 12-bit hashes Receive learns of these callsigns: also that of one before its /P or /R.
fn hashes(callsigns: &[&str]) -> HashSet<u32> {
    let callsigns = callsigns.iter();
    callsigns
        .flat_map(|callsign| [hash(callsign, 12), hash(base(callsign), 12)])
        .collect()
}

/// The hashes no message uses: of the reader's callsign and of the one the decoder itself learns.
fn taken_hashes() -> HashSet<u32> {
    hashes(&[OWN, "KA1ABC"])
}

/// Whether a message can name both callsigns: Receive tells two of one hash not apart (Protocol.md
/// 1.6.3).
fn are_apart(to: &str, from: &str) -> bool {
    let (to, from) = (hashes(&[to]), hashes(&[from]));
    to.is_disjoint(&from) && taken_hashes().is_disjoint(&(&to | &from))
}

/// The messages in as few periods as hold them. No two in a period have callsigns of one hash.
fn in_periods(messages: Vec<Message>) -> Vec<Period> {
    let mut groups: HashMap<(OperatingMode, Activity), Vec<Message>> = HashMap::new();
    let mut order = Vec::new();
    for message in messages {
        let group = (message.mode, message.read_under());
        if !groups.contains_key(&group) {
            order.push(group);
        }
        groups.entry(group).or_default().push(message);
    }
    let mut periods: Vec<Period> = Vec::new();
    for group in order {
        let mut waiting = groups.remove(&group).unwrap_or_default();
        while !waiting.is_empty() {
            let noise = periods.len() as u64;
            let mut free = offsets(group.0, noise as i64 * 7).into_iter();
            let mut known = taken_hashes();
            let mut sent = Vec::new();
            let mut later = Vec::new();
            for message in waiting {
                let hashes = hashes(&message.callsigns());
                let is_apart = hashes.is_disjoint(&known);
                match is_apart.then(|| free.next()).flatten() {
                    Some(hz) => {
                        known.extend(hashes);
                        sent.push(Sent { hz, message });
                    }
                    None => later.push(message),
                }
            }
            waiting = later;
            periods.push(Period { noise, sent });
        }
    }
    periods
}

// ---------------------------------------------------------------------------------------------
// A period sent and received.

/// The samples the real Transmit gives for a message, or why there are none.
fn transmitted(sent: &Sent) -> Result<Vec<f32>, String> {
    let mode = sent.message.mode;
    let mut b = Bench::at_start(mode, Some(sent.hz));
    b.tell(|t| t.slice_live_changed(true));
    b.tell(|t| t.own_parity_changed(PeriodParity::Even));
    b.tell(|t| t.transmit_allowed_changed(true));
    b.message(&sent.message.text());
    b.to(0);
    b.approve(0);
    b.to(audio_delay_ms(mode));
    let waveform = b.waveforms().pop();
    let refusal = b.transmit.refusal();
    waveform
        .map(|waveform| waveform.samples)
        .ok_or_else(|| format!("Transmit does not send it: {refusal:?}"))
}

/// The messages of a period that do not come back, each with what came instead.
fn lost(period: &Period) -> Vec<(usize, String)> {
    let Some(first) = period.sent.first() else {
        return Vec::new();
    };
    let (mode, activity) = (first.message.mode, first.message.read_under());
    let samples = period_samples(of_receive(mode));
    let mut mix = Mix::noise(samples, NOISE_STEPS / STEPS, period.noise);
    let level = 0.9 / period.sent.len() as f64;
    let start = audio_delay_ms(mode) as usize * RATE / 1000;
    let mut lost = Vec::new();
    let mut on_air = Vec::new();
    for (n, sent) in period.sent.iter().enumerate() {
        match transmitted(sent) {
            Ok(waveform) => {
                // The radio takes 48000 samples a second and gives 12000.
                let heard = waveform.iter().step_by(4);
                for (sample, x) in mix.0[start..].iter_mut().zip(heard) {
                    *sample += level * f64::from(*x);
                }
                on_air.push((n, plain(&sent.message.text())));
            }
            Err(why) => lost.push((n, why)),
        }
    }

    let mut b = receiving::Bench::at_t0(|w| {
        w.mode = of_receive(mode);
        w.activity = activity;
    });
    // The reader has heard each callsign in full before.
    for callsign in period.sent.iter().flat_map(|s| s.message.callsigns()) {
        let text = format!("CQ {callsign}");
        b.receive.packed_text(PackedText { text });
    }
    b.feed(&mix.audio());
    let received = b.texts();
    let texts: HashSet<String> = received.iter().map(|text| plain(text)).collect();
    for (n, text) in on_air {
        if !texts.contains(&text) {
            lost.push((n, format!("Receive gives {received:?}")));
        }
    }
    lost
}

// ---------------------------------------------------------------------------------------------
// A message cut down.

/// What came in place of the first message of a period; none where it comes back.
fn first_lost(period: &Period) -> Option<String> {
    let lost = lost(period);
    lost.into_iter().find(|(n, _)| *n == 0).map(|(_, why)| why)
}

/// The message with each one thing about it made simpler.
fn simpler(sent: &Sent) -> Vec<Sent> {
    let mut all = Vec::new();
    let mut with = |make: &dyn Fn(&mut Sent)| {
        let mut simpler = sent.clone();
        make(&mut simpler);
        if simpler != *sent && simpler.message.exists() {
            all.push(simpler);
        }
    };
    with(&|s| s.hz = 1500);
    with(&|s| {
        if s.message.activity != Activity::None {
            s.message.activity = Activity::None;
            s.message.exchange = "+00".into();
            s.message.thanks = false;
        }
    });
    for says in ALL_SAYS {
        if says == sent.message.says {
            break;
        }
        with(&|s| {
            s.message.says = says;
            s.message.thanks = false;
        });
    }
    for to in PLAIN_TO.iter().take_while(|to| **to != sent.message.to) {
        with(&|s| s.message.to = to.to_string());
    }
    let from_now = &sent.message.from;
    for from in PLAIN_FROM.iter().take_while(|from| *from != from_now) {
        with(&|s| s.message.from = from.to_string());
    }
    with(&|s| s.message.grid = "AA00".into());
    let exchange = match sent.message.activity {
        Activity::None | Activity::Hound => "+00",
        Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi => "AA00",
        Activity::FieldDay => "1A CT",
        Activity::Rtty => "599 CT",
        Activity::EuVhf => "590001 AA00AA",
    };
    with(&|s| s.message.exchange = exchange.into());
    with(&|s| s.message.thanks = false);
    all
}

/// The period cut down to what its first message needs to be lost, and that message to the simplest
/// one that still is.
fn cut_down(mut period: Period) -> Period {
    let is_lost = |period: &Period| first_lost(period).is_some();
    let mut several = period.sent.len() - 1;
    while several > 0 {
        let mut at = 1;
        while at < period.sent.len() {
            let mut less = period.clone();
            less.sent.drain(at..(at + several).min(period.sent.len()));
            match is_lost(&less) {
                true => period = less,
                false => at += several,
            }
        }
        several /= 2;
    }
    loop {
        let less = simpler(&period.sent[0]).into_iter().map(|sent| {
            let mut less = period.clone();
            less.sent[0] = sent;
            less
        });
        let mut less = less.filter(is_first_apart);
        match less.find(is_lost) {
            Some(less) => period = less,
            None => return period,
        }
    }
}

/// Whether the first message of a period keeps the distance and the hashes the plan gives all: on
/// another one's place it would be lost for that alone.
fn is_first_apart(period: &Period) -> bool {
    let first = &period.sent[0];
    let known = hashes(&first.message.callsigns());
    period.sent[1..].iter().all(|other| {
        (other.hz - first.hz).abs() >= spacing_hz(first.message.mode)
            && known.is_disjoint(&hashes(&other.message.callsigns()))
    })
}

fn in_words(sent: &Sent) -> String {
    let mode = match sent.message.mode {
        Ft8 => "FT8",
        Ft4 => "FT4",
    };
    let (text, hz) = (sent.message.text(), sent.hz);
    format!("\"{text}\" in {mode} at {hz} Hz")
}

/// The first message that is lost, cut down. `lost`: the period and the place in it of each.
fn report(periods: &[Period], lost: &[(usize, usize)]) -> String {
    let number = |(period, n): &(usize, usize)| periods[*period].sent[*n].message.number;
    let first = lost.iter().min_by_key(|place| number(place));
    let (at, n) = *first.expect("a message that is lost");
    let mut period = periods[at].clone();
    period.sent.swap(0, n);
    let whole = in_words(&period.sent[0]);
    let period = cut_down(period);
    let what = first_lost(&period).unwrap_or("not seen again".into());
    let (sent, others) = (&period.sent[0], &period.sent[1..]);
    let others: Vec<String> = others.iter().map(in_words).collect();
    let others = match others.is_empty() {
        true => String::new(),
        false => format!("\n  only together with {}", others.join(", ")),
    };
    format!(
        "BROKEN RULE: {RULE}\n\
         by {} of {MESSAGES} messages; the first, message {}, {whole}, cut down:\n  \
         {}, read under Activity::{:?}{others}\n  => {what}\n",
        lost.len(),
        sent.message.number,
        in_words(sent),
        sent.message.read_under(),
    )
}

// A callsign, a report or an offset that we send and nobody can read makes a QSO fail, and neither
// station learns why. So whatever the QSO asks to send, another station with this program must read.
// Proves: TC-010-055
#[test]
fn every_message_the_program_can_send_can_also_be_received() {
    let messages: Vec<Message> = (1..=MESSAGES).map(invent).collect();
    let forms = messages.iter().map(|m| (m.mode, m.activity, m.says));
    let forms: HashSet<_> = forms.collect();
    // In each mode every activity but the Hound says all; the Hound two things, in FT8 alone.
    assert_eq!(
        forms.len(),
        2 * CALLING.len() * ALL_SAYS.len() + 2,
        "inconclusive: the invented messages lack a form"
    );

    let periods = in_periods(messages);
    let lost = on_all_processors(&periods, lost);
    let lost = lost.into_iter().enumerate();
    let lost: Vec<(usize, usize)> = lost
        .flat_map(|(period, lost)| lost.into_iter().map(move |(n, _)| (period, n)))
        .collect();
    println!("{MESSAGES} messages in {} periods", periods.len());
    assert!(lost.is_empty(), "{}", report(&periods, &lost));
}

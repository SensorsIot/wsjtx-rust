//! The 77 message bits of a text, as WSJT-X's packer makes them (Protocol.md 1.8). Receive packs
//! the texts of its a-priori knowledge with it, and each text transmit packs, to learn the
//! callsigns in it.

use crate::callsign_table::{hash_10, hash_12, hash_22, CallsignTable, UNKNOWN_CALLSIGN};
use crate::exchange_tables::{multiplier_number, section_number};
use crate::payload::{
    grid_number, is_standard_callsign, number_of, power_dbm, value_in, Payload, PayloadWriter,
    AFFIX_SUFFIXES, CALLSIGN_ALPHABET, CQ_DIGITS, CQ_LETTERS, FREE_TEXT_ALPHABET, GRIDS,
    LETTER_ALPHABET, MULTIPLIER_BASE, STANDARD_CALLSIGNS, TOKENS,
};
use crate::unpack::{affix_text, unpack, Affix, KnownCallsigns, LONGEST_TEXT};

#[cfg(test)]
mod tests;

/// The longest free text.
const LONGEST_FREE_TEXT: usize = 13;

/// The most words of a text, and the most characters of one, that the packer takes apart.
const MOST_WORDS: usize = 19;
const LONGEST_WORD: usize = 13;

/// The longest callsign a hashed field stands for.
const LONGEST_HASHED_CALLSIGN: usize = 11;

/// The message bits of a text and the callsigns the table learns when they are packed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// The message bits.
    pub payload: Payload,
    /// The callsigns, in the order in which they are learned.
    pub learned: Vec<String>,
}

/// The message bits of a text; None where it cannot be encoded.
pub fn pack(text: &str, table: &CallsignTable) -> Option<Packed> {
    let raw: String = text.chars().take(LONGEST_TEXT).collect();
    let text = normalized(&raw);
    pack_exactly(&raw, &text, table).or_else(|| {
        let start: String = text.chars().take(LONGEST_FREE_TEXT).collect();
        free_text(start.trim_end_matches(' '))
    })
}

/// Learns from a packed text what WSJT-X's packer learns, and then what its unpacker learns when
/// the text is transmitted.
pub fn learn_packed(text: &str, table: &mut CallsignTable, own_callsign: &str) -> Option<Payload> {
    let packed = pack(text, table)?;
    for callsign in &packed.learned {
        table.learn(callsign, own_callsign);
    }
    let unpacked = unpack(packed.payload, table, KnownCallsigns::default());
    if let Some(callsign) = unpacked.and_then(|unpacked| unpacked.learned) {
        table.learn(&callsign, own_callsign);
    }
    Some(packed.payload)
}

/// The text in capitals, its words one blank apart.
fn normalized(raw: &str) -> String {
    let blanks = raw.replace('\0', " ").to_ascii_uppercase();
    let words: Vec<&str> = blanks.split(' ').filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn pack_exactly(raw: &str, text: &str, table: &CallsignTable) -> Option<Packed> {
    let words: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
    let begins_special = raw == "DE"
        || raw == "CQ"
        || raw == "QRZ"
        || ["CQ ", "DE ", "QRZ "].iter().any(|s| raw.starts_with(s));
    let overflow =
        words.len() > MOST_WORDS || words.iter().any(|word| word.chars().count() > LONGEST_WORD);
    if overflow {
        return telemetry(&words)
            .filter(|_| !begins_special)
            .or_else(|| free_text(text));
    }
    if !text.is_ascii() {
        return None;
    }
    let fits = |candidate: Option<Packed>| {
        candidate.filter(|candidate| comes_back(candidate, &words, table))
    };
    let special_forms = || {
        fits(dxpedition(&words))
            .or_else(|| fits(field_day(&words)))
            .or_else(|| telemetry(&words))
    };
    (!begins_special)
        .then(special_forms)
        .flatten()
        .or_else(|| fits(wspr(&words)))
        .or_else(|| fits(standard(&words)))
        .or_else(|| fits(rtty_roundup(&words)))
        .or_else(|| fits(nonstandard(&words)))
        .or_else(|| fits(eu_vhf(&words)))
        .or_else(|| free_text(text))
}

/// The round-trip check: the unpacker gives the words back.
fn comes_back(candidate: &Packed, words: &[&str], table: &CallsignTable) -> bool {
    let Some(unpacked) = unpack(candidate.payload, table, KnownCallsigns::default()) else {
        return false;
    };
    let given: Vec<&str> = unpacked.text.split(' ').collect();
    if given.len() != words.len() {
        return false;
    }
    let mut length = given.len() - 1;
    for (&given, &word) in given.iter().zip(words) {
        let callsign = without_brackets(word);
        if given == UNKNOWN_CALLSIGN {
            let hashed = candidate.learned.iter().any(|learned| learned == callsign);
            if !hashed || callsign.len() > LONGEST_HASHED_CALLSIGN {
                return false;
            }
            length += callsign.len() + 2;
        } else if given == word || given.strip_prefix('<') == Some(&format!("{word}>")) {
            length += given.len();
        } else {
            return false;
        }
    }
    length <= LONGEST_TEXT
}

fn without_brackets(word: &str) -> &str {
    let word = word.strip_prefix('<').unwrap_or(word);
    word.strip_suffix('>').unwrap_or(word)
}

fn free_text(text: &str) -> Option<Packed> {
    if text.is_empty() {
        return None;
    }
    let number = number_of(text, FREE_TEXT_ALPHABET, LONGEST_FREE_TEXT)?;
    Some(Packed {
        payload: PayloadWriter::default().put(number, 71).put(0u32, 6).done(),
        learned: Vec::new(),
    })
}

fn telemetry(words: &[&str]) -> Option<Packed> {
    let &[word] = words else {
        return None;
    };
    if word.len() > 18 || !word.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let number = u128::from_str_radix(word, 16).ok()?;
    (number < 1 << 71).then(|| Packed {
        payload: PayloadWriter::default()
            .put(number, 71)
            .put(5u32, 3)
            .put(0u32, 3)
            .done(),
        learned: Vec::new(),
    })
}

/// A callsign field and what the table learns from it.
struct PackedCall {
    number: u32,
    learned: Option<String>,
}

/// A standard callsign by the packer's rules.
fn standard_call(word: &str) -> Option<PackedCall> {
    if !is_standard_callsign(word, 0) {
        return None;
    }
    let digit = word.bytes().rposition(|c| c.is_ascii_digit())?;
    let aligned = if digit == 1 {
        format!(" {word}")
    } else {
        word.to_string()
    };
    let places = format!("{aligned:<6}");
    let [first, second, digit, letters @ ..] = places.as_bytes() else {
        return None;
    };
    let mut number = value_in(CALLSIGN_ALPHABET, *first)?;
    number = number * 36 + value_in(CALLSIGN_ALPHABET, *second)?.checked_sub(1)?;
    number = number * 10 + u32::from(digit - b'0');
    for &letter in letters {
        number = number * 27 + value_in(LETTER_ALPHABET, letter)?;
    }
    Some(PackedCall {
        number: STANDARD_CALLSIGNS + number,
        learned: Some(word.to_string()),
    })
}

/// The callsign inside the angle brackets of a word that names a hashed callsign.
fn hashed_word(word: &str) -> Option<&str> {
    let callsign = word.strip_prefix('<')?.strip_suffix('>')?;
    ((3..=LONGEST_HASHED_CALLSIGN).contains(&callsign.len()) && !callsign.contains(['<', '>']))
        .then_some(callsign)
}

fn hashed_call(callsign: &str) -> PackedCall {
    PackedCall {
        number: TOKENS + hash_22(callsign),
        learned: Some(callsign.to_string()),
    }
}

/// A callsign of the contest messages: standard, or compound and hashed.
fn contest_call(word: &str) -> Option<PackedCall> {
    standard_call(word).or_else(|| is_compound(word).then(|| hashed_call(word)))
}

fn is_compound(word: &str) -> bool {
    let mut sides = word.split('/');
    let side = |side: Option<&str>| {
        side.is_some_and(|side| {
            !side.is_empty()
                && side
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
    };
    (3..=LONGEST_HASHED_CALLSIGN).contains(&word.len())
        && side(sides.next())
        && side(sides.next())
        && sides.next().is_none()
}

/// A signed report of two digits.
fn signed_report(word: &str) -> Option<i32> {
    let digits = word.strip_prefix(['+', '-'])?;
    if digits.len() != 2 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    word.parse().ok()
}

fn learned_of(calls: [PackedCall; 2]) -> Vec<String> {
    calls.into_iter().filter_map(|call| call.learned).collect()
}

fn dxpedition(words: &[&str]) -> Option<Packed> {
    let &[first, "RR73;", second, hashed, report] = words else {
        return None;
    };
    let calls = [contest_call(first)?, contest_call(second)?];
    let hashed = hashed_word(hashed)?;
    let report = signed_report(report)?;
    if !(-30..=32).contains(&report) || report % 2 != 0 {
        return None;
    }
    let payload = PayloadWriter::default()
        .put(calls[0].number, 28)
        .put(calls[1].number, 28)
        .put(hash_10(hashed), 10)
        .put(((report + 30) / 2) as u32, 5)
        .put(1u32, 3)
        .put(0u32, 3)
        .done();
    let mut learned = learned_of(calls);
    learned.push(hashed.to_string());
    Some(Packed { payload, learned })
}

fn field_day(words: &[&str]) -> Option<Packed> {
    let (to, from, ack, exchange, section) = match *words {
        [to, from, exchange, section] => (to, from, false, exchange, section),
        [to, from, "R", exchange, section] => (to, from, true, exchange, section),
        _ => return None,
    };
    let calls = [contest_call(to)?, contest_call(from)?];
    let digits = exchange.strip_suffix(|c: char| ('A'..='F').contains(&c))?;
    let class = u32::from(exchange.as_bytes()[digits.len()] - b'A');
    let well_written = !digits.starts_with('0') && digits.bytes().all(|c| c.is_ascii_digit());
    let transmitters: u32 = digits.parse().ok().filter(|_| well_written)?;
    if !(1..=32).contains(&transmitters) {
        return None;
    }
    let (subtype, above) = if transmitters > 16 {
        (4u32, 17)
    } else {
        (3, 1)
    };
    let payload = PayloadWriter::default()
        .put(calls[0].number, 28)
        .put(calls[1].number, 28)
        .put(ack, 1)
        .put(transmitters - above, 4)
        .put(class, 3)
        .put(section_number(section)?, 7)
        .put(subtype, 3)
        .put(0u32, 3)
        .done();
    Some(Packed {
        payload,
        learned: learned_of(calls),
    })
}

/// The number of a power of the WSPR messages.
fn power_number(word: &str) -> Option<u32> {
    (0..=18).find(|&number| power_dbm(number).to_string() == word)
}

fn wspr(words: &[&str]) -> Option<Packed> {
    let (call, fields) = match *words {
        [call, grid, power] => {
            let fields = PayloadWriter::default()
                .put(grid_number(grid)?, 15)
                .put(power_number(power)?, 5)
                .put(0u32, 2);
            (standard_call(call)?, fields)
        }
        [call, power] if (5..=10).contains(&call.len()) => {
            let (call, affix) = split_affix(call)?;
            let fields = PayloadWriter::default()
                .put(affix, 16)
                .put(power_number(power)?, 5)
                .put(1u32, 1);
            (standard_call(call)?, fields)
        }
        _ => return None,
    };
    let payload = PayloadWriter::default()
        .put(call.number, 28)
        .put(fields.done().0, 22)
        .put(0u32, 21)
        .put(6u32, 3)
        .put(0u32, 3)
        .done();
    Some(Packed {
        payload,
        learned: call.learned.into_iter().collect(),
    })
}

/// The callsign of a word with a prefix or a suffix, and the number of that affix.
fn split_affix(word: &str) -> Option<(&str, u32)> {
    let slash = word.find('/')?;
    let (before, after) = (&word[..slash], &word[slash + 1..]);
    let value = |c: u8| {
        value_in(CALLSIGN_ALPHABET, c)?
            .checked_sub(1)
            .filter(|&v| v < 36)
    };
    let values = |text: &str| text.bytes().map(value).collect::<Option<Vec<u32>>>();
    let (call, number, affix) = if (1..=3).contains(&slash) {
        let number = values(before)?.into_iter().fold(0, |n, v| n * 36 + v);
        (after, number, Affix::Prefix(before.to_string()))
    } else {
        let number = match *values(after)? {
            [one] => one,
            [one, two] => 36 * one + two,
            [one, two, digit] if digit < 10 => 360 * one + 10 * two + digit,
            _ => return None,
        };
        let suffix = Affix::Suffix(after.to_string());
        (before, AFFIX_SUFFIXES + number, suffix)
    };
    (affix_text(number)? == affix).then_some((call, number))
}

/// One callsign of a standard message.
struct StandardCall {
    call: PackedCall,
    suffix: Option<char>,
    bracketed: bool,
    has_slash: bool,
}

fn standard_message_call(word: &str) -> Option<StandardCall> {
    if let Some(callsign) = hashed_word(word) {
        return Some(StandardCall {
            call: hashed_call(callsign),
            suffix: None,
            bracketed: true,
            has_slash: callsign.contains('/'),
        });
    }
    let suffix = ["/R", "/P"]
        .into_iter()
        .find_map(|suffix| Some((word.strip_suffix(suffix)?, suffix.chars().last())));
    let (callsign, suffix) = suffix.unwrap_or((word, None));
    Some(StandardCall {
        call: standard_call(callsign)?,
        suffix,
        bracketed: false,
        has_slash: suffix.is_some(),
    })
}

/// Whether a word can stand between CQ and a callsign.
pub fn is_cq_modifier(word: &str) -> bool {
    cq_modifier(word).is_some()
}

fn cq_modifier(word: &str) -> Option<u32> {
    if word.len() == 3 && word.bytes().all(|c| c.is_ascii_digit()) {
        return Some(CQ_DIGITS + word.parse::<u32>().ok()?);
    }
    if !(1..=4).contains(&word.len()) || !word.bytes().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let letters = number_of(word, LETTER_ALPHABET, 4)?;
    Some(CQ_LETTERS + letters as u32)
}

fn standard(words: &[&str]) -> Option<Packed> {
    // "CQ DX K1ABC" is a CQ with a modifier; "CQ K1ABC FN42" none, as no callsign is one.
    let (token, rest) = match *words {
        ["CQ", modifier, ref rest @ ..] if cq_modifier(modifier).is_some() => {
            (cq_modifier(modifier), rest)
        }
        ["CQ", ref rest @ ..] => (Some(2), rest),
        ["QRZ", ref rest @ ..] => (Some(1), rest),
        ["DE", ref rest @ ..] => (Some(0), rest),
        ref rest => (None, rest),
    };
    let is_cq = token.is_some_and(|token| token >= 2);
    let (to, rest) = match token {
        Some(number) => {
            let token = StandardCall {
                call: PackedCall {
                    number,
                    learned: None,
                },
                suffix: None,
                bracketed: false,
                has_slash: false,
            };
            (token, rest)
        }
        None => (standard_message_call(rest.first()?)?, &rest[1..]),
    };
    let from = standard_message_call(rest.first()?)?;
    let (ack, number) = standard_tail(&rest[1..], is_cq)?;
    if is_cq && from.bracketed {
        return None;
    }
    if (to.bracketed || from.bracketed) && (to.suffix.is_some() || from.suffix.is_some()) {
        return None;
    }
    if to.bracketed && from.bracketed && (to.has_slash || from.has_slash) {
        return None;
    }
    if to.suffix.is_some() && from.suffix.is_some() && to.suffix != from.suffix {
        return None;
    }
    let portable = to.suffix == Some('P') || from.suffix == Some('P');
    let payload = PayloadWriter::default()
        .put(to.call.number, 28)
        .put(to.suffix.is_some(), 1)
        .put(from.call.number, 28)
        .put(from.suffix.is_some(), 1)
        .put(ack, 1)
        .put(number, 15)
        .put(if portable { 2u32 } else { 1 }, 3)
        .done();
    Some(Packed {
        payload,
        learned: learned_of([to.call, from.call]),
    })
}

/// R and the number of the grid, the word or the report after the callsigns.
fn standard_tail(words: &[&str], after_cq: bool) -> Option<(bool, u32)> {
    let grid = |word: &str| grid_number(word);
    match (words, after_cq) {
        ([], _) => Some((false, GRIDS + 1)),
        (&[word], true) => Some((false, grid(word)?)),
        (&["R", word], false) => Some((true, grid(word)?)),
        (&["RRR"], false) => Some((false, GRIDS + 2)),
        (&["RR73"], false) => Some((false, GRIDS + 3)),
        (&["73"], false) => Some((false, GRIDS + 4)),
        (&[word], false) => {
            if let Some(grid) = grid(word) {
                return Some((false, grid));
            }
            let (ack, report) = match word.strip_prefix('R') {
                Some(report) => (true, signed_report(report)?),
                None => (false, signed_report(word)?),
            };
            let index = match report {
                -30..=50 => report + 35,
                -50..=-31 => report + 136,
                _ => return None,
            };
            Some((ack, GRIDS + index as u32))
        }
        _ => None,
    }
}

fn rtty_roundup(words: &[&str]) -> Option<Packed> {
    let (tu, words) = match *words {
        ["TU;", ref rest @ ..] => (true, rest),
        ref rest => (false, rest),
    };
    let (to, from, ack, rst, exchange) = match *words {
        [to, from, rst, exchange] => (to, from, false, rst, exchange),
        [to, from, "R", rst, exchange] => (to, from, true, rst, exchange),
        _ => return None,
    };
    let calls = [contest_call(to)?, contest_call(from)?];
    let &[b'5', strength @ b'2'..=b'9', b'9'] = rst.as_bytes() else {
        return None;
    };
    let is_serial = exchange.len() == 4 && exchange.bytes().all(|c| c.is_ascii_digit());
    let number = if is_serial {
        let serial = exchange.parse().ok()?;
        (1..MULTIPLIER_BASE).contains(&serial).then_some(serial)?
    } else {
        MULTIPLIER_BASE + multiplier_number(exchange)?
    };
    let payload = PayloadWriter::default()
        .put(tu, 1)
        .put(calls[0].number, 28)
        .put(calls[1].number, 28)
        .put(ack, 1)
        .put(u32::from(strength - b'2'), 3)
        .put(number, 13)
        .put(3u32, 3)
        .done();
    Some(Packed {
        payload,
        learned: learned_of(calls),
    })
}

fn nonstandard(words: &[&str]) -> Option<Packed> {
    let (calls, word) = match *words {
        ["CQ", full] => ([full, ""], 0u32),
        [first, second] => ([first, second], 0),
        [first, second, "RRR"] => ([first, second], 1),
        [first, second, "RR73"] => ([first, second], 2),
        [first, second, "73"] => ([first, second], 3),
        _ => return None,
    };
    let cq = calls[1].is_empty();
    let (full, hashed, hash_second) = match calls.map(hashed_word) {
        [None, None] if cq && calls[0].len() >= 5 => (calls[0], calls[0], false),
        [Some(hashed), None] if !cq => (calls[1], hashed, false),
        [None, Some(hashed)] => (calls[0], hashed, true),
        _ => return None,
    };
    if is_standard_callsign(full, 0) {
        return None;
    }
    let number = number_of(full, CALLSIGN_ALPHABET, LONGEST_HASHED_CALLSIGN)?;
    let payload = PayloadWriter::default()
        .put(hash_12(hashed), 12)
        .put(number, 58)
        .put(hash_second, 1)
        .put(word, 2)
        .put(cq, 1)
        .put(4u32, 3)
        .done();
    Some(Packed {
        payload,
        learned: vec![hashed.to_string()],
    })
}

fn eu_vhf(words: &[&str]) -> Option<Packed> {
    let (to, from, ack, exchange, grid) = match *words {
        [to, from, exchange, grid] => (to, from, false, exchange, grid),
        [to, from, "R", exchange, grid] => (to, from, true, exchange, grid),
        _ => return None,
    };
    let (to, from) = (hashed_word(to)?, hashed_word(from)?);
    if exchange.len() != 6 || !exchange.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let number: u32 = exchange.parse().ok()?;
    let (rs, serial) = (number / 10_000, number % 10_000);
    if !(52..=59).contains(&rs) || !(1..=2047).contains(&serial) || grid.len() != 6 {
        return None;
    }
    let subsquare = |c: u8| (b'A'..=b'X').contains(&c).then(|| u32::from(c - b'A'));
    let subsquares = grid.as_bytes();
    let grid =
        grid_number(&grid[..4])? * 576 + subsquare(subsquares[4])? * 24 + subsquare(subsquares[5])?;
    let payload = PayloadWriter::default()
        .put(hash_12(to), 12)
        .put(hash_22(from), 22)
        .put(ack, 1)
        .put(rs - 52, 3)
        .put(serial, 11)
        .put(grid, 25)
        .put(5u32, 3)
        .done();
    Some(Packed {
        payload,
        learned: vec![to.to_string(), from.to_string()],
    })
}

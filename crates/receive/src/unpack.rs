//! The text and the fields of 77 message bits, as WSJT-X's unpacker gives them for a received
//! message ('CL-007-09'; Protocol.md 1.3 to 1.7).

use crate::callsign_table::{
    hash_10, hash_12, hash_22, in_brackets, CallsignTable, SHORTEST_CALLSIGN, UNKNOWN_CALLSIGN,
};
use crate::exchange_tables::{multiplier, section};
use crate::message::{
    CallsignField, CallsignFieldKind, DXpeditionFields, EuVHFFields, FieldDayFields,
    FreeTextFields, MessageFamily, NonstandardFields, PayloadFields, RTTYRoundupFields,
    StandardFields, TelemetryFields,
};
use crate::neighbours::{QSOExchange, QSOExchangeKind};
use crate::payload::{
    grid_text, is_standard_callsign, power_dbm, report_text, text_of, Payload, AFFIX_SUFFIXES,
    CALLSIGN_ALPHABET, CQ_DIGITS, CQ_LETTERS, CQ_LETTER_NUMBERS, FREE_TEXT_ALPHABET, GRIDS,
    GRIDS_6, LETTER_ALPHABET, MULTIPLIER_BASE, STANDARD_CALLSIGNS, TOKENS,
};

#[cfg(test)]
mod tests;

/// The longest text of a message.
pub const LONGEST_TEXT: usize = 37;

/// The characters of a callsign with an affix that a WSPR message shows.
const LONGEST_CALLSIGN_WITH_AFFIX: usize = 13;

/// The highest power number of the WSPR messages.
const HIGHEST_POWER_NUMBER: u32 = 18;

/// The callsigns of a decoder run's knowledge that the unpacker puts in after the lookup of a
/// hash. An empty one is not known.
#[derive(Debug, Clone, Copy, Default)]
pub struct KnownCallsigns<'a> {
    /// The shack's callsign.
    pub own: &'a str,
    /// The callsign of the QSO's other station.
    pub other: &'a str,
}

/// What a message says.
#[derive(Debug, Clone, PartialEq)]
pub struct Unpacked {
    /// The text.
    pub text: String,
    /// The family.
    pub family: MessageFamily,
    /// The fields; a WSPR message has none.
    pub fields: Option<PayloadFields>,
    /// The callsign the table learns from it.
    pub learned: Option<String>,
}

/// The message of 77 bits; None where the unpacker rejects them.
pub fn unpack(
    payload: Payload,
    table: &CallsignTable,
    known: KnownCallsigns<'_>,
) -> Option<Unpacked> {
    let unpacker = Unpacker {
        payload,
        table,
        own: known_callsign(known.own),
        other: known_callsign(known.other),
    };
    let mut unpacked = match (payload.i3(), payload.n3()) {
        (0, 0) => unpacker.free_text(),
        (0, 1) => unpacker.dxpedition(),
        (0, 3 | 4) => unpacker.field_day(),
        (0, 5) => Some(unpacker.telemetry()),
        (0, 6) => unpacker.wspr(),
        (1 | 2, _) => unpacker.standard(),
        (3, _) => unpacker.rtty_roundup(),
        (4, _) => Some(unpacker.nonstandard()),
        (5, _) => unpacker.eu_vhf(),
        _ => None,
    }?;
    if unpacked.text.starts_with("CQ <") {
        return None;
    }
    unpacked.text = unpacked.text.chars().take(LONGEST_TEXT).collect();
    Some(unpacked)
}

fn known_callsign(callsign: &str) -> Option<&str> {
    (callsign.chars().count() >= SHORTEST_CALLSIGN).then_some(callsign)
}

struct Unpacker<'a> {
    payload: Payload,
    table: &'a CallsignTable,
    own: Option<&'a str>,
    other: Option<&'a str>,
}

impl Unpacker<'_> {
    fn free_text(&self) -> Option<Unpacked> {
        let text = text_of(self.payload.wide_field(1, 71), FREE_TEXT_ALPHABET, 13);
        (!text.is_empty()).then(|| Unpacked {
            family: MessageFamily::FreeText,
            fields: Some(PayloadFields::FreeText(FreeTextFields {
                value: text.clone(),
            })),
            text,
            learned: None,
        })
    }

    fn dxpedition(&self) -> Option<Unpacked> {
        let first = self.call_field(1)?.no_plain_token()?;
        let second = self.call_field(29)?.no_plain_token()?;
        let hash = self.payload.field(57, 10);
        let report_db = 2 * self.payload.field(67, 5) as i32 - 30;
        let shown = match self.other {
            Some(other) if hash_10(other) == hash => in_brackets(other),
            _ => self.table.shown_10(hash),
        };
        Some(Unpacked {
            text: format!(
                "{} RR73; {} {shown} {}",
                first.shown,
                second.shown,
                report_text(report_db)
            ),
            family: MessageFamily::Dxpedition,
            fields: Some(PayloadFields::Dxpedition(DXpeditionFields {
                first_callsign: first.into_field(),
                second_callsign: second.into_field(),
                hashed_callsign: hashed_field(shown, 10, hash),
                report_db,
            })),
            learned: None,
        })
    }

    fn field_day(&self) -> Option<Unpacked> {
        let to = self.call_field(1)?.no_plain_token()?;
        let from = self.call_field(29)?.no_plain_token()?;
        let ack = self.payload.field(57, 1) == 1;
        let above_16 = self.payload.n3() == 4;
        let transmitters = self.payload.field(58, 4) + if above_16 { 17 } else { 1 };
        let class = char::from(b'A' + self.payload.field(62, 3) as u8).to_string();
        let section = section(self.payload.field(65, 7))?;
        Some(Unpacked {
            text: format!(
                "{} {} {}{transmitters}{class} {section}",
                to.shown,
                from.shown,
                roger(ack)
            ),
            family: MessageFamily::FieldDay,
            fields: Some(PayloadFields::FieldDay(FieldDayFields {
                to_callsign: to.into_field(),
                from_callsign: from.into_field(),
                ack,
                transmitters,
                class,
                section: section.to_string(),
            })),
            learned: None,
        })
    }

    fn telemetry(&self) -> Unpacked {
        let text = format!("{:018X}", self.payload.wide_field(1, 71));
        Unpacked {
            family: MessageFamily::Telemetry,
            fields: Some(PayloadFields::Telemetry(TelemetryFields {
                value: text.clone(),
            })),
            text,
            learned: None,
        }
    }

    fn wspr(&self) -> Option<Unpacked> {
        if self.payload.field(51, 21) != 0 {
            return None;
        }
        let (text, learned) = if self.payload.field(50, 1) == 1 {
            self.wspr_with_affix()?
        } else if self.payload.field(49, 1) == 0 {
            self.wspr_with_grid()?
        } else {
            (self.wspr_with_hash()?, None)
        };
        Some(Unpacked {
            text,
            family: MessageFamily::Wspr,
            fields: None,
            learned,
        })
    }

    fn wspr_with_grid(&self) -> Option<(String, Option<String>)> {
        let call = self.call_field(1)?.shown;
        let grid = self.payload.field(29, 15);
        let power = self.payload.field(44, 5);
        (grid < GRIDS && power <= HIGHEST_POWER_NUMBER).then(|| {
            let text = format!("{call} {} {}", grid_text(grid), power_dbm(power));
            (text, Some(call))
        })
    }

    fn wspr_with_affix(&self) -> Option<(String, Option<String>)> {
        let call = self.call_field(1)?.shown;
        let affix = affix_text(self.payload.field(29, 16))?;
        let power = self.payload.field(45, 5);
        if power > HIGHEST_POWER_NUMBER {
            return None;
        }
        let mut call = match affix {
            Affix::Prefix(prefix) => format!("{prefix}/{call}"),
            Affix::Suffix(suffix) => format!("{call}/{suffix}"),
        };
        call.truncate(LONGEST_CALLSIGN_WITH_AFFIX);
        Some((format!("{call} {}", power_dbm(power)), Some(call)))
    }

    fn wspr_with_hash(&self) -> Option<String> {
        const NO_SUBSQUARE: u32 = 24;
        if self.payload.field(48, 1) != 0 {
            return None;
        }
        let call = self.table.shown_22(self.payload.field(1, 22));
        let number = self.payload.field(23, 25);
        let (grid, first, second) = (number / 625, number / 25 % 25, number % 25);
        if grid >= GRIDS {
            return None;
        }
        let subsquare = if first == NO_SUBSQUARE && second == NO_SUBSQUARE {
            String::new()
        } else {
            [first, second].map(letter).iter().collect()
        };
        Some(format!("{call} {}{subsquare}", grid_text(grid)))
    }

    fn standard(&self) -> Option<Unpacked> {
        let portable = self.payload.i3() == 2;
        let suffix = if portable { "/P" } else { "/R" };
        let to_number = self.payload.field(1, 28);
        let own_hash = self.own.map(|own| TOKENS + hash_22(own));
        let mut to = match self.own {
            Some(own) if own_hash == Some(to_number) => {
                CallField::of_hash(in_brackets(own), to_number - TOKENS)
            }
            _ => self.call_field(1)?,
        };
        if let Some(modifier) = to.shown.strip_prefix("CQ_") {
            to.shown = format!("CQ {modifier}").trim_end().to_string();
        }
        let mut from = self.call_field(30)?;
        if self.payload.field(29, 1) == 1 && to.takes_suffix() {
            to.shown.push_str(suffix);
        }
        if self.payload.field(58, 1) == 1 && from.takes_suffix() {
            from.shown.push_str(suffix);
        }
        let ack = self.payload.field(59, 1) == 1;
        let tail_number = self.payload.field(60, 15);
        let (tail, ack, exchange) = standard_tail(tail_number, ack)?;
        // After a CQ stands a grid number without R (RR73's too), or nothing.
        let after_cq =
            (tail_number < GRIDS || exchange.exchange_kind == QSOExchangeKind::Blank) && !ack;
        let is_cq = to.shown == "CQ" || to.shown.starts_with("CQ ");
        if is_cq && !after_cq {
            return None;
        }
        let learned = from.takes_suffix().then(|| from.shown.clone());
        Some(Unpacked {
            text: format!("{} {}{tail}", to.shown, from.shown),
            family: if portable {
                MessageFamily::Portable
            } else {
                MessageFamily::Standard
            },
            fields: Some(PayloadFields::Standard(StandardFields {
                to_callsign: to.into_field(),
                from_callsign: from.into_field(),
                ack,
                exchange,
            })),
            learned,
        })
    }

    fn rtty_roundup(&self) -> Option<Unpacked> {
        let tu = self.payload.field(1, 1) == 1;
        let to = self.call_field(2)?;
        let from = self.call_field(30)?;
        let ack = self.payload.field(58, 1) == 1;
        let rst = 529 + 10 * self.payload.field(59, 3);
        let number = self.payload.field(62, 13);
        let (shown, exchange) = if number > MULTIPLIER_BASE {
            let name = multiplier(number - MULTIPLIER_BASE)?;
            (
                name.clone(),
                text_exchange(QSOExchangeKind::StateOrProvince, name),
            )
        } else if number == 0 || number == MULTIPLIER_BASE {
            return None;
        } else {
            (
                format!("{number:04}"),
                number_exchange(QSOExchangeKind::Serial, number as i32),
            )
        };
        let text = format!(
            "{}{} {} {}{rst} {shown}",
            if tu { "TU; " } else { "" },
            to.shown,
            from.shown,
            roger(ack)
        );
        (text.len() <= LONGEST_TEXT).then(|| Unpacked {
            text,
            family: MessageFamily::RttyRoundup,
            fields: Some(PayloadFields::RttyRoundup(RTTYRoundupFields {
                tu,
                to_callsign: to.into_field(),
                from_callsign: from.into_field(),
                ack,
                rst,
                exchange,
            })),
            learned: None,
        })
    }

    fn nonstandard(&self) -> Unpacked {
        let hash = self.payload.field(1, 12);
        let full = text_of(self.payload.wide_field(13, 58), CALLSIGN_ALPHABET, 11);
        let hash_second = self.payload.field(71, 1) == 1;
        let cq = self.payload.field(74, 1) == 1;
        let mut shown = self.table.shown_12(hash);
        if let Some(own) = self.own {
            let to_own = !hash_second && hash_12(own) == hash;
            if to_own && (shown == UNKNOWN_CALLSIGN || self.other == Some(full.as_str())) {
                shown = in_brackets(own);
            }
        }
        let roger_word = match self.payload.field(72, 2) {
            _ if cq => "",
            0 => "",
            1 => "RRR",
            2 => "RR73",
            _ => "73",
        };
        let (first, second) = match (cq, hash_second) {
            (true, false) => ("CQ", full.as_str()),
            (true, true) => ("CQ", shown.as_str()),
            (false, false) => (shown.as_str(), full.as_str()),
            (false, true) => (full.as_str(), shown.as_str()),
        };
        let text = format!("{first} {second} {roger_word}");
        Unpacked {
            text: text.trim_end().to_string(),
            family: MessageFamily::Nonstandard,
            learned: (!hash_second).then(|| full.clone()),
            fields: Some(PayloadFields::Nonstandard(NonstandardFields {
                full_callsign: CallsignField {
                    callsign_kind: CallsignFieldKind::IsCallsign,
                    text: Some(full),
                    hash_bits: None,
                    hash_value: None,
                },
                hashed_callsign: hashed_field(shown, 12, hash),
                hash_second,
                cq,
                roger_word: roger_word.to_string(),
            })),
        }
    }

    fn eu_vhf(&self) -> Option<Unpacked> {
        let to_hash = self.payload.field(1, 12);
        let from_hash = self.payload.field(13, 22);
        let ack = self.payload.field(35, 1) == 1;
        let rs = 52 + self.payload.field(36, 3);
        let contest_serial = self.payload.field(39, 11);
        let grid = self.payload.field(50, 25);
        if contest_serial == 0 || grid >= GRIDS_6 {
            return None;
        }
        let locator = format!(
            "{}{}{}",
            grid_text(grid / 576),
            letter(grid / 24 % 24),
            letter(grid % 24)
        );
        let to = match self.own {
            Some(own) if hash_12(own) == to_hash => in_brackets(own),
            _ => self.table.shown_12(to_hash),
        };
        let from = self.table.shown_22(from_hash);
        Some(Unpacked {
            text: format!(
                "{to} {from} {}{rs}{contest_serial:04} {locator}",
                roger(ack)
            ),
            family: MessageFamily::EuVhf,
            fields: Some(PayloadFields::EuVhf(EuVHFFields {
                to_callsign: hashed_field(to, 12, to_hash),
                from_callsign: hashed_field(from, 22, from_hash),
                ack,
                rs,
                contest_serial,
                locator,
            })),
            learned: None,
        })
    }

    /// The 28-bit callsign field that begins at a bit; None where it is rejected.
    fn call_field(&self, first_bit: u32) -> Option<CallField> {
        let number = self.payload.field(first_bit, 28);
        let token = |shown: String| CallField {
            shown,
            kind: CallsignFieldKind::IsToken,
            hash: None,
        };
        if let Some(callsign) = number.checked_sub(STANDARD_CALLSIGNS) {
            let callsign = standard_callsign_text(callsign);
            return is_standard_callsign(&callsign, 1).then_some(CallField {
                shown: callsign,
                kind: CallsignFieldKind::IsCallsign,
                hash: None,
            });
        }
        if let Some(hash) = number.checked_sub(TOKENS) {
            return Some(CallField::of_hash(self.table.shown_22(hash), hash));
        }
        if number >= CQ_LETTERS + CQ_LETTER_NUMBERS {
            return Some(CallField {
                shown: UNKNOWN_CALLSIGN.to_string(),
                kind: CallsignFieldKind::IsHash,
                hash: None,
            });
        }
        if let Some(letters) = number.checked_sub(CQ_LETTERS) {
            let letters = text_of(u128::from(letters), LETTER_ALPHABET, 4);
            return (!letters.contains(' ')).then(|| token(format!("CQ_{letters}")));
        }
        Some(token(match number {
            0 => "DE".to_string(),
            1 => "QRZ".to_string(),
            2 => "CQ".to_string(),
            _ => format!("CQ_{:03}", number - CQ_DIGITS),
        }))
    }
}

/// A 28-bit callsign field with what the text shows for it.
struct CallField {
    shown: String,
    kind: CallsignFieldKind,
    hash: Option<u32>,
}

impl CallField {
    fn of_hash(shown: String, hash: u32) -> Self {
        Self {
            shown,
            kind: CallsignFieldKind::IsHash,
            hash: Some(hash),
        }
    }

    /// The field, unless it holds DE, QRZ or CQ.
    fn no_plain_token(self) -> Option<Self> {
        (!matches!(self.shown.as_str(), "DE" | "QRZ" | "CQ")).then_some(self)
    }

    /// Whether the text puts /R or /P after it: one word of a callsign's length without angle
    /// brackets.
    fn takes_suffix(&self) -> bool {
        let first_word = self.shown.split(' ').next().unwrap_or_default();
        !self.shown.starts_with('<') && first_word.len() >= SHORTEST_CALLSIGN
    }

    fn into_field(self) -> CallsignField {
        if self.kind == CallsignFieldKind::IsHash {
            return CallsignField {
                callsign_kind: self.kind,
                text: (self.shown != UNKNOWN_CALLSIGN).then_some(self.shown),
                hash_bits: self.hash.map(|_| 22),
                hash_value: self.hash,
            };
        }
        CallsignField {
            callsign_kind: self.kind,
            text: Some(self.shown),
            hash_bits: None,
            hash_value: None,
        }
    }
}

fn hashed_field(shown: String, hash_bits: u32, hash_value: u32) -> CallsignField {
    CallsignField {
        callsign_kind: CallsignFieldKind::IsHash,
        text: (shown != UNKNOWN_CALLSIGN).then_some(shown),
        hash_bits: Some(hash_bits),
        hash_value: Some(hash_value),
    }
}

/// The words after the callsigns of a standard message, whether they say R, and its exchange.
fn standard_tail(number: u32, ack: bool) -> Option<(String, bool, QSOExchange)> {
    let words = |word: &str| {
        let exchange = text_exchange(QSOExchangeKind::RogerOr73, word.to_string());
        (format!(" {word}"), false, exchange)
    };
    if number < GRIDS {
        let grid = grid_text(number);
        // A grid locator is never RR73 ('CL-007-09'): the grid number that reads so is the word.
        let kind = if grid == "RR73" {
            QSOExchangeKind::RogerOr73
        } else {
            QSOExchangeKind::Grid
        };
        return Some((
            format!(" {}{grid}", roger(ack)),
            ack,
            text_exchange(kind, grid),
        ));
    }
    Some(match number - GRIDS {
        0 => return None,
        1 => (
            String::new(),
            false,
            QSOExchange {
                exchange_kind: QSOExchangeKind::Blank,
                text_value: None,
                numeric_value: None,
            },
        ),
        2 => words("RRR"),
        3 => words("RR73"),
        4 => words("73"),
        report => {
            let above_lowest = report as i32 - 35;
            let report_db = if above_lowest > 50 {
                above_lowest - 101
            } else {
                above_lowest
            };
            (
                format!(" {}{}", if ack { "R" } else { "" }, report_text(report_db)),
                ack,
                number_exchange(QSOExchangeKind::Report, report_db),
            )
        }
    })
}

fn text_exchange(exchange_kind: QSOExchangeKind, text: String) -> QSOExchange {
    QSOExchange {
        exchange_kind,
        text_value: Some(text),
        numeric_value: None,
    }
}

fn number_exchange(exchange_kind: QSOExchangeKind, number: i32) -> QSOExchange {
    QSOExchange {
        exchange_kind,
        text_value: None,
        numeric_value: Some(number),
    }
}

fn roger(ack: bool) -> &'static str {
    if ack {
        "R "
    } else {
        ""
    }
}

fn letter(value: u32) -> char {
    char::from(b'A' + value as u8)
}

/// The text of a standard callsign's number, whether it is a callsign or not.
fn standard_callsign_text(number: u32) -> String {
    let letter = |value: u32| LETTER_ALPHABET[(value % 27) as usize];
    let before_letters = number / (27 * 27 * 27);
    let characters = [
        CALLSIGN_ALPHABET[(before_letters / 360 % 37) as usize],
        CALLSIGN_ALPHABET[(before_letters / 10 % 36) as usize + 1],
        b'0' + (before_letters % 10) as u8,
        letter(number / (27 * 27)),
        letter(number / 27),
        letter(number),
    ];
    let text: String = characters.into_iter().map(char::from).collect();
    text.trim_matches(' ').to_string()
}

/// What a WSPR message adds to a callsign.
#[derive(Debug, PartialEq, Eq)]
pub enum Affix {
    /// Before the callsign.
    Prefix(String),
    /// After the callsign.
    Suffix(String),
}

/// The affix of a number.
pub fn affix_text(number: u32) -> Option<Affix> {
    let character = |value: u32| char::from(CALLSIGN_ALPHABET[value as usize + 1]);
    if number < AFFIX_SUFFIXES {
        let digits = [number / 1296, number / 36 % 36, number % 36];
        let zeros = digits.iter().take(2).take_while(|&&digit| digit == 0);
        let first = zeros.count();
        return Some(Affix::Prefix(
            digits[first..].iter().copied().map(character).collect(),
        ));
    }
    let number = number - AFFIX_SUFFIXES;
    Some(Affix::Suffix(match number {
        0..=35 => character(number).to_string(),
        36..=1295 => [number / 36, number % 36].map(character).iter().collect(),
        1296..=12_959 => [number / 360, number / 10 % 36, number % 10]
            .map(character)
            .iter()
            .collect(),
        _ => return None,
    }))
}

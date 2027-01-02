//! Decoded messages as receive gives them, with the fields of their family
//! (WsjtRustBandPicture::DecodedMessage). Period, SNR and frequency are the test's; a message
//! starts with SNR and HZ, and the Bench gives it its period.

use wsjt_rust_bandpicture::*;
use wsjt_rust_ranking::{band_picture as rp, qso as rq, RankedMessage};

use super::{HIS, OWN};

/// The SNR and the frequency of a message of a test that names none.
pub const SNR: i32 = -7;
pub const HZ: f64 = 1234.0;

pub trait MessageExt {
    fn snr(self, db: i32) -> Self;
}

impl MessageExt for DecodedMessage {
    fn snr(mut self, db: i32) -> Self {
        self.snr_db = db;
        self
    }
}

fn decoded(content: String, family: MessageFamily, fields: PayloadFields) -> DecodedMessage {
    DecodedMessage {
        content,
        frequency_hz: HZ,
        period_start_ms: 0,
        snr_db: SNR,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: Some(family),
        fields: Some(fields),
        message_number: 0,
        for_rx_frequency: false,
    }
}

/// The hash of a callsign in this many bits (docs/reference/Protocol.md 1.6.1).
pub fn hash(callsign: &str, bits: u32) -> u32 {
    const CHARACTERS: &str = " 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ/";
    let padded = format!("{callsign:<11}");
    let number = padded.chars().take(11).fold(0u64, |n, c| {
        let digit = CHARACTERS.find(c).expect("a character of a callsign");
        n * 38 + digit as u64
    });
    (number.wrapping_mul(47_055_833_459) >> (64 - bits)) as u32
}

/// One callsign word of a message: `<K1ABC>` a hash filled in, `<...>` one not resolved, CQ with
/// its word, QRZ and DE a token, else a callsign.
fn field(word: &str, bits: u32) -> CallsignField {
    if let Some(callsign) = word.strip_prefix('<').and_then(|w| w.strip_suffix('>')) {
        let resolved = callsign != "...";
        return CallsignField {
            callsign_kind: CallsignFieldKind::IsHash,
            text: resolved.then(|| word.into()),
            hash_bits: Some(bits),
            hash_value: Some(if resolved { hash(callsign, bits) } else { 1 }),
        };
    }
    let token = word == "DE" || word == "QRZ" || word == "CQ" || word.starts_with("CQ ");
    CallsignField {
        callsign_kind: match token {
            true => CallsignFieldKind::IsToken,
            false => CallsignFieldKind::IsCallsign,
        },
        text: Some(word.into()),
        hash_bits: None,
        hash_value: None,
    }
}

pub fn exchange(kind: QSOExchangeKind, text: Option<&str>, number: Option<i32>) -> QSOExchange {
    QSOExchange {
        exchange_kind: kind,
        text_value: text.map(String::from),
        numeric_value: number,
    }
}

pub fn grid(text: &str) -> QSOExchange {
    exchange(QSOExchangeKind::Grid, Some(text), None)
}

pub fn report(db: i32) -> QSOExchange {
    exchange(QSOExchangeKind::Report, None, Some(db))
}

/// A standard message: `tail` is empty, a grid locator, a SignalReport, each also after R
/// ("R FN42", "R-12"), or RRR, RR73 or 73.
pub fn standard(to: &str, from: &str, tail: &str) -> DecodedMessage {
    use QSOExchangeKind::*;
    let of = |text: &str| match text.parse::<i32>() {
        _ if text.is_empty() => exchange(Blank, None, None),
        Ok(db) if text.starts_with(['+', '-']) => report(db),
        _ => grid(text),
    };
    let (ack, exchange) = match tail {
        "RRR" | "RR73" | "73" => (false, exchange(RogerOr73, Some(tail), None)),
        _ => match tail.strip_prefix('R') {
            Some(rest) => (true, of(rest.trim_start())),
            None => (false, of(tail)),
        },
    };
    decoded(
        format!("{to} {from} {tail}").trim_end().into(),
        MessageFamily::Standard,
        PayloadFields::Standard(StandardFields {
            to_callsign: field(to, 22),
            from_callsign: field(from, 22),
            ack,
            exchange,
        }),
    )
}

/// HIS message to the shack's callsign.
pub fn to_me(tail: &str) -> DecodedMessage {
    standard(OWN, HIS, tail)
}

/// "CQ K1ABC FN42", HIS CQ.
pub fn his_cq() -> DecodedMessage {
    standard("CQ", HIS, "FN42")
}

fn acked(ack: bool) -> &'static str {
    match ack {
        true => "R ",
        false => "",
    }
}

/// "to from [R ]3A EMA".
pub fn field_day(to: &str, from: &str, ack: bool, exchange: &str) -> DecodedMessage {
    let (class, section) = exchange.split_once(' ').expect("two words");
    let (transmitters, class) = class.split_at(class.len() - 1);
    decoded(
        format!("{to} {from} {}{exchange}", acked(ack)),
        MessageFamily::FieldDay,
        PayloadFields::FieldDay(FieldDayFields {
            to_callsign: field(to, 22),
            from_callsign: field(from, 22),
            ack,
            transmitters: transmitters.parse().expect("a number"),
            class: class.into(),
            section: section.into(),
        }),
    )
}

/// "to from [R ]579 MA" or, with four digits, "to from [R ]579 0013".
pub fn rtty(to: &str, from: &str, ack: bool, rst: u32, what: &str) -> DecodedMessage {
    let exchange = match what.parse::<i32>() {
        Ok(serial) => exchange(QSOExchangeKind::Serial, None, Some(serial)),
        Err(_) => exchange(QSOExchangeKind::StateOrProvince, Some(what), None),
    };
    decoded(
        format!("{to} {from} {}{rst} {what}", acked(ack)),
        MessageFamily::RttyRoundup,
        PayloadFields::RttyRoundup(RTTYRoundupFields {
            tu: false,
            to_callsign: field(to, 22),
            from_callsign: field(from, 22),
            ack,
            rst,
            exchange,
        }),
    )
}

/// "<to> <from> [R ]570013 FN42AX".
pub fn eu_vhf(to: &str, from: &str, ack: bool, rs: u32, serial: u32, loc: &str) -> DecodedMessage {
    let (to, from) = (format!("<{to}>"), format!("<{from}>"));
    decoded(
        format!("{to} {from} {}{rs}{serial:04} {loc}", acked(ack)),
        MessageFamily::EuVhf,
        PayloadFields::EuVhf(EuVHFFields {
            to_callsign: field(&to, 12),
            from_callsign: field(&from, 22),
            ack,
            rs,
            contest_serial: serial,
            locator: loc.into(),
        }),
    )
}

/// A nonstandard message by its text: "CQ PJ4/K1ABC", "<HB9BLA> PJ4/K1ABC RRR" or
/// "PJ4/K1ABC <HB9BLA>".
pub fn nonstandard(text: &str) -> DecodedMessage {
    let words: Vec<&str> = text.split(' ').collect();
    let cq = words[0] == "CQ";
    let hash_second = words[1].starts_with('<');
    let (full, hashed) = match (cq, hash_second) {
        (true, _) => (words[1], "<...>"),
        (false, true) => (words[0], words[1]),
        (false, false) => (words[1], words[0]),
    };
    decoded(
        text.into(),
        MessageFamily::Nonstandard,
        PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: field(full, 12),
            hashed_callsign: field(hashed, 12),
            hash_second,
            cq,
            roger_word: words.get(2).copied().unwrap_or_default().into(),
        }),
    )
}

/// A callsign field in the types of ranking.
fn callsign_of_ranking(field: &CallsignField) -> rp::CallsignField {
    rp::CallsignField {
        callsign_kind: match field.callsign_kind {
            CallsignFieldKind::IsCallsign => rp::CallsignFieldKind::IsCallsign,
            CallsignFieldKind::IsToken => rp::CallsignFieldKind::IsToken,
            CallsignFieldKind::IsHash => panic!("no OtherStation of a course sends a hash"),
        },
        text: field.text.clone(),
        hash_bits: field.hash_bits,
        hash_value: field.hash_value,
    }
}

/// An exchange in the types of ranking.
fn exchange_of_ranking(exchange: &QSOExchange) -> rq::QSOExchange {
    rq::QSOExchange {
        exchange_kind: match exchange.exchange_kind {
            QSOExchangeKind::Grid => rq::QSOExchangeKind::Grid,
            QSOExchangeKind::Report => rq::QSOExchangeKind::Report,
            QSOExchangeKind::RogerOr73 => rq::QSOExchangeKind::RogerOr73,
            other => panic!("no OtherStation of a course sends {other:?}"),
        },
        text_value: exchange.text_value.clone(),
        numeric_value: exchange.numeric_value,
    }
}

/// A standard message of the period that starts then in its RankedList, without a class and a rank.
pub fn listed(message: &DecodedMessage, period_start_ms: i64) -> RankedMessage {
    let Some(PayloadFields::Standard(fields)) = &message.fields else {
        panic!("not a standard message: {message:?}");
    };
    let fields = rp::StandardFields {
        to_callsign: callsign_of_ranking(&fields.to_callsign),
        from_callsign: callsign_of_ranking(&fields.from_callsign),
        ack: fields.ack,
        exchange: exchange_of_ranking(&fields.exchange),
    };
    RankedMessage {
        decoded_message: rp::DecodedMessage {
            content: message.content.clone(),
            frequency_hz: message.frequency_hz,
            period_start_ms,
            snr_db: message.snr_db,
            dt_s: message.dt_s,
            a_priori: message.a_priori,
            low_confidence: message.low_confidence,
            family: Some(rp::MessageFamily::Standard),
            fields: Some(rp::PayloadFields::Standard(fields)),
            message_number: message.message_number,
            for_rx_frequency: message.for_rx_frequency,
        },
        dxpedition_addressee: None,
        ranking_class: None,
        rank: None,
        result_kind: None,
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        grid_square: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
        highlight_class: None,
    }
}

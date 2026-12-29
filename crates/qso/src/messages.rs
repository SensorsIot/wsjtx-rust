//! The six messages of a QSO ('CL-010-12').

use wsjt_rust_bandpicture::{QSOExchange, QSOExchangeKind};
use wsjt_rust_receive::{pack_text, HashedCallsignTable, MessageFamily};
use wsjt_rust_settings::Activity;

use crate::port::StartRefusal;
use crate::record::allows_callsign;

/// The limits of the EU VHF Contest messages.
const EU_VHF_HIGHEST_SERIAL: i64 = 2047;
const EU_VHF_LONGEST_CALLSIGN: usize = 11;
const EU_VHF_LONGEST_CALLSIGNS: usize = 16;
const EU_VHF_LOCATOR_CHARACTERS: usize = 6;

/// The characters of the grid locator that the messages carry.
const GRID_CHARACTERS: usize = 4;

/// The highest serial of an RTTY Roundup message.
const RTTY_HIGHEST_SERIAL: i64 = 7999;

/// The shortest standard callsign, for a station that answers a CQ or for the shack, where the
/// messages are made only to learn whether they can be.
const STAND_IN_CALLSIGN: &str = "K1A";
const STAND_IN_GRID_LOCATOR: &str = "AA00";
const STAND_IN_LONG_GRID_LOCATOR: &str = "AA00AA";
const STAND_IN_FIELD_DAY_EXCHANGE: &str = "1A CT";
const STAND_IN_STATE: &str = "CT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tx4Form {
    Rrr,
    Rr73,
}

/// Tx1 to Tx6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Number {
    Tx1,
    Tx2,
    Tx3,
    Tx4,
    Tx5,
    Tx6,
}

/// The shack's side of the messages. Its texts are in capitals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub callsign: String,
    /// The whole grid locator, at least four characters.
    pub grid_locator: String,
}

/// What the messages are made of beside the two callsigns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Basis {
    pub activity: Activity,
    /// The station's qsoExchange.
    pub qso_exchange: Option<String>,
    /// The contest serial of the QSO.
    pub contest_serial: i64,
    /// The signal report the QSO sends.
    pub report_db: i32,
    pub tx4_form: Tx4Form,
    /// Tx3 begins with the thanks to the previous station.
    pub with_thanks: bool,
}

/// One message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub number: Number,
    /// The text given to transmit.
    pub to_send: String,
    /// The text as it goes on the air: the packer puts a hashed callsign in angle brackets.
    pub on_air: String,
    /// The QSO exchange of Tx2 and Tx3, without the R.
    pub exchange: Option<QSOExchange>,
    /// It carries the contest serial of the QSO.
    pub carries_contest_serial: bool,
}

impl Text {
    /// Whether a transmission of `content` sends it: the packer alone puts some callsigns in angle
    /// brackets.
    pub fn is_sent_as(&self, content: &str) -> bool {
        [&self.on_air, &self.to_send]
            .iter()
            .any(|text| without_brackets(text) == without_brackets(content))
    }
}

fn without_brackets(text: &str) -> String {
    text.replace(['<', '>'], "")
}

/// Whether the first message of a start that would be Tx1 is Tx2.
pub fn skips_tx1(activity: Activity) -> bool {
    // WSJT-X also offers Fox and Q65 pileup. This station works the Hound side only
    // and its operating modes are FT8 and FT4, so neither has a message sequence here.
    match activity {
        Activity::NaVhf
        | Activity::WwDigi
        | Activity::ArrlDigi
        | Activity::FieldDay
        | Activity::Rtty => true,
        Activity::None | Activity::EuVhf | Activity::Hound => false,
    }
}

/// Whether the QSO exchange under `activity` is the grid locator.
pub fn exchanges_grids(activity: Activity) -> bool {
    matches!(
        activity,
        Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi
    )
}

/// Whether the messages of a QSO under `activity` can carry the station's qsoExchange
/// ('CL-010-12'). Under fieldDay and rtty it must be present and one the messages can send;
/// under every other activity it plays no part. A contest serial it stands for (DX or #) is taken
/// as one the messages can send.
pub fn qso_exchange_sendable(activity: Activity, qso_exchange: Option<&str>) -> bool {
    if !matches!(activity, Activity::FieldDay | Activity::Rtty) {
        return true;
    }
    let own = Own {
        callsign: STAND_IN_CALLSIGN.to_string(),
        grid_locator: STAND_IN_GRID_LOCATOR.to_string(),
    };
    let basis = Basis {
        activity,
        qso_exchange: qso_exchange.map(str::to_string),
        contest_serial: 1,
        report_db: 0,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    };
    with_station(&own, STAND_IN_CALLSIGN, &basis).is_some()
}

/// Whether a start with the station of callsign `other` fails neither with stationNotCallable nor
/// with callsignsNotSendable for its callsign, whatever the station itself lacks for a start
/// ('CL-097-02'). Both callsigns are in capitals.
pub fn callsign_callable(activity: Activity, own_callsign: &str, other: &str) -> bool {
    let mut own = Own {
        callsign: own_callsign.to_string(),
        grid_locator: STAND_IN_LONG_GRID_LOCATOR.to_string(),
    };
    if own.callsign.is_empty() || !own_usable(activity, &own) {
        own.callsign = STAND_IN_CALLSIGN.to_string();
    }
    let qso_exchange = match activity {
        Activity::FieldDay => STAND_IN_FIELD_DAY_EXCHANGE,
        _ => STAND_IN_STATE,
    };
    let basis = Basis {
        activity,
        qso_exchange: Some(qso_exchange.to_string()),
        contest_serial: 1,
        report_db: 0,
        tx4_form: Tx4Form::Rrr,
        with_thanks: false,
    };
    allows_callsign(other) && with_station(&own, other, &basis).is_some()
}

/// Whether the shack's callsign and grid locator, each long enough for a message, are also what the
/// messages of `activity` need of them, whatever the other station.
pub fn own_usable(activity: Activity, own: &Own) -> bool {
    activity != Activity::EuVhf
        || (own.grid_locator.len() == EU_VHF_LOCATOR_CHARACTERS
            && own.callsign.len() <= EU_VHF_LONGEST_CALLSIGN)
}

/// Why messages of this basis cannot be made, where `own_usable` holds ('CL-111-02').
pub fn why_not_made(basis: &Basis) -> StartRefusal {
    if !qso_exchange_sendable(basis.activity, basis.qso_exchange.as_deref()) {
        return StartRefusal::NoQsoExchange;
    }
    let highest_serial = match basis.activity {
        Activity::EuVhf => Some(EU_VHF_HIGHEST_SERIAL),
        Activity::Rtty if written_exchange(basis).is_some_and(|text| is_serial_word(&text)) => {
            Some(RTTY_HIGHEST_SERIAL)
        }
        _ => None,
    };
    if highest_serial.is_some_and(|highest| basis.contest_serial > highest) {
        StartRefusal::ContestSerialTooHigh
    } else {
        StartRefusal::CallsignsNotSendable
    }
}

/// The station's qsoExchange as a message writes it: in capitals with one space.
fn written_exchange(basis: &Basis) -> Option<String> {
    let words = basis.qso_exchange.as_deref()?.to_ascii_uppercase();
    let words: Vec<&str> = words.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Whether a qsoExchange under rtty stands for the contest serial.
fn is_serial_word(written: &str) -> bool {
    matches!(written, "DX" | "#")
}

/// A signal report as a message writes it.
pub fn report_text(report_db: i32) -> String {
    format!("{report_db:+03}")
}

/// A standard callsign by the packer's rules, with or without /R or /P.
fn is_standard(callsign: &str) -> bool {
    let callsign = callsign
        .strip_suffix("/R")
        .or_else(|| callsign.strip_suffix("/P"))
        .unwrap_or(callsign);
    let bytes = callsign.as_bytes();
    let Some(digit) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let (before, after) = (&bytes[..digit], &bytes[digit + 1..]);
    (3..=6).contains(&bytes.len())
        && bytes[0] != b'Q'
        && (1..=2).contains(&before.len())
        && before
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before.iter().any(u8::is_ascii_uppercase)
        && after.len() <= 3
        && after.iter().all(u8::is_ascii_uppercase)
}

/// Tx6; None where it cannot be made.
pub fn cq(own: &Own, basis: &Basis) -> Option<Text> {
    let word = match basis.activity {
        Activity::None => "CQ",
        Activity::NaVhf | Activity::ArrlDigi | Activity::EuVhf => "CQ TEST",
        Activity::WwDigi => "CQ WW",
        Activity::FieldDay => "CQ FD",
        Activity::Rtty => "CQ RU",
        // The Hound transmits no CQ.
        Activity::Hound => return None,
    };
    // What a call could not send, the CQ does not offer ('CL-111-02'): the messages to a station
    // that answers must be made, under euVHF also with its grid locator, callsign and serial.
    let answerable = match basis.activity {
        Activity::FieldDay | Activity::Rtty | Activity::EuVhf => {
            with_station(own, STAND_IN_CALLSIGN, basis).is_some()
        }
        _ => true,
    };
    if !answerable {
        return None;
    }
    let callsign = &own.callsign;
    let to_send = if is_standard(callsign) {
        format!("{word} {callsign} {}", own.grid())
    } else {
        format!("CQ {callsign}")
    };
    text(Number::Tx6, to_send, None)
}

/// Tx1 to Tx5 with the station of callsign `other`, in capitals; None where they cannot be made.
pub fn with_station(own: &Own, other: &str, basis: &Basis) -> Option<Vec<Text>> {
    let my = &own.callsign;
    let (my_standard, other_standard) = (is_standard(my), is_standard(other));
    if !my_standard && !other_standard {
        return None;
    }
    let both = format!("{other} {my}");
    let other_hashed = format!("<{other}> {my}");
    let my_hashed = format!("{other} <{my}>");
    // The form of the messages with words of a standard message, and of those of one word, where
    // the nonstandard callsign is written in full.
    let (with_exchange, with_word) = match (my_standard, other_standard) {
        (true, true) => (&both, &both),
        (true, false) => (&other_hashed, &my_hashed),
        (false, _) => (&my_hashed, &other_hashed),
    };
    let exchange = exchange(own, basis)?;
    let callsigns_of_exchange = match basis.activity {
        Activity::EuVhf => {
            if my.len() > EU_VHF_LONGEST_CALLSIGN
                || my.len() + other.len() > EU_VHF_LONGEST_CALLSIGNS
            {
                return None;
            }
            format!("<{other}> <{my}>")
        }
        // The packer itself hashes the callsign and writes it in angle brackets; it takes no text
        // that has them.
        Activity::FieldDay | Activity::Rtty => both.clone(),
        _ => with_exchange.clone(),
    };
    let words = exchange.words();
    let tx1 = if my_standard {
        format!("{with_exchange} {}", own.grid())
    } else {
        other_hashed.clone()
    };
    let tx2 = format!("{callsigns_of_exchange} {words}");
    let roger = if exchange.exchange.exchange_kind == QSOExchangeKind::Report {
        "R"
    } else {
        "R "
    };
    let thanks = if basis.with_thanks { "TU; " } else { "" };
    let tx3 = format!("{thanks}{callsigns_of_exchange} {roger}{words}");
    let tx4 = match basis.tx4_form {
        Tx4Form::Rrr => format!("{with_word} RRR"),
        Tx4Form::Rr73 => format!("{with_word} RR73"),
    };
    let tx5 = format!("{with_word} 73");
    [
        (Number::Tx1, tx1, None),
        (Number::Tx2, tx2, Some(&exchange)),
        (Number::Tx3, tx3, Some(&exchange)),
        (Number::Tx4, tx4, None),
        (Number::Tx5, tx5, None),
    ]
    .into_iter()
    .map(|(number, to_send, exchange)| text(number, to_send, exchange))
    .collect()
}

impl Own {
    fn grid(&self) -> &str {
        self.grid_locator
            .get(..GRID_CHARACTERS)
            .unwrap_or(&self.grid_locator)
    }
}

/// The QSO exchange the QSO sends.
struct Sent {
    exchange: QSOExchange,
    is_contest_serial: bool,
}

impl Sent {
    /// Its words in the message.
    fn words(&self) -> String {
        match (&self.exchange.text_value, self.exchange.numeric_value) {
            (Some(text), _) => text.clone(),
            (None, Some(number)) => report_text(number),
            (None, None) => String::new(),
        }
    }
}

/// None where the activity needs something that is not there.
fn exchange(own: &Own, basis: &Basis) -> Option<Sent> {
    let sent = |exchange_kind, text_value: String, numeric_value, is_contest_serial| Sent {
        exchange: QSOExchange {
            exchange_kind,
            text_value: Some(text_value),
            numeric_value,
        },
        is_contest_serial,
    };
    let strength = ((basis.report_db + 36) / 6).clamp(2, 9);
    Some(match basis.activity {
        Activity::None | Activity::Hound => Sent {
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Report,
                text_value: None,
                numeric_value: Some(basis.report_db),
            },
            is_contest_serial: false,
        },
        Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi => {
            sent(QSOExchangeKind::Grid, own.grid().to_string(), None, false)
        }
        Activity::FieldDay => sent(
            QSOExchangeKind::StateOrProvince,
            written_exchange(basis)?,
            None,
            false,
        ),
        Activity::Rtty => {
            let written = written_exchange(basis)?;
            let (serial, is_contest_serial) = if is_serial_word(&written) {
                (Some(basis.contest_serial), true)
            } else if written.len() == 4 && written.bytes().all(|c| c.is_ascii_digit()) {
                (written.parse().ok(), false)
            } else {
                (None, false)
            };
            match serial {
                Some(serial) if (1..=RTTY_HIGHEST_SERIAL).contains(&serial) => sent(
                    QSOExchangeKind::Serial,
                    format!("5{strength}9 {serial:04}"),
                    i32::try_from(serial).ok(),
                    is_contest_serial,
                ),
                Some(_) => return None,
                None => {
                    let words = format!("5{strength}9 {written}");
                    sent(QSOExchangeKind::StateOrProvince, words, None, false)
                }
            }
        }
        Activity::EuVhf => {
            let serial = basis.contest_serial;
            if own.grid_locator.len() != EU_VHF_LOCATOR_CHARACTERS
                || !(1..=EU_VHF_HIGHEST_SERIAL).contains(&serial)
            {
                return None;
            }
            let words = format!("5{strength}{serial:04} {}", own.grid_locator);
            let number = i32::try_from(serial).ok();
            sent(QSOExchangeKind::Serial, words, number, true)
        }
    })
}

/// The message of a text; None where the packer does not take it as what it is meant for.
fn text(number: Number, to_send: String, sent: Option<&Sent>) -> Option<Text> {
    let no_callsigns = HashedCallsignTable {
        hashed_callsigns: Vec::new(),
    };
    let packed = pack_text(&to_send, &no_callsigns)?;
    if matches!(
        packed.family,
        MessageFamily::FreeText
            | MessageFamily::Telemetry
            | MessageFamily::Wspr
            | MessageFamily::Dxpedition
    ) || without_brackets(&packed.text) != without_brackets(&to_send)
    {
        return None;
    }
    Some(Text {
        number,
        to_send,
        on_air: packed.text,
        exchange: sent.map(|sent| sent.exchange.clone()),
        carries_contest_serial: sent.is_some_and(|sent| sent.is_contest_serial),
    })
}

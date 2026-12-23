//! TC-004-005: the text and the fields of a decoded message of each family (CL-007-09).
//!
//! The text expected is the one jt9 prints for the same audio; the fields are the words of
//! PayloadFields in it. The hash values are those of the callsigns transmitted.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::families::{self, FAMILIES};
use common::reference;
use common::signal::*;
use common::*;
use wsjt_rust_receive::CallsignFieldKind::{IsCallsign, IsHash, IsToken};
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::PayloadFields as Fields;
use wsjt_rust_receive::QSOExchangeKind::{self, *};
use wsjt_rust_receive::*;

fn callsign(text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: IsCallsign,
        text: Some(text.into()),
        hash_bits: None,
        hash_value: None,
    }
}

fn token(text: &str) -> CallsignField {
    CallsignField {
        callsign_kind: IsToken,
        ..callsign(text)
    }
}

/// The field of a hashed callsign whose callsign is not known.
fn unknown(hashed: &str, bits: u32) -> CallsignField {
    CallsignField {
        callsign_kind: IsHash,
        text: None,
        hash_bits: Some(bits),
        hash_value: Some(hash(hashed, bits)),
    }
}

fn known(hashed: &str, bits: u32) -> CallsignField {
    CallsignField {
        text: Some(format!("<{hashed}>")),
        ..unknown(hashed, bits)
    }
}

fn word(kind: QSOExchangeKind, text: &str) -> QSOExchange {
    QSOExchange {
        exchange_kind: kind,
        text_value: Some(text.into()),
        numeric_value: None,
    }
}

fn value(kind: QSOExchangeKind, value: i32) -> QSOExchange {
    QSOExchange {
        exchange_kind: kind,
        text_value: None,
        numeric_value: Some(value),
    }
}

fn no_exchange() -> QSOExchange {
    QSOExchange {
        exchange_kind: Blank,
        text_value: None,
        numeric_value: None,
    }
}

fn standard(
    to: CallsignField,
    from: CallsignField,
    ack: bool,
    exchange: QSOExchange,
) -> Option<Fields> {
    Some(Fields::Standard(StandardFields {
        to_callsign: to,
        from_callsign: from,
        ack,
        exchange,
    }))
}

/// A Bench with jt9's own callsigns and grid locator in the knowledge.
fn as_jt9() -> Bench {
    Bench::at_t0(|w| {
        w.callsign = "K1ABC".into();
        w.context = APrioriContext {
            qso_active: false,
            ..qso_with("W9XYZ", Some("EN37"), 0)
        };
        w.tx_offset_hz = 1500.0;
    })
}

/// Decodes the period of this family: each message has the text of jt9, the family and, in the
/// order of the texts, these fields.
#[track_caller]
fn assert_family(name: &str, fields: &[Option<Fields>]) {
    let (_, family, texts) = FAMILIES.into_iter().find(|f| f.0 == name).unwrap();
    assert_eq!(texts.len(), fields.len());
    let mut b = as_jt9();
    b.feed(&families::audio(texts));
    let given = b.messages();
    assert_eq!(given.len(), texts.len(), "{:?}", b.texts());
    let written = reference::jt9(&format!("families/{name}.txt"));
    for (n, (text, fields)) in texts.iter().zip(fields).enumerate() {
        let near = |hz: f64| (hz - families::hz(n)).abs() < 10.0;
        let given = given.iter().find(|m| near(m.frequency_hz));
        let given = given.unwrap_or_else(|| panic!("a message for {text:?}"));
        let written = written.iter().find(|e| near(e.hz));
        let written = written.unwrap_or_else(|| panic!("jt9 prints {text:?}"));
        assert_eq!(given.content, written.text);
        assert_eq!(given.family, Some(family), "{text:?}");
        assert_eq!(given.fields, *fields, "{text:?}");
    }
}

// Proves: TC-004-005-P
#[test]
fn standard_message_gives_to_from_r_and_exchange() {
    let (k1abc, w9xyz) = (|| callsign("K1ABC"), || callsign("W9XYZ"));
    assert_family(
        "standard",
        &[
            standard(token("CQ DX"), k1abc(), false, word(Grid, "FN42")),
            standard(k1abc(), w9xyz(), true, value(Report, -9)),
            standard(w9xyz(), k1abc(), true, word(Grid, "FN42")),
            standard(k1abc(), w9xyz(), false, no_exchange()),
            standard(w9xyz(), k1abc(), false, word(RogerOr73, "RRR")),
            standard(w9xyz(), unknown("PJ4/K1ABC", 22), false, value(Report, -11)),
        ],
    );
}

// Factor: messageFamily=portable
// Proves: TC-004-005-P
#[test]
fn portable_message_gives_its_callsign_with_the_suffix() {
    let (g4abc, pa9xyz) = (|| callsign("G4ABC/P"), || callsign("PA9XYZ"));
    assert_family(
        "portable",
        &[
            standard(token("CQ"), g4abc(), false, word(Grid, "IO91")),
            standard(g4abc(), pa9xyz(), false, word(Grid, "JO22")),
            standard(pa9xyz(), g4abc(), false, word(RogerOr73, "RR73")),
        ],
    );
}

// Factor: messageFamily=freeText
// Proves: TC-004-005-P
#[test]
fn free_text_gives_its_text() {
    let free = |text: &str| Some(Fields::FreeText(FreeTextFields { value: text.into() }));
    assert_family("free-text", &[free("TNX BOB 73 GL"), free("QRP 5W DIPOLE")]);
}

// Factor: messageFamily=dxpedition
// Proves: TC-004-005-P
#[test]
fn dxpedition_message_gives_both_callsigns_the_foxs_hash_and_the_report() {
    assert_family(
        "dxpedition",
        &[Some(Fields::Dxpedition(DXpeditionFields {
            first_callsign: callsign("K1ABC"),
            second_callsign: callsign("W9XYZ"),
            hashed_callsign: unknown("KH1/KH7Z", 10),
            report_db: -8,
        }))],
    );
}

// Factor: messageFamily=fieldDay
// Proves: TC-004-005-P
#[test]
fn field_day_message_gives_transmitters_class_and_section() {
    let field_day = |to, from, ack, transmitters, class: &str, section: &str| {
        Some(Fields::FieldDay(FieldDayFields {
            to_callsign: to,
            from_callsign: from,
            ack,
            transmitters,
            class: class.into(),
            section: section.into(),
        }))
    };
    let (k1abc, w9xyz) = (|| callsign("K1ABC"), || callsign("W9XYZ"));
    assert_family(
        "field-day",
        &[
            field_day(w9xyz(), k1abc(), false, 16, "D", "NB"),
            field_day(k1abc(), w9xyz(), true, 17, "B", "EMA"),
            field_day(unknown("PJ4/K1ABC", 22), w9xyz(), false, 6, "A", "WI"),
        ],
    );
}

// Factor: messageFamily=telemetry
// Proves: TC-004-005-P
#[test]
fn telemetry_gives_its_digits() {
    let digits = |text: &str| Some(Fields::Telemetry(TelemetryFields { value: text.into() }));
    assert_family(
        "telemetry",
        &[digits("123456789ABCDEF012"), digits("7FFFFFFFFFFFFFFFFF")],
    );
}

// Factor: messageFamily=wspr
// Proves: TC-004-005-P
#[test]
fn wspr_message_gives_its_text_and_no_fields() {
    assert_family("wspr", &[None, None]);
}

// Factor: messageFamily=rttyRoundup
// Proves: TC-004-005-P
#[test]
fn rtty_roundup_message_gives_rst_and_state_or_serial() {
    let rtty = |to, from, ack, rst, exchange| {
        Some(Fields::RttyRoundup(RTTYRoundupFields {
            tu: false,
            to_callsign: callsign(to),
            from_callsign: callsign(from),
            ack,
            rst,
            exchange,
        }))
    };
    assert_family(
        "rtty-roundup",
        &[
            rtty("K1ABC", "W9XYZ", true, 589, word(StateOrProvince, "MA")),
            rtty("W9XYZ", "G8ABC", false, 529, value(Serial, 7999)),
        ],
    );
}

// Factor: messageFamily=rttyRoundup, its TU shown under the contest activity; from the requirement
// Proves: TC-004-005-P
#[test]
fn rtty_roundup_message_gives_tu() {
    let text = "TU; K1ABC W9XYZ 579 WI";
    let mut b = Bench::at_t0(|w| w.activity = Activity::Rtty);
    b.feed(&period(Ft8, &[signal(text, 900.0)], 951));
    assert_eq!(b.texts(), [text]);
    let expected = Fields::RttyRoundup(RTTYRoundupFields {
        tu: true,
        to_callsign: callsign("K1ABC"),
        from_callsign: callsign("W9XYZ"),
        ack: false,
        rst: 579,
        exchange: word(StateOrProvince, "WI"),
    });
    assert_eq!(b.messages()[0].fields, Some(expected));
}

// Factor: messageFamily=nonstandard
// Proves: TC-004-005-P
#[test]
fn nonstandard_message_gives_the_full_and_the_hashed_callsign_and_their_order() {
    let nonstandard = |full, hashed, hash_second, cq, roger: &str| {
        Some(Fields::Nonstandard(NonstandardFields {
            full_callsign: callsign(full),
            hashed_callsign: hashed,
            hash_second,
            cq,
            roger_word: roger.into(),
        }))
    };
    let w9xyz = || known("W9XYZ", 12);
    assert_family(
        "nonstandard",
        &[
            nonstandard("KH1/KH7Z", unknown("KH1/KH7Z", 12), false, true, ""),
            nonstandard("PJ4/K1ABC", w9xyz(), false, false, "RRR"),
            nonstandard("YW18FIFA", w9xyz(), true, false, "RRR"),
            nonstandard("YW18FIFA", unknown("KA1ABC", 12), false, false, "RR73"),
            nonstandard("YW18FIFA", w9xyz(), false, false, ""),
        ],
    );
}

// Factor: messageFamily=nonstandard, a CQ before and after its callsign is learned; from the
// requirement
// Proves: TC-004-005-E
#[test]
fn nonstandard_cq_gives_the_hash_of_its_callsign_and_once_learned_the_callsign() {
    const KH1: &str = "KH1/KH7Z";
    let mut b = as_jt9();
    // The hash is looked up before the message teaches its callsign.
    for hashed_callsign in [unknown(KH1, 12), known(KH1, 12)] {
        b.take();
        b.feed(&period(Ft8, &[signal("CQ KH1/KH7Z", 900.0)], 953));
        assert_eq!(b.texts(), ["CQ KH1/KH7Z"]);
        let expected = Fields::Nonstandard(NonstandardFields {
            full_callsign: callsign(KH1),
            hashed_callsign,
            hash_second: false,
            cq: true,
            roger_word: String::new(),
        });
        assert_eq!(b.messages()[0].fields, Some(expected));
    }
}

// Factor: base run, a callsign number with no callsign assigned, the first and the last and those
// beside them; from the requirement
// Proves: TC-004-005-E
#[test]
fn unassigned_callsign_number_is_a_hash_without_a_hash() {
    let unassigned = || CallsignField {
        callsign_kind: IsHash,
        text: None,
        hash_bits: None,
        hash_value: None,
    };
    let lowest_hash = CallsignField {
        hash_bits: Some(22),
        hash_value: Some(0),
        ..unassigned()
    };
    for (number, text, to) in [
        (532_443, "CQ ZZZZ W9XYZ EN37", token("CQ ZZZZ")),
        (532_444, "<...> W9XYZ EN37", unassigned()),
        (2_063_591, "<...> W9XYZ EN37", unassigned()),
        (2_063_592, "<...> W9XYZ EN37", lowest_hash),
    ] {
        let mut payload = bits77("K1ABC W9XYZ EN37");
        for (n, bit) in payload[..28].iter_mut().enumerate() {
            *bit = (number >> (27 - n) & 1) as u8;
        }
        let payload: String = payload.map(|bit| char::from(b'0' + bit)).iter().collect();
        let mut b = as_jt9();
        b.feed(&period(Ft8, &[signal(&payload, 900.0)], 954));
        assert_eq!(b.texts(), [text], "{number}");
        let expected = standard(to, callsign("W9XYZ"), false, word(Grid, "EN37"));
        assert_eq!(b.messages()[0].fields, expected, "{number}");
    }
}

/// The grid number g15 of a four-character locator (Protocol.md 1.4.1): two letters A to R, two
/// digits.
fn grid_number(locator: &str) -> u32 {
    let b = locator.as_bytes();
    let letters = u32::from(b[0] - b'A') * 18 + u32::from(b[1] - b'A');
    (letters * 10 + u32::from(b[2] - b'0')) * 10 + u32::from(b[3] - b'0')
}

// Factor: rr73InGridField=true
// Proves: TC-004-005-P
#[test]
fn grid_field_holding_the_locator_rr73_gives_the_word_rr73() {
    // The standard layout (Protocol.md 1.2): g15 is bits 60 to 74, counted from 1.
    const G15: std::ops::Range<usize> = 59..74;
    let read = |bits: &[u8]| bits.iter().fold(0u32, |n, bit| n * 2 + u32::from(*bit));
    let mut payload = bits77("HB9BLA SP8WB RR73");
    // The word RR73 is a special value above the grid numbers: this is not yet the case.
    let number = grid_number("RR73");
    assert_eq!(number, 32_373);
    assert_ne!(
        read(&payload[G15]),
        number,
        "inconclusive: the field holds the word"
    );
    for (n, bit) in payload[G15].iter_mut().enumerate() {
        *bit = (number >> (14 - n) & 1) as u8;
    }
    assert_eq!(read(&payload[G15]), number);
    let payload: String = payload.map(|bit| char::from(b'0' + bit)).iter().collect();
    let mut b = as_jt9();
    b.feed(&period(Ft8, &[signal(&payload, 900.0)], 955));
    assert_eq!(b.texts(), ["HB9BLA SP8WB RR73"]);
    let expected = standard(
        callsign("HB9BLA"),
        callsign("SP8WB"),
        false,
        word(RogerOr73, "RR73"),
    );
    assert_eq!(b.messages()[0].fields, expected);
}

// Factor: messageFamily=euVHF
// Proves: TC-004-005-P
#[test]
fn eu_vhf_message_gives_both_hashes_rs_serial_and_locator() {
    let eu_vhf = |to, from, ack, rs, contest_serial, locator: &str| {
        Some(Fields::EuVhf(EuVHFFields {
            to_callsign: to,
            from_callsign: from,
            ack,
            rs,
            contest_serial,
            locator: locator.into(),
        }))
    };
    let (to, from) = (unknown("PA9XYZ", 12), unknown("G4ABC/P", 22));
    let (second_to, second_from) = (unknown("HB9BLA", 12), known("K1ABC", 22));
    assert_family(
        "eu-vhf",
        &[
            eu_vhf(to, from, false, 57, 123, "IO91NP"),
            eu_vhf(second_to, second_from, true, 59, 3, "FN42AX"),
        ],
    );
}

// Factor: base run, a payload of a type WSJT-X's unpacker rejects; from the requirement
// Proves: TC-004-005-N
#[test]
fn payload_the_unpacker_rejects_gives_no_message() {
    // The message type stands in the last bits: i3 = 6, and i3 = 0 with n3 = 7.
    let reserved = ["110", "111000"].map(|kind| "1".repeat(77 - kind.len()) + kind);
    for mode in [Ft8, Ft4] {
        let mut b = Bench::at_t0(|w| w.mode = mode);
        let signals = [
            cq(0),
            signal(&reserved[0], 1000.0),
            signal(&reserved[1], 1500.0),
        ];
        b.feed(&period(mode, &signals, 952));
        assert_eq!(b.texts(), said(&[cq(0)]), "{mode:?}");
    }
}

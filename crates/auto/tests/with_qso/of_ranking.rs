//! A decoded message as ranking's crate defines it: the same values in its own types. The tests of
//! the manual selector use it too.

use wsjt_rust_bandpicture as bp;
use wsjt_rust_ranking::band_picture as rp;
use wsjt_rust_ranking::qso as rq;

pub fn of_ranking(message: &bp::DecodedMessage) -> rp::DecodedMessage {
    let (family, fields) = match message.fields.as_ref().expect("a message with fields") {
        bp::PayloadFields::Standard(f) => (
            rp::MessageFamily::Standard,
            rp::PayloadFields::Standard(rp::StandardFields {
                to_callsign: callsign(&f.to_callsign),
                from_callsign: callsign(&f.from_callsign),
                ack: f.ack,
                exchange: exchange(&f.exchange),
            }),
        ),
        bp::PayloadFields::Dxpedition(f) => (
            rp::MessageFamily::Dxpedition,
            rp::PayloadFields::Dxpedition(rp::DXpeditionFields {
                first_callsign: callsign(&f.first_callsign),
                second_callsign: callsign(&f.second_callsign),
                hashed_callsign: callsign(&f.hashed_callsign),
                report_db: f.report_db,
            }),
        ),
        bp::PayloadFields::FreeText(f) => (
            rp::MessageFamily::FreeText,
            rp::PayloadFields::FreeText(rp::FreeTextFields {
                value: f.value.clone(),
            }),
        ),
        other => panic!("no test of a selector gives {other:?}"),
    };
    rp::DecodedMessage {
        content: message.content.clone(),
        frequency_hz: message.frequency_hz,
        period_start_ms: message.period_start_ms,
        snr_db: message.snr_db,
        dt_s: message.dt_s,
        a_priori: message.a_priori,
        low_confidence: message.low_confidence,
        family: Some(family),
        fields: Some(fields),
        message_number: message.message_number,
        for_rx_frequency: message.for_rx_frequency,
    }
}

fn callsign(field: &bp::CallsignField) -> rp::CallsignField {
    rp::CallsignField {
        callsign_kind: match field.callsign_kind {
            bp::CallsignFieldKind::IsCallsign => rp::CallsignFieldKind::IsCallsign,
            bp::CallsignFieldKind::IsToken => rp::CallsignFieldKind::IsToken,
            bp::CallsignFieldKind::IsHash => rp::CallsignFieldKind::IsHash,
        },
        text: field.text.clone(),
        hash_bits: field.hash_bits,
        hash_value: field.hash_value,
    }
}

fn exchange(of: &bp::QSOExchange) -> rq::QSOExchange {
    rq::QSOExchange {
        exchange_kind: match of.exchange_kind {
            bp::QSOExchangeKind::Blank => rq::QSOExchangeKind::Blank,
            bp::QSOExchangeKind::Grid => rq::QSOExchangeKind::Grid,
            bp::QSOExchangeKind::Report => rq::QSOExchangeKind::Report,
            bp::QSOExchangeKind::RogerOr73 => rq::QSOExchangeKind::RogerOr73,
            bp::QSOExchangeKind::StateOrProvince => rq::QSOExchangeKind::StateOrProvince,
            bp::QSOExchangeKind::Serial => rq::QSOExchangeKind::Serial,
        },
        text_value: of.text_value.clone(),
        numeric_value: of.numeric_value,
    }
}

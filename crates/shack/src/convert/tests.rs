//! Tests of the conversions: a value goes to the reader's crate and back unchanged, and a number
//! keeps to the limits of its type.

use super::*;

#[test]
fn a_decoded_message_comes_back_as_it_went() {
    let field = |text: &str| band_picture::CallsignField {
        callsign_kind: band_picture::CallsignFieldKind::IsHash,
        text: Some(text.to_owned()),
        hash_bits: Some(12),
        hash_value: Some(77),
    };
    let message = band_picture::DecodedMessage {
        content: "<HB9BLA> K1ABC R 579 MA".to_owned(),
        frequency_hz: 1234.5,
        period_start_ms: 15_000,
        snr_db: -7,
        dt_s: 0.2,
        a_priori: Some(3),
        low_confidence: true,
        family: Some(band_picture::MessageFamily::RttyRoundup),
        fields: Some(band_picture::PayloadFields::RttyRoundup(
            band_picture::RTTYRoundupFields {
                tu: true,
                to_callsign: field("HB9BLA"),
                from_callsign: field("K1ABC"),
                ack: true,
                rst: 579,
                exchange: band_picture::QSOExchange {
                    exchange_kind: band_picture::QSOExchangeKind::StateOrProvince,
                    text_value: Some("MA".to_owned()),
                    numeric_value: None,
                },
            },
        )),
        message_number: 9,
        for_rx_frequency: true,
    };
    let there: ranking::DecodedMessage = message.clone().convert();
    let back: band_picture::DecodedMessage = there.convert();
    assert_eq!(back, message);
}

#[test]
fn a_number_outside_its_type_stays_at_the_nearest() {
    let narrowed = |number: i64| -> (u32, i32) { (number.convert(), number.convert()) };
    assert_eq!(narrowed(-3), (0, -3));
    assert_eq!(narrowed(i64::MAX), (u32::MAX, i32::MAX));
    assert_eq!(narrowed(i64::MIN), (0, i32::MIN));
}

#[test]
fn every_letter_is_written_as_itself() {
    for letter in crate::shack::STATION_LETTERS {
        let written: String = letter.convert();
        assert_eq!(written, format!("{letter:?}"));
    }
}

use super::*;
use crate::pack::pack;
use crate::payload::PayloadWriter;

fn payload_of(text: &str) -> Payload {
    pack(text, &CallsignTable::default())
        .unwrap_or_else(|| panic!("{text} cannot be encoded"))
        .payload
}

fn text_with(payload: Payload, table: &CallsignTable, known: KnownCallsigns<'_>) -> Option<String> {
    unpack(payload, table, known).map(|unpacked| unpacked.text)
}

const KNOWN: KnownCallsigns<'static> = KnownCallsigns {
    own: "K1ABC",
    other: "PJ4/W9XYZ",
};

#[test]
fn an_unknown_hash_shows_no_callsign_and_its_field_has_no_text() {
    let payload = payload_of("<YW18FIFA> KA1ABC 73");
    let unpacked = unpack(payload, &CallsignTable::default(), KNOWN).expect("a message");
    assert_eq!(unpacked.text, "<...> KA1ABC 73");
    let Some(PayloadFields::Standard(fields)) = unpacked.fields else {
        panic!("no standard fields");
    };
    assert_eq!(fields.to_callsign.text, None);
    assert_eq!(fields.to_callsign.hash_bits, Some(22));
    assert_eq!(fields.to_callsign.hash_value, Some(hash_22("YW18FIFA")));
    assert_eq!(unpacked.learned.as_deref(), Some("KA1ABC"));
}

#[test]
fn the_known_callsigns_are_shown_after_the_lookup() {
    let none = CallsignTable::default();
    let standard = payload_of("<K1ABC> W9XYZ 73");
    let shown = text_with(standard, &none, KNOWN);
    assert_eq!(shown.as_deref(), Some("<K1ABC> W9XYZ 73"));

    let nonstandard = payload_of("<K1ABC> YW18FIFA RRR");
    let shown = text_with(nonstandard, &none, KNOWN);
    assert_eq!(shown.as_deref(), Some("<K1ABC> YW18FIFA RRR"));

    let from_fox = payload_of("W1AW RR73; W9XYZ <PJ4/W9XYZ> -08");
    let shown = text_with(from_fox, &none, KNOWN);
    assert_eq!(shown.as_deref(), Some("W1AW RR73; W9XYZ <PJ4/W9XYZ> -08"));
}

#[test]
fn another_callsign_with_the_own_hash_gives_way_only_to_the_other_station() {
    let mut table = CallsignTable::default();
    let same_hash = (0..100_000)
        .map(|number| format!("X{number:05}"))
        .find(|callsign| hash_12(callsign) == hash_12("K1ABC"))
        .expect("a callsign with the same hash");
    table.learn(&same_hash, "K1ABC");

    let from_other = text_with(payload_of("<K1ABC> PJ4/W9XYZ RRR"), &table, KNOWN);
    assert_eq!(from_other.as_deref(), Some("<K1ABC> PJ4/W9XYZ RRR"));
    let from_another = text_with(payload_of("<K1ABC> YW18FIFA RRR"), &table, KNOWN);
    assert_eq!(from_another, Some(format!("<{same_hash}> YW18FIFA RRR")));
}

#[test]
fn what_the_unpacker_rejects_gives_no_message() {
    let table = CallsignTable::default();
    let standard = |to: u32, ack: bool, tail: u32| {
        let from = payload_of("K1ABC W9XYZ").field(30, 28);
        PayloadWriter::default()
            .put(to, 28)
            .put(false, 1)
            .put(from, 28)
            .put(false, 1)
            .put(ack, 1)
            .put(tail, 15)
            .put(1u32, 3)
            .done()
    };
    let text = |payload| text_with(payload, &table, KnownCallsigns::default());

    assert_eq!(text(Payload(0)), None, "a blank free text");
    assert_eq!(text(Payload(6)), None, "a reserved type");
    assert_eq!(text(Payload(2 << 3)), None, "a reserved subtype");
    assert_eq!(text(standard(2, false, GRIDS)), None, "no tail");
    assert_eq!(text(standard(2, true, 10_342)), None, "CQ with R");
    assert_eq!(text(standard(2, false, GRIDS + 2)), None, "CQ with RRR");
    let letters_apart = CQ_LETTERS + 27 * 27 + 1;
    assert_eq!(text(standard(letters_apart, false, 1)), None, "CQ A A");
    assert_eq!(
        text(standard(2, false, 10_342)).as_deref(),
        Some("CQ W9XYZ FN42")
    );
    assert_eq!(
        text(standard(1, false, GRIDS + 367)).as_deref(),
        Some("QRZ W9XYZ 231")
    );
}

#[test]
fn the_fields_hold_the_values_of_the_words() {
    let fields = |text: &str| {
        unpack(payload_of(text), &CallsignTable::default(), KNOWN)
            .and_then(|unpacked| unpacked.fields)
    };
    let Some(PayloadFields::Standard(standard)) = fields("CQ DX K1ABC/R FN42") else {
        panic!("no standard fields");
    };
    assert_eq!(
        standard.to_callsign.callsign_kind,
        CallsignFieldKind::IsToken
    );
    assert_eq!(standard.to_callsign.text.as_deref(), Some("CQ DX"));
    assert_eq!(standard.from_callsign.text.as_deref(), Some("K1ABC/R"));
    assert_eq!(standard.exchange.exchange_kind, QSOExchangeKind::Grid);

    let Some(PayloadFields::FieldDay(field_day)) = fields("K1ABC W9XYZ R 17B EMA") else {
        panic!("no Field Day fields");
    };
    assert!(field_day.ack);
    assert_eq!(field_day.transmitters, 17);
    assert_eq!(field_day.class, "B");
    assert_eq!(field_day.section, "EMA");

    assert_eq!(fields("K1ABC FN42 37"), None);
}

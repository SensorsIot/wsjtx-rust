use super::*;

fn exchange(
    exchange_kind: QSOExchangeKind,
    text: Option<&str>,
    numeric_value: Option<i32>,
) -> QSOExchange {
    QSOExchange {
        exchange_kind,
        text_value: text.map(str::to_string),
        numeric_value,
    }
}

#[test]
fn each_activity_gives_the_fields_of_its_exchange() {
    let serial = exchange(QSOExchangeKind::Serial, Some("579 0123"), Some(123));
    let fields = exchange_fields(Activity::Rtty, Some(&serial));
    assert_eq!(fields.rst.as_deref(), Some("579"));
    assert_eq!(fields.serial.as_deref(), Some("0123"));
    assert_eq!(fields.string.as_deref(), Some("579 0123"));
    assert_eq!(fields.state, None);

    let eu_vhf = exchange(QSOExchangeKind::Serial, Some("570123 JO22DB"), Some(123));
    let fields = exchange_fields(Activity::EuVhf, Some(&eu_vhf));
    assert_eq!(fields.rst.as_deref(), Some("57"));
    assert_eq!(fields.serial.as_deref(), Some("0123"));

    let field_day = exchange(QSOExchangeKind::StateOrProvince, Some("1A EMA"), None);
    let fields = exchange_fields(Activity::FieldDay, Some(&field_day));
    assert_eq!(fields.class.as_deref(), Some("1A"));
    assert_eq!(fields.section.as_deref(), Some("EMA"));
    assert_eq!((fields.rst, fields.state), (None, None));

    let report = exchange(QSOExchangeKind::Report, None, Some(3));
    let fields = exchange_fields(Activity::None, Some(&report));
    assert_eq!((fields.rst.as_deref(), fields.string), (Some("+03"), None));
    let fields = exchange_fields(Activity::NaVhf, Some(&report));
    assert_eq!((fields.rst, fields.string.as_deref()), (None, Some("+03")));
}

#[test]
fn the_identity_has_the_version_and_the_variant() {
    assert_eq!(uuid([0, 0]), "00000000-0000-4000-8000-000000000000");
    assert_eq!(
        uuid([u64::MAX, u64::MAX]),
        "ffffffff-ffff-4fff-bfff-ffffffffffff"
    );
}

#[test]
fn a_band_holds_its_edges() {
    assert_eq!(band(14_000_000.0).as_deref(), Some("20m"));
    assert_eq!(band(14_350_000.0).as_deref(), Some("20m"));
    assert_eq!(band(14_350_000.5), None);
}

#[test]
fn the_log_allows_a_callsign_with_a_digit() {
    assert!(allows_callsign("PJ4/K1ABC"));
    for refused in ["K1", "ABCDEF", "K1ABC/ABCDEFGH", "K1ABC.", "k1abc"] {
        assert!(!allows_callsign(refused), "{refused}");
    }
}

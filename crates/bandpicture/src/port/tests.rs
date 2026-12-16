use super::*;

#[test]
fn whole_numbers_are_taken_however_json_writes_them() {
    let cases = [
        ("12", Some(12)),
        ("-12", Some(-12)),
        ("12.0", Some(12)),
        ("1.2e1", Some(12)),
        ("12.5", None),
        ("9223372036854775807", Some(i64::MAX)),
        ("9223372036854775808", None),
        ("1e300", None),
        ("\"12\"", None),
        ("true", None),
        ("null", None),
    ];
    for (json, expected) in cases {
        let value: Value = serde_json::from_str(json).unwrap();
        assert_eq!(whole_number(&value), expected, "{json}");
    }
}

#[test]
fn no_payload_makes_the_parser_panic() {
    let whole = br#"{"sc":"HB9ABC","rc":"K1ABC/P","md":"FT8","b":"20m","t":1,"t_tx":2,"rp":-3}"#;
    assert!(PSKSpot::from_payload(whole).is_some());
    for place in 0..whole.len() {
        assert_eq!(PSKSpot::from_payload(&whole[..place]), None);
        for byte in 0..=u8::MAX {
            let mut changed = whole.to_vec();
            changed[place] = byte;
            let _ = PSKSpot::from_payload(&changed);
        }
    }
    let deep = [b'['; 4096];
    assert_eq!(PSKSpot::from_payload(&deep), None);
}

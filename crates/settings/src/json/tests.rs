use super::{parse, Json};

#[test]
fn a_name_twice_in_one_object_is_found_at_any_depth() {
    let once = |text: &str| parse(text).unwrap().names_once();
    assert!(once(r#"{"a":{"a":1},"b":[{"a":1},{"a":1}]}"#));
    for text in [
        r#"{"a":1,"a":1}"#,
        r#"{"a":1,"\u0061":1}"#,
        r#"[{"b":{"a":1,"a":2}}]"#,
    ] {
        assert!(!once(text), "{text}");
    }
}

#[test]
fn an_object_keeps_its_members_in_order_with_a_repeated_name() {
    let value = parse(r#" {"2": 100, "1": "5", "2": 3} "#).unwrap();
    assert_eq!(
        value,
        Json::Object(vec![
            ("2".into(), Json::Number("100".into())),
            ("1".into(), Json::String("5".into())),
            ("2".into(), Json::Number("3".into())),
        ])
    );
}

#[test]
fn letters_beyond_ascii_and_each_kind_of_value_are_read() {
    let value = parse(r#"["a\"b\\cé😀", null, true, -1.5e3]"#).unwrap();
    assert_eq!(
        value,
        Json::Array(vec![
            Json::String("a\"b\\c\u{e9}\u{1F600}".into()),
            Json::Null,
            Json::Bool(true),
            Json::Number("-1.5e3".into()),
        ])
    );
}

#[test]
fn every_short_escape_is_read_and_a_broken_escape_is_refused() {
    for (escape, read) in [
        (r#"\""#, "\""),
        (r"\\", "\\"),
        (r"\/", "/"),
        (r"\b", "\u{8}"),
        (r"\f", "\u{c}"),
        (r"\n", "\n"),
        (r"\r", "\r"),
        (r"\t", "\t"),
    ] {
        let value = parse(&format!(r#""a{escape}z""#));
        assert_eq!(value, Some(Json::String(format!("a{read}z"))), "{escape}");
    }
    for escape in [
        r"\x",
        r"\",
        r"\u",
        r"\u00e",
        r"\u00g9",
        r"\u+0e9",
        r"\ud83d",
        r"\ud83d\n",
        r"\ud83dA",
        r"\ud83d\ud83d",
        r"\ude00",
    ] {
        assert_eq!(parse(&format!(r#""a{escape}z""#)), None, "{escape}");
        assert_eq!(parse(&format!(r#""a{escape}"#)), None, "{escape} cut off");
    }
}

#[test]
fn a_unicode_escape_is_read_and_a_broken_surrogate_pair_is_refused() {
    // The backslash is put in at run time: an escape written out here can be stored as its letter.
    for (units, read) in [
        ("0000", Some("\0")),
        ("00e9", Some("\u{e9}")),
        ("00E9", Some("\u{e9}")),
        ("d7ff", Some("\u{d7ff}")),
        ("e000", Some("\u{e000}")),
        ("ffff", Some("\u{ffff}")),
        ("d800 dc00", Some("\u{10000}")),
        ("d83d de00", Some("\u{1F600}")),
        ("D83D DE00", Some("\u{1F600}")),
        ("dbff dfff", Some("\u{10FFFF}")),
        ("d83d 0041", None),
        ("d83d dbff", None),
        ("d83d e000", None),
        ("dbff", None),
        ("dc00", None),
        ("dfff d83d", None),
    ] {
        let escape: String = units
            .split(' ')
            .map(|hex| format!("{}u{hex}", char::from(0x5c)))
            .collect();
        let text = format!("\"a{escape}z\"");
        assert!(text.is_ascii(), "{units}");
        let expected = read.map(|read| Json::String(format!("a{read}z")));
        assert_eq!(parse(&text), expected, "{units}");
    }
}

#[test]
fn a_value_comes_back_from_its_text() {
    let value = Json::Object(vec![
        ("a\"\\/\n\u{1}\u{1f}\u{7f}é😀".into(), Json::Null),
        (
            "list".into(),
            Json::Array(vec![
                Json::Bool(true),
                Json::Number("-1.5".into()),
                Json::Array(Vec::new()),
                Json::Object(Vec::new()),
            ]),
        ),
    ]);
    assert_eq!(parse(&value.text()), Some(value));
}

#[test]
fn text_that_is_no_json_is_refused() {
    for text in [
        "",
        "{",
        "{\"a\" 1}",
        "[1,]",
        "01",
        "1.",
        "\"a",
        "{} x",
        "nul",
        "[\"\u{1}\"]",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn nesting_beyond_the_depth_is_refused() {
    let deep = "[".repeat(100) + &"]".repeat(100);
    assert_eq!(parse(&deep), None);
}

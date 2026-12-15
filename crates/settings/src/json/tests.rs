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
fn every_escape_is_read_and_a_broken_one_is_refused() {
    for (escape, read) in [
        (r#"\""#, "\""),
        (r"\\", "\\"),
        (r"\/", "/"),
        (r"\b", "\u{8}"),
        (r"\f", "\u{c}"),
        (r"\n", "\n"),
        (r"\r", "\r"),
        (r"\t", "\t"),
        (r"é", "\u{e9}"),
        (r"é", "\u{e9}"),
        (r"\u0000", "\0"),
        (r"￿", "\u{ffff}"),
        (r"𐀀", "\u{10000}"),
        (r"😀", "\u{1F600}"),
        (r"􏿿", "\u{10FFFF}"),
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

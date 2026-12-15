use super::{parse, Json};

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
fn escapes_and_surrogates_are_read() {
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

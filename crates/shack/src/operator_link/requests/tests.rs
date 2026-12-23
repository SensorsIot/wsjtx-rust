use wsjt_rust_settings::Json;

use super::{as_for_a, features, is_integer, letter, letter_text, LETTERS};

/// The code and the field of the refusal of a body.
fn refused(body: &str) -> (String, Option<String>) {
    let refusal = features(Json::parse(body).unwrap()).unwrap_err();
    let text = |name: &str| {
        let member = refusal.features.iter().find(|(member, _)| member == name);
        member.map(|(_, value)| match value {
            Json::String(text) => text.clone(),
            other => panic!("{other:?} is a text"),
        })
    };
    (text("code").unwrap(), text("field"))
}

#[test]
fn v_is_taken_out_of_a_body() {
    let body = Json::parse(r#"{"on":true,"v":1}"#).unwrap();
    assert_eq!(
        features(body).unwrap(),
        vec![("on".to_owned(), Json::Bool(true))]
    );
}

#[test]
fn a_body_not_of_the_form_is_refused_with_its_field() {
    for (body, code, field) in [
        ("[]", "invalidRequest", None),
        ("{}", "invalidRequest", Some("v")),
        (r#"{"v":"1"}"#, "invalidRequest", Some("v")),
        (r#"{"v":1.0}"#, "invalidRequest", Some("v")),
        (r#"{"v":2}"#, "unsupportedVersion", Some("v")),
        (r#"{"v":-1,"other":0}"#, "unsupportedVersion", Some("v")),
        (
            r#"{"v":1,"on":true,"on":false}"#,
            "invalidRequest",
            Some("on"),
        ),
        (
            r#"{"v":1,"entry":{"band":"20m","band":"40m"}}"#,
            "invalidRequest",
            Some("entry.band"),
        ),
    ] {
        let expected = (code.to_owned(), field.map(str::to_owned));
        assert_eq!(refused(body), expected, "{body}");
    }
}

#[test]
fn a_body_for_no_letter_keeps_whether_its_station_is_the_routes() {
    let station_letter = |given: &str| {
        let body = vec![("station_letter".to_owned(), Json::String(given.to_owned()))];
        match as_for_a("G", body).remove(0).1 {
            Json::String(text) => text,
            other => panic!("{other:?} is a text"),
        }
    };
    assert_eq!(station_letter("G"), "A");
    assert_eq!(station_letter("A"), "B");
    assert_eq!(station_letter("C"), "C");
}

#[test]
fn each_letter_has_its_text() {
    for (text, of) in LETTERS {
        assert_eq!(letter(text), Some(of));
        assert_eq!(letter_text(of), text);
    }
    for text in ["", "a", "G", "AB"] {
        assert_eq!(letter(text), None);
    }
}

#[test]
fn an_integer_has_neither_fraction_nor_exponent() {
    assert!(is_integer("0") && is_integer("-12"));
    assert!(!is_integer("1.0") && !is_integer("1e0"));
}

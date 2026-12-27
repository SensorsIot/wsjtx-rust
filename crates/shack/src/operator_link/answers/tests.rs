use wsjt_rust_settings::{FaultyField, Json};
use wsjt_rust_ui::{ActAnswer, AnswerItemName};

use super::{first_small, refused_item, status, LinkAnswer, INVALID_REQUEST, NOT_FOUND};
use crate::log_import::{LogImportAnswer, LogImportTaken};

fn features(text: &str) -> Vec<(String, Json)> {
    match Json::parse(text) {
        Some(Json::Object(members)) => members,
        _ => panic!("{text} is an object"),
    }
}

#[test]
fn each_code_has_the_status_of_the_rule() {
    for (code, expected) in [
        ("invalidRequest", 400),
        ("invalidSettings", 400),
        ("unsupportedVersion", 400),
        ("outOfRange", 400),
        ("forbiddenOrigin", 403),
        ("notFound", 404),
        ("requestTooLarge", 413),
        ("unsupportedMediaType", 415),
        ("storageUnavailable", 503),
        ("busy", 409),
        ("operatingModeRefused", 409),
    ] {
        assert_eq!(status(code), expected, "{code}");
    }
}

#[test]
fn a_refusal_names_its_field_only_where_it_has_one() {
    let without = LinkAnswer::refusal(NOT_FOUND, None);
    assert!(!without.features.iter().any(|(name, _)| name == "field"));
    let whole = LinkAnswer::refusal(INVALID_REQUEST, Some(FaultyField::default()));
    assert!(!whole.features.iter().any(|(name, _)| name == "field"));
    let field = FaultyField::default().in_member("total_bytes");
    let with = LinkAnswer::refusal(INVALID_REQUEST, Some(field)).body();
    assert!(with.starts_with(r#"{"v":1,"code":"invalidRequest","field":"total_bytes","message":""#));
}

#[test]
fn the_feature_that_became_the_code_does_not_go_twice() {
    let given = features(r#"{"reason":"in_use","field":"name","what_runs":"auto"}"#);
    let refused = refused_item("inUse", "settings_refused", given, "In use.");
    assert_eq!(refused.status, 409);
    assert_eq!(
        Json::Object(refused.features).text(),
        r#"{"code":"inUse","field":"name","what_runs":"auto","message":"In use."}"#
    );
}

#[test]
fn an_item_without_a_code_goes_by_its_name_with_every_feature() {
    let given = features(r#"{"what_runs":"tune"}"#);
    let refused = refused_item(
        "operatingModeRefused",
        "operating_mode_refused",
        given,
        "Runs.",
    );
    assert_eq!(
        Json::Object(refused.features).text(),
        r#"{"code":"operatingModeRefused","what_runs":"tune","message":"Runs."}"#
    );
}

#[test]
fn the_name_of_every_item_is_made_from_its_snake_case() {
    assert_eq!(
        first_small(AnswerItemName::OperatingModeRefused.as_str()),
        "operatingModeRefused"
    );
    assert_eq!(first_small(""), "");
}

#[test]
fn each_answer_of_an_upload_has_its_status() {
    let taken = LogImportTaken {
        id: "x".to_owned(),
        total_bytes: 9,
        taken: 4,
    };
    for (answer, status, body) in [
        (LogImportAnswer::Reserved(taken.clone()), 201, true),
        (LogImportAnswer::ReservedAgain(taken.clone()), 200, true),
        (LogImportAnswer::PartTaken(taken), 202, true),
        (LogImportAnswer::Imported(ActAnswer::Given), 201, false),
    ] {
        let answer = LinkAnswer::log_import(answer);
        assert_eq!(answer.status, status);
        let expected = if body {
            r#"{"v":1,"id":"x","total_bytes":9,"taken":4}"#
        } else {
            r#"{"v":1}"#
        };
        assert_eq!(answer.body(), expected);
    }
}

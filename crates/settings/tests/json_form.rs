//! The JSON form of the settings' values as another part uses it, through the ModuleAPI alone. These
//! tests carry no TestTag.

use std::fmt::Debug;

use wsjt_rust_settings::*;

#[track_caller]
fn there_and_back<T: ToJson + FromJson + PartialEq + Debug>(value: T, text: &str) {
    assert_eq!(value.to_json().text(), text);
    let json = Json::parse(text).expect("JSON");
    assert_eq!(T::from_json(json), Ok(value));
}

#[test]
fn values_are_written_and_read_in_the_form_the_files_keep() {
    there_and_back(
        WorkingFrequency {
            operating_mode: OperatingMode::Ft4,
            band: "20m".into(),
            dial_frequency_hz: 14_080_000,
        },
        r#"{"operating_mode":"ft4","band":"20m","dial_frequency":14080000}"#,
    );
    there_and_back(
        vec![StationUIPlace {
            station_letter: "A".into(),
            detached: true,
            window_place: None,
        }],
        r#"[{"station_letter":"A","detached":true}]"#,
    );
    for contest in contest_table() {
        let text = contest.to_json().text();
        there_and_back(contest, &text);
    }
    for strategy in builtin_operating_strategies() {
        let text = strategy.to_json().text();
        there_and_back(strategy, &text);
    }
}

#[test]
fn an_absent_value_has_no_member() {
    assert_eq!(None::<String>.member(), None);
    assert_eq!(
        Some(Continent::Eu).member(),
        Some(Json::String("eu".into()))
    );
}

#[test]
fn a_fault_is_named_by_its_path_in_what_was_read() {
    let mut contest = contest_table().remove(0).to_json();
    let Json::Object(members) = &mut contest else {
        panic!("an object");
    };
    members.retain(|(name, _)| name != "auto_keys");
    let faulty = Contest::from_json(contest).unwrap_err();
    assert_eq!(faulty.path, "auto_keys");
    assert_eq!(
        faulty.in_list(2).in_member("contests").path,
        "contests[3].auto_keys"
    );

    let twice = Json::parse(r#"[{"band":"20m","drive_db":1,"drive_db":2}]"#).unwrap();
    let faulty = Vec::<BandLevel>::from_json(twice).unwrap_err();
    assert_eq!(faulty.path, "[1].drive_db");
}

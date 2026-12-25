use std::collections::HashSet;

use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{ShackActName, ShackValueName, StationItemName};

use super::{catalog, read_call, shack_views, station_views, Call, Tool, View, TOOLS};
use crate::operator_link::requests::ActName;

fn call(tool: Tool, arguments: &str) -> Result<Call, String> {
    match Json::parse(arguments) {
        Some(Json::Object(arguments)) => read_call(tool, &arguments),
        other => panic!("{other:?}"),
    }
}

#[test]
fn no_two_views_have_one_name() {
    let mut names = HashSet::new();
    for name in shack_views().chain(station_views()) {
        assert!(names.insert(name), "{name}");
    }
}

#[test]
fn a_call_of_the_form_is_read() {
    assert_eq!(
        call(Tool::Read, r#"{"view":"callsign"}"#),
        Ok(Call::Read(View::Shack(ShackValueName::Callsign)))
    );
    assert_eq!(
        call(Tool::Read, r#"{"view":"radio_list"}"#),
        Ok(Call::Read(View::RadioList))
    );
    assert_eq!(
        call(Tool::Read, r#"{"view":"contest_names"}"#),
        Ok(Call::Read(View::MadeNames("contest_names")))
    );
    let items = View::Items(StationLetter::B, StationItemName::RankedList);
    assert_eq!(
        call(Tool::Read, r#"{"station":"B","view":"ranked_list"}"#),
        Ok(Call::Read(items))
    );
    assert_eq!(
        call(Tool::Shack, r#"{"request":"export_log","body":{}}"#),
        Ok(Call::Act(
            ActName::Shack(ShackActName::ExportLog),
            Json::Object(vec![])
        ))
    );
}

#[test]
fn the_argument_at_fault_is_named() {
    for (tool, arguments, field) in [
        (Tool::Read, r#"{}"#, "view"),
        (Tool::Read, r#"{"z":1,"a":1}"#, "a"),
        (Tool::Read, r#"{"view":"band"}"#, "station"),
        (Tool::Read, r#"{"view":"none","station":1}"#, "view"),
        (Tool::Read, r#"{"view":1}"#, "view"),
        (Tool::Read, r#"{"view":"band","station":"G"}"#, "station"),
        (
            Tool::Read,
            r#"{"view":"callsign","station":"A"}"#,
            "station",
        ),
        (
            Tool::Read,
            r#"{"view":"callsign","view":"callsign"}"#,
            "view",
        ),
        (Tool::Shack, r#"{"request":1}"#, "body"),
        (Tool::Shack, r#"{"request":"set_auto","body":1}"#, "request"),
        (Tool::Shack, r#"{"request":"export_log","body":[]}"#, "body"),
        (Tool::Station, r#"{"request":1,"body":1}"#, "station"),
        (
            Tool::Station,
            r#"{"body":1,"request":"export_log","station":"a"}"#,
            "station",
        ),
        (
            Tool::Station,
            r#"{"body":1,"request":"export_log","station":"A"}"#,
            "request",
        ),
        (
            Tool::Station,
            r#"{"body":1,"request":"set_auto","station":"A"}"#,
            "body",
        ),
    ] {
        assert_eq!(call(tool, arguments), Err(field.to_owned()), "{arguments}");
    }
}

#[test]
fn every_name_stands_in_the_schema_and_the_description_of_its_tool() {
    let Json::Array(catalog) = catalog() else {
        panic!("the catalog is no list");
    };
    assert_eq!(catalog.len(), TOOLS.len());
    for (tool, entry) in TOOLS.iter().zip(&catalog) {
        let Json::Object(entry) = entry else {
            panic!("the tool is no object");
        };
        let of = |name: &str| entry.iter().find(|(n, _)| n == name).unwrap().1.text();
        let (schema, description) = (of("inputSchema"), of("description"));
        for name in tool.names() {
            assert!(schema.contains(&format!("\"{name}\"")), "{name}");
            assert!(description.contains(name), "{name}");
        }
        assert!(schema.ends_with("\"additionalProperties\":false}"));
    }
}

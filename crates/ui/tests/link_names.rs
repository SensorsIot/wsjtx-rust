//! TC-003-001: the lists of what crosses WsjtRustUI::UIPort hold exactly what the ports of the UIs
//! in the SysmlModel carry, by the naming rule of CL-003-08; and the page uses no other name.
//! TC-003-007: the program holds each file of the page and each icon its manifest names.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use wsjt_rust_settings::Json;
use wsjt_rust_ui::{
    AnswerItemName, ShackActName, ShackValueName, StationActName, StationItemName,
    StationValueName, INDEX, PAGE_FILES,
};

/// WsjtRustSettings::SettingsFiles: "_" before each capital after a small letter or a digit, and
/// before the last capital of a run of capitals that a small letter follows.
fn snake_case(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (at, letter) in letters.iter().enumerate() {
        let after_small = at > 0 && !letters[at - 1].is_ascii_uppercase();
        let before_small = letters.get(at + 1).is_some_and(char::is_ascii_lowercase);
        if letter.is_ascii_uppercase() && at > 0 && (after_small || before_small) {
            out.push('_');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

/// The text of every file of the SysmlModel.
fn model() -> Vec<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/sysml");
    let mut texts = Vec::new();
    for part in fs::read_dir(folder).unwrap() {
        let part = part.unwrap().path();
        if part.is_dir() {
            for file in fs::read_dir(part).unwrap() {
                texts.push(fs::read_to_string(file.unwrap().path()).unwrap());
            }
        }
    }
    texts
}

/// The features directly inside the definition `kind def name`: the words before the name, the
/// name, and the type.
fn features(model: &[String], definition: &str) -> Vec<(String, String, String)> {
    let head = format!("{definition} {{");
    let specialized = format!("{definition} :> ");
    let text = model
        .iter()
        .find(|text| {
            text.lines().any(|line| {
                line.trim_start() == head || line.trim_start().starts_with(&specialized)
            })
        })
        .unwrap_or_else(|| panic!("{definition} is in no file"));
    let mut lines = text.lines().skip_while(|line| {
        line.trim_start() != head && !line.trim_start().starts_with(&specialized)
    });
    let first = lines.next().unwrap();
    let indent = first.len() - first.trim_start().len();
    let mut found = Vec::new();
    for line in lines {
        let inside = line.len() - line.trim_start().len();
        if inside == indent && line.trim() == "}" {
            break;
        }
        if inside != indent + 4 {
            continue;
        }
        let Some((left, right)) = line.trim().split_once(" : ") else {
            continue;
        };
        let (words, name) = left.rsplit_once(' ').unwrap_or(("", left));
        if ![
            "port",
            "attribute",
            "in attribute",
            "out attribute",
            "in item",
            "out item",
        ]
        .contains(&words)
        {
            continue;
        }
        let of = right
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '~'))
            .next()
            .unwrap();
        found.push((words.to_owned(), name.to_owned(), of.to_owned()));
    }
    found
}

#[derive(Default)]
struct Crossing {
    acts: BTreeSet<String>,
    values: BTreeSet<String>,
    items: BTreeSet<String>,
}

/// What the ports and the bound attributes of the parts of a UI carry; the settings' values apart.
fn crossing(model: &[String], parts: &[&str], settings_values: &mut BTreeSet<String>) -> Crossing {
    let mut crossing = Crossing::default();
    // What is no value a station gives: the constants WsjtRustUI defines itself, and what a part
    // binds of the settings' values, which the ShackUI has.
    let ui = model
        .iter()
        .find(|text| text.starts_with("package WsjtRustUI {"))
        .expect("the package WsjtRustUI");
    let constants: BTreeSet<&str> = ui
        .lines()
        .filter_map(|line| line.trim().strip_prefix("attribute def "))
        .map(|rest| rest.trim_end_matches(" {"))
        .collect();
    let of_settings: BTreeSet<&str> = ui
        .lines()
        .filter_map(|line| line.trim().strip_prefix("bind ")?.strip_suffix(';'))
        .filter_map(|bound| bound.split_once(" = controls.settingsPort."))
        .map(|(of_part, _)| of_part)
        .collect();
    for part in parts {
        let usage = part[..1].to_ascii_lowercase() + &part[1..];
        for (words, name, of) in features(model, &format!("part def {part}")) {
            if words == "attribute" {
                let bound = format!("{usage}.{name}");
                if !constants.contains(of.as_str()) && !of_settings.contains(bound.as_str()) {
                    crossing.values.insert(snake_case(&name));
                }
                continue;
            }
            let (to_ui, port) = match of.strip_prefix('~') {
                Some(port) => ("out ", port),
                None => ("in ", of.as_str()),
            };
            for (words, name, _) in features(model, &format!("port def {port}")) {
                let name = snake_case(&name);
                match (words.starts_with(to_ui), words.ends_with("attribute")) {
                    (true, true) if port == "SettingsPort" => settings_values.insert(name),
                    (true, true) => crossing.values.insert(name),
                    (true, false) => crossing.items.insert(name),
                    (false, _) => crossing.acts.insert(name),
                };
            }
        }
    }
    crossing
}

fn set<'a>(names: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    names.map(str::to_owned).collect()
}

// Factor: base; from the requirement: one rule of names
// Proves: TC-003-001-P
#[test]
fn the_lists_hold_what_the_ports_of_the_uis_carry() {
    let model = model();
    let mut settings = BTreeSet::new();
    let mut shack = crossing(&model, &["ShackUI"], &mut settings);
    let station_parts = ["BandActivity", "RxFrequency", "Waterfall", "Controls"];
    let mut station = crossing(&model, &station_parts, &mut settings);

    // CL-003-08: no act, the values not carried as values, and an item not carried itself. Each
    // stands at a port; an exception without its feature fails here.
    for name in ["wanted_worked", "select_contest"] {
        assert!(shack.acts.remove(name), "{name}");
    }
    for name in [
        "country_file_in_use",
        "radio_list",
        "shack_id",
        "kept_audio_drives",
        "kept_tune_levels",
        "kept_tx_powers",
        "kept_common_audio_drive",
        "station_records",
    ] {
        assert!(settings.remove(name), "{name}");
    }
    assert!(station.items.remove("new_source"));
    let settings_acts = &features(&model, "port def SettingsPort");
    let of_station_ui = ["saveShack", "selectContest", "createEntry", "deleteEntry"];
    for (words, name, _) in settings_acts {
        if words == "in item" && !of_station_ui.contains(&name.as_str()) {
            station.acts.remove(&snake_case(name));
        }
    }
    shack.values.extend(settings);

    assert_eq!(
        set(ShackActName::ALL.iter().map(|name| name.as_str())),
        shack.acts
    );
    assert_eq!(
        set(StationActName::ALL.iter().map(|name| name.as_str())),
        station.acts
    );
    assert_eq!(
        set(ShackValueName::ALL.iter().map(|name| name.as_str())),
        shack.values
    );
    assert_eq!(
        set(StationValueName::ALL.iter().map(|name| name.as_str())),
        station.values
    );
    let items = StationItemName::ALL
        .iter()
        .map(|name| name.as_str())
        .chain(AnswerItemName::ALL.iter().map(|name| name.as_str()));
    shack.items.extend(station.items);
    assert_eq!(set(items), shack.items);
}

// Factor: base; from the requirement: one rule of names
// Proves: TC-003-001-P
#[test]
fn the_page_uses_only_names_of_the_lists() {
    let acts = set(ShackActName::ALL
        .iter()
        .map(|name| name.as_str())
        .chain(StationActName::ALL.iter().map(|name| name.as_str())));
    let values = set(ShackValueName::ALL
        .iter()
        .map(|name| name.as_str())
        .chain(StationValueName::ALL.iter().map(|name| name.as_str())));
    let files = [INDEX].iter().chain(PAGE_FILES);
    for file in files.filter(|file| !file.content_type.starts_with("image/")) {
        let text = std::str::from_utf8(file.bytes).unwrap();
        for (before, names) in [
            ("data-act=\"", &acts),
            (" act(\"", &acts),
            ("data-value=\"", &values),
            ("values.get(\"", &values),
        ] {
            for rest in text.split(before).skip(1) {
                let name = rest.split('"').next().unwrap();
                // "<name>" stands for a name where the page describes itself.
                assert!(
                    name == "<name>" || names.contains(name),
                    "{}: {name}",
                    file.name
                );
            }
        }
    }
}

// Factor: served=manifest
// Proves: TC-003-007-P
#[test]
fn every_icon_the_manifest_names_is_served() {
    let file = |name: &str| PAGE_FILES.iter().find(|file| file.name == name);
    let manifest = std::str::from_utf8(file("manifest.webmanifest").unwrap().bytes).unwrap();
    let Some(Json::Object(members)) = Json::parse(manifest) else {
        panic!("the manifest is one JSON object");
    };
    let icons = members.into_iter().find(|(name, _)| name == "icons");
    let Some((_, Json::Array(icons))) = icons else {
        panic!("the manifest has its icons");
    };
    assert!(!icons.is_empty());
    for icon in icons {
        let Json::Object(icon) = icon else {
            panic!("an icon is an object");
        };
        let text = |name: &str| match icon.iter().find(|(member, _)| member == name) {
            Some((_, Json::String(text))) => text.clone(),
            _ => panic!("an icon has its {name}"),
        };
        let served = file(text("src").trim_start_matches('/')).expect("the icon's file");
        assert_eq!(served.content_type, text("type"), "{}", served.name);
        // A PNG has its width and its height at these bytes.
        let pixels = |at: usize| u32::from_be_bytes(served.bytes[at..at + 4].try_into().unwrap());
        let size = format!("{}x{}", pixels(16), pixels(20));
        assert_eq!(size, text("sizes"), "{}", served.name);
    }
}

// Factor: served=file
// Proves: TC-003-007-P
#[test]
fn every_file_of_the_page_is_built_into_the_program() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("page");
    let on_disk = fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    let built_in = set([INDEX].iter().chain(PAGE_FILES).map(|file| file.name));
    assert_eq!(built_in, on_disk);
}

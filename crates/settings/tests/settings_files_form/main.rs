//! TC-022-003 'One run of the shack for its settings', verifying CL-005-01, over files of the
//! form WsjtRustSettings::SettingsFiles gives.
//!
//! The files are written here from the SysmlModel: each member and each literal by the rule of
//! SettingsFiles for names. The product's own FileStorage reads and keeps them, in a folder of
//! the test's own. `other_forms`: files of an earlier and of a newer form, TC-022-014.

#[path = "../common/mod.rs"]
mod common;
mod other_forms;

use std::fs;
use std::path::Path;

use common::files::{in_present_form, FORM_NUMBER_MEMBER};
use common::json::{quoted, Json};
use common::*;
use wsjt_rust_settings::*;

// ---------------------------------------------------------------------------------------------
// The literals of each enumeration, as a file writes them.

const ACTIVITIES: [(&str, Activity); 8] = [
    ("none", Activity::None),
    ("na_vhf", Activity::NaVhf),
    ("eu_vhf", Activity::EuVhf),
    ("ww_digi", Activity::WwDigi),
    ("arrl_digi", Activity::ArrlDigi),
    ("field_day", Activity::FieldDay),
    ("rtty", Activity::Rtty),
    ("hound", Activity::Hound),
];
const DUPLICATES: [(&str, DuplicateQSORule); 4] = [
    ("per_band", DuplicateQSORule::PerBand),
    ("per_band_class_mode", DuplicateQSORule::PerBandClassMode),
    ("per_callsign", DuplicateQSORule::PerCallsign),
    ("per_band_grid", DuplicateQSORule::PerBandGrid),
];
const POINTS: [(&str, PointsRule); 7] = [
    ("one_plus_per3000_km", PointsRule::OnePlusPer3000Km),
    ("one_plus_per500_km_up", PointsRule::OnePlusPer500KmUp),
    ("field_day_points", PointsRule::FieldDayPoints),
    ("vhf_january", PointsRule::VhfJanuary),
    ("vhf_june_september", PointsRule::VhfJuneSeptember),
    ("kilometres", PointsRule::Kilometres),
    ("one_per_callsign", PointsRule::OnePerCallsign),
];
const MULTIPLIERS: [(&str, MultiplierRule); 3] = [
    ("no_multiplier", MultiplierRule::NoMultiplier),
    ("field_per_band", MultiplierRule::FieldPerBand),
    ("grid_per_band", MultiplierRule::GridPerBand),
];
const COUNTED: [(&str, CountedModes); 4] = [
    ("ft8_ft4", CountedModes::Ft8Ft4),
    ("digital", CountedModes::Digital),
    ("digital_no_rtty", CountedModes::DigitalNoRtty),
    ("any", CountedModes::Any),
];
const SOUNDS: [(&str, OperatorAlertSound); 4] = [
    ("old_phone", OperatorAlertSound::OldPhone),
    ("bell", OperatorAlertSound::Bell),
    ("chime", OperatorAlertSound::Chime),
    ("beep", OperatorAlertSound::Beep),
];
const SCOPES: [(&str, WorkedBeforeScope); 3] = [
    ("ever", WorkedBeforeScope::Ever),
    ("this_band", WorkedBeforeScope::ThisBand),
    ("band_operating_mode", WorkedBeforeScope::BandOperatingMode),
];
const BASES: [(&str, WorkedBeforeBasis); 2] = [
    ("not_worked", WorkedBeforeBasis::NotWorked),
    ("not_confirmed", WorkedBeforeBasis::NotConfirmed),
];
const REGIONS: [(&str, RegionKind); 3] = [
    ("selected", RegionKind::Selected),
    ("all", RegionKind::All),
    ("dx", RegionKind::Dx),
];
const CONTINENTS: [(&str, Continent); 7] = [
    ("af", Continent::Af),
    ("an", Continent::An),
    ("as", Continent::As),
    ("eu", Continent::Eu),
    ("na", Continent::Na),
    ("oc", Continent::Oc),
    ("sa", Continent::Sa),
];
const THINGS: [(&str, WorkedBeforeThing); 7] = [
    ("dxcc", WorkedBeforeThing::Dxcc),
    ("callsign_key", WorkedBeforeThing::CallsignKey),
    ("grid_key", WorkedBeforeThing::GridKey),
    ("cq_zone", WorkedBeforeThing::CqZone),
    ("itu_zone", WorkedBeforeThing::ItuZone),
    ("continent", WorkedBeforeThing::Continent),
    ("prefix", WorkedBeforeThing::Prefix),
];
const CRITERIA: [(&str, QSOValueCriterion); 16] = {
    use QSOValueCriterion::*;
    [
        ("most_wanted", MostWanted),
        ("not_worked_before_dxcc_entity", NotWorkedBeforeDXCCEntity),
        (
            "not_worked_before_dxcc_entity_band",
            NotWorkedBeforeDXCCEntityBand,
        ),
        (
            "not_worked_before_dxcc_entity_band_operating_mode",
            NotWorkedBeforeDXCCEntityBandOperatingMode,
        ),
        ("not_worked_before_callsign", NotWorkedBeforeCallsign),
        (
            "not_worked_before_callsign_band",
            NotWorkedBeforeCallsignBand,
        ),
        ("not_worked_before_grid", NotWorkedBeforeGrid),
        ("not_worked_before_grid_band", NotWorkedBeforeGridBand),
        ("not_worked_before_cq_zone", NotWorkedBeforeCQZone),
        ("not_worked_before_itu_zone", NotWorkedBeforeItuZone),
        ("not_worked_before_continent", NotWorkedBeforeContinent),
        ("not_worked_before_prefix", NotWorkedBeforePrefix),
        ("snr_bucket", SnrBucket),
        ("snr", Snr),
        ("distance", Distance),
        ("hears_us", HearsUs),
    ]
};
/// The classes of an operating strategy, then the one of a contest alone.
const HIGHLIGHT_CLASSES: [(&str, HighlightClass); 16] = {
    use HighlightClass::*;
    [
        ("to_own_callsign", ToOwnCallsign),
        ("names_own_callsign", NamesOwnCallsign),
        ("not_worked_before_continent", NotWorkedBeforeContinent),
        (
            "not_worked_before_continent_band",
            NotWorkedBeforeContinentBand,
        ),
        ("not_worked_before_cq_zone", NotWorkedBeforeCQZone),
        ("not_worked_before_cq_zone_band", NotWorkedBeforeCQZoneBand),
        ("not_worked_before_itu_zone", NotWorkedBeforeItuZone),
        (
            "not_worked_before_itu_zone_band",
            NotWorkedBeforeItuZoneBand,
        ),
        ("not_worked_before_dxcc_entity", NotWorkedBeforeDXCCEntity),
        (
            "not_worked_before_dxcc_entity_band",
            NotWorkedBeforeDXCCEntityBand,
        ),
        ("not_worked_before_grid", NotWorkedBeforeGrid),
        ("not_worked_before_grid_band", NotWorkedBeforeGridBand),
        ("not_worked_before_callsign", NotWorkedBeforeCallsign),
        (
            "not_worked_before_callsign_band",
            NotWorkedBeforeCallsignBand,
        ),
        ("cq", Cq),
        ("new_multiplier", NewMultiplier),
    ]
};
const THEMES: [(&str, Theme); 3] = [
    ("day", Theme::Day),
    ("dark", Theme::Dark),
    ("night", Theme::Night),
];
const ROWS: [(&str, WaterfallRows); 3] = [
    ("thin", WaterfallRows::Thin),
    ("detailed", WaterfallRows::Detailed),
    ("off", WaterfallRows::Off),
];
const DEPTHS: [(&str, DecodeDepth); 3] = [
    ("fast", DecodeDepth::Fast),
    ("normal", DecodeDepth::Normal),
    ("deep", DecodeDepth::Deep),
];
const SPLITS: [(&str, SplitOperation); 3] = [
    ("rig", SplitOperation::Rig),
    ("fake_it", SplitOperation::FakeIt),
    ("no_split", SplitOperation::NoSplit),
];
const MESSAGES: [(&str, UDPMessage); 7] = [
    ("heartbeat", UDPMessage::Heartbeat),
    ("status", UDPMessage::Status),
    ("decode", UDPMessage::Decode),
    ("clear", UDPMessage::Clear),
    ("qso_logged", UDPMessage::QsoLogged),
    ("logged_adif", UDPMessage::LoggedAdif),
    ("close", UDPMessage::Close),
];

/// The i-th literal, from the first again after the last.
fn nth<T: Copy>(literals: &[(&'static str, T)], i: usize) -> (&'static str, T) {
    literals[i % literals.len()]
}

/// Every literal, as an array of a file.
fn array<T>(literals: &[(&str, T)]) -> String {
    let names: Vec<String> = literals.iter().map(|(name, _)| quoted(name)).collect();
    format!("[{}]", names.join(","))
}

fn values<T: Copy>(literals: &[(&str, T)]) -> Vec<T> {
    literals.iter().map(|(_, value)| *value).collect()
}

fn texts(of: &[&str]) -> Vec<String> {
    of.iter().map(|text| text.to_string()).collect()
}

/// A text with each kind of character a JSON text writes otherwise, or beyond ASCII.
const ANY_TEXT: &str = "Zürich \"7\" \\ /\n\t\u{1} 😀";

// ---------------------------------------------------------------------------------------------
// The content of the files, each as its file writes it and as the settings give it.

/// The highlights of an operating strategy or of a contest, the i-th class first, each other one
/// on and each with a background no list ships.
fn highlights(classes: &[(&str, HighlightClass)], i: usize) -> (String, Vec<HighlightEntry>) {
    let entries = (0..classes.len()).map(|place| {
        let (name, highlight_class) = classes[(i + place) % classes.len()];
        let on = place % 2 == 0;
        let background = format!("#{:02x}a{:x}0f", 16 * i + place, place);
        let text =
            format!(r#"{{"highlight_class":"{name}","on":{on},"background":"{background}"}}"#);
        let value = HighlightEntry {
            highlight_class,
            on,
            background,
        };
        (text, value)
    });
    let (texts, values): (Vec<_>, Vec<_>) = entries.unzip();
    (format!("[{}]", texts.join(",")), values)
}

/// Whose highlights the settings have after reading the files: those the files hold, or, of files
/// without any, the shipped ones of each object's kind (SettingsFiles).
#[derive(Clone, Copy, PartialEq)]
enum Highlights {
    Held,
    Shipped,
}

impl Highlights {
    fn strategies(self) -> Vec<OperatingStrategy> {
        let mut strategies = strategies().1;
        if self == Highlights::Shipped {
            for strategy in &mut strategies {
                strategy.highlights = shipped_strategy_highlights();
            }
        }
        strategies
    }

    fn contests(self) -> Vec<Contest> {
        let mut contests = contests().1;
        if self == Highlights::Shipped {
            for contest in &mut contests {
                contest.highlights = shipped_contest_highlights();
            }
        }
        contests
    }

    fn shack_settings(self, i: usize) -> KeptShackSettings {
        let mut shack = shack_settings(i).1;
        if self == Highlights::Shipped {
            for record in &mut shack.station_records {
                record.selected_strategy.highlights = shipped_strategy_highlights();
            }
            for contest in &mut shack.contest_keys {
                contest.keys.highlights = shipped_contest_highlights();
            }
        }
        shack
    }

    /// The files of `json_files(i)` as the present form writes them with these highlights.
    fn json_files(self, i: usize) -> [(&'static str, Json); 6] {
        json_files(i).map(|(file, text)| {
            let mut json = Json::read(&text);
            if self == Highlights::Shipped {
                ship_highlights(&mut json, false);
            }
            (file, json)
        })
    }
}

/// Puts the shipped highlights in the place of every list of them in this value, those of a
/// contest below the member of the contests or of contestKeys.
fn ship_highlights(json: &mut Json, of_contest: bool) {
    match json {
        Json::Object(members) => {
            for (name, value) in members {
                match name.as_str() {
                    "highlights" if of_contest => *value = as_json(&shipped_contest_highlights()),
                    "highlights" => *value = as_json(&shipped_strategy_highlights()),
                    "contests" | "contest_keys" => ship_highlights(value, true),
                    _ => ship_highlights(value, of_contest),
                }
            }
        }
        Json::Array(values) => {
            for value in values {
                ship_highlights(value, of_contest);
            }
        }
        _ => {}
    }
}

/// Highlights as a file writes them.
fn as_json(highlights: &[HighlightEntry]) -> Json {
    let entries = highlights.iter().map(|entry| {
        let mut classes = HIGHLIGHT_CLASSES.iter();
        let class = classes.find(|(_, class)| *class == entry.highlight_class);
        let members = [
            ("highlight_class", Json::text(class.expect("its name").0)),
            ("on", Json::Bool(entry.on)),
            ("background", Json::text(&entry.background)),
        ];
        Json::Object(members.map(|(name, v)| (name.to_string(), v)).into())
    });
    Json::Array(entries.collect())
}

/// An operating strategy with its i-th literals: 0 with every feature present.
fn strategy(name: &str, i: usize) -> (String, OperatingStrategy) {
    let (scope, scope_value) = nth(&SCOPES, i);
    let (basis, basis_value) = nth(&BASES, i);
    let (region, region_value) = nth(&REGIONS, i);
    let (sound, sound_value) = nth(&SOUNDS, i);
    let selected = region_value == RegionKind::Selected;
    let continents = if selected { &CONTINENTS[..] } else { &[] };
    let date = |day: &str| Some(day.to_string());
    let (since, since_value) = match i % 3 {
        0 => (
            r#"{"kind":"from_to","first_date":"2026-01-02","last_date":"2026-12-31"}"#,
            WorkedSince {
                kind: WindowKind::FromTo,
                first_date: date("2026-01-02"),
                last_date: date("2026-12-31"),
            },
        ),
        n => {
            let (text, kind) = [
                (r#"{"kind":"all"}"#, WindowKind::All),
                (r#"{"kind":"today"}"#, WindowKind::Today),
            ][n - 1];
            let since = WorkedSince {
                kind,
                first_date: None,
                last_date: None,
            };
            (text, since)
        }
    };
    let (leave, leave_mode, calls, heard, gone, changes) = [
        (
            r#""leave_mode":"calls","leave_calls":4,"leave_calls_heard":9"#,
            LeaveMode::Calls,
            Some(4),
            Some(9),
            None,
            None,
        ),
        (
            r#""leave_mode":"until_logged","gone_minutes":11"#,
            LeaveMode::UntilLogged,
            None,
            None,
            Some(11),
            None,
        ),
        (
            r#""leave_mode":"contest","tx_changes":3"#,
            LeaveMode::Contest,
            None,
            None,
            None,
            Some(3),
        ),
    ][i % 3];
    let (bands, bands_value) = if i == 0 {
        (
            r#""bands":{"bands":["20m","1.25m"]},"#,
            Some(OperatingStrategyBands {
                bands: texts(&["20m", "1.25m"]),
            }),
        )
    } else {
        ("", None)
    };
    // Present under every operating strategy; each another than the shipped one.
    let minimum_db = -30 + i as i64;
    assert_ne!(minimum_db, builtin_operating_strategies::MINIMUM_SNR_DB);
    let minimum = format!(r#""{MINIMUM_SNR_DB_MEMBER}":{minimum_db},"#);
    let minimum_value = Some(minimum_db);
    // Present under every operating strategy; the shipped one and the other.
    let skip_worked = i % 2 == 1;
    let skip = format!(r#""{SKIP_WORKED_MEMBER}":{skip_worked},"#);
    let (highlights_text, highlights) = highlights(&HIGHLIGHT_CLASSES[..15], i);
    let text = format!(
        r#"{{"name":{name},"ranking_keys":{{{bands}{skip}"worked_before_thing":{things},
        "worked_before_scope":"{scope}","worked_before_basis":"{basis}","region":"{region}",
        "region_continents":{continents},{minimum}"worked_since":{since},"treat73_as_cq":false,
        "dxcc_entities":{{"included":[{{"kind":"prefix","value":"HB","bands":{{"bands":["20m"]}}}}],
            "excluded":[{{"kind":"dxcc_entity","value":"Switzerland"}}]}},
        "states":{{"included":["NY"],"excluded":["CA","TX"]}},
        "cq_directives":{{"included":["DX"],"excluded":["EU"]}},
        "order":{order},"calling_stations_first":false}},
        "auto_keys":{{{leave},"move_every_heard":1,"move_every_not_heard":2,
        "move_every_no_reports":3,"cq_when_idle":true,"cq_wait_periods":4,"retry_minutes":5,
        "cq_quiet_periods":6,"cq_calls":7,"leave_for_calling_stations":false}},
        "operator_alert_sound":"{sound}","highlights":{highlights_text}}}"#,
        name = quoted(name),
        things = array(&THINGS),
        continents = array(continents),
        order = array(&CRITERIA),
    );
    let value = OperatingStrategy {
        name: name.into(),
        ranking_keys: RankingKeys {
            bands: bands_value,
            skip_worked: Some(skip_worked),
            worked_before_thing: values(&THINGS),
            worked_before_scope: Some(scope_value),
            worked_before_basis: Some(basis_value),
            region: Some(region_value),
            region_continents: values(continents),
            minimum_snr_db: minimum_value,
            worked_since: Some(since_value),
            treat73_as_cq: Some(false),
            dxcc_entities: DXCCEntityList {
                included: vec![DXCCEntityEntry {
                    kind: DXCCEntityEntryKind::Prefix,
                    value: "HB".into(),
                    bands: Some(OperatingStrategyBands {
                        bands: texts(&["20m"]),
                    }),
                }],
                excluded: vec![DXCCEntityEntry {
                    kind: DXCCEntityEntryKind::DxccEntity,
                    value: "Switzerland".into(),
                    bands: None,
                }],
            },
            states: USStateFilter {
                included: texts(&["NY"]),
                excluded: texts(&["CA", "TX"]),
            },
            cq_directives: CQDirectiveList {
                included: texts(&["DX"]),
                excluded: texts(&["EU"]),
            },
            order: values(&CRITERIA),
            calling_stations_first: false,
        },
        auto_keys: AutoKeys {
            leave_mode,
            leave_calls: calls,
            leave_calls_heard: heard,
            gone_minutes: gone,
            tx_changes: changes,
            move_every_heard: 1,
            move_every_not_heard: 2,
            move_every_no_reports: 3,
            cq_when_idle: true,
            cq_wait_periods: 4,
            retry_minutes: 5,
            cq_quiet_periods: 6,
            cq_calls: 7,
            leave_for_calling_stations: false,
        },
        operator_alert_sound: Some(sound_value),
        highlights,
    };
    (text, value)
}

/// The keys of a contest, the members of ContestKeys and of Contest.
fn contest_keys() -> (String, ContestKeys) {
    let text = r#""ranking_keys":{"bands":{"bands":["40m"]},"worked_before_thing":[],
        "region_continents":[],"dxcc_entities":{"included":[],"excluded":[]},
        "states":{"included":[],"excluded":["CA"]},"cq_directives":{"included":["WW"],"excluded":[]},
        "order":[],"calling_stations_first":false},
        "auto_keys":{"leave_mode":"contest","tx_changes":3,"move_every_heard":0,
        "move_every_not_heard":2,"move_every_no_reports":20,"cq_when_idle":true,
        "cq_wait_periods":2,"retry_minutes":120,"cq_quiet_periods":0,"cq_calls":99,
        "leave_for_calling_stations":false}"#;
    let (highlights_text, highlights) = highlights(&HIGHLIGHT_CLASSES, 5);
    let none = texts(&[]);
    let keys = ContestKeys {
        ranking_keys: RankingKeys {
            bands: Some(OperatingStrategyBands {
                bands: texts(&["40m"]),
            }),
            skip_worked: None,
            worked_before_thing: Vec::new(),
            worked_before_scope: None,
            worked_before_basis: None,
            region: None,
            region_continents: Vec::new(),
            minimum_snr_db: None,
            worked_since: None,
            treat73_as_cq: None,
            dxcc_entities: DXCCEntityList {
                included: Vec::new(),
                excluded: Vec::new(),
            },
            states: USStateFilter {
                included: none.clone(),
                excluded: texts(&["CA"]),
            },
            cq_directives: CQDirectiveList {
                included: texts(&["WW"]),
                excluded: none,
            },
            order: Vec::new(),
            calling_stations_first: false,
        },
        auto_keys: AutoKeys {
            leave_mode: LeaveMode::Contest,
            leave_calls: None,
            leave_calls_heard: None,
            gone_minutes: None,
            tx_changes: Some(3),
            move_every_heard: 0,
            move_every_not_heard: 2,
            move_every_no_reports: 20,
            cq_when_idle: true,
            cq_wait_periods: 2,
            retry_minutes: 120,
            cq_quiet_periods: 0,
            cq_calls: 99,
            leave_for_calling_stations: false,
        },
        operator_alert_sound: None,
        highlights,
    };
    (format!(r#"{text},"highlights":{highlights_text}"#), keys)
}

/// The i-th contest of the operator's file, with its i-th literals; only the first has an ADIF
/// id, CQ words, notes and a sound.
fn contest(i: usize) -> (String, Contest) {
    let (activity, contest_special_activity) = nth(&ACTIVITIES, i);
    let (duplicate, duplicate_qso_rule) = nth(&DUPLICATES, i);
    let (points, points_rule) = nth(&POINTS, i);
    let (multiplier, multiplier_rule) = nth(&MULTIPLIERS, i);
    let (counted, counted_modes) = nth(&COUNTED, i);
    let (keys, keys_value) = contest_keys();
    let any = quoted(ANY_TEXT);
    let first = i == 0;
    let (adif, words, notes, sound) = if first {
        (
            r#""adif_contest_id":"WW-DIGI","#,
            r#"["WW","TEST"]"#,
            format!("[{any},\"\"]"),
            r#","operator_alert_sound":"bell""#,
        )
    } else {
        ("", "[]", "[]".into(), "")
    };
    let text = format!(
        r#"{{"id":"contest_{i}",{adif}"name":"Contest {i}","contest_special_activity":"{activity}",
        "cq_words":{words},"bands":["20m","70cm"],"duplicate_qso_rule":"{duplicate}",
        "points_rule":"{points}","multiplier_rule":"{multiplier}","counted_modes":"{counted}",
        "automation_text":{any},"notes":{notes},{keys}{sound}}}"#
    );
    let value = Contest {
        id: format!("contest_{i}"),
        adif_contest_id: first.then(|| "WW-DIGI".into()),
        name: format!("Contest {i}"),
        contest_special_activity,
        cq_words: texts(if first { &["WW", "TEST"] } else { &[] }),
        bands: texts(&["20m", "70cm"]),
        duplicate_qso_rule,
        points_rule,
        multiplier_rule,
        counted_modes,
        automation_text: ANY_TEXT.into(),
        notes: texts(if first { &[ANY_TEXT, ""] } else { &[] }),
        ranking_keys: keys_value.ranking_keys,
        auto_keys: keys_value.auto_keys,
        operator_alert_sound: first.then_some(OperatorAlertSound::Bell),
        highlights: keys_value.highlights,
    };
    (text, value)
}

fn contests() -> (String, Vec<Contest>) {
    let (texts, values): (Vec<_>, Vec<_>) = (0..ACTIVITIES.len()).map(contest).unzip();
    (format!(r#"{{"contests":[{}]}}"#, texts.join(",")), values)
}

/// The name of the changed built-in among the saved strategies.
fn changed_builtin() -> String {
    builtin_name(4)
}

/// The saved operating strategies: a changed built-in, then three of the operator's own.
fn strategies() -> (String, Vec<OperatingStrategy>) {
    let builtin = changed_builtin();
    let names = [builtin.as_str(), "Mine 1", "Mine \"2\" \\", "Mine 3"];
    let (texts, values): (Vec<_>, Vec<_>) = names
        .iter()
        .enumerate()
        .map(|(i, name)| strategy(name, i))
        .unzip();
    let text = format!(
        r#"{{"operating_strategies":[{}],"strategies_revision":6}}"#,
        texts.join(",")
    );
    (text, values)
}

const CABRILLO: [&str; 14] = [
    "location",
    "contest_name",
    "header_callsign",
    "category_operator",
    "category_transmitter",
    "category_power",
    "category_assisted",
    "category_band",
    "claimed_score",
    "operators",
    "club",
    "operator_name",
    "address1",
    "address2",
];

/// The part shackSettings with every value present and its i-th literals; none is the value of
/// the first start but where a literal comes round to it.
fn shack_settings(i: usize) -> (String, KeptShackSettings) {
    let (theme, theme_value) = nth(&THEMES, i);
    let (rows, waterfall_rows) = nth(&ROWS, i);
    let (depth, decode_depth) = nth(&DEPTHS, i);
    let (split, split_value) = nth(&SPLITS, i);
    let (continent, shack_continent) = nth(&CONTINENTS, i);
    let (strategy_text, selected_strategy) = strategy("Selected", 0);
    let (keys_text, keys) = contest_keys();
    let (kind, kind_value, slices) = [
        ("cat", RadioKind::Cat, 1),
        ("flex_radio", RadioKind::FlexRadio, 8),
    ][i % 2];
    let cabrillo: Vec<String> = CABRILLO
        .iter()
        .map(|name| format!("\"{name}\":\"its {name}\""))
        .collect();
    let its = |name: &str| Some(format!("its {name}"));
    let text = format!(
        r#"{{"callsign":"Q1ABC","grid_locator":"JN47","operator_callsign":"Q2ABC",
        "qso_comment":"tnx \"73\"","retain_qso_comment":true,"retain_tx_power":true,
        "retain_propagation_mode":true,
        "station_records":[
            {{"station_letter":"B","band":"20m","operating_mode":"ft4",
              "selected_strategy":{strategy_text},"special_activity":"hound",
              "qso_exchange":"","rx_offset":1500,"tx_offset":0,"tx_power":{any},
              "propagation_mode":"EME"}},
            {{"station_letter":"A","operating_mode":"ft8","selected_strategy":{strategy_text},
              "special_activity":"none"}}],
        "display_settings":{{"theme":"{theme}","waterfall_rows":"{rows}","zero_db":-7,"gain_db":70,
            "speed":1.5,"flatten":false,"spectrum_line":true,"signal_height_px":240,
            "distance_in_miles":true,"alert_sound":true,"alert_notification":true,
            "tx_messages_to_rx_frequency":false,"show_fox_codes":true}},
        "radio":{{"model":"Some Radio","kind":"{kind}","slices_offered":{slices}}},
        "slice_count":3,"gui_client":"Shack PC",
        "station_ui_places":[{{"station_letter":"A","detached":true,"window_place":{any}}},
            {{"station_letter":"B","detached":false}}],
        "station_ui_shown":"B","shack_id":"0a1b2c3",
        "psk_spots_read":false,"psk_spots_used":false,"psk_spots_broker":"broker.local:1883",
        "reception_reports_sent":true,"revision":41,
        "contest_keys":[{{"contest_id":"left_out","keys":{{{keys_text},"operator_alert_sound":"beep"}}}}],
        "shack_continent":"{continent}","cq_words":["DX","TEST"],
        "cabrillo_header":{{{cabrillo}}},
        "working_frequencies":[{{"operating_mode":"ft8","band":"20m","dial_frequency":14074000}},
            {{"operating_mode":"ft4","band":"40m","dial_frequency":7047500}}],
        "call_first":false,"hold_tx":true,"repetition_limit":9,
        "fox_verification_url":"https://fox.example/otp","enable_ap":true,
        "decode_depth":"{depth}","super_fox_tolerance":20,"split":"{split}",
        "remember_tune_level":true,
        "kept_audio_drives":[{{"band":"20m","drive_db":-3}}],
        "kept_tune_levels":[{{"band":"40m","drive_db":-6}}],
        "kept_tx_powers":[{{"band":"20m","power_pct":50}}],"kept_common_audio_drive":-12,
        "input_audio_endpoint":"in-1","output_audio_endpoint":"out-1",
        "cat_place":{{"container":"{{a1b2c3d4-0000-1111-2222-333344445555}}",
            "usb_parent":"USB\\VID_10C4&PID_EA60\\0001","serial_port":"COM7","serial_rate":9600}},
        "flex_radio_address":"192.168.1.20","flex_discovery_address":"192.168.1.2",
        "flex_register_port":4991,
        "udp_targets":[{{"address":"239.1.2.3","port":2238,"enabled":false,"messages":{messages},
            "multicast_ttl":3,"multicast_interface":"192.168.1.2"}},
            {{"address":"::1","port":0,"enabled":true,"messages":[],"multicast_ttl":1}}],
        "tqsl_path":"C:\\TQSL\\tqsl.exe",
        "lotw_station_locations":[{{"callsign":"Q1ABC","name":"Home"}}],
        "web_bind":"[::1]:8081","web_origin":"https://shack.example:8443",
        "selected_contest":"contest_1","contest_selected_at":"2026-12-14T11:30:00Z"}}"#,
        any = quoted(ANY_TEXT),
        messages = array(&MESSAGES),
        cabrillo = cabrillo.join(","),
    );
    let some = |text: &str| Some(text.to_string());
    let value = KeptShackSettings {
        callsign: "Q1ABC".into(),
        grid_locator: "JN47".into(),
        operator_callsign: some("Q2ABC"),
        qso_comment: some("tnx \"73\""),
        retain_qso_comment: true,
        retain_tx_power: true,
        retain_propagation_mode: true,
        station_records: vec![
            StationRecord {
                station_letter: "B".into(),
                band: some("20m"),
                operating_mode: OperatingMode::Ft4,
                selected_strategy: selected_strategy.clone(),
                special_activity: Activity::Hound,
                qso_exchange: some(""),
                rx_offset_hz: Some(1500),
                tx_offset_hz: Some(0),
                tx_power: some(ANY_TEXT),
                propagation_mode: some("EME"),
            },
            StationRecord {
                station_letter: "A".into(),
                band: None,
                operating_mode: OperatingMode::Ft8,
                selected_strategy,
                special_activity: Activity::None,
                qso_exchange: None,
                rx_offset_hz: None,
                tx_offset_hz: None,
                tx_power: None,
                propagation_mode: None,
            },
        ],
        display_settings: DisplaySettings {
            theme: theme_value,
            waterfall_rows,
            zero_db: -7,
            gain_db: 70,
            speed: 1.5,
            flatten: false,
            spectrum_line: true,
            signal_height_px: Some(240),
            distance_in_miles: true,
            alert_sound: true,
            alert_notification: true,
            tx_messages_to_rx_frequency: false,
            show_fox_codes: true,
        },
        radio: Some(RadioChoice {
            model: "Some Radio".into(),
            kind: kind_value,
            slices_offered: slices,
        }),
        slice_count: 3,
        gui_client: some("Shack PC"),
        station_ui_places: vec![
            StationUIPlace {
                station_letter: "A".into(),
                detached: true,
                window_place: some(ANY_TEXT),
            },
            StationUIPlace {
                station_letter: "B".into(),
                detached: false,
                window_place: None,
            },
        ],
        station_ui_shown: some("B"),
        shack_id: "0a1b2c3".into(),
        psk_spots_read: false,
        psk_spots_used: false,
        psk_spots_broker: some("broker.local:1883"),
        reception_reports_sent: true,
        revision: 41,
        contest_keys: vec![KeptContestKeys {
            contest_id: "left_out".into(),
            keys: ContestKeys {
                operator_alert_sound: Some(OperatorAlertSound::Beep),
                ..keys
            },
        }],
        shack_continent: Some(shack_continent),
        cq_words: texts(&["DX", "TEST"]),
        cabrillo_header: CabrilloHeader {
            location: its("location"),
            contest_name: its("contest_name"),
            header_callsign: its("header_callsign"),
            category_operator: its("category_operator"),
            category_transmitter: its("category_transmitter"),
            category_power: its("category_power"),
            category_assisted: its("category_assisted"),
            category_band: its("category_band"),
            claimed_score: its("claimed_score"),
            operators: its("operators"),
            club: its("club"),
            operator_name: its("operator_name"),
            address1: its("address1"),
            address2: its("address2"),
        },
        working_frequencies: vec![
            frequency(OperatingMode::Ft8, "20m", 14_074_000),
            frequency(OperatingMode::Ft4, "40m", 7_047_500),
        ],
        call_first: false,
        hold_tx: true,
        repetition_limit: 9,
        fox_verification_url: "https://fox.example/otp".into(),
        enable_ap: true,
        decode_depth,
        super_fox_tolerance: 20,
        split: split_value,
        remember_tune_level: true,
        kept_audio_drives: vec![BandLevel {
            band: "20m".into(),
            drive_db: -3,
        }],
        kept_tune_levels: vec![BandLevel {
            band: "40m".into(),
            drive_db: -6,
        }],
        kept_tx_powers: vec![BandPower {
            band: "20m".into(),
            power_pct: 50,
        }],
        kept_common_audio_drive: -12,
        input_audio_endpoint: some("in-1"),
        output_audio_endpoint: some("out-1"),
        cat_place: Some(CatPlace {
            container: some("{a1b2c3d4-0000-1111-2222-333344445555}"),
            usb_parent: some("USB\\VID_10C4&PID_EA60\\0001"),
            serial_port: "COM7".into(),
            serial_rate: 9600,
        }),
        flex_radio_address: some("192.168.1.20"),
        flex_discovery_address: some("192.168.1.2"),
        flex_register_port: Some(4991),
        udp_targets: vec![
            UDPTarget {
                address: "239.1.2.3".into(),
                port: 2238,
                enabled: false,
                messages: values(&MESSAGES),
                multicast_ttl: 3,
                multicast_interface: some("192.168.1.2"),
            },
            UDPTarget {
                address: "::1".into(),
                port: 0,
                enabled: true,
                messages: Vec::new(),
                multicast_ttl: 1,
                multicast_interface: None,
            },
        ],
        tqsl_path: some("C:\\TQSL\\tqsl.exe"),
        lotw_station_locations: vec![LoTWStationLocation {
            callsign: "Q1ABC".into(),
            name: "Home".into(),
        }],
        web_bind: "[::1]:8081".into(),
        web_origin: some("https://shack.example:8443"),
        selected_contest: some("contest_1"),
        contest_selected_at: some("2026-12-14T11:30:00Z"),
    };
    (text, value)
}

const WANTED: &str = r#"{"wanted_list":[{"pattern":"Q3ABC","added_utc_ms":1797249600000},
    {"pattern":"Q4*","added_utc_ms":5}],"wanted_list_revision":4}"#;
const MOST_WANTED: &str = r#"{"date":"2026-01-02",
    "rows":[{"most_wanted_rank":"1","adif_number":"344"},
        {"most_wanted_rank":"3","adif_number":"246"}]}"#;
const LAST_NAMES: &str = r#"{"audio_last_names":[
    {"direction":"input","id":"in-1","name":"Mic \"A\""},
    {"direction":"output","id":"out-1","name":"Lautsprecher für CW"}]}"#;

/// What WANTED, MOST_WANTED and LAST_NAMES say.
fn wanted_entries() -> Vec<WantedEntry> {
    let entry = |pattern: &str, added_utc_ms| WantedEntry {
        pattern: pattern.into(),
        added_utc_ms,
    };
    vec![entry("Q3ABC", 1_797_249_600_000), entry("Q4*", 5)]
}

fn most_wanted_list() -> MostWantedList {
    let row = |most_wanted_rank, adif_number| MostWantedRow {
        most_wanted_rank,
        adif_number,
    };
    MostWantedList {
        date: "2026-01-02".into(),
        rows: vec![row(1, 344), row(3, 246)],
    }
}

const LABELS: [&str; 2] = [
    "Mic \"A\" · not present",
    "Lautsprecher für CW · not present",
];

const SHACK_SETTINGS: &str = "shack_settings.json";
const OPERATING_STRATEGIES: &str = "operating_strategies.json";
const WANTED_LIST: &str = "wanted_list.json";
const MOST_WANTED_LIST: &str = "most_wanted_list.json";
const CONTEST_FILE: &str = "contest_file.json";
const COUNTRY_FILE: &str = "country_file.txt";
const AUDIO_LAST_NAMES: &str = "audio_last_names.json";

/// Every file of the settings in JSON but the small one, shackSettings with its i-th literals.
fn json_files(i: usize) -> [(&'static str, String); 6] {
    [
        (SHACK_SETTINGS, shack_settings(i).0),
        (OPERATING_STRATEGIES, strategies().0),
        (WANTED_LIST, WANTED.into()),
        (MOST_WANTED_LIST, MOST_WANTED.into()),
        (CONTEST_FILE, contests().0),
        (AUDIO_LAST_NAMES, LAST_NAMES.into()),
    ]
    .map(|(name, text)| (name, in_present_form(&text)))
}

/// Writes every file of the settings, shackSettings with its i-th literals.
fn write_files(directory: &Path, i: usize) {
    for (name, text) in json_files(i) {
        fs::write(directory.join(name), text).unwrap();
    }
    fs::write(directory.join(COUNTRY_FILE), CTY_TEXT).unwrap();
}

fn read_json(directory: &Path, file: &str) -> Json {
    Json::read(&fs::read_to_string(directory.join(file)).unwrap())
}

fn start(directory: &Path) -> Bench {
    Bench::start_on_files(Setup::default(), directory)
}

// ---------------------------------------------------------------------------------------------

// Proves: TC-022-003-P
#[test]
fn files_of_the_form_are_taken_whole_with_every_literal() {
    for i in 0..3 {
        let folder = TestFolder::new();
        write_files(folder.path(), i);
        assert_files_taken(&start(folder.path()).values(), i, Highlights::Held);
    }
}

/// Every value of the files of `write_files(directory, i)` is taken, with these highlights.
#[track_caller]
fn assert_files_taken(v: &SettingsValues, i: usize, highlights: Highlights) {
    assert_eq!(v.unusable_saved, vec![]);
    let mut shack = highlights.shack_settings(i);
    // contestKeys is no value of settingsPort; `change_every_part` reads it from its file.
    shack.contest_keys = Vec::new();
    assert_eq!(kept_from(v), shack);

    let saved = highlights.strategies();
    let mut expected = builtin_operating_strategies();
    expected[4] = saved[0].clone();
    expected.extend_from_slice(&saved[1..]);
    assert_eq!(v.operating_strategies, expected);
    assert_eq!(v.strategies_revision, 6);

    assert_eq!(v.wanted_list, wanted_entries());
    assert_eq!(v.wanted_list_revision, 4);
    assert_eq!(v.most_wanted_list_in_use, Some(most_wanted_list()));

    assert_eq!(v.contests, highlights.contests());
    assert_eq!(v.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(v.country_file_status.version.as_deref(), Some(CTY_VERSION));
    let labels: Vec<&str> = v.audio_endpoints.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, LABELS);
}

/// The members of the contest selected, present together ('contestMoment').
const CONTEST_MEMBERS: [&str; 2] = ["selected_contest", "contest_selected_at"];

/// Changes every part of a start over the files of `write_files(directory, i)`, taken with these
/// highlights: each file then holds the members of the form and no other, and the next start takes
/// them.
fn change_every_part(mut bench: Bench, directory: &Path, i: usize, highlights: Highlights) {
    let files = highlights.json_files(i);
    let expected = |file: &str, changes: &[(&str, Json)]| {
        let (_, json) = files.iter().find(|(name, _)| *name == file).unwrap();
        let mut json = json.clone();
        for (member, value) in changes {
            *json.at(&[member]) = value.clone();
        }
        json
    };
    let number = |n: i64| Json::Number(n.to_string());

    let shack = expected(
        SHACK_SETTINGS,
        &[("hold_tx", Json::Bool(false)), ("revision", number(42))],
    );
    assert_taken(&bench.save(vec![SettingChange::HoldTx(false)]));
    assert_eq!(read_json(directory, SHACK_SETTINGS), shack);

    let saved = expected(OPERATING_STRATEGIES, &[("strategies_revision", number(7))]);
    let own = highlights.strategies();
    assert_taken(&bench.update_strategy("Mine 1", own[1].clone()));
    assert_eq!(read_json(directory, OPERATING_STRATEGIES), saved);

    let mut wanted = expected(WANTED_LIST, &[("wanted_list_revision", number(5))]);
    let added = format!(r#"{{"pattern":"DL1ABC","added_utc_ms":{T0}}}"#);
    let Json::Array(entries) = wanted.at(&["wanted_list"]) else {
        panic!("an array")
    };
    entries.push(Json::read(&added));
    assert_taken(&bench.create_wanted("DL1ABC"));
    assert_eq!(read_json(directory, WANTED_LIST), wanted);

    let most_wanted = expected(MOST_WANTED_LIST, &[("date", Json::text(T0_DATE))]);
    let reply = most_wanted_json(&[(1, 344), (3, 246)]);
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(reply.as_bytes())));
    assert_eq!(read_json(directory, MOST_WANTED_LIST), most_wanted);

    // The contest file is replaced while no contest is selected; an absent value has no member.
    let mut shack = shack;
    for member in CONTEST_MEMBERS {
        shack.members().remove(member).expect("a member");
    }
    assert_taken(&bench.select_contest(None));
    assert_eq!(read_json(directory, SHACK_SETTINGS), shack);

    let file = expected(CONTEST_FILE, &[]);
    assert_taken(&bench.replace_contests(highlights.contests()));
    assert_eq!(read_json(directory, CONTEST_FILE), file);

    assert_taken(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    assert_eq!(
        fs::read(directory.join(COUNTRY_FILE)).unwrap(),
        CTY_TEXT.as_bytes(),
        "byte for byte"
    );

    let names = LAST_NAMES.replace("Lautsprecher für CW", "Boxen");
    let names = Json::read(&in_present_form(&names));
    assert_taken(&bench.list(vec![output("out-1", "Boxen")]));
    assert_eq!(read_json(directory, AUDIO_LAST_NAMES), names);

    let now = bench.values();
    let next = bench.next_start().values();
    let mut expected = now.clone();
    // The next start's reading finds no AudioEndpoint.
    expected.audio_endpoints = next.audio_endpoints.clone();
    assert_eq!(next, expected);
    let labels: Vec<&str> = next
        .audio_endpoints
        .iter()
        .map(|e| e.label.as_str())
        .collect();
    assert_eq!(
        labels,
        ["Mic \"A\" · not present", "Boxen · not present"],
        "the names kept"
    );
}

// Proves: TC-022-003-P
#[test]
fn change_keeps_its_part_in_the_form_and_the_next_start_takes_it() {
    for i in 0..3 {
        let folder = TestFolder::new();
        write_files(folder.path(), i);
        let bench = start(folder.path());
        change_every_part(bench, folder.path(), i, Highlights::Held);
    }
}

/// Gives every object in this value these members.
fn add_to_every_object(json: &mut Json, added: &Json) {
    match json {
        Json::Object(members) => {
            for value in members.values_mut() {
                add_to_every_object(value, added);
            }
            members.extend(added.clone().members().clone());
        }
        Json::Array(values) => {
            for value in values {
                add_to_every_object(value, added);
            }
        }
        _ => {}
    }
}

// Factor: unusablePart=noPart, members SettingsFiles does not name there
// Proves: TC-022-003-E
#[test]
fn member_the_form_does_not_name_is_passed_over_in_every_object_and_gone_when_next_written() {
    let folder = TestFolder::new();
    let plain = folder.join("plain");
    let more = folder.join("more");
    for directory in [&plain, &more] {
        fs::create_dir(directory).unwrap();
        write_files(directory, 0);
    }
    // One no file names, and one only the small file names.
    let added =
        Json::read(r#"{"unmapped":{"a":[null,1.5,{"b":"c"}]},"settings_directory":"D:/x"}"#);
    for (file, text) in json_files(0) {
        let mut json = Json::read(&text);
        add_to_every_object(&mut json, &added);
        fs::write(more.join(file), json.write()).unwrap();
    }
    let bench = start(&more);
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![]);
    assert_eq!(v, start(&plain).values());
    change_every_part(bench, &more, 0, Highlights::Held);
}

/// shack_settings.json as a first start keeps it with a change.
fn first_start_json() -> Json {
    let folder = TestFolder::new();
    let mut bench = common::files::start_new(folder.path());
    assert_taken(&bench.save(vec![SettingChange::HoldTx(ShackSettings::HOLD_TX)]));
    read_json(folder.path(), SHACK_SETTINGS)
}

// Factor: unusablePart=noPart, a setting the file of shackSettings lacks
// Proves: TC-022-003-E
#[test]
fn setting_the_file_lacks_has_its_first_value_and_the_others_stay() {
    let mut first = first_start_json();
    let mut full = Json::read(&in_present_form(&shack_settings(0).0));
    let display = "display_settings";
    // The object, and the members of it the file lacks.
    let mut rows: Vec<(&[&str], Vec<String>)> = Vec::new();
    for member in full.members().keys() {
        let member = member.as_str();
        // Without its form number the file is of form 1: `other_forms`.
        let no_setting = ["shack_id", "revision", FORM_NUMBER_MEMBER];
        if !no_setting.contains(&member) && !CONTEST_MEMBERS.contains(&member) {
            rows.push((&[], vec![member.into()]));
        }
    }
    rows.push((&[], texts(&CONTEST_MEMBERS)));
    for member in full.at(&[display]).members().keys() {
        rows.push((&["display_settings"], vec![member.clone()]));
    }
    assert!(rows.len() >= 60, "every setting: {}", rows.len());
    for (above, lacks) in rows {
        let folder = TestFolder::new();
        write_files(folder.path(), 0);
        let mut lacking = full.clone();
        for member in &lacks {
            lacking.at(above).members().remove(member);
        }
        fs::write(folder.join(SHACK_SETTINGS), lacking.write()).unwrap();

        let mut bench = start(folder.path());
        assert_eq!(bench.values().unusable_saved, vec![], "{lacks:?}");
        // A change to the value it has writes the whole part as it was taken.
        let hold_tx = bench.values().hold_tx;
        assert_taken(&bench.save(vec![SettingChange::HoldTx(hold_tx)]));

        let mut expected = lacking;
        for member in &lacks {
            if let Some(value) = first.at(above).members().get(member) {
                let value = value.clone();
                expected.at(above).members().insert(member.clone(), value);
            }
            if member == "retain_qso_comment" {
                // Off at first, and then the comment is not taken.
                expected.members().remove("qso_comment");
            }
        }
        *expected.at(&["revision"]) = Json::Number("42".into());
        assert_eq!(
            read_json(folder.path(), SHACK_SETTINGS),
            expected,
            "{lacks:?}"
        );
    }
}

// Factor: unusablePart=noPart, a StationRecord without its selectedStrategy
// Proves: TC-022-003-E
#[test]
fn station_record_without_its_strategy_has_default_and_stays_otherwise() {
    let folder = TestFolder::new();
    write_files(folder.path(), 0);
    let (text, mut shack) = shack_settings(0);
    let mut json = Json::read(&in_present_form(&text));
    let Json::Array(records) = json.at(&["station_records"]) else {
        panic!("an array")
    };
    records[0].members().remove("selected_strategy").unwrap();
    fs::write(folder.join(SHACK_SETTINGS), json.write()).unwrap();

    let v = start(folder.path()).values();
    assert_eq!(v.unusable_saved, vec![]);
    shack.station_records[0].selected_strategy =
        builtin(builtin_operating_strategies::DEFAULT_NAME);
    assert_eq!(v.station_records, shack.station_records);
}

const LEAVE_FOR_CALLING_STATIONS: &str = "leave_for_calling_stations";
const MINIMUM_SNR_DB_MEMBER: &str = "minimum_snr_db";
const SKIP_WORKED_MEMBER: &str = "skip_worked";

/// Removes this member from every object in this value; how many it removed.
fn remove_from_every_object(json: &mut Json, member: &str) -> usize {
    match json {
        Json::Object(members) => {
            let here = usize::from(members.remove(member).is_some());
            here + members
                .values_mut()
                .map(|value| remove_from_every_object(value, member))
                .sum::<usize>()
        }
        Json::Array(values) => values
            .iter_mut()
            .map(|value| remove_from_every_object(value, member))
            .sum(),
        _ => 0,
    }
}

// Factor: autoKeysKept=withoutLeaveForCallingStations
// Proves: TC-022-003-E
#[test]
fn auto_keys_kept_without_leave_for_calling_stations_have_it_true_in_every_file() {
    let folder = TestFolder::new();
    write_files(folder.path(), 0);
    let mut removed = Vec::new();
    for file in [SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE] {
        let mut json = read_json(folder.path(), file);
        removed.push((
            file,
            remove_from_every_object(&mut json, LEAVE_FOR_CALLING_STATIONS),
        ));
        fs::write(folder.join(file), json.write()).unwrap();
    }
    let (_, shack) = shack_settings(0);
    let (_, saved) = strategies();
    let (_, mut contests) = contests();
    // Two StationRecords and one contestKeys; every strategy; every contest.
    let in_shack = shack.station_records.len() + shack.contest_keys.len();
    assert_eq!(
        removed,
        [
            (SHACK_SETTINGS, in_shack),
            (OPERATING_STRATEGIES, saved.len()),
            (CONTEST_FILE, contests.len())
        ],
        "inconclusive: the files carried the member"
    );

    let mut bench = start(folder.path());
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![]);
    let mut expected = builtin_operating_strategies();
    expected[4] = saved[0].clone();
    expected.extend_from_slice(&saved[1..]);
    for strategy in &mut expected {
        strategy.auto_keys.leave_for_calling_stations = true;
    }
    assert_eq!(v.operating_strategies, expected, "an operating strategy");
    let mut records = shack.station_records.clone();
    for record in &mut records {
        record
            .selected_strategy
            .auto_keys
            .leave_for_calling_stations = true;
    }
    assert_eq!(
        v.station_records, records,
        "a StationRecord's selectedStrategy"
    );
    for contest in &mut contests {
        contest.auto_keys.leave_for_calling_stations = true;
    }
    assert_eq!(v.contests, contests, "the ContestFile");
    // contestKeys is no value of settingsPort: the part, written whole as it was taken, has it.
    assert_taken(&bench.save(vec![SettingChange::HoldTx(v.hold_tx)]));
    let mut written = read_json(folder.path(), SHACK_SETTINGS);
    let Json::Array(kept) = written.at(&["contest_keys"]) else {
        panic!("an array")
    };
    let member = kept[0].at(&["keys", "auto_keys", LEAVE_FOR_CALLING_STATIONS]);
    assert_eq!(*member, Json::Bool(true), "contestKeys");
}

// Factor: rankingKeysKept=withoutMinimumSnrDb
// Proves: TC-022-003-E
#[test]
fn ranking_keys_kept_without_minimum_snr_db_have_the_shipped_one_and_a_contest_none() {
    let shipped = builtin_operating_strategies::MINIMUM_SNR_DB;
    let folder = TestFolder::new();
    write_files(folder.path(), 0);
    let mut removed = Vec::new();
    for file in [SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE] {
        let mut json = read_json(folder.path(), file);
        removed.push((
            file,
            remove_from_every_object(&mut json, MINIMUM_SNR_DB_MEMBER),
        ));
        fs::write(folder.join(file), json.write()).unwrap();
    }
    let (_, shack) = shack_settings(0);
    let (_, saved) = strategies();
    let (_, contests) = contests();
    // Two StationRecords' selectedStrategy; every strategy; a contest has none to remove.
    assert_eq!(
        removed,
        [
            (SHACK_SETTINGS, shack.station_records.len()),
            (OPERATING_STRATEGIES, saved.len()),
            (CONTEST_FILE, 0)
        ],
        "inconclusive: the files carried the member"
    );
    assert!(
        contests
            .iter()
            .all(|c| c.ranking_keys.minimum_snr_db.is_none())
            && !shack.contest_keys.is_empty()
            && shack
                .contest_keys
                .iter()
                .all(|k| k.keys.ranking_keys.minimum_snr_db.is_none()),
        "inconclusive: a contest of the files had a minimum, or no contestKeys was kept"
    );

    let mut bench = start(folder.path());
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![], "each part is used");
    let mut expected = builtin_operating_strategies();
    expected[4] = saved[0].clone();
    expected.extend_from_slice(&saved[1..]);
    for strategy in &mut expected {
        strategy.ranking_keys.minimum_snr_db = Some(shipped);
    }
    assert_eq!(v.operating_strategies, expected, "an operating strategy");
    let mut records = shack.station_records.clone();
    for record in &mut records {
        record.selected_strategy.ranking_keys.minimum_snr_db = Some(shipped);
    }
    assert_eq!(
        v.station_records, records,
        "a StationRecord's selectedStrategy"
    );
    assert_eq!(v.contests, contests, "the ContestFile: without a minimum");
    // contestKeys is no value of settingsPort: the part, written whole as it was taken, has none.
    assert_taken(&bench.save(vec![SettingChange::HoldTx(v.hold_tx)]));
    let mut written = read_json(folder.path(), SHACK_SETTINGS);
    let Json::Array(kept) = written.at(&["contest_keys"]) else {
        panic!("an array")
    };
    let keys = kept[0].at(&["keys", "ranking_keys"]).members();
    assert!(
        matches!(keys.get(MINIMUM_SNR_DB_MEMBER), None | Some(Json::Null)),
        "contestKeys: {keys:?}"
    );
}

// Factor: rankingKeysKept=withoutSkipWorked
// Proves: TC-022-003-E
#[test]
fn ranking_keys_kept_without_skip_worked_have_the_shipped_one_and_a_contest_none() {
    let shipped = builtin_operating_strategies::SKIP_WORKED;
    let folder = TestFolder::new();
    write_files(folder.path(), 0);
    let mut removed = Vec::new();
    for file in [SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE] {
        let mut json = read_json(folder.path(), file);
        removed.push((
            file,
            remove_from_every_object(&mut json, SKIP_WORKED_MEMBER),
        ));
        fs::write(folder.join(file), json.write()).unwrap();
    }
    let (_, shack) = shack_settings(0);
    let (_, saved) = strategies();
    let (_, contests) = contests();
    // Two StationRecords' selectedStrategy; every strategy; a contest has none to remove.
    assert_eq!(
        removed,
        [
            (SHACK_SETTINGS, shack.station_records.len()),
            (OPERATING_STRATEGIES, saved.len()),
            (CONTEST_FILE, 0)
        ],
        "inconclusive: the files carried the member"
    );
    assert!(
        saved
            .iter()
            .chain(shack.station_records.iter().map(|r| &r.selected_strategy))
            .any(|s| s.ranking_keys.skip_worked != Some(shipped)),
        "inconclusive: every kept strategy had the shipped skipWorked already"
    );
    assert!(
        contests
            .iter()
            .all(|c| c.ranking_keys.skip_worked.is_none())
            && !shack.contest_keys.is_empty()
            && shack
                .contest_keys
                .iter()
                .all(|k| k.keys.ranking_keys.skip_worked.is_none()),
        "inconclusive: a contest of the files had skipWorked, or no contestKeys was kept"
    );

    let mut bench = start(folder.path());
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![], "each part is used");
    let mut expected = builtin_operating_strategies();
    expected[4] = saved[0].clone();
    expected.extend_from_slice(&saved[1..]);
    for strategy in &mut expected {
        strategy.ranking_keys.skip_worked = Some(shipped);
    }
    assert_eq!(v.operating_strategies, expected, "an operating strategy");
    let mut records = shack.station_records.clone();
    for record in &mut records {
        record.selected_strategy.ranking_keys.skip_worked = Some(shipped);
    }
    assert_eq!(
        v.station_records, records,
        "a StationRecord's selectedStrategy"
    );
    assert_eq!(v.contests, contests, "the ContestFile: without skipWorked");
    // contestKeys is no value of settingsPort: the part, written whole as it was taken, has none.
    assert_taken(&bench.save(vec![SettingChange::HoldTx(v.hold_tx)]));
    let mut written = read_json(folder.path(), SHACK_SETTINGS);
    let Json::Array(kept) = written.at(&["contest_keys"]) else {
        panic!("an array")
    };
    let keys = kept[0].at(&["keys", "ranking_keys"]).members();
    assert!(
        matches!(keys.get(SKIP_WORKED_MEMBER), None | Some(Json::Null)),
        "contestKeys: {keys:?}"
    );
}

// Factor: highlightsKept=withoutHighlights
// Proves: TC-022-003-P
#[test]
fn parts_kept_without_highlights_are_used_with_the_shipped_ones_of_their_kind() {
    let member = "highlights";
    let folder = TestFolder::new();
    write_files(folder.path(), 0);
    let mut removed = Vec::new();
    for file in [SHACK_SETTINGS, OPERATING_STRATEGIES, CONTEST_FILE] {
        let mut json = read_json(folder.path(), file);
        removed.push((file, remove_from_every_object(&mut json, member)));
        fs::write(folder.join(file), json.write()).unwrap();
    }
    let (_, shack) = shack_settings(0);
    let (_, saved) = strategies();
    let (_, mut contests) = contests();
    // Two StationRecords and one contestKeys; every strategy; every contest.
    let in_shack = shack.station_records.len() + shack.contest_keys.len();
    assert_eq!(
        removed,
        [
            (SHACK_SETTINGS, in_shack),
            (OPERATING_STRATEGIES, saved.len()),
            (CONTEST_FILE, contests.len())
        ],
        "inconclusive: the files carried the member"
    );

    let mut bench = start(folder.path());
    let v = bench.values();
    assert_eq!(v.unusable_saved, vec![], "each part is used");
    let mut expected = builtin_operating_strategies();
    expected[4] = saved[0].clone();
    expected.extend_from_slice(&saved[1..]);
    for strategy in &mut expected {
        strategy.highlights = shipped_strategy_highlights();
    }
    assert_eq!(v.operating_strategies, expected, "an operating strategy");
    let mut records = shack.station_records.clone();
    for record in &mut records {
        record.selected_strategy.highlights = shipped_strategy_highlights();
    }
    assert_eq!(
        v.station_records, records,
        "a StationRecord's selectedStrategy"
    );
    for contest in &mut contests {
        contest.highlights = shipped_contest_highlights();
    }
    assert_eq!(v.contests, contests, "the ContestFile");
    // contestKeys is no value of settingsPort: the part, written whole as it was taken, has them.
    assert_taken(&bench.save(vec![SettingChange::HoldTx(v.hold_tx)]));
    let mut written = read_json(folder.path(), SHACK_SETTINGS);
    let Json::Array(kept) = written.at(&["contest_keys"]) else {
        panic!("an array")
    };
    let Json::Array(highlights) = kept[0].at(&["keys", member]) else {
        panic!("an array")
    };
    let classes: Vec<Json> = highlights
        .iter_mut()
        .map(|entry| entry.at(&["highlight_class"]).clone())
        .collect();
    let shipped: Vec<Json> = shipped_contest_highlights()
        .iter()
        .map(|entry| {
            let class = HIGHLIGHT_CLASSES
                .iter()
                .find(|(_, class)| *class == entry.highlight_class);
            Json::text(class.expect("its name").0)
        })
        .collect();
    assert_eq!(classes, shipped, "contestKeys");
}

// Factor: highlightsKept=emptyHighlights
// Proves: TC-022-003-N
#[test]
fn part_kept_with_empty_highlights_cannot_be_used() {
    for (part, file, list) in [
        (
            SavedPart::OperatingStrategies,
            OPERATING_STRATEGIES,
            "operating_strategies",
        ),
        (SavedPart::ContestFile, CONTEST_FILE, "contests"),
    ] {
        let folder = TestFolder::new();
        write_files(folder.path(), 0);
        let mut json = read_json(folder.path(), file);
        let Json::Array(members) = json.at(&[list]) else {
            panic!("an array")
        };
        *members[0].at(&["highlights"]) = Json::Array(Vec::new());
        fs::write(folder.join(file), json.write()).unwrap();
        let v = start(folder.path()).values();
        assert_eq!(v.unusable_saved, vec![part]);
    }
}

/// How a file is made one that is not of its form.
enum Damage {
    /// The member at this path takes this value.
    Value(&'static [&'static str], &'static str),
    /// The object at this path lacks this member.
    Lacks(&'static [&'static str], &'static str),
    /// Its first text takes the place of its second.
    Text(&'static str, &'static str),
    /// These bytes are the file.
    Bytes(&'static [u8]),
    /// One letter of a text in Latin-1, which is no UTF-8.
    NotUtf8,
    /// A directory stands in the file's place, so that it cannot be read.
    Directory,
}

// Factor: unusablePart=each of the six parts a directory holds, by its form
// Proves: TC-022-003-N
#[test]
fn file_not_of_its_form_cannot_be_used_and_is_named() {
    use Damage::*;
    use SavedPart as Part;
    let rows: Vec<(Part, &str, Damage)> = vec![
        (Part::ShackSettings, SHACK_SETTINGS, Lacks(&[], "shack_id")),
        (Part::ShackSettings, SHACK_SETTINGS, Lacks(&[], "revision")),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Lacks(&["radio"], "kind"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Text("{\"theme\"", "{\"theme\":\"day\",\"theme\""),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Text("\"callsign\"", "\"callsign\":\"Q1ABC\",\"callsign\""),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["callsign"], "9"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["operator_callsign"], "null"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["slice_count"], "3.0"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["slice_count"], "3e0"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["slice_count"], "\"3\""),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Text("14074000", "14074000.0"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["hold_tx"], "1"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["split"], "\"fakeIt\""),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            // The contest's id alone is kept.
            Value(&["selected_contest"], "{\"id\":\"contest_1\"}"),
        ),
        (
            Part::ShackSettings,
            SHACK_SETTINGS,
            Value(&["contest_selected_at"], "\"2026-12-14 11:30:00\""),
        ),
        (
            Part::OperatingStrategies,
            OPERATING_STRATEGIES,
            Lacks(&[], "strategies_revision"),
        ),
        (
            Part::OperatingStrategies,
            OPERATING_STRATEGIES,
            Text("\"states\"", "\"US_states\""),
        ),
        (
            Part::WantedList,
            WANTED_LIST,
            Lacks(&[], "wanted_list_revision"),
        ),
        (
            Part::WantedList,
            WANTED_LIST,
            Text("\"added_utc_ms\":5", "\"added_utc_ms\":\"5\""),
        ),
        (Part::WantedList, WANTED_LIST, Directory),
        (
            Part::MostWantedList,
            MOST_WANTED_LIST,
            Text("\"246\"", "246"),
        ),
        (
            Part::MostWantedList,
            MOST_WANTED_LIST,
            // Also a name the form does not name.
            Text("\"date\"", "\"unmapped\":0,\"unmapped\":0,\"date\""),
        ),
        (Part::ContestFile, CONTEST_FILE, Bytes(b"")),
        (Part::ContestFile, CONTEST_FILE, Bytes(b"[]")),
        (Part::ContestFile, CONTEST_FILE, Bytes(b"{}")),
        (Part::ContestFile, CONTEST_FILE, Text("]}", "]} x")),
        (Part::ContestFile, CONTEST_FILE, NotUtf8),
        (
            Part::CountryFile,
            COUNTRY_FILE,
            Bytes(b"no entity stands here\n"),
        ),
    ];
    for (n, (part, file, damage)) in rows.into_iter().enumerate() {
        let folder = TestFolder::new();
        write_files(folder.path(), 0);
        let path = folder.join(file);
        let text = fs::read_to_string(&path).unwrap();
        let edited = |edit: &dyn Fn(&mut Json)| {
            let mut json = Json::read(&text);
            edit(&mut json);
            json.write().into_bytes()
        };
        let damaged = match damage {
            Value(at, value) => edited(&|json| *json.at(at) = Json::read(value)),
            Lacks(at, member) => edited(&|json| {
                json.at(at).members().remove(member).expect("a member");
            }),
            Text(from, to) => {
                // The last place: the end of the text, or the only one.
                let at = text.rfind(from).expect("the text to damage");
                format!("{}{to}{}", &text[..at], &text[at + from.len()..]).into_bytes()
            }
            Bytes(bytes) => bytes.to_vec(),
            NotUtf8 => {
                let (before, after) = text.split_once('ü').expect("a letter beyond ASCII");
                [before.as_bytes(), b"\xfc", after.as_bytes()].concat()
            }
            Directory => {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
                let v = start(folder.path()).values();
                assert_eq!(v.unusable_saved, vec![part], "row {n} of {file}");
                assert!(path.is_dir(), "left as it is");
                continue;
            }
        };
        fs::write(&path, &damaged).unwrap();
        let v = start(folder.path()).values();
        assert_eq!(v.unusable_saved, vec![part], "row {n} of {file}");
        assert_eq!(fs::read(&path).unwrap(), damaged, "row {n}: left as it is");
    }
}

//! TC-022-014 over files of the form WsjtRustSettings::SettingsFiles gives, and of an earlier and of a
//! newer form (`other_forms`).
//!
//! The tests spell out the file members and literals independently, following
//! SettingsFiles for names. The product's own FileStorage reads and keeps them, in a folder of
//! the test's own.

#[path = "../common/mod.rs"]
mod common;
mod other_forms;

use std::fs;
use std::path::Path;

use common::files::in_present_form;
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
/// The i-th operating strategy of the sets asked for stations not worked before in each of seven
/// things: the first and the last ever, the two between on the band. Each thing leads the order.
const ASKED_EVER: &[&str] = &[
    "not_worked_before_dxcc_entity",
    "not_worked_before_callsign",
    "not_worked_before_grid",
    "not_worked_before_cq_zone",
    "not_worked_before_itu_zone",
    "not_worked_before_continent",
    "not_worked_before_prefix",
];
const ASKED_ON_BAND: &[&str] = &[
    "not_worked_before_dxcc_entity_band",
    "not_worked_before_callsign_band",
    "not_worked_before_grid_band",
    "not_worked_before_cq_zone_band",
    "not_worked_before_itu_zone_band",
    "not_worked_before_continent_band",
    "not_worked_before_prefix_band",
];
/// Then stand the lists of the sets, and the region where it is not "all".
const FROM_LISTS: &[&str] = &["dxcc_entities", "states", "cq_directives"];
/// What stays of the order of the sets of form 11 and 12, which has each criterion of that time, where
/// stations were asked for ever and where on the band.
const LEFT_EVER: &[&str] = &[
    "most_wanted",
    "not_worked_before_grid_field",
    "not_worked_before_us_state",
    "snr",
    "distance",
    "distance_steps3000_km",
    "distance_steps500_km",
    "hears_us",
];
const LEFT_ON_BAND: &[&str] = &[
    "most_wanted",
    "not_worked_before_dxcc_entity",
    "not_worked_before_callsign",
    "not_worked_before_grid",
    "not_worked_before_grid_field",
    "not_worked_before_grid_field_band",
    "not_worked_before_cq_zone",
    "not_worked_before_itu_zone",
    "not_worked_before_continent",
    "not_worked_before_prefix",
    "not_worked_before_us_state",
    "not_worked_before_us_state_band",
    "snr",
    "distance",
    "distance_steps3000_km",
    "distance_steps500_km",
    "hears_us",
];
/// The same for the forms before 11, which had fewer criteria.
const FIRST_LEFT_EVER: &[&str] = &["most_wanted", "snr", "distance", "hears_us"];
const FIRST_LEFT_ON_BAND: &[&str] = &[
    "most_wanted",
    "not_worked_before_dxcc_entity",
    "not_worked_before_callsign",
    "not_worked_before_grid",
    "not_worked_before_cq_zone",
    "not_worked_before_itu_zone",
    "not_worked_before_continent",
    "not_worked_before_prefix",
    "snr",
    "distance",
    "hears_us",
];
/// The order the i-th contest of the sets of the earlier forms gets: they hold none, so its rules give
/// it, behind the CQ words chosen in each.
const ORDERS_BY_RULES: [&[&str]; 8] = [
    &["cq_directives", "distance_steps3000_km", "snr"],
    &[
        "cq_directives",
        "not_worked_before_grid_field_band",
        "distance_steps500_km",
        "snr",
    ],
    &["cq_directives", "not_worked_before_grid_band", "snr"],
    &["cq_directives", "snr"],
    &["cq_directives", "not_worked_before_grid_field_band", "snr"],
    &[
        "cq_directives",
        "not_worked_before_grid_band",
        "distance",
        "snr",
    ],
    &["cq_directives", "snr"],
    &[
        "cq_directives",
        "not_worked_before_grid_field_band",
        "distance_steps3000_km",
        "snr",
    ],
];
/// The order of the keys the sets keep for a contest that no file has: there are no rules for it.
const ORDER_WITHOUT_RULES: &[&str] = &["cq_directives"];

/// The criterion a file writes so.
fn criterion(name: &str) -> QSOValueCriterion {
    let found = CRITERIA.iter().find(|(written, _)| *written == name);
    found.unwrap_or_else(|| panic!("no criterion {name}")).1
}

fn criteria(names: &[&str]) -> Vec<QSOValueCriterion> {
    names.iter().map(|name| criterion(name)).collect()
}

/// An order as a file writes it.
fn order_json(names: &[&str]) -> Json {
    Json::Array(names.iter().map(|name| Json::text(name)).collect())
}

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

/// What the files read lack of the values of the present form; the settings then have the value of
/// the first start, of the highlights the shipped ones of each object's kind, and the order that
/// the settings of that time become. Each lacks what those before it lack too.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Lacks {
    Nothing,
    /// The criteria that came in the place of settings that left stations out, and the region of a
    /// contest.
    Classes,
    IgnoreList,
    Criteria,
    AnswerCallers,
    Highlights,
}

impl Lacks {
    /// The order of the i-th operating strategy as it is read.
    fn order_of_strategy(self, i: usize) -> Vec<&'static str> {
        if self < Lacks::Classes {
            return CRITERIA.iter().map(|(name, _)| *name).collect();
        }
        let is_first = self >= Lacks::Criteria;
        let (asked, left) = match (i % 3, is_first) {
            (0, false) => (ASKED_EVER, LEFT_EVER),
            (0, true) => (ASKED_EVER, FIRST_LEFT_EVER),
            (_, false) => (ASKED_ON_BAND, LEFT_ON_BAND),
            (_, true) => (ASKED_ON_BAND, FIRST_LEFT_ON_BAND),
        };
        let region: &[&str] = match nth(&REGIONS, i).1 {
            RegionKind::All => &[],
            _ => &["region"],
        };
        [asked, FROM_LISTS, region, left].concat()
    }

    fn strategies(self) -> Vec<OperatingStrategy> {
        let mut strategies = strategies().1;
        for (i, strategy) in strategies.iter_mut().enumerate() {
            strategy.ranking_keys.order = criteria(&self.order_of_strategy(i));
            if self >= Lacks::Highlights {
                strategy.highlights = shipped_strategy_highlights();
            }
        }
        strategies
    }

    fn contests(self) -> Vec<Contest> {
        let mut contests = contests().1;
        for (i, contest) in contests.iter_mut().enumerate() {
            if self >= Lacks::Classes {
                contest.ranking_keys.region = None;
                contest.ranking_keys.order = criteria(ORDERS_BY_RULES[i]);
            }
            if self >= Lacks::Highlights {
                contest.highlights = shipped_contest_highlights();
            }
        }
        contests
    }

    fn shack_settings(self, i: usize) -> KeptShackSettings {
        let mut shack = shack_settings(i).1;
        if self >= Lacks::Classes {
            for contest in &mut shack.contest_keys {
                contest.keys.ranking_keys.region = None;
                contest.keys.ranking_keys.order = criteria(ORDER_WITHOUT_RULES);
            }
        }
        if self >= Lacks::IgnoreList {
            for record in &mut shack.station_records {
                record.ignore_list = Vec::new();
            }
        }
        if self >= Lacks::AnswerCallers {
            // "After a CQ": no update may make the station answer unasked.
            shack.answer_callers = AnswerCallers::AfterCq;
        }
        if self >= Lacks::Highlights {
            for contest in &mut shack.contest_keys {
                contest.keys.highlights = shipped_contest_highlights();
            }
        }
        shack
    }

    /// The files of `json_files(i)` as the present form writes them once such files were read.
    fn json_files(self, i: usize) -> [(&'static str, Json); 5] {
        json_files(i).map(|(file, text)| {
            let mut json = Json::read(&text);
            if self >= Lacks::IgnoreList && file == SHACK_SETTINGS {
                let Json::Array(records) = json.at(&["station_records"]) else {
                    panic!("an array")
                };
                for record in records {
                    *record.at(&["ignore_list"]) = Json::Array(Vec::new());
                }
            }
            if self >= Lacks::Classes {
                let (list, keys): (_, &[&str]) = match file {
                    OPERATING_STRATEGIES => ("operating_strategies", &["ranking_keys"]),
                    CONTEST_FILE => ("contests", &["ranking_keys"]),
                    SHACK_SETTINGS => ("contest_keys", &["keys", "ranking_keys"]),
                    _ => ("", &[]),
                };
                if !list.is_empty() {
                    let Json::Array(entries) = json.at(&[list]) else {
                        panic!("an array")
                    };
                    for (i, entry) in entries.iter_mut().enumerate() {
                        let order = match file {
                            OPERATING_STRATEGIES => order_json(&self.order_of_strategy(i)),
                            CONTEST_FILE => order_json(ORDERS_BY_RULES[i]),
                            _ => order_json(ORDER_WITHOUT_RULES),
                        };
                        let keys = entry.at(keys).members();
                        keys.insert("order".into(), order);
                        if file != OPERATING_STRATEGIES {
                            keys.remove("region").expect("a member");
                        }
                    }
                }
            }
            if self >= Lacks::AnswerCallers && file == SHACK_SETTINGS {
                *json.at(&[ANSWER_CALLERS]) = Json::text("after_cq");
            }
            if self >= Lacks::Highlights {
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
    let (leave, leave_mode, calls, changes) = [
        (
            r#""leave_mode":"calls","leave_calls":4"#,
            LeaveMode::Calls,
            Some(4),
            None,
        ),
        // The sets up to form 6 give up by time here, which becomes a limit of 10 calls.
        (
            r#""leave_mode":"calls","leave_calls":10"#,
            LeaveMode::Calls,
            Some(10),
            None,
        ),
        (
            r#""leave_mode":"contest","tx_changes":3"#,
            LeaveMode::Contest,
            None,
            Some(3),
        ),
    ][i % 3];
    // Present under every operating strategy; each another than the shipped one.
    let minimum_db = -30 + i as i64;
    assert_ne!(minimum_db, builtin_operating_strategies::MINIMUM_SNR_DB);
    let minimum = format!(r#""{MINIMUM_SNR_DB_MEMBER}":{minimum_db},"#);
    let minimum_value = Some(minimum_db);
    let (highlights_text, highlights) = highlights(&HIGHLIGHT_CLASSES[..15], i);
    let text = format!(
        r#"{{"name":{name},"ranking_keys":{{"region":"{region}",
        "region_continents":{continents},{minimum}"worked_since":{since},"treat73_as_cq":false,
        "dxcc_entities":{{"included":[{{"kind":"prefix","value":"HB"}}]}},
        "states":{{"included":["NY"]}},"cq_directives":{{"included":["DX"]}},
        "order":{order}}},
        "auto_keys":{{{leave},"leave_when_working_another":false,"move_every_psk_heard":1,
        "move_every_psk_not_heard":2,"move_every_no_psk_spots":3,"cq_when_idle":true,
        "cq_wait_periods":4,"cq_quiet_periods":6,"cq_calls":7}},
        "operator_alert_sound":"{sound}","highlights":{highlights_text}}}"#,
        name = quoted(name),
        continents = array(continents),
        order = array(&CRITERIA),
    );
    let value = OperatingStrategy {
        name: name.into(),
        ranking_keys: RankingKeys {
            region: Some(region_value),
            region_continents: values(continents),
            minimum_snr_db: minimum_value,
            worked_since: Some(since_value),
            treat73_as_cq: Some(false),
            dxcc_entities: DXCCEntityList {
                included: vec![DXCCEntityEntry {
                    kind: DXCCEntityEntryKind::Prefix,
                    value: "HB".into(),
                }],
            },
            states: USStateList {
                included: texts(&["NY"]),
            },
            cq_directives: CQDirectiveList {
                included: texts(&["DX"]),
            },
            order: values(&CRITERIA),
        },
        auto_keys: AutoKeys {
            leave_mode,
            leave_calls: calls,
            tx_changes: changes,
            leave_when_working_another: false,
            move_every_psk_heard: 1,
            move_every_psk_not_heard: 2,
            move_every_no_psk_spots: 3,
            cq_when_idle: true,
            cq_wait_periods: 4,
            cq_quiet_periods: 6,
            cq_calls: 7,
        },
        operator_alert_sound: Some(sound_value),
        highlights,
    };
    (text, value)
}

/// The keys of a contest, the members of ContestKeys and of Contest.
fn contest_keys() -> (String, ContestKeys) {
    let text = r#""ranking_keys":{"region":"dx",
        "region_continents":[],"dxcc_entities":{"included":[]},
        "states":{"included":[]},"cq_directives":{"included":["WW"]},
        "order":["region","snr"]},
        "auto_keys":{"leave_mode":"contest","tx_changes":3,"leave_when_working_another":false,
        "move_every_psk_heard":0,"move_every_psk_not_heard":2,"move_every_no_psk_spots":20,
        "cq_when_idle":true,"cq_wait_periods":2,"cq_quiet_periods":0,"cq_calls":99}"#;
    let (highlights_text, highlights) = highlights(&HIGHLIGHT_CLASSES, 5);
    let keys = ContestKeys {
        ranking_keys: RankingKeys {
            region: Some(RegionKind::Dx),
            region_continents: Vec::new(),
            minimum_snr_db: None,
            worked_since: None,
            treat73_as_cq: None,
            dxcc_entities: DXCCEntityList {
                included: Vec::new(),
            },
            states: USStateList {
                included: Vec::new(),
            },
            cq_directives: CQDirectiveList {
                included: texts(&["WW"]),
            },
            order: vec![QSOValueCriterion::Region, QSOValueCriterion::Snr],
        },
        auto_keys: AutoKeys {
            leave_mode: LeaveMode::Contest,
            leave_calls: None,
            tx_changes: Some(3),
            leave_when_working_another: false,
            move_every_psk_heard: 0,
            move_every_psk_not_heard: 2,
            move_every_no_psk_spots: 20,
            cq_when_idle: true,
            cq_wait_periods: 2,
            cq_quiet_periods: 0,
            cq_calls: 99,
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

/// An operating strategy that earlier versions delivered and the operator had changed: it stays, as
/// one of his own.
const CHANGED_FORMER_BUILTIN: &str = "Casual";

/// The saved operating strategies: that one, then three of the operator's own.
fn strategies() -> (String, Vec<OperatingStrategy>) {
    let names = [CHANGED_FORMER_BUILTIN, "Mine 1", "Mine \"2\" \\", "Mine 3"];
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

/// The strategy name of each StationRecord of the files; the settings hold no strategy of it.
const SELECTED: &str = "Selected";
/// The station record member in the current fixtures.
const STRATEGY_NAME: &str = "selected_strategy_name";
/// The member that says when a waiting caller is answered with Auto off.
const ANSWER_CALLERS: &str = "answer_callers";

/// The part shackSettings with every value present and its i-th literals; none is the value of
/// the first start but where a literal comes round to it.
fn shack_settings(i: usize) -> (String, KeptShackSettings) {
    let (theme, theme_value) = nth(&THEMES, i);
    let (rows, waterfall_rows) = nth(&ROWS, i);
    let (depth, decode_depth) = nth(&DEPTHS, i);
    let (split, split_value) = nth(&SPLITS, i);
    let (continent, shack_continent) = nth(&CONTINENTS, i);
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
              "{STRATEGY_NAME}":"{SELECTED}","special_activity":"hound",
              "qso_exchange":"","rx_offset":1500,"tx_offset":0,"tx_power":{any},
              "propagation_mode":"EME","ignore_list":["Q5ABC","Italy","Q6*"]}},
            {{"station_letter":"A","operating_mode":"ft8","{STRATEGY_NAME}":"{SELECTED}",
              "special_activity":"none","ignore_list":[]}}],
        "display_settings":{{"theme":"{theme}","waterfall_rows":"{rows}","zero_db":-7,"gain_db":70,
            "speed":1.5,"flatten":false,"spectrum_line":true,"signal_height_px":240,
            "distance_in_miles":true,"alert_sound":true,"alert_notification":true,
            "tx_messages_to_rx_frequency":false,"show_fox_codes":true,
            "waterfall_callsigns":true}},
        "radio":{{"model":"Some Radio","kind":"{kind}","slices_offered":{slices}}},
        "slice_count":3,"gui_client":"Shack PC",
        "station_ui_places":[{{"station_letter":"A","detached":true,"window_place":{any}}},
            {{"station_letter":"B","detached":false}}],
        "station_ui_shown":"B","shack_id":"0a1b2c3",
        "psk_spots_read":false,"psk_spots_broker":"broker.local:1883",
        "reception_reports_sent":true,"revision":41,
        "contest_keys":[{{"contest_id":"left_out","keys":{{{keys_text},"operator_alert_sound":"beep"}}}}],
        "shack_continent":"{continent}","cq_words":["DX","TEST"],
        "cabrillo_header":{{{cabrillo}}},
        "working_frequencies":[{{"operating_mode":"ft8","band":"20m","dial_frequency":14074000}},
            {{"operating_mode":"ft4","band":"40m","dial_frequency":7047500}}],
        "hold_tx":true,"{ANSWER_CALLERS}":"always",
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
                selected_strategy_name: SELECTED.into(),
                special_activity: Activity::Hound,
                qso_exchange: some(""),
                rx_offset_hz: Some(1500),
                tx_offset_hz: Some(0),
                tx_power: some(ANY_TEXT),
                propagation_mode: some("EME"),
                ignore_list: texts(&["Q5ABC", "Italy", "Q6*"]),
            },
            StationRecord {
                station_letter: "A".into(),
                band: None,
                operating_mode: OperatingMode::Ft8,
                selected_strategy_name: SELECTED.into(),
                special_activity: Activity::None,
                qso_exchange: None,
                rx_offset_hz: None,
                tx_offset_hz: None,
                tx_power: None,
                propagation_mode: None,
                ignore_list: Vec::new(),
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
            // The sets up to form 8 lack it, and it is on where it was never kept.
            waterfall_callsigns: true,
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
        hold_tx: true,
        answer_callers: AnswerCallers::Always,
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

const MOST_WANTED: &str = r#"{"date":"2026-01-02",
    "rows":[{"most_wanted_rank":"1","adif_number":"344"},
        {"most_wanted_rank":"3","adif_number":"246"}]}"#;
const LAST_NAMES: &str = r#"{"audio_last_names":[
    {"direction":"input","id":"in-1","name":"Mic \"A\""},
    {"direction":"output","id":"out-1","name":"Lautsprecher für CW"}]}"#;

/// What MOST_WANTED says.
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

/// What LAST_NAMES says.
const LABELS: [&str; 2] = [
    "Mic \"A\" · not present",
    "Lautsprecher für CW · not present",
];

const SHACK_SETTINGS: &str = "shack_settings.json";
const OPERATING_STRATEGIES: &str = "operating_strategies.json";
const MOST_WANTED_LIST: &str = "most_wanted_list.json";
const CONTEST_FILE: &str = "contest_file.json";
const COUNTRY_FILE: &str = "country_file.txt";
const AUDIO_LAST_NAMES: &str = "audio_last_names.json";

/// Every file of the settings in JSON but the small one, shackSettings with its i-th literals.
fn json_files(i: usize) -> [(&'static str, String); 5] {
    [
        (SHACK_SETTINGS, shack_settings(i).0),
        (OPERATING_STRATEGIES, strategies().0),
        (MOST_WANTED_LIST, MOST_WANTED.into()),
        (CONTEST_FILE, contests().0),
        (AUDIO_LAST_NAMES, LAST_NAMES.into()),
    ]
    .map(|(name, text)| (name, in_present_form(&text)))
}

fn read_json(directory: &Path, file: &str) -> Json {
    Json::read(&fs::read_to_string(directory.join(file)).unwrap())
}

fn start(directory: &Path) -> Bench {
    Bench::start_on_files(Setup::default(), directory)
}

/// Every value of the files of `Lacks::json_files(i)` is taken, where the files read lack this.
#[track_caller]
fn assert_files_taken(v: &SettingsValues, i: usize, lacks: Lacks) {
    assert_eq!(v.unusable_saved, vec![]);
    let mut shack = lacks.shack_settings(i);
    // contestKeys is no value of settingsPort; `change_every_part` reads it from its file.
    shack.contest_keys = Vec::new();
    assert_eq!(kept_from(v), shack);

    let mut expected = builtin_operating_strategies();
    expected.extend(lacks.strategies());
    assert_eq!(v.operating_strategies, expected);
    assert_eq!(v.strategies_revision, 6);

    assert_eq!(v.most_wanted_list_in_use, Some(most_wanted_list()));

    assert_eq!(v.contests, lacks.contests());
    assert_eq!(v.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(v.country_file_status.version.as_deref(), Some(CTY_VERSION));
    let labels: Vec<&str> = v.audio_endpoints.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(labels, LABELS);
}

/// The members of the contest selected, present together ('contestMoment').
const CONTEST_MEMBERS: [&str; 2] = ["selected_contest", "contest_selected_at"];

/// Changes every part of a start over files with the values of `json_files(i)` that lack this: each
/// file then holds the members of the form and no other, and the next start takes them.
fn change_every_part(mut bench: Bench, directory: &Path, i: usize, lacks: Lacks) {
    let files = lacks.json_files(i);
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
    let own = lacks.strategies();
    assert_taken(&bench.update_strategy("Mine 1", own[1].clone()));
    assert_eq!(read_json(directory, OPERATING_STRATEGIES), saved);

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
    assert_taken(&bench.replace_contests(lacks.contests()));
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

const MINIMUM_SNR_DB_MEMBER: &str = "minimum_snr_db";

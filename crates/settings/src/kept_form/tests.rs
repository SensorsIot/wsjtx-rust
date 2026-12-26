use super::*;
use crate::contest::contest_table;
use crate::store::Store;
use crate::strategy::builtin_operating_strategies;

/// The part the bytes hold in the present form.
fn present(kind: KeptPartKind, bytes: Vec<u8>) -> Option<KeptPart> {
    part_of(kind, bytes).map(|read| {
        assert_eq!(read.earlier_form, None);
        read.value
    })
}

fn there_and_back(kind: KeptPartKind, part: KeptPart) -> String {
    let text = text_of(&part);
    assert_eq!(present(kind, text.clone().into_bytes()), Some(part));
    text
}

/// shackSettings with a value in each of its features and lists.
fn full_shack_settings() -> KeptShackSettings {
    let store = Store::first_start("0abcdef".into(), &[]);
    let Some(KeptPart::ShackSettings(kept)) = store.part(KeptPartKind::ShackSettings, &[]) else {
        panic!("no shackSettings");
    };
    let contest = contest_table().remove(0);
    let text = |t: &str| Some(t.to_owned());
    let place = |letter: &str| StationUIPlace {
        station_letter: letter.into(),
        detached: true,
        window_place: text("1,2,3,4"),
    };
    KeptShackSettings {
        operator_callsign: text("HB9XYZ"),
        qso_comment: text("a \"quoted\" \\ comment"),
        station_records: vec![StationRecord {
            station_letter: "A".into(),
            band: text("20m"),
            operating_mode: OperatingMode::Ft4,
            selected_strategy_name: "Mine".into(),
            special_activity: Activity::NaVhf,
            qso_exchange: text("JN47"),
            rx_offset_hz: Some(1500),
            tx_offset_hz: Some(1000),
            tx_power: text("5 W"),
            propagation_mode: text("ES"),
        }],
        display_settings: DisplaySettings {
            speed: 2.5,
            signal_height_px: Some(120),
            ..kept.display_settings
        },
        radio: Some(RadioChoice {
            model: "FLEX-6700".into(),
            kind: RadioKind::FlexRadio,
            slices_offered: 8,
        }),
        gui_client: text("Müller 😀"),
        station_ui_places: vec![place("A"), place("B")],
        station_ui_shown: text("A"),
        psk_spots_broker: text("localhost:1883"),
        contest_keys: vec![KeptContestKeys {
            contest_id: contest.id,
            keys: ContestKeys {
                ranking_keys: contest.ranking_keys,
                auto_keys: contest.auto_keys,
                operator_alert_sound: Some(OperatorAlertSound::OldPhone),
                highlights: contest.highlights,
            },
        }],
        shack_continent: Some(Continent::Eu),
        cq_words: vec!["POTA".into()],
        split: SplitOperation::FakeIt,
        kept_audio_drives: vec![BandLevel {
            band: "20m".into(),
            drive_db: -12,
        }],
        kept_tx_powers: vec![BandPower {
            band: "20m".into(),
            power_pct: 50,
        }],
        cat_place: Some(crate::values::CatPlace {
            container: text("{6a1f}"),
            usb_parent: None,
            serial_port: "COM3".into(),
            serial_rate: 9600,
        }),
        flex_register_port: Some(4991),
        tqsl_path: text("C:\\Program Files\\TrustedQSL\\tqsl.exe"),
        lotw_station_locations: vec![LoTWStationLocation {
            callsign: "HB9XYZ/P".into(),
            name: "Zürich portable".into(),
        }],
        web_origin: text("https://shack.example"),
        selected_contest: text("ww_digi"),
        contest_selected_at: text("2026-12-15T00:00:00Z"),
        ..*kept
    }
}

#[test]
fn every_part_comes_back_from_its_text() {
    let text = there_and_back(
        KeptPartKind::ShackSettings,
        KeptPart::ShackSettings(Box::new(full_shack_settings())),
    );
    for member in [
        r#""shack_id":"0abcdef""#,
        r#""rx_offset":1500"#,
        r#""special_activity":"na_vhf""#,
        r#""selected_strategy_name":"Mine""#,
        r#""selected_contest":"ww_digi""#,
        r#""dial_frequency":14074000"#,
        r#""speed":2.5"#,
        r#""lotw_station_locations":[{"callsign":"HB9XYZ/P","name":"Zürich portable"}]"#,
        r#""cat_place":{"container":"{6a1f}","serial_port":"COM3","serial_rate":9600}"#,
    ] {
        assert!(text.contains(member), "{member} in {text}");
    }
    assert!(!text.contains("flex_radio_address") && !text.contains("null"));
    let text = there_and_back(
        KeptPartKind::OperatingStrategies,
        KeptPart::OperatingStrategies {
            strategies: builtin_operating_strategies(),
            strategies_revision: 7,
        },
    );
    assert!(text.contains(r#""treat73_as_cq":true"#), "{text}");
    there_and_back(
        KeptPartKind::WantedList,
        KeptPart::WantedList {
            wanted_list: vec![WantedEntry {
                pattern: "HB9*".into(),
                added_utc_ms: 1_797_249_600_000,
            }],
            wanted_list_revision: 2,
        },
    );
    there_and_back(
        KeptPartKind::MostWantedList,
        KeptPart::MostWantedList(MostWantedList {
            date: "2026-12-14".into(),
            rows: vec![MostWantedRow {
                most_wanted_rank: 1,
                adif_number: 344,
            }],
        }),
    );
    let text = there_and_back(
        KeptPartKind::ContestFile,
        KeptPart::ContestFile(contest_table()),
    );
    for member in [
        r#""points_rule":"one_plus_per3000_km""#,
        r#""counted_modes":"ft8_ft4""#,
    ] {
        assert!(text.contains(member), "{member} in {text}");
    }
    there_and_back(
        KeptPartKind::CountryFile,
        KeptPart::CountryFile("Sicily: 15:\r\n    IT9;\r\n".into()),
    );
    there_and_back(
        KeptPartKind::AudioLastNames,
        KeptPart::AudioLastNames(vec![NamedAudioEndpoint {
            direction: AudioDirection::Output,
            id: "{0.0.0}".into(),
            name: "Speakers".into(),
        }]),
    );
}

#[test]
fn a_text_not_of_its_form_is_no_part() {
    let wanted = |text: &str| part_of(KeptPartKind::WantedList, text.as_bytes().to_vec());
    let entry = r#"{"pattern":"A","added_utc_ms":1}"#;
    assert!(wanted(&format!(
        r#"{{"wanted_list_revision":0,"wanted_list":[{entry}]}}"#
    ))
    .is_some());
    for text in [
        String::new(),
        "[]".into(),
        r#"{"wanted_list":[]}"#.into(),
        r#"{"wanted_list":[],"wanted_list_revision":0,"wanted_list":[]}"#.into(),
        r#"{"wanted_list":[],"wanted_list_revision":"0"}"#.into(),
        r#"{"wanted_list":[],"wanted_list_revision":0.5}"#.into(),
        r#"{"wanted_list":[],"wanted_list_revision":99999999999999999999}"#.into(),
        r#"{"wanted_list":null,"wanted_list_revision":0}"#.into(),
        r#"{"wanted_list":[{"pattern":"A"}],"wanted_list_revision":0}"#.into(),
        format!(r#"{{"wanted_list":[{entry}],"wanted_list_revision":0"#),
    ] {
        assert_eq!(wanted(&text), None, "{text}");
    }
    assert_eq!(part_of(KeptPartKind::WantedList, vec![0xff, 0xfe]), None);
    assert_eq!(part_of(KeptPartKind::CountryFile, vec![0xff, 0xfe]), None);
}

#[test]
fn a_setting_without_a_member_has_its_first_value_but_not_the_shack_id_or_the_revision() {
    let read =
        |text: &str| match part_of(KeptPartKind::ShackSettings, text.as_bytes().to_vec())?.value {
            KeptPart::ShackSettings(kept) => Some(*kept),
            _ => None,
        };
    let first = Store::first_shack_settings();
    let kept = read(
        r#"{"shack_id":"0abcdef","revision":4,"hold_tx":true,"display_settings":{"gain_db":70}}"#,
    )
    .unwrap();
    assert_eq!(
        kept,
        KeptShackSettings {
            shack_id: "0abcdef".into(),
            revision: 4,
            hold_tx: true,
            display_settings: DisplaySettings {
                gain_db: 70,
                ..first.display_settings
            },
            ..first
        }
    );
    for text in [
        r#"{"shack_id":"0abcdef"}"#,
        r#"{"revision":4}"#,
        r#"{"shack_id":"0abcdef","revision":4,"hold_tx":true,"hold_tx":true}"#,
        r#"{"shack_id":"0abcdef","revision":4,"hold_tx":1}"#,
        r#"{"shack_id":"0abcdef","revision":4,"display_settings":{},"display_settings":{}}"#,
        r#"{"shack_id":"0abcdef","revision":4,"kept_tx_levels":[{"band":"20m"}]}"#,
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn a_station_record_without_the_name_of_a_strategy_has_that_of_default() {
    for more in [
        "",
        r#","selected_contest":{"id":"ww_digi"},"contest_selected_at":"2026-12-15T00:00:00Z""#,
    ] {
        let text = format!(
            r#"{{"station_letter":"A","operating_mode":"ft8","special_activity":"none"{more}}}"#
        );
        let record = StationRecord::from_json(Json::parse(&text).unwrap()).unwrap();
        assert_eq!(
            record.selected_strategy_name,
            builtin_operating_strategies::DEFAULT_NAME
        );
    }
    let strange = r#"{"station_letter":"A","operating_mode":"ft8","selected_strategy_name":7,"special_activity":"none"}"#;
    assert_eq!(path_of::<StationRecord>(strange), "selected_strategy_name");
}

#[test]
fn the_whole_strategy_of_an_earlier_form_becomes_its_name() {
    let read = |form: i64, strategies: [&str; 2]| {
        let [a, b] = strategies
            .map(|more| format!(r#""operating_mode":"ft8","special_activity":"none"{more}"#));
        let text = format!(
            r#"{{"form_number":{form},"shack_id":"0abcdef","revision":4,"station_records":[{{"station_letter":"A",{a}}},{{"station_letter":"B",{b}}}]}}"#
        );
        let read = part_of(KeptPartKind::ShackSettings, text.into_bytes())?;
        let KeptPart::ShackSettings(kept) = read.value else {
            return None;
        };
        let records = kept.station_records.into_iter();
        Some(
            records
                .map(|r| r.selected_strategy_name)
                .collect::<Vec<_>>(),
        )
    };
    let default = builtin_operating_strategies::DEFAULT_NAME;
    let mine = r#","selected_strategy":{"name":"Mine","auto_keys":7},"selected_strategy_name":7"#;
    for form in FIRST_FORM_NUMBER..=LAST_FORM_OF_WHOLE_STRATEGIES {
        for (other, name) in [
            ("", default),
            (r#","selected_strategy":{}"#, default),
            (r#","selected_strategy_name":"Other""#, default),
            (r#","selected_strategy":{"name":""}"#, ""),
        ] {
            let names = Some(vec!["Mine".to_owned(), name.to_owned()]);
            assert_eq!(read(form, [mine, other]), names, "{form}: {other}");
        }
        for faulty in [
            r#","selected_strategy":7"#,
            r#","selected_strategy":null"#,
            r#","selected_strategy":{"name":7}"#,
            r#","selected_strategy":{"name":"Mine","a":1,"a":1}"#,
        ] {
            assert_eq!(read(form, [mine, faulty]), None, "{form}: {faulty}");
        }
    }
    let present = r#","selected_strategy":7,"selected_strategy_name":"Mine""#;
    assert_eq!(
        read(
            FORM_NUMBER,
            [present, r#","selected_strategy":{"name":"Mine"}"#]
        ),
        Some(vec!["Mine".to_owned(), default.to_owned()])
    );
}

/// A member added to every object of every part, and to the small file, changes nothing that is
/// read; one name twice in it is still refused.
#[test]
fn a_member_the_form_does_not_name_is_passed_over_in_every_object() {
    fn add(json: &mut Json, member: &Json) {
        match json {
            Json::Array(items) => items.iter_mut().for_each(|item| add(item, member)),
            Json::Object(members) => {
                members.iter_mut().for_each(|(_, value)| add(value, member));
                members.insert(0, ("more".into(), member.clone()));
            }
            _ => {}
        }
    }
    let with = |text: &str, member: &str| {
        let mut json = json::parse(text).unwrap();
        add(&mut json, &json::parse(member).unwrap());
        json.text().into_bytes()
    };
    let (known, twice) = (r#"{"a":[null]}"#, r#"{"a":1,"a":1}"#);
    for (kind, part) in [
        (
            KeptPartKind::ShackSettings,
            KeptPart::ShackSettings(Box::new(full_shack_settings())),
        ),
        (
            KeptPartKind::OperatingStrategies,
            KeptPart::OperatingStrategies {
                strategies: builtin_operating_strategies(),
                strategies_revision: 7,
            },
        ),
        (
            KeptPartKind::WantedList,
            KeptPart::WantedList {
                wanted_list: vec![WantedEntry {
                    pattern: "A".into(),
                    added_utc_ms: 1,
                }],
                wanted_list_revision: 2,
            },
        ),
        (
            KeptPartKind::MostWantedList,
            KeptPart::MostWantedList(MostWantedList {
                date: "2026-12-14".into(),
                rows: vec![MostWantedRow {
                    most_wanted_rank: 1,
                    adif_number: 344,
                }],
            }),
        ),
        (
            KeptPartKind::ContestFile,
            KeptPart::ContestFile(contest_table()),
        ),
        (
            KeptPartKind::AudioLastNames,
            KeptPart::AudioLastNames(vec![NamedAudioEndpoint {
                direction: AudioDirection::Output,
                id: "a".into(),
                name: "Speakers".into(),
            }]),
        ),
    ] {
        let text = text_of(&part);
        assert_eq!(part_of(kind, with(&text, twice)), None, "{kind:?}");
        assert_eq!(present(kind, with(&text, known)), Some(part));
    }
    let small = directory_text("D:/shack");
    assert_eq!(directory_of(with(&small, known)).unwrap().value, "D:/shack");
    assert_eq!(directory_of(with(&small, twice)), None);
}

#[track_caller]
fn path_of<T: FromJson + std::fmt::Debug>(text: &str) -> String {
    T::from_json(Json::parse(text).unwrap()).unwrap_err().path
}

#[test]
fn a_faulty_field_is_named_by_its_path() {
    let frequency = r#"{"operating_mode":"ft8","band":"20m","dial_frequency":14074000}"#;
    let list = |second: &str| format!("[{frequency},{second}]");
    for (second, path) in [
        ("7", "[2]"),
        (
            r#"{"operating_mode":"ft8","band":"20m"}"#,
            "[2].dial_frequency",
        ),
        (
            r#"{"operating_mode":"cw","band":"20m","dial_frequency":1}"#,
            "[2].operating_mode",
        ),
        (
            r#"{"operating_mode":"ft8","band":null,"dial_frequency":1.0}"#,
            "[2].band",
        ),
        (
            r#"{"operating_mode":"ft8","band":"20m","dial_frequency":1.0}"#,
            "[2].dial_frequency",
        ),
        (
            r#"{"operating_mode":"ft8","band":"20m","dial_frequency":1,"more":[{"a":1,"a":2}]}"#,
            "[2].more[1].a",
        ),
    ] {
        assert_eq!(path_of::<Vec<WorkingFrequency>>(&list(second)), path);
    }
    assert_eq!(path_of::<bool>("1"), "");
    assert_eq!(path_of::<Vec<Vec<i64>>>("[[1],[2,true]]"), "[2][2]");
    assert_eq!(path_of::<DisplaySettings>(r#"{"theme":"pink"}"#), "theme");
    assert_eq!(
        path_of::<Vec<MostWantedRow>>(r#"[{"most_wanted_rank":"1","adif_number":"01"}]"#),
        "[1].adif_number"
    );

    let kept = full_shack_settings().to_json().text();
    for (written, faulty, path) in [
        (
            r#""leave_mode":"#,
            r#""leave_mode":0,"was":"#,
            "contest_keys[1].keys.auto_keys.leave_mode",
        ),
        (
            r#""drive_db":-12"#,
            r#""drive_db":"-12""#,
            "kept_audio_drives[1].drive_db",
        ),
        (r#""shack_id":"#, r#""other_id":"#, "shack_id"),
        (r#""revision":"#, r#""other":"#, "revision"),
        (
            r#""cq_words":["POTA""#,
            r#""cq_words":["POTA",1"#,
            "cq_words[2]",
        ),
    ] {
        assert!(kept.contains(written), "{written}");
        let text = kept.replacen(written, faulty, 1);
        assert_eq!(path_of::<KeptShackSettings>(&text), path);
    }
}

#[test]
fn a_path_goes_on_from_what_holds_the_value_read() {
    let faulty = || FaultyField {
        path: "band".into(),
    };
    assert_eq!(faulty().in_member("frequency").path, "frequency.band");
    assert_eq!(
        faulty().in_list(1).in_member("changes").path,
        "changes[2].band"
    );
    assert_eq!(FaultyField::default().in_member("key").path, "key");
}

#[test]
fn the_numbers_of_a_most_wanted_list_are_text() {
    let read = |rank: &str| {
        let text = format!(
            r#"{{"date":"2026-12-14","rows":[{{"most_wanted_rank":{rank},"adif_number":"344"}}]}}"#
        );
        part_of(KeptPartKind::MostWantedList, text.into_bytes())
    };
    assert!(read("\"1\"").is_some());
    for rank in ["1", "\"01\"", "\"+1\"", "\"1.0\"", "\"\""] {
        assert_eq!(read(rank), None, "{rank}");
    }
}

/// The text cut short, or with one byte changed, at places spread over it.
#[test]
fn a_damaged_text_never_stops_the_reader() {
    let text = text_of(&KeptPart::ShackSettings(Box::new(full_shack_settings()))).into_bytes();
    for at in (0..text.len()).step_by(61) {
        assert_eq!(
            part_of(KeptPartKind::ShackSettings, text[..at].to_vec()),
            None
        );
        let mut changed = text.clone();
        changed[at] ^= 0x15;
        let _ = part_of(KeptPartKind::ShackSettings, changed);
    }
}

#[test]
fn a_name_in_snake_case_begins_a_word_as_the_sysml_names_do() {
    for (name, snake) in [
        ("Ft8", "ft8"),
        ("NotWorkedBeforeCQZone", "not_worked_before_cq_zone"),
        (
            "NotWorkedBeforeDXCCEntityBand",
            "not_worked_before_dxcc_entity_band",
        ),
        ("OnePlusPer500KmUp", "one_plus_per500_km_up"),
        ("DigitalNoRtty", "digital_no_rtty"),
    ] {
        assert_eq!(snake_case(name), snake);
    }
}

#[test]
fn a_form_number_is_an_integer_from_1_to_the_present_one() {
    let read = |number: &str| {
        let text = format!(r#"{{{number}"wanted_list":[],"wanted_list_revision":3}}"#);
        part_of(KeptPartKind::WantedList, text.into_bytes()).map(|read| read.earlier_form)
    };
    let written = |number: &str| read(&format!(r#""form_number":{number},"#));
    assert_eq!(read(""), Some(Some(FIRST_FORM_NUMBER)));
    assert_eq!(written("1"), Some(Some(1)));
    assert_eq!(written("2"), Some(Some(2)));
    assert_eq!(written("3"), Some(Some(3)));
    assert_eq!(written("4"), Some(Some(4)));
    assert_eq!(written("5"), Some(Some(5)));
    assert_eq!(written(&FORM_NUMBER.to_string()), Some(None));
    let newer = (FORM_NUMBER + 1).to_string();
    for number in [
        &newer,
        "0",
        "-1",
        "1.5",
        "3.0",
        "\"3\"",
        "null",
        "99999999999999999999",
    ] {
        assert_eq!(written(number), None, "{number}");
    }
}

#[test]
fn the_one_location_of_an_earlier_form_becomes_that_of_the_callsign_kept() {
    let read = |number: &str, more: &str| {
        let text = format!(r#"{{{number}"shack_id":"0abcdef","revision":4{more}}}"#);
        let read = part_of(KeptPartKind::ShackSettings, text.into_bytes())?;
        let KeptPart::ShackSettings(kept) = read.value else {
            return None;
        };
        let locations = kept.lotw_station_locations.into_iter();
        Some(locations.map(|l| (l.callsign, l.name)).collect::<Vec<_>>())
    };
    let home = r#","lotw_station_location":"Home""#;
    let callsign = r#","callsign":"W1AW""#;
    let empty = "\"\"";
    let one = Some(vec![("W1AW".to_owned(), "Home".to_owned())]);
    for number in ["", r#""form_number":1,"#, r#""form_number":2,"#] {
        assert_eq!(read(number, &format!("{callsign}{home}")), one, "{number}");
        for more in [
            home.to_owned(),
            callsign.to_owned(),
            format!(r#"{home},"callsign":{empty}"#),
            format!(r#"{callsign},"lotw_station_location":{empty}"#),
        ] {
            assert_eq!(read(number, &more), Some(Vec::new()), "{more}");
        }
        let faulty = format!(r#"{callsign},"lotw_station_location":7"#);
        assert_eq!(read(number, &faulty), None);
    }
    // The later forms have no such member, and pass it over.
    for number in [
        r#""form_number":3,"#,
        r#""form_number":4,"#,
        r#""form_number":5,"#,
        r#""form_number":6,"#,
    ] {
        let later = read(number, &format!("{callsign}{home}"));
        assert_eq!(later, Some(Vec::new()), "{number}");
    }
}

#[test]
fn a_file_of_the_last_audio_endpoints_with_two_of_one_direction_cannot_be_used() {
    let names = ["a", "b"].map(|id| NamedAudioEndpoint {
        direction: AudioDirection::Input,
        id: id.into(),
        name: "Line".into(),
    });
    let text = text_of(&KeptPart::AudioLastNames(names.to_vec()));
    assert_eq!(part_of(KeptPartKind::AudioLastNames, text.into()), None);
}

use super::*;
use crate::contest::contest_table;
use crate::strategy::builtin_operating_strategies;
use crate::values::OperatingMode;

#[test]
fn callsigns_and_locators_follow_their_forms() {
    for ok in ["", "HB9BLA", "W1AW/P", "9A1A"] {
        assert!(callsign_ok(ok), "{ok}");
    }
    for bad in ["HB", "HBBLA", "123", "hb9bla", "HB9BLA12345678", "HB9-BLA"] {
        assert!(!callsign_ok(bad), "{bad}");
    }
    for ok in [
        "",
        "JN47",
        "JN47AA",
        "JN47ax00".to_ascii_uppercase().as_str(),
        "RR99XX99",
    ] {
        assert!(grid_ok(ok), "{ok}");
    }
    for bad in ["JN4", "SN47", "JN47YA", "jn47", "JN47AA0", "JN47AAA0"] {
        assert!(!grid_ok(bad), "{bad}");
    }
    assert!(operator_callsign_ok("HB9BLA/QRP12"));
    assert!(!operator_callsign_ok("ABC"));
    assert!(qso_comment_ok("Nice QSO"));
    assert!(!qso_comment_ok(""));
    assert!(!qso_comment_ok("a <b>"));
    assert!(!qso_comment_ok(&"x".repeat(1025)));
}

#[test]
fn hosts_ports_and_urls_follow_their_forms() {
    for ok in [
        "broker.example.org",
        "10.0.0.1:1883",
        "[::1]",
        "[fe80::1]:65535",
        "host:1",
    ] {
        assert!(host_port_ok(ok), "{ok}");
    }
    for bad in ["", "host:0", "host:65536", "host:", "[::1", "[zz]", "a_b"] {
        assert!(!host_port_ok(bad), "{bad}");
    }
    assert!(web_bind_ok("127.0.0.1:8080"));
    assert!(web_bind_ok("[::]:80"));
    assert!(!web_bind_ok("localhost:8080"));
    assert!(!web_bind_ok("127.0.0.1"));
    assert!(web_origin_ok("https://shack.example:8443"));
    assert!(!web_origin_ok("https://shack.example/path"));
    assert!(url_ok("https://www.9dx.cc"));
    assert!(url_ok("http://10.0.0.1:8000/verify?x=1"));
    assert!(!url_ok("ftp://www.9dx.cc"));
    assert!(!url_ok("https://"));
}

#[test]
fn dates_and_moments_follow_their_forms() {
    assert!(date_ok("2024-02-29"));
    assert!(!date_ok("2023-02-29"));
    assert!(!date_ok("1929-12-31"));
    assert!(date_like("1900-01-01"));
    assert!(!date_like("2024-1-01"));
    assert!(moment_ok("2026-06-27T18:00:00Z"));
    assert!(!moment_ok("2026-06-27T24:00:00Z"));
}

#[test]
fn display_values_have_their_ranges_and_the_speed_its_step() {
    let mut d = crate::defaults::display_settings();
    assert_eq!(display_settings(&d, "displaySettings"), Ok(()));
    d.speed = 1.25;
    assert_eq!(
        display_settings(&d, "displaySettings"),
        Err("displaySettings.speed".into())
    );
    d.speed = 8.0;
    d.gain_db = 81;
    assert_eq!(
        display_settings(&d, "displaySettings"),
        Err("displaySettings.gainDb".into())
    );
}

#[test]
fn list_paths_count_members_from_one() {
    let mut targets = crate::defaults::udp_targets();
    targets.push(targets[0].clone());
    targets[1].address = "bad address".into();
    assert_eq!(
        udp_targets(&targets, "udpTargets"),
        Err("udpTargets[2].address".into())
    );
    let level = |power_pct| BandLevel {
        band: "20m".into(),
        drive_db: -3,
        power_pct,
    };
    let levels = [level(None), level(None)];
    assert_eq!(
        band_levels(&levels, "keptTxLevels", true),
        Err("keptTxLevels[2].band".into())
    );
    let levels = [level(None), level(Some(50)), level(Some(100))];
    assert_eq!(band_levels(&levels, "keptTxLevels", true), Ok(()));
    assert_eq!(
        band_levels(&levels, "keptTuneLevels", false),
        Err("keptTuneLevels[2].powerPct".into())
    );
    assert_eq!(
        band_levels(&[level(Some(0))], "keptTxLevels", true),
        Err("keptTxLevels[1].powerPct".into())
    );
}

#[test]
fn the_shipped_strategies_and_contests_hold_their_rules() {
    for strategy in builtin_operating_strategies() {
        assert_eq!(
            operating_strategy(&strategy, "", strategy_name_ok),
            Ok(()),
            "{}",
            strategy.name
        );
    }
    assert_eq!(contest_file(&contest_table(), "contests"), Ok(()));
}

#[test]
fn strategy_keys_are_checked_in_the_order_of_their_values() {
    let mut s = builtin_operating_strategies().remove(0);
    s.ranking_keys.minimum_snr_db = Some(50);
    s.auto_keys.cq_calls = 0;
    assert_eq!(
        operating_strategy(&s, "", strategy_name_ok),
        Err("rankingKeys.minimumSnrDb".into())
    );
    s.ranking_keys.minimum_snr_db = None;
    assert_eq!(
        operating_strategy(&s, "", strategy_name_ok),
        Err("autoKeys.cqCalls".into())
    );
    s.auto_keys.cq_calls = 6;
    s.ranking_keys.order = vec![crate::strategy::QSOValueCriterion::Snr; 2];
    assert_eq!(
        operating_strategy(&s, "", strategy_name_ok),
        Err("rankingKeys.order[2]".into())
    );
    s.name = " Default".into();
    assert_eq!(
        operating_strategy(&s, "", strategy_name_ok),
        Err("name".into())
    );
}

#[test]
fn a_contest_file_refuses_a_repeated_id_or_name() {
    let mut file = contest_table();
    file[2].id = file[0].id.clone();
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[3].id".into())
    );
    let mut file = contest_table();
    file[2].name = file[0].name.to_uppercase();
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[3].name".into())
    );
    file[2].bands = vec!["11m".into()];
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[3].name".into()),
        "the name stands before the bands"
    );
    let mut file = contest_table();
    file[0].name = "default".into();
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].name".into())
    );
    let mut file = contest_table();
    file[1].ranking_keys.minimum_snr_db = Some(0);
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[2].rankingKeys.minimumSnrDb".into())
    );
    assert_eq!(contest_file(&[], "contests"), Err("contests".into()));
}

#[test]
fn an_adif_contest_id_is_a_value_of_adif_3_1_6() {
    assert_eq!(ADIF_CONTEST_IDS.lines().count(), 252);
    for ok in [
        "070-160M-SPRINT",
        "WW-DIGI",
        "ww-digi",
        "EU Sprint",
        "EU SPRINT",
        "RSGB-21/28-CW",
        "YUDXC",
    ] {
        assert!(is_adif_contest_id(ok), "{ok}");
    }
    for bad in ["", "WW-DIG", "EA-RTTY", "RAC", " WW-DIGI", "WW-DIGI\n"] {
        assert!(!is_adif_contest_id(bad), "{bad:?}");
    }
    let mut file = contest_table();
    file[1].adif_contest_id = Some("NOT-ADIF".into());
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[2].adifContestId".into())
    );
    file[1].adif_contest_id = Some("ww-Digi".into());
    assert_eq!(contest_file(&file, "contests"), Ok(()));
    file[1].adif_contest_id = None;
    assert_eq!(contest_file(&file, "contests"), Ok(()));
}

#[test]
fn a_contests_cq_words_and_bands_are_each_once_within_their_limits() {
    let mut file = contest_table();
    file[0].cq_words = vec!["FD".into(), "fd".into()];
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].cqWords[2]".into())
    );
    file[0].cq_words = vec!["FD".into(), "FD".into()];
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].cqWords[2]".into())
    );
    file[0].cq_words = (0..=strategy_limits::CQ_DIRECTIVES_MAX)
        .map(|i| format!("W{i}"))
        .collect();
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].cqWords".into())
    );
    let mut file = contest_table();
    file[0].bands = vec!["20m".into(), "40m".into(), "20m".into()];
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].bands[3]".into())
    );
    file[0].bands = vec!["20m".into(); strategy_limits::BANDS_MAX + 1];
    assert_eq!(
        contest_file(&file, "contests"),
        Err("contests[1].bands".into())
    );
    let mut file = contest_table();
    file[0].automation_text = String::new();
    file[0].notes = vec![String::new(), "<any> text\n".into()];
    assert_eq!(contest_file(&file, "contests"), Ok(()));
}

#[test]
fn the_shacks_cq_words_are_at_most_cq_directives_max() {
    let words: Vec<String> = (0..strategy_limits::CQ_DIRECTIVES_MAX)
        .map(|i| format!("W{i}"))
        .collect();
    assert_eq!(cq_words(&words, "cqWords"), Ok(()));
    let mut more = words;
    more.push("POTA".into());
    assert_eq!(cq_words(&more, "cqWords"), Err("cqWords".into()));
}

#[test]
fn worked_since_dates_stand_with_from_to_only() {
    let mut s = builtin_operating_strategies().remove(0);
    let at = |s: &OperatingStrategy| operating_strategy(s, "", strategy_name_ok);
    let since = s.ranking_keys.worked_since.clone().unwrap();
    assert_ne!(since.kind, WindowKind::FromTo);
    s.ranking_keys.worked_since = Some(WorkedSince {
        first_date: Some("2024-01-01".into()),
        ..since.clone()
    });
    assert_eq!(at(&s), Err("rankingKeys.workedSince.firstDate".into()));
    s.ranking_keys.worked_since = Some(WorkedSince {
        last_date: Some("2024-01-01".into()),
        ..since.clone()
    });
    assert_eq!(at(&s), Err("rankingKeys.workedSince.lastDate".into()));
    let from_to = WorkedSince {
        kind: WindowKind::FromTo,
        first_date: Some("2024-01-01".into()),
        last_date: Some("2024-12-31".into()),
    };
    s.ranking_keys.worked_since = Some(from_to.clone());
    assert_eq!(at(&s), Ok(()));
    s.ranking_keys.worked_since = Some(WorkedSince {
        last_date: None,
        ..from_to.clone()
    });
    assert_eq!(at(&s), Err("rankingKeys.workedSince.lastDate".into()));
    s.ranking_keys.worked_since = Some(WorkedSince {
        first_date: None,
        ..from_to
    });
    assert_eq!(at(&s), Err("rankingKeys.workedSince.firstDate".into()));
}

#[test]
fn region_continents_stand_with_a_selected_region_only() {
    use crate::values::Continent;
    let mut s = builtin_operating_strategies().remove(0);
    let at = |s: &OperatingStrategy| operating_strategy(s, "", strategy_name_ok);
    assert_ne!(s.ranking_keys.region, Some(RegionKind::Selected));
    s.ranking_keys.region_continents = vec![Continent::Eu];
    assert_eq!(at(&s), Err("rankingKeys.regionContinents".into()));
    s.ranking_keys.region = Some(RegionKind::Selected);
    assert_eq!(at(&s), Ok(()));
    s.ranking_keys.region_continents = vec![];
    assert_eq!(at(&s), Err("rankingKeys.regionContinents".into()));
    for n in [2, 8] {
        s.ranking_keys.region_continents = vec![Continent::Eu; n];
        assert_eq!(at(&s), Err("rankingKeys.regionContinents[2]".into()), "{n}");
    }
}

#[test]
fn ranking_keys_name_a_band_and_a_repeated_thing_by_their_place() {
    use crate::strategy::WorkedBeforeThing;
    let mut s = builtin_operating_strategies().remove(0);
    let at = |s: &OperatingStrategy| operating_strategy(s, "", strategy_name_ok);
    let bands = |names: &[&str]| {
        Some(OperatingStrategyBands {
            bands: names.iter().map(|&b| b.into()).collect(),
        })
    };
    s.ranking_keys.worked_before_thing = vec![WorkedBeforeThing::Dxcc; 8];
    assert_eq!(at(&s), Err("rankingKeys.workedBeforeThing[2]".into()));
    for (names, field) in [
        (&["20m", "20m"][..], "rankingKeys.bands.bands[2]"),
        (&["11m"][..], "rankingKeys.bands.bands[1]"),
        (&[][..], "rankingKeys.bands.bands"),
        (
            &["20m"; strategy_limits::BANDS_MAX + 1][..],
            "rankingKeys.bands.bands",
        ),
    ] {
        s.ranking_keys.bands = bands(names);
        assert_eq!(at(&s), Err(field.into()), "{names:?}");
    }
}

#[test]
fn a_udp_targets_messages_are_each_once() {
    let mut targets = crate::defaults::udp_targets();
    let first = targets[0].messages[0];
    targets[0].messages.push(first);
    let n = targets[0].messages.len();
    assert_eq!(
        udp_targets(&targets, "udpTargets"),
        Err(format!("udpTargets[1].messages[{n}]"))
    );
}

#[test]
fn station_ui_places_name_the_letter_of_the_first_member_outside() {
    let place = |letter: &str| StationUIPlace {
        station_letter: letter.into(),
        detached: false,
        window_place: None,
    };
    let places: Vec<StationUIPlace> = ["A", "B", "C", "D", "E", "F"].map(place).to_vec();
    assert_eq!(station_ui_places(&places, "stationUIPlaces"), Ok(()));
    let mut seven = places.clone();
    seven.push(place("A"));
    assert_eq!(
        station_ui_places(&seven, "stationUIPlaces"),
        Err("stationUIPlaces[7].stationLetter".into())
    );
    let twice = vec![place("B"), place("G"), place("B")];
    assert_eq!(
        station_ui_places(&twice, "stationUIPlaces"),
        Err("stationUIPlaces[2].stationLetter".into())
    );
    let detached = StationUIPlace {
        detached: true,
        window_place: Some(String::new()),
        ..place("A")
    };
    assert_eq!(station_ui_places(&[detached], "stationUIPlaces"), Ok(()));
}

#[test]
fn a_settings_directory_is_an_absolute_path() {
    for ok in ["D:/shack", "C:\\Users\\shack", "\\\\server\\share\\shack"] {
        assert!(settings_directory_ok(ok), "{ok}");
    }
    for bad in ["", "shack", "./shack", "..\\shack", "D:shack"] {
        assert!(!settings_directory_ok(bad), "{bad}");
    }
}

#[test]
fn working_frequencies_lie_within_their_band() {
    let row = WorkingFrequency {
        operating_mode: OperatingMode::Ft8,
        band: "20m".into(),
        dial_frequency_hz: 14_074_000,
    };
    assert_eq!(working_frequency(&row, ""), Ok(()));
    assert_eq!(frequency_key(&row), "FT8 20m 14074000");
    let off = WorkingFrequency {
        dial_frequency_hz: 7_074_000,
        ..row.clone()
    };
    assert_eq!(working_frequency(&off, ""), Err("dialFrequency".into()));
    let unknown = WorkingFrequency {
        band: "11m".into(),
        ..row
    };
    assert_eq!(working_frequency(&unknown, ""), Err("band".into()));
}

#[test]
fn a_station_record_holds_its_letter_and_its_strategy() {
    let mut record = StationRecord {
        station_letter: "B".into(),
        band: Some("20m".into()),
        operating_mode: OperatingMode::Ft8,
        selected_strategy: builtin_operating_strategies().remove(0),
        special_activity: crate::neighbours::Activity::None,
        qso_exchange: None,
        rx_offset_hz: Some(1500),
        tx_offset_hz: None,
        tx_power: None,
        propagation_mode: None,
    };
    assert_eq!(station_record(&record, "", Some("B")), Ok(()));
    assert_eq!(
        station_record(&record, "", Some("A")),
        Err("stationLetter".into())
    );
    record.selected_strategy.auto_keys.cq_calls = 0;
    assert_eq!(
        station_record(&record, "", Some("B")),
        Err("selectedStrategy.autoKeys.cqCalls".into())
    );
}

#[test]
fn wanted_patterns_and_cq_words_follow_their_forms() {
    assert!(wanted_pattern_ok("3Y0*"));
    assert!(wanted_pattern_ok("P5?ABC"));
    assert!(!wanted_pattern_ok("123"));
    assert!(!wanted_pattern_ok("ABCDEFGHIJKLMN"));
    assert!(cq_word_ok("POTA"));
    assert!(!cq_word_ok("pota"));
    assert!(!cq_word_ok("TOOLONGXX"));
    assert_eq!(
        cq_words(&["DX".into(), "DX".into()], "cqWords"),
        Err("cqWords[2]".into())
    );
}

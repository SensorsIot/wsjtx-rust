//! The period order, decisions and display facts through the ports of Ranking.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::{
    DecodedMessage, MessageFamily, PayloadFields, RTTYRoundupFields,
};
use wsjt_rust_ranking::qso::{Activity, LeaveReason, Leaving, QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::settings::{
    Continent, CountryFile, DXCCEntity, DXCCEntityEntry, DXCCEntityEntryKind, DuplicateQSORule,
    HighlightClass, HighlightEntry, MostWantedList, MostWantedRow, OperatingMode,
    QSOValueCriterion as Key, RegionKind, WantedEntry, WindowKind, WorkedBeforeBasis,
    WorkedBeforeScope, WorkedBeforeThing,
};
use wsjt_rust_ranking::shack_log::StationLoggedLast;
use wsjt_rust_ranking::{
    ClearIgnoreList, ClearOperatorAlerts, ContestTally, IgnoreCommand, RankedList, RankedMessage,
    RankingRefusalReason, RankingResultKind as Kind, SettingsAttribute, StationAttribute, WhyText,
};

fn order(list: &RankedList) -> Vec<&str> {
    list.ranked_messages
        .iter()
        .map(|r| r.decoded_message.content.as_str())
        .collect()
}

fn report(from: &str) -> DecodedMessage {
    std_fields(call(SHACK_CALL), call(from), exch_report(-10))
}

/// This station calls the shack with its grid locator.
fn calls(from: &str, grid: &str) -> DecodedMessage {
    std_fields(call(SHACK_CALL), call(from), exch_grid(grid))
}

fn wanted(pattern: &str) -> WantedEntry {
    WantedEntry {
        pattern: pattern.into(),
        added_utc_ms: T0,
    }
}

fn ignore(entry: &str) -> IgnoreCommand {
    IgnoreCommand {
        ignore_entry: entry.into(),
        ignore: true,
    }
}

// Who called and has no answer must stand before a wanted CQ, also when he called a period ago or is
// weaker than the strategy allows a CQ to be; else he is forgotten. Of several the wanted one comes
// first, whom the operator waits for, and then the strategy decides as among all others.
// Proves: TC-097-031
#[test]
fn caller_wanted_and_candidates_share_one_order() {
    const MINIMUM_SNR_DB: i32 = -20;

    let mut setup = Setup::default();
    setup.keys.order = vec![Key::Distance];
    setup.keys.minimum_snr_db = Some(MINIMUM_SNR_DB);
    setup.keys.worked_before_thing = vec![
        WorkedBeforeThing::GridKey,
        WorkedBeforeThing::CallsignKey,
        WorkedBeforeThing::Dxcc,
    ];
    setup.keys.worked_before_scope = Some(WorkedBeforeScope::BandOperatingMode);
    let mut b = Bench::start(setup);
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted = vec![wanted("K*"), wanted("K1ABC"), wanted("DL1XYZ")]
    });
    b.period(vec![calls("JA1XYZ", "PM95").snr(MINIMUM_SNR_DB - 1)]);
    let list = b.period(vec![
        free_text("HB9BLA 73"),
        cq("F1ABC", Some("JN18")).snr(6),
        cq("DL1ABC", Some("JO62")).snr(2),
        cq("PY1ABC", Some("GG66")).snr(-15),
        cq("K1ABC", None).snr(-19),
        calls("VE1XYZ", "FN84").snr(5),
        calls("DL1XYZ", "JO51").snr(MINIMUM_SNR_DB - 2),
        cq(SHACK_CALL, None).snr(12),
    ]);
    assert_eq!(
        order(&list),
        [
            "HB9BLA DL1XYZ JO51",
            "HB9BLA JA1XYZ PM95",
            "HB9BLA VE1XYZ FN84",
            "CQ K1ABC",
            "CQ PY1ABC GG66",
            "CQ DL1ABC JO62",
            "CQ F1ABC JN18",
            "CQ HB9BLA",
            "HB9BLA 73"
        ],
        "the wanted caller, though he is the nearest and weakest, then the farther one, though he \
         called a period before and is the weaker one"
    );
    let rows = &list.ranked_messages;
    assert_eq!(
        rows.iter().map(|r| r.rank).collect::<Vec<_>>(),
        [
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            None,
            None
        ]
    );
    for caller in &rows[..3] {
        assert_eq!(caller.result_kind, Some(Kind::CallsOwnCallsign));
        assert_eq!(caller.why.as_deref(), Some("calls my call"));
    }
    assert_eq!(rows[1].decoded_message.period_start_ms, T0);
    assert_eq!(rows[3].result_kind, Some(Kind::Wanted));
    assert_eq!(rows[3].why.as_deref(), Some("wanted (K1ABC)"));
    assert_eq!(
        rows[4].why.as_deref(),
        Some("new DXCC, call, grid on 20m FT8")
    );
    assert_eq!(rows[7].why.as_deref(), Some("my own message"));
    assert_eq!(rows[8].why.as_deref(), Some("names no other station"));
}

// The operator's first criterion must decide even when a stronger station was decoded earlier, alike
// among the stations that call the shack and among the others; else his strategy counts for nothing
// as soon as several call.
// Proves: TC-097-031
#[test]
fn strategy_keys_break_ties_in_the_chosen_sequence() {
    let mut setup = Setup::default();
    setup.keys.order = vec![Key::HearsUs, Key::MostWanted, Key::SnrBucket, Key::Distance];
    let mut b = Bench::start(setup);
    b.settings(SettingsAttribute::MostWantedListInUse, |s| {
        s.most_wanted = Some(MostWantedList {
            date: T0_DATE.into(),
            rows: vec![
                MostWantedRow {
                    most_wanted_rank: 8,
                    adif_number: 339,
                },
                MostWantedRow {
                    most_wanted_rank: 2,
                    adif_number: 291,
                },
            ],
        })
    });
    b.band_picture.borrow_mut().heard = vec!["DL1AAA".into()];
    let signals = || {
        vec![
            cq("DL1AAA", None).snr(-11),
            cq("JA1ABC", None).snr(10),
            cq("K1ABC", None).snr(-20),
            cq("DL2AAA", Some("JO51")).snr(0),
            cq("PY1ABC", Some("GG66")).snr(-10),
            cq("F1ABC", None).snr(1),
        ]
    };
    let first = b.period(signals());
    assert_eq!(
        order(&first),
        [
            "CQ K1ABC",
            "CQ JA1ABC",
            "CQ F1ABC",
            "CQ PY1ABC GG66",
            "CQ DL2AAA JO51",
            "CQ DL1AAA"
        ]
    );
    assert_eq!(
        first.ranked_messages[0].why.as_deref(),
        Some(format!("new call on 20m · Most Wanted #{}", 2).as_str())
    );
    b.band_picture.borrow_mut().spots = true;
    let next = b.period(signals());
    assert_eq!(
        order(&next),
        [
            "CQ DL1AAA",
            "CQ K1ABC",
            "CQ JA1ABC",
            "CQ F1ABC",
            "CQ PY1ABC GG66",
            "CQ DL2AAA JO51"
        ]
    );

    let mut setup = Setup::default();
    setup.keys.order = vec![Key::Distance];
    let mut b = Bench::start(setup);
    let list = b.period(vec![
        cq("DL2AAA", Some("JO51")).snr(10),
        calls("K1XYZ", "FN42").snr(-13),
        calls("DL1XYZ", "JO51").snr(5),
        calls("DL2XYZ", "JO51").snr(9),
        calls("JA1XYZ", "PM95").snr(-13),
        cq("PY1ABC", Some("GG66")).snr(-20),
    ]);
    assert_eq!(
        order(&list),
        [
            "HB9BLA JA1XYZ PM95",
            "HB9BLA K1XYZ FN42",
            "HB9BLA DL1XYZ JO51",
            "HB9BLA DL2XYZ JO51",
            "CQ PY1ABC GG66",
            "CQ DL2AAA JO51"
        ],
        "the callers by distance, at the same distance the one decoded first though he is weaker, \
         then the others by distance"
    );
}

// A real CQ must stay ahead of an eligible signoff when the operator gives CQs priority.
// Proves: TC-097-031
#[test]
fn cq_precedes_signoffs_and_rrr_needs_wanted_priority() {
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    setup.keys.order = vec![Key::Cq, Key::Snr];
    let mut b = Bench::start(setup);
    let messages = || {
        vec![
            std_fields(call("W1AW"), call("K1ABC"), exch_roger("RR73")).snr(4),
            std_fields(call("W1AW"), call("K2ABC"), exch_roger("73")).snr(5),
            std_fields(call("W1AW"), call("K3ABC"), exch_roger("RRR")),
            cq("DL1ABC", None).snr(-21),
        ]
    };
    let first = b.period(messages());
    assert_eq!(
        order(&first),
        [
            "CQ DL1ABC",
            "W1AW K2ABC 73",
            "W1AW K1ABC RR73",
            "W1AW K3ABC RRR"
        ]
    );
    assert_eq!(first.ranked_messages[2].rank, Some(2));
    assert_eq!(first.ranked_messages[3].why.as_deref(), Some("not a CQ"));
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("K3*"))
    });
    let next = b.period(messages());
    assert_eq!(next.ranked_messages[0].why.as_deref(), Some("wanted (K3*)"));
}

// An ignored station must never displace a usable CQ or ring, even when wanted and calling us.
// Proves: TC-042-009
#[test]
fn ignored_calls_and_directed_cqs_stay_out_under_both_selections() {
    for selection in [None, Some(contest(&["20m"]))] {
        let mut b = Bench::start(Setup {
            contest: selection,
            ..Setup::default()
        });
        b.settings(SettingsAttribute::WantedList, |s| {
            s.wanted.push(wanted("K*"))
        });
        for pattern in ["K?A*", "K*B*", "K1ABC"] {
            b.ranking.ignore_command(ignore(pattern)).unwrap();
        }
        b.station.borrow_mut().uncallable = Some("JA1XYZ".into());
        let list = b.period(vec![
            report("K1ABC"),
            std_fields(token("CQ AS"), call("K2ABC"), exch_blank()),
            report("JA1XYZ"),
            cq("DL1ABC", Some("JO51")),
        ]);
        assert_eq!(order(&list)[0], "CQ DL1ABC JO51");
        assert_eq!(list.ranked_messages[0].rank, Some(0));
        for r in &list.ranked_messages[1..] {
            let content = &r.decoded_message.content;
            assert_eq!((r.rank, r.result_kind), (None, None), "{content}");
            let is_cq = content.starts_with("CQ ");
            assert_eq!(r.grey, is_cq, "{content}: a CQ without a rank is grey");
        }
        assert_eq!(ranked(&list, "CQ AS K2ABC").highlight, None);
        assert_eq!(
            ranked(&list, "HB9BLA K1ABC -10").why.as_deref(),
            Some("K1ABC is ignored (ignore list)")
        );
        assert_eq!(
            ranked(&list, "CQ AS K2ABC").why.as_deref(),
            Some("K2ABC is ignored (ignore list: K*B*)")
        );
        assert_eq!(
            ranked(&list, "HB9BLA JA1XYZ -10").why.as_deref(),
            Some("cannot be called")
        );
        assert!(b
            .ranking
            .operator_alert_history()
            .iter()
            .all(|a| !a.callsign.starts_with('K')));
    }
}

/// The test CountryFile with the areas that count as one DXCCEntity, each under the name the program
/// shows: of Italy and Sicily "Italy", of the two parts of Turkey "AS Turkey" and "Turkey".
fn country_file_with_areas() -> CountryFile {
    let mut file = country_file();
    let entities = file.dxcc_entities.iter_mut();
    for entity in entities.chain(file.entries.iter_mut().map(|e| &mut e.dxcc_entity)) {
        if entity.name == "Sicily" {
            entity.shown_name = "Italy".into();
        }
    }
    for (name, shown_name, prefix) in [
        ("Asiatic Turkey", "AS Turkey", "TA"),
        ("European Turkey", "Turkey", "TA1"),
    ] {
        let turkey = DXCCEntity {
            name: name.into(),
            shown_name: shown_name.into(),
            primary_prefix: prefix.into(),
            dxcc_number: Some(390),
            ..entity("Italy")
        };
        file.dxcc_entities.push(turkey.clone());
        file.entries.push(entry(prefix, turkey));
    }
    file
}

fn bench_with_areas() -> Bench {
    Bench::start(Setup {
        country_file: country_file_with_areas(),
        ..Setup::default()
    })
}

/// Turkey has two names in Band Activity. Else the operator ignores Turkey, and Auto still works most
/// of its stations, or he cannot take it off by the name he sees.
// Proves: TC-042-009
#[test]
fn turkey_put_on_by_either_of_its_names_stands_once_and_ignores_both_parts_until_taken_off() {
    const NAMES: [&str; 2] = ["Turkey", "AS Turkey"];
    const STATIONS: [(&str, &str); 2] = [("CQ TA2ABC", "AS Turkey"), ("CQ TA1ABC", "Turkey")];
    for put_on in NAMES {
        for taken_off in NAMES {
            let run = format!("put on as {put_on}, taken off as {taken_off}");
            let mut b = bench_with_areas();
            let signals = || vec![cq("TA2ABC", None), cq("TA1ABC", None)];
            let other_name = NAMES.into_iter().find(|name| *name != put_on).unwrap();
            for name in [put_on, other_name] {
                b.ranking.ignore_command(ignore(name)).unwrap();
                assert_eq!(b.ranking.ignore_list(), ["Turkey"], "{run}: {name} added");
            }
            let list = b.period(signals());
            for (content, shown_name) in STATIONS {
                let row = ranked(&list, content);
                let country = row.dxcc_entity.as_ref().expect("its country");
                assert_eq!(country.shown_name, shown_name, "{run}");
                assert_eq!(country.ignore_entry, "Turkey", "{run}: {shown_name}");
                assert_eq!(row.rank, None, "{run}: {content} is ignored");
                let why = row.why.as_deref().unwrap_or_default();
                assert!(why.contains("Turkey"), "{run}: the reason: {why}");
            }

            let take_off = IgnoreCommand {
                ignore: false,
                ..ignore(taken_off)
            };
            b.ranking.ignore_command(take_off).unwrap();
            assert!(b.ranking.ignore_list().is_empty(), "{run}");
            let list = b.period(signals());
            for (content, _) in STATIONS {
                let rank = ranked(&list, content).rank;
                assert!(rank.is_some(), "{run}: {content} is ranked again");
            }
        }
    }
}

/// The field of the list gives capitals, and ITALY has the form of a callsign too. Else the entry
/// ignores nobody, or a station in Sicily, which counts as Italy, slips through.
// Proves: TC-042-009
#[test]
fn italy_in_small_letters_or_capitals_stands_once_and_ignores_sicily_too_beside_a_pattern() {
    for given in ["Italy", "italy", "ITALY"] {
        let mut b = bench_with_areas();
        for entry in ["K*B*", given, "iTALY"] {
            b.ranking.ignore_command(ignore(entry)).unwrap();
        }
        assert_eq!(b.ranking.ignore_list(), ["K*B*", "Italy"], "{given}");
        for no_entry in ["123", "Lake Italy"] {
            let refused = b.ranking.ignore_command(ignore(no_entry)).unwrap_err();
            let reason = refused.refusal_reason;
            assert_eq!(reason, RankingRefusalReason::InvalidEntry, "{no_entry}");
            assert_eq!(
                b.ranking.ignore_list(),
                ["K*B*", "Italy"],
                "{no_entry} is refused, and the list stays as it was"
            );
        }

        let list = b.period(vec![
            cq("I2ABC", None),
            cq("IT9ABC", None),
            cq("K2ABC", None),
            cq("DL1ABC", None),
        ]);
        for (content, by) in [
            ("CQ I2ABC", "Italy"),
            ("CQ IT9ABC", "Italy"),
            ("CQ K2ABC", "K*B*"),
        ] {
            let row = ranked(&list, content);
            assert_eq!(row.rank, None, "{given}: {content} is ignored");
            let why = row.why.as_deref().unwrap_or_default();
            assert!(why.contains(by), "{given}: the reason of {content}: {why}");
        }
        assert_eq!(ranked(&list, "CQ DL1ABC").rank, Some(0), "{given}");
    }
}

// A full list or a refused edit must leave the operator's exclusions intact on the next band, a country
// among them.
// Proves: TC-042-009
#[test]
fn ignore_list_refuses_changes_without_losing_an_entry() {
    use RankingRefusalReason::*;
    /// How many entries the operator can have, callsigns and countries together.
    const FULL: usize = 400;

    let mut b = Bench::new();
    b.ranking.ignore_command(ignore("Germany")).unwrap();
    for n in 0..FULL - 1 {
        b.ranking
            .ignore_command(ignore(&format!("K{n}ABC")))
            .unwrap();
    }
    assert_eq!(b.ranking.ignore_list().len(), FULL);
    // One that is on the full list already is no new one.
    for listed in ["Germany", "K0ABC"] {
        b.ranking.ignore_command(ignore(listed)).unwrap();
        assert_eq!(b.ranking.ignore_list().last().unwrap(), listed);
    }
    let before = b.ranking.ignore_list().to_vec();
    assert_eq!(before.len(), FULL);
    assert_eq!(
        b.ranking
            .ignore_command(ignore("123"))
            .unwrap_err()
            .refusal_reason,
        InvalidEntry
    );
    for new in ["K400ABC", "Italy"] {
        assert_eq!(
            b.ranking
                .ignore_command(ignore(new))
                .unwrap_err()
                .refusal_reason,
            IgnoreListFull,
            "{new}"
        );
    }
    b.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    b.station(StationAttribute::AutoOn, |s| s.auto = true);
    assert_eq!(
        b.ranking
            .ignore_command(ignore("123"))
            .unwrap_err()
            .refusal_reason,
        AutoIsOn
    );
    assert_eq!(
        b.ranking
            .clear_ignore_list(ClearIgnoreList)
            .unwrap_err()
            .refusal_reason,
        AutoIsOn
    );
    assert_eq!(b.ranking.ignore_list(), before);
    assert_eq!(
        b.period(vec![report("K0ABC")]).ranked_messages[0].rank,
        None
    );
    b.station(StationAttribute::AutoOn, |s| s.auto = false);
    b.ranking.clear_ignore_list(ClearIgnoreList).unwrap();
    assert_eq!(
        b.period(vec![report("K0ABC")]).ranked_messages[0].rank,
        Some(0)
    );
}

// A station just left must not be called on its next CQ, but one that calls the shack and waits must
// not be held back by the pause; and the pause must end when it says, or the station stays lost.
// Proves: TC-097-032
#[test]
fn retry_pause_follows_the_ended_qso_to_its_exact_boundary_and_holds_no_waiting_caller_back() {
    let mut b = Bench::new();
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].auto_keys.retry_minutes = 1
    });
    b.station(StationAttribute::OtherCallsign, |s| {
        s.other = Some("K1ABC".into())
    });
    let first = b.period(vec![cq("K1ABC", None), cq("DL1ABC", None)]);
    assert_eq!(order(&first)[0], "CQ K1ABC");
    b.station(StationAttribute::OtherCallsign, |s| s.other = None);
    let again = b.last_list();
    assert_eq!(order(&again)[0], "CQ DL1ABC");
    assert_eq!(again.ranked_messages[1].why.as_deref(), Some("retry pause"));
    assert_eq!(b.ranking.retry_pauses()[0].end_ms, T0 + 60_000);
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].auto_keys.retry_minutes = 0
    });
    let repeat = b.period(vec![cq("K1ABC", None), calls("K1ABC", "FN42")]);
    let caller = &repeat.ranked_messages[0];
    assert_eq!(caller.decoded_message.content, "HB9BLA K1ABC FN42");
    assert_eq!(
        (caller.rank, caller.result_kind),
        (Some(0), Some(Kind::CallsOwnCallsign))
    );
    assert_eq!(repeat.ranked_messages[1].rank, None);
    b.answered("K1ABC");
    b.station(StationAttribute::OperatingMode, |s| {
        s.mode = OperatingMode::Ft4
    });
    assert_eq!(
        b.period(vec![cq("K1ABC", None)]).ranked_messages[0].rank,
        Some(0)
    );
    b.station(StationAttribute::OperatingMode, |s| {
        s.mode = OperatingMode::Ft8
    });
    assert_eq!(
        b.period(vec![cq("K1ABC", None)]).ranked_messages[0].rank,
        None
    );
    assert_eq!(
        b.period(vec![cq("K1ABC", None)]).ranked_messages[0].rank,
        Some(0)
    );
    assert!(b.ranking.retry_pauses().is_empty());
}

// A station that works several at once ends a QSO in every period and is never free: taken again at
// each RR73, it would hold the transmitter without end. The first period in which it is free must
// bring it back, or a rare station stays lost.
// Proves: TC-097-032
#[test]
fn a_station_left_for_another_has_no_rank_while_it_works_several_at_once_and_one_when_it_is_free() {
    const RR73: &str = "W1AW K1ABC RR73";
    let to = |other: &str, exchange| std_fields(call(other), call("K1ABC"), exchange);
    for (is_wanted, kind) in [(false, Kind::Candidate), (true, Kind::Wanted)] {
        println!("on the wanted list: {is_wanted}");
        let mut setup = Setup::default();
        setup.keys.treat73_as_cq = Some(true);
        let mut b = Bench::start(setup);
        b.settings(SettingsAttribute::OperatingStrategies, |s| {
            let keys = &mut s.operating_strategies[0].auto_keys;
            keys.leave_when_working_another = true;
            keys.retry_minutes = 1;
        });
        if is_wanted {
            b.settings(SettingsAttribute::WantedList, |s| {
                s.wanted.push(wanted("K1ABC"))
            });
        }
        b.station(StationAttribute::OtherCallsign, |s| {
            s.other = Some("K1ABC".into())
        });
        b.period(vec![to("W1AW", exch_report(-10))]);
        b.station(StationAttribute::OtherCallsign, |s| {
            s.other = None;
            s.left = Some(Leaving {
                other_callsign: "K1ABC".into(),
                leave_reason: LeaveReason::WorksAnother,
            });
        });

        // Longer than the retry pause of a station given up, which is four periods.
        for _ in 0..6 {
            let busy = b.period(vec![
                to("W1AW", exch_roger("RR73")),
                to("W2AW", exch_report(-10)),
            ]);
            let ranks: Vec<_> = busy.ranked_messages.iter().map(|r| r.rank).collect();
            assert_eq!(ranks, [None, None], "{busy:#?}");
            let why = ranked(&busy, RR73).why.as_deref();
            assert_eq!(why, Some("works another station"));
            assert!(b.ranking.retry_pauses().is_empty(), "no time is shown");
        }
        let free = b.period(vec![to("W1AW", exch_roger("RR73"))]);
        let row = ranked(&free, RR73);
        assert_eq!((row.rank, row.result_kind), (Some(0), Some(kind)));
    }
}

// The LoggedLast station must not be called on its CQ, or Auto works it again and again; but one
// who waits for an answer gets it, and leaves the top as soon as he has it.
// Proves: TC-097-032
#[test]
fn who_waits_has_a_rank_though_logged_last_until_he_is_answered_and_no_other_message_to_the_shack_has(
) {
    let mut setup = Setup::default();
    setup.keys.skip_worked = Some(false);
    let mut b = Bench::start(setup);
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("K1ABC"))
    });
    b.station.borrow_mut().logged_last = Some(logged_last("K1ABC"));
    let end = |from, word| std_fields(call(SHACK_CALL), call(from), exch_roger(word));
    let list = b.period(vec![
        cq("K1ABC", None),
        end("K1ABC", "RR73"),
        end("DL1ABC", "73"),
        end("JA1ABC", "RR73"),
    ]);
    assert_eq!(
        ranked(&list, "CQ K1ABC").why.as_deref(),
        Some("worked on this band and in this mode")
    );
    assert_eq!(ranked(&list, "CQ K1ABC").rank, None);
    assert_eq!(ranked(&list, "HB9BLA K1ABC RR73").rank, Some(0));
    assert_eq!(ranked(&list, "HB9BLA JA1ABC RR73").rank, Some(1));
    assert_eq!(ranked(&list, "HB9BLA DL1ABC 73").rank, None);
    let before = b.lists().len();
    b.answered("K1ABC");
    assert_eq!(b.lists().len(), before + 1, "the period is given again");
    let again = b.last_list();
    assert_eq!(ranked(&again, "HB9BLA K1ABC RR73").rank, None);
    assert_eq!(ranked(&again, "HB9BLA JA1ABC RR73").rank, Some(0));
    {
        let mut station = b.station.borrow_mut();
        station.waiting.clear();
        station.activity = Activity::Hound;
    }
    let hound = b.period(vec![
        report("K1ABC"),
        dxpedition("W1AW", SHACK_CALL, "KH1/KH7Z", -12),
        end("JA1ABC", "RR73"),
    ]);
    assert_eq!(ranked(&hound, "HB9BLA JA1ABC RR73").rank, None);
    assert_eq!(hound.ranked_messages[0].rank, Some(0));
    assert_eq!(
        hound.ranked_messages[1].result_kind,
        Some(Kind::CallsOwnCallsign)
    );
    assert_eq!(hound.ranked_messages[2].rank, None);
}

/// This station as the LoggedLast one, on the band and in the mode the bench starts in.
fn logged_last(callsign: &str) -> StationLoggedLast {
    StationLoggedLast {
        callsign: callsign.into(),
        band: "20m".into(),
        operating_mode: OperatingMode::Ft8,
        grid_locator: None,
    }
}

/// The colour of a row and the class it stands for, which belong together: both or neither.
#[track_caller]
fn colour(r: &RankedMessage) -> Option<(&str, HighlightClass)> {
    assert_eq!(
        r.highlight.is_some(),
        r.highlight_class.is_some(),
        "{}: a colour has its class, and no colour has none",
        r.decoded_message.content
    );
    r.highlight.as_deref().zip(r.highlight_class)
}

// A colour edit must reach both displays without giving Auto another opportunity to call, and bring
// the class of the new colour, or the tip gives the operator the reason of the former one.
// Proves: TC-055-013
#[test]
fn colour_edits_refresh_the_displays_alone() {
    let mut b = Bench::new();
    let first = b.period(vec![
        cq("K1ABC", Some("FN42")),
        report("DL1ABC"),
        free_text("HB9BLA 73"),
        cq(SHACK_CALL, None),
        dxpedition("W1AW", SHACK_CALL, "KH1/KH7Z", -10),
    ]);
    let alerts = b.ranking.operator_alert_history().to_vec();
    let to_own = Some(("#ff6666", HighlightClass::ToOwnCallsign));
    assert_eq!(
        colour(ranked(&first, "CQ K1ABC FN42")),
        Some(("#ff9900", HighlightClass::NotWorkedBeforeContinent))
    );
    assert_eq!(colour(ranked(&first, "HB9BLA DL1ABC -10")), to_own);
    assert_eq!(
        colour(ranked(&first, "CQ HB9BLA")),
        Some(("#ffff00", HighlightClass::NamesOwnCallsign))
    );
    // Nobody answers his own CQ: only the class of its callsign colours it.
    let own = ranked(&first, "CQ HB9BLA");
    assert_eq!((own.rank, own.grey), (None, true));
    assert_eq!(colour(ranked(&first, "HB9BLA 73")), None);
    for r in first
        .ranked_messages
        .iter()
        .filter(|r| r.dxpedition_addressee.is_some())
    {
        assert_eq!(colour(r), to_own);
    }
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        let entries = &mut s.operating_strategies[0].highlights;
        let i = entries
            .iter()
            .position(|e| e.highlight_class == HighlightClass::Cq)
            .unwrap();
        entries[i].background = "#AABBCC".into();
        entries.swap(0, i);
    });
    let out = b.out.borrow();
    assert_eq!(out.auto_lists, std::slice::from_ref(&first));
    assert_eq!(out.band_activity_lists.len(), 2);
    let mut expected = first;
    for row in &mut expected.ranked_messages {
        if row.decoded_message.content == "CQ K1ABC FN42" {
            row.highlight = Some("#AABBCC".into());
            row.highlight_class = Some(HighlightClass::Cq);
        }
    }
    assert_eq!(out.band_activity_lists[1], expected);
    assert_eq!(out.rx_messages, out.band_activity_messages);
    assert_eq!(out.rx_messages.len(), 12);
    let row = &out.rx_messages[6];
    assert_eq!(colour(row), Some(("#AABBCC", HighlightClass::Cq)));
    assert_eq!(
        (row.rank, row.result_kind, &row.why, &row.contest_result),
        (None, None, &None, &None)
    );
    assert_eq!(b.ranking.operator_alert_history(), alerts);
}

// Both displays must explain a CQ left to another continent before the operator tries to answer.
// Proves: TC-055-013
#[test]
fn directed_cqs_are_grey_without_a_colour_until_the_shack_is_meant() {
    let mut b = Bench::new();
    let dx = || std_fields(token("CQ DX"), call("DL1ABC"), exch_grid("JO51"));
    b.give(dx());
    assert_eq!(b.ranking.own_continent(), Some(Continent::Eu));
    let grey = b.out.borrow().rx_messages[0].clone();
    assert!(grey.grey);
    assert_eq!(grey.why.as_deref(), Some("CQ DX — not for EU"));
    assert_eq!(colour(&grey), None);
    assert!(b.ranking.operator_alert_history().is_empty());
    b.settings(SettingsAttribute::ShackContinent, |s| {
        s.continent = Some(Continent::Na)
    });
    let accepted = b.end_period();
    assert_eq!(accepted.ranked_messages[0].rank, Some(0));
    assert!(!accepted.ranked_messages[0].grey);
    let out = b.out.borrow();
    assert_eq!(out.rx_messages, out.band_activity_messages);
    assert_eq!(out.rx_messages.len(), 2);
    assert!(!out.rx_messages[1].grey);
    assert_eq!(out.rx_messages[1].highlight.as_deref(), Some("#ff9900"));
    assert_eq!(out.rx_messages[1].why, None);
    drop(out);
    b.settings(SettingsAttribute::ShackContinent, |s| s.continent = None);
    let excluded = b.period(vec![dx()]);
    assert_eq!(excluded.ranked_messages[0].rank, None);
    assert_eq!(excluded.ranked_messages[0].why, grey.why);
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0]
            .ranking_keys
            .cq_directives
            .included
            .push("DX".into())
    });
    assert_eq!(b.period(vec![dx()]).ranked_messages[0].rank, Some(0));
}

/// The background the shipped highlights give a CQ of which nothing is new, with its class.
fn cq_green(highlights: &[HighlightEntry]) -> (String, HighlightClass) {
    let entry = highlights
        .iter()
        .find(|e| e.highlight_class == HighlightClass::Cq)
        .expect("the class cq");
    assert!(entry.on, "the class cq is on as shipped");
    (entry.background.clone(), HighlightClass::Cq)
}

/// The colour of the message with its class and, when it is grey, the reason, as the operator sees
/// them last: alike in Rx Frequency, in Band Activity and in its list.
#[track_caller]
fn shown(b: &Bench, content: &str) -> (Option<(String, HighlightClass)>, Option<String>) {
    let out = b.out.borrow();
    assert_eq!(
        out.rx_messages, out.band_activity_messages,
        "Rx Frequency and Band Activity show the same"
    );
    let seen = |r: &RankedMessage| {
        let grey = r.grey.then(|| r.why.clone().unwrap_or_default());
        let colour = colour(r).map(|(background, class)| (background.to_string(), class));
        (colour, grey)
    };
    let message = out
        .rx_messages
        .iter()
        .rfind(|r| r.decoded_message.content == content)
        .unwrap_or_else(|| panic!("{content} was shown"));
    let list = out.band_activity_lists.last().expect("a RankedList");
    assert_eq!(
        seen(message),
        seen(ranked(list, content)),
        "{content}: the message and its row in the list look the same"
    );
    seen(message)
}

// Green must mean a CQ worth a call: the operator would call stations he has worked, or answer a CQ
// meant for others, and would miss one he wants to work again.
// Proves: TC-055-013
#[test]
fn only_a_cq_worth_a_call_is_green_as_log_band_continent_wanted_list_and_skip_worked_change() {
    const K1ABC: &str = "CQ K1ABC FN42";
    const W1AW: &str = "CQ W1AW FN31";
    const DL1ABC: &str = "CQ DL1ABC JO51";
    const FOR_EU: &str = "CQ EU JA1ABC PM95";
    const FOR_NA: &str = "CQ NA JA1ABC PM95";
    let from_japan = |to| std_fields(token(to), call("JA1ABC"), exch_grid("PM95"));

    let mut setup = Setup::default();
    setup.keys.worked_before_thing.clear();
    // Continent, zone and country of every station are worked: only the class cq can colour a CQ.
    let before = |callsign, band| rec(callsign, Some(band), "20261213", "120000").confirmed();
    setup.records = vec![
        before("W1AW", "20m"),
        before("W1AW", "40m"),
        before("JA2ABC", "20m"),
        before("DL1ABC", "20m"),
    ];
    let mut b = Bench::start(setup);
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].auto_keys.retry_minutes = 1
    });
    let green = (Some(cq_green(&strategy_highlights())), None);
    let grey = |why: &str| (None, Some(why.to_string()));
    let worked = grey("worked on this band and in this mode");

    let first = b.period(vec![
        cq("K1ABC", Some("FN42")),
        from_japan("CQ EU"),
        from_japan("CQ NA"),
        cq("DL1ABC", Some("JO51")),
    ]);
    assert_eq!(shown(&b, K1ABC), green, "not worked yet");
    assert!(ranked(&first, K1ABC).rank.is_some());
    assert_eq!(shown(&b, FOR_EU), green, "a CQ for our own continent");
    assert!(ranked(&first, FOR_EU).rank.is_some());
    assert_eq!(shown(&b, FOR_NA), grey("CQ NA — not for EU"));
    assert_eq!(ranked(&first, FOR_NA).rank, None);
    assert_eq!(shown(&b, DL1ABC), worked, "worked yesterday");
    assert_eq!(ranked(&first, DL1ABC).rank, None);

    // The QSO with K1ABC, who calls CQ once more before it is in the log.
    b.station(StationAttribute::OtherCallsign, |s| {
        s.other = Some("K1ABC".into())
    });
    b.give(cq("K1ABC", Some("FN42")));
    b.log(|l| {
        l.records
            .push(rec("K1ABC", Some("20m"), T0_DATE, "120000").grid("FN42"))
    });
    assert_eq!(shown(&b, K1ABC), worked, "his QSO is in the log");
    b.station(StationAttribute::OtherCallsign, |s| {
        s.other = None;
        s.logged_last = Some(logged_last("K1ABC"));
    });
    assert_eq!(b.ranking.retry_pauses().len(), 1);
    assert_eq!(shown(&b, K1ABC), worked, "the QSO has ended");
    b.end_period();

    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("DL1ABC"))
    });
    let next = b.period(vec![cq("K1ABC", Some("FN42")), cq("DL1ABC", Some("JO51"))]);
    assert_eq!(b.ranking.retry_pauses().len(), 1);
    assert_eq!(shown(&b, K1ABC), worked, "his next CQ, in the retry pause");
    assert_eq!(ranked(&next, K1ABC).rank, None);
    assert_eq!(shown(&b, DL1ABC), green, "worked before he was wanted");
    let again = ranked(&next, DL1ABC);
    assert_eq!(
        (again.rank, again.result_kind, again.why.as_deref()),
        (Some(0), Some(Kind::Wanted), Some("wanted (DL1ABC)"))
    );

    // The LoggedLast station is it on the band of that QSO alone.
    b.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    b.period(vec![cq("K1ABC", Some("FN42"))]);
    assert_eq!(shown(&b, K1ABC), green, "not worked on 40m");

    b.station(StationAttribute::Band, |s| s.band = Some("20m".into()));
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].ranking_keys.skip_worked = Some(false)
    });
    let both = || vec![cq("K1ABC", Some("FN42")), cq("W1AW", Some("FN31"))];
    b.period(both());
    assert_eq!(shown(&b, W1AW), green, "with skip worked off");
    assert_eq!(shown(&b, K1ABC), worked, "logged last, so not called again");

    // Changed together with the colours, which reach Band Activity alone and not Auto: before and
    // after the next period no CQ is grey and green, or neither.
    for (skip_worked, background) in [(true, "#AABBCC"), (false, "#BBCCDD")] {
        let edited = (background.to_string(), HighlightClass::Cq);
        b.settings(SettingsAttribute::OperatingStrategies, |s| {
            let strategy = &mut s.operating_strategies[0];
            strategy.ranking_keys.skip_worked = Some(skip_worked);
            for entry in &mut strategy.highlights {
                if entry.highlight_class == HighlightClass::Cq {
                    entry.background = background.into();
                }
            }
        });
        for content in [K1ABC, W1AW] {
            let (highlight, reason) = shown(&b, content);
            let expected = reason.is_none().then(|| edited.clone());
            assert_eq!(highlight, expected, "{content}, grey for {reason:?}");
        }
        for message in both() {
            b.give(message);
        }
        let period = b.period_decoded();
        b.ranking.period_decoded(period);
        b.period_start += PERIOD_MS;
        b.period_first = b.next_number;
        let expected = if skip_worked {
            worked.clone()
        } else {
            (Some(edited), None)
        };
        assert_eq!(shown(&b, W1AW), expected, "skip worked: {skip_worked}");
        assert_eq!(shown(&b, K1ABC), worked, "skip worked: {skip_worked}");
    }
}

// A colour says that the station can be called. That of a sign-off which only a later message of the
// period makes worth a call must reach both displays, or the operator misses him; and after a QSO is
// logged no row may keep a colour that its list denies.
// Proves: TC-055-013
#[test]
fn a_us_state_sent_later_colours_the_row_in_both_displays_and_it_stays_so_after_a_qso() {
    const SIGN_OFF: &str = "W1AW K1ABC RR73";
    const W9XYZ: &str = "CQ W9XYZ EN52";
    let in_ma = |from: &str| {
        decoded(
            &format!("W1AW {from} 579 MA"),
            Some(MessageFamily::RttyRoundup),
            Some(PayloadFields::RttyRoundup(RTTYRoundupFields {
                tu: false,
                to_callsign: call("W1AW"),
                from_callsign: call(from),
                ack: false,
                rst: 579,
                exchange: QSOExchange {
                    exchange_kind: QSOExchangeKind::StateOrProvince,
                    text_value: Some("MA".into()),
                    numeric_value: None,
                },
            })),
        )
    };
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    setup.keys.states.included.push("MA".into());
    let mut b = Bench::start(setup);

    b.give(std_fields(call("W1AW"), call("K1ABC"), exch_roger("RR73")));
    b.give(cq("W9XYZ", Some("EN52")));
    let alone = b.out.borrow().rx_messages[0].clone();
    assert_eq!((alone.highlight, alone.grey), (None, false), "no state yet");
    b.give(in_ma("K1ABC"));
    b.give(in_ma("W9XYZ"));
    let list = b.end_period();
    assert!(ranked(&list, SIGN_OFF).rank.is_some());
    let (colour, grey) = shown(&b, SIGN_OFF);
    assert!(colour.is_some(), "worth a call by the state sent later");
    assert_eq!(grey, None);
    let (colour, grey) = shown(&b, W9XYZ);
    assert!(colour.is_some(), "his CQ too");
    assert_eq!(grey, None);

    b.log(|l| {
        l.records
            .push(rec("K1ABC", Some("20m"), T0_DATE, "120000").grid("FN42"))
    });
    assert_eq!(ranked(&b.last_list(), SIGN_OFF).rank, None);
    assert_eq!(shown(&b, SIGN_OFF), (None, None), "his QSO is in the log");
    let (colour, grey) = shown(&b, W9XYZ);
    assert!(colour.is_some(), "the other station can still be called");
    assert_eq!(grey, None);
}

// A QSO outside today's window must still look worked when a station is eligible again.
// Proves: TC-055-013
#[test]
fn log_and_distance_facts_are_independent_of_the_strategy_window() {
    let mut setup = Setup::default();
    setup.keys.worked_since.as_mut().unwrap().kind = WindowKind::Today;
    setup
        .records
        .push(rec("K1ABC", Some("20m"), "20261213", "235959").grid("FN42"));
    let mut b = Bench::start(setup);
    let first = b.period(vec![cq("K1ABC", Some("FN42"))]);
    let r = &first.ranked_messages[0];
    assert_eq!(r.rank, Some(0));
    assert!(r.flags.is_empty());
    assert_eq!(
        r.callsign_standing,
        Some(wsjt_rust_ranking::WorkedBeforeResult::WorkedThisBandAndOperatingMode)
    );
    assert_eq!(r.grid_distance.unwrap().miles, None);
    b.settings(SettingsAttribute::DisplaySettings, |s| s.miles = true);
    assert_eq!(b.out.borrow().rx_messages.len(), 1);
    let next = b.period(vec![cq("JA1ABC", Some("PM95"))]);
    let distance = next.ranked_messages[0].grid_distance.unwrap();
    assert_eq!(
        (distance.km, distance.azimuth_deg, distance.miles),
        (9532, 39, Some(5923))
    );
    b.log(|l| {
        l.records
            .push(rec("JA1ABC", Some("20m"), T0_DATE, "120000").grid("PM95"))
    });
    let updated = b.last_list();
    assert_eq!(updated.ranked_messages[0].rank, None);
    assert_eq!(
        updated.ranked_messages[0].why.as_deref(),
        Some("worked on this band and in this mode")
    );
    let out = b.out.borrow();
    assert_eq!(out.rx_messages, out.band_activity_messages);
    let last = out.rx_messages.last().unwrap();
    assert!(last.flags.is_empty());
    assert_eq!(colour(last), colour(&updated.ranked_messages[0]));
    assert_ne!(colour(last), colour(&next.ranked_messages[0]));
}

// A new multiplier can be worth more than a louder distant station and must stand out on the page,
// while a duplicate, which counts nothing, must not look worth a call unless he is wanted. The
// stations that call the shack stand in the same order, and there the duplicate gets his answer too.
// Proves: TC-063-015
#[test]
fn contest_orders_multipliers_points_signal_and_decode_and_marks_duplicates() {
    let mut setup = Setup {
        contest: Some(contest(&["20m"])),
        ..Setup::default()
    };
    let record = |time: &str| {
        let mut r = rec("JA1ABC", Some("20m"), T0_DATE, time).grid("PM95");
        r.contest_id = Some(CONTEST_ADIF_ID.into());
        r
    };
    let mut early = record("105959").grid("JO51");
    early.call = "DL1ABC".into();
    setup.records = vec![early, record("110000"), record("110001")];
    let mut b = Bench::start(setup);
    let list = b.period(vec![
        cq("JA1ABC", Some("PM95")),
        cq("JA2ABC", Some("PM96")).snr(10),
        cq("DL1ABC", Some("JO51")).snr(-22),
        cq("K1ABC", Some("FN42")).snr(-18),
        cq("W1AW", Some("FN42")).snr(-13),
        cq("K2ABC", Some("FN42")).snr(-13),
        cq("F1ABC", None),
        report("JA1ABC"),
    ]);
    assert_eq!(
        order(&list),
        [
            "HB9BLA JA1ABC -10",
            "CQ W1AW FN42",
            "CQ K2ABC FN42",
            "CQ K1ABC FN42",
            "CQ DL1ABC JO51",
            "CQ JA2ABC PM96",
            "CQ F1ABC",
            "CQ JA1ABC PM95"
        ]
    );
    assert_eq!(
        list.tally,
        Some(ContestTally {
            qsos: 1,
            multipliers: 1,
            points: 4,
            score: 4
        })
    );
    let rows = &list.ranked_messages;
    assert_eq!(rows[0].why.as_deref(), Some("calls my call · dupe"));
    assert_eq!(rows[1].why.as_deref(), Some("new multiplier · 3 points"));
    let new_multiplier = Some(("#0066ff", HighlightClass::NewMultiplier));
    assert_eq!(colour(&rows[1]), new_multiplier);
    assert_eq!(rows[5].why.as_deref(), Some("4 points"));
    assert_eq!(rows[6].why.as_deref(), Some(""));
    assert_eq!(rows[6].contest_result.unwrap().points, None);
    assert_eq!(rows[7].rank, None);
    assert_eq!(rows[7].why.as_deref(), Some("dupe"));
    assert!(rows[7].contest_result.unwrap().duplicate_qso);
    let green = cq_green(&contest_highlights());
    let (counts, duplicate) = ("CQ JA2ABC PM96", "CQ JA1ABC PM95");
    assert_eq!(shown(&b, counts), (Some(green.clone()), None));
    assert_eq!(shown(&b, duplicate), (None, Some("dupe".into())));
    let out = b.out.borrow();
    assert_eq!(colour(&out.rx_messages[4]), new_multiplier);
    assert_eq!(out.rx_messages[4].contest_result, None);
    drop(out);
    assert!(!b
        .ranking
        .operator_alert_history()
        .iter()
        .any(|a| a.callsign == "JA2ABC"));
    b.answered("JA1ABC");

    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("JA1ABC"))
    });
    let list = b.period(vec![cq("W1AW", Some("FN42")), cq("JA1ABC", Some("PM95"))]);
    let row = ranked(&list, duplicate);
    assert_eq!((row.rank, row.result_kind), (Some(0), Some(Kind::Wanted)));
    assert!(row.contest_result.unwrap().duplicate_qso);
    assert_eq!(shown(&b, duplicate), (Some(green), None), "wanted");

    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted = vec![wanted("HL1ABC")]
    });
    let mut worked = record("113000").grid("JO51");
    worked.call = "DL3ABC".into();
    b.log(|l| l.records.push(worked));
    // Each is worth less the earlier he is decoded, and the strongest is worth least.
    let list = b.period(vec![
        cq("JA2ABC", Some("PM96")).snr(10),
        calls("DL3ABC", "JO51").snr(12),
        calls("HL3ABC", "PM37").snr(-20),
        calls("HL2ABC", "PM37").snr(5),
        calls("JA3ABC", "PM95").snr(-13),
        calls("K3ABC", "FN42").snr(-15),
        calls("HL1ABC", "PM37").snr(-22),
        cq("W1AW", Some("FN42")).snr(-20),
    ]);
    assert_eq!(
        order(&list),
        [
            "HB9BLA HL1ABC PM37",
            "HB9BLA K3ABC FN42",
            "HB9BLA JA3ABC PM95",
            "HB9BLA HL2ABC PM37",
            "HB9BLA HL3ABC PM37",
            "HB9BLA DL3ABC JO51",
            "CQ W1AW FN42",
            "CQ JA2ABC PM96"
        ],
        "of the callers the wanted one, the new Multiplier, more points, the stronger one and last \
         the duplicate, then the others by their worth"
    );
    let callers = &list.ranked_messages[..6];
    for (rank, caller) in (0..).zip(callers) {
        let place = (caller.rank, caller.result_kind);
        assert_eq!(place, (Some(rank), Some(Kind::CallsOwnCallsign)));
    }
    let whys = callers.iter().map(|r| r.why.as_deref());
    let whys: Vec<_> = whys.map(|why| why.expect("a caller's why")).collect();
    assert_eq!(
        whys,
        [
            "calls my call · 3 points",
            "calls my call · new multiplier · 3 points",
            "calls my call · 4 points",
            "calls my call · 3 points",
            "calls my call · 3 points",
            "calls my call · dupe"
        ],
        "what each caller is worth"
    );
}

// A rover in a different square can score again unless the log lacks the square needed to tell.
// Proves: TC-063-015
#[test]
fn contest_rover_needs_a_distinct_known_square() {
    let mut c = contest(&["20m"]);
    c.duplicate_qso_rule = DuplicateQSORule::PerBandGrid;
    let mut b = Bench::start(Setup {
        contest: Some(c),
        ..Setup::default()
    });
    let mut r = rec("K1ABC/R", Some("20m"), T0_DATE, "113000").grid("FN42ab");
    r.contest_id = Some(CONTEST_ADIF_ID.into());
    b.log(|l| l.records.push(r));
    let list = b.period(vec![
        cq("K1ABC/R", None),
        cq("K1ABC/R", Some("FN42")),
        cq("K1ABC/R", Some("FN31")),
    ]);
    assert_eq!(order(&list)[0], "CQ K1ABC/R FN31");
    assert_eq!(list.ranked_messages[0].rank, Some(0));
    assert!(list.ranked_messages[1..]
        .iter()
        .all(|r| r.why.as_deref() == Some("dupe")));
    b.log(|l| l.records[0].gridsquare = None);
    let revised = b.last_list();
    assert!(revised.ranked_messages.iter().all(|r| r.rank.is_none()));
    assert_eq!(
        revised.tally.unwrap(),
        ContestTally {
            qsos: 1,
            multipliers: 0,
            points: 0,
            score: 0
        }
    );
}

// A QSO already in progress when the operator adds a call must clear that exact entry on completion,
// and once worked he must not go before the others who call.
// Proves: TC-124-004
#[test]
fn wanted_priority_ends_per_call_across_bands_at_the_log_time() {
    let mut b = Bench::new();
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted = vec![wanted("K*"), wanted("K1ABC"), wanted("K1ABC/P")]
    });
    let signals = || vec![cq("K1ABC", None), cq("K2ABC", None)];
    let list = b.period(signals());
    assert_eq!(
        list.ranked_messages[0].why.as_deref(),
        Some("wanted (K1ABC)")
    );
    let mut r = rec("K1ABC", Some("40m"), T0_DATE, "115959").ft4();
    r.qso_date_off = Some(T0_DATE.into());
    r.time_off = Some("120000".into());
    b.log(|l| l.records.push(r));
    assert_eq!(
        b.settings
            .borrow()
            .worked
            .iter()
            .map(|e| e.pattern.as_str())
            .collect::<Vec<_>>(),
        ["K1ABC"]
    );
    let revised = b.last_list();
    assert_eq!(order(&revised), ["CQ K2ABC", "CQ K1ABC"]);
    assert_eq!(
        revised.ranked_messages[0].why.as_deref(),
        Some("wanted (K*)")
    );
    assert_eq!(
        revised.ranked_messages[1].result_kind,
        Some(Kind::Candidate)
    );
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.retain(|e| e.pattern != "K1ABC")
    });
    b.log(|l| l.records.push(rec("K2ABC", Some("40m"), T0_DATE, "120000")));
    assert!(b
        .last_list()
        .ranked_messages
        .iter()
        .all(|r| r.result_kind == Some(Kind::Candidate)));
    assert_eq!(b.settings.borrow().worked.len(), 1);

    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("JA1XYZ"))
    });
    let list = b.period(vec![calls("DL1XYZ", "JO51"), calls("JA1XYZ", "PM95")]);
    assert_eq!(order(&list), ["HB9BLA JA1XYZ PM95", "HB9BLA DL1XYZ JO51"]);
    b.log(|l| {
        l.records
            .push(rec("JA1XYZ", Some("40m"), T0_DATE, "120000"))
    });
    assert_eq!(
        order(&b.last_list()),
        ["HB9BLA DL1XYZ JO51", "HB9BLA JA1XYZ PM95"],
        "the one decoded first, since the wanted one is worked"
    );
}

// A filter tip must identify the first obstacle so the operator can tell which setting matters.
// Proves: TC-097-031
#[test]
fn filters_explain_region_signal_country_state_and_cq_target() {
    let mut setup = Setup::default();
    setup.keys.region = Some(RegionKind::Dx);
    setup.keys.minimum_snr_db = Some(-10);
    setup.keys.dxcc_entities.excluded.push(DXCCEntityEntry {
        kind: DXCCEntityEntryKind::Prefix,
        value: "JA".into(),
    });
    setup.keys.states.included.push("MA".into());
    setup.keys.cq_directives.included.push("TEST".into());
    let mut b = Bench::start(setup);
    let test = || std_fields(token("CQ TEST"), call("K1ABC"), exch_blank());
    let exchange = decoded(
        "W1AW K1ABC 579 MA",
        Some(MessageFamily::RttyRoundup),
        Some(PayloadFields::RttyRoundup(RTTYRoundupFields {
            tu: false,
            to_callsign: call("W1AW"),
            from_callsign: call("K1ABC"),
            ack: false,
            rst: 579,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::StateOrProvince,
                text_value: Some("MA".into()),
                numeric_value: None,
            },
        })),
    );
    let list = b.period(vec![
        cq("DL1ABC", None).snr(-11),
        cq("JA1ABC", None).snr(-11),
        cq("JA2ABC", None),
        cq("W1AW", None),
        cq("K1ABC", None),
        test(),
        exchange,
    ]);
    assert_eq!(order(&list)[0], "CQ TEST K1ABC");
    assert_eq!(list.ranked_messages[0].rank, Some(0));
    assert!(list.ranked_messages[1..].iter().all(|r| r.rank.is_none()));
    let why = |text| ranked(&list, text).why.as_deref();
    assert_eq!(why("CQ DL1ABC"), Some("region"));
    assert_eq!(why("CQ JA1ABC"), Some("below min SNR"));
    assert_eq!(why("CQ JA2ABC"), Some("country list"));
    assert_eq!(why("CQ W1AW"), Some("state list"));
    assert_eq!(why("CQ K1ABC"), Some("CQ target"));
    assert_eq!(why("W1AW K1ABC 579 MA"), Some("not a CQ"));
    let later = b.period(vec![test()]);
    assert_eq!(later.ranked_messages[0].why.as_deref(), Some("state list"));
}

// Clearing old notices must neither repeat a routine alert nor silence a fresh call to the shack, and
// a caller who waits must not ring at every period until he is answered.
// Proves: TC-042-009
#[test]
fn alert_history_keeps_rings_distinct_from_repeated_candidates() {
    let mut b = Bench::new();
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0].operator_alert_sound = None
    });
    b.period(vec![cq("K1ABC", None), cq("K1ABC", None)]);
    let alerts = b.ranking.operator_alert_history();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].sound, None);
    b.station(StationAttribute::AutoOn, |s| s.auto = true);
    assert_eq!(
        b.ranking
            .clear_operator_alerts(ClearOperatorAlerts)
            .unwrap_err()
            .refusal_reason,
        RankingRefusalReason::AutoIsOn
    );
    assert_eq!(b.ranking.operator_alert_history().len(), 1);
    b.station(StationAttribute::AutoOn, |s| s.auto = false);
    b.ranking
        .clear_operator_alerts(ClearOperatorAlerts)
        .unwrap();
    b.period(vec![cq("K1ABC", None)]);
    assert!(b.ranking.operator_alert_history().is_empty());
    b.period_start = T0 + 600_000;
    b.period(vec![cq("K1ABC", None), report("K1ABC"), report("K1ABC")]);
    let alerts = b.ranking.operator_alert_history();
    assert_eq!(alerts.len(), 3);
    assert_eq!(alerts[0].id, 2);
    assert!(alerts[1..].iter().all(|a| a.calls_own_station
        && a.sound == Some(wsjt_rust_ranking::settings::OperatorAlertSound::OldPhone)));
    // He waits and is listed again in each period, without another message of his; and a 73 needs no
    // answer.
    for messages in [
        Vec::new(),
        vec![std_fields(
            call(SHACK_CALL),
            call("DL1ABC"),
            exch_roger("73"),
        )],
    ] {
        let list = b.period(messages);
        assert_eq!(order(&list)[0], "HB9BLA K1ABC -10");
        assert_eq!(list.ranked_messages[0].rank, Some(0));
        assert_eq!(b.ranking.operator_alert_history().len(), 3, "no other ring");
    }
    b.station(StationAttribute::OtherCallsign, |s| {
        s.waiting.clear();
        s.other = Some("K1ABC".into())
    });
    b.period(vec![report("K1ABC")]);
    assert_eq!(b.ranking.operator_alert_history().len(), 3);
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted.push(wanted("JA1ABC"))
    });
    for _ in 0..100 {
        b.period(vec![cq("JA1ABC", None)]);
    }
    let alerts = b.ranking.operator_alert_history();
    assert_eq!(alerts.len(), 100);
    assert_eq!((alerts[0].id, alerts[99].id), (5, 104));
}

// A confirmation on another band must not cost the operator a new country on this band or mode.
// Proves: TC-097-031
#[test]
fn new_country_priority_follows_band_and_mode_as_the_log_fills() {
    let mut setup = Setup::default();
    setup.keys.skip_worked = Some(false);
    setup.keys.worked_before_thing.clear();
    setup.keys.order = vec![
        Key::NotWorkedBeforeDXCCEntity,
        Key::NotWorkedBeforeDXCCEntityBand,
        Key::Snr,
    ];
    let mut b = Bench::start(setup);
    let first = b.period(vec![cq("K1ABC", None).snr(2), cq("JA1ABC", None).snr(-9)]);
    assert_eq!(order(&first), ["CQ K1ABC", "CQ JA1ABC"]);
    assert_eq!(first.ranked_messages[0].why.as_deref(), Some(""));
    b.log(|l| {
        l.records
            .push(rec("W1AW", Some("40m"), T0_DATE, "110000").confirmed())
    });
    assert_eq!(order(&b.last_list()), ["CQ JA1ABC", "CQ K1ABC"]);
    b.log(|l| {
        l.records.push(
            rec("JA3ABC", Some("20m"), T0_DATE, "111000")
                .ft4()
                .confirmed(),
        )
    });
    assert_eq!(order(&b.last_list()), ["CQ K1ABC", "CQ JA1ABC"]);
    b.log(|l| {
        l.records
            .push(rec("W1AW", Some("20m"), T0_DATE, "112000").confirmed())
    });
    assert_eq!(order(&b.last_list()), ["CQ JA1ABC", "CQ K1ABC"]);
    b.station(StationAttribute::OperatingMode, |s| {
        s.mode = OperatingMode::Ft4
    });
    let ft4 = b.period(vec![cq("JA1ABC", None).snr(2), cq("K1ABC", None).snr(-9)]);
    assert_eq!(order(&ft4), ["CQ K1ABC", "CQ JA1ABC"]);
}

/// What a criterion compares of a station: its callsign, grid locator and US state.
type Brings = (&'static str, &'static str, Option<&'static str>);

// Each criterion must prefer the station that brings what it names, or Auto calls the wrong one. What
// was worked in FT8 alone is still needed in FT4, and what was worked counts also before it is
// confirmed: else the operator misses a station he needs, or calls one he has worked.
// Proves: TC-097-031
#[test]
fn each_new_criterion_prefers_what_was_never_worked_or_not_on_this_band_in_this_mode() {
    use Key::*;
    // Of each criterion and its "on Band": a worked station, two that differ in what it compares,
    // of which the first brings what was worked, and a station that brings what the second does.
    let rows: [([Key; 2], [Brings; 4]); 9] = [
        (
            [NotWorkedBeforeDXCCEntity, NotWorkedBeforeDXCCEntityBand],
            [
                ("DL1AAA", "JN47", None),
                ("DL1BBB", "JN47", None),
                ("HB9XYZ", "JN47", None),
                ("HB9AAA", "JN47", None),
            ],
        ),
        (
            [NotWorkedBeforeContinent, NotWorkedBeforeContinentBand],
            [
                ("JA1AAA", "JN47", None),
                ("JA1BBB", "JN47", None),
                ("K1BBB", "JN47", None),
                ("K1AAA", "JN47", None),
            ],
        ),
        // Japan and Ogasawara: the same continent and ITU zone.
        (
            [NotWorkedBeforeCQZone, NotWorkedBeforeCQZoneBand],
            [
                ("JA1AAA", "JN47", None),
                ("JA1BBB", "JN47", None),
                ("JD1BBB", "JN47", None),
                ("JD1AAA", "JN47", None),
            ],
        ),
        // Japan and Korea: the same continent and CQ zone.
        (
            [NotWorkedBeforeItuZone, NotWorkedBeforeItuZoneBand],
            [
                ("JA1AAA", "JN47", None),
                ("JA1BBB", "JN47", None),
                ("HL1BBB", "JN47", None),
                ("HL1AAA", "JN47", None),
            ],
        ),
        (
            [NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand],
            [
                ("K1AAA", "JN47", Some("MA")),
                ("K1BBB", "JN47", Some("MA")),
                ("K1CCC", "JN47", Some("CT")),
                ("K1DDD", "JN47", Some("CT")),
            ],
        ),
        // The first brings a new square in the worked field.
        (
            [NotWorkedBeforeGridField, NotWorkedBeforeGridFieldBand],
            [
                ("DL1AAA", "JN47", None),
                ("DL1BBB", "JN48", None),
                ("DL1CCC", "JO48", None),
                ("DL1DDD", "JO47", None),
            ],
        ),
        // Both in the worked field.
        (
            [NotWorkedBeforeGrid, NotWorkedBeforeGridBand],
            [
                ("DL1AAA", "JN47", None),
                ("DL1BBB", "JN47", None),
                ("DL1CCC", "JN48", None),
                ("DL1DDD", "JN48", None),
            ],
        ),
        (
            [NotWorkedBeforePrefix, NotWorkedBeforePrefixBand],
            [
                ("DL1AAA", "JN47", None),
                ("DL1BBB", "JN47", None),
                ("DL2BBB", "JN47", None),
                ("DL2AAA", "JN47", None),
            ],
        ),
        (
            [NotWorkedBeforeCallsign, NotWorkedBeforeCallsignBand],
            [
                ("DL1AAA", "JN47", None),
                ("DL1AAA", "JN47", None),
                ("DL1BBB", "JN47", None),
                ("DL1BBB", "JN47", None),
            ],
        ),
    ];
    let worked = |(callsign, grid, state): Brings, band| {
        let mut record = rec(callsign, Some(band), "20261213", "120000").grid(grid);
        record.state = state.map(String::from);
        record
    };
    let signals = |stations: [Brings; 2]| {
        let mut messages = Vec::new();
        for (callsign, grid, state) in stations {
            messages.push(cq(callsign, Some(grid)));
            messages.extend(state.map(|state| state_sent(callsign, state)));
        }
        messages
    };
    for ([ever, on_band], [worked_one, same, other, like_other]) in rows {
        let [same_cq, other_cq] =
            [same, other].map(|(callsign, grid, _)| format!("CQ {callsign} {grid}"));
        for (order, prefers_ever, prefers_on_band) in [
            (vec![], false, false),
            (vec![ever], true, false),
            (vec![on_band], true, true),
        ] {
            let mut setup = Setup::default();
            setup.keys.skip_worked = Some(false);
            // No QSO is confirmed: the filter lets everybody pass, and worked is worked.
            setup.keys.worked_before_thing = vec![WorkedBeforeThing::Dxcc];
            setup.keys.worked_before_scope = Some(WorkedBeforeScope::BandOperatingMode);
            setup.keys.worked_before_basis = Some(WorkedBeforeBasis::NotConfirmed);
            setup.keys.order = order.clone();
            setup.records = vec![worked(worked_one, "20m")];
            let mut b = Bench::start(setup);
            let first_is = |is_other| match is_other {
                true => [other_cq.as_str(), same_cq.as_str()],
                false => [same_cq.as_str(), other_cq.as_str()],
            };

            let list = b.period(signals([same, other]));
            let why = format!("{order:?}, one of them is worked on this band in this mode");
            assert_eq!(cqs(&list), first_is(prefers_ever), "{why}");

            b.log(|l| {
                let on_40m = worked(like_other, "40m");
                let in_ft4 = worked(like_other, "20m").ft4();
                l.records.extend([on_40m, in_ft4]);
            });
            let why = format!("{order:?}, the other on another band and in FT4");
            assert_eq!(cqs(&b.last_list()), first_is(prefers_on_band), "{why}");

            b.station(StationAttribute::OperatingMode, |s| {
                s.mode = OperatingMode::Ft4
            });
            let list = b.period(signals([other, same]));
            let why = format!("{order:?}, in FT4, where the other one is worked");
            assert_eq!(cqs(&list), first_is(!prefers_on_band), "{why}");
        }
    }
}

// A little more distance must not go before a good signal where the operator ranks by steps, and a
// whole step must: else the criterion below it never counts, or the DX is missed.
// Proves: TC-097-031
#[test]
fn stations_within_a_step_of_distance_are_equal_and_the_farther_step_comes_first() {
    // Due south of JN47, a degree of latitude is 111.2 km.
    let [km_111, km_445, km_556, km_2891, km_3002] = ["JN46", "JN43", "JN42", "JL41", "JL40"];
    for (criterion, near, far, is_same_step) in [
        (Key::DistanceSteps500Km, km_111, km_445, true),
        (Key::DistanceSteps500Km, km_445, km_556, false),
        (Key::DistanceSteps3000Km, km_556, km_2891, true),
        (Key::DistanceSteps3000Km, km_2891, km_3002, false),
    ] {
        let mut setup = Setup::default();
        setup.keys.order = vec![criterion, Key::Snr];
        let mut b = Bench::start(setup);
        // The farther one is the weaker and decoded later.
        let list = b.period(vec![
            cq("DL1AAA", Some(near)).snr(-5),
            cq("DL1BBB", Some(far)).snr(-15),
        ]);
        let (near, far) = (format!("CQ DL1AAA {near}"), format!("CQ DL1BBB {far}"));
        let expected = match is_same_step {
            true => [near, far],
            false => [far, near],
        };
        assert_eq!(order(&list), expected, "{criterion:?}");
    }
}

// In a contest the operator calls for what the contest still lacks: a QSO in the other mode counts as
// worked, one before the contest, without its Contest ID or on another band does not. Otherwise he
// calls for what earns nothing, or passes over what does.
// Proves: TC-063-015
#[test]
fn a_contest_with_an_order_sorts_by_it_and_counts_its_own_qsos_on_the_band_in_either_mode() {
    use Key::*;
    let in_contest = |(callsign, grid): (&str, &str), band, time| {
        let mut record = rec(callsign, Some(band), T0_DATE, time).grid(grid);
        record.contest_id = Some(CONTEST_ADIF_ID.into());
        record
    };
    // A worked station, two callers of which the first brings what was worked, and a station that
    // brings what the second does.
    for (criterion, [worked_one, same, other, like_other]) in [
        (
            NotWorkedBeforeDXCCEntityBand,
            [
                ("DL1AAA", "JN47"),
                ("DL1BBB", "JN47"),
                ("F1BBB", "JN47"),
                ("F1AAA", "JN47"),
            ],
        ),
        (
            NotWorkedBeforeGridBand,
            [
                ("DL1AAA", "JN47"),
                ("DL1BBB", "JN47"),
                ("DL1CCC", "JN48"),
                ("DL1DDD", "JN48"),
            ],
        ),
        (
            NotWorkedBeforeGridFieldBand,
            [
                ("DL1AAA", "JN47"),
                ("DL1BBB", "JN48"),
                ("DL1CCC", "JO48"),
                ("DL1DDD", "JO47"),
            ],
        ),
        (
            NotWorkedBeforeCallsignBand,
            [
                ("DL1AAA", "JN47"),
                ("DL1AAA", "JN47"),
                ("DL1BBB", "JN47"),
                ("DL1BBB", "JN47"),
            ],
        ),
    ] {
        let mut selected = contest(&["20m", "40m"]);
        // A callsign worked on 40m is then a duplicate on 20m too, where it is new.
        selected.duplicate_qso_rule = DuplicateQSORule::PerCallsign;
        selected.ranking_keys.order = vec![criterion];
        let mut without_id = in_contest(like_other, "20m", "113000");
        without_id.contest_id = None;
        let mut b = Bench::start(Setup {
            contest: Some(selected),
            records: vec![
                in_contest(worked_one, "20m", "113000"),
                in_contest(like_other, "20m", "105959"),
                without_id,
            ],
            ..Setup::default()
        });
        b.station(StationAttribute::OperatingMode, |s| {
            s.mode = OperatingMode::Ft4
        });
        let [same_row, other_row] =
            [same, other].map(|(callsign, grid)| format!("HB9BLA {callsign} {grid}"));
        let signals = |snr_of_other| {
            vec![
                calls(same.0, same.1).snr(-10),
                calls(other.0, other.1).snr(snr_of_other),
            ]
        };

        let list = b.period(signals(-20));
        let why = format!("{criterion:?}: worked before the contest or outside it is new");
        assert_eq!(order(&list), [&other_row, &same_row], "{why}");

        b.log(|l| l.records.push(in_contest(like_other, "40m", "113100")));
        let why = format!("{criterion:?}: worked on another band is new on this one");
        assert_eq!(order(&b.last_list()), [&other_row, &same_row], "{why}");

        b.log(|l| l.records.push(in_contest(like_other, "20m", "113200")));
        let list = b.period(signals(0));
        let why = format!(
            "{criterion:?}: both are worked in FT8, so neither is new in FT4, and the one decoded \
             first stays first though he is weaker"
        );
        assert_eq!(order(&list), [&same_row, &other_row], "{why}");
    }

    let mut by_most_wanted = contest(&["20m"]);
    by_most_wanted.ranking_keys.order = vec![MostWanted];
    let mut b = Bench::start(Setup {
        contest: Some(by_most_wanted),
        ..Setup::default()
    });
    let row = |most_wanted_rank, adif_number| MostWantedRow {
        most_wanted_rank,
        adif_number,
    };
    b.settings(SettingsAttribute::MostWantedListInUse, |s| {
        s.most_wanted = Some(MostWantedList {
            date: T0_DATE.into(),
            rows: vec![row(8, 339), row(2, 291)],
        })
    });
    let list = b.period(vec![
        cq("JA1ABC", Some("PM95")).snr(0),
        cq("K1ABC", Some("FN42")),
    ]);
    assert_eq!(order(&list), ["CQ K1ABC FN42", "CQ JA1ABC PM95"]);
    for (r, rank) in list.ranked_messages.iter().zip([2, 8]) {
        let why = r.why.as_deref().unwrap_or_default();
        assert!(
            why.ends_with(&format!("{}{rank}", WhyText::MOST_WANTED_MARK)),
            "the reason names what put him there: {why}"
        );
    }
}

// A wanted contest station must still pass the band and calling restrictions before Auto can choose it.
// Proves: TC-063-015
#[test]
fn contest_wanted_priority_cannot_override_band_or_callability() {
    let mut b = Bench::start(Setup {
        contest: Some(contest(&["20m"])),
        ..Setup::default()
    });
    b.settings(SettingsAttribute::WantedList, |s| {
        s.wanted = vec![wanted("K1ABC")]
    });
    let signals = || {
        vec![
            cq("JA1ABC", Some("PM95")),
            std_fields(token("CQ TEST"), call("K1ABC"), exch_grid("FN42")),
        ]
    };
    let first = b.period(signals());
    assert_eq!(order(&first)[0], "CQ TEST K1ABC FN42");
    assert_eq!(first.ranked_messages[0].result_kind, Some(Kind::Wanted));
    assert_eq!(
        first.ranked_messages[0].why.as_deref(),
        Some("wanted (K1ABC)")
    );
    b.station.borrow_mut().uncallable = Some("K1ABC".into());
    let blocked = b.period(signals());
    assert_eq!(order(&blocked)[0], "CQ JA1ABC PM95");
    let r = &blocked.ranked_messages[1];
    assert_eq!(r.rank, None);
    assert_eq!(r.contest_result, None);
    assert_eq!(r.why.as_deref(), Some("cannot be called"));
    b.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    let off = b.period(signals());
    assert!(off.off_band);
    assert!(off
        .ranked_messages
        .iter()
        .all(|r| r.rank.is_none() && r.contest_result.is_none()));
    assert_eq!(
        ranked(&off, "CQ TEST K1ABC FN42").why.as_deref(),
        Some("band not in the contest")
    );
}

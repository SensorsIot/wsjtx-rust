//! The period order, decisions and display facts through the ports of Ranking.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::qso::{Activity, LeaveReason, Leaving};
use wsjt_rust_ranking::settings::{
    Continent, CountryFile, DXCCEntity, DXCCEntityEntry, DXCCEntityEntryKind, DuplicateQSORule,
    HighlightClass, HighlightEntry, MostWantedList, MostWantedRow, OperatingMode,
    QSOValueCriterion as Key, RankingKeys, RegionKind, WindowKind,
};
use wsjt_rust_ranking::{
    ClearIgnoreList, ClearOperatorAlerts, ContestTally, IgnoreCommand, RankedList, RankedMessage,
    RankingClass as Class, RankingRefusalReason, RankingResultKind as Kind, SettingsAttribute,
    StationAttribute, WhyText,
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

/// This OtherStation calls the shack with its grid locator.
fn calls(from: &str, grid: &str) -> DecodedMessage {
    std_fields(call(SHACK_CALL), call(from), exch_grid(grid))
}

fn ignore(entry: &str) -> IgnoreCommand {
    IgnoreCommand {
        ignore_entry: entry.into(),
        ignore: true,
    }
}

// Who called and has no answer must stand before every CQ, also when he called a period ago or is
// weaker than the strategy allows a CQ to be; else he is forgotten. Among several the strategy
// decides as among all others.
// Proves: TC-097-031
#[test]
fn callers_stand_before_candidates_and_the_strategy_orders_both() {
    const MINIMUM_SNR_DB: i32 = -20;

    let mut setup = Setup::default();
    setup.keys.order = vec![Key::Distance];
    setup.keys.minimum_snr_db = Some(MINIMUM_SNR_DB);
    let mut b = Bench::start(setup);
    b.period(vec![calls("JA1XYZ", "PM95").snr(MINIMUM_SNR_DB - 1)]);
    let list = b.period(vec![
        free_text("HB9BLA 73"),
        cq("F1ABC", Some("JN18")).snr(6),
        cq("DL1ABC", Some("JO62")).snr(2),
        cq("PY1ABC", Some("GG66")).snr(-15),
        cq("K1ABC", Some("FN42")).snr(-19),
        calls("VE1XYZ", "FN84").snr(5),
        calls("DL1XYZ", "JO51").snr(MINIMUM_SNR_DB - 2),
        cq(SHACK_CALL, None).snr(12),
    ]);
    assert_eq!(
        order(&list),
        [
            "HB9BLA JA1XYZ PM95",
            "HB9BLA VE1XYZ FN84",
            "HB9BLA DL1XYZ JO51",
            "CQ PY1ABC GG66",
            "CQ K1ABC FN42",
            "CQ DL1ABC JO62",
            "CQ F1ABC JN18",
            "HB9BLA 73",
            "CQ HB9BLA"
        ],
        "the callers by distance, the farthest first though he called a period before, and the \
         nearest and weakest still before every CQ; then the CQs by distance; what names no \
         OtherStation last, as decoded"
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
    assert_eq!(rows[0].decoded_message.period_start_ms, T0);
    assert_eq!(rows[3].result_kind, Some(Kind::Candidate));
    assert_eq!(rows[3].why.as_deref(), Some("new call on 20m FT8"));
    assert_eq!(rows[7].why.as_deref(), Some("names no other station"));
    assert_eq!(rows[8].why.as_deref(), Some("my own message"));
}

/// A message to another OtherStation.
fn to_another(from: &str, exchange: wsjt_rust_ranking::qso::QSOExchange) -> DecodedMessage {
    std_fields(call("W1AW"), call(from), exchange)
}

/// The rows of a list: what each says, its class and the reason.
fn classes(list: &RankedList) -> Vec<(&str, Option<Class>, &str)> {
    let rows = list.ranked_messages.iter();
    rows.map(|r| {
        let content = r.decoded_message.content.as_str();
        (content, r.ranking_class, r.why.as_deref().unwrap_or("none"))
    })
    .collect()
}

/// Every message with a class has its place from 0, Auto may call classes 0 to 2 alone, and the
/// classes 5 to 7 are grey.
#[track_caller]
fn assert_places_kinds_and_grey(list: &RankedList) {
    for (place, r) in (0..).zip(&list.ranked_messages) {
        let content = &r.decoded_message.content;
        assert_eq!(r.rank, r.ranking_class.map(|_| place), "{content}: place");
        let kind = match r.ranking_class {
            Some(Class::CallsUs) => Some(Kind::CallsOwnCallsign),
            Some(Class::CallsCQ | Class::Finishing) => Some(Kind::Candidate),
            _ => None,
        };
        assert_eq!(r.result_kind, kind, "{content}: whether Auto may call him");
        let is_grey = matches!(
            r.ranking_class,
            Some(Class::Confirmed | Class::NotSuitable | Class::Ignored)
        );
        assert_eq!(r.grey, is_grey, "{content}: grey");
    }
}

// Auto calls by the class: one class wrong, and it calls an OtherStation the operator has worked or
// excluded, or passes over one that calls him. Where several apply the highest counts, but who
// calls us is answered though he is worked or weak, unless he is ignored.
// Proves: TC-097-031
#[test]
fn each_station_gets_the_class_that_describes_it_and_the_highest_of_several_but_a_caller_is_answered(
) {
    const MINIMUM_SNR_DB: i32 = -20;
    const WEAK_DB: i32 = MINIMUM_SNR_DB - 1;

    let mut setup = Setup::default();
    setup.keys.minimum_snr_db = Some(MINIMUM_SNR_DB);
    setup.keys.treat73_as_cq = Some(true);
    let worked = |callsign| rec(callsign, Some("20m"), "20261213", "120000");
    setup.records = vec![
        worked("DL4AAA"),
        worked("DL4BBB"),
        worked("DL4CCC"),
        worked("DL5AAA").confirmed(),
        worked("DL5BBB").confirmed(),
        worked("DL5CCC").confirmed(),
    ];
    let mut b = Bench::start(setup);
    for entry in ["I1AAA", "I2BBB", "I3CCC"] {
        b.ranking.ignore_command(ignore(entry)).unwrap();
    }
    // From the highest class down, so that decoding order alone gives another list.
    let list = b.period(vec![
        free_text("TNX BOB 73 GL"),
        cq(SHACK_CALL, None),
        calls("I1AAA", "JN45").snr(WEAK_DB),
        cq("I2BBB", None),
        to_another("I3CCC", exch_report(-10)),
        cq("DL5CCC", None).snr(WEAK_DB),
        cq("K4AAA", None).snr(WEAK_DB),
        std_fields(token("CQ AS"), call("K4BBB"), exch_blank()),
        cq("DL5BBB", None),
        to_another("DL4CCC", exch_roger("RR73")),
        to_another("DL4BBB", exch_report(-10)),
        cq("DL4AAA", None),
        to_another("K3AAA", exch_report(-10)),
        to_another("K2BBB", exch_roger("73")),
        to_another("K2AAA", exch_roger("RR73")),
        cq("K1AAA", None),
        calls("DL5AAA", "JO51").snr(WEAK_DB),
    ]);
    let (confirmed, worked) = (
        "confirmed: call on 20m FT8",
        "worked before: call on 20m FT8",
    );
    assert_eq!(
        classes(&list),
        [
            ("HB9BLA DL5AAA JO51", Some(Class::CallsUs), "calls my call"),
            ("CQ K1AAA", Some(Class::CallsCQ), "new call on 20m FT8"),
            (
                "W1AW K2BBB 73",
                Some(Class::Finishing),
                "new call on 20m FT8"
            ),
            (
                "W1AW K2AAA RR73",
                Some(Class::Finishing),
                "new call on 20m FT8"
            ),
            ("W1AW K3AAA -10", Some(Class::Wait), "not a CQ"),
            ("W1AW DL4CCC RR73", Some(Class::WorkedBefore), worked),
            ("W1AW DL4BBB -10", Some(Class::WorkedBefore), worked),
            ("CQ DL4AAA", Some(Class::WorkedBefore), worked),
            ("CQ DL5BBB", Some(Class::Confirmed), confirmed),
            ("CQ DL5CCC", Some(Class::NotSuitable), "below min SNR"),
            ("CQ K4AAA", Some(Class::NotSuitable), "below min SNR"),
            (
                "CQ AS K4BBB",
                Some(Class::NotSuitable),
                "CQ AS — not for EU"
            ),
            (
                "HB9BLA I1AAA JN45",
                Some(Class::Ignored),
                "I1AAA is ignored (ignore list)"
            ),
            (
                "CQ I2BBB",
                Some(Class::Ignored),
                "I2BBB is ignored (ignore list)"
            ),
            (
                "W1AW I3CCC -10",
                Some(Class::Ignored),
                "I3CCC is ignored (ignore list)"
            ),
            ("TNX BOB 73 GL", None, "names no other station"),
            ("CQ HB9BLA", None, "my own message"),
        ]
    );
    assert_places_kinds_and_grey(&list);

    let mut contest_log = rec("DL5AAA", Some("20m"), T0_DATE, "113000").grid("JO51");
    contest_log.contest_id = Some(CONTEST_ADIF_ID.into());
    let mut b = Bench::start(Setup {
        contest: Some(contest(&["20m"])),
        records: vec![
            rec("DL4AAA", Some("20m"), "20261213", "120000"),
            contest_log,
        ],
        ..Setup::default()
    });
    let list = b.period(vec![
        cq("DL5AAA", Some("JO51")),
        to_another("K3AAA", exch_report(-10)),
        to_another("K2AAA", exch_roger("RR73")),
        cq("DL4AAA", Some("JO51")).snr(TEST_MINIMUM_SNR_DB),
    ]);
    let in_contest: Vec<_> = classes(&list).iter().map(|row| (row.0, row.1)).collect();
    assert_eq!(
        in_contest,
        [
            ("CQ DL4AAA JO51", Some(Class::CallsCQ)),
            ("W1AW K2AAA RR73", Some(Class::Finishing)),
            ("W1AW K3AAA -10", Some(Class::Wait)),
            ("CQ DL5AAA JO51", Some(Class::Confirmed)),
        ],
        "in a contest who was worked before it is called, whoever ends his QSO too, and the \
         DuplicateQSO is the confirmed one"
    );
    assert_places_kinds_and_grey(&list);
}

/// A criterion of the settings crate as ranking writes it.
fn key_of(criterion: wsjt_rust_settings::QSOValueCriterion) -> Key {
    use Key::*;
    let all = [
        MostWanted,
        NotWorkedBeforeDXCCEntity,
        NotWorkedBeforeDXCCEntityBand,
        NotWorkedBeforeCallsignBand,
        NotWorkedBeforeGridBand,
        NotWorkedBeforeGridFieldBand,
        CqDirectives,
        Snr,
        Distance,
        DistanceSteps3000Km,
        DistanceSteps500Km,
    ];
    let name = format!("{criterion:?}");
    let found = all.into_iter().find(|key| format!("{key:?}") == name);
    found.unwrap_or_else(|| panic!("a delivered order has {name}"))
}

// The operator chooses a delivered strategy for the order it gives: with another one Auto calls first
// whom he does not want first. And of two alike the one decoded earlier goes first.
// Proves: TC-097-031
#[test]
fn each_delivered_strategy_sorts_the_same_messages_by_its_own_criteria() {
    const FAR: &str = "CQ JA1ABC PM95";
    const RARE: &str = "CQ K1ABC FN42";
    const PARK: &str = "CQ POTA DL1ABC JO51";
    const STRONG: &str = "CQ DL2ABC JO51";
    const AS_STRONG_BUT_LATER: &str = "CQ DL3ABC JO51";
    let park = std_fields(token("CQ POTA"), call("DL1ABC"), exch_grid("JO51"));
    let messages = [
        cq("K1ABC", Some("FN42")).snr(-14),
        park.snr(-12),
        cq("DL2ABC", Some("JO51")).snr(5),
        cq("JA1ABC", Some("PM95")).snr(-10),
        cq("DL3ABC", Some("JO51")).snr(5),
    ];
    // Germany is worked here, the United States and Japan on another band alone.
    let records = [("DL9ABC", "20m"), ("W1AW", "40m"), ("JA9ABC", "40m")];
    let expected = [
        ("Default", [FAR, RARE, STRONG, AS_STRONG_BUT_LATER, PARK]),
        (
            "New DXCC on Band and Mode",
            [RARE, FAR, STRONG, AS_STRONG_BUT_LATER, PARK],
        ),
        ("POTA/SOTA", [PARK, STRONG, AS_STRONG_BUT_LATER, FAR, RARE]),
    ];
    let delivered = wsjt_rust_settings::builtin_operating_strategies();
    let names: Vec<_> = delivered.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, expected.map(|(name, _)| name));
    for (strategy, (name, sorted)) in delivered.iter().zip(expected) {
        let mut b = Bench::start(setup_of(strategy, &records));
        b.settings(SettingsAttribute::MostWantedListInUse, |s| {
            s.most_wanted = Some(most_wanted(&[(8, 339), (2, 291)]))
        });
        assert_eq!(order(&b.period(messages.to_vec())), sorted, "{name}");
    }
}

/// The criteria of a delivered strategy, over a log with these callsigns, each on its band.
fn setup_of(
    strategy: &wsjt_rust_settings::OperatingStrategy,
    worked: &[(&str, &'static str)],
) -> Setup {
    let shipped = &strategy.ranking_keys;
    let mut setup = Setup::default();
    setup.keys.order = shipped.order.iter().copied().map(key_of).collect();
    setup.keys.cq_directives.included = shipped.cq_directives.included.clone();
    let records = worked.iter();
    setup.records = records
        .map(|(callsign, band)| rec(callsign, Some(band), T0_DATE, "110000"))
        .collect();
    setup
}

// The operator wants a new DXCC entity before anything else under Default, and next one that is new on
// this band: else Auto spends the opening on a far and strong OtherStation of a country he has.
// Proves: TC-097-031
#[test]
fn under_default_a_never_worked_entity_precedes_one_new_on_the_band_and_that_a_farther_worked_one()
{
    const NEVER_WORKED: &str = "CQ DL1ABC JO51";
    const NEW_ON_BAND: &str = "CQ K1ABC FN42";
    const WORKED_HERE: &str = "CQ JA1ABC PM95";
    let delivered = wsjt_rust_settings::builtin_operating_strategies();
    let default = delivered.iter().find(|s| s.name == "Default");
    let default = default.expect("Default is delivered");
    let mut b = Bench::start(setup_of(default, &[("W1AW", "40m"), ("JA9ABC", "20m")]));
    // By distance, signal and decoding alike they stand the other way round.
    let list = b.period(vec![
        cq("JA1ABC", Some("PM95")).snr(5),
        cq("K1ABC", Some("FN42")).snr(-5),
        cq("DL1ABC", Some("JO51")).snr(-15),
    ]);
    assert_eq!(
        order(&list),
        [NEVER_WORKED, NEW_ON_BAND, WORKED_HERE],
        "the DXCC entity never worked, the one worked on 40 m alone, the one worked on 20 m"
    );
    for content in [NEVER_WORKED, NEW_ON_BAND, WORKED_HERE] {
        let class = class_of(&list, content);
        assert_eq!(
            class,
            Some(Class::CallsCQ),
            "{content}: its callsign is new"
        );
    }
}

/// A MostWantedList of these ranks and ADIF numbers.
fn most_wanted(rows: &[(u32, u32)]) -> MostWantedList {
    let row = |&(most_wanted_rank, adif_number): &(u32, u32)| MostWantedRow {
        most_wanted_rank,
        adif_number,
    };
    MostWantedList {
        date: T0_DATE.into(),
        rows: rows.iter().map(row).collect(),
    }
}

// In each contest the operator calls first what earns most by its rules: with the order of another
// contest he loses points and multipliers.
// Proves: TC-063-015
#[test]
fn each_delivered_contest_sorts_the_same_messages_by_its_own_criteria() {
    const STRONG: &str = "CQ DL1ABC JO51";
    const NEW_SQUARE: &str = "CQ DL2ABC JO62";
    const AS_GOOD_BUT_LATER: &str = "CQ DL3ABC JO62";
    const NEW_FIELD: &str = "CQ F1ABC JN18";
    const FAR: &str = "CQ K1ABC FN42";
    const FARTHEST: &str = "CQ JA1ABC PM95";
    let messages = [
        cq("JA1ABC", Some("PM95")).snr(-15),
        cq("K1ABC", Some("FN42")).snr(-20),
        cq("F1ABC", Some("JN18")).snr(-8),
        cq("DL2ABC", Some("JO62")).snr(-5),
        cq("DL1ABC", Some("JO51")).snr(10),
        cq("DL3ABC", Some("JO62")).snr(-5),
    ];
    let by_square = [
        NEW_SQUARE,
        AS_GOOD_BUT_LATER,
        NEW_FIELD,
        FAR,
        STRONG,
        FARTHEST,
    ];
    let by_distance = [
        FAR,
        NEW_SQUARE,
        AS_GOOD_BUT_LATER,
        NEW_FIELD,
        FARTHEST,
        STRONG,
    ];
    let expected = [
        (
            "WW Digi",
            [
                FAR,
                NEW_FIELD,
                FARTHEST,
                STRONG,
                NEW_SQUARE,
                AS_GOOD_BUT_LATER,
            ],
        ),
        (
            "ARRL Digi",
            [
                FARTHEST,
                FAR,
                NEW_SQUARE,
                AS_GOOD_BUT_LATER,
                STRONG,
                NEW_FIELD,
            ],
        ),
        (
            "ARRL Field Day",
            [
                STRONG,
                NEW_SQUARE,
                AS_GOOD_BUT_LATER,
                NEW_FIELD,
                FARTHEST,
                FAR,
            ],
        ),
        ("ARRL January VHF", by_square),
        ("ARRL June VHF", by_square),
        ("ARRL September VHF", by_square),
        ("IARU R1 50 MHz MGM", by_distance),
        ("IARU R1 70 MHz MGM", by_distance),
        ("FT8 Activity", by_square),
    ];
    let delivered = wsjt_rust_settings::contest_table();
    let names: Vec<_> = delivered.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, expected.map(|(name, _)| name));
    for (shipped, (name, sorted)) in delivered.iter().zip(expected) {
        let band = shipped.bands[0].as_str();
        let mut selected = contest(&[band]);
        selected.ranking_keys.order = shipped
            .ranking_keys
            .order
            .iter()
            .copied()
            .map(key_of)
            .collect();
        // The squares JO51 and PM95 are worked in the contest.
        let in_contest = |callsign, grid| {
            let mut record = rec(callsign, Some(band), T0_DATE, "113000").grid(grid);
            record.contest_id = Some(CONTEST_ADIF_ID.into());
            record
        };
        let mut b = Bench::start(Setup {
            contest: Some(selected),
            records: vec![in_contest("DL9ABC", "JO51"), in_contest("JA9ABC", "PM95")],
            band: Some(band.into()),
            ..Setup::default()
        });
        assert_eq!(order(&b.period(messages.to_vec())), sorted, "{name}");
    }
}

// What the operator selects in "CQ directives", "DXCC entities", "States" and "Region" goes first,
// before a stronger OtherStation; and the others stay to be called. Where he has selected nothing,
// the criterion below decides, or it would be lost unseen.
// Proves: TC-097-031
#[test]
fn each_criterion_with_a_setting_puts_what_is_selected_first_and_nobody_where_nothing_is() {
    let entry = |kind, value: &str| DXCCEntityEntry {
        kind,
        value: value.into(),
    };
    let park = || std_fields(token("CQ POTA"), call("K1ABC"), exch_blank());
    type Selects = Box<dyn Fn(&mut RankingKeys)>;
    // Each with the message selected and a stronger and earlier one that is not.
    let rows: Vec<(Key, Selects, DecodedMessage, DecodedMessage)> = vec![
        (
            Key::CqDirectives,
            Box::new(|keys| keys.cq_directives.included = vec!["SOTA".into(), "POTA".into()]),
            park(),
            cq("DL1ABC", None),
        ),
        (
            Key::DxccEntities,
            Box::new(move |keys| {
                keys.dxcc_entities.included = vec![entry(DXCCEntityEntryKind::Prefix, "JA")]
            }),
            cq("JA1ABC", None),
            cq("DL1ABC", None),
        ),
        (
            Key::DxccEntities,
            Box::new(move |keys| {
                let japan = entry(DXCCEntityEntryKind::DxccEntity, "Japan");
                keys.dxcc_entities.included = vec![japan]
            }),
            cq("JA1ABC", None),
            cq("DL1ABC", None),
        ),
        (
            Key::States,
            Box::new(|keys| keys.states.included = vec!["CT".into(), "MA".into()]),
            cq("K1ABC", None),
            cq("K2ABC", None),
        ),
        (
            Key::Region,
            Box::new(|keys| keys.region = Some(RegionKind::Dx)),
            cq("K1ABC", None),
            cq("DL1ABC", None),
        ),
        (
            Key::Region,
            Box::new(|keys| {
                keys.region = Some(RegionKind::Selected);
                keys.region_continents = vec![Continent::Sa, Continent::As];
            }),
            cq("JA1ABC", None),
            cq("K1ABC", None),
        ),
    ];
    for (criterion, selects, selected, other) in rows {
        let contents = [&selected, &other].map(|message| message.content.clone());
        let signals = || {
            vec![
                other.clone().snr(5),
                selected.clone().snr(-15),
                // Of both the state is known.
                state_sent("K1ABC", "MA"),
                state_sent("K2ABC", "NY"),
            ]
        };
        let mut setup = Setup::default();
        setup.keys.order = vec![criterion, Key::Snr];
        let list = Bench::start(setup.clone()).period(signals());
        let [selected, other] = contents.each_ref().map(String::as_str);
        assert_eq!(
            cqs(&list),
            [other, selected],
            "{criterion:?}: none selected"
        );

        selects(&mut setup.keys);
        let list = Bench::start(setup).period(signals());
        assert_eq!(cqs(&list), [selected, other], "{criterion:?}");
        for content in [selected, other] {
            let class = class_of(&list, content);
            assert_eq!(class, Some(Class::CallsCQ), "{criterion:?}: {content}");
        }
    }
}

// The operator's first criterion must decide even when a stronger OtherStation was decoded earlier,
// alike among the OtherStations that call the shack and among the others; else his strategy counts
// for nothing as soon as several call.
// Proves: TC-097-031
#[test]
fn strategy_keys_break_ties_in_the_chosen_sequence() {
    let mut setup = Setup::default();
    setup.keys.order = vec![
        Key::HearsUs,
        Key::MostWanted,
        Key::DistanceSteps3000Km,
        Key::Snr,
    ];
    let mut b = Bench::start(setup);
    b.settings(SettingsAttribute::MostWantedListInUse, |s| {
        s.most_wanted = Some(most_wanted(&[(8, 339), (2, 291)]))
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
            "CQ PY1ABC GG66",
            "CQ F1ABC",
            "CQ DL2AAA JO51",
            "CQ DL1AAA"
        ]
    );
    let most_wanted_rank = 2;
    assert_eq!(
        first.ranked_messages[0].why,
        Some(format!(
            "new call on 20m FT8 · Most Wanted #{most_wanted_rank}"
        ))
    );
    b.band_picture.borrow_mut().spots = true;
    let next = b.period(signals());
    assert_eq!(
        order(&next),
        [
            "CQ DL1AAA",
            "CQ K1ABC",
            "CQ JA1ABC",
            "CQ PY1ABC GG66",
            "CQ F1ABC",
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

// A real CQ must stay ahead of a stronger OtherStation that only ends its QSO, or Auto calls one
// that may be gone; and after RRR the QSO still goes on.
// Proves: TC-097-031
#[test]
fn cq_precedes_signoffs_and_rrr_is_no_signoff() {
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    setup.keys.order = vec![Key::Snr];
    let mut b = Bench::start(setup);
    let first = b.period(vec![
        std_fields(call("W1AW"), call("K1ABC"), exch_roger("RR73")).snr(4),
        std_fields(call("W1AW"), call("K2ABC"), exch_roger("73")).snr(5),
        std_fields(call("W1AW"), call("K3ABC"), exch_roger("RRR")),
        cq("DL1ABC", None).snr(-21),
    ]);
    assert_eq!(
        order(&first),
        [
            "CQ DL1ABC",
            "W1AW K2ABC 73",
            "W1AW K1ABC RR73",
            "W1AW K3ABC RRR"
        ]
    );
    let class = |place: usize| first.ranked_messages[place].ranking_class;
    assert_eq!(class(2), Some(Class::Finishing));
    assert_eq!(class(3), Some(Class::Wait));
    assert_eq!(first.ranked_messages[3].why.as_deref(), Some("not a CQ"));
}

// An ignored OtherStation must never displace a usable CQ or ring, even when he calls us.
// Proves: TC-042-009
#[test]
fn ignored_calls_and_directed_cqs_stay_out_under_both_selections() {
    for selection in [None, Some(contest(&["20m"]))] {
        let mut b = Bench::start(Setup {
            contest: selection,
            ..Setup::default()
        });
        for pattern in ["K?A*", "K*B*", "K1ABC"] {
            b.ranking.ignore_command(ignore(pattern)).unwrap();
        }
        b.own_station.borrow_mut().uncallable = Some("JA1XYZ".into());
        let list = b.period(vec![
            report("K1ABC"),
            std_fields(token("CQ AS"), call("K2ABC"), exch_blank()),
            report("JA1XYZ"),
            cq("DL1ABC", Some("JO51")),
        ]);
        assert_eq!(order(&list)[0], "CQ DL1ABC JO51");
        assert_eq!(list.ranked_messages[0].rank, Some(0));
        assert_places_kinds_and_grey(&list);
        for r in &list.ranked_messages[1..] {
            let content = &r.decoded_message.content;
            assert_eq!(r.ranking_class, Some(Class::Ignored), "{content}");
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
/// of its OtherStations, or he cannot take it off by the name he sees.
// Proves: TC-042-009
#[test]
fn turkey_put_on_by_either_of_its_names_stands_once_and_ignores_both_parts_until_taken_off() {
    const NAMES: [&str; 2] = ["Turkey", "AS Turkey"];
    const OTHER_STATIONS: [(&str, &str); 2] = [("CQ TA2ABC", "AS Turkey"), ("CQ TA1ABC", "Turkey")];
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
            for (content, shown_name) in OTHER_STATIONS {
                let row = ranked(&list, content);
                let country = row.dxcc_entity.as_ref().expect("its country");
                assert_eq!(country.shown_name, shown_name, "{run}");
                assert_eq!(country.ignore_entry, "Turkey", "{run}: {shown_name}");
                let class = row.ranking_class;
                assert_eq!(class, Some(Class::Ignored), "{run}: {content}");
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
            for (content, _) in OTHER_STATIONS {
                let class = class_of(&list, content);
                assert_eq!(class, Some(Class::CallsCQ), "{run}: {content} again");
            }
        }
    }
}

/// The field of the list gives capitals, and ITALY has the form of a callsign too. Else the entry
/// ignores nobody, or an OtherStation in Sicily, which counts as Italy, slips through.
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
            let class = row.ranking_class;
            assert_eq!(class, Some(Class::Ignored), "{given}: {content}");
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
    b.own_station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    b.own_station(StationAttribute::AutoOn, |s| s.auto = true);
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
    let class = |b: &mut Bench| b.period(vec![report("K0ABC")]).ranked_messages[0].ranking_class;
    assert_eq!(class(&mut b), Some(Class::Ignored));
    b.own_station(StationAttribute::AutoOn, |s| s.auto = false);
    b.ranking.clear_ignore_list(ClearIgnoreList).unwrap();
    assert_eq!(class(&mut b), Some(Class::CallsUs));
}

// An OtherStation just left must not be called on its next CQ, but one that calls the shack and
// waits must not be held back by the pause; and the pause must end when it says, or the
// OtherStation stays lost.
// Proves: TC-097-032
#[test]
fn a_station_halted_or_given_up_waits_10_minutes_to_the_exact_boundary_unless_it_calls_us() {
    const WAIT_MS: i64 = 10 * 60_000;
    const CQ: &str = "CQ K1ABC";
    for reason in [
        LeaveReason::HaltQsoGiven,
        LeaveReason::Repetitions,
        LeaveReason::TxChangesUsed,
    ] {
        let class_now = |b: &mut Bench| class_of(&b.period(vec![cq("K1ABC", None)]), CQ);
        let mut b = Bench::new();
        begin_with(&mut b, "K1ABC");
        let first = b.period(vec![cq("K1ABC", None), cq("DL1ABC", None)]);
        assert_eq!(order(&first)[0], CQ);
        end_with_left(&mut b, Some(("K1ABC", reason)));
        let again = b.last_list();
        assert_eq!(order(&again), ["CQ DL1ABC", CQ], "{reason:?}");
        assert_eq!(class_of(&again, CQ), Some(Class::Wait), "{reason:?}");
        assert_eq!(ranked(&again, CQ).why.as_deref(), Some("retry pause"));
        let ends: Vec<_> = b.ranking.retry_pauses().iter().map(|p| p.end_ms).collect();
        assert_eq!(ends, [T0 + WAIT_MS], "{reason:?}: the end is shown");

        let repeat = b.period(vec![cq("K1ABC", None), calls("K1ABC", "FN42")]);
        assert_eq!(order(&repeat), ["HB9BLA K1ABC FN42", CQ], "{reason:?}");
        let caller = &repeat.ranked_messages[0];
        assert_eq!(caller.ranking_class, Some(Class::CallsUs), "{reason:?}");
        assert_eq!(class_of(&repeat, CQ), Some(Class::Wait), "{reason:?}");
        b.answered("K1ABC");

        b.own_station(StationAttribute::OperatingMode, |s| {
            s.mode = OperatingMode::Ft4
        });
        assert_eq!(class_now(&mut b), Some(Class::CallsCQ), "not in FT4");
        b.own_station(StationAttribute::OperatingMode, |s| {
            s.mode = OperatingMode::Ft8
        });
        b.period_start = T0 + WAIT_MS - PERIOD_MS;
        assert_eq!(class_now(&mut b), Some(Class::Wait), "the last period");
        assert_eq!(class_now(&mut b), Some(Class::CallsCQ), "10 minutes later");
        assert!(b.ranking.retry_pauses().is_empty());
    }
}

/// The QSO with this OtherStation begins.
fn begin_with(b: &mut Bench, callsign: &str) {
    b.own_station(StationAttribute::OtherCallsign, |s| {
        s.other = Some(callsign.into());
        s.left = None;
    });
}

/// The QSO ends; the OtherStation left by it with the reason, or none.
fn end_with_left(b: &mut Bench, left: Option<(&str, LeaveReason)>) {
    b.own_station(StationAttribute::OtherCallsign, |s| {
        s.other = None;
        s.left = left.map(|(other_callsign, leave_reason)| Leaving {
            other_callsign: other_callsign.into(),
            leave_reason,
        });
    });
}

// Who works somebody else is not disturbed, but was not called in vain either: called once it is free,
// else a rare OtherStation is lost for 10 minutes. The same holds for a QSO that ended in any other
// way.
// Proves: TC-097-032
#[test]
fn a_station_left_as_it_works_another_or_after_another_end_is_called_at_its_next_cq() {
    for left in [Some(("K1ABC", LeaveReason::WorksAnother)), None] {
        let mut b = Bench::new();
        begin_with(&mut b, "K1ABC");
        let works_another = || vec![to_another("K1ABC", exch_report(-10))];
        b.period(works_another());
        end_with_left(&mut b, left);
        assert!(b.ranking.retry_pauses().is_empty(), "{left:?}");
        let busy = b.period(works_another());
        let row = &busy.ranked_messages[0];
        assert_eq!(row.ranking_class, Some(Class::Wait), "{left:?}");
        assert_eq!(row.why.as_deref(), Some("not a CQ"), "{left:?}");
        let free = b.period(vec![cq("K1ABC", None)]);
        let class = class_of(&free, "CQ K1ABC");
        assert_eq!(class, Some(Class::CallsCQ), "{left:?}");
    }
}

// An OtherStation just worked must not be called on its CQ, or Auto works it again and again; but
// one who waits for an answer gets it, and leaves the top as soon as he has it. The Hound must miss
// no answer of the Fox.
// Proves: TC-097-032
#[test]
fn who_waits_calls_us_though_worked_until_he_is_answered_and_for_the_hound_all_but_rr73_and_73() {
    let setup = Setup {
        records: vec![rec("K1ABC", Some("20m"), T0_DATE, "115900")],
        ..Setup::default()
    };
    let mut b = Bench::start(setup);
    let end = |from, word| std_fields(call(SHACK_CALL), call(from), exch_roger(word));
    let list = b.period(vec![
        cq("K1ABC", None),
        end("K1ABC", "RR73"),
        end("DL1ABC", "73"),
        end("JA1ABC", "RR73"),
    ]);
    assert_eq!(
        classes(&list),
        [
            ("HB9BLA K1ABC RR73", Some(Class::CallsUs), "calls my call"),
            ("HB9BLA JA1ABC RR73", Some(Class::CallsUs), "calls my call"),
            ("HB9BLA DL1ABC 73", Some(Class::Wait), "not a CQ"),
            (
                "CQ K1ABC",
                Some(Class::WorkedBefore),
                "worked before: call on 20m FT8"
            ),
        ]
    );
    let before = b.lists().len();
    b.answered("K1ABC");
    assert_eq!(b.lists().len(), before + 1, "the period is given again");
    let again = b.last_list();
    assert_eq!(order(&again)[0], "HB9BLA JA1ABC RR73");
    assert_eq!(
        class_of(&again, "HB9BLA K1ABC RR73"),
        Some(Class::WorkedBefore)
    );
    {
        let mut own_station = b.own_station.borrow_mut();
        own_station.waiting.clear();
        own_station.activity = Activity::Hound;
    }
    let hound = b.period(vec![
        end("JA1ABC", "RR73"),
        end("JA2ABC", "73"),
        end("JA3ABC", "RRR"),
        report("K1ABC"),
        calls("JA4ABC", "PM95"),
        dxpedition("W1AW", SHACK_CALL, "KH1/KH7Z", -12),
    ]);
    const FOX: &str = "W1AW RR73; HB9BLA <KH1/KH7Z> -12";
    let sorted: Vec<_> = classes(&hound).iter().map(|row| (row.0, row.1)).collect();
    assert_eq!(
        sorted,
        [
            ("HB9BLA JA3ABC RRR", Some(Class::CallsUs)),
            ("HB9BLA K1ABC -10", Some(Class::CallsUs)),
            ("HB9BLA JA4ABC PM95", Some(Class::CallsUs)),
            (FOX, Some(Class::CallsUs)),
            ("HB9BLA JA1ABC RR73", Some(Class::Wait)),
            ("HB9BLA JA2ABC 73", Some(Class::Wait)),
            (FOX, Some(Class::Wait)),
        ]
    );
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
    assert_eq!((own.ranking_class, own.grey), (None, false));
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
    let class = |list: &RankedList| list.ranked_messages[0].ranking_class;
    assert_eq!(class(&accepted), Some(Class::CallsCQ));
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
    assert_eq!(class(&excluded), Some(Class::NotSuitable));
    assert_eq!(excluded.ranked_messages[0].why, grey.why);
    b.settings(SettingsAttribute::OperatingStrategies, |s| {
        s.operating_strategies[0]
            .ranking_keys
            .cq_directives
            .included
            .push("DX".into())
    });
    assert_eq!(class(&b.period(vec![dx()])), Some(Class::CallsCQ));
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
    let class = |r: &RankedMessage| r.ranking_class;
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
    assert_eq!(
        class(message),
        class(ranked(list, content)),
        "{content}: the message and its row in the list have one class"
    );
    seen(message)
}

// Green must mean a CQ worth a call: the operator would call OtherStations he has worked, or answer
// a CQ meant for others, and would miss one he may work again. One worked and not confirmed is
// neither green nor grey: he can still be called by hand for the confirmation.
// Proves: TC-055-013
#[test]
fn only_a_cq_worth_a_call_is_green_as_log_band_continent_and_minimum_snr_change() {
    const K1ABC: &str = "CQ K1ABC FN42";
    const K2ABC: &str = "CQ K2ABC FN42";
    const DL1ABC: &str = "CQ DL1ABC JO51";
    const FOR_EU: &str = "CQ EU JA1ABC PM95";
    const FOR_NA: &str = "CQ NA JA1ABC PM95";
    let from_japan = |to| std_fields(token(to), call("JA1ABC"), exch_grid("PM95"));

    // Continent, zone and country of every OtherStation are worked: only the class cq can colour a
    // CQ.
    let before = |callsign, band| rec(callsign, Some(band), "20261213", "120000").confirmed();
    let mut b = Bench::start(Setup {
        records: vec![
            before("W1AW", "20m"),
            before("W1AW", "40m"),
            before("JA2ABC", "20m"),
            before("DL1ABC", "20m"),
        ],
        ..Setup::default()
    });
    let green = (Some(cq_green(&strategy_highlights())), None);
    let grey = |why: &str| (None, Some(why.to_string()));
    let confirmed = grey("confirmed: call on 20m FT8");
    let worked = (None, None);

    let first = b.period(vec![
        cq("K1ABC", Some("FN42")),
        from_japan("CQ EU"),
        from_japan("CQ NA"),
        cq("DL1ABC", Some("JO51")),
    ]);
    assert_eq!(shown(&b, K1ABC), green, "not worked yet");
    assert_eq!(class_of(&first, K1ABC), Some(Class::CallsCQ));
    assert_eq!(shown(&b, FOR_EU), green, "a CQ for our own continent");
    assert_eq!(class_of(&first, FOR_EU), Some(Class::CallsCQ));
    assert_eq!(shown(&b, FOR_NA), grey("CQ NA — not for EU"));
    assert_eq!(class_of(&first, FOR_NA), Some(Class::NotSuitable));
    assert_eq!(shown(&b, DL1ABC), confirmed, "worked and confirmed");
    assert_eq!(class_of(&first, DL1ABC), Some(Class::Confirmed));

    // The QSO with K1ABC, who calls CQ once more before it is in the log.
    begin_with(&mut b, "K1ABC");
    b.give(cq("K1ABC", Some("FN42")));
    b.log(|l| {
        l.records
            .push(rec("K1ABC", Some("20m"), T0_DATE, "120000").grid("FN42"))
    });
    assert_eq!(shown(&b, K1ABC), worked, "his QSO is in the log");
    end_with_left(&mut b, None);
    assert_eq!(shown(&b, K1ABC), worked, "the QSO has ended");
    b.end_period();

    let next = b.period(vec![cq("K1ABC", Some("FN42"))]);
    assert_eq!(shown(&b, K1ABC), worked, "his next CQ");
    assert_eq!(class_of(&next, K1ABC), Some(Class::WorkedBefore));

    b.own_station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    b.period(vec![cq("K1ABC", Some("FN42"))]);
    assert_eq!(shown(&b, K1ABC), green, "not worked on 40m");

    b.own_station(StationAttribute::Band, |s| s.band = Some("20m".into()));
    let both = || vec![cq("K2ABC", Some("FN42")), cq("DL1ABC", Some("JO51"))];
    b.period(both());
    assert_eq!(shown(&b, K2ABC), green, "not worked yet");

    // Changed together with the colours, so that the latest period is ranked again at once: before
    // and after the next period no CQ is grey and green, or neither.
    for (minimum_snr_db, background) in [(0, "#AABBCC"), (TEST_MINIMUM_SNR_DB, "#BBCCDD")] {
        let edited = (background.to_string(), HighlightClass::Cq);
        b.settings(SettingsAttribute::OperatingStrategies, |s| {
            let strategy = &mut s.operating_strategies[0];
            strategy.ranking_keys.minimum_snr_db = Some(minimum_snr_db);
            for entry in &mut strategy.highlights {
                if entry.highlight_class == HighlightClass::Cq {
                    entry.background = background.into();
                }
            }
        });
        for content in [K2ABC, DL1ABC] {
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
        let expected = if minimum_snr_db == 0 {
            grey("below min SNR")
        } else {
            (Some(edited), None)
        };
        assert_eq!(shown(&b, K2ABC), expected, "minimum {minimum_snr_db} dB");
    }
}

// A colour says that the OtherStation can be called. That of a sign-off which only a later message
// of the period makes worth a call must reach both displays, or the operator misses him; and after
// a QSO is logged no row may keep a colour that its list denies.
// Proves: TC-055-013
#[test]
fn a_us_state_sent_later_colours_the_row_in_both_displays_and_it_stays_so_after_a_qso() {
    const SIGN_OFF: &str = "W1AW K1ABC RR73";
    const W9XYZ: &str = "CQ W9XYZ EN52";
    let mut setup = Setup::default();
    setup.keys.treat73_as_cq = Some(true);
    setup.keys.order = vec![Key::NotWorkedBeforeUSState];
    let mut b = Bench::start(setup);

    b.give(std_fields(call("W1AW"), call("K1ABC"), exch_roger("RR73")));
    b.give(cq("W9XYZ", Some("EN52")));
    let alone = b.out.borrow().rx_messages[0].clone();
    assert_eq!((alone.highlight, alone.grey), (None, false), "no state yet");
    b.give(state_sent("K1ABC", "MA"));
    b.give(state_sent("W9XYZ", "WI"));
    let list = b.end_period();
    assert_eq!(class_of(&list, SIGN_OFF), Some(Class::Finishing));
    let (colour, grey) = shown(&b, SIGN_OFF);
    assert!(colour.is_some(), "worth a call by the state sent later");
    assert_eq!(grey, None);
    let (colour, grey) = shown(&b, W9XYZ);
    assert!(colour.is_some(), "his CQ too");
    assert_eq!(grey, None);

    b.log(|l| {
        let mut qso = rec("K1ABC", Some("20m"), T0_DATE, "120000").grid("FN42");
        qso.state = Some("MA".into());
        l.records.push(qso)
    });
    assert_eq!(
        class_of(&b.last_list(), SIGN_OFF),
        Some(Class::WorkedBefore)
    );
    assert_eq!(shown(&b, SIGN_OFF), (None, None), "his QSO is in the log");
    let (colour, grey) = shown(&b, W9XYZ);
    assert!(colour.is_some(), "the OtherStation can still be called");
    assert_eq!(grey, None);
}

// A QSO outside today's window must still look worked when an OtherStation is eligible again.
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
    assert_eq!(r.ranking_class, Some(Class::CallsCQ));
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
    assert_eq!(
        updated.ranked_messages[0].ranking_class,
        Some(Class::WorkedBefore)
    );
    let out = b.out.borrow();
    assert_eq!(out.rx_messages, out.band_activity_messages);
    let last = out.rx_messages.last().unwrap();
    assert!(last.flags.is_empty());
    assert_eq!(colour(last), colour(&updated.ranked_messages[0]));
    assert_ne!(colour(last), colour(&next.ranked_messages[0]));
}

/// The test contest with the criteria of WW Digi, whose rules it has: a new Multiplier, more points,
/// then the stronger one.
fn contest_by_multiplier() -> wsjt_rust_ranking::settings::Contest {
    let mut contest = contest(&["20m"]);
    contest.ranking_keys.order = vec![
        Key::NotWorkedBeforeGridFieldBand,
        Key::DistanceSteps3000Km,
        Key::Snr,
    ];
    contest
}

// A new multiplier can be worth more than a louder distant OtherStation and must stand out on the
// page, while a duplicate, which counts nothing, must not look worth a call. The OtherStations that
// call the shack stand in the same order, and there the duplicate gets his answer too.
// Proves: TC-063-015
#[test]
fn contest_orders_multipliers_points_signal_and_decode_and_marks_duplicates() {
    let mut setup = Setup {
        contest: Some(contest_by_multiplier()),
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
    assert_eq!(rows[7].ranking_class, Some(Class::Confirmed));
    assert_eq!(rows[7].why.as_deref(), Some("dupe"));
    assert!(rows[7].contest_result.unwrap().duplicate_qso);
    let green = cq_green(&contest_highlights());
    let (counts, duplicate) = ("CQ JA2ABC PM96", "CQ JA1ABC PM95");
    assert_eq!(shown(&b, counts), (Some(green), None));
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
            "HB9BLA K3ABC FN42",
            "HB9BLA JA3ABC PM95",
            "HB9BLA HL2ABC PM37",
            "HB9BLA HL3ABC PM37",
            "HB9BLA HL1ABC PM37",
            "HB9BLA DL3ABC JO51",
            "CQ W1AW FN42",
            "CQ JA2ABC PM96"
        ],
        "of the callers the new Multiplier, more points, the stronger one and last the duplicate, \
         then the others by their worth"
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
            "calls my call · new multiplier · 3 points",
            "calls my call · 4 points",
            "calls my call · 3 points",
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
    let is_duplicate = |r: &RankedMessage| r.ranking_class == Some(Class::Confirmed);
    assert!(revised.ranked_messages.iter().all(is_duplicate));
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
    b.own_station(StationAttribute::AutoOn, |s| s.auto = true);
    assert_eq!(
        b.ranking
            .clear_operator_alerts(ClearOperatorAlerts)
            .unwrap_err()
            .refusal_reason,
        RankingRefusalReason::AutoIsOn
    );
    assert_eq!(b.ranking.operator_alert_history().len(), 1);
    b.own_station(StationAttribute::AutoOn, |s| s.auto = false);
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
    b.own_station(StationAttribute::OtherCallsign, |s| {
        s.waiting.clear();
        s.other = Some("K1ABC".into())
    });
    b.period(vec![report("K1ABC")]);
    assert_eq!(b.ranking.operator_alert_history().len(), 3);
    for n in 0..100 {
        let letter = char::from(b'A' + n % 10);
        b.period(vec![cq(&format!("JA{}{letter}BC", n / 10), None)]);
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
    setup.keys.order = vec![
        Key::NotWorkedBeforeDXCCEntity,
        Key::NotWorkedBeforeDXCCEntityBand,
        Key::Snr,
    ];
    let mut b = Bench::start(setup);
    let first = b.period(vec![cq("K1ABC", None).snr(2), cq("JA1ABC", None).snr(-9)]);
    assert_eq!(order(&first), ["CQ K1ABC", "CQ JA1ABC"]);
    assert_eq!(first.ranked_messages[0].why.as_deref(), Some("new DXCC"));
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
    b.own_station(StationAttribute::OperatingMode, |s| {
        s.mode = OperatingMode::Ft4
    });
    let ft4 = b.period(vec![cq("JA1ABC", None).snr(2), cq("K1ABC", None).snr(-9)]);
    assert_eq!(order(&ft4), ["CQ K1ABC", "CQ JA1ABC"]);
}

/// What a criterion compares of an OtherStation: its callsign, grid locator and US state.
type Brings = (&'static str, &'static str, Option<&'static str>);

// Each criterion must prefer the OtherStation that brings what it names, or Auto calls the wrong
// one. What was worked in FT8 alone is still needed in FT4, and what was worked counts also before
// it is confirmed: else the operator misses an OtherStation he needs, or calls one he has worked.
// Proves: TC-097-031
#[test]
fn each_new_criterion_prefers_what_was_never_worked_or_not_on_this_band_in_this_mode() {
    use Key::*;
    // Of each criterion and its "on Band": a worked OtherStation, two that differ in what it
    // compares, of which the first brings what was worked, and an OtherStation that brings what the
    // second does.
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
    let signals = |other_stations: [Brings; 2]| {
        let mut messages = Vec::new();
        for (callsign, grid, state) in other_stations {
            messages.push(cq(callsign, Some(grid)));
            messages.extend(state.map(|state| state_sent(callsign, state)));
        }
        messages
    };
    for ([ever, on_band], [worked_one, same, other, like_other]) in rows {
        let [same_cq, other_cq] =
            [same, other].map(|(callsign, grid, _)| format!("CQ {callsign} {grid}"));
        for (order, prefers_on_band) in [(vec![ever], false), (vec![on_band], true)] {
            let mut setup = Setup::default();
            setup.keys.order = order.clone();
            setup.records = vec![worked(worked_one, "20m")];
            let mut b = Bench::start(setup);
            let first_is = |is_other| match is_other {
                true => [other_cq.as_str(), same_cq.as_str()],
                false => [same_cq.as_str(), other_cq.as_str()],
            };

            let list = b.period(signals([same, other]));
            let why = format!("{order:?}, one of them is worked on this band in this mode");
            assert_eq!(cqs(&list), first_is(true), "{why}");

            b.log(|l| {
                let on_40m = worked(like_other, "40m");
                let in_ft4 = worked(like_other, "20m").ft4();
                l.records.extend([on_40m, in_ft4]);
            });
            let why = format!("{order:?}, the other on another band and in FT4");
            assert_eq!(cqs(&b.last_list()), first_is(prefers_on_band), "{why}");

            b.own_station(StationAttribute::OperatingMode, |s| {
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
    // A worked OtherStation, two callers of which the first brings what was worked, and an
    // OtherStation that brings what the second does.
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
        b.own_station(StationAttribute::OperatingMode, |s| {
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
    b.settings(SettingsAttribute::MostWantedListInUse, |s| {
        s.most_wanted = Some(most_wanted(&[(8, 339), (2, 291)]))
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

// A new Multiplier, the best a contest has, must still pass the band and calling restrictions before
// Auto can choose it.
// Proves: TC-063-015
#[test]
fn a_new_multiplier_cannot_override_band_or_callability() {
    let mut japan = rec("JA2ABC", Some("20m"), T0_DATE, "113000").grid("PM95");
    japan.contest_id = Some(CONTEST_ADIF_ID.into());
    let mut b = Bench::start(Setup {
        contest: Some(contest_by_multiplier()),
        records: vec![japan],
        ..Setup::default()
    });
    let signals = || {
        vec![
            cq("JA1ABC", Some("PM95")),
            std_fields(token("CQ TEST"), call("K1ABC"), exch_grid("FN42")),
        ]
    };
    let first = b.period(signals());
    assert_eq!(order(&first)[0], "CQ TEST K1ABC FN42");
    assert_eq!(first.ranked_messages[0].result_kind, Some(Kind::Candidate));
    assert_eq!(
        first.ranked_messages[0].why.as_deref(),
        Some("new multiplier · 3 points")
    );
    b.own_station.borrow_mut().uncallable = Some("K1ABC".into());
    let blocked = b.period(signals());
    assert_eq!(order(&blocked)[0], "CQ JA1ABC PM95");
    let r = &blocked.ranked_messages[1];
    assert_eq!(r.ranking_class, Some(Class::Ignored));
    assert_eq!(r.why.as_deref(), Some("cannot be called"));
    b.own_station.borrow_mut().uncallable = None;
    b.own_station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    let off = b.period(signals());
    assert!(off.off_band);
    let is_not_suitable = |r: &RankedMessage| r.ranking_class == Some(Class::NotSuitable);
    assert!(off.ranked_messages.iter().all(is_not_suitable));
    assert_places_kinds_and_grey(&off);
    assert_eq!(
        ranked(&off, "CQ TEST K1ABC FN42").why.as_deref(),
        Some("band not in the contest")
    );
}

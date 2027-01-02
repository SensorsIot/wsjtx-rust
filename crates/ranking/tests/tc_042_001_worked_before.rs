//! TC-042-001 'Each key found new, worked or confirmed', verifying CL-042-01.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::settings::{
    CountryFile, OperatingMode, QSOValueCriterion, WindowKind, WorkedSince,
};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_ranking::{RankedMessage, RankingClass, StationAttribute};

/// The one message ranked in a period of its own.
fn rank(setup: Setup, message: DecodedMessage) -> RankedMessage {
    let mut bench = Bench::start(setup);
    let content = message.content.clone();
    let list = bench.period(vec![message]);
    ranked(&list, &content).clone()
}

/// The test strategy with these criteria, after these QSOs.
fn by(order: &[QSOValueCriterion], records: &[ShackLogRecord]) -> Setup {
    let mut setup = Setup {
        records: records.to_vec(),
        ..Setup::default()
    };
    setup.keys.order = order.to_vec();
    setup
}

/// The CQ of JA3DEF from PM96, which every test but the last ones judges.
fn japan() -> DecodedMessage {
    cq("JA3DEF", Some("PM96"))
}

/// The class and the reason of this CQ.
fn judged(setup: Setup, message: DecodedMessage) -> (RankingClass, String) {
    let r = rank(setup, message);
    let class = r.ranking_class.expect("a class");
    (class, r.why.expect("a reason"))
}

/// A record of a QSO on this band and in this mode.
fn worked_here(callsign: &str) -> ShackLogRecord {
    rec(callsign, Some("20m"), "20250103", "120000")
}

fn worked_on_40m(callsign: &str) -> ShackLogRecord {
    rec(callsign, Some("40m"), "20250103", "120000")
}

const NEW_DXCC_ON_BAND_AND_MODE: [QSOValueCriterion; 2] = [
    QSOValueCriterion::NotWorkedBeforeDXCCEntity,
    QSOValueCriterion::NotWorkedBeforeDXCCEntityBand,
];

// Who hunts countries must be called to each one still missing here, not in vain to one he has worked
// and not confirmed, and see at a glance which are done: these alone are grey.
// Proves: TC-042-001
#[test]
fn a_new_callsign_is_judged_by_its_country_new_worked_or_confirmed_here() {
    use RankingClass::*;
    for (records, class, course) in [
        (vec![], CallsCQ, "its country never worked"),
        (
            vec![worked_on_40m("JA2ABC").confirmed()],
            CallsCQ,
            "its country worked on another band alone",
        ),
        (
            vec![worked_here("JA2ABC").ft4().confirmed()],
            CallsCQ,
            "its country worked here in the other mode alone",
        ),
        (
            vec![worked_here("JA2ABC")],
            WorkedBefore,
            "its country worked here and not confirmed",
        ),
        (
            vec![worked_on_40m("JA2ABC").confirmed(), worked_here("JA4GHI")],
            WorkedBefore,
            "confirmed on another band alone, and worked here",
        ),
        (
            vec![worked_here("JA2ABC").confirmed()],
            Confirmed,
            "its country confirmed here",
        ),
    ] {
        let r = rank(by(&NEW_DXCC_ON_BAND_AND_MODE, &records), japan());
        assert_eq!(r.ranking_class, Some(class), "{course}");
        assert_eq!(r.grey, class == Confirmed, "{course}: grey");
        assert_eq!(r.highlight.is_some(), class == CallsCQ, "{course}: colour");
        let why = r.why.unwrap_or_default();
        let says = match class {
            WorkedBefore => "worked before: ",
            Confirmed => "confirmed: ",
            _ => "new ",
        };
        assert!(why.starts_with(says) && why.contains("DXCC"), "{why}");
    }
}

// A strategy of the operator's own without a criterion for something new must not call an
// OtherStation twice on a band, and must call it on the next one.
// Proves: TC-042-001
#[test]
fn without_a_criterion_for_something_new_the_callsign_on_this_band_and_in_this_mode_counts() {
    use RankingClass::*;
    for (record, class) in [
        (worked_here("JA3DEF"), WorkedBefore),
        (worked_here("JA3DEF").confirmed(), Confirmed),
        (worked_on_40m("JA3DEF").confirmed(), CallsCQ),
        (worked_here("JA3DEF").ft4().confirmed(), CallsCQ),
        (worked_here("JA2ABC").confirmed(), CallsCQ),
    ] {
        let setup = by(&[QSOValueCriterion::Snr], std::slice::from_ref(&record));
        let (judged, why) = judged(setup, japan());
        assert_eq!(judged, class, "{why}; after {record:?}");
    }
}

// With two criteria for something new an OtherStation that brings one of them is still worth the
// call: judged by one alone it would be passed over unseen, or called for nothing.
// Proves: TC-042-001
#[test]
fn a_station_is_worked_only_when_no_criterion_finds_it_new_and_confirmed_only_by_all() {
    use QSOValueCriterion::{NotWorkedBeforeCallsign, NotWorkedBeforeGrid};
    use RankingClass::*;
    let here = |grid| worked_here("JA3DEF").grid(grid);
    for (records, class) in [
        (vec![here("PM95")], CallsCQ),
        (vec![worked_here("JA2ABC").grid("PM96")], CallsCQ),
        (vec![here("PM96")], WorkedBefore),
        (
            vec![here("PM95").confirmed(), worked_here("JA2ABC").grid("PM96")],
            WorkedBefore,
        ),
        (
            vec![
                here("PM95").confirmed(),
                worked_here("JA2ABC").grid("PM96").confirmed(),
            ],
            Confirmed,
        ),
    ] {
        let setup = by(&[NotWorkedBeforeCallsign, NotWorkedBeforeGrid], &records);
        let (judged, why) = judged(setup, japan());
        assert_eq!(judged, class, "{why}; after {records:#?}");
    }
}

// What is confirmed with one OtherStation is confirmed for every other that brings the same; and
// what only resembles it is still missing. Else the operator chases what he has, or misses an
// award.
// Proves: TC-042-001
#[test]
fn what_another_station_brought_is_confirmed_for_each_key_by_what_it_compares() {
    use QSOValueCriterion::*;
    use RankingClass::{CallsCQ, Confirmed};
    let confirmed = |callsign, grid| worked_here(callsign).grid(grid).confirmed();
    // Korea: continent and CQ zone as Japan, another ITU zone.
    for (criterion, record, class) in [
        (
            NotWorkedBeforeCallsign,
            confirmed("JA2DEF", "PM96"),
            CallsCQ,
        ),
        (NotWorkedBeforeGrid, confirmed("W1AW", "PM96aa"), Confirmed),
        (NotWorkedBeforeGrid, confirmed("JA3ABC", "PM95"), CallsCQ),
        (
            NotWorkedBeforeGridField,
            confirmed("W1AW", "PM01"),
            Confirmed,
        ),
        (
            NotWorkedBeforePrefix,
            confirmed("JA3XYZ", "PM95"),
            Confirmed,
        ),
        (NotWorkedBeforePrefix, confirmed("JA2XYZ", "PM96"), CallsCQ),
        (
            NotWorkedBeforeContinent,
            confirmed("HL1ABC", "PM37"),
            Confirmed,
        ),
        (
            NotWorkedBeforeCQZone,
            confirmed("HL1ABC", "PM37"),
            Confirmed,
        ),
        (NotWorkedBeforeItuZone, confirmed("HL1ABC", "PM37"), CallsCQ),
        (
            NotWorkedBeforeDXCCEntity,
            confirmed("HL1ABC", "PM37"),
            CallsCQ,
        ),
    ] {
        let setup = by(&[criterion], std::slice::from_ref(&record));
        let (judged, why) = judged(setup, japan());
        assert_eq!(judged, class, "{criterion:?} after {}: {why}", record.call);
    }
}

// What is not known of an OtherStation is no reason to call it, and none to call it done either:
// the operator must read that it is unknown, or he believes he has worked it.
// Proves: TC-042-001
#[test]
fn what_is_unknown_is_neither_new_nor_confirmed_and_the_reason_says_so() {
    use QSOValueCriterion::*;
    let confirmed = [worked_here("JA2ABC").grid("PM96").confirmed()];
    let mut no_country = by(&[NotWorkedBeforeDXCCEntity], &confirmed);
    no_country.country_file = country_file_without("Japan");
    let mut no_band = by(&[NotWorkedBeforeDXCCEntityBand], &confirmed);
    no_band.band = None;
    let no_grid = by(&[NotWorkedBeforeGrid], &confirmed);
    let logged_without = [worked_on_40m("JA3DEF").confirmed()];
    for (setup, message, unknown) in [
        (no_country, japan(), "DXCC unknown"),
        (no_band, japan(), "band unknown"),
        (no_grid, cq("JA3DEF", None), "grid unknown"),
        (
            by(&[NotWorkedBeforeGrid], &logged_without),
            japan(),
            "grid unknown",
        ),
        (
            by(&[NotWorkedBeforeUSState], &[]),
            cq("K1ABC", Some("FN42")),
            "US state unknown",
        ),
    ] {
        let expected = (RankingClass::WorkedBefore, unknown.to_string());
        assert_eq!(judged(setup, message), expected);
    }

    // Confirmed in one thing, unknown in the other: still not done.
    let order = [NotWorkedBeforeDXCCEntity, NotWorkedBeforeGrid];
    let (class, why) = judged(by(&order, &confirmed), cq("JA3DEF", None));
    assert_eq!(class, RankingClass::WorkedBefore, "{why}");
    assert!(why.contains("grid unknown"), "{why}");
}

// Who begins anew at a date, or in a contest at its start, needs every OtherStation again: a QSO
// from before must leave none out. And one from then on must, or he is called twice.
// Proves: TC-042-001
#[test]
fn only_a_qso_since_worked_since_or_since_the_contest_was_selected_counts() {
    use RankingClass::*;
    let on = |date| vec![rec("JA3DEF", Some("20m"), date, "120000").confirmed()];
    for order in [vec![], NEW_DXCC_ON_BAND_AND_MODE.to_vec()] {
        for (date, class) in [("20260630", CallsCQ), ("20260701", Confirmed)] {
            let mut setup = by(&order, &on(date));
            setup.keys.worked_since = Some(WorkedSince {
                kind: WindowKind::FromTo,
                first_date: Some("2026-07-01".into()),
                last_date: None,
            });
            let (judged, why) = judged(setup, japan());
            assert_eq!(judged, class, "{order:?}, worked {date}: {why}");
        }
    }

    for (time, class) in [("105959", CallsCQ), ("110000", Confirmed)] {
        let mut record = rec("JA3DEF", Some("20m"), T0_DATE, time).grid("PM96");
        record.contest_id = Some(CONTEST_ADIF_ID.into());
        let setup = Setup {
            contest: Some(contest(&["20m"])),
            records: vec![record],
            ..Setup::default()
        };
        let (judged, why) = judged(setup, japan());
        assert_eq!(judged, class, "in the contest, worked at {time}: {why}");
    }
}

// A grid field counts once on a band in a contest, in whichever mode: sorted as new again in FT4, it
// costs the operator a QSO that would have brought him a multiplier.
// Proves: TC-042-001
#[test]
fn in_a_contest_a_grid_field_worked_on_this_band_in_ft8_is_not_new_in_ft4() {
    let mut selected = contest(&["20m"]);
    selected.ranking_keys.order = vec![QSOValueCriterion::NotWorkedBeforeGridFieldBand];
    let mut worked = rec("JA2ABC", Some("20m"), T0_DATE, "113000").grid("PM95");
    worked.contest_id = Some(CONTEST_ADIF_ID.into());
    let mut bench = Bench::start(Setup {
        contest: Some(selected),
        records: vec![worked],
        ..Setup::default()
    });
    bench.own_station(StationAttribute::OperatingMode, |s| {
        s.mode = OperatingMode::Ft4
    });
    let list = bench.period(vec![japan(), cq("K1ABC", Some("FN42"))]);
    assert_eq!(cqs(&list), ["CQ K1ABC FN42", "CQ JA3DEF PM96"]);
    let brings_one = |content| {
        ranked(&list, content)
            .contest_result
            .unwrap()
            .new_multiplier
    };
    assert!(brings_one("CQ K1ABC FN42"));
    assert!(!brings_one("CQ JA3DEF PM96"));
}

/// The CQs of these messages in the order this criterion gives them, after the QSOs of the records.
fn by_criterion(
    criterion: QSOValueCriterion,
    country_file: CountryFile,
    records: &[ShackLogRecord],
    messages: Vec<DecodedMessage>,
) -> Vec<String> {
    let mut setup = by(&[criterion], records);
    setup.country_file = country_file;
    let list = Bench::start(setup).period(messages);
    cqs(&list).into_iter().map(String::from).collect()
}

// An OtherStation of which the state, the grid locator or the country is not known must not go
// before the others as new: it is preferred for nothing, and its row looks like a right one.
// Proves: TC-042-001
#[test]
fn a_station_whose_state_grid_or_country_is_unknown_is_new_by_no_criterion() {
    use QSOValueCriterion::*;
    let mut in_ma = worked_here("K1AAA").grid("FN42");
    in_ma.state = Some("MA".into());
    for criterion in [NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand] {
        let worked_state = vec![
            cq("K1BBB", Some("FN42")),
            state_sent("K1BBB", "MA"),
            cq("K1CCC", Some("FN42")),
        ];
        let rows = by_criterion(
            criterion,
            country_file(),
            std::slice::from_ref(&in_ma),
            worked_state,
        );
        assert_eq!(rows, ["CQ K1BBB FN42", "CQ K1CCC FN42"], "{criterion:?}");
    }

    let in_jn47 = [worked_here("DL1AAA").grid("JN47")];
    for criterion in [
        NotWorkedBeforeGrid,
        NotWorkedBeforeGridBand,
        NotWorkedBeforeGridField,
        NotWorkedBeforeGridFieldBand,
    ] {
        let no_grid = vec![cq("DL1BBB", Some("JN47")), cq("DL1CCC", None)];
        let rows = by_criterion(criterion, country_file(), &in_jn47, no_grid);
        assert_eq!(rows, ["CQ DL1BBB JN47", "CQ DL1CCC"], "{criterion:?}");
    }

    for criterion in [
        NotWorkedBeforeDXCCEntity,
        NotWorkedBeforeDXCCEntityBand,
        NotWorkedBeforeContinent,
        NotWorkedBeforeContinentBand,
        NotWorkedBeforeCQZone,
        NotWorkedBeforeCQZoneBand,
        NotWorkedBeforeItuZone,
        NotWorkedBeforeItuZoneBand,
    ] {
        let messages = || vec![cq("DL1BBB", None), cq("JA1BBB", None)];
        let rows = by_criterion(criterion, country_file(), &in_jn47, messages());
        assert_eq!(rows, ["CQ JA1BBB", "CQ DL1BBB"], "{criterion:?}: known");
        let no_japan = country_file_without("Japan");
        let rows = by_criterion(criterion, no_japan, &in_jn47, messages());
        assert_eq!(rows, ["CQ DL1BBB", "CQ JA1BBB"], "{criterion:?}: unknown");
    }
}

// The QSO without a grid locator can have been with the square and the field he sends now: to call him
// for a new one can be for nothing.
// Proves: TC-042-001
#[test]
fn a_callsign_logged_without_a_grid_locator_brings_no_new_square_and_no_new_field() {
    use QSOValueCriterion::*;
    for criterion in [
        NotWorkedBeforeGrid,
        NotWorkedBeforeGridBand,
        NotWorkedBeforeGridField,
        NotWorkedBeforeGridFieldBand,
    ] {
        let with = |logged: ShackLogRecord| {
            let records = [worked_here("DL1AAA").grid("JN47"), logged];
            let messages = vec![cq("DL1BBB", Some("JN47")), cq("DL1CCC", Some("JO62"))];
            by_criterion(criterion, country_file(), &records, messages)
        };
        let rows = with(worked_here("DL1CCC"));
        let why = format!("{criterion:?}: his QSO has no grid locator");
        assert_eq!(rows, ["CQ DL1BBB JN47", "CQ DL1CCC JO62"], "{why}");
        let rows = with(worked_here("DL1CCC").grid("JN48"));
        let why = format!("{criterion:?}: his QSO was from elsewhere");
        assert_eq!(rows, ["CQ DL1CCC JO62", "CQ DL1BBB JN47"], "{why}");
    }
}

// An FT8 QSO is logged without a state: unless it counts for the state known of the callsign, an
// OtherStation worked today goes first again as a new state. And Western Australia, "WA" in the log
// too, must not hide Washington from the operator.
// Proves: TC-042-001
#[test]
fn a_qso_without_a_state_counts_for_the_one_known_of_the_callsign_and_wa_of_australia_for_none() {
    use QSOValueCriterion::*;
    let of_state = |mut record: ShackLogRecord, state: &str| {
        record.state = Some(state.into());
        record
    };
    let records = [
        of_state(worked_here("K5AAA"), "TX"),
        // His state is known from a QSO on another band; on this one he was worked without it.
        of_state(rec("K1AAA", Some("40m"), "20240103", "120000"), "MA"),
        worked_here("K1AAA"),
        of_state(worked_here("VK6AAA"), "WA"),
    ];
    for criterion in [NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand] {
        let messages = vec![
            cq("K5BBB", None),
            state_sent("K5BBB", "TX"),
            cq("K1AAA", None),
            cq("K1CCC", None),
            state_sent("K1CCC", "MA"),
            cq("K7CCC", None),
            state_sent("K7CCC", "WA"),
        ];
        let rows = by_criterion(criterion, country_file(), &records, messages);
        assert_eq!(
            rows,
            ["CQ K7CCC", "CQ K5BBB", "CQ K1AAA", "CQ K1CCC"],
            "{criterion:?}: Washington alone is new"
        );
    }
}

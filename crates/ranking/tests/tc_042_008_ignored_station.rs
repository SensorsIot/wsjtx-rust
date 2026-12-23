//! TC-042-008 'The stations an entry matches', verifying CL-042-09.
//!
//! Base run: the ignore list holds K1ABC; in the period a CQ of K1ABC and a CQ of JA1XYZ.

mod common;

use common::*;
use wsjt_rust_ranking::band_picture::DecodedMessage;
use wsjt_rust_ranking::{IgnoreCommand, RankedList, WhyText};

fn ignored_bench(entries: &[&str], setup: Setup) -> Bench {
    let mut bench = Bench::start(setup);
    for e in entries {
        bench
            .ranking
            .ignore_command(IgnoreCommand {
                ignore_entry: e.to_string(),
                ignore: true,
            })
            .expect("put on");
    }
    bench
}

fn period(entries: &[&str], message: DecodedMessage) -> RankedList {
    let mut bench = ignored_bench(entries, Setup::default());
    bench.period(vec![message, cq("JA1XYZ", Some("PM95")).snr(-24)])
}

fn exact_why(callsign: &str) -> String {
    format!("{callsign}{}", WhyText::IGNORED_TEXT)
}

fn pattern_why(callsign: &str, entry: &str) -> String {
    format!("{callsign}{}{entry}{}", WhyText::IGNORED_BY, WhyText::CLOSE)
}

fn assert_ignored(list: &RankedList, content: &str, why: &str) {
    let r = ranked(list, content);
    assert_eq!(r.rank, None, "{r:#?}");
    assert!(!r.grey, "{r:#?}");
    assert_eq!(r.why.as_deref(), Some(why), "{r:#?}");
    assert_eq!(
        list.ranked_messages
            .last()
            .map(|l| l.decoded_message.content.as_str()),
        Some(content),
        "among the results without a rank"
    );
}

// Proves: TC-042-008-P
#[test]
fn station_on_the_ignore_list_has_no_rank_and_names_its_callsign() {
    let list = period(&["K1ABC"], cq("K1ABC", Some("FN42")));
    assert_ignored(&list, "CQ K1ABC FN42", &exact_why("K1ABC"));
    assert_eq!(ranked(&list, "CQ JA1XYZ PM95").rank, Some(0));
}

// Factor: entryForm=starPattern
// Proves: TC-042-008-P
#[test]
fn star_pattern_matches_any_run_of_characters() {
    let list = period(&["K1*"], cq("K1ABC", Some("FN42")));
    assert_ignored(&list, "CQ K1ABC FN42", &pattern_why("K1ABC", "K1*"));
}

// Factor: entryForm=starPattern, at its edges
// Proves: TC-042-008-E
#[test]
fn star_stands_for_no_character_too_wherever_and_as_often_as_it_occurs() {
    for entry in ["K1ABC*", "*K1ABC", "K*1*C", "**C"] {
        let list = period(&[entry], cq("K1ABC", Some("FN42")));
        assert_ignored(&list, "CQ K1ABC FN42", &pattern_why("K1ABC", entry));
    }
}

// Factor: entryForm=questionPattern
// Proves: TC-042-008-P
#[test]
fn question_mark_matches_exactly_one_character() {
    let list = period(&["K1AB?"], cq("K1ABC", Some("FN42")));
    assert_ignored(&list, "CQ K1ABC FN42", &pattern_why("K1ABC", "K1AB?"));
}

// Factor: entryForm=a pattern or callsign that does not match the whole callsign
// Proves: TC-042-008-N
#[test]
fn entry_must_match_the_whole_callsign() {
    for entry in ["K1A?", "K1ABC?", "K1AB", "1ABC", "K1ABC/P"] {
        let list = period(&[entry], cq("K1ABC", Some("FN42")).snr(-1));
        let r = ranked(&list, "CQ K1ABC FN42");
        assert_eq!(r.rank, Some(0), "{entry}: {r:#?}");
    }
}

// Factor: entryForm=exactAndPattern
// Proves: TC-042-008-P
#[test]
fn entry_of_the_callsign_itself_is_named_before_a_pattern() {
    // In either order the entries are put on.
    for entries in [["K1*", "K1ABC"], ["K1ABC", "K1*"]] {
        let list = period(&entries, cq("K1ABC", Some("FN42")));
        assert_ignored(&list, "CQ K1ABC FN42", &exact_why("K1ABC"));
    }
}

// Factor: entryForm=twoPatterns
// Proves: TC-042-008-P
#[test]
fn of_two_patterns_the_first_in_the_order_of_callsigns_is_named() {
    // '*' (0x2A) comes before 'A': K1* before K1A*, in either order the entries are put on.
    for entries in [["K1A*", "K1*"], ["K1*", "K1A*"]] {
        let list = period(&entries, cq("K1ABC", Some("FN42")));
        assert_ignored(&list, "CQ K1ABC FN42", &pattern_why("K1ABC", "K1*"));
    }
}

// Factor: ignoredStation=callsOwnCallsign
// Proves: TC-042-008-P
#[test]
fn ignored_station_that_calls_the_station_has_no_rank() {
    let list = period(&["K1ABC"], std_msg(SHACK_CALL, "K1ABC", exch_report(-10)));
    assert_ignored(&list, "HB9BLA K1ABC -10", &exact_why("K1ABC"));
    assert_eq!(ranked(&list, "HB9BLA K1ABC -10").result_kind, None);
}

// Factor: ignoredStation=greyCQ
// Proves: TC-042-008-P
#[test]
fn ignored_station_calling_a_cq_left_to_others_is_not_grey() {
    let list = period(&["K1ABC"], cq_word("ASIA", "K1ABC", Some("FN42")));
    assert_ignored(&list, "CQ ASIA K1ABC FN42", &exact_why("K1ABC"));
}

// Factor: ignored under a contest
// Proves: TC-042-008-E
#[test]
fn ignored_station_has_no_rank_under_a_contest_too() {
    let setup = Setup {
        contest: Some(contest(&["20m"])),
        ..Setup::default()
    };
    let mut bench = ignored_bench(&["K1ABC"], setup);
    let list = bench.period(vec![
        cq("K1ABC", Some("FN42")),
        cq("JA1XYZ", Some("PM95")).snr(-24),
    ]);
    assert_ignored(&list, "CQ K1ABC FN42", &exact_why("K1ABC"));
}

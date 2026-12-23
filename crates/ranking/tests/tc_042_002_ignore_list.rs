//! TC-042-002 'Entries put on and taken off', verifying CL-042-02.
//!
//! Base run: Auto off; an IgnoreCommand with ignore true for K1ABC on the empty list of the
//! shack's start.

mod common;

use common::*;
use wsjt_rust_ranking::{
    ClearIgnoreList, IgnoreCommand, RankingLimits, RankingRefusalReason, RankingRefused,
    RankingRequest, StationAttribute,
};

fn ignore(entry: &str) -> IgnoreCommand {
    IgnoreCommand {
        ignore_entry: entry.into(),
        ignore: true,
    }
}

fn unignore(entry: &str) -> IgnoreCommand {
    IgnoreCommand {
        ignore_entry: entry.into(),
        ignore: false,
    }
}

fn list(bench: &Bench) -> Vec<String> {
    bench.ranking.ignore_list().to_vec()
}

fn with_entries(entries: &[&str]) -> Bench {
    let mut bench = Bench::new();
    for e in entries {
        bench.ranking.ignore_command(ignore(e)).expect("put on");
    }
    bench
}

fn auto_on(bench: &mut Bench) {
    bench.station(StationAttribute::AutoOn, |s| s.auto_on = true);
}

/// The 20 entries that fill the list: K1AAA, K1AAB, ...
fn filling() -> Vec<String> {
    (0..RankingLimits::IGNORE_LIST_MAX)
        .map(|i| {
            format!(
                "K1A{}{}",
                (b'A' + (i / 26) as u8) as char,
                (b'A' + (i % 26) as u8) as char
            )
        })
        .collect()
}

// Proves: TC-042-002-P
#[test]
fn ignore_puts_the_entry_on_the_list_empty_at_the_start() {
    let mut bench = Bench::new();
    assert!(list(&bench).is_empty(), "empty at the shack's start");
    assert_eq!(bench.ranking.ignore_command(ignore("K1ABC")), Ok(()));
    assert_eq!(list(&bench), vec!["K1ABC"]);
}

// Factor: trigger=ignoreAgain
// Proves: TC-042-002-P
#[test]
fn ignoring_a_listed_entry_again_moves_it_to_the_end() {
    let mut bench = with_entries(&["K1ABC", "JA1XYZ"]);
    assert_eq!(bench.ranking.ignore_command(ignore("K1ABC")), Ok(()));
    assert_eq!(list(&bench), vec!["JA1XYZ", "K1ABC"]);
}

// Factor: trigger=ignoreOff
// Proves: TC-042-002-P
#[test]
fn ignore_false_takes_the_entry_off() {
    let mut bench = with_entries(&["K1ABC", "JA1XYZ"]);
    assert_eq!(bench.ranking.ignore_command(unignore("K1ABC")), Ok(()));
    assert_eq!(list(&bench), vec!["JA1XYZ"]);
}

// Factor: trigger=ignoreOffUnlisted
// Proves: TC-042-002-P
#[test]
fn ignore_false_for_an_entry_not_listed_changes_nothing() {
    let mut bench = with_entries(&["K1ABC"]);
    assert_eq!(bench.ranking.ignore_command(unignore("W1AW")), Ok(()));
    assert_eq!(list(&bench), vec!["K1ABC"]);
}

// Factor: trigger=clearList
// Proves: TC-042-002-P
#[test]
fn clear_takes_every_entry_off() {
    let mut bench = with_entries(&["K1ABC", "JA*"]);
    assert_eq!(bench.ranking.clear_ignore_list(ClearIgnoreList), Ok(()));
    assert!(list(&bench).is_empty());
}

// Factor: underAuto=true
// Proves: TC-042-002-N
#[test]
fn while_auto_is_on_an_ignore_command_is_refused() {
    let mut bench = with_entries(&["JA1XYZ"]);
    auto_on(&mut bench);
    assert_eq!(
        bench.ranking.ignore_command(ignore("K1ABC")),
        Err(RankingRefused {
            request: RankingRequest::IgnoreCommand(ignore("K1ABC")),
            refusal_reason: RankingRefusalReason::AutoIsOn,
        })
    );
    assert_eq!(list(&bench), vec!["JA1XYZ"]);
}

// Factor: underAuto=true, trigger=clearList
// Proves: TC-042-002-N
#[test]
fn while_auto_is_on_clearing_the_list_is_refused() {
    let mut bench = with_entries(&["JA1XYZ"]);
    auto_on(&mut bench);
    assert_eq!(
        bench.ranking.clear_ignore_list(ClearIgnoreList),
        Err(RankingRefused {
            request: RankingRequest::ClearIgnoreList(ClearIgnoreList),
            refusal_reason: RankingRefusalReason::AutoIsOn,
        })
    );
    assert_eq!(list(&bench), vec!["JA1XYZ"]);
}

// Factor: ignoreEntry=not of the form of WantedEntry::pattern
// Proves: TC-042-002-N
#[test]
fn entry_not_of_the_form_of_a_pattern_is_refused_as_invalid() {
    for entry in ["", "k1abc", "ABCDEFGHIJKLMN", "12345", "K1-ABC", "K1 ABC"] {
        let mut bench = Bench::new();
        assert_eq!(
            bench.ranking.ignore_command(ignore(entry)),
            Err(RankingRefused {
                request: RankingRequest::IgnoreCommand(ignore(entry)),
                refusal_reason: RankingRefusalReason::InvalidEntry,
            }),
            "{entry:?}"
        );
        assert!(list(&bench).is_empty());
    }
}

// Factor: ignoreEntry=of the form at its edges
// Proves: TC-042-002-E
#[test]
fn entry_of_one_to_thirteen_characters_with_a_letter_is_accepted() {
    for entry in ["K", "ABCDEFGHIJKLM", "K1*", "K?ABC", "*/P", "KH6/K1ABC"] {
        let mut bench = Bench::new();
        assert_eq!(
            bench.ranking.ignore_command(ignore(entry)),
            Ok(()),
            "{entry:?}"
        );
        assert_eq!(list(&bench), vec![entry]);
    }
}

// Factor: ignore list holding ignoreListMax entries
// Proves: TC-042-002-N
#[test]
fn full_list_refuses_a_new_entry() {
    let entries = filling();
    let refs: Vec<&str> = entries.iter().map(|s| s.as_str()).collect();
    let mut bench = with_entries(&refs);
    assert_eq!(list(&bench).len(), RankingLimits::IGNORE_LIST_MAX);
    assert_eq!(
        bench.ranking.ignore_command(ignore("W1AW")),
        Err(RankingRefused {
            request: RankingRequest::IgnoreCommand(ignore("W1AW")),
            refusal_reason: RankingRefusalReason::IgnoreListFull,
        })
    );
    assert_eq!(list(&bench), entries);
}

// Factor: ignore list at ignoreListMax, an entry already listed / one below the maximum
// Proves: TC-042-002-E
#[test]
fn list_fills_up_to_its_maximum_and_a_listed_entry_still_moves() {
    let entries = filling();
    let refs: Vec<&str> = entries.iter().map(|s| s.as_str()).collect();
    // The last one that fits.
    let mut bench = with_entries(&refs[..RankingLimits::IGNORE_LIST_MAX - 1]);
    assert_eq!(
        bench
            .ranking
            .ignore_command(ignore(refs[RankingLimits::IGNORE_LIST_MAX - 1])),
        Ok(())
    );
    assert_eq!(list(&bench), entries);
    // Full: an entry among them is taken off and put at the end.
    assert_eq!(bench.ranking.ignore_command(ignore(refs[0])), Ok(()));
    let mut moved = entries[1..].to_vec();
    moved.push(entries[0].clone());
    assert_eq!(list(&bench), moved);
}

// Factor: two neighbouring refusal tests both apply
// Proves: TC-042-002-E
#[test]
fn of_two_neighbouring_refusals_the_first_decides() {
    // autoIsOn before invalidEntry.
    let mut bench = Bench::new();
    auto_on(&mut bench);
    assert_eq!(
        bench
            .ranking
            .ignore_command(ignore("k1abc"))
            .map_err(|r| r.refusal_reason),
        Err(RankingRefusalReason::AutoIsOn)
    );
    // invalidEntry before ignoreListFull.
    let entries = filling();
    let refs: Vec<&str> = entries.iter().map(|s| s.as_str()).collect();
    let mut bench = with_entries(&refs);
    assert_eq!(
        bench
            .ranking
            .ignore_command(ignore("k1abc"))
            .map_err(|r| r.refusal_reason),
        Err(RankingRefusalReason::InvalidEntry)
    );
}

// Factor: the station's band changed
// Proves: TC-042-002-E
#[test]
fn band_change_leaves_the_list_as_it_is() {
    let mut bench = with_entries(&["K1ABC", "JA*"]);
    bench.station(StationAttribute::Band, |s| s.band = Some("40m".into()));
    assert_eq!(list(&bench), vec!["K1ABC", "JA*"]);
}

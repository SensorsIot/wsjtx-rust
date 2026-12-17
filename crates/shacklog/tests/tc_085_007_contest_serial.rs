//! TC-085-007 'The contest serial counted' ('CL-085-03').
//!
//! Base run: serialActivity withoutExchange, selectionMoment noContestSelected: a QSO without a
//! contest's QSO exchange, no contest selected; the serial stays where the start set it.

mod support;

use support::adif::*;
use support::*;
use wstx_shacklog::*;

const RUN_MS: i64 = ShackLog::RUN_INTERVAL_MS as i64;
const LOGGED_ID: &str = "ARRL-DIGI";

fn digi() -> wstx_settings::Contest {
    contest("ARRLDIGI", Some(LOGGED_ID))
}

fn kept(b: &mut Bench, q: CompletedQSO) {
    b.complete("A", q);
    b.until(|log| !log.saving());
}

// Proves: TC-085-007-P
#[test]
fn qso_without_an_exchange_leaves_the_serial() {
    let mut b = Bench::started();
    assert_eq!(
        b.log().next_contest_serial(),
        1,
        "1 when no station has a contest"
    );
    kept(&mut b, qso(1));
    assert_eq!(b.log().next_contest_serial(), 1);
}

// Factor: serialActivity=withExchange
// Proves: TC-085-007-P
#[test]
fn qso_with_an_exchange_counts_the_serial_up_by_one() {
    let mut b = Bench::started();
    b.readers.0.borrow_mut().clear();
    kept(&mut b, contest_qso(1, LOGGED_ID, "1", "5"));
    assert_eq!(b.log().next_contest_serial(), 2);
    assert!(b
        .readers
        .0
        .borrow()
        .contains(&ShackLogValue::NextContestSerial));
    kept(&mut b, contest_qso(2, LOGGED_ID, "2", "6"));
    assert_eq!(b.log().next_contest_serial(), 3);
}

// Factor: selectionMoment=selectedAtStart
// Proves: TC-085-007-P
#[test]
fn start_sets_the_serial_after_the_highest_stx_in_the_selected_contest_window() {
    let mut b = Bench::started();
    let selected = T0 + 5 * MINUTE_MS;
    kept(&mut b, contest_qso(1, LOGGED_ID, "50", "1"));
    b.select(vec![(digi(), selected)]);
    kept(&mut b, contest_qso(6, LOGGED_ID, "7", "1"));
    kept(&mut b, contest_qso(7, LOGGED_ID, "8", "1"));
    kept(&mut b, contest_qso(8, "OTHER-TEST", "90", "1"));
    // The binds keep the selection: the station takes it up at the next start.
    b.restart();
    assert_eq!(
        b.log().next_contest_serial(),
        9,
        "1 plus the highest stx at or after the selection, of the contest"
    );
}

// Factor: selectionMoment=firstSelection, serialActivity=withExchange
// Proves: TC-085-007-P
#[test]
fn selection_while_no_station_has_a_contest_sets_the_serial_to_1() {
    let mut b = Bench::started();
    b.select(vec![(digi(), T0)]);
    kept(&mut b, contest_qso(1, LOGGED_ID, "1", "5"));
    assert_eq!(b.log().next_contest_serial(), 2);
    b.select(vec![]);
    assert_eq!(
        b.log().next_contest_serial(),
        2,
        "a deselection sets nothing"
    );
    b.select(vec![(contest("CQWWDIGI", None), T0 + 10 * MINUTE_MS)]);
    assert_eq!(b.log().next_contest_serial(), 1);
}

// Factor: selectionMoment=joinedSelection, serialActivity=withExchange
// Proves: TC-085-007-P
#[test]
fn station_joining_a_contest_another_has_selected_leaves_the_serial() {
    let mut b = Bench::started();
    b.shack.0.borrow_mut().auto_on = vec![false, false];
    b.select(vec![(digi(), T0)]);
    kept(&mut b, contest_qso(1, LOGGED_ID, "1", "5"));
    assert_eq!(b.log().next_contest_serial(), 2);
    b.select(vec![(digi(), T0), (digi(), T0 + 10 * MINUTE_MS)]);
    assert_eq!(b.log().next_contest_serial(), 2);
}

// Proves: TC-085-007-E
#[test]
fn other_contest_selected_while_a_station_has_one_leaves_the_serial() {
    let mut b = Bench::started();
    b.shack.0.borrow_mut().auto_on = vec![false, false];
    b.select(vec![(digi(), T0)]);
    kept(&mut b, contest_qso(1, LOGGED_ID, "1", "5"));
    b.select(vec![
        (digi(), T0),
        (contest("CQWWDIGI", None), T0 + 10 * MINUTE_MS),
    ]);
    assert_eq!(b.log().next_contest_serial(), 2);
}

// Proves: TC-085-007-E
#[test]
fn stx_that_is_not_1_to_4_digits_counts_as_none_at_the_start() {
    let mut b = Bench::started();
    b.select(vec![(digi(), T0)]);
    kept(&mut b, contest_qso(1, LOGGED_ID, "9999", "1"));
    kept(&mut b, contest_qso(2, LOGGED_ID, "12345", "1"));
    kept(&mut b, contest_qso(3, LOGGED_ID, "A1", "1"));
    b.restart();
    assert_eq!(
        b.log().next_contest_serial(),
        10_000,
        "9999 is the highest that counts"
    );

    let mut b = Bench::started();
    b.select(vec![(digi(), T0)]);
    kept(&mut b, contest_qso(1, LOGGED_ID, "12345", "1"));
    b.restart();
    assert_eq!(b.log().next_contest_serial(), 1, "none counts");
}

// Proves: TC-085-007-N
#[test]
fn completed_qso_whose_id_is_held_counts_nothing() {
    let mut b = Bench::started();
    let q = contest_qso(1, LOGGED_ID, "1", "5");
    kept(&mut b, q.clone());
    kept(&mut b, q.clone());
    assert_eq!(b.log().next_contest_serial(), 2, "a record has its id");

    b.store.refuse_changes(true);
    let delayed = contest_qso(2, LOGGED_ID, "2", "5");
    b.complete("A", delayed.clone());
    b.wait(RUN_MS);
    b.complete("A", delayed);
    assert_eq!(
        b.log().next_contest_serial(),
        3,
        "a queued record has its id"
    );
}

// Proves: TC-085-007-E
#[test]
fn qso_given_up_still_counts() {
    let mut b = Bench::started();
    b.store.refuse_changes(true);
    b.complete("A", contest_qso(1, LOGGED_ID, "1", "5"));
    b.until(|log| !log.saving());
    assert_eq!(b.log().given_up_qsos().len(), 1);
    assert_eq!(b.log().next_contest_serial(), 2);
}

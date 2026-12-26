//! TC-085-007 'The contest serial counted' ('CL-085-03').
//!
//! Base run: serialGiven noneSent, selectionMoment noContestSelected: a CompletedQSO with a QSO
//! exchange comes and no ContestSerialSent, no contest selected; the serial stays.

mod support;

use std::fs;

use support::adif::*;
use support::*;
use wsjt_rust_shacklog::*;

const LOGGED_ID: &str = "ARRL-DIGI";

fn digi() -> wsjt_rust_settings::Contest {
    contest("ARRLDIGI", Some(LOGGED_ID))
}

/// A started shack log with digi selected for the shack at T0.
fn selected() -> Bench {
    let mut b = Bench::started();
    b.select(Some((digi(), T0)));
    b
}

#[track_caller]
fn assert_next(b: &mut Bench, serial: i64, what: &str) {
    assert_eq!(b.log().next_contest_serial(), serial, "{what}");
}

// Proves: TC-085-007-P
#[test]
fn completed_qso_with_a_qso_exchange_counts_nothing() {
    let mut b = Bench::started();
    assert_next(&mut b, 1, "none is kept");
    b.complete("A", contest_qso(1, LOGGED_ID, "1", "5"));
    assert_eq!(b.kept().len(), 1);
    assert_next(&mut b, 1, "no serial was sent");
    b.serial_sent(1);
    b.complete("A", contest_qso(2, LOGGED_ID, "7", "6"));
    assert_next(&mut b, 2, "by the serial sent alone");
}

// Factor: serialGiven=sent
// Proves: TC-085-007-P
#[test]
fn each_serial_sent_makes_the_next_one_higher_and_every_reader_is_told() {
    let mut b = Bench::started();
    for (sent, next) in [(1, 2), (2, 3)] {
        b.readers.0.borrow_mut().clear();
        b.serial_sent(sent);
        assert_next(&mut b, next, "one higher than the serial sent");
        assert!(b.told(ShackLogValue::NextContestSerial));
    }
}

// Factor: serialGiven=sentBelowNext
// Proves: TC-085-007-P
#[test]
fn serial_sent_below_the_last_one_leaves_the_next() {
    let mut b = Bench::started();
    b.serial_sent(8);
    assert_next(
        &mut b,
        9,
        "one higher than the serial sent, not than the last",
    );
    for below in [7, 1] {
        b.serial_sent(below);
        assert_next(&mut b, 9, "higher already");
    }
}

// Factor: serialGiven=sent, at the edge of sentBelowNext
// Proves: TC-085-007-E
#[test]
fn serial_sent_again_leaves_the_next_and_the_next_sent_raises_it() {
    let mut b = Bench::started();
    b.serial_sent(8);
    b.serial_sent(8);
    assert_next(&mut b, 9, "two stations sent the same serial");
    b.serial_sent(9);
    assert_next(&mut b, 10, "the next one sent");
}

// Factor: serialGiven=sentNotStored
// Proves: TC-085-007-P
#[test]
fn serial_whose_write_fails_holds_for_the_run_and_is_kept_with_the_next_write_that_succeeds() {
    for written_later in [true, false] {
        let mut b = selected();
        b.serial_sent(1);
        b.store.answers(StoreAnswer::Failed);
        b.serial_sent(2);
        assert_next(&mut b, 3, "for the run");
        b.store.answers(StoreAnswer::Product);
        let writes = b.store.writes();
        b.wait(2 * FILE_WAIT_MS);
        assert_eq!(b.store.writes(), writes, "nothing is tried again");
        assert_next(&mut b, 3, "for the run");
        if written_later {
            b.complete("A", qso(1));
        }
        b.restart();
        let next = if written_later { 3 } else { 2 };
        assert_next(&mut b, next, "as the file holds it");
    }
}

// Factor: serialGiven=sent, the log file locked
// Proves: TC-085-007-E
#[test]
fn serial_counts_at_once_while_the_log_file_is_locked() {
    let mut b = selected();
    b.store.answers(StoreAnswer::Locked);
    b.serial_sent(1);
    assert_next(&mut b, 2, "its write waits, the serial does not");
    b.store.answers(StoreAnswer::Product);
    b.run();
    b.restart();
    assert_next(&mut b, 2, "kept once the file is free");
}

// Factor: selectionMoment=selectedAtStart, serialGiven=sent
// Proves: TC-085-007-P
#[test]
fn start_with_the_contest_still_selected_has_the_serial_it_had() {
    let mut b = selected();
    b.serial_sent(1);
    b.complete("A", contest_qso(1, LOGGED_ID, "1", "5"));
    // The QSO with the serial 2 is halted: no CompletedQSO comes of it.
    b.serial_sent(2);
    b.restart();
    assert_next(&mut b, 3, "the one kept, not one more than the log's");
}

// Factor: selectionMoment=noContestSelected at the start
// Proves: TC-085-007-E
#[test]
fn start_without_a_contest_selected_begins_at_1() {
    let mut b = selected();
    b.serial_sent(6);
    b.select(None);
    b.restart();
    assert_next(&mut b, 1, "no contest is selected");
}

// Factor: selectionMoment=noneKeptAtStart
// Proves: TC-085-007-P
#[test]
fn start_with_a_contest_and_a_log_file_that_keeps_no_serial_begins_at_1() {
    let mut b = selected();
    b.serial_sent(4320);
    b.complete("A", qso(1));
    b.stop();
    // The line of the log file that holds the serial is taken out.
    let file = b.log_file();
    let text = fs::read_to_string(&file).expect("the log file");
    let (with, without): (Vec<&str>, Vec<&str>) =
        text.split_inclusive('\n').partition(|l| l.contains("4321"));
    assert_eq!(with.len(), 1, "inconclusive: one line holds the serial");
    fs::write(&file, without.concat()).expect("a file of the test");

    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::RecordsRead));
    assert_eq!(b.records().len(), 1);
    assert_next(&mut b, 1, "none is kept");
}

// Factor: selectionMoment=noneKeptAtStart, no log file
// Proves: TC-085-007-E
#[test]
fn start_with_a_contest_and_no_log_file_begins_at_1() {
    let mut b = Bench::unstarted();
    {
        let mut settings = b.settings.0.borrow_mut();
        settings.selected_contest = Some(digi());
        settings.contest_selected_at = Some(selected_at(T0));
    }
    b.start();
    assert_eq!(b.log().log_file_read(), Some(LogFileRead::NoLogFile));
    assert_next(&mut b, 1, "none is kept");
}

// Factor: selectionMoment=nextSelection, serialGiven=sent
// Proves: TC-085-007-P
#[test]
fn another_contest_selected_begins_at_1_and_that_is_kept() {
    let mut b = selected();
    b.serial_sent(1);
    assert_next(&mut b, 2, "the serial of the first contest");
    b.readers.0.borrow_mut().clear();
    b.select(Some((contest("CQWWDIGI", None), T0 + 10 * MINUTE_MS)));
    assert_next(&mut b, 1, "another contest");
    assert!(b.told(ShackLogValue::NextContestSerial));
    b.restart();
    assert_next(&mut b, 1, "kept");
}

// Factor: selectionMoment=nextSelection, the same contest after its end
// Proves: TC-085-007-E
#[test]
fn end_of_the_selection_leaves_the_serial_and_the_contest_selected_again_begins_at_1() {
    let mut b = selected();
    b.serial_sent(1);
    b.select(None);
    assert_next(&mut b, 2, "the end leaves it");
    b.select(Some((digi(), T0 + 10 * MINUTE_MS)));
    assert_next(&mut b, 1, "a selection of its own");
}

// Factor: selectionMoment=callsignChangedBack, serialGiven=sent
// Proves: TC-085-007-P
#[test]
fn another_callsign_begins_at_1_and_the_first_goes_on_with_its_serial() {
    let mut b = selected();
    b.serial_sent(1);
    b.restart_as("DL1XYZ");
    assert_next(&mut b, 1, "the log of the other callsign");
    b.serial_sent(1);
    b.serial_sent(2);
    assert_next(&mut b, 3, "counted in that log");
    b.restart_as(SHACK_CALL);
    assert_next(&mut b, 2, "the one the first callsign had");
}

/// The contest is selected anew under the other callsign: for the first one that is a selection it
/// has not seen.
// Factor: selectionMoment=callsignChangedBack, serialGiven=sent
// Proves: TC-085-007-E
#[test]
fn contest_selected_anew_under_another_callsign_begins_at_1_for_the_first_too() {
    let mut b = selected();
    b.serial_sent(1);
    b.restart_as("DL1XYZ");
    b.select(Some((digi(), T0 + 10 * MINUTE_MS)));
    b.restart_as(SHACK_CALL);
    assert_next(&mut b, 1, "another moment than its entry");
    b.serial_sent(1);
    b.restart();
    assert_next(&mut b, 2, "the entry has the moment now");
}

// Factor: serialGiven=sentNotStored, selectionMoment=nextSelection
// Proves: TC-085-007-E
#[test]
fn selection_whose_write_fails_begins_at_1_for_the_run() {
    let mut b = selected();
    b.serial_sent(1);
    b.store.answers(StoreAnswer::Failed);
    b.select(Some((contest("CQWWDIGI", None), T0 + 10 * MINUTE_MS)));
    assert_next(&mut b, 1, "for the run");
    b.store.answers(StoreAnswer::Product);
    b.complete("A", qso(1));
    b.restart();
    assert_next(&mut b, 1, "kept with the next write that succeeds");
}

// Factor: selectionMoment=selectedAtStart, the read waits for the file
// Proves: TC-085-007-E
#[test]
fn serial_sent_during_the_read_counts_after_it() {
    let mut b = selected();
    b.serial_sent(1);
    b.stop();
    b.store.answers(StoreAnswer::Locked);
    b.start();
    b.serial_sent(2);
    b.store.answers(StoreAnswer::Product);
    b.run();
    assert_next(&mut b, 3, "the serial kept, then the one sent");
    b.restart();
    assert_next(&mut b, 3, "kept");
}

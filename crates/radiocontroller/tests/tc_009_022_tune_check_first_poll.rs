//! TC-009-022: a Tune check waits for the end of the first poll of a new link ('CL-009-11').

mod common;

use common::radio::{Does, X};
use common::{Setup, World, A};
use wsjt_rust_transmit::TransmitterUse::ForTune;

fn linked() -> World {
    World::linked(Setup::cat().direct())
}

#[track_caller]
fn link_goes_missing(w: &mut World) {
    w.port_fails();
    w.until("the link closed", 100, |w| w.rc.link_closed());
}

/// How the check of a request ended: whether it was approved.
#[track_caller]
fn check_ended(w: &mut World, mark: usize) -> bool {
    w.until("the end of the check", 15_000, |w| {
        !w.approvals(mark, A).is_empty() || !w.refusals(mark, A).is_empty()
    });
    !w.approvals(mark, A).is_empty()
}

/// A link made anew, with the slice still live, on which a reading of the first poll gets no
/// answer, `times` in a row. Gives the mark of the new link; the reading in work is the first of
/// these.
#[track_caller]
fn first_poll_unanswered(times: usize) -> (World, usize) {
    let mut w = linked();
    link_goes_missing(&mut w);
    let link = w.mark();
    // The attempt reads the dial once, and then the first poll does.
    w.radio.once(X::ReadFrequency, Does::AnswersAfter(5));
    w.radio.times(X::ReadFrequency, Does::NoAnswer, times);
    w.until("the reading of the first poll", 10_000, |w| {
        w.count(link, X::ReadFrequency) == 2
    });
    assert_eq!(w.not_ready(), []);
    assert!(w.slice(A).slice_live, "live since the link before");
    (w, link)
}

// Tune must wait for the first poll so a failed dial read cannot let the tone out on the
// wrong frequency.
// Proves: TC-009-022
#[test]
fn a_check_waits_for_the_end_of_a_first_poll_whose_reading_got_no_answer() {
    let (mut w, link) = first_poll_unanswered(1);
    let mark = w.mark();
    w.request(A, ForTune);
    assert!(check_ended(&mut w, mark), "approved");
    assert_eq!(w.not_ready(), []);
    let reads = w.ends_of(link, X::ReadFrequency);
    assert!(reads[1].1.is_err() && reads[2].1.is_ok(), "{reads:?}");
    let released = w.times_of(link, X::Release);
    assert_eq!(released.len(), 1);
    assert!(reads[2].0 <= released[0], "after the answer");
    for read in [X::ReadRadioMode, X::ReadSplit, X::ReadVox] {
        let ended = w.ends_of(link, read);
        assert!(ended[0].0 <= released[0], "{read:?}: the first poll ended");
    }
    assert_eq!(w.count(link, X::Open), 1);
    w.until_keyed();
}

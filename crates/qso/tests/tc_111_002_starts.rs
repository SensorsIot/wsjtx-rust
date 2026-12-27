//! TC-111-002 "A start that begins nothing".
//!
//! What holds at every start stands in `Bench::start`: a start refused leaves the QSO's context and
//! its message as they are, and one not refused begins.

mod common;

use common::*;
use wsjt_rust_settings::SettingChange;

/// A nonstandard callsign of the shack: no message carries it with another nonstandard one.
const OWN_NONSTANDARD: &str = "PJ4/HB9BLA";

// Proves: TC-111-002
#[test]
fn a_start_while_the_slice_is_not_live_is_refused_and_none_waits() {
    let mut b = Bench::with(|s| s.values.slice_live = false);
    b.call(his_cq());
    b.assert_not_started();
    assert_eq!(b.refused(), [StartRefusal::SliceNotLive]);
    b.start_cq();
    b.assert_not_started();
    assert_eq!(b.refused(), [StartRefusal::SliceNotLive]);
    b.values.borrow_mut().slice_live = true;
    b.to(b.now() + MINUTE_MS);
    b.assert_not_started();
    assert_eq!(b.take(), [], "nothing is sent when the slice is live again");
    b.start_cq();
    assert!(b.active(), "a start after it is taken");
    assert_eq!(b.refused(), []);
}

// Proves: TC-111-002
#[test]
fn a_call_whose_messages_cannot_be_made_is_refused_and_the_qso_goes_on_as_it_was() {
    let mut b = Bench::with(|s| {
        let callsign = SettingChange::Callsign(OWN_NONSTANDARD.into());
        s.settings.push(callsign);
    });
    b.call(his_cq());
    b.transmit();
    let (text, dialogue) = (b.text(), b.qso.dialogue().to_vec());
    assert!(text.is_some(), "inconclusive: a message to send");
    assert_eq!(dialogue.len(), 1, "inconclusive: its Tx1");
    b.take();
    b.call(nonstandard("CQ PJ4/W9XYZ"));
    assert_eq!(b.refused(), [StartRefusal::CallsignsNotSendable]);
    assert_eq!(b.take(), [], "nothing is given");
    assert_eq!((b.text(), b.other().as_deref()), (text, Some(HIS)));
    assert_eq!(b.qso.dialogue(), dialogue);
    b.hear(standard("<PJ4/HB9BLA>", HIS, "-12"));
    assert_eq!(b.step(), State::RogerSignalReport.step(), "it goes on");
    assert_eq!(b.qso.dialogue().len(), 2);
}

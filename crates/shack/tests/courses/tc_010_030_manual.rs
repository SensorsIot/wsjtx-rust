//! TC-010-030 'In manual only the operator's double-click starts, and nothing is sent after an end'.

use wsjt_rust_auto::{LeaveReason, Leaving};
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_qso::StartRefusal;
use wsjt_rust_receive::operating_mode_figures::FT8_PERIOD_MS;
use wsjt_rust_settings::AutoKeys;

use crate::bench::{auto_keys, leave_modes, station, strategy, Station};
use crate::messages::{his_cq, standard, to_me, MessageExt};
use crate::{HIS, OWN};

const OTHER: &str = "W9XYZ";
/// How many periods a station goes on that gets nothing.
const GOES_ON: usize = 4;

/// Auto off, he is given up after 3 calls.
fn manual() -> Station {
    station(strategy(auto_keys(3)))
}

fn cq_text() -> String {
    format!("CQ {OWN} JN47")
}

fn left(leave_reason: LeaveReason) -> Option<Leaving> {
    Some(Leaving {
        other_callsign: HIS.into(),
        leave_reason,
    })
}

/// The operator has double-clicked his CQ, and he has answered with his report: R and our report is
/// to be sent.
fn qso_answered() -> Station {
    let mut s = manual();
    s.round(vec![his_cq()]);
    assert_eq!(s.double_click(&his_cq().content), None);
    s.round(vec![to_me("-12")]);
    assert_eq!(s.message(), Some(format!("{HIS} {OWN} R-07")));
    s
}

/// Nothing is sent in the coming periods, in which these messages are decoded.
#[track_caller]
fn nothing_is_sent(s: &mut Station, heard: &[DecodedMessage]) {
    for _ in 0..GOES_ON {
        assert_eq!(s.message(), None);
        assert_eq!(s.round(heard.to_vec()), None);
    }
    assert_eq!(s.message(), None);
}

/// Nothing is sent, also when he calls, until the double-click on his call.
#[track_caller]
fn silent_until_the_double_click(s: &mut Station, his_call: DecodedMessage, ours: &str) {
    nothing_is_sent(s, std::slice::from_ref(&his_call));
    assert_eq!(s.double_click(&his_call.content), None);
    assert_eq!(s.message().as_deref(), Some(ours));
    assert_eq!(s.round(Vec::new()).as_deref(), Some(ours));
}

// Proves: TC-010-030
#[test]
fn a_cq_goes_on_when_a_station_answers_and_its_qso_starts_at_the_double_click() {
    let mut s = manual();
    s.round(Vec::new());
    assert_eq!(s.start_cq(), None);
    let his_answer = standard(OWN, OTHER, "EN37");
    for _ in 0..3 {
        assert_eq!(s.round(vec![his_answer.clone()]), Some(cq_text()));
        assert_eq!(s.message(), Some(cq_text()));
        assert_eq!(s.other(), None);
    }
    assert_eq!(s.double_click(&his_answer.content), None);
    assert_eq!(s.message(), Some(format!("{OTHER} {OWN} -07")));
    s.round(vec![standard(OWN, OTHER, "R-12")]);
    s.round(vec![standard(OWN, OTHER, "73")]);
    assert_eq!(s.logged(), [OTHER]);
    nothing_is_sent(&mut s, &[]);
}

// Proves: TC-010-030
#[test]
fn a_double_click_during_a_qso_calls_the_other_station_and_a_later_one_goes_on_with_the_first() {
    let mut s = qso_answered();
    let r_report = format!("{HIS} {OWN} R-07");
    let other_cq = standard("CQ", OTHER, "EN37");
    let sent = s.round(vec![other_cq.clone(), to_me("-12")]);
    assert_eq!(sent.as_ref(), Some(&r_report));

    assert_eq!(s.double_click(&other_cq.content), None);
    assert_eq!(s.other().as_deref(), Some(OTHER));
    let to_other = format!("{OTHER} {OWN} JN47");
    assert_eq!(s.message().as_ref(), Some(&to_other));
    // Of another strength than before, so that the report of the earlier QSO shows.
    let his_rrr = to_me("RRR").snr(3);
    assert_eq!(s.round(vec![his_rrr.clone()]).as_ref(), Some(&to_other));
    assert_eq!(s.logged(), [""; 0], "the first QSO ended unlogged");

    assert_eq!(s.double_click(&his_rrr.content), None);
    assert_eq!(s.other().as_deref(), Some(HIS));
    let ours = format!("{HIS} {OWN} 73");
    assert_eq!(s.message().as_ref(), Some(&ours));
    let dialogue = s.dialogue();
    assert!(dialogue.contains(&to_me("-12").content), "{dialogue:?}");
    assert!(dialogue.contains(&r_report), "{dialogue:?}");
    assert_eq!(s.round(Vec::new()).as_ref(), Some(&ours));

    assert_eq!(s.logged(), [HIS]);
    let record = s.records().remove(0);
    assert_eq!(record.rst_sent.as_deref(), Some("-07"));
    assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
    // The start is one period before the first Tx3 ('CL-085-02').
    assert_eq!(
        record.time_on,
        time_of_day(s.first_sent(&r_report) - FT8_PERIOD_MS)
    );
    nothing_is_sent(&mut s, &[]);
}

/// HHMMSS of UTC.
fn time_of_day(ms: i64) -> String {
    let seconds = ms / 1000 % 86_400;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}{minutes:02}{:02}", seconds % 60)
}

// Proves: TC-010-030
#[test]
fn a_station_that_does_not_answer_is_given_up_after_leave_calls_and_answered_at_the_double_click() {
    let mut s = manual();
    s.round(vec![his_cq()]);
    assert_eq!(s.double_click(&his_cq().content), None);
    let ours = format!("{HIS} {OWN} JN47");
    for call in 1..=3 {
        assert_eq!(s.message().as_ref(), Some(&ours), "before call {call}");
        assert_eq!(s.round(vec![his_cq()]).as_ref(), Some(&ours));
    }
    assert_eq!(s.message(), None);
    assert_eq!(s.left(), left(LeaveReason::Repetitions));
    silent_until_the_double_click(&mut s, to_me("FN42"), &format!("{HIS} {OWN} -07"));
}

// Proves: TC-010-030
#[test]
fn a_cq_without_an_answer_ends_after_cq_calls_until_the_operator_starts_again() {
    let keys = AutoKeys {
        cq_calls: 2,
        ..auto_keys(3)
    };
    let mut s = station(strategy(keys));
    s.round(Vec::new());
    assert_eq!(s.start_cq(), None);
    for call in 1..=keys.cq_calls {
        assert_eq!(s.message(), Some(cq_text()), "before CQ {call}");
        assert_eq!(s.round(Vec::new()), Some(cq_text()));
    }
    nothing_is_sent(&mut s, &[]);
    assert_eq!(s.start_cq(), None);
    assert_eq!(s.round(Vec::new()), Some(cq_text()));
}

// Proves: TC-010-030
#[test]
fn a_station_that_repeats_without_end_is_given_up_by_each_leave_mode_and_gets_nothing_more() {
    for (keys, calls, leave_reason) in leave_modes() {
        let mut s = station(strategy(keys));
        s.round(vec![his_cq()]);
        assert_eq!(s.double_click(&his_cq().content), None);
        s.round(vec![to_me("-12")]);
        let ours = format!("{HIS} {OWN} R-07");
        for call in 1..=calls {
            assert_eq!(s.message().as_ref(), Some(&ours), "{leave_reason:?} {call}");
            assert_eq!(s.round(vec![to_me("-12")]).as_ref(), Some(&ours));
        }
        assert_eq!(s.left(), left(leave_reason));
        nothing_is_sent(&mut s, &[to_me("-12")]);
        assert_eq!(s.logged(), [""; 0]);
    }
}

// Proves: TC-010-030
#[test]
fn each_double_click_on_a_repeat_after_a_logged_qso_gives_one_73_and_no_second_record() {
    let mut s = qso_answered();
    s.round(vec![to_me("RRR")]);
    let ours = format!("{HIS} {OWN} 73");
    assert_eq!(s.round(Vec::new()).as_ref(), Some(&ours));
    assert_eq!(s.logged(), [HIS], "our 73 has logged the QSO");

    assert_eq!(s.start_cq(), None);
    for _ in 0..2 {
        assert_eq!(s.round(vec![to_me("RRR")]), Some(cq_text()));
        assert_eq!(s.message(), Some(cq_text()), "nothing for him");
    }
    assert_eq!(s.double_click(&to_me("RRR").content), None);
    assert_eq!(s.message().as_ref(), Some(&ours));
    assert_eq!(s.round(vec![to_me("RRR")]).as_ref(), Some(&ours));
    nothing_is_sent(&mut s, &[to_me("RRR")]);

    assert_eq!(s.double_click(&to_me("RRR").content), None);
    assert_eq!(s.round(vec![to_me("73")]).as_ref(), Some(&ours));
    assert_eq!(s.message(), None, "one for each double-click");

    let refused = s.double_click(&to_me("73").content);
    assert_eq!(refused, Some(StartRefusal::AlreadyLogged));
    nothing_is_sent(&mut s, &[]);

    assert_eq!(s.logged(), [HIS]);
    let record = s.records().remove(0);
    assert_eq!(record.rst_sent.as_deref(), Some("-07"));
    assert_eq!(record.rst_rcvd.as_deref(), Some("-12"));
}

// Proves: TC-010-030
#[test]
fn nothing_is_sent_after_halt_qso_until_the_next_double_click() {
    let mut s = qso_answered();
    s.halt_qso();
    silent_until_the_double_click(&mut s, to_me("-12"), &format!("{HIS} {OWN} R-07"));
}

// Proves: TC-010-030
#[test]
fn nothing_is_sent_after_an_emergency_halt_until_the_next_double_click() {
    let mut s = qso_answered();
    s.emergency_halt();
    silent_until_the_double_click(&mut s, to_me("-12"), &format!("{HIS} {OWN} R-07"));
}

// Proves: TC-010-030
#[test]
fn nothing_is_sent_after_a_double_click_and_halt_qso_whichever_of_the_two_stations_calls() {
    let mut s = qso_answered();
    let other_cq = standard("CQ", OTHER, "EN37");
    s.round(vec![other_cq.clone()]);
    assert_eq!(s.double_click(&other_cq.content), None);
    assert_eq!(s.other().as_deref(), Some(OTHER));
    s.halt_qso();
    nothing_is_sent(&mut s, &[standard(OWN, OTHER, "EN37")]);
    silent_until_the_double_click(&mut s, to_me("-12"), &format!("{HIS} {OWN} R-07"));
}

// Proves: TC-010-030
#[test]
fn receive_turning_not_ready_ends_the_qso_at_once_and_nothing_is_sent_until_the_double_click() {
    let mut s = qso_answered();
    s.receive_ready(false);
    assert_eq!(s.message(), None);
    assert_eq!(s.other(), None);
    nothing_is_sent(&mut s, &[]);
    s.receive_ready(true);
    silent_until_the_double_click(&mut s, to_me("-12"), &format!("{HIS} {OWN} R-07"));
}

// Proves: TC-010-030
#[test]
fn a_qso_left_over_when_auto_goes_off_runs_on_and_is_given_up_after_leave_calls() {
    let mut s = manual();
    s.auto(true);
    s.round(vec![his_cq()]);
    s.round(vec![to_me("-12")]);
    let ours = format!("{HIS} {OWN} R-07");
    assert_eq!(s.message().as_ref(), Some(&ours));
    s.auto(false);
    for call in 1..=3 {
        assert_eq!(s.message().as_ref(), Some(&ours), "before call {call}");
        assert_eq!(s.round(Vec::new()).as_ref(), Some(&ours));
    }
    assert_eq!(s.left(), left(LeaveReason::Repetitions));
    nothing_is_sent(&mut s, &[]);
    assert_eq!(s.logged(), [""; 0]);
}

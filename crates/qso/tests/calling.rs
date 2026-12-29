//! Calls and replies from the operator's choice through the final transmission.

mod common;

use common::*;
use wsjt_rust_qso::{
    CallStation, LeaveReason, Message, MoveToFreeSlot, NoFreeSlot, QSOEnd, QSOEnded, StartRefusal,
    StartRefused, TransmissionCompleted,
};
use wsjt_rust_ranking::{receive::PeriodDecoded, RankedList};
use wsjt_rust_receive::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::LeaveMode;

// A second CQ request and an unselected answer must not buy another transmission.
// Proves: TC-010-050
#[test]
fn cq_stops_at_the_last_start_without_waiting_for_a_list() {
    let mut b = Bench::with(|s| s.values.strategy.auto_keys.cq_calls = 2);
    b.start_cq();
    b.transmit();
    b.start_cq();
    b.hear(to_me("FN42"));
    let mut own = standard("CQ", OWN, "JN47");
    own.period_start_ms = T0 + 30_000;
    let refusal = b.start(|q| {
        q.call_station(CallStation {
            received_message: own,
        })
    });
    assert_eq!(
        refusal,
        Some(StartRefused {
            reason: StartRefusal::StationNotCallable
        })
    );
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
    assert_eq!(b.other(), None);
    assert!(ends(&b.take()).is_empty());
    let last = b.transmit();
    b.assert_not_started();
    assert_eq!(
        ends(&b.take()),
        [QSOEnded {
            how_ended: QSOEnd::CqCallsMade,
            period_start_ms: Some(T0 + last),
        }]
    );
    b.hear(to_me("-12"));
    b.assert_not_started();
    assert!(b.log.borrow().records().is_empty());
}

fn list(b: &mut Bench, period: i64, complete: bool) {
    b.to(period + b.period_ms());
    b.end_period(period);
    let ranked = RankedList {
        period_decoded: PeriodDecoded {
            period_start_ms: T0 + period,
            first_number: 0,
            next_number: 0,
            complete,
            transmit_period: false,
            decoded_late: false,
        },
        ranked_messages: vec![],
        off_band: false,
        tally: None,
    };
    b.tell(|q| q.ranked_list(&ranked));
}

fn unanswered(b: &mut Bench) {
    let sent = b.transmit();
    list(b, sent + b.period_ms(), true);
}

// A repeated list must not cost a call, and a reply must give the operator a fresh allowance.
// Proves: TC-010-050
#[test]
fn calls_count_once_and_progress_resets_the_limit() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(2);
    });
    b.call(his_cq());
    let first = b.transmit() + b.period_ms();
    list(&mut b, first, false);
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 0);
    list(&mut b, first, true);
    list(&mut b, first, true);
    assert!(b.active(), "the same list cannot use both calls");
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 1);
    let reply = b.transmit() + b.period_ms();
    b.hear_of(to_me("-12"), reply);
    assert!(b.qso.qso_counts().unwrap().has_answered);
    list(&mut b, reply, true);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 2);
    unanswered(&mut b);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 1);
    unanswered(&mut b);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
    assert_eq!(ends(&b.take())[0].how_ended, QSOEnd::GivenUp);
    assert!(b.log.borrow().records().is_empty());
}

// A silent station must be left at the minute limit even when the shack could not transmit.
// Proves: TC-010-050
#[test]
fn silence_is_measured_from_the_selected_period() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::UntilLogged;
        keys.gone_minutes = Some(1);
    });
    b.call_of(his_cq(), 0);
    list(&mut b, 30_000, true);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 1);
    list(&mut b, 60_000, true);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Gone);
}

// A contest must stop calling after the allowed change points even if the offset stays put.
// Proves: TC-010-050
#[test]
fn the_point_after_the_last_change_ends_the_call() {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Contest;
        keys.move_every_no_reports = 2;
        keys.tx_changes = Some(1);
    });
    b.call(his_cq());
    unanswered(&mut b);
    assert_eq!(b.qso.qso_counts().unwrap().change_points, 0);
    unanswered(&mut b);
    assert_eq!(b.qso.qso_counts().unwrap().change_points, 1);
    unanswered(&mut b);
    assert_eq!(b.qso.leave_count().unwrap().remaining, 0);
    unanswered(&mut b);
    b.assert_not_started();
    assert_eq!(
        b.qso.left().unwrap().leave_reason,
        LeaveReason::TxChangesUsed
    );
}

fn finish_rrr(b: &mut Bench, period: i64) {
    let sent_message = Message {
        content: format!("{HIS} {OWN} RRR"),
        frequency_hz: b.values.borrow().tx_offset_hz,
        period_start_ms: T0 + period,
        snr_db: None,
    };
    b.tell(|q| q.transmission_completed(TransmissionCompleted { sent_message }));
}

// A late finish from an interrupted RRR must not put an unfinished QSO in the log.
// Proves: TC-010-051
#[test]
fn only_a_whole_rrr_of_the_running_qso_can_log_at_halt() {
    let mut b = Bench::in_state(State::Rogers);
    let first = b.transmit();
    b.halt();
    assert_eq!(ended(&b.take()), [false]);
    b.call(to_me("R-12"));
    finish_rrr(&mut b, first);
    b.halt();
    assert_eq!(ended(&b.take()), [false]);
    assert!(b.log.borrow().records().is_empty());

    b.call(to_me("R-12"));
    let sent = b.transmit();
    finish_rrr(&mut b, sent);
    assert!(b.log.borrow().records().is_empty());
    b.halt();
    let calls = b.take();
    assert_eq!(ended(&calls), [true]);
    assert_eq!(completed(&calls).len(), 1);
    assert_eq!(b.log.borrow().records().len(), 1);
    assert!(b.qso.left().is_none());
    b.call(to_me("R-12"));
    assert!(!b.active());
    assert!(b.qso.a_priori_context().qso_active);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RRR"));
    b.transmit();
    b.assert_not_started();
    let calls = b.take();
    assert!(completed(&calls).is_empty());
    assert!(ends(&calls).is_empty());
    assert_eq!(b.log.borrow().records().len(), 1);
}

// Working the station logged last again must notify the controls without duplicating the record.
// Proves: TC-010-051
#[test]
fn a_second_completion_on_the_same_band_and_mode_goes_to_the_controls() {
    let mut b = Bench::ft4();
    b.call(to_me("R-12"));
    b.transmit();
    assert_eq!(completed(&b.take()).len(), 1);
    assert_eq!(b.log.borrow().records().len(), 1);

    b.call(his_cq());
    assert!(b.active());
    b.transmit();
    b.hear(to_me("R-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA RR73"));
    b.transmit();
    b.assert_not_started();
    let calls = b.take();
    assert_eq!(ended(&calls), [true]);
    assert!(completed(&calls).is_empty());
    let notified: Vec<_> = calls
        .iter()
        .filter_map(|call| match call {
            Call::InLogAlready(item) => Some(item.other_callsign.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notified, [HIS]);
    assert_eq!(b.log.borrow().records().len(), 1);
}

// A resumed contest QSO must retain both exchanges without spending a second serial.
// Proves: TC-010-051
#[test]
fn a_resumed_roundup_qso_keeps_the_sent_serial_in_the_record() {
    let mut b = Bench::exchanging(Activity::Rtty, "#");
    b.call(his_cq());
    b.transmit();
    assert_eq!(serials(&b.take()), [1]);
    b.halt();
    assert!(b.log.borrow().records().is_empty());
    b.call(rtty(OWN, HIS, false, 579, "0013"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R 549 0001"));
    b.transmit();
    assert!(serials(&b.take()).is_empty());
    b.hear(to_me("RR73"));
    b.transmit();
    let records = completed(&b.take());
    assert_eq!(records.len(), 1);
    let q = &records[0];
    assert_eq!(q.stx.as_deref(), Some("0001"));
    assert_eq!(q.srx.as_deref(), Some("0013"));
    assert_eq!(q.stx_string.as_deref(), Some("549 0001"));
    assert_eq!(q.srx_string.as_deref(), Some("579 0013"));
    assert_eq!(b.log.borrow().records().len(), 1);
}

// A late reply may recover an interrupted QSO until its last millisecond without reviving it later.
// Proves: TC-010-051
#[test]
fn a_late_acknowledgement_recovers_only_an_unexpired_report() {
    for (delay, expected) in [(1_800_000, Some("-07")), (1_800_001, None)] {
        let mut b = Bench::in_state(State::SignalReport);
        b.transmit();
        b.halt();
        let end = b.now();
        b.to(end + delay);
        b.call_of(to_me("RR73"), b.next_period(Even) - 2 * b.period_ms());
        assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA 73"));
        b.transmit();
        let records = completed(&b.take());
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].rst_sent.as_deref(), expected, "{delay} ms");
    }
}

// The Hound must fall silent at both limits and log only the Fox's RR73 after a fresh report.
// Proves: TC-010-052
#[test]
fn the_hound_can_resume_after_both_limits() {
    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq());
    let limit = b.now() + 300_000;
    b.to(limit - 1);
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    b.to(limit);
    assert!(b.hound_limit_reached());
    b.hear(to_me("-12").snr(-9));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-09"));
    assert_eq!(b.values.borrow().tx_offset_hz, HZ);
    let limit = b.now() + 11 * b.period_ms();
    b.to(limit - 1);
    assert!(!b.hound_limit_reached());
    b.to(limit);
    assert!(b.hound_limit_reached());
    b.hear(to_me("-12").snr(-9));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-09"));
    assert_eq!(b.values.borrow().tx_offset_hz, HZ - 300.0);
    b.transmit();
    b.hear(to_me("RRR"));
    assert!(b.active());
    assert!(b.log.borrow().records().is_empty());
    b.hear(to_me("RR73"));
    b.assert_not_started();
    assert_eq!(b.log.borrow().records().len(), 1);
    assert_eq!(completed(&b.take()).len(), 1);
}

// Leaving the Hound after a timeout must not put the same reply back on the air.
// Proves: TC-010-052
#[test]
fn leaving_the_hound_keeps_a_timed_out_reply_silent() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    b.to(b.now() + 11 * b.period_ms());
    assert!(b.hound_limit_reached());
    b.set_activity(Activity::None);
    assert_eq!(b.text(), None);
    let period = b.next_period(Even);
    b.hear_of(to_me("-12"), period);
    assert!(b.hound_limit_reached());
    list(&mut b, period, true);
    b.assert_not_started();
    assert_eq!(ends(&b.take())[0].how_ended, QSOEnd::Halted);
    assert!(b.qso.left().is_none());
    assert!(b.log.borrow().records().is_empty());
}

// A busy station must not move our signal, and Free must keep clear of his newest frequency.
// Proves: TC-010-053
#[test]
fn free_respects_the_latest_signal_or_refuses_without_a_move() {
    let mut b = Bench::in_state(State::Replying);
    let text = b.text();
    let mut busy = standard(OTHER, HIS, "-09");
    busy.frequency_hz = 1500.0;
    b.hear(busy);
    assert_eq!(b.qso.busy_with(), Some(OTHER));
    assert_eq!(b.values.borrow().tx_offset_hz, TX_HZ);
    b.tell(|q| {
        assert_eq!(
            q.move_to_free_slot(MoveToFreeSlot),
            Err(NoFreeSlot {
                move_to_free_slot: MoveToFreeSlot
            })
        )
    });
    assert_eq!(b.values.borrow().tx_offset_hz, TX_HZ);
    let slot = |tx_offset_hz, db| FreeSlotGridOffset {
        tx_offset_hz,
        level_db: Some(db),
        decoded: false,
    };
    b.values.borrow_mut().free_slots = Some(FreeSlotStatus {
        slots: vec![FreeSlot {
            lo_hz: 1200,
            hi_hz: 1600,
        }],
        grid_offsets: vec![slot(1200, -15), slot(1450, -30), slot(1800, -40)],
    });
    b.tell(|q| assert_eq!(q.move_to_free_slot(MoveToFreeSlot), Ok(())));
    assert_eq!(b.values.borrow().tx_offset_hz, 1200.0);
    assert_eq!(b.text(), text);
    assert_eq!(b.rx_offset_hz() as f64, HZ);
    b.hear(to_me("-12"));
    assert_eq!(b.qso.busy_with(), None);
}

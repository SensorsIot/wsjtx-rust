//! Calls and replies from the operator's choice through the final transmission.

mod common;

use common::*;
use wsjt_rust_qso::{
    CallStation, LeaveReason, Message, MoveToFreeSlot, NoFreeSlot, QSOEnd, QSOEnded, StartRefusal,
    StartRefused, TransmissionCompleted,
};
use wsjt_rust_ranking::band_picture as rp;
use wsjt_rust_ranking::qso::{QSOExchange, QSOExchangeKind};
use wsjt_rust_ranking::{receive::PeriodDecoded, RankedList, RankedMessage, RankingResultKind};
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
    list_of(b, period, complete, vec![]);
}

/// The CQ of a station as ranking gives it.
fn cq_of_ranking(callsign: &str, grid: &str, period: i64) -> rp::DecodedMessage {
    let field = |callsign_kind, text: &str| rp::CallsignField {
        callsign_kind,
        text: Some(text.into()),
        hash_bits: None,
        hash_value: None,
    };
    rp::DecodedMessage {
        content: format!("CQ {callsign} {grid}"),
        frequency_hz: HZ,
        period_start_ms: T0 + period,
        snr_db: SNR,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: Some(rp::MessageFamily::Standard),
        fields: Some(rp::PayloadFields::Standard(rp::StandardFields {
            to_callsign: field(rp::CallsignFieldKind::IsToken, "CQ"),
            from_callsign: field(rp::CallsignFieldKind::IsCallsign, callsign),
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Grid,
                text_value: Some(grid.into()),
                numeric_value: None,
            },
        })),
        message_number: 0,
        for_rx_frequency: false,
    }
}

/// The list of a period with the CQs of these stations (callsign, grid locator), each with a rank,
/// the first the best.
fn list_of(b: &mut Bench, period: i64, complete: bool, cqs: Vec<(&str, &str)>) {
    let ranked = |(rank, (callsign, grid)): (u32, (&str, &str))| RankedMessage {
        decoded_message: cq_of_ranking(callsign, grid, period),
        dxpedition_addressee: None,
        rank: Some(rank),
        result_kind: Some(RankingResultKind::Candidate),
        grey: false,
        why: None,
        contest_result: None,
        dxcc_entity: None,
        grid_distance: None,
        grid_square: None,
        flags: Vec::new(),
        callsign_standing: None,
        highlight: None,
        highlight_class: None,
    };
    let ranked_messages = (1..).zip(cqs).map(ranked).collect();
    // A late list comes now.
    b.to((period + b.period_ms()).max(b.now()));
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
        ranked_messages,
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

// In a contest the most valuable station that hears us must not be left for its silence, and it must
// not hold the shack once a better one is there.
// Proves: TC-010-050
#[test]
fn a_station_that_hears_us_is_called_beyond_the_contest_limit_until_a_better_one_stands_before_him()
{
    let mut b = Bench::with(|s| {
        s.values.heard_by = Some(vec![HIS.into()]);
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Contest;
        keys.move_every_heard = 1;
        keys.tx_changes = Some(1);
    });
    let (he, another) = ((HIS, "FN42"), (OTHER, "EN37"));
    b.call(his_cq());
    // The second unanswered call is the first change point after the one allowed.
    for call in 1..=4 {
        let his_period = b.transmit() + b.period_ms();
        list_of(&mut b, his_period, true, vec![he, another]);
        assert!(b.active(), "he stands first and hears us: call {call}");
        assert!(b.qso.leave_count().unwrap().staying, "call {call}");
    }
    assert_eq!(b.qso.leave_count().unwrap().remaining, 0, "the limit used");
    assert!(b.qso.left().is_none());

    let his_period = b.transmit() + b.period_ms();
    list_of(&mut b, his_period, true, vec![another, he]);
    b.assert_not_started();
    assert_eq!(
        b.qso.left().unwrap().leave_reason,
        LeaveReason::TxChangesUsed,
        "given up at the list in which a better station stands before him"
    );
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

/// The QSO goes on without a message ready: what it has sent may have been its last call.
#[track_caller]
fn waits(b: &Bench, why: &str) {
    assert!(b.active(), "the QSO goes on: {why}");
    assert_eq!(b.text(), None, "{why}");
    assert!(b.qso.end_pending(), "{why}");
    let left = b.qso.leave_count();
    assert!(left.is_some(), "the calls left stay shown: {why}");
}

/// The next call is ready.
#[track_caller]
fn next_call_is_ready(b: &Bench, why: &str) {
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"), "{why}");
    assert!(!b.qso.end_pending(), "{why}");
}

/// The shack calls HIS, whom it leaves after this many unanswered calls.
fn calling_with_a_limit_of(calls: i64) -> Bench {
    let mut b = Bench::with(|s| {
        let keys = &mut s.values.strategy.auto_keys;
        keys.leave_mode = LeaveMode::Calls;
        keys.leave_calls = Some(calls);
    });
    b.call(his_cq());
    b
}

// A message held back a call too early makes the next call start late or costs it; one still ready
// after the last call keys the transmitter for a station that is given up.
// Proves: TC-010-050
#[test]
fn the_next_call_stays_ready_after_every_unanswered_call_but_the_last() {
    for (leave_mode, last) in [(LeaveMode::Calls, 3), (LeaveMode::Contest, 4)] {
        let mut b = Bench::with(|s| {
            let keys = &mut s.values.strategy.auto_keys;
            keys.leave_mode = leave_mode;
            keys.leave_calls = Some(3);
            // The second change point ends the calls, one for every two of them.
            keys.move_every_no_reports = 2;
            keys.tx_changes = Some(1);
        });
        b.call(his_cq());
        for call in 1..last {
            let his_period = b.transmit() + b.period_ms();
            let why = format!("{leave_mode:?}, call {call} of {last}");
            next_call_is_ready(&b, &why);
            list(&mut b, his_period, true);
            next_call_is_ready(&b, &why);
        }
        let his_period = b.transmit() + b.period_ms();
        waits(&b, &format!("{leave_mode:?}, the last call"));
        list(&mut b, his_period, true);
        b.assert_not_started();
    }
}

// On a full band the list of a period can come during the next call. Counted only then, the call on
// the air is the last one, and a whole further call would go to a station given up.
// Proves: TC-010-050
#[test]
fn a_list_that_comes_during_the_last_call_withdraws_the_message_before_the_next_own_period() {
    let mut b = calling_with_a_limit_of(3);
    unanswered(&mut b);
    let after_the_second = b.transmit() + b.period_ms();
    let after_the_last = b.transmit() + b.period_ms();
    next_call_is_ready(
        &b,
        "one unanswered call is counted at the start of the third",
    );
    list(&mut b, after_the_second, true);
    assert_eq!(b.qso.qso_counts().unwrap().unanswered_calls, 2);
    waits(&b, "the late list makes the call on the air the last one");
    b.to(after_the_last + b.period_ms());
    waits(&b, "the next own period begins before his list is there");
    list(&mut b, after_the_last, true);
    b.assert_not_started();
    assert_eq!(b.qso.left().unwrap().leave_reason, LeaveReason::Repetitions);
}

// A period can be decoded only in part or not at all. That is no reason to give the station up, and
// without a message to send the shack would stay silent without end.
// Proves: TC-010-050
#[test]
fn after_the_last_call_an_incomplete_list_or_the_next_one_after_a_missing_list_lets_the_calls_go_on(
) {
    let mut b = calling_with_a_limit_of(2);
    unanswered(&mut b);
    let his_period = b.transmit() + b.period_ms();
    waits(&b, "the last call");
    list(&mut b, his_period, false);
    next_call_is_ready(&b, "the list of his period is incomplete");

    let sent = b.transmit();
    waits(&b, "the last call again");
    list(&mut b, sent, true);
    waits(
        &b,
        "the list of the period of the call itself says nothing of him",
    );
    // That of his period is missing, and the shack is silent in its own period after it.
    let own = sent + 2 * b.period_ms();
    b.to(own + b.period_ms() - 1);
    waits(&b, "no later list is there");
    list(&mut b, own, true);
    next_call_is_ready(&b, "the list of a later period");

    unanswered(&mut b);
    b.assert_not_started();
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
    hound_waits(
        &b,
        "the Fox's RRR neither completes the QSO nor changes the reply",
    );
    assert!(b.log.borrow().records().is_empty());
    b.hear(to_me("RR73"));
    b.assert_not_started();
    assert_eq!(b.log.borrow().records().len(), 1);
    assert_eq!(completed(&b.take()).len(), 1);
}

/// The Hound has sent its R and report and has no message ready.
#[track_caller]
fn hound_waits(b: &Bench, why: &str) {
    assert!(b.active(), "the QSO goes on: {why}");
    assert_eq!(b.text(), None, "{why}");
    assert!(b.qso.end_pending(), "{why}");
    assert!(!b.hound_limit_reached(), "no limit is reached: {why}");
}

// A Hound whose reply stays ready keys its transmitter although the Fox's late RR73 has completed the
// QSO; one whose reply does not come back stays silent, and the QSO with the DXpedition is lost.
// Proves: TC-010-052
#[test]
fn the_hounds_reply_comes_back_only_with_the_list_of_the_foxs_period_and_not_before_a_late_rr73() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    let reply = Some("K1ABC HB9BLA R-07");
    for complete in [false, true] {
        assert_eq!(b.text().as_deref(), reply);
        let sent = b.transmit();
        hound_waits(&b, "the reply has started");
        list(&mut b, sent, true);
        hound_waits(&b, "the list of its own period says nothing of the Fox");
        let his_period = sent + b.period_ms();
        b.to(his_period + b.period_ms());
        hound_waits(
            &b,
            "the next own period begins before the Fox's list is there",
        );
        list(&mut b, his_period, complete);
        assert_eq!(
            b.text().as_deref(),
            reply,
            "the Fox's list is there, complete: {complete}"
        );
        assert!(!b.qso.end_pending());
    }

    let his_period = b.transmit() + b.period_ms();
    b.to(his_period + b.period_ms() + 300);
    hound_waits(&b, "the Fox's period is not decoded yet");
    b.take();
    b.hear_of(to_me("RR73"), his_period);
    b.assert_not_started();
    assert!(!b.qso.end_pending());
    let calls = b.take();
    let is_ready = |call: &Call| matches!(call, Call::Message(Some(_), ..));
    assert!(
        !calls.iter().any(is_ready),
        "no message is given after the Fox's RR73: {calls:?}"
    );
    assert_eq!(completed(&calls).len(), 1);
    assert_eq!(b.log.borrow().records().len(), 1);
}

// Leaving the Hound after a timeout must not put the same reply back on the air, and a Hound at its
// limit no longer waits: it would hold the transmitter against the other stations without end.
// Proves: TC-010-052
#[test]
fn leaving_the_hound_keeps_a_timed_out_reply_silent() {
    let mut b = Bench::under(Activity::Hound);
    b.call(to_me("-12"));
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA R-07"));
    let limit = b.now() + 11 * b.period_ms();
    b.transmit();
    b.to(limit - 1);
    hound_waits(&b, "no list has come since the reply");
    b.to(limit);
    assert!(b.hound_limit_reached());
    assert!(!b.qso.end_pending(), "the limit ends the wait");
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

// A busy station must not move our signal, and Free must keep clear of his newest frequency and of a
// strong signal that nobody can decode, whose place counts as free.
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
    let offset = |tx_offset_hz, db, decoded| FreeSlotGridOffset {
        tx_offset_hz,
        level_db: Some(db),
        decoded,
    };
    let slot = |lo_hz| FreeSlot {
        lo_hz,
        hi_hz: lo_hz + 50,
    };
    let (beside_him, loud, on_a_station, quiet) = (1450, 1800, 2000, 2200);
    b.values.borrow_mut().free_slots = Some(FreeSlotStatus {
        slots: vec![slot(beside_him), slot(loud), slot(quiet)],
        grid_offsets: vec![
            offset(beside_him, 1, false),
            offset(loud, 25, false),
            offset(on_a_station, 0, true),
            offset(quiet, 3, false),
        ],
    });
    b.tell(|q| assert_eq!(q.move_to_free_slot(MoveToFreeSlot), Ok(())));
    assert_eq!(
        b.values.borrow().tx_offset_hz,
        quiet as f64,
        "Free goes to the quietest free place clear of him, not onto the strong signal nearer by"
    );
    assert_eq!(b.text(), text);
    assert_eq!(b.rx_offset_hz() as f64, HZ);
    b.hear(to_me("-12"));
    assert_eq!(b.qso.busy_with(), None);
}

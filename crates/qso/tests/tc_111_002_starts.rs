//! TC-111-002 "Starts". Base run: a CallStation while no QSO is active and the slice is live.
//!
//! What holds at every start stands in `Bench::start`: a start refused leaves the QSO as it is, and
//! after one not refused a QSO or a CQ is active.

mod common;

use common::*;
use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_settings::SettingChange;
use StartRefusal::*;

/// The highest contest serial the messages of euVHF and of rtty carry (CL-010-12).
const EU_VHF_SERIAL: i64 = 2047;
const RTTY_SERIAL: i64 = 7999;

/// A nonstandard callsign of the shack, of 10 characters, and those of 11 and of 12.
const OWN_10: &str = "PJ4/HB9BLA";
const OWN_11: &str = "PJ4/HB9BLAX";
const OWN_12: &str = "PJ4/HB9BLAXY";

/// A shack whose start is judged.
struct Shack {
    activity: Activity,
    exchange: Option<&'static str>,
    callsign: &'static str,
    grid: &'static str,
    next_serial: i64,
    slice_live: bool,
    auto_on: bool,
}

/// The shack of the base run.
const SHACK: Shack = Shack {
    activity: Activity::None,
    exchange: None,
    callsign: OWN,
    grid: OWN_GRID,
    next_serial: 1,
    slice_live: true,
    auto_on: false,
};

impl Shack {
    fn bench(&self) -> Bench {
        let b = Bench::with(|s| {
            s.values.activity = self.activity;
            s.values.qso_exchange = self.exchange.map(String::from);
            s.values.slice_live = self.slice_live;
            s.values.auto_on = self.auto_on;
            s.settings[0] = SettingChange::Callsign(self.callsign.into());
            s.settings[1] = SettingChange::GridLocator(self.grid.into());
        });
        if self.next_serial > 1 {
            b.serial_sent(self.next_serial - 1);
        }
        assert_eq!(b.log.borrow().next_contest_serial(), self.next_serial);
        b
    }

    fn told(&self) -> String {
        format!(
            "{:?} {:?} {} {} {}",
            self.activity, self.exchange, self.callsign, self.grid, self.next_serial
        )
    }

    /// The StartCQ is answered with this reason alone and begins nothing.
    #[track_caller]
    fn refuses_cq(&self, reason: StartRefusal) {
        let mut b = self.bench();
        b.start_cq();
        assert_eq!(b.refused(), [reason], "StartCQ: {}", self.told());
        b.assert_not_started();
        assert_eq!(b.take(), [], "StartCQ: {}", self.told());
    }

    /// The CallStation with this message is.
    #[track_caller]
    fn refuses_call(&self, message: DecodedMessage, reason: StartRefusal) {
        let text = message.content.clone();
        let mut b = self.bench();
        b.call(message);
        assert_eq!(b.refused(), [reason], "{text}: {}", self.told());
        b.assert_not_started();
        assert_eq!(b.take(), [], "{text}: {}", self.told());
    }

    /// The StartCQ, and the CallStation on HIS CQ.
    #[track_caller]
    fn refuses_both(&self, reason: StartRefusal) {
        self.refuses_cq(reason);
        self.refuses_call(his_cq(), reason);
    }

    #[track_caller]
    fn begins_cq(&self) {
        let mut b = self.bench();
        b.start_cq();
        assert_eq!(b.refused(), [], "StartCQ: {}", self.told());
        assert!(b.text().is_some(), "StartCQ: {}", self.told());
        assert_eq!(b.other(), None);
    }

    #[track_caller]
    fn begins_call(&self) {
        let mut b = self.bench();
        b.call(his_cq());
        assert_eq!(b.refused(), [], "his CQ: {}", self.told());
        assert_eq!(b.other().as_deref(), Some(HIS), "{}", self.told());
        assert!(b.text().is_some(), "his CQ: {}", self.told());
    }
}

/// The CQ of a nonstandard callsign.
fn nonstandard_cq() -> DecodedMessage {
    nonstandard("CQ PJ4/K1ABC")
}

// Proves: TC-111-002-P
#[test]
fn a_call_starts_sending() {
    let mut b = Bench::new();
    b.assert_not_started();
    b.call(his_cq());
    let tx1 = "K1ABC HB9BLA JN47";
    assert_eq!(b.text().as_deref(), Some(tx1));
    assert!(b.active());
    assert!(b.take().contains(&message_call(tx1, Some(HIS))));
    assert_eq!(b.refused(), []);
}

// Factor: trigger=byStartCQ
// Proves: TC-111-002-P
#[test]
fn a_start_cq_starts_calling_cq() {
    let mut b = Bench::new();
    b.start_cq();
    assert_eq!(b.text().as_deref(), Some("CQ HB9BLA JN47"));
    assert!(b.active());
    assert_eq!(b.other(), None);
    assert_eq!(b.take(), [message_call("CQ HB9BLA JN47", None)]);
    assert_eq!(b.refused(), []);
}

// Factor: trigger=notAStart
// Proves: TC-111-002-N
#[test]
fn no_message_no_setting_no_activity_and_no_halt_starts_anything() {
    let mut b = Bench::new();
    b.hear(to_me("FN42"));
    b.hear(to_me("-12"));
    b.hear(his_cq());
    b.save(SettingChange::CallFirst(false));
    b.save(SettingChange::CallFirst(true));
    b.save(SettingChange::RepetitionLimit(3));
    b.set_activity(Activity::WwDigi);
    b.set_activity(Activity::Hound);
    b.set_activity(Activity::None);
    b.set_auto(true);
    b.set_auto(false);
    b.halt();
    b.assert_not_started();
    let given = b.take();
    assert!(
        !given.iter().any(|c| matches!(c, Call::Message(Some(_), _))),
        "{given:?}"
    );
}

// Factor: before=inProgress
// Proves: TC-111-002-N
#[test]
fn a_start_during_a_qso_changes_nothing_and_is_not_refused() {
    let mut b = Bench::in_state(State::SignalReport);
    let text = b.text();
    b.call(standard("CQ", OTHER, "EN37"));
    // One that would begin nothing without the QSO too.
    b.call(free_text("TNX BOB 73"));
    b.start_cq();
    assert_eq!(b.take(), []);
    assert_eq!((b.text(), b.other().as_deref()), (text, Some(HIS)));
    assert_eq!(b.refused(), []);
}

// Factor: before=inCalling
// Proves: TC-111-002-P
#[test]
fn a_call_during_a_cq_starts_the_qso_in_its_place_and_ends_nothing() {
    let mut b = Bench::in_state(State::Calling);
    b.start_cq();
    assert_eq!(b.take(), [], "a second StartCQ");
    b.call(his_cq());
    assert_eq!(b.text().as_deref(), Some("K1ABC HB9BLA JN47"));
    assert_eq!(ended(&b.take()), [false; 0]);
    assert_eq!(b.refused(), []);
}

/// The repetition limit of the CQs that are halted.
const LIMIT: i64 = 2;

/// A sending in this state that the repetition limit has halted.
#[track_caller]
fn halted_at_the_repetition_limit(state: State, change: impl FnOnce(&mut Start)) -> Bench {
    let mut b = Bench::in_state_with(state, |s| {
        s.settings.push(SettingChange::RepetitionLimit(LIMIT));
        change(s);
    });
    for _ in 0..LIMIT {
        b.transmit();
    }
    assert_halted_at_the_repetition_limit(&b);
    assert!(!b.qso.dialogue().is_empty());
    b.take();
    b
}

#[track_caller]
fn assert_halted_at_the_repetition_limit(b: &Bench) {
    assert_eq!((b.text(), b.count()), (None, None));
    assert!(b.limit_reached());
    assert!(b.active());
}

// Factor: trigger=byStartCQ, before=inCallingHalted
// Proves: TC-111-002-P
#[test]
fn a_start_cq_at_a_cq_the_repetition_limit_has_halted_starts_the_cq_anew() {
    let mut b = halted_at_the_repetition_limit(State::Calling, |_| {});
    b.to(b.now() + MINUTE_MS);
    assert_halted_at_the_repetition_limit(&b);
    b.start_cq();
    let cq = "CQ HB9BLA JN47";
    assert_eq!(b.take(), [message_call(cq, None)], "and no QSOEnded");
    assert_eq!(b.refused(), []);
    assert_eq!(b.text().as_deref(), Some(cq));
    assert_eq!(b.count(), Some((0, LIMIT)));
    assert!(!b.limit_reached());
    assert_eq!(b.qso.dialogue(), []);
    assert!(b.active());
    assert_eq!(b.other(), None);
    // The new count runs to the limit too.
    b.transmit();
    assert_eq!(
        (b.text().as_deref(), b.count()),
        (Some(cq), Some((1, LIMIT)))
    );
    b.transmit();
    assert_halted_at_the_repetition_limit(&b);
    let counts: Vec<u32> = b.qso.dialogue().iter().map(|e| e.count).collect();
    assert_eq!(counts, [LIMIT as u32], "the entries of the new CQ alone");
}

// Factor: trigger=byStartCQ, before=inCallingHalted; what the new CQ makes anew and keeps, from the requirement
// Proves: TC-111-002-P
#[test]
fn the_cq_started_anew_has_the_present_grid_locator_and_the_same_parity_and_offsets() {
    let even = |s: &mut Start| s.values.own_parity = Even;
    let mut b = halted_at_the_repetition_limit(State::Calling, even);
    b.save(SettingChange::GridLocator("JN36".into()));
    b.take();
    let rx_offset = b.rx_offset_hz();
    b.start_cq();
    assert_eq!(b.take(), [message_call("CQ HB9BLA JN36", None)]);
    let values = b.values.borrow().clone();
    assert_eq!((values.own_parity, values.tx_offset_hz), (Even, TX_HZ));
    assert_eq!(b.rx_offset_hz(), rx_offset);
}

// Factor: trigger=byStartCQ, before=inCalling; one transmission under the limit, from the requirement
// Proves: TC-111-002-E
#[test]
fn a_start_cq_while_the_cq_is_sending_leaves_its_count_and_its_dialogue() {
    let mut b = Bench::in_state_with(State::Calling, |s| {
        s.settings.push(SettingChange::RepetitionLimit(LIMIT));
    });
    b.transmit();
    assert_eq!(b.count(), Some((1, LIMIT)));
    let before = (b.text(), b.qso.dialogue().to_vec());
    b.take();
    b.start_cq();
    assert_eq!(b.take(), []);
    assert_eq!(b.refused(), []);
    assert_eq!((b.text(), b.qso.dialogue().to_vec()), before);
    assert_eq!(b.count(), Some((1, LIMIT)));
}

// Factor: trigger=byStartCQ, before=inProgress; the QSO halted by the repetition limit, from the requirement
// Proves: TC-111-002-N
#[test]
fn a_start_cq_at_a_halted_qso_with_a_station_leaves_the_qso_as_it_is() {
    let mut b = halted_at_the_repetition_limit(State::Replying, |_| {});
    let dialogue = b.qso.dialogue().to_vec();
    b.start_cq();
    assert_eq!(b.take(), []);
    assert_eq!(b.refused(), []);
    assert_halted_at_the_repetition_limit(&b);
    assert_eq!(b.other().as_deref(), Some(HIS));
    assert_eq!(b.qso.dialogue(), dialogue);
}

// Factor: begunNothing=cqAtHaltedCQ, trigger=byStartCQ, before=inCallingHalted
// Proves: TC-111-002-N
#[test]
fn a_start_cq_that_begins_nothing_at_a_halted_cq_is_refused_and_the_cq_stays_halted() {
    let mut b = halted_at_the_repetition_limit(State::Calling, |_| {});
    let dialogue = b.qso.dialogue().to_vec();
    b.set_activity(Activity::FieldDay);
    assert_halted_at_the_repetition_limit(&b);
    b.take();
    b.start_cq();
    assert_eq!(b.refused(), [NoQsoExchange]);
    assert_eq!(b.take(), [], "nothing is given");
    assert_halted_at_the_repetition_limit(&b);
    assert_eq!(b.qso.dialogue(), dialogue);
    b.set_qso_exchange(Some("1A EMA"));
    assert_halted_at_the_repetition_limit(&b);
    b.start_cq();
    assert_eq!(b.refused(), [], "with the exchange it begins");
    assert_eq!(b.count(), Some((0, LIMIT)));
}

// Factor: begunNothing=sliceNotLive
// Proves: TC-111-002-N
#[test]
fn no_start_is_taken_while_the_slice_is_not_live_and_none_waits() {
    let mut b = Bench::with(|s| s.values.slice_live = false);
    b.call(his_cq());
    b.assert_not_started();
    assert_eq!(b.refused(), [SliceNotLive]);
    b.start_cq();
    b.assert_not_started();
    assert_eq!(b.refused(), [SliceNotLive]);
    b.values.borrow_mut().slice_live = true;
    b.to(b.now() + MINUTE_MS);
    b.assert_not_started();
    assert_eq!(b.take(), []);
    b.start_cq();
    assert!(b.active(), "a start after it is taken");
    assert_eq!(b.refused(), []);
}

// Factor: begunNothing=callsignOrGridUnusable
// Proves: TC-111-002-N
#[test]
fn no_start_is_taken_without_the_shack_s_callsign_or_grid_locator() {
    let no_callsign = Shack {
        callsign: "",
        ..SHACK
    };
    no_callsign.refuses_both(CallsignOrGridUnusable);
    Shack { grid: "", ..SHACK }.refuses_both(CallsignOrGridUnusable);
    let of_four = Shack {
        grid: "JN47",
        ..SHACK
    };
    of_four.begins_cq();
    of_four.begins_call();
}

// Factor: begunNothing=callsignOrGridUnusable; the lengths euVHF needs, from the requirement
// Proves: TC-111-002-E
#[test]
fn eu_vhf_takes_a_grid_locator_of_6_and_a_callsign_of_at_most_11_characters() {
    let eu_vhf = |callsign, grid| Shack {
        activity: Activity::EuVhf,
        callsign,
        grid,
        ..SHACK
    };
    eu_vhf(OWN, "JN47").refuses_both(CallsignOrGridUnusable);
    eu_vhf(OWN, "JN47PN12").refuses_both(CallsignOrGridUnusable);
    eu_vhf(OWN_12, OWN_GRID).refuses_both(CallsignOrGridUnusable);
    // A callsign of 5 characters, as K1ABC, can still answer the longest.
    for callsign in [OWN, OWN_11] {
        eu_vhf(callsign, OWN_GRID).begins_cq();
        eu_vhf(callsign, OWN_GRID).begins_call();
    }
}

// Factor: begunNothing=houndCallsNoCQ, trigger=byStartCQ
// Proves: TC-111-002-N
#[test]
fn a_hound_is_told_that_it_calls_no_cq() {
    let hound = Shack {
        activity: Activity::Hound,
        ..SHACK
    };
    hound.refuses_cq(HoundCallsNoCq);
    hound.begins_call();
}

// Factor: begunNothing=stationNotCallable
// Proves: TC-111-002-N
#[test]
fn a_call_on_a_message_that_names_no_station_to_work_is_refused() {
    for message in [
        free_text("CQ K1ABC"),
        super_fox_code("K8R", "123456"),
        standard("CQ", "<...>", "FN42"),
        fox("W9XYZ", "K1ABC", "K8R", -8),
        // The shack's own callsign, and one without a digit, which no record takes.
        standard("CQ", OWN, "JN47"),
        nonstandard("CQ ABCDEFGH"),
    ] {
        SHACK.refuses_call(message, StationNotCallable);
    }
}

// Factor: begunNothing=stationNotCallable; what the Hound does not take, from the requirement
// Proves: TC-111-002-N
#[test]
fn a_hound_s_call_in_the_hounds_periods_or_on_another_hound_s_report_is_refused() {
    for (message, second) in [
        (his_cq(), 15),
        (his_cq(), 45),
        (standard(OTHER, HIS, "R-12"), 0),
        (fox(OTHER, OWN, HIS, -8), 0),
    ] {
        let text = message.content.clone();
        let mut b = Bench::under(Activity::Hound);
        b.call_of(message, second * 1000);
        assert_eq!(b.refused(), [StationNotCallable], "{text} at :{second}");
        b.assert_not_started();
    }
}

fn exchanging(activity: Activity, exchange: Option<&'static str>) -> Shack {
    Shack {
        activity,
        exchange,
        ..SHACK
    }
}

// Factor: begunNothing=noQSOExchange
// Proves: TC-111-002-N
#[test]
fn no_start_is_taken_without_a_qso_exchange_of_the_activity() {
    let field_day = ["", "MA", "0A EMA", "33A EMA", "1G EMA", "1A XXX"];
    let rtty = ["", "XX", "1A EMA", "0000", "8000", "123"];
    for (activity, wrong) in [(Activity::FieldDay, field_day), (Activity::Rtty, rtty)] {
        exchanging(activity, None).refuses_both(NoQsoExchange);
        for exchange in wrong {
            exchanging(activity, Some(exchange)).refuses_both(NoQsoExchange);
        }
    }
}

// Factor: begunNothing=none; the exchanges at the edges of the activity's forms, from the requirement
// Proves: TC-111-002-E
#[test]
fn a_qso_exchange_at_the_edge_of_its_forms_begins() {
    for (activity, exchange) in [
        (Activity::FieldDay, "1A EMA"),
        (Activity::FieldDay, "32F DX"),
        (Activity::Rtty, "MA"),
        (Activity::Rtty, "DX"),
        (Activity::Rtty, "#"),
        (Activity::Rtty, "0001"),
        (Activity::Rtty, "7999"),
    ] {
        exchanging(activity, Some(exchange)).begins_cq();
        exchanging(activity, Some(exchange)).begins_call();
    }
}

/// The CQ, and the Tx1 of euVHF, carry no contest serial themselves, and are refused all the same.
// Factor: begunNothing=contestSerialTooHigh
// Proves: TC-111-002-E
#[test]
fn a_contest_serial_above_what_a_message_of_the_qso_carries_is_refused() {
    let with_serial = |activity, exchange, next_serial| Shack {
        next_serial,
        ..exchanging(activity, exchange)
    };
    for (activity, exchange, highest) in [
        (Activity::EuVhf, None, EU_VHF_SERIAL),
        (Activity::Rtty, Some("DX"), RTTY_SERIAL),
        (Activity::Rtty, Some("#"), RTTY_SERIAL),
    ] {
        with_serial(activity, exchange, highest).begins_cq();
        with_serial(activity, exchange, highest).begins_call();
        with_serial(activity, exchange, highest + 1).refuses_both(ContestSerialTooHigh);
    }
}

// Factor: begunNothing=none; a high contest serial that no message of the QSO carries, from the requirement
// Proves: TC-111-002-N
#[test]
fn a_contest_serial_that_no_message_carries_refuses_nothing() {
    for (activity, exchange) in [
        (Activity::None, None),
        (Activity::WwDigi, None),
        (Activity::FieldDay, Some("1A EMA")),
        (Activity::Rtty, Some("MA")),
        (Activity::Rtty, Some("0123")),
    ] {
        let shack = Shack {
            next_serial: RTTY_SERIAL + 1,
            ..exchanging(activity, exchange)
        };
        shack.begins_cq();
        shack.begins_call();
    }
}

// Factor: begunNothing=callsignsNotSendable
// Proves: TC-111-002-N
#[test]
fn a_call_whose_two_callsigns_no_message_carries_is_refused() {
    let own_nonstandard = Shack {
        callsign: OWN_10,
        ..SHACK
    };
    own_nonstandard.refuses_call(nonstandard_cq(), CallsignsNotSendable);
    own_nonstandard.begins_call();
    // euVHF carries at most 16 characters of both.
    let eu_vhf = Shack {
        activity: Activity::EuVhf,
        callsign: OWN_11,
        ..SHACK
    };
    eu_vhf.refuses_call(standard("CQ", "K1ABCD", "FN42"), CallsignsNotSendable);
    eu_vhf.begins_call();
}

/// A nonstandard callsign has at most 11 characters on the air (Protocol.md, 1.4.3): with 12 the
/// shack's stands in no message to any station.
// Factor: begunNothing=callsignsNotSendable, trigger=byStartCQ; from the requirement
// Proves: TC-111-002-E
#[test]
fn a_cq_of_a_callsign_that_no_message_carries_is_refused() {
    let with_callsign = |callsign| Shack { callsign, ..SHACK };
    with_callsign(OWN_11).begins_cq();
    with_callsign(OWN_12).refuses_both(CallsignsNotSendable);
}

// Factor: begunNothing=callDuringCQ, before=inCalling
// Proves: TC-111-002-N
#[test]
fn a_call_that_begins_nothing_during_a_cq_is_refused_and_the_cq_goes_on() {
    for (callsign, cq, message, reason) in [
        (
            OWN,
            "CQ HB9BLA JN47",
            free_text("TNX BOB 73"),
            StationNotCallable,
        ),
        (
            OWN_10,
            "CQ PJ4/HB9BLA",
            nonstandard_cq(),
            CallsignsNotSendable,
        ),
    ] {
        let mut b = Shack { callsign, ..SHACK }.bench();
        b.start_cq();
        b.take();
        b.call(message);
        assert_eq!(b.refused(), [reason]);
        assert_eq!(b.take(), [], "{reason:?}: nothing is given");
        assert_eq!((b.text().as_deref(), b.other()), (Some(cq), None));
        assert!(b.active());
        b.transmit();
        assert_eq!(b.text().as_deref(), Some(cq), "the CQ goes on");
    }
}

/// The refusal leaves the CQ as it is: the station's HaltQSO for the slice ends it (CL-011-04), and
/// neither the call nor the CQ begins when the slice returns.
// Factor: begunNothing=sliceNotLive, before=inCalling; from the requirement
// Proves: TC-111-002-N
#[test]
fn a_call_during_a_cq_while_the_slice_is_not_live_is_refused_and_does_not_wait() {
    let mut b = Bench::in_state(State::Calling);
    let cq = b.text();
    b.values.borrow_mut().slice_live = false;
    b.call(his_cq());
    assert_eq!(b.refused(), [SliceNotLive]);
    assert_eq!(b.take(), [], "nothing is given");
    assert_eq!((b.text(), b.other()), (cq, None), "the CQ goes on");
    assert!(b.active());
    b.halt();
    assert_eq!(ended(&b.take()), [false]);
    b.assert_not_started();
    b.values.borrow_mut().slice_live = true;
    b.to(b.now() + MINUTE_MS);
    b.assert_not_started();
    assert_eq!(b.take(), [], "nothing begins when the slice returns");
}

// Factor: begunNothing=stationNotCallable; with Auto on, from the requirement
// Proves: TC-111-002-N
#[test]
fn a_start_is_refused_with_auto_on_too() {
    let under_auto = Shack {
        auto_on: true,
        ..SHACK
    };
    under_auto.refuses_call(free_text("TNX BOB 73"), StationNotCallable);
    let without_exchange = Shack {
        activity: Activity::Rtty,
        ..under_auto
    };
    without_exchange.refuses_cq(NoQsoExchange);
}

/// Where two reasons apply the first of the order counts: each pair of neighbours that can both
/// apply at one start.
// Factor: begunNothing=sliceNotLive; two reasons at one start, from the requirement
// Proves: TC-111-002-N
#[test]
fn of_two_reasons_that_apply_the_first_of_the_order_is_given() {
    let without_callsign = |activity| Shack {
        activity,
        callsign: "",
        ..SHACK
    };
    Shack {
        slice_live: false,
        ..without_callsign(Activity::None)
    }
    .refuses_both(SliceNotLive);

    without_callsign(Activity::Hound).refuses_cq(CallsignOrGridUnusable);
    without_callsign(Activity::None).refuses_call(free_text("TNX BOB"), CallsignOrGridUnusable);
    without_callsign(Activity::FieldDay).refuses_cq(CallsignOrGridUnusable);
    Shack {
        activity: Activity::EuVhf,
        grid: "JN47",
        next_serial: EU_VHF_SERIAL + 1,
        ..SHACK
    }
    .refuses_both(CallsignOrGridUnusable);

    let serial_too_high = Shack {
        activity: Activity::EuVhf,
        callsign: OWN_11,
        next_serial: EU_VHF_SERIAL + 1,
        ..SHACK
    };
    let own_nonstandard = |activity| Shack {
        activity,
        callsign: OWN_10,
        ..SHACK
    };
    exchanging(Activity::Rtty, None).refuses_call(free_text("TNX BOB"), StationNotCallable);
    serial_too_high.refuses_call(free_text("TNX BOB"), StationNotCallable);
    own_nonstandard(Activity::None).refuses_call(nonstandard("CQ ABCDEFGH"), StationNotCallable);

    own_nonstandard(Activity::FieldDay).refuses_call(nonstandard_cq(), NoQsoExchange);
    serial_too_high.refuses_call(standard("CQ", "K1ABCD", "FN42"), ContestSerialTooHigh);
}

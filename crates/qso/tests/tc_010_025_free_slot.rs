//! TC-010-025 "The quietest free slot, or none" ('CL-010-35'). Base run: FT8 without a QSO, Hold Tx
//! and Auto off, several free slots of which the quietest is not the nearest, and a quieter offset
//! that is not free, since a decoded station is on it.
//!
//! The free slots are the test's, judged by the rule of 'CL-065-01' (`judged_slots`): no audio
//! makes the real Receive give the levels of a run.

mod common;

use common::*;
use wsjt_rust_qso::busy_other_station_limits::FREE_TEXT_HZ;
use wsjt_rust_qso::free_slot_choice_limits::{CANDIDATE_LOW_HZ, CLEARANCE_HZ, UPPER_EDGE_HZ};
use wsjt_rust_qso::{DialogueEntry, MoveToFreeSlot, NoFreeSlot, PeriodParity};
use wsjt_rust_receive::free_slot_limits::{
    FT4_SIGNAL_HZ, FT8_SIGNAL_HZ, HIGHEST_FREE_LEVEL_DB, STEP_HZ,
};
use wsjt_rust_receive::free_slot_range::FT8_HIGH_HZ;
use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::SettingChange;

/// The status in which these offsets have these levels and every other is loud, with these stations.
fn slots(mode: OperatingMode, levels: &[(i64, i32)], stations_hz: &[i64]) -> FreeSlotStatus {
    let level = |hz| {
        let own = levels.iter().find(|(at, _)| *at == hz);
        own.map_or(LOUD_DB, |(_, level)| *level)
    };
    judged_slots(mode, level, stations_hz)
}

/// severalFree for a Tx offset of TX_HZ: 1600 Hz is the nearest, 2000 Hz the quietest and 900 Hz
/// the next quiet; 1200 Hz is quieter than all, with a station on it.
fn several_free() -> FreeSlotStatus {
    let levels = [(900, -2), (1200, -20), (1600, 0), (2000, -6)];
    slots(Ft8, &levels, &[1200])
}

/// The receive gives these free slots from now on, and the Tx offset stands here.
fn given(b: &mut Bench, free: FreeSlotStatus, tx_hz: f64) {
    let mut values = b.values.borrow_mut();
    values.free_slots = Some(free);
    values.tx_offset_hz = tx_hz;
}

/// A station without a QSO, with these free slots and this Tx offset.
fn at_rest(free: FreeSlotStatus, tx_hz: f64) -> Bench {
    let mut b = Bench::new();
    given(&mut b, free, tx_hz);
    b
}

/// A QSO with HIS, called on his signal at this frequency, with these free slots and Tx offset.
fn with_him_at(his_hz: f64, free: FreeSlotStatus, tx_hz: f64) -> Bench {
    let mut b = Bench::new();
    b.call(his_cq().hz(his_hz));
    given(&mut b, free, tx_hz);
    b
}

/// What a press of Free leaves as it is.
#[derive(Debug, PartialEq)]
struct Kept {
    rx_offset_hz: i64,
    own_parity: PeriodParity,
    message: Option<String>,
    life: (u8, bool, Option<String>),
    busy_with: Option<String>,
    count: Option<(u32, i64)>,
    limit_reached: bool,
    dialogue: Vec<DialogueEntry>,
}

fn kept(b: &Bench) -> Kept {
    Kept {
        rx_offset_hz: b.rx_offset_hz(),
        own_parity: b.values.borrow().own_parity,
        message: b.text(),
        life: (b.step(), b.active(), b.other()),
        busy_with: b.qso.busy_with().map(String::from),
        count: b.count(),
        limit_reached: b.limit_reached(),
        dialogue: b.qso.dialogue().to_vec(),
    }
}

/// A press asks transmit once, for this offset, answers nothing, and leaves all else.
#[track_caller]
fn moves_to(b: &mut Bench, hz: i64) {
    let before = kept(b);
    b.take();
    assert_eq!(b.press_free(), Ok(()), "no refusal");
    assert_eq!(b.take(), [Call::SetTxOffset(hz as f64)]);
    assert_eq!(kept(b), before);
}

/// A press asks nothing, answers NoFreeSlot to this request, and leaves all else.
#[track_caller]
fn finds_none(b: &mut Bench) {
    let before = kept(b);
    b.take();
    let refused = NoFreeSlot {
        move_to_free_slot: MoveToFreeSlot,
    };
    assert_eq!(b.press_free(), Err(refused));
    assert_eq!(b.take(), []);
    assert_eq!(kept(b), before);
}

// Proves: TC-010-025-P
#[test]
fn free_moves_the_tx_offset_to_the_quietest_free_slot() {
    moves_to(&mut at_rest(several_free(), TX_HZ), 2000);
}

// Factor: freeSlotsGiven=noneFree
// Proves: TC-010-025-N
#[test]
fn with_a_station_or_a_loud_level_on_every_candidate_nothing_moves() {
    let levels = [(900, 0), (1200, -20), (2000, HIGHEST_FREE_LEVEL_DB)];
    let free = slots(Ft8, &levels, &[900, 1200, 2000]);
    assert!(free.slots.is_empty(), "the run's condition");
    finds_none(&mut at_rest(free, TX_HZ));
}

// Factor: freeSlotsGiven=noneFree; a station on every candidate, all quiet, from the requirement
// Proves: TC-010-025-N
#[test]
fn with_a_station_on_every_quiet_candidate_nothing_moves() {
    let stations: Vec<i64> = (300..=2650).step_by(FT8_SIGNAL_HZ as usize).collect();
    let free = judged_slots(Ft8, |_| HIGHEST_FREE_LEVEL_DB, &stations);
    assert!(free.grid_offsets.iter().all(|g| g.decoded));
    finds_none(&mut at_rest(free, TX_HZ));
}

// Factor: freeSlotsGiven=noneFree; no station, every level just above the limit, from the requirement
// Proves: TC-010-025-E
#[test]
fn a_level_just_above_the_limit_is_not_free_and_one_at_it_is() {
    let above = |_| HIGHEST_FREE_LEVEL_DB + 1;
    finds_none(&mut at_rest(judged_slots(Ft8, above, &[]), TX_HZ));
    let one_at = |hz| HIGHEST_FREE_LEVEL_DB + i32::from(hz != 2000);
    moves_to(&mut at_rest(judged_slots(Ft8, one_at, &[]), TX_HZ), 2000);
}

// Factor: freeSlotsGiven=onlyAtTxOffset
// Proves: TC-010-025-N
#[test]
fn a_free_slot_only_where_the_present_signal_is_moves_nothing() {
    let near = |hz: i64| if (hz - 1700).abs() < 50 { -3 } else { LOUD_DB };
    finds_none(&mut at_rest(judged_slots(Ft8, near, &[]), TX_HZ));
}

// Factor: freeSlotsGiven=notGiven
// Proves: TC-010-025-N
#[test]
fn without_a_free_slot_status_nothing_moves() {
    finds_none(&mut Bench::new());
}

// Factor: freeSlotsGiven=noneFree; no counted period, from the requirement
// Proves: TC-010-025-N
#[test]
fn without_a_counted_period_nothing_moves_by_nearness() {
    finds_none(&mut at_rest(uncounted_slots(), TX_HZ));
}

// Factor: qsoAtRequest=stationAtQuietest
// Proves: TC-010-025-P
#[test]
fn in_a_qso_free_takes_the_quietest_slot_clear_of_the_other_station() {
    let mut b = with_him_at(2050.0, several_free(), TX_HZ);
    moves_to(&mut b, 900);
    // Without the QSO no clearance is kept.
    b.halt();
    given(&mut b, several_free(), TX_HZ);
    moves_to(&mut b, 2000);
}

// Factor: qsoAtRequest=stationAtQuietest; the edge of the clearance, from 'CL-039-09'
// Factor: qsoAtRequest=stationAtQuietest, stationOperatingMode=ft4; the same edge
// Proves: TC-010-025-E
#[test]
fn a_slot_exactly_the_clearance_from_him_is_taken_and_one_just_inside_is_not() {
    for (mode, width) in [(Ft8, FT8_SIGNAL_HZ), (Ft4, FT4_SIGNAL_HZ)] {
        for side in [-1, 1] {
            let clear = 1300 + side * (CLEARANCE_HZ + width);
            let inside = clear - side * STEP_HZ;
            let free = slots(mode, &[(inside, -9), (clear, -6), (600, 0)], &[]);
            let mut b = Bench::with(|s| s.values.mode = mode);
            b.call(his_cq().hz(1300.0));
            given(&mut b, free, 2000.0);
            moves_to(&mut b, clear);
        }
    }
}

// Factor: qsoAtRequest=stationAtQuietest; free only within his clearance, from the requirement
// Proves: TC-010-025-N
#[test]
fn free_offsets_only_within_his_clearance_move_nothing() {
    let near = |hz: i64| if (hz - 2000).abs() < 100 { 0 } else { LOUD_DB };
    let free = judged_slots(Ft8, near, &[]);
    finds_none(&mut with_him_at(2000.0, free.clone(), 1000.0));
    // The same slots without him are taken.
    moves_to(&mut at_rest(free, 1000.0), 1910);
}

// Factor: qsoAtRequest=stationAtQuietest; two signals in his newest period, from the requirement
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_every_signal_of_his_newest_period_and_of_no_older_one() {
    // Called at 1400 Hz; in his newest period he is at 1000 and at 2000 Hz.
    let mut b = Bench::new();
    b.call(to_me("FN42").hz(1400.0));
    let period = b.next_period(Even);
    let both = vec![to_me("FN42").hz(1000.0), to_me("FN42").hz(2000.0)];
    b.hear_all(period, both);
    let levels = [(1050, -9), (2050, -8), (1400, -5), (600, -3)];
    given(&mut b, slots(Ft8, &levels, &[]), TX_HZ);
    moves_to(&mut b, 1400);
}

/// A press in the QSO with HIS takes the first of these offsets, and one after its halt the second,
/// the quietest of all.
#[track_caller]
fn moves_with_him_and_without(b: &mut Bench, free: FreeSlotStatus, with_him: i64, without: i64) {
    assert_eq!(b.other().as_deref(), Some(HIS), "the run's condition");
    given(b, free.clone(), TX_HZ);
    moves_to(b, with_him);
    b.halt();
    given(b, free, TX_HZ);
    moves_to(b, without);
}

// Factor: qsoAtRequest=stationAtQuietest; later periods without a message of his, from 'CL-039-09'
// Proves: TC-010-025-P
#[test]
fn after_periods_without_him_free_keeps_clear_of_the_message_he_was_called_on_alone() {
    // 1360 Hz is within the clearance of his 1300 Hz, 2000 Hz within that of OTHER's 2060 Hz, on
    // which it does not lie.
    let levels = [(1360, -9), (2000, -6), (900, -3)];
    for others in [false, true] {
        let mut b = Bench::new();
        b.call(his_cq().hz(1300.0));
        for _ in 0..2 {
            match others {
                true => b.hear(standard("CQ", OTHER, "EM48").hz(2060.0)),
                false => b.to(b.now() + 2 * b.period_ms()),
            }
        }
        let stations: &[i64] = if others { &[2060] } else { &[] };
        moves_with_him_and_without(&mut b, slots(Ft8, &levels, stations), 2000, 1360);
    }
}

/// With him called at 1300 Hz and in his newest period at 2000 Hz: 2060 Hz is within the clearance
/// of the newest signal, 1360 Hz within that of the older one, and 900 Hz is clear of both.
fn older_and_newest() -> FreeSlotStatus {
    slots(Ft8, &[(2060, -9), (1360, -6), (900, -3)], &[])
}

// Factor: qsoAtRequest=stationAtQuietest; heard again, then a period without him, from 'CL-039-09'
// Proves: TC-010-025-P
#[test]
fn after_a_period_without_him_free_keeps_clear_of_where_he_was_heard_last_alone() {
    for others in [false, true] {
        let mut b = Bench::new();
        b.call(his_cq().hz(1300.0));
        b.hear(to_me("-12").hz(2000.0));
        match others {
            true => b.hear(standard("CQ", OTHER, "EM48").hz(600.0)),
            false => b.to(b.now() + 2 * b.period_ms()),
        }
        moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
    }
}

// Factor: qsoAtRequest=stationAtQuietest; his newest message to another callsign, one that makes him busy and one that does not, from 'CL-039-09'
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_his_newest_signal_also_when_it_is_to_another_callsign() {
    for (tail, busy_with) in [("-12", Some(OTHER)), ("73", None)] {
        let mut b = Bench::new();
        b.call(his_cq().hz(1300.0));
        b.hear(standard(OTHER, HIS, tail).hz(2000.0));
        assert_eq!(b.qso.busy_with(), busy_with, "the run's condition");
        moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
    }
}

/// 300 other stations, each decoded once, in the next six periods of his parity.
fn many_others_heard(b: &mut Bench) {
    let mut callsigns = (b'A'..=b'Z')
        .flat_map(|x| (b'A'..=b'Z').map(move |y| format!("W9{}{}", char::from(x), char::from(y))));
    for _ in 0..6 {
        let period = b.next_period(Even);
        let some = callsigns.by_ref().take(50);
        let messages = some.map(|c| standard("CQ", &c, "EM48").hz(600.0));
        b.hear_all(period, messages.collect());
    }
}

/// HIS is decoded at 1300 Hz and in his next period at 2000 Hz; the starts of the two periods.
fn heard_twice(b: &mut Bench) -> [i64; 2] {
    [1300.0, 2000.0].map(|hz| {
        let period = b.next_period(Even);
        b.hear_of(his_cq().hz(hz), period);
        period
    })
}

// Factor: qsoAtRequest=stationAtQuietest; called on his older or his newest message, both decoded before the start, from the requirement
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_his_newest_signal_decoded_before_the_start_and_not_of_an_older_one() {
    for many_others in [false, true] {
        for (called_on, hz) in [(0, 1300.0), (1, 2000.0)] {
            let mut b = Bench::new();
            let periods = heard_twice(&mut b);
            if many_others {
                many_others_heard(&mut b);
            }
            b.call_of(his_cq().hz(hz), periods[called_on]);
            moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
        }
    }
}

// Factor: qsoAtRequest=stationAtQuietest; both decoded during a QSO with another station, whose end starts the call held ('CL-010-29'), from the requirement
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_his_newest_signal_decoded_during_the_qso_before() {
    let mut b = Bench::new();
    b.call(standard("CQ", OTHER, "EM48").hz(600.0));
    let [older, _] = heard_twice(&mut b);
    assert_eq!(b.other().as_deref(), Some(OTHER), "the run's condition");
    b.halt();
    b.call_of(his_cq().hz(1300.0), older);
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
}

/// The starts of the next two periods of his parity, the older first.
fn next_two_periods(b: &Bench) -> [i64; 2] {
    let older = b.next_period(Even);
    [older, older + 2 * b.period_ms()]
}

// Factor: qsoAtRequest=stationAtQuietest; during the QSO an older period of his decoded after a newer one, from the requirement
// Proves: TC-010-025-P
#[test]
fn a_message_of_an_older_period_decoded_last_in_the_qso_leaves_his_newest_period() {
    // Both decoded after the start.
    let mut b = Bench::new();
    b.call(his_cq().hz(1300.0));
    let [older, newer] = next_two_periods(&b);
    b.hear_of(his_cq().hz(2000.0), newer);
    b.hear_of(his_cq().hz(1300.0), older);
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);

    // The newer one is the received message of the start.
    let mut b = Bench::new();
    let [older, newer] = next_two_periods(&b);
    b.call_of(his_cq().hz(2000.0), newer);
    b.hear_of(his_cq().hz(1300.0), older);
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
}

// Factor: qsoAtRequest=stationAtQuietest; before the start an older period of his decoded after a newer one, called on either, from the requirement
// Proves: TC-010-025-P
#[test]
fn a_message_of_an_older_period_decoded_last_before_the_start_leaves_his_newest_period() {
    for called_on_newer in [false, true] {
        let mut b = Bench::new();
        let [older, newer] = next_two_periods(&b);
        b.hear_of(his_cq().hz(2000.0), newer);
        b.hear_of(his_cq().hz(1300.0), older);
        match called_on_newer {
            true => b.call_of(his_cq().hz(2000.0), newer),
            false => b.call_of(his_cq().hz(1300.0), older),
        }
        moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
    }
}

// Factor: qsoAtRequest=stationAtQuietest; his newest message after the start, then many of others, from the requirement
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_his_newest_signal_after_the_start_however_many_others_came_since() {
    let mut b = Bench::new();
    b.call(his_cq().hz(1300.0));
    b.hear(to_me("-12").hz(2000.0));
    many_others_heard(&mut b);
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
}

// Factor: qsoAtRequest=stationAtQuietest; the start by Call 1st, from the requirement
// Proves: TC-010-025-P
#[test]
fn after_call_first_free_keeps_clear_of_his_answer_and_not_of_his_older_signal() {
    let mut b = Bench::new();
    b.hear(his_cq().hz(1300.0));
    b.start_cq();
    b.hear(to_me("FN42").hz(2000.0));
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
}

// Factor: qsoAtRequest=stationAtQuietest; his callsign as a filled hash, and as the DXpedition of a Fox's message under the Hound, from 'CL-039-02'
// Proves: TC-010-025-P
#[test]
fn free_keeps_clear_of_his_newest_signal_also_when_a_hash_names_him_as_the_sender() {
    for (activity, message) in [
        (Activity::Hound, fox(OTHER, "G4ABC", HIS, -8)),
        (Activity::None, standard(OTHER, "<K1ABC>", "73")),
        (Activity::None, nonstandard("PJ4/W9XYZ <K1ABC>")),
    ] {
        let mut b = Bench::under(activity);
        b.call(his_cq().hz(1300.0));
        b.hear(message.hz(2000.0));
        moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
    }
}

// Factor: qsoAtRequest=stationAtQuietest; a message of another station to him, from the requirement
// Proves: TC-010-025-N
#[test]
fn a_message_to_him_is_no_signal_of_his() {
    let mut b = Bench::new();
    b.call(his_cq().hz(2000.0));
    b.hear(standard(HIS, OTHER, "-12").hz(1300.0));
    // 2060 Hz is within the clearance of his signal, 1360 Hz only within that of OTHER's.
    moves_with_him_and_without(&mut b, older_and_newest(), 1360, 2060);
}

// Factor: qsoAtRequest=stationAtQuietest; a free text that ends his other QSO by 'CL-010-28', from the requirement
// Proves: TC-010-025-N
#[test]
fn a_free_text_taken_as_his_changes_nothing_in_what_free_keeps_clear_of() {
    // One offset is just clear of his signal and within the clearance of the text; the other,
    // quieter, is just clear of the text and within the clearance of his signal.
    let clear = CLEARANCE_HZ + FT8_SIGNAL_HZ;
    let text_hz = 1300 + FREE_TEXT_HZ;
    let (of_his, of_text) = (1300 + clear, text_hz - clear);
    let free = slots(Ft8, &[(of_text, -9), (of_his, -6), (600, -3)], &[]);
    let mut b = Bench::new();
    b.call(his_cq().hz(1300.0));
    b.hear(standard(OTHER, HIS, "-12").hz(1300.0));
    assert_eq!(b.qso.busy_with(), Some(OTHER), "the run's condition");
    b.hear(free_text("TNX BOB 73").hz(text_hz as f64));
    assert_eq!(b.qso.busy_with(), None, "the text is taken as his");
    moves_with_him_and_without(&mut b, free, of_his, of_text);
}

// Factor: holdTxOn=true
// Proves: TC-010-025-P
#[test]
fn free_moves_the_tx_offset_with_hold_tx_on() {
    let mut b = Bench::with(|s| s.settings.push(SettingChange::HoldTx(true)));
    given(&mut b, several_free(), TX_HZ);
    moves_to(&mut b, 2000);
}

// Factor: underAuto=true
// Factor: underAuto=true, freeSlotsGiven=notGiven; from the requirement
// Proves: TC-010-025-N
#[test]
fn while_auto_is_on_free_does_and_answers_nothing() {
    for free in [Some(several_free()), None] {
        let mut b = Bench::with(|s| {
            s.values.auto_on = true;
            s.values.free_slots = free;
        });
        b.take();
        assert_eq!(b.press_free(), Ok(()));
        assert_eq!(b.take(), []);
    }
}

// Factor: stationOperatingMode=ft4
// Proves: TC-010-025-P
#[test]
fn under_ft4_free_takes_the_quietest_slot_an_ft4_signal_does_not_overlap() {
    // 1780 Hz overlaps the FT4 signal at 1700 Hz, where an FT8 signal would not.
    let levels = [(1200, -20), (1500, 0), (1780, -9), (1790, -5)];
    let mut b = Bench::ft4();
    given(&mut b, slots(Ft4, &levels, &[1200]), TX_HZ);
    moves_to(&mut b, 1790);
}

// Factor: freeSlotsGiven=severalFree; the lowest candidate, from 'CL-039-09'
// Proves: TC-010-025-E
#[test]
fn free_offsets_only_below_the_lowest_candidate_move_nothing_and_the_lowest_is_one() {
    let up_to = |high: i64| judged_slots(Ft8, move |hz| if hz <= high { 0 } else { LOUD_DB }, &[]);
    finds_none(&mut at_rest(up_to(CANDIDATE_LOW_HZ - STEP_HZ), TX_HZ));
    moves_to(
        &mut at_rest(up_to(CANDIDATE_LOW_HZ), TX_HZ),
        CANDIDATE_LOW_HZ,
    );
}

// Factor: freeSlotsGiven=severalFree; the Tx offset on the quietest free offset, from the requirement
// Proves: TC-010-025-E
#[test]
fn from_the_quietest_offset_free_moves_to_the_quietest_the_signal_does_not_overlap() {
    // One slot from 1000 to 1250 Hz; 1140 and 1060 Hz overlap the signal at 1100 Hz, 1150 Hz not.
    let level = |hz| match hz {
        1100 => -9,
        1060 | 1140 => -8,
        1150 => -5,
        1050 => -3,
        1000..=1200 => 0,
        _ => LOUD_DB,
    };
    let free = judged_slots(Ft8, level, &[]);
    assert_eq!(free.slots.len(), 1, "one wide slot");
    let mut b = at_rest(free.clone(), 1100.0);
    moves_to(&mut b, 1150);
    // Pressed again, 1100 Hz is free of the signal, now at 1150 Hz.
    moves_to(&mut b, 1100);
    // Off the grid: 1150 Hz overlaps the signal at 1105 Hz, 1050 Hz does not.
    moves_to(&mut at_rest(free, 1105.0), 1050);
}

// Factor: qsoAtRequest=stationAtQuietest; a signal inside a joined slot, from the requirement
// Proves: TC-010-025-E
#[test]
fn an_offset_whose_signal_lies_in_one_joined_slot_counts_and_one_across_two_does_not() {
    // The Tx offset at 970 Hz leaves out 1000 and 1010 Hz, his signal at 1130 Hz all from 1040 Hz.
    // 1000 and 1040 Hz free join to one slot, in which 1020 and 1030 Hz lie, loud themselves.
    let levels = [(1000, -5), (1020, 5), (1030, 3), (1040, -4)];
    let joined = slots(Ft8, &levels, &[1130]);
    assert_eq!(joined.slots.len(), 1, "one slot");
    moves_to(&mut with_him_at(1130.0, joined, 970.0), 1030);
    // 1000 and 1050 Hz free only touch: the signals at 1020 and 1030 Hz lie in neither slot.
    let levels = [(1000, -5), (1020, 5), (1030, 3), (1050, -4)];
    let touching = slots(Ft8, &levels, &[1130]);
    assert_eq!(touching.slots.len(), 2, "two slots");
    finds_none(&mut with_him_at(1130.0, touching, 970.0));
}

// Factor: freeSlotsGiven=severalFree; equal levels, from 'CL-039-09'
// Proves: TC-010-025-E
#[test]
fn of_equal_levels_the_nearer_wins_and_of_equally_near_ones_the_lower() {
    for (first, second, expected) in [(1500, 1800, 1800), (1600, 1850, 1600), (1600, 1800, 1600)] {
        let free = slots(Ft8, &[(first, -3), (second, -3)], &[]);
        moves_to(&mut at_rest(free, TX_HZ), expected);
    }
}

// Factor: freeSlotsGiven=severalFree; the upper edge, from 'CL-039-09'
// Factor: stationOperatingMode=ft4; the upper edge, from 'CL-039-09'
// Proves: TC-010-025-E
#[test]
fn a_free_signal_up_to_the_upper_edge_wins_over_a_quieter_one_beyond_it() {
    for (mode, width) in [(Ft8, FT8_SIGNAL_HZ), (Ft4, FT4_SIGNAL_HZ)] {
        let at_edge = UPPER_EDGE_HZ - width;
        let beyond = [(at_edge + STEP_HZ, -9), (2500, -12)];
        let with = |levels: &[(i64, i32)]| {
            let mut b = Bench::with(|s| s.values.mode = mode);
            given(&mut b, slots(mode, levels, &[]), TX_HZ);
            b
        };
        moves_to(&mut with(&[(at_edge, 1), beyond[0], beyond[1]]), at_edge);
        // With no free one up to the edge, the quietest beyond it.
        moves_to(&mut with(&beyond), 2500);
    }
    let highest = slots(Ft8, &[(FT8_HIGH_HZ, 0)], &[]);
    moves_to(&mut at_rest(highest, TX_HZ), FT8_HIGH_HZ);
}

// Factor: qsoAtRequest=noQSO; during a CQ, waiting and on the air, from the requirement
// Proves: TC-010-025-P
#[test]
fn during_a_cq_free_moves_the_tx_offset_and_the_cq_goes_on() {
    for on_the_air in [false, true] {
        let mut b = Bench::in_state(State::Calling);
        if on_the_air {
            b.transmit();
        }
        given(&mut b, several_free(), TX_HZ);
        moves_to(&mut b, 2000);
        assert!(b.text().is_some(), "the CQ still to send");
    }
}

// Factor: qsoAtRequest=stationAtQuietest; each state, during a transmission, from the requirement
// Proves: TC-010-025-P
#[test]
fn during_a_transmission_of_each_state_free_asks_for_the_new_offset() {
    for state in State::WITH_A_STATION {
        let mut b = Bench::in_state(state);
        b.transmit();
        // HIS signal at HZ is clear of 2000 Hz.
        given(&mut b, several_free(), TX_HZ);
        moves_to(&mut b, 2000);
    }
}

// Factor: qsoAtRequest=stationAtQuietest; after the repetition limit, from 'CL-039-06' and 'CL-010-28'
// Proves: TC-010-025-P
#[test]
fn after_the_repetition_limit_free_moves_the_tx_offset_and_starts_no_sending() {
    let mut b = Bench::in_state_with(State::Replying, |s| {
        s.settings.push(SettingChange::RepetitionLimit(2));
    });
    b.transmit();
    b.transmit();
    b.hear(standard(OTHER, HIS, "-12"));
    assert!(b.limit_reached(), "the run's condition");
    assert_eq!(b.qso.busy_with(), Some(OTHER), "the run's condition");
    given(&mut b, several_free(), TX_HZ);
    moves_to(&mut b, 2000);
    b.to(b.now() + MINUTE_MS);
    assert!(b.limit_reached());
    assert_eq!(b.text(), None);
    assert_eq!(b.qso.dialogue().last().expect("Tx1").count, 2);
    assert_eq!(b.take(), []);
}

// Factor: qsoAtRequest=noQSO; under the Hound, from the requirement
// Factor: qsoAtRequest=stationAtQuietest; under the Hound, from the requirement
// Proves: TC-010-025-P
#[test]
fn under_the_hound_free_moves_the_tx_offset_and_the_hound_s_rules_go_on() {
    let mut b = Bench::under(Activity::Hound);
    given(&mut b, several_free(), TX_HZ);
    moves_to(&mut b, 2000);

    let mut b = Bench::under(Activity::Hound);
    b.call(his_cq().hz(2050.0));
    given(&mut b, several_free(), TX_HZ);
    let before = kept(&b);
    b.take();
    assert_eq!(b.press_free(), Ok(()));
    assert_eq!(kept(&b), before);
    // 900 Hz is clear of the Fox and below 999 Hz: before Tx1 the Hound asks for one from 1000 Hz.
    b.transmit();
    let asked = tx_offsets(&b.take());
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0], 900.0);
    assert!((1000.0..=2998.0).contains(&asked[1]), "{asked:?}");
}

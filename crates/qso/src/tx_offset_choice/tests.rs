use super::*;
use wsjt_rust_receive::FreeSlot;

fn slot(tx_offset_hz: i64, level_db: i32, decoded: bool) -> FreeSlotGridOffset {
    FreeSlotGridOffset {
        tx_offset_hz,
        level_db: Some(level_db),
        decoded,
    }
}

fn choice(
    grid_offsets: Vec<FreeSlotGridOffset>,
    current_hz: f64,
    other_hz: &[i64],
    purpose: ChoicePurpose,
) -> Option<(i64, Option<i32>)> {
    let status = FreeSlotStatus {
        slots: Vec::new(),
        grid_offsets,
    };
    tx_offset_choice(
        Some(&status),
        OperatingMode::Ft8,
        current_hz,
        other_hz,
        purpose,
    )
    .map(|choice| (choice.tx_offset_hz, choice.level_db))
}

#[test]
fn an_undecoded_place_comes_before_the_edge_and_the_level() {
    let slots = vec![
        slot(600, -9, true),
        slot(2360, -5, false),
        slot(700, 3, true),
    ];
    assert_eq!(
        choice(slots, 1500.0, &[], ChoicePurpose::ForCq),
        Some((2360, Some(-5)))
    );
    let slots = vec![slot(2360, -5, false), slot(2350, 2, false)];
    assert_eq!(
        choice(slots, 1500.0, &[], ChoicePurpose::ForCq),
        Some((2350, Some(2)))
    );
}

#[test]
fn equal_levels_go_to_the_nearer_then_the_lower() {
    let slots = vec![
        slot(1600, 0, false),
        slot(1400, 0, false),
        slot(900, 0, false),
    ];
    assert_eq!(
        choice(slots, 1500.0, &[], ChoicePurpose::ForCall),
        Some((1400, Some(0)))
    );
}

#[test]
fn the_clearance_counts_between_the_signals() {
    let slots = vec![slot(1090, -9, false), slot(1100, 5, true)];
    assert_eq!(
        choice(slots, 1500.0, &[1000], ChoicePurpose::ForCall),
        Some((1100, Some(5)))
    );
}

#[test]
fn the_clearance_is_kept_from_each_of_his_signals() {
    let slots = || {
        vec![
            slot(800, -9, false),
            slot(1300, -5, false),
            slot(2000, 5, false),
        ]
    };
    assert_eq!(
        choice(slots(), 1500.0, &[1295, 751], ChoicePurpose::ForCall),
        Some((2000, Some(5)))
    );
    let purpose = ChoicePurpose::ForCallFromCq;
    assert_eq!(
        choice(slots(), 1500.0, &[1700, 1450], purpose),
        Some((1300, None))
    );
    assert_eq!(
        choice(slots(), 1500.0, &[1700], purpose),
        Some((1500, None))
    );
}

#[test]
fn a_move_leaves_the_place_it_has_or_is_none() {
    let slots = vec![
        slot(1500, -9, false),
        slot(1540, -9, false),
        slot(1550, 4, false),
    ];
    assert_eq!(
        choice(slots.clone(), 1500.0, &[], ChoicePurpose::ForMove),
        Some((1550, Some(4)))
    );
    assert_eq!(choice(slots, 1500.0, &[1550], ChoicePurpose::ForMove), None);
}

#[test]
fn a_free_slot_holds_the_whole_signal() {
    let free = |lo_hz, hi_hz| FreeSlot { lo_hz, hi_hz };
    let choice = |slots: Vec<FreeSlot>| {
        let status = FreeSlotStatus {
            slots,
            grid_offsets: vec![
                slot(690, -9, false),
                slot(700, 0, false),
                slot(720, -9, false),
                slot(750, 1, false),
                slot(760, -9, false),
            ],
        };
        let purpose = ChoicePurpose::ForFreeSlot;
        tx_offset_choice(Some(&status), OperatingMode::Ft8, 1500.0, &[], purpose)
            .map(|choice| (choice.tx_offset_hz, choice.level_db))
    };
    // The signal at 720 Hz lies in the two touching slots together and in neither alone.
    let touching = vec![free(700, 750), free(750, 800)];
    assert_eq!(choice(touching), Some((700, Some(0))));
    assert_eq!(choice(vec![free(700, 800)]), Some((720, Some(-9))));
    assert_eq!(choice(vec![free(701, 749)]), None);
}

#[test]
fn a_call_from_a_cq_stays_while_it_is_clear() {
    let slots = || vec![slot(1400, 9, false), slot(1700, -9, false)];
    let purpose = ChoicePurpose::ForCallFromCq;
    assert_eq!(
        choice(slots(), 1505.0, &[1605], purpose),
        Some((1505, None))
    );
    assert_eq!(
        choice(slots(), 1505.0, &[1590], purpose),
        Some((1400, None))
    );
}

#[test]
fn without_a_free_slot_status_nearness_decides() {
    let choice = |current_hz, purpose| {
        tx_offset_choice(None, OperatingMode::Ft4, current_hz, &[], purpose)
            .map(|choice| (choice.tx_offset_hz, choice.level_db))
    };
    assert_eq!(choice(1505.0, ChoicePurpose::ForCq), Some((1500, None)));
    assert_eq!(choice(4000.0, ChoicePurpose::ForCq), Some((2610, None)));
    assert_eq!(choice(1500.0, ChoicePurpose::ForMove), Some((1410, None)));
}

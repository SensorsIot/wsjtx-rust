//! WsjtRustQSO::TxOffsetChoice ('CL-010-47'), shared by Free and by Auto's moves.

use wsjt_rust_receive::FreeSlotStatus;
use wsjt_rust_settings::OperatingModeProperties;

use crate::limits::free_slot_choice_limits;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxChoice {
    pub tx_offset_hz: i64,
    pub level_db: i32,
}

/// Whether the whole signal of a Tx offset lies inside one FreeSlot.
pub fn is_in_free_slot(
    free_slot_status: &FreeSlotStatus,
    operating_mode: &OperatingModeProperties,
    tx_offset_hz: f64,
) -> bool {
    let upper_edge_hz = tx_offset_hz + operating_mode.signal_width_hz as f64;
    free_slot_status
        .slots
        .iter()
        .any(|free| free.lo_hz as f64 <= tx_offset_hz && upper_edge_hz <= free.hi_hz as f64)
}

/// WsjtRustQSO::TxOffsetChoice, within free_slot_choice_limits. `other_signals_hz`: the other
/// station's signals, each of which the choice keeps clear of; none, no clearance.
pub fn tx_offset_choice(
    free_slot_status: Option<&FreeSlotStatus>,
    operating_mode: &OperatingModeProperties,
    tx_offset_hz: f64,
    other_signals_hz: &[i64],
) -> Option<TxChoice> {
    let free_slot_status = free_slot_status?;
    let width_hz = operating_mode.signal_width_hz;
    let clear_of_other = |offset_hz: i64| {
        other_signals_hz.iter().all(|&other_hz| {
            (offset_hz - other_hz).abs() >= free_slot_choice_limits::CLEARANCE_HZ + width_hz
        })
    };
    let distance_hz = |choice: &TxChoice| (choice.tx_offset_hz as f64 - tx_offset_hz).abs();
    let is_above_upper_edge =
        |choice: &TxChoice| choice.tx_offset_hz + width_hz > free_slot_choice_limits::UPPER_EDGE_HZ;
    free_slot_status
        .grid_offsets
        .iter()
        .filter_map(|offset| {
            Some(TxChoice {
                tx_offset_hz: offset.tx_offset_hz,
                level_db: offset.level_db?,
            })
        })
        .filter(|choice| {
            choice.tx_offset_hz >= free_slot_choice_limits::CANDIDATE_LOW_HZ
                && clear_of_other(choice.tx_offset_hz)
                && distance_hz(choice) >= width_hz as f64
                && is_in_free_slot(free_slot_status, operating_mode, choice.tx_offset_hz as f64)
        })
        .min_by(|a, b| {
            is_above_upper_edge(a)
                .cmp(&is_above_upper_edge(b))
                .then(a.level_db.cmp(&b.level_db))
                .then(distance_hz(a).total_cmp(&distance_hz(b)))
                .then(a.tx_offset_hz.cmp(&b.tx_offset_hz))
        })
}

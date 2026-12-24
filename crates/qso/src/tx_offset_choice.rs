<<<<<<< HEAD
//! WsjtRustQSO::TxOffsetChoice ('CL-039-09'), which Auto, the QSO's start without Auto, its busy
//! move and the operator's request for a free slot ('CL-010-35') take.
=======
//! WsjtRustQSO::TxOffsetChoice ('CL-039-09'), which Auto and the QSO's start without Auto take.
>>>>>>> 1f3eac7f9d73ea2d3e0343dad9d4311e4adf54a0

use wsjt_rust_receive::{free_slot_limits, free_slot_range, FreeSlotGridOffset, FreeSlotStatus};
use wsjt_rust_settings::OperatingMode;

use crate::limits::free_slot_choice_limits;

#[cfg(test)]
mod tests;

/// WsjtRustQSO::ChoicePurpose.
#[allow(clippy::enum_variant_names)] // The variants carry the SysmlModel's names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChoicePurpose {
    /// forCall.
    ForCall,
    /// forCQ.
    ForCq,
    /// forMove.
    ForMove,
    /// forCallFromCQ.
    ForCallFromCq,
    /// forFreeSlot: a move that takes no offset outside the free slots.
    ForFreeSlot,
}

/// WsjtRustQSO::TxChoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxChoice {
    /// txOffsetHz.
    pub tx_offset_hz: i64,
    /// levelDb.
    pub level_db: Option<i32>,
}

/// WsjtRustQSO::TxOffsetChoice, within free_slot_choice_limits. `operating_mode` gives the width of
/// a signal and the highest candidate, also while there is no free slot status. `other_signals_hz`:
/// the other station's signals, each of which the choice keeps clear of; none, no clearance.
pub fn tx_offset_choice(
    free_slot_status: Option<&FreeSlotStatus>,
    operating_mode: OperatingMode,
    tx_offset_hz: f64,
    other_signals_hz: &[i64],
    purpose: ChoicePurpose,
) -> Option<TxChoice> {
    let (width_hz, high_hz) = match operating_mode {
        OperatingMode::Ft8 => (
            free_slot_limits::FT8_SIGNAL_HZ,
            free_slot_range::FT8_HIGH_HZ,
        ),
        OperatingMode::Ft4 => (
            free_slot_limits::FT4_SIGNAL_HZ,
            free_slot_range::FT4_HIGH_HZ,
        ),
    };
    let clear_of_other = |offset_hz: f64| {
        other_signals_hz.iter().all(|&other_hz| {
            let apart_hz = (offset_hz - other_hz as f64).abs();
            apart_hz >= (free_slot_choice_limits::CLEARANCE_HZ + width_hz) as f64
        })
    };
    if purpose == ChoicePurpose::ForCallFromCq && clear_of_other(tx_offset_hz) {
        return Some(TxChoice {
            tx_offset_hz: tx_offset_hz.round() as i64,
            level_db: None,
        });
    }
    let distance_hz = |slot: &FreeSlotGridOffset| (slot.tx_offset_hz as f64 - tx_offset_hz).abs();
    let is_move = matches!(purpose, ChoicePurpose::ForMove | ChoicePurpose::ForFreeSlot);
    let in_free_slot = |slot: &FreeSlotGridOffset| {
        free_slot_status.is_some_and(|status| {
            status.slots.iter().any(|free| {
                free.lo_hz <= slot.tx_offset_hz && slot.tx_offset_hz + width_hz <= free.hi_hz
            })
        })
    };
    let candidates = grid_offsets(free_slot_status, high_hz)
        .into_iter()
        .filter(|slot| {
            (free_slot_choice_limits::CANDIDATE_LOW_HZ..=high_hz).contains(&slot.tx_offset_hz)
                && clear_of_other(slot.tx_offset_hz as f64)
                && (!is_move || distance_hz(slot) >= width_hz as f64)
                && (purpose != ChoicePurpose::ForFreeSlot || in_free_slot(slot))
        })
        .collect();
    let candidates = preferred(candidates, |slot| !slot.decoded);
    let by_level = purpose != ChoicePurpose::ForCallFromCq
        && candidates.iter().any(|slot| slot.level_db.is_some());
    let candidates = if by_level {
        let upper_edge_hz = free_slot_choice_limits::UPPER_EDGE_HZ;
        preferred(candidates, |slot| {
            slot.tx_offset_hz + width_hz <= upper_edge_hz
        })
    } else {
        candidates
    };
    let level = |slot: &FreeSlotGridOffset| match slot.level_db {
        Some(level_db) if by_level => level_db,
        _ => i32::MAX,
    };
    candidates
        .iter()
        .min_by(|a, b| {
            level(a)
                .cmp(&level(b))
                .then(distance_hz(a).total_cmp(&distance_hz(b)))
                .then(a.tx_offset_hz.cmp(&b.tx_offset_hz))
        })
        .map(|slot| TxChoice {
            tx_offset_hz: slot.tx_offset_hz,
            level_db: slot.level_db.filter(|_| by_level),
        })
}

/// The grid of the free slots; without any from receive, one that nothing is known of.
fn grid_offsets(
    free_slot_status: Option<&FreeSlotStatus>,
    high_hz: i64,
) -> Vec<FreeSlotGridOffset> {
    match free_slot_status {
        Some(status) if !status.grid_offsets.is_empty() => status.grid_offsets.clone(),
        _ => (free_slot_choice_limits::CANDIDATE_LOW_HZ..=high_hz)
            .step_by(free_slot_limits::STEP_HZ as usize)
            .map(|tx_offset_hz| FreeSlotGridOffset {
                tx_offset_hz,
                level_db: None,
                decoded: false,
            })
            .collect(),
    }
}

/// Those of the candidates that are preferred, or all of them where none is.
fn preferred(
    candidates: Vec<FreeSlotGridOffset>,
    is_preferred: impl Fn(&FreeSlotGridOffset) -> bool,
) -> Vec<FreeSlotGridOffset> {
    if candidates.iter().any(&is_preferred) {
        candidates.into_iter().filter(is_preferred).collect()
    } else {
        candidates
    }
}

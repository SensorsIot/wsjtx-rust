//! WstxQSO::TxOffsetChoice ('CL-039-09'), which Auto and the QSO's busy move take.

use wstx_receive::FreeSlotStatus;
use wstx_settings::OperatingMode;

/// WstxQSO::ChoicePurpose.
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
}

/// WstxQSO::TxChoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TxChoice {
    /// txOffsetHz.
    pub tx_offset_hz: i64,
    /// levelDb.
    pub level_db: Option<i32>,
}

/// WstxQSO::TxOffsetChoice, within free_slot_choice_limits. `operating_mode` gives the width of a
/// signal and the highest candidate, also while there is no free slot status. `other_signals_hz`:
/// the other station's signals, each of which the choice keeps clear of; none, no clearance.
pub fn tx_offset_choice(
    free_slot_status: Option<&FreeSlotStatus>,
    operating_mode: OperatingMode,
    tx_offset_hz: f64,
    other_signals_hz: &[i64],
    purpose: ChoicePurpose,
) -> Option<TxChoice> {
    let _ = (
        free_slot_status,
        operating_mode,
        tx_offset_hz,
        other_signals_hz,
        purpose,
    );
    todo!()
}

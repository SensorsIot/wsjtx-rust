//! The items that cross the ports of RadioController and its twins.

use wstx_settings::StationLetter;

/// WstxRadioController::HaltCause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HaltCause {
    /// operatorAsked.
    OperatorAsked,
    /// radioDiffers.
    RadioDiffers,
    /// radioError.
    RadioError,
    /// swrFault.
    SwrFault,
}

/// WstxRadioController::HaltCauseSeen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltCauseSeen {
    /// haltCause.
    pub halt_cause: HaltCause,
}

/// WstxRadioController::HaltTransmitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltTransmitter;

/// WstxRadioController::SliceLostQuestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceLostQuestion {
    /// letter.
    pub letter: StationLetter,
}

/// WstxRadioController::SliceLostAnswer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceLostAnswer {
    /// letter.
    pub letter: StationLetter,
    /// openNew.
    pub open_new: bool,
}

/// WstxRadioController::ChooseBand.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChooseBand {
    /// band.
    pub band: String,
}

/// WstxRadioController::SetTxLevel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxLevel {
    /// band.
    pub band: String,
    /// driveDb.
    pub drive_db: i64,
}

/// WstxRadioController::SetTxPower.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxPower {
    /// band.
    pub band: String,
    /// powerPct, from 1 to 100; any other changes nothing ('CL-044-12'). Divided by 100 it is the
    /// level Hamlib sets ('CL-008-17').
    pub power_pct: i64,
}

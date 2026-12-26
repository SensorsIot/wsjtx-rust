//! The items that cross the ports of RadioController and its twins.

use wsjt_rust_settings::StationLetter;

/// WsjtRustRadioController::HaltCause.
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

/// WsjtRustRadioController::HaltCauseSeen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltCauseSeen {
    /// haltCause.
    pub halt_cause: HaltCause,
}

/// WsjtRustRadioController::HaltTransmitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltTransmitter;

/// WsjtRustRadioController::SliceLostAnswer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceLostAnswer {
    /// letter, one of RadioController::slicesLost.
    pub letter: StationLetter,
    /// openNew.
    pub open_new: bool,
}

/// WsjtRustRadioController::ChooseBand.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChooseBand {
    /// band.
    pub band: String,
    /// dialFrequency: one working frequency of the band; absent, the band's own dial frequency is
    /// chosen ('CL-008-11').
    pub dial_frequency_hz: Option<i64>,
}

/// WsjtRustRadioController::SetAudioDrive.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetAudioDrive {
    /// band.
    pub band: String,
    /// driveDb.
    pub drive_db: i64,
}

/// WsjtRustRadioController::SetTxPower.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxPower {
    /// band.
    pub band: String,
    /// powerPct, from 1 to 100; any other changes nothing ('CL-044-12'). Divided by 100 it is the
    /// level Hamlib sets ('CL-008-17').
    pub power_pct: i64,
}

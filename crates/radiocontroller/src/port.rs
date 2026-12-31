//! The items that cross the ports of RadioController and its twins.

use wsjt_rust_settings::StationLetter;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HaltCause {
    OperatorAsked,
    RadioDiffers,
    RadioError,
    SwrFault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltCauseSeen {
    pub halt_cause: HaltCause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HaltTransmitter;

/// One break in the sound of a transmission ('CL-009-18').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioBreak {
    pub station_letter: StationLetter,
    pub kind: AudioBreakKind,
}

/// Where the break was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioBreakKind {
    InProgram,
    ReportedByWindows,
}

/// Windows has reported one break in the sound received from the radio ('CL-009-19'). It goes from
/// the slice twin to the transmitter twin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct InputBreak;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SliceLostAnswer {
    /// letter, one of RadioController::slicesLost.
    pub letter: StationLetter,
    pub open_new: bool,
}

/// The operator's choice of a band, of a dial frequency or of both; at least one is there
/// ('CL-008-11').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChooseBand {
    /// band: absent, it follows from the dial frequency.
    pub band: Option<String>,
    /// dialFrequency: absent, the band's usual frequency is chosen.
    pub dial_frequency_hz: Option<i64>,
}

/// The operator's request to switch the attenuator ('CL-008-23'). It is no toggle: the same request
/// again asks for the same end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SetAttenuator {
    /// on: true for the smallest step the radio's model has, false for off.
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetAudioDrive {
    pub band: String,
    pub drive_db: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetTxPower {
    pub band: String,
    /// powerPct, from 1 to 100; any other changes nothing ('CL-044-12'). Divided by 100 it is the
    /// level Hamlib sets ('CL-008-17').
    pub power_pct: i64,
}

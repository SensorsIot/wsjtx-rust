//! WstxQSO::QSO.

#![forbid(unsafe_code)]

mod fox_verification_link;
mod limits;
mod operating_system;
mod part;
mod port;
mod seams;
mod tx_offset_choice;

pub use fox_verification_link::FoxVerificationLink;
pub use limits::{
    busy_other_station_limits, dialogue_limits, fox_verification_limits, free_slot_choice_limits,
    hound_limits, signal_report_range, tu_window,
};
pub use operating_system::OperatingSystemRandom;
pub use part::{QSOSeams, QSO};
pub use port::{
    CallStation, DialogueEntry, FoxCheckResult, FoxVerificationAnswer, FoxVerificationQuery,
    FoxVerificationResult, HaltQSO, Message, QSOEnded, SetTxOffset, StartCQ, TransmissionRefused,
    TransmissionStarted, Tx4Form,
};
pub use seams::{
    FoxVerificationSeam, RandomSeam, ReceiveSeam, SelectorSeam, SettingsAttribute, SettingsSeam,
    ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
pub use tx_offset_choice::{tx_offset_choice, ChoicePurpose, TxChoice};

// The types of the built crates that stand for definitions of WstxQSO.
pub use wstx_bandpicture::{QSOExchange, QSOExchangeKind};
pub use wstx_receive::PeriodParity;
pub use wstx_settings::Activity;
pub use wstx_shacklog::CompletedQSO;

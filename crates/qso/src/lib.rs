//! WsjtRustQSO::QSO.
//!
//! The QSO runs on its OwnStation's thread, beside Receive, BandPicture, Ranking, Auto and the
//! ManualSelector. It is made on that thread and never leaves it, so none of its CodeSeams need be
//! `Send`.
//!
//! - StationSeam, SelectorSeam, ReceiveSeam and ControlsSeam stay on the OwnStation's thread.
//! - TransmitSeam hands its items to the OwnStation's Transmit on the radio thread, in the order in
//!   which the QSO gives them, and ShackLogSeam its ContestSerialSent and its CompletedQSO to the
//!   log thread, in that order too. These items are `Send`, and so is what comes back. Their
//!   fillers put an item in the other thread's queue and do not wait.
//! - What SettingsSeam, TransmitSeam and ShackLogSeam read is the value as its owner's thread last
//!   published it.
//! - JournalSeam hands its item to the thread that writes the journal, and does not wait.
//! - ShackTimeSeam reads the ShackTime, which several threads share.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod active;
mod counts;
mod dialogue;
mod fox_code;
mod fox_verification_link;
mod limits;
mod messages;
mod operating_system;
mod part;
mod port;
pub mod ranked_list;
mod reading;
mod record;
mod seams;
mod tx_offset_choice;
mod unlogged;
mod utc;

pub use counts::PskCase;
pub use fox_verification_link::FoxVerificationLink;
pub use limits::{
    busy_other_station_limits, dialogue_limits, fox_verification_limits, free_slot_choice_limits,
    hound_limits, signal_report_range, tu_window, unlogged_qso_limits,
};
pub use messages::{callsign_callable, qso_exchange_sendable};
pub use operating_system::OperatingSystemRandom;
pub use part::{speaks_to, QSOSeams, QSO};
pub use port::{
    CQAnswered, CallStation, DialogueEntry, FoxCheckResult, FoxVerificationAnswer,
    FoxVerificationQuery, FoxVerificationResult, HaltQSO, LeaveCount, LeaveReason, Leaving,
    LogHandover, Message, MoveToFreeSlot, MoveToRxOffset, NoFreeSlot, QSOCounts, QSOEnd,
    QSOEndCause, QSOEnded, QSOFinished, QSOInLogAlready, QSOStage, SetTxOffset, StartAccepted,
    StartCQ, StartRefusal, StartRefused, TransmissionStarted, WaitingCaller,
};
pub use seams::{
    ControlsSeam, FoxVerificationSeam, JournalSeam, RandomSeam, ReceiveSeam, SelectorSeam,
    SettingsSeam, ShackLogSeam, ShackTimeSeam, StationAttribute, StationSeam, TransmitSeam,
};
pub use tx_offset_choice::{is_in_free_slot, tx_offset_choice, TxChoice};

// The types of the built crates that stand for definitions of WsjtRustQSO.
pub use wsjt_rust_bandpicture::{QSOExchange, QSOExchangeKind};
pub use wsjt_rust_receive::PeriodParity;
pub use wsjt_rust_settings::Activity;
pub use wsjt_rust_shacklog::{CompletedQSO, ContestSerialSent, StationLoggedLast};

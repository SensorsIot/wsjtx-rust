//! WsjtRustManualSelector::ManualSelector.
//!
//! The ManualSelector runs on its station's thread, beside the QSO and the StationUI. It is made on
//! that thread and never leaves it, and all its CodeSeams stay there, so none need be `Send`.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod part;
mod port;
mod seams;

pub use part::{ManualSelector, ManualSelectorSeams};
pub use port::StationChosen;
pub use seams::{
    ManualCQSeam, ManualChoiceSeam, QsoSeam, SettingsAttribute, SettingsSeam, StationAttribute,
    StationSeam,
};

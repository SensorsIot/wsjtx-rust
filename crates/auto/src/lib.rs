//! WstxAuto::Auto.

#![forbid(unsafe_code)]

mod limits;
mod part;
mod port;
mod seams;

pub use limits::move_off_limits;
pub use part::{Auto, AutoSeams};
pub use port::{LeaveCount, LeaveReason, Leaving, RetryPause, WaitReason};
pub use seams::{
    QsoSeam, ReceiveSeam, SettingsAttribute, SettingsSeam, StationAttribute, StationSeam,
    TransmitSeam,
};

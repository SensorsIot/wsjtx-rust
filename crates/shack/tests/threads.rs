//! DetailTest: what goes between the threads of the shack can go between threads.

use wsjt_rust_settings::SettingsValues;
use wsjt_rust_shack::{
    LogEvent, OperatorLink, Published, RadioEvent, ShackEvent, StationEvent, TransmitValues,
    UiChange,
};

fn crosses<T: Send>() {}

#[test]
fn every_event_and_every_published_value_can_change_threads() {
    crosses::<ShackEvent>();
    crosses::<StationEvent>();
    crosses::<RadioEvent>();
    crosses::<LogEvent>();
    crosses::<UiChange>();
    crosses::<OperatorLink>();
    crosses::<Published<SettingsValues>>();
    crosses::<Published<TransmitValues>>();
}

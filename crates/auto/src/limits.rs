//! Auto's threshold for moving off an overlapping signal.

pub mod move_off_limits {
    // A lower cutoff keeps more weak signals on a busy frequency. A higher one risks
    // moving away even when the other station can hear us well.
    pub const CLEARLY_HEARD_DB: i32 = -5;
}

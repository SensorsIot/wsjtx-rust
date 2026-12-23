//! When Receive makes its decoder runs and how long each may go on (CL-007-05), for its TestFake.
//!
//! The figures are read from the SysmlModel: the part Receive has no code yet that holds them.
//! The TestFake makes a decoder run exactly at its place; the real one makes it with the block of
//! the slice audio that reaches the place, at most one block later.

use std::sync::OnceLock;

use wsjt_rust_bandpicture::OperatingMode;

/// The samples of a second of the decoder's audio (Protocol.md 3.2.1: 180000 samples are 15 s).
const SAMPLES_PER_SECOND: i64 = 12_000;

/// Which decoder run of its period one is: one of the three of FT8DecoderRun, or the one of FT4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DecoderRun {
    First,
    Second,
    Final,
    Ft4,
}

impl DecoderRun {
    pub fn is_last_of_its_period(self) -> bool {
        matches!(self, DecoderRun::Final | DecoderRun::Ft4)
    }
}

/// The figures of the schedule, in ms.
#[derive(Debug)]
pub struct Schedule {
    pub ft8_period: i64,
    pub ft4_period: i64,
    pub ft8_first: i64,
    pub ft8_second: i64,
    pub ft8_final: i64,
    pub ft4: i64,
    pub ft8_first_limit: i64,
    pub ft8_second_limit: i64,
    pub first_stall: i64,
    pub ft8_stall: i64,
    pub ft4_stall: i64,
}

/// An Integer attribute of a definition in a file of docs/sysml/.
fn figure(file: &str, definition: &str, name: &str) -> i64 {
    let path = format!("{}/../../docs/sysml/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (_, attributes) = text
        .split_once(&format!("attribute def {definition} {{"))
        .unwrap_or_else(|| panic!("{definition} in {path}"));
    let (_, value) = attributes
        .split_once(&format!("attribute {name} : Integer = "))
        .unwrap_or_else(|| panic!("{name} in {definition}"));
    let (value, _) = value.split_once(';').expect("the end of the value");
    value.parse().expect("an Integer")
}

fn place_ms(samples: i64) -> i64 {
    assert_eq!(samples * 1000 % SAMPLES_PER_SECOND, 0, "a whole ms");
    samples * 1000 / SAMPLES_PER_SECOND
}

pub fn schedule() -> &'static Schedule {
    static SCHEDULE: OnceLock<Schedule> = OnceLock::new();
    SCHEDULE.get_or_init(|| {
        let mode = |name| figure("settings/Settings.sysml", "OperatingModeFigures", name);
        let runs = |name| figure("receive/Receive.sysml", "DecoderRunSchedule", name);
        Schedule {
            ft8_period: mode("ft8PeriodMs"),
            ft4_period: mode("ft4PeriodMs"),
            ft8_first: place_ms(runs("ft8FirstSamples")),
            ft8_second: place_ms(runs("ft8SecondSamples")),
            ft8_final: place_ms(runs("ft8FinalSamples")),
            ft4: place_ms(mode("ft4DecodeSamples")),
            ft8_first_limit: runs("ft8FirstLimitMs"),
            ft8_second_limit: runs("ft8SecondLimitMs"),
            first_stall: runs("firstStallMs"),
            ft8_stall: runs("ft8StallMs"),
            ft4_stall: runs("ft4StallMs"),
        }
    })
}

impl Schedule {
    pub fn period_ms(&self, mode: OperatingMode) -> i64 {
        match mode {
            OperatingMode::Ft8 => self.ft8_period,
            OperatingMode::Ft4 => self.ft4_period,
        }
    }

    /// The start of the period this shack time lies in.
    pub fn period_start(&self, mode: OperatingMode, shack_time_ms: i64) -> i64 {
        shack_time_ms - shack_time_ms.rem_euclid(self.period_ms(mode))
    }

    /// The decoder runs of a period in their order, each with its place in ms from its start.
    pub fn runs(&self, mode: OperatingMode) -> Vec<(DecoderRun, i64)> {
        match mode {
            OperatingMode::Ft8 => vec![
                (DecoderRun::First, self.ft8_first),
                (DecoderRun::Second, self.ft8_second),
                (DecoderRun::Final, self.ft8_final),
            ],
            OperatingMode::Ft4 => vec![(DecoderRun::Ft4, self.ft4)],
        }
    }

    /// The decoder run whose place is this shack time, with the start of its period.
    pub fn run_at(&self, mode: OperatingMode, shack_time_ms: i64) -> Option<(i64, DecoderRun)> {
        let start = self.period_start(mode, shack_time_ms);
        self.runs(mode)
            .into_iter()
            .find(|(_, place)| start + place == shack_time_ms)
            .map(|(run, _)| (start, run))
    }

    /// The ms from the period start at which receive ends this decoder run, if it does.
    pub fn limit(&self, run: DecoderRun) -> Option<i64> {
        match run {
            DecoderRun::First => Some(self.ft8_first_limit),
            DecoderRun::Second => Some(self.ft8_second_limit),
            DecoderRun::Final | DecoderRun::Ft4 => None,
        }
    }

    /// The ms without progress after which receive withdraws this decoder run; `one_ended`: a
    /// decoder run has gone to its end since the shack's start or the last restart.
    pub fn stall(&self, run: DecoderRun, one_ended: bool) -> i64 {
        match run {
            _ if !one_ended => self.first_stall,
            DecoderRun::Ft4 => self.ft4_stall,
            _ => self.ft8_stall,
        }
    }
}

//! The free slots ('CL-065-01').

use std::ops::Range;

use crate::limits::free_slot_limits::{PERIODS_PER_PARITY, STEP_HZ};
use crate::math::{decibels, power_ratio};
use crate::neighbours::{OperatingMode, PeriodParity};
use crate::port::{FreeSlot, FreeSlotGridOffset, FreeSlotStatus};
use crate::rows::DETAILED_LEVELS;
use crate::shack_clock::{opposite, parity, period_ms, period_start_ms, SampleTime};
use crate::soft_bits::floor_under;
use crate::transmitted::TransmitPeriods;

/// The distance of the bins of a detailed spectrum row.
const BIN_HZ: f64 = 12_000.0 / 4096.0;
/// The passband to which the floor is fitted, its upper end excluded.
const PASSBAND_HZ: Range<f64> = 300.0..2700.0;

/// What the free slots are built from.
#[derive(Debug)]
pub struct FreeSlots {
    mode: OperatingMode,
    /// The periods of the source.
    periods: Vec<Period>,
    /// The shack time of the first sample of the source; none before it.
    source_start: Option<SampleTime>,
    /// The shack time of the last change of the DialFrequency; none before the first.
    dial_changed_ms: Option<i64>,
}

#[derive(Debug)]
struct Period {
    start_ms: i64,
    /// For each bin the sum of its powers over the rows of the period.
    powers: Vec<f64>,
    rows: u32,
    /// The frequencies of the decoded OtherStations.
    decoded_hz: Vec<f64>,
    /// Its complete PeriodDecoded is given.
    complete: bool,
}

/// The moment of a build.
pub struct Build<'a> {
    /// The shack time.
    pub now_ms: i64,
    /// The parity received in, which is judged. `build` takes the other one where only that has
    /// periods that count.
    pub receives_in: PeriodParity,
    /// The transmit periods.
    pub transmitted: &'a TransmitPeriods,
}

impl FreeSlots {
    /// Nothing heard yet.
    pub fn new(mode: OperatingMode) -> Self {
        Self {
            mode,
            periods: Vec::new(),
            source_start: None,
            dial_changed_ms: None,
        }
    }

    /// The OperatingMode changes; a source that runs is ended with it.
    pub fn mode_changed(&mut self, mode: OperatingMode) {
        self.mode = mode;
    }

    /// The source ends.
    pub fn source_ended(&mut self) {
        self.periods.clear();
        self.source_start = None;
    }

    /// The source takes a sample at a shack time.
    pub fn source_sample(&mut self, time: SampleTime) {
        self.source_start.get_or_insert(time);
    }

    /// The DialFrequency changes.
    pub fn dial_changed(&mut self, now_ms: i64) {
        self.dial_changed_ms = Some(now_ms);
    }

    /// The shack time is set back: a change before lies before every period to come.
    pub fn time_set_back(&mut self) {
        self.dial_changed_ms = self.dial_changed_ms.map(|_| i64::MIN);
    }

    /// Takes a detailed spectrum row of a received period, not flattened.
    pub fn row(&mut self, period_start_ms: i64, levels: &[u8; DETAILED_LEVELS]) {
        let period = self.period(period_start_ms);
        for (sum, &level) in period.powers.iter_mut().zip(levels) {
            *sum += power_ratio(f64::from(level));
        }
        period.rows += 1;
    }

    /// An OtherStation is decoded in a period.
    pub fn station_decoded(&mut self, period_start_ms: i64, frequency_hz: f64) {
        self.period(period_start_ms).decoded_hz.push(frequency_hz);
    }

    /// The complete PeriodDecoded of a period is given.
    pub fn period_complete(&mut self, period_start_ms: i64) {
        self.period(period_start_ms).complete = true;
    }

    fn period(&mut self, start_ms: i64) -> &mut Period {
        // No more are kept than a build looks back on, and the one in progress.
        const KEPT: usize = 2 * PERIODS_PER_PARITY + 2;
        if let Some(place) = self.periods.iter().position(|p| p.start_ms == start_ms) {
            return &mut self.periods[place];
        }
        if self.periods.len() == KEPT {
            self.periods.remove(0);
        }
        self.periods.push(Period {
            start_ms,
            powers: vec![0.0; DETAILED_LEVELS],
            rows: 0,
            decoded_hz: Vec::new(),
            complete: false,
        });
        self.periods.last_mut().expect("the period just pushed")
    }

    /// Whether a period is counted at a moment.
    pub fn counts(&self, period_start_ms: i64, build: &Build<'_>) -> bool {
        self.counted(build)
            .iter()
            .any(|p| p.start_ms == period_start_ms)
    }

    /// The counted periods, all of the judged parity.
    fn counted(&self, build: &Build<'_>) -> Vec<&Period> {
        let counted = self.counting(build.receives_in, build);
        if counted.is_empty() {
            self.counting(opposite(build.receives_in), build)
        } else {
            counted
        }
    }

    /// Whether a period can give evidence: it is received from the source at the present dial.
    fn is_received(&self, start_ms: i64, build: &Build<'_>) -> bool {
        let after_dial = self.dial_changed_ms.is_some_and(|dial| start_ms >= dial);
        let in_source = self
            .source_start
            .is_some_and(|source| SampleTime::of_ms(start_ms) >= source);
        after_dial && in_source && !build.transmitted.contains(start_ms, self.mode)
    }

    /// The periods of a parity that count.
    fn counting(&self, of: PeriodParity, build: &Build<'_>) -> Vec<&Period> {
        let length = period_ms(self.mode);
        let in_progress = period_start_ms(build.now_ms, self.mode);
        let latest = if parity(in_progress, self.mode) != of {
            in_progress - length
        } else if self.kept(in_progress).is_some_and(|period| period.complete) {
            in_progress
        } else {
            in_progress - 2 * length
        };
        (0..PERIODS_PER_PARITY as i64)
            .map(|back| latest - back * 2 * length)
            .filter(|&start_ms| self.is_received(start_ms, build))
            .filter_map(|start_ms| self.kept(start_ms))
            .filter(|period| period.rows > 0)
            .collect()
    }

    fn kept(&self, start_ms: i64) -> Option<&Period> {
        self.periods.iter().find(|p| p.start_ms == start_ms)
    }

    /// Builds the free slots.
    pub fn build(&self, build: &Build<'_>) -> FreeSlotStatus {
        self.status_of(&self.counted(build), None)
    }

    /// Builds the free slots of the parity received in alone. Who reads them may transmit at once:
    /// an OtherStation decoded in the period in progress closes his place before that period
    /// counts.
    pub fn build_of_parity(&self, build: &Build<'_>) -> FreeSlotStatus {
        let in_progress = period_start_ms(build.now_ms, self.mode);
        let in_progress = (parity(in_progress, self.mode) == build.receives_in
            && self.is_received(in_progress, build))
        .then(|| self.kept(in_progress))
        .flatten();
        self.status_of(&self.counting(build.receives_in, build), in_progress)
    }

    /// The free slots by the periods counted; of `in_progress` only the OtherStations decoded close
    /// their places.
    fn status_of(&self, counted: &[&Period], in_progress: Option<&Period>) -> FreeSlotStatus {
        let mode = self.mode.properties();
        let range = mode.lowest_slot_offset_hz..=mode.highest_slot_offset_hz;
        let width = mode.signal_width_hz;
        let above_floor: Vec<Vec<f64>> = counted.iter().map(|p| p.above_floor_db()).collect();
        let grid_offsets: Vec<FreeSlotGridOffset> = range
            .step_by(STEP_HZ as usize)
            .map(|offset| {
                let bins = bins_of(offset as f64..(offset + width) as f64);
                let levels = above_floor.iter().map(|db| mean(&db[bins.clone()]));
                FreeSlotGridOffset {
                    tx_offset_hz: offset,
                    level_db: levels.reduce(f64::max).map(|level| level.round() as i32),
                    decoded: counted
                        .iter()
                        .copied()
                        .chain(in_progress)
                        .flat_map(|period| &period.decoded_hz)
                        .any(|hz| (hz - offset as f64).abs() < width as f64),
                }
            })
            .collect();
        let mut slots: Vec<FreeSlot> = Vec::new();
        for free in grid_offsets.iter().filter(|o| is_free(o)) {
            let (lo_hz, hi_hz) = (free.tx_offset_hz, free.tx_offset_hz + width);
            match slots.last_mut().filter(|last| last.hi_hz > lo_hz) {
                Some(last) => last.hi_hz = hi_hz,
                None => slots.push(FreeSlot { lo_hz, hi_hz }),
            }
        }
        FreeSlotStatus {
            slots,
            grid_offsets,
        }
    }
}

/// The level does not count: on a busy band no place is near the floor. It only ranks the free ones.
fn is_free(offset: &FreeSlotGridOffset) -> bool {
    offset.level_db.is_some() && !offset.decoded
}

impl Period {
    /// For each bin up to the end of the passband what it reads less the passband floor. The
    /// bins below the passband read 0, as no signal of the grid reaches them.
    fn above_floor_db(&self) -> Vec<f64> {
        let passband = bins_of(PASSBAND_HZ);
        let reads: Vec<f64> = self.powers[passband.clone()]
            .iter()
            .map(|sum| decibels(sum / f64::from(self.rows)))
            .collect();
        let levels: Vec<f32> = reads.iter().map(|&db| db as f32).collect();
        let above = reads.iter().zip(floor_under(&levels)).map(|(r, f)| r - f);
        std::iter::repeat_n(0.0, passband.start)
            .chain(above)
            .collect()
    }
}

/// The bins whose centre lies in a range, its upper end excluded.
fn bins_of(hz: Range<f64>) -> Range<usize> {
    (hz.start / BIN_HZ).ceil() as usize..(hz.end / BIN_HZ).ceil() as usize
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

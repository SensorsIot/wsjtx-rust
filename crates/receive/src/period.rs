//! A source of Receive and its periods ('CL-007-01'), and the places of their decoder runs
//! ('CL-007-05').

use crate::decoder_run::RunKind;
use crate::limits::decoder_run_schedule::{
    FT8_FINAL_SAMPLES, FT8_FIRST_SAMPLES, FT8_SECOND_SAMPLES,
};
use crate::limits::operating_mode_figures::FT4_DECODE_SAMPLES;
use crate::neighbours::{ClockCorrectionMs, OperatingMode};
use crate::port::FT8DecoderRun;
use crate::shack_clock::{period_ms, SAMPLES_PER_MS};

#[cfg(test)]
mod tests;

/// The decoder runs of a period of an OperatingMode at their places, in their order.
pub fn decoder_runs(mode: OperatingMode) -> &'static [(i64, RunKind)] {
    const FT8: [(i64, RunKind); 3] = [
        (FT8_FIRST_SAMPLES, RunKind::Ft8(FT8DecoderRun::First)),
        (FT8_SECOND_SAMPLES, RunKind::Ft8(FT8DecoderRun::Second)),
        (FT8_FINAL_SAMPLES, RunKind::Ft8(FT8DecoderRun::Final)),
    ];
    const FT4: [(i64, RunKind); 1] = [(FT4_DECODE_SAMPLES, RunKind::Ft4)];
    match mode {
        OperatingMode::Ft8 => &FT8,
        OperatingMode::Ft4 => &FT4,
    }
}

/// A source: the slice audio from a new start, a change of the OperatingMode or a set back of
/// the shack time on.
#[derive(Debug)]
pub struct Source {
    /// Counts the sources since the shack's start.
    pub id: u64,
    /// The OperatingMode.
    pub mode: OperatingMode,
    /// The messageNumber of the next decoded message written.
    pub next_number: u32,
    /// The period in work.
    pub current: Option<Period>,
    /// The periods that have ended and wait for the end of their decoder run in work.
    pub ended: Vec<Period>,
    /// The start of the latest period whose PeriodDecoded was given.
    pub latest_given_ms: Option<i64>,
}

impl Source {
    /// A source without a sample.
    pub fn new(id: u64, mode: OperatingMode) -> Self {
        Self {
            id,
            mode,
            next_number: 0,
            current: None,
            ended: Vec::new(),
            latest_given_ms: None,
        }
    }

    /// The period of a start whose decoding is not done.
    pub fn period(&mut self, start_ms: i64) -> Option<&mut Period> {
        let current = self.current.as_mut().filter(|p| p.start_ms == start_ms);
        current.or_else(|| self.ended.iter_mut().find(|p| p.start_ms == start_ms))
    }
}

/// A period of a source.
#[derive(Debug)]
pub struct Period {
    /// Its start on the shack time.
    pub start_ms: i64,
    /// The clock correction Receive used for its first sample.
    pub correction: ClockCorrectionMs,
    /// The place of its first sample.
    pub first_place: i64,
    /// The place of the next sample.
    pub next_place: i64,
    /// The samples at their places, full scale 32768; 0 at a place without one.
    pub samples: Vec<i16>,
    /// Its next decoder run that has not come due.
    pub next_run: usize,
    /// A decoder run of it came due.
    pub due: bool,
    /// A decoder run of it is in work.
    pub in_work: bool,
    /// Its last decoder run was made.
    pub last_run_made: bool,
    /// The end of its last decoder run was withdrawn.
    pub end_withdrawn: bool,
    /// Its audio has a gap of known length.
    pub gap: bool,
    /// The context of a decoder run of it changed.
    pub context_changed: bool,
    /// Its decoded messages are cut short.
    pub cut_short: bool,
    /// The first and the next messageNumber of the decoded messages written of it.
    pub numbers: Option<(u32, u32)>,
    /// A station was decoded in it.
    pub decoded_station: bool,
    /// A station was heard in it.
    pub heard_station: bool,
    /// Its decoding is done.
    pub done: bool,
}

impl Period {
    /// A period whose first sample is at a place.
    pub fn new(
        start_ms: i64,
        mode: OperatingMode,
        place: i64,
        correction: ClockCorrectionMs,
    ) -> Self {
        Self {
            start_ms,
            correction,
            first_place: place,
            next_place: place,
            samples: vec![0; (period_ms(mode) * SAMPLES_PER_MS) as usize],
            next_run: 0,
            due: false,
            in_work: false,
            last_run_made: false,
            end_withdrawn: false,
            gap: false,
            context_changed: false,
            cut_short: false,
            numbers: None,
            decoded_station: false,
            heard_station: false,
            done: false,
        }
    }

    /// Takes samples, full scale 1, at the next places.
    pub fn take(&mut self, samples: &[f32]) {
        const FULL_SCALE: f32 = 32_768.0;
        for &sample in samples {
            if let Some(kept) = usize::try_from(self.next_place)
                .ok()
                .and_then(|place| self.samples.get_mut(place))
            {
                *kept = (sample * FULL_SCALE)
                    .round()
                    .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
            }
            self.next_place += 1;
        }
    }

    /// The samples taken, from place 0 on.
    pub fn audio(&self) -> &[i16] {
        let taken = self.next_place.clamp(0, self.samples.len() as i64);
        &self.samples[..taken as usize]
    }

    /// Writes a messageNumber.
    pub fn written(&mut self, number: u32) {
        let (first, _) = self.numbers.unwrap_or((number, number));
        self.numbers = Some((first, number + 1));
    }
}

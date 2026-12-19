use std::sync::{Arc, Mutex};
use std::thread;

use super::*;

struct FixedPcTime(i64);

impl PcTimeSeam for FixedPcTime {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.0)
    }
}

const PC_TIME_MS: i64 = 1_000_000;

fn shack_time() -> ShackTime {
    ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(FixedPcTime(PC_TIME_MS)),
    })
}

fn timing(evidence: TimingEvidence) -> BandTiming {
    BandTiming { evidence }
}

fn request(correction_ms: i64) -> ClockCorrectionRequest {
    ClockCorrectionRequest {
        clock_correction: ClockCorrectionMs(correction_ms),
    }
}

#[test]
fn several_threads_read_one_shack_time() {
    let part = Arc::new(Mutex::new(shack_time()));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let part = part.clone();
            thread::spawn(move || part.lock().unwrap().read_shack_time())
        })
        .collect();
    for reader in readers {
        assert_eq!(reader.join().unwrap(), CurrentTimeMs(PC_TIME_MS));
    }
}

#[test]
fn every_station_has_its_own_place() {
    let letters = [
        StationLetter::A,
        StationLetter::B,
        StationLetter::C,
        StationLetter::D,
        StationLetter::E,
        StationLetter::F,
    ];
    let places: Vec<usize> = letters.into_iter().map(index_of).collect();
    assert_eq!(places, (0..STATION_COUNT).collect::<Vec<_>>());
}

#[test]
fn a_taken_correction_forgets_the_rhythms_found_before_it() {
    let mut part = shack_time();
    part.band_timing(StationLetter::A, timing(TimingEvidence::RhythmOff));
    part.band_timing(StationLetter::B, timing(TimingEvidence::RhythmOff));
    part.clock_correction_request(StationLetter::A, request(700));

    assert_eq!(part.read_shack_time(), CurrentTimeMs(PC_TIME_MS + 700));
    assert!(!part.any_kept(TimingEvidence::RhythmOff));
    assert_eq!(
        part.read_time_condition().time_condition,
        ShackTimeCondition::Unsynchronized
    );
}

#[test]
fn a_refused_correction_keeps_the_rhythms() {
    let mut part = shack_time();
    part.band_timing(StationLetter::A, timing(TimingEvidence::StationDecoded));
    part.band_timing(StationLetter::B, timing(TimingEvidence::RhythmOff));
    part.clock_correction_request(StationLetter::B, request(700));

    assert_eq!(part.read_shack_time(), CurrentTimeMs(PC_TIME_MS));
    assert!(part.any_kept(TimingEvidence::RhythmOff));
    assert_eq!(
        part.read_time_condition().time_condition,
        ShackTimeCondition::Synchronized
    );
}

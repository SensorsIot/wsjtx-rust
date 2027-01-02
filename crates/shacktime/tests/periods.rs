use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use wsjt_rust_shacktime::{
    BandTiming, ClockCorrectionMs, ClockCorrectionRequest, CurrentTimeMs, PcTimeSeam, ShackTime,
    ShackTimeCondition::{Synchronized, Unsynchronized},
    ShackTimeSeams,
    StationLetter::{self, A, B, F},
    TimeOfDayMs,
    TimingEvidence::{self, NoEvidence, RhythmOff, StationDecoded},
};

struct Clock(Arc<AtomicI64>);

impl PcTimeSeam for Clock {
    fn time_of_day(&self) -> TimeOfDayMs {
        TimeOfDayMs(self.0.load(Ordering::Relaxed))
    }
}

fn start(pc: &Arc<AtomicI64>) -> ShackTime {
    ShackTime::new(ShackTimeSeams {
        pc_time: Box::new(Clock(Arc::clone(pc))),
    })
}

fn report(time: &mut ShackTime, own_station: StationLetter, evidence: TimingEvidence) {
    time.band_timing(own_station, BandTiming { evidence });
}

fn correct(time: &mut ShackTime, own_station: StationLetter, ms: i64) {
    time.clock_correction_request(
        own_station,
        ClockCorrectionRequest {
            clock_correction: ClockCorrectionMs(ms),
        },
    );
}

// Receive and transmit must cross the period boundary together while the slice dates its samples by the PC.
// Proves: TC-043-008
#[test]
fn the_corrected_boundary_is_shared_until_restart() {
    let pc = Arc::new(AtomicI64::new(14_749));
    let mut time = start(&pc);
    assert_eq!(
        time.read_receive_shack_time().clock_correction,
        ClockCorrectionMs(0)
    );
    assert_eq!(time.read_tx_begin().time_condition, Synchronized);
    correct(&mut time, A, 250);
    assert_eq!(time.read_tx_begin().current_time, CurrentTimeMs(14_999));
    pc.store(14_750, Ordering::Relaxed);
    let boundary = CurrentTimeMs(15_000);
    assert_eq!(time.read_shack_time(), boundary);
    assert_eq!(time.read_tx_begin().current_time, boundary);
    assert_eq!(time.read_time_condition().current_time, boundary);
    let rx = time.read_receive_shack_time();
    assert_eq!(rx.current_time, boundary);
    assert_eq!(rx.clock_correction, ClockCorrectionMs(250));
    assert_eq!(time.read_slice_twin_time().time_of_day, TimeOfDayMs(14_750));

    correct(&mut time, F, -125);
    assert_eq!(time.read_tx_begin().current_time, CurrentTimeMs(14_625));
    pc.store(7_625, Ordering::Relaxed);
    assert_eq!(
        time.read_receive_shack_time().current_time,
        CurrentTimeMs(7_500)
    );
    assert_eq!(time.read_tx_begin().current_time, CurrentTimeMs(7_500));
    assert_eq!(
        start(&pc).read_tx_begin().current_time,
        CurrentTimeMs(7_625)
    );
}

// A quiet band must neither displace a good decode nor let a transmission start on uncertain time.
// Proves: TC-043-009
#[test]
fn only_a_decode_restores_synchronization() {
    let pc = Arc::new(AtomicI64::new(30_000));
    let mut time = start(&pc);
    report(&mut time, F, StationDecoded);
    correct(&mut time, F, 100);
    report(&mut time, A, RhythmOff);
    correct(&mut time, A, -800);
    assert_eq!(time.read_tx_begin().current_time, CurrentTimeMs(30_100));
    assert_eq!(time.read_tx_begin().time_condition, Synchronized);

    report(&mut time, F, NoEvidence);
    assert_eq!(time.read_tx_begin().time_condition, Unsynchronized);
    correct(&mut time, A, -800);
    pc.store(40_000, Ordering::Relaxed);
    report(&mut time, B, NoEvidence);
    assert_eq!(time.read_tx_begin().current_time, CurrentTimeMs(39_200));
    assert_eq!(time.read_tx_begin().time_condition, Unsynchronized);
    assert_eq!(time.read_time_condition().time_condition, Unsynchronized);
    report(&mut time, B, StationDecoded);
    assert_eq!(time.read_tx_begin().time_condition, Synchronized);
    report(&mut time, B, NoEvidence);
    assert_eq!(
        time.read_tx_begin().time_condition,
        Synchronized,
        "the old rhythm was measured before the correction"
    );
}

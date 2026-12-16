//! TC-043-006: the timing of the band told to the shack time, and the coarse request (CL-043-04).
//!
//! "The PC clock is off by x" is audio whose transmissions start x after the period starts of the
//! shack time; each period's audio is made on its own, so that a transmission it cuts at the
//! period's end does not go on into the next. Where the shack time takes the coarse request, the
//! audio after it goes on without a cut, in step with the corrected shack time.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::band::Band;
use common::signal::*;
use common::*;
use wstx_receive::coarse_rule::{FOUND_WITHIN_MS, UNDECODED_PERIODS};
use wstx_receive::DecoderPoint::MessageGiven;
use wstx_receive::FT8DecoderRun::First;
use wstx_receive::OperatingMode::{self, Ft4, Ft8};
use wstx_receive::TimingEvidence::{self, NoEvidence, RhythmOff, StationDecoded};

const N: usize = UNDECODED_PERIODS;

/// Three stations whose transmissions start this long after the period start.
fn off(offset_ms: i64) -> Vec<Signal> {
    let calls = ["CQ SM5ABC JO89", "CQ EA4XYZ IN80", "CQ OE3ABC JN88"];
    let dt = offset_ms as f64 / 1000.0;
    let signals = calls.iter().enumerate();
    signals
        .map(|(n, text)| signal(text, 900.0 + 600.0 * n as f64).dt(dt))
        .collect()
}

fn wrong_crc(signals: Vec<Signal>) -> Vec<Signal> {
    signals.into_iter().map(Signal::undecodable).collect()
}

/// Four stations in step with the shack time, later than it by more than the side margin.
fn in_step() -> Vec<Signal> {
    (0..4).map(|n| cq(n).dt(0.15)).collect()
}

/// The audio of these periods, each made on its own.
fn periods(mode: OperatingMode, each: &[Vec<Signal>]) -> Vec<f32> {
    let audio = each.iter().enumerate();
    audio
        .flat_map(|(n, signals)| period(mode, signals, 960 + n as u64))
        .collect()
}

fn times(n: usize, signals: Vec<Signal>) -> Vec<Vec<Signal>> {
    vec![signals; n]
}

/// After the coarse request is taken: the stations off by `offset_ms` go on without a cut.
fn going_on(mode: OperatingMode, n: usize, offset_ms: i64, signals: &[Signal]) -> Vec<f32> {
    let mut band = Band::new(mode, n, 970);
    for k in 0..=n as i64 {
        for s in signals {
            let at_start = Signal {
                dt: 0.0,
                ..s.clone()
            };
            band.starting_at_ms(k * period_ms(mode) + offset_ms, &at_start);
        }
    }
    band.audio()
}

fn bench(mode: OperatingMode) -> Bench {
    Bench::at_t0(|w| w.mode = mode)
}

/// A coarse request whose clock correction is that less the rhythm's distance, to within
/// foundWithinMs, whole periods apart not counted.
#[track_caller]
fn assert_coarse(request: i64, distance_ms: i64, mode: OperatingMode) {
    let p = period_ms(mode);
    let off = (request + distance_ms).rem_euclid(p);
    assert!(
        off <= FOUND_WITHIN_MS || off >= p - FOUND_WITHIN_MS,
        "{request} for {distance_ms}"
    );
}

/// What was told after the first request.
fn told_after_request(b: &Bench) -> Vec<TimingEvidence> {
    let events = b.events();
    let asked = events.iter().position(|e| matches!(e, Event::Request(_)));
    timings(&events[asked.expect("a request")..])
}

#[track_caller]
fn assert_coarse_after_undecoded(mode: OperatingMode, offset_ms: i64) {
    let mut b = bench(mode);
    b.feed(&periods(mode, &times(N, off(offset_ms))));
    assert_eq!(b.timings(), [RhythmOff; N]);
    let [request] = b.requests()[..] else {
        panic!("{:?}", b.requests());
    };
    assert_coarse(request, offset_ms, mode);
    let events = b.events();
    let asked = events.iter().position(|e| matches!(e, Event::Request(_)));
    assert!(asked > events.iter().rposition(|e| matches!(e, Event::Timing(_))));
}

// Proves: TC-043-006-P
#[test]
fn ft8_rhythm_half_a_period_off_gives_rhythm_off_and_a_coarse_request() {
    assert_coarse_after_undecoded(Ft8, 7000);
}

// Factor: stationOperatingMode=ft4
// Proves: TC-043-006-P
#[test]
fn ft4_rhythm_half_a_period_off_gives_rhythm_off_and_a_coarse_request() {
    assert_coarse_after_undecoded(Ft4, 3500);
}

// Factor: bandBefore=noTransmissions
// Proves: TC-043-006-N
#[test]
fn band_without_transmissions_gives_no_evidence() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, vec![])));
    assert_eq!(b.timings(), [NoEvidence; N]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=withinBound, stationOperatingMode=ft8
// Factor: bandBefore=withinBound, stationOperatingMode=ft4
// Proves: TC-043-006-N
#[test]
fn rhythm_within_the_bound_gives_no_evidence_and_no_request() {
    for (mode, offset_ms) in [(Ft8, 1500), (Ft4, 0)] {
        let mut b = bench(mode);
        b.feed(&periods(mode, &times(N, wrong_crc(off(offset_ms)))));
        assert_eq!(b.timings(), [NoEvidence; N], "{mode:?}");
        assert_eq!(b.requests(), [], "{mode:?}");
    }
}

// Factor: bandBefore=nearBound
// Proves: TC-043-006-E
#[test]
fn rhythm_just_beyond_the_bound_gives_a_coarse_request() {
    use wstx_receive::decoder_window::FT8_BOUND_MS;
    let offset_ms = FT8_BOUND_MS + 100;
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, wrong_crc(off(offset_ms)))));
    let told = b.timings();
    assert_eq!(told.len(), N);
    assert!(
        told.iter().all(|t| [RhythmOff, NoEvidence].contains(t)),
        "{told:?}"
    );
    let [request] = b.requests()[..] else {
        panic!("{:?}", b.requests());
    };
    assert_coarse(request, offset_ms, Ft8);
}

// Factor: bandBefore=betweenBounds, stationOperatingMode=ft4
// Proves: TC-043-006-E
#[test]
fn rhythm_beyond_the_ft4_bound_and_within_the_ft8_one_gives_a_coarse_request_in_ft4() {
    let mut b = bench(Ft4);
    b.feed(&periods(Ft4, &times(N, wrong_crc(off(2000)))));
    assert_eq!(b.timings(), [RhythmOff; N]);
    let [request] = b.requests()[..] else {
        panic!("{:?}", b.requests());
    };
    assert_coarse(request, 2000, Ft4);
}

const MOVE_MS: i64 = 3200;

/// Stations in step are heard for two periods; then the PC clock is moved ahead, and the band
/// goes on for N periods and `more` after them, its transmissions from then on these.
fn heard_then_moved(later: Vec<Signal>, more: usize, set: impl FnOnce(&mut World)) -> Bench {
    let mut each = times(2, in_step());
    each.extend(times(N + more, later));
    let audio = periods(Ft8, &each);
    let mut b = bench(Ft8);
    let two = 2 * period_samples(Ft8);
    b.feed(&audio[..two]);
    assert!(!b.requests().is_empty(), "the stations are evidence");
    b.take();
    b.move_pc_clock(MOVE_MS);
    b.set(set);
    b.feed(&audio[two..]);
    b
}

// Factor: bandBefore=heardThenClockMoved
// Proves: TC-043-006-P
#[test]
fn clock_moved_after_stations_were_heard_gives_a_negative_coarse_request() {
    let b = heard_then_moved(in_step(), 0, |_| ());
    assert_eq!(b.timings()[0], RhythmOff);
    let [request] = b.requests()[..] else {
        panic!("{:?}", b.requests());
    };
    assert!(request < 0);
    assert!((request + MOVE_MS).abs() <= FOUND_WITHIN_MS, "{request}");
}

// Factor: bandBefore=fewerPeriods
// Proves: TC-043-006-N
#[test]
fn fewer_undecoded_periods_give_no_request() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N - 1, off(7000))));
    assert_eq!(b.timings(), [RhythmOff; N - 1]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=notAgreeing
// Proves: TC-043-006-N
#[test]
fn rhythms_that_do_not_agree_give_no_request() {
    let each: Vec<Vec<Signal>> = (0..N).map(|n| off([4000, 6500][n % 2])).collect();
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    assert_eq!(b.timings(), [RhythmOff; N]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=periodLengthChanged
// Proves: TC-043-006-N
#[test]
fn undecoded_periods_of_two_lengths_give_no_request() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N / 2, off(7000))));
    b.mode(Ft4);
    b.feed(&periods(Ft4, &times(N / 2, off(3500))));
    let mut told = vec![RhythmOff; N / 2];
    told.push(NoEvidence);
    told.extend([RhythmOff; N / 2]);
    assert_eq!(b.timings(), told);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=silentAfterOff
// Proves: TC-043-006-N
#[test]
fn silence_after_rhythm_off_gives_no_evidence() {
    let mut each = vec![off(7000)];
    each.extend(times(N - 1, vec![]));
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    let mut told = vec![RhythmOff];
    told.extend([NoEvidence; N - 1]);
    assert_eq!(b.timings(), told);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=silentAfterDecoded
// Proves: TC-043-006-P
#[test]
fn station_decoded_is_told_at_once_and_at_its_period_end() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &[vec![cq(0)], vec![]]));
    assert_eq!(b.timings(), [StationDecoded, StationDecoded, NoEvidence]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=transmitAfterDecoded
// Proves: TC-043-006-N
#[test]
fn transmit_period_after_a_station_decoded_tells_nothing_at_its_end() {
    let audio = periods(Ft8, &[vec![cq(0)], vec![]]);
    let mut b = bench(Ft8);
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.release();
    b.feed(&audio[samples_of_ms(12_000)..samples_of_ms(13_000)]);
    b.on_air(false);
    b.feed(&audio[samples_of_ms(13_000)..]);
    assert_eq!(b.timings(), [StationDecoded, NoEvidence]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=freeTextAfterOff
// Proves: TC-043-006-P
#[test]
fn station_in_step_with_free_text_after_rhythm_off_is_decoded() {
    let mut b = bench(Ft8);
    let free_text = signal("TNX BOB 73 GL", 1200.0);
    b.feed(&periods(Ft8, &[off(7000), vec![free_text]]));
    assert_eq!(b.timings(), [RhythmOff, StationDecoded, StationDecoded]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=decodedAmongOff
// Proves: TC-043-006-N
#[test]
fn station_decoded_among_stronger_transmissions_off_gives_no_rhythm_off() {
    let mut each = off(7000);
    each.push(signal("CQ DL1ABC JO62", 600.0).snr(-5.0));
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, each)));
    assert_eq!(b.timings(), [StationDecoded; 2 * N]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=correctedByOtherStation
// Proves: TC-043-006-N
#[test]
fn rhythm_corrected_by_another_station_gives_no_evidence_and_no_request() {
    let audio = periods(Ft8, &times(N, off(7000)));
    let mut b = bench(Ft8);
    let before_last = (N - 1) * period_samples(Ft8) + samples_of_ms(14_000);
    b.feed(&audio[..before_last]);
    b.set_clock_correction(-7000);
    b.feed(&audio[before_last..]);
    let mut told = vec![RhythmOff; N - 1];
    told.push(NoEvidence);
    assert_eq!(b.timings(), told);
    assert_eq!(b.requests(), []);
}

/// The coarse request of N periods off by 7 s, taken by the shack time, and then `more` periods
/// of these stations, which go on in step with the corrected shack time.
fn corrected(before: Vec<Signal>, after: &[Signal], more: usize) -> Bench {
    let mut b = Bench::at_t0(|w| w.takes_requests = true);
    b.feed(&periods(Ft8, &times(N, before)));
    assert_eq!(b.requests().len(), 1);
    b.feed(&going_on(Ft8, more, 7000, after));
    b
}

// Factor: afterCoarse=stationDecoded, bandBefore=undecodedSignals
// Factor: afterCoarse=stationDecoded, bandBefore=heardThenClockMoved
// Proves: TC-043-006-P
#[test]
fn station_decoded_after_the_coarse_request_is_told_at_once() {
    let b = corrected(off(7000), &off(0), 2);
    assert_eq!(told_after_request(&b)[0], StationDecoded);

    let b = heard_then_moved(in_step(), 2, |w| w.takes_requests = true);
    assert_eq!(told_after_request(&b)[0], StationDecoded);
}

// Factor: afterCoarse=rhythmWithin, bandBefore=undecodedSignals
// Factor: afterCoarse=rhythmWithin, bandBefore=heardThenClockMoved
// Proves: TC-043-006-P
#[test]
fn rhythm_within_the_bound_after_the_coarse_request_gives_no_evidence() {
    let b = corrected(wrong_crc(off(7000)), &wrong_crc(off(0)), 2);
    assert_eq!(told_after_request(&b)[0], NoEvidence);

    let later = wrong_crc(in_step());
    let b = heard_then_moved(later, 2, |w| w.takes_requests = true);
    assert_eq!(told_after_request(&b)[0], NoEvidence);
}

// Factor: afterCoarse=stillUndecoded
// Proves: TC-043-006-E
#[test]
fn rhythm_still_off_after_the_coarse_request_gives_the_next_after_as_many_periods() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(2 * N, off(7000))));
    assert_eq!(b.timings(), [RhythmOff; 2 * N]);
    let requests = b.requests();
    assert_eq!(requests.len(), 2);
    let events = b.events();
    let ends_before = |n: usize| {
        let asked = events
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e, Event::Request(_)));
        let (at, _) = asked.clone().nth(n).unwrap();
        timings(&events[..at]).len()
    };
    assert_eq!((ends_before(0), ends_before(1)), (N, 2 * N));
}

// Factor: sourceEnd=audioLostAtEnd, afterCoarse=nothingAfter
// Proves: TC-043-006-E
#[test]
fn audio_lost_after_rhythm_off_tells_no_evidence_at_once() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, off(7000))));
    b.lose_audio();
    let mut told = vec![RhythmOff; N];
    told.push(NoEvidence);
    assert_eq!(b.timings(), told);
}

/// After the coarse request is taken, the audio is lost at the first station decoded.
fn lost_at_the_first_station() -> Bench {
    let mut b = Bench::at_t0(|w| w.takes_requests = true);
    b.feed(&periods(Ft8, &times(N, off(7000))));
    let audio = going_on(Ft8, 2, 7000, &off(0));
    for block in audio.chunks(BLOCK) {
        b.feed(block);
        if told_after_request(&b).contains(&StationDecoded) {
            break;
        }
    }
    b.lose_audio();
    b
}

// Factor: sourceEnd=audioLostAtEnd, afterCoarse=stationDecoded
// Proves: TC-043-006-E
#[test]
fn audio_lost_after_a_station_decoded_tells_no_evidence_at_once() {
    let b = lost_at_the_first_station();
    assert_eq!(told_after_request(&b), [StationDecoded, NoEvidence]);
}

// Factor: sourceEnd=audioBackSilent, afterCoarse=stationDecoded
// Proves: TC-043-006-E
#[test]
fn audio_back_without_transmissions_gives_no_evidence_at_each_period_end() {
    let mut b = lost_at_the_first_station();
    let next = (b.shack_time_ms() - T0).div_euclid(15_000) + 1;
    b.start_audio_at(T0 + next * 15_000);
    b.feed(&periods(Ft8, &times(2, vec![])));
    let told = told_after_request(&b);
    assert_eq!(told, [StationDecoded, NoEvidence, NoEvidence, NoEvidence]);
}

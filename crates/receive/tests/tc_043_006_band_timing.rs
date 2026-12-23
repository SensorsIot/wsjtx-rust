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

use common::band::{each_cut as periods, going_on, off, wrong_crc};
use common::signal::*;
use common::*;
use wsjt_rust_receive::coarse_rule::{AGREE_WITHIN_MS, FOUND_WITHIN_MS, UNDECODED_PERIODS};
use wsjt_rust_receive::decoder_window::FT8_BOUND_MS;
use wsjt_rust_receive::AudioBlock;
use wsjt_rust_receive::DecoderPoint::{Begun, EndGiven, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::First;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::TimingEvidence::{self, NoEvidence, RhythmOff, StationDecoded};

const N: usize = UNDECODED_PERIODS;

/// Four stations in step with the shack time, later than it by more than the side margin.
fn in_step() -> Vec<Signal> {
    (0..4).map(|n| cq(n).dt(0.15)).collect()
}

fn times(n: usize, signals: Vec<Signal>) -> Vec<Vec<Signal>> {
    vec![signals; n]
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

/// What is told when a series stands at its last period end for the first time, all its periods
/// off, and then this.
fn off_at_the_last_end(then: &[TimingEvidence]) -> Vec<TimingEvidence> {
    let mut told = vec![NoEvidence; N - 1];
    told.push(RhythmOff);
    told.extend(then);
    told
}

/// The clock correction of the one request.
#[track_caller]
fn one_request(b: &Bench) -> i64 {
    let [request] = b.requests()[..] else {
        panic!("{:?}", b.requests());
    };
    request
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
    assert_eq!(b.timings(), off_at_the_last_end(&[]));
    assert_coarse(one_request(&b), offset_ms, mode);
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
    let offset_ms = FT8_BOUND_MS + 100;
    // At the earliest DT the rhythm is still found, so that it may be found within the bound.
    let dt_ms = (model::numbers("DecodeQuality", "levelDTS")[0] * 1000.0).round() as i64;
    assert!(dt_ms < 0);
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, wrong_crc(off(offset_ms + dt_ms)))));
    let told = b.timings();
    assert_eq!(told.len(), N);
    assert_eq!(told[..N - 1], [NoEvidence; N - 1]);
    // Found within FOUND_WITHIN_MS, the rhythm lies on either side of the bound.
    assert!([NoEvidence, RhythmOff].contains(&told[N - 1]), "{told:?}");
    assert_coarse(one_request(&b), offset_ms, Ft8);
}

// Factor: bandBefore=nearBound, but just within the bound; from the requirement
// Proves: TC-043-006-E
#[test]
fn rhythm_just_within_the_bound_gives_no_rhythm_off() {
    // However the rhythm is found, it is not beyond the bound. A coarse request may be due.
    let offset_ms = FT8_BOUND_MS - FOUND_WITHIN_MS;
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, wrong_crc(off(offset_ms + 400)))));
    assert_eq!(b.timings(), [NoEvidence; N]);
}

// Factor: bandBefore=betweenBounds, stationOperatingMode=ft4
// Proves: TC-043-006-E
#[test]
fn rhythm_earlier_by_more_than_the_ft4_bound_gives_rhythm_off_and_a_positive_request_in_ft4() {
    let mut b = bench(Ft4);
    b.feed(&periods(Ft4, &times(N, wrong_crc(off(-2000)))));
    assert_eq!(b.timings(), off_at_the_last_end(&[]));
    let request = one_request(&b);
    assert!((request - 2000).abs() <= FOUND_WITHIN_MS, "{request}");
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
    assert_eq!(b.timings(), off_at_the_last_end(&[]));
    let request = one_request(&b);
    assert!(request < 0);
    assert!((request + MOVE_MS).abs() <= FOUND_WITHIN_MS, "{request}");
}

// Factor: bandBefore=fewerPeriods
// Proves: TC-043-006-N
#[test]
fn fewer_undecoded_periods_give_no_rhythm_off_and_no_request() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N - 1, off(7000))));
    assert_eq!(b.timings(), [NoEvidence; N - 1]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=notAgreeing
// Proves: TC-043-006-N
#[test]
fn rhythms_that_do_not_agree_give_no_rhythm_off_and_no_request() {
    // Each agrees with the one before it, the last not with the first.
    const STEP_MS: i64 = AGREE_WITHIN_MS - 200;
    const { assert!((N as i64 - 1) * STEP_MS > AGREE_WITHIN_MS + 2 * FOUND_WITHIN_MS) };
    let each: Vec<Vec<Signal>> = (0..N as i64).map(|n| off(4000 + n * STEP_MS)).collect();
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    assert_eq!(b.timings(), [NoEvidence; N]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=periodLengthChanged
// Proves: TC-043-006-N
#[test]
fn undecoded_periods_of_two_lengths_give_no_rhythm_off_and_no_request() {
    // One PC clock: 4 s off is in FT4 3.5 s off the other way, a transmission in each parity.
    let ft4_off = [off(4000), off(-3500)].concat();
    let half = N / 2;
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(half, off(4000))));
    b.mode(Ft4);
    b.feed(&periods(Ft4, &times(half, ft4_off.clone())));
    // One at each period end, and one at the change, which ends the source.
    assert_eq!(b.timings(), [NoEvidence; N + 1]);
    assert_eq!(b.requests(), []);

    // With as many FT4 periods as a series needs, theirs stands: each of them was off.
    b.take();
    b.feed(&periods(Ft4, &times(N - half, ft4_off)));
    let mut told = vec![NoEvidence; N - half - 1];
    told.push(RhythmOff);
    assert_eq!(b.timings(), told);
    assert_coarse(one_request(&b), -3500, Ft4);
}

// Factor: bandBefore=decodedBetween
// Proves: TC-043-006-N
#[test]
fn station_decoded_between_undecoded_periods_breaks_their_series() {
    let mut each = times(N - 1, off(7000));
    each.extend([vec![cq(0)], off(7000)]);
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    let mut told = vec![NoEvidence; N - 1];
    told.extend([StationDecoded, StationDecoded, NoEvidence]);
    assert_eq!(b.timings(), told);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=silentEverySecond
// Proves: TC-043-006-N
#[test]
fn undecoded_periods_with_silence_between_them_make_no_series() {
    const PERIODS: usize = 2 * N - 1;
    let each: Vec<Vec<Signal>> = (0..PERIODS)
        .map(|n| if n % 2 == 0 { off(7000) } else { vec![] })
        .collect();
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    assert_eq!(b.timings(), [NoEvidence; PERIODS]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=silentAfterOff
// Proves: TC-043-006-N
#[test]
fn silence_after_rhythm_off_gives_no_evidence() {
    let mut each = times(N, off(7000));
    each.extend(times(N, vec![]));
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &each));
    assert_eq!(b.timings(), off_at_the_last_end(&[NoEvidence; N]));
    assert_coarse(one_request(&b), 7000, Ft8);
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

/// The next period has a station, and becomes a transmit period once it is decoded.
fn feed_transmit_period_with_a_station(b: &mut Bench) {
    let audio = periods(Ft8, &[vec![cq(0)]]);
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.release();
    b.feed(&audio[samples_of_ms(12_000)..samples_of_ms(13_000)]);
    b.on_air(false);
    b.feed(&audio[samples_of_ms(13_000)..]);
}

// Factor: bandBefore=transmitAfterDecoded
// Proves: TC-043-006-N
#[test]
fn transmit_period_after_a_station_decoded_tells_nothing_at_its_end() {
    let mut b = bench(Ft8);
    feed_transmit_period_with_a_station(&mut b);
    b.feed(&periods(Ft8, &[vec![]]));
    assert_eq!(b.timings(), [StationDecoded, NoEvidence]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=undecodedSignals, with a transmit period in which a station is decoded among
// them; from the requirement
// Proves: TC-043-006-E
#[test]
fn transmit_period_among_undecoded_periods_does_not_break_their_series() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N - 1, off(7000))));
    feed_transmit_period_with_a_station(&mut b);
    assert_eq!(b.requests(), []);
    b.feed(&periods(Ft8, &[off(7000)]));
    let mut told = vec![NoEvidence; N - 1];
    told.extend([StationDecoded, RhythmOff]);
    assert_eq!(b.timings(), told);
    assert_coarse(one_request(&b), 7000, Ft8);
}

// Factor: bandBefore=undecodedSignals, with a new source before the last period; from the
// requirement
// Proves: TC-043-006-E
#[test]
fn new_source_among_undecoded_periods_does_not_break_their_series() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N - 1, off(7000))));
    b.lose_audio();
    b.start_audio_at(T0 + N as i64 * period_ms(Ft8));
    assert_eq!(b.sources(), 1, "the new one comes with its first block");
    b.feed(&periods(Ft8, &[off(7000)]));
    assert_eq!(b.sources(), 2);
    // One at each period end, and one at the loss.
    let mut told = vec![NoEvidence; N];
    told.push(RhythmOff);
    assert_eq!(b.timings(), told);
    assert_coarse(one_request(&b), 7000, Ft8);
}

// Factor: bandBefore=undecodedSignals, with another band before the last period; from the
// requirement
// Proves: TC-043-006-E
#[test]
fn another_band_among_undecoded_periods_does_not_break_their_series() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N - 1, off(7000))));
    b.dial(Some(DIAL_2));
    b.feed(&periods(Ft8, &[off(7000)]));
    assert_eq!(b.timings(), off_at_the_last_end(&[]));
    assert_coarse(one_request(&b), 7000, Ft8);
}

// Factor: bandBefore=freeTextAfterOff
// Proves: TC-043-006-P
#[test]
fn station_in_step_with_free_text_after_rhythm_off_is_decoded() {
    let mut b = bench(Ft8);
    let free_text = signal("TNX BOB 73 GL", 1200.0);
    let mut each = times(N, off(7000));
    each.push(vec![free_text]);
    b.feed(&periods(Ft8, &each));
    let told = off_at_the_last_end(&[StationDecoded, StationDecoded]);
    assert_eq!(b.timings(), told);
    assert_coarse(one_request(&b), 7000, Ft8);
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
    assert_eq!(b.timings(), [NoEvidence; N]);
    assert_eq!(b.requests(), []);
}

// Factor: bandBefore=movedOffByOtherStation
// Proves: TC-043-006-E
#[test]
fn rhythm_moved_off_by_another_station_gives_a_coarse_request_and_no_rhythm_off() {
    const CORRECTION_MS: i64 = 2000;
    const { assert!(CORRECTION_MS > AGREE_WITHIN_MS) };
    let audio = going_on(Ft8, N, 1500, &wrong_crc(off(0)));
    let mut b = bench(Ft8);
    let half = N / 2 * period_samples(Ft8);
    b.feed(&audio[..half]);
    b.set_clock_correction(CORRECTION_MS);
    b.feed(&audio[half..]);
    // Off in the second half alone; the rhythms agree on the PC clock.
    assert_eq!(b.timings(), [NoEvidence; N]);
    let request = one_request(&b);
    assert!((request + 1500).abs() <= FOUND_WITHIN_MS, "{request}");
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
    assert_eq!(b.timings(), off_at_the_last_end(&[RhythmOff; N]));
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

// Factor: bandBefore=undecodedSignals, with the last of the series' period ends and the next one in
// one call, the clock correction changing between them; from the requirement
// Proves: TC-043-006-E
#[test]
fn second_period_end_in_one_call_is_judged_by_the_clock_correction_then_in_force() {
    const OFF_MS: i64 = 3200;
    const { assert!(OFF_MS > FT8_BOUND_MS + FOUND_WITHIN_MS) };
    const BLOCK_AT_MS: i64 = 85_000;
    // The last period heard holds 10.3 s of each transmission, enough to find its rhythm.
    let heard = N * period_samples(Ft8) + samples_of_ms(14_000);
    let block_at = samples_of_ms(BLOCK_AT_MS);
    let audio = periods(Ft8, &times(N + 2, off(OFF_MS)));
    let mut b = Bench::at_t0(|w| w.takes_requests = true);

    // The first decoder run goes on, so that the first period does not end.
    b.pace.hold(hold_any(Begun));
    b.feed(&audio[..heard]);
    b.assert_held();
    assert_eq!(b.timings(), [NoEvidence; N - 1]);
    assert_eq!(b.requests(), []);
    b.take();

    // It gives its end, which Receive takes only with the block.
    b.pace.hold(hold(First, EndGiven));
    b.pace.release();
    b.pace.wait_until_held();
    b.pace.release();
    let taken = T0 + BLOCK_AT_MS + ms_of_samples(BLOCK as i64) + LATENCY_MS as i64;
    b.sleep(taken - b.shack_time_ms());
    b.receive.audio_block(AudioBlock {
        samples: audio[block_at..block_at + BLOCK].to_vec(),
        first_sample_time_ms: (T0 + BLOCK_AT_MS) as f64,
        gap_samples: (block_at - heard) as u64,
        new_start: false,
    });

    let request = one_request(&b);
    assert!((request + OFF_MS).abs() <= FOUND_WITHIN_MS, "{request}");
    let mut told = b.events();
    told.retain(|e| matches!(e, Event::Timing(_) | Event::Request(_)));
    let expected = [
        Event::Timing(RhythmOff),
        Event::Request(request),
        Event::Timing(NoEvidence),
    ];
    assert_eq!(told, expected);
}

// Factor: sourceEnd=audioLostAtEnd, afterCoarse=nothingAfter
// Proves: TC-043-006-E
#[test]
fn audio_lost_after_rhythm_off_tells_no_evidence_at_once() {
    let mut b = bench(Ft8);
    b.feed(&periods(Ft8, &times(N, off(7000))));
    b.lose_audio();
    assert_eq!(b.timings(), off_at_the_last_end(&[NoEvidence]));
    assert_coarse(one_request(&b), 7000, Ft8);
}

/// After the coarse request is taken, one station goes on, and the audio is lost once it is
/// decoded.
fn lost_at_the_first_station() -> Bench {
    let mut b = Bench::at_t0(|w| w.takes_requests = true);
    b.feed(&periods(Ft8, &times(N, off(7000))));
    let audio = going_on(Ft8, 2, 7000, &off(0)[..1]);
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

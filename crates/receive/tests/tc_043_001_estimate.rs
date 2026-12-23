//! TC-043-001: the estimate of how far the shack time is off, from stations whose DT is known, and
//! the clock correction asked for (CL-043-02).
//!
//! The stations call CQ at the DT the test gives them. The request expected is computed by
//! CL-043-02 from the dt of the messages given; the shack time takes no request, so that the
//! clock correction stays as the test sets it.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::band::{self, request_of, Band};
use common::signal::*;
use common::*;
use wsjt_rust_receive::estimate_limits::{MIN_SNR_DB, MIN_STATIONS, WINDOW_SECONDS};
use wsjt_rust_receive::DecoderPoint::{BeforeEnd, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{Final, First};
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::TimingEvidence::{NoEvidence, StationDecoded};

const P: i64 = 15_000;
const PERIOD: usize = 15 * RATE;

/// Stations 0 to n - 1, each at its DT.
fn stations(dts: &[f64]) -> Vec<Signal> {
    dts.iter()
        .enumerate()
        .map(|(n, dt)| cq(n).dt(*dt))
        .collect()
}

/// MIN_STATIONS stations, all later than the shack time.
fn later() -> Vec<Signal> {
    let dts: Vec<f64> = (0..MIN_STATIONS).map(|n| 0.3 + 0.1 * n as f64).collect();
    stations(&dts)
}

/// Periods of these stations, one after the other from T0.
fn heard(periods: &[Vec<Signal>], set: impl FnOnce(&mut World)) -> Bench {
    let mut band = Band::new(Ft8, periods.len(), 980);
    for (n, signals) in periods.iter().enumerate() {
        band.all_at(n, signals);
    }
    let mut b = Bench::at_t0(set);
    b.feed(&band.audio());
    let sent: usize = periods.iter().map(Vec::len).sum();
    assert_eq!(b.messages().len(), sent, "{:?}", b.texts());
    b
}

// Proves: TC-043-001-P
#[test]
fn several_observations_of_enough_stations_give_the_median_of_their_votes() {
    let periods: Vec<Vec<Signal>> = [0.0, 0.15, -0.1]
        .iter()
        .map(|shift| {
            let signals = later().into_iter();
            signals
                .map(|s| Signal {
                    dt: s.dt + shift,
                    ..s
                })
                .collect()
        })
        .collect();
    let b = heard(&periods, |_| ());
    assert_eq!(b.requests().len(), 3, "one at each period end");
    assert_eq!(b.requests().last(), Some(&request_of(&b.messages(), 0)));
}

// Factor: perStation=oneObservation
// Proves: TC-043-001-P
#[test]
fn one_observation_of_each_station_is_its_vote() {
    let b = heard(&[later()], |_| ());
    assert_eq!(b.requests(), [request_of(&b.messages(), 0)]);
}

// Factor: correctionInForce=true
// Proves: TC-043-001-P
#[test]
fn request_carries_the_whole_clock_correction() {
    let b = heard(&[later()], |w| w.clock_correction_ms = 300);
    let asked = request_of(&b.messages(), 300);
    assert_eq!(b.requests(), [asked]);
    assert!((asked - (300 - 450)).abs() < 100, "{asked}");
}

// Factor: side=allEarlier
// Proves: TC-043-001-P
#[test]
fn stations_all_earlier_ask_for_a_correction_forward() {
    let b = heard(&[stations(&[-0.3, -0.4, -0.5, -0.6])], |_| ());
    let asked = request_of(&b.messages(), 0);
    assert!(asked > 0);
    assert_eq!(b.requests(), [asked]);
}

// Factor: stationCount=fewerThanMinStations
// Proves: TC-043-001-N
#[test]
fn fewer_stations_than_the_minimum_ask_for_nothing() {
    let three = later()[..MIN_STATIONS - 1].to_vec();
    let b = heard(&[three.clone(), three], |_| ());
    assert_eq!(b.requests(), []);
}

// Factor: side=mixed
// Proves: TC-043-001-N
#[test]
fn stations_on_both_sides_ask_for_nothing() {
    let b = heard(&[stations(&[0.4, 0.5, -0.4, -0.5])], |_| ());
    assert_eq!(b.requests(), []);
}

// Factor: side=withinMargin
// Proves: TC-043-001-N
#[test]
fn stations_within_the_margin_ask_for_nothing() {
    use wsjt_rust_receive::estimate_limits::SIDE_MARGIN_MS;
    let b = heard(&[stations(&[0.0, 0.0, 0.0, 0.0])], |_| ());
    for m in b.messages() {
        let dt = band::pc_dt_ms(&m, 0);
        assert!(dt.abs() <= SIDE_MARGIN_MS, "the test's DT: {m:?}");
    }
    assert_eq!(b.requests(), []);
}

// Factor: heardKind=withOneNoObservation
// Proves: TC-043-001-N
#[test]
fn station_too_weak_to_observe_is_no_vote() {
    let mut signals = later();
    signals[3].snr_db = f64::from(MIN_SNR_DB) - 1.0;
    let b = heard(&[signals], |_| ());
    let weak = b.messages().into_iter().find(|m| m.content == cq(3).text);
    let weak = weak.expect("the weak station is decoded");
    assert!(weak.snr_db < MIN_SNR_DB, "the test's SNR: {weak:?}");
    assert_eq!(b.requests(), []);
}

// Factor: heardKind=beforeOff
// Proves: TC-043-001-N
#[test]
fn stations_heard_before_an_off_period_are_no_observations() {
    let mut band = Band::new(Ft8, 3, 981);
    band.all_at(0, &later());
    // Transmissions half a period off, in periods 0 to 2: period 1 is undecoded.
    for (n, start_ms) in [(0, P / 2), (1, P + P / 2)] {
        band.starting_at_ms(
            start_ms,
            &signal("CQ SM5ABC JO89", 2300.0 + 250.0 * n as f64),
        );
    }
    band.all_at(2, &later()[..MIN_STATIONS - 1]);
    let mut b = Bench::at_t0(|_| ());
    b.feed(&band.audio());
    // With each station and at its period's end; period 1 alone is off, which makes no series.
    let mut told = vec![StationDecoded; MIN_STATIONS + 1];
    told.push(NoEvidence);
    told.extend([StationDecoded; MIN_STATIONS]);
    assert_eq!(b.timings(), told);
    assert_eq!(b.requests().len(), 1, "at the end of period 0 alone");
}

// Factor: heardKind=beforeSource
// Proves: TC-043-001-N
#[test]
fn stations_heard_before_the_source_began_are_no_observations() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &later(), 982));
    assert_eq!(b.requests().len(), 1);
    b.lose_audio();
    b.start_audio_at(T0 + 2 * P);
    b.feed(&period(Ft8, &later()[..MIN_STATIONS - 1], 983));
    assert_eq!(b.messages().len(), 2 * MIN_STATIONS - 1);
    assert_eq!(b.requests().len(), 1);
}

// Factor: heardKind=noneInPeriod
// Proves: TC-043-001-E
#[test]
fn stations_heard_in_transmit_periods_count_once_a_period_end_hears_one() {
    let mut band = Band::new(Ft8, 3, 984);
    band.all_at(0, &later()).at(2, &later()[0]);
    let audio = band.audio();
    let mut b = Bench::at_t0(|_| ());
    b.pace.hold(hold(First, MessageGiven));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.release();
    b.feed(&audio[samples_of_ms(12_000)..samples_of_ms(13_000)]);
    b.on_air(false);
    assert_eq!(b.messages().len(), MIN_STATIONS, "{:?}", b.texts());
    b.feed(&audio[samples_of_ms(13_000)..2 * PERIOD + BLOCK]);
    assert_eq!(b.requests(), [], "no station heard in period 1");
    b.feed(&audio[2 * PERIOD + BLOCK..]);
    assert_eq!(b.requests(), [request_of(&b.messages(), 0)]);
}

/// Station 3 is heard at T0 + 11.9 s + 8 s, and stations 0 to 2 in period 8. Gives the requests at
/// the end of period 8, whose decoding is done this long after station 3 was heard.
fn asked_after(ms: i64) -> usize {
    let mut band = Band::new(Ft8, 9, 985);
    band.at(0, &later()[3]).all_at(8, &later()[..3]);
    let audio = band.audio();
    let mut b = Bench::at_t0(|_| ());
    let first = place(First).div_ceil(BLOCK) * BLOCK;
    b.feed(&audio[..first - BLOCK]);
    b.pace.hold(hold(First, MessageGiven));
    b.give(&audio[first - BLOCK..first]);
    b.pace.wait_until_held();
    // Nothing runs while the PC sleeps; the message comes after it.
    b.sleep(8000);
    b.receive.run();
    assert_eq!(b.messages().len(), 1);
    let heard_at = b.shack_time_ms();
    b.release();
    let last = 8 * PERIOD + place(Final).div_ceil(BLOCK) * BLOCK;
    b.feed(&audio[first..last - BLOCK]);
    b.pace.hold(hold(Final, BeforeEnd));
    b.give(&audio[last - BLOCK..last]);
    b.pace.wait_until_held();
    b.wait_until(heard_at + ms);
    b.take();
    b.release();
    assert_eq!(b.messages().len(), 0, "all were given before");
    b.requests().len()
}

// Factor: base run, a station heard exactly the window before the period end; from the requirement
// Proves: TC-043-001-E
#[test]
fn station_heard_exactly_the_window_before_counts_and_a_ms_earlier_not() {
    const WINDOW_MS: i64 = WINDOW_SECONDS * 1000;
    assert_eq!(asked_after(WINDOW_MS), 1);
    assert_eq!(asked_after(WINDOW_MS + 1), 0);
}

// Factor: base run, the PC sleeps between the stations heard; from the requirement
// Proves: TC-043-001-E
#[test]
fn time_the_pc_sleeps_counts_in_the_window() {
    for (sleep_ms, asked) in [(4 * P, 2), (8 * P, 1)] {
        let mut b = Bench::at_t0(|_| ());
        b.feed(&period(Ft8, &later(), 986));
        b.sleep(sleep_ms);
        // The slice audio goes on with a gap of known length.
        b.miss(samples_of_ms(sleep_ms));
        b.feed(&period(Ft8, &later()[..MIN_STATIONS - 1], 987));
        assert_eq!(b.messages().len(), 2 * MIN_STATIONS - 1);
        assert_eq!(b.requests().len(), asked, "after {sleep_ms} ms");
    }
}

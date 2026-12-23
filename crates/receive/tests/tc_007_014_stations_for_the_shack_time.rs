//! TC-007-014: the stations and the period ends receive takes for the shack time (CL-007-13).
//!
//! A station decoded shows as stationDecoded told at once with its message (CL-043-04). A station
//! heard shows in the clock correction asked for: four stations heard are evidence (CL-043-02),
//! three are not. The request expected is computed by CL-043-02 from the dt of the messages given.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::band::request_of;
use common::signal::*;
use common::*;
use wsjt_rust_receive::DecoderPoint::MessageGiven;
use wsjt_rust_receive::FT8DecoderRun::{Final, First};
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::TimingEvidence::{self, NoEvidence, StationDecoded};

/// Three stations in step with the shack time, each calling CQ.
fn three() -> Vec<Signal> {
    [0.3, 0.4, 0.5]
        .iter()
        .enumerate()
        .map(|(n, dt)| cq(n).dt(*dt))
        .collect()
}

/// The three and this message, 0.6 s late, at 2000 Hz.
fn with(text: &str) -> Vec<Signal> {
    let mut signals = three();
    signals.push(signal(text, 2000.0).dt(0.6));
    signals
}

fn decoded(n: usize) -> Vec<TimingEvidence> {
    vec![StationDecoded; n]
}

/// What the shack time was told is told before what it was asked.
#[track_caller]
fn assert_told_before_asked(b: &Bench) {
    let events = b.events();
    let last_told = events.iter().rposition(|e| matches!(e, Event::Timing(_)));
    let first_asked = events.iter().position(|e| matches!(e, Event::Request(_)));
    if let (Some(told), Some(asked)) = (last_told, first_asked) {
        assert!(told < asked, "{events:?}");
    }
}

/// One period of these signals, with the clock correction for its first sample.
fn one_period(mode: OperatingMode, signals: &[Signal], set: impl FnOnce(&mut World)) -> Bench {
    let mut b = Bench::at_t0(|w| {
        w.mode = mode;
        set(w);
    });
    b.feed(&period(mode, signals, 990));
    assert_eq!(b.messages().len(), signals.len(), "{:?}", b.texts());
    b
}

#[track_caller]
fn assert_heard_and_asked(mode: OperatingMode, last: &str) {
    let b = one_period(mode, &with(last), |_| ());
    assert_eq!(b.timings(), decoded(5), "four at once and one at the end");
    assert_eq!(b.requests(), [request_of(&b.messages(), 0)]);
    assert_told_before_asked(&b);
}

// Proves: TC-007-014-P
#[test]
fn ft8_station_named_as_from_is_heard_and_decoded() {
    assert_heard_and_asked(Ft8, "CQ OE3ABC JN88");
}

// Factor: stationOperatingMode=ft4
// Proves: TC-007-014-P
#[test]
fn ft4_station_named_as_from_is_heard_and_decoded() {
    let signals: Vec<Signal> = with("CQ OE3ABC JN88")
        .into_iter()
        .map(|s| Signal {
            dt: s.dt - 0.1,
            ..s
        })
        .collect();
    let b = one_period(Ft4, &signals, |_| ());
    assert_eq!(b.timings(), decoded(5));
    assert_eq!(b.requests(), [request_of(&b.messages(), 0)]);
}

// Factor: namedStation=nonstandardCQ
// Proves: TC-007-014-P
#[test]
fn nonstandard_callsign_calling_cq_is_heard() {
    assert_heard_and_asked(Ft8, "CQ PJ4/K1ABC");
}

// Factor: namedStation=notNamed
// Proves: TC-007-014-N
#[test]
fn message_that_names_no_station_decodes_one_and_hears_none() {
    let b = one_period(Ft8, &with("TNX BOB 73 GL"), |_| ());
    assert_eq!(b.timings(), decoded(5));
    assert_eq!(b.requests(), []);
}

// Factor: namedStation=shackCallsign
// Proves: TC-007-014-N
#[test]
fn message_from_the_shack_callsign_decodes_and_hears_no_station() {
    let b = one_period(Ft8, &with("W9XYZ HB9BLA JN47"), |_| ());
    assert_eq!(b.timings(), decoded(4), "three at once and one at the end");
    assert_eq!(b.requests(), []);
}

// Factor: namedStation=notNamed, each family and callsign field; from the requirement
// Factor: namedStation=shackCallsign, in a nonstandard message; from the requirement
// Proves: TC-007-014-E
#[test]
fn each_family_decodes_and_hears_as_its_from_says() {
    // The message, the shack's callsign, whether it decodes a station and whether it hears one.
    for (text, shack, decodes, hears) in [
        ("PA9XYZ G4ABC/P RR73", SHACK, true, true),
        ("W9XYZ K1ABC 16D NB", SHACK, true, true),
        ("K1ABC W9XYZ R 589 MA", SHACK, true, true),
        ("W9XYZ <PJ4/K1ABC> -11", SHACK, true, false),
        ("K1ABC RR73; W9XYZ <KH1/KH7Z> -08", SHACK, true, false),
        ("<W9XYZ> PJ4/K1ABC RRR", SHACK, true, false),
        ("123456789ABCDEF012", SHACK, true, false),
        ("K1ABC FN42 37", SHACK, true, false),
        ("<W9XYZ> YW18FIFA RRR", "YW18FIFA", false, false),
        ("YW18FIFA <W9XYZ> RRR", "YW18FIFA", true, false),
        ("CQ YW18FIFA", "YW18FIFA", false, false),
    ] {
        let b = one_period(Ft8, &with(text), |w| w.callsign = shack.into());
        let at_once = 3 + usize::from(decodes);
        assert_eq!(b.timings(), decoded(at_once + 1), "{text}");
        assert_eq!(b.requests().len(), usize::from(hears), "{text}");
        if hears {
            assert_eq!(b.requests(), [request_of(&b.messages(), 0)], "{text}");
        }
    }
}

// Factor: correction=ahead700
// Proves: TC-007-014-P
#[test]
fn dt_on_the_pc_clock_is_the_dt_less_the_clock_correction() {
    let b = one_period(Ft8, &with("CQ OE3ABC JN88"), |w| {
        w.clock_correction_ms = 700;
    });
    assert_eq!(b.requests(), [request_of(&b.messages(), 700)]);
}

// Factor: stationOperatingMode=ft4, a DT just beside a half ms; from the requirement
// Proves: TC-007-014-E
#[test]
fn dt_on_the_pc_clock_is_rounded_to_whole_ms_and_not_cut_off() {
    // Sample 251 of the FT4 decoder's 666.67 in a second, against the nominal start at 0.5 s.
    let dt: f64 = 251.0 / 666.67 - 0.5;
    let ms = dt * 1000.0;
    assert_eq!((ms.round(), ms.trunc()), (-124.0, -123.0));
    let signals: Vec<Signal> = (0..4).map(|n| cq(n).dt(dt)).collect();
    let b = one_period(Ft4, &signals, |_| ());
    for m in b.messages() {
        assert!((m.dt_s - dt).abs() < 1e-5, "the test's DT: {m:?}");
    }
    assert_eq!(b.requests(), [124]);
}

// Factor: correction=changedInPeriod
// Proves: TC-007-014-E
#[test]
fn clock_correction_of_the_first_sample_of_the_period_counts() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &with("CQ OE3ABC JN88"), 991);
    b.feed(&audio[..samples_of_ms(2000)]);
    b.set_clock_correction(100);
    b.feed(&audio[samples_of_ms(2000)..]);
    b.feed_silence(samples_of_ms(1000));
    assert_eq!(b.messages().len(), 4);
    assert_eq!(b.requests(), [request_of(&b.messages(), 0)]);
}

// Factor: inTransmitPeriod=true
// Proves: TC-007-014-N
#[test]
fn transmit_period_gives_no_period_end() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &with("CQ OE3ABC JN88"), 992);
    // Four stations are evidence, so only the transmit period leaves the request out.
    b.pace.hold(hold(First, MessageGiven).after(3));
    b.feed(&audio[..samples_of_ms(12_000)]);
    b.assert_held();
    b.transmit();
    b.release();
    b.feed(&audio[samples_of_ms(12_000)..]);
    b.on_air(false);
    b.feed_silence(samples_of_ms(1000));
    assert_eq!(b.messages().len(), 4, "{:?}", b.texts());
    assert_eq!(b.timings(), decoded(4), "at once only");
    assert_eq!(b.requests(), []);
}

// Factor: periodEnd=periodDecodedNotGiven
// Proves: TC-007-014-E
#[test]
fn period_end_counts_when_its_period_decoded_is_not_given() {
    let mut b = Bench::at_t0(|_| ());
    let signals = with("CQ OE3ABC JN88");
    // All four are heard before the first decoder run passes its time limit.
    b.pace.hold(hold(First, MessageGiven).after(3));
    b.feed(&period(Ft8, &signals, 993)[..samples_of_ms(12_000)]);
    b.assert_held();
    assert_eq!(b.messages().len(), 4, "{:?}", b.texts());
    // The next period's decoding is done, without a decoder run, while the first one is in work.
    let next = noise(samples_of_ms(15_000 + 1000), 994);
    let rest = period(Ft8, &signals, 993)[samples_of_ms(12_000)..].to_vec();
    b.feed(&[rest, next].concat());
    let given: Vec<i64> = b.periods().iter().map(|p| p.period_start_ms).collect();
    assert_eq!(given, [T0 + 15_000]);
    b.take();
    b.release();
    assert_eq!(b.periods(), [], "the first period's is not given");
    assert_eq!(b.messages(), []);
    assert_eq!(b.timings(), decoded(1), "at its end");
    assert_eq!(b.requests().len(), 1);
}

// Factor: periodEnd=decodingNeverDone
// Proves: TC-007-014-N
#[test]
fn period_whose_decoding_is_never_done_gives_no_period_end() {
    let mut b = Bench::at_t0(|_| ());
    let audio = period(Ft8, &with("CQ OE3ABC JN88"), 995);
    b.feed(&audio[..place(Final) - BLOCK]);
    let written = b.messages().len();
    assert_eq!(written, 4);
    b.lose_audio();
    b.wait(5000);
    assert_eq!(b.periods(), []);
    let mut told = decoded(written);
    told.push(NoEvidence);
    assert_eq!(b.timings(), told, "the end of the source alone");
    assert_eq!(b.requests(), []);
}

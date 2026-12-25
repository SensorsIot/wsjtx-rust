//! TC-044-030 'The AudioEndpoints taken or refused from their reading', verifying CL-044-20.
//!
//! Base run: the PC's reading gives each active AudioEndpoint with its container and its USB
//! parent, before ReadAudioEndpoints::answerMaxSeconds pass. The TestFake of the PC's audio
//! records each read; the TestFake of the clock's TwinPart lets the read's timer elapse.

mod common;

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use common::*;
use wsjt_rust_settings::*;

fn list_request() -> SettingsRequest {
    SettingsRequest::ListAudioEndpoints(ListAudioEndpoints)
}

fn ids(v: &SettingsValues) -> Vec<String> {
    v.audio_endpoints.iter().map(|e| e.id.clone()).collect()
}

// Proves: TC-044-030-P
#[test]
fn each_active_endpoint_of_the_reading_is_listed() {
    let setup = Setup {
        start_endpoints: None,
        ..Setup::default()
    };
    let mut bench = Bench::with(setup);
    assert_eq!(
        bench.reads().len(),
        1,
        "the start reads the PC's AudioEndpoints"
    );
    assert_eq!(bench.last_timer().1, ReadAudioEndpoints::ANSWER_MAX_SECONDS);
    let read = bench.last_read();
    bench.reading(
        read,
        vec![input("in1", "Mic"), output("out1", "Speakers")],
        false,
    );
    let v = bench.values();
    assert_eq!(
        v.audio_endpoints,
        vec![
            AudioEndpointEntry {
                id: "in1".into(),
                name: Some("Mic".into()),
                label: "Mic".into(),
                direction: AudioDirection::Input,
                present: true,
                radio_model: None,
            },
            AudioEndpointEntry {
                id: "out1".into(),
                name: Some("Speakers".into()),
                label: "Speakers".into(),
                direction: AudioDirection::Output,
                present: true,
                radio_model: None,
            },
        ]
    );
    assert_eq!(v.audio_endpoint_failure, None);
}

// Factor: containerPresent=false
// Proves: TC-044-030-E
#[test]
fn endpoint_without_a_container_is_listed() {
    let mut bench = Bench::new();
    let mut e = input("in1", "Mic");
    e.container_id = None;
    assert_taken(&bench.list(vec![e, output("out1", "Speakers")]));
    assert_eq!(ids(&bench.values()), ["in1", "out1"]);
    assert_eq!(bench.values().audio_endpoint_failure, None);
}

// Factor: usbParentPresent=false
// Proves: TC-044-030-E
#[test]
fn endpoint_without_a_usb_parent_is_listed() {
    let mut bench = Bench::new();
    let mut e = output("out1", "Speakers");
    e.usb_parent = None;
    assert_taken(&bench.list(vec![input("in1", "Mic"), e]));
    assert_eq!(ids(&bench.values()), ["in1", "out1"]);
}

// Proves: TC-044-030-N
#[test]
fn failed_reading_fails_the_list() {
    let mut bench = Bench::new();
    assert_taken(&bench.list(vec![input("in1", "Mic")]));
    let before = bench.answer_count();
    bench.send(op(), list_request());
    let read = bench.last_read();
    bench.reading(read, vec![], true);
    assert_taken(&bench.answer_since(before, op(), &list_request()));
    let v = bench.values();
    assert_eq!(
        v.audio_endpoint_failure,
        Some(AudioEndpointFailure::AudioUnavailable)
    );
    assert!(v.audio_endpoints.is_empty());
}

// Proves: TC-044-030-E
#[test]
fn reading_before_the_limit_is_taken_and_its_late_timer_changes_nothing() {
    let mut bench = Bench::new();
    bench.send(op(), list_request());
    let (timer, seconds) = bench.last_timer();
    assert_eq!(seconds, ReadAudioEndpoints::ANSWER_MAX_SECONDS);
    let read = bench.last_read();
    bench.reading(read, vec![input("in1", "Mic")], false);
    assert_taken(&bench.answer_since(0, op(), &list_request()));
    let (n, v) = (bench.answer_count(), bench.values());
    bench.elapse(timer);
    assert_eq!((bench.answer_count(), bench.values()), (n, v));
}

// Proves: TC-044-030-N
#[test]
fn no_reading_before_the_limit_fails_and_a_late_reading_renews_nothing() {
    let mut bench = Bench::new();
    assert_taken(&bench.list(vec![input("in1", "Mic")]));
    let before = bench.answer_count();
    bench.send(op(), list_request());
    let read = bench.last_read();
    let (timer, _) = bench.last_timer();
    bench.elapse(timer);
    assert_taken(&bench.answer_since(before, op(), &list_request()));
    let failed_list = bench.values();
    assert_eq!(
        failed_list.audio_endpoint_failure,
        Some(AudioEndpointFailure::AudioUnavailable)
    );
    let n = bench.answer_count();
    bench.reading(read, vec![input("in2", "Other Mic")], false);
    assert_eq!(bench.values(), failed_list, "a late reading renews nothing");
    assert_eq!(bench.answer_count(), n);
}

// Proves: TC-044-030-N
#[test]
fn reading_fails_once_the_seconds_have_passed_on_the_pcs_own_clock_and_not_before() {
    let (elapsed, timers) = channel();
    let setup = Setup {
        start_endpoints: None,
        ..Setup::default()
    };
    let begun = Instant::now();
    let storage = StorageState::with_first_values();
    let mut bench = Bench::start_filled(setup, storage, |seams| {
        seams.timer = Box::new(OperatingSystemTimer::new(elapsed));
    });
    let limit = Duration::from_secs(ReadAudioEndpoints::ANSWER_MAX_SECONDS as u64);
    // Well above the limit: a protection against hanging, no bound of the promise.
    let timer = timers
        .recv_timeout(limit + Duration::from_secs(30))
        .expect("the read's timer elapses");
    assert!(begun.elapsed() >= limit, "{:?}", begun.elapsed());
    assert_eq!(bench.values().audio_endpoint_failure, None);
    bench.elapse(timer);
    assert_eq!(
        bench.values().audio_endpoint_failure,
        Some(AudioEndpointFailure::AudioUnavailable)
    );
}

// Proves: TC-044-030-N
#[test]
fn reading_that_names_another_read_is_not_taken() {
    let mut bench = Bench::new();
    bench.send(op(), list_request());
    let read = bench.last_read();
    bench.reading(
        ReadId(read.0.wrapping_add(1)),
        vec![input("x", "Wrong")],
        false,
    );
    assert_eq!(bench.answer_count(), 0);
    assert!(bench.values().audio_endpoints.is_empty());
    bench.reading(read, vec![input("in1", "Mic")], false);
    assert_taken(&bench.answer_since(0, op(), &list_request()));
    assert_eq!(ids(&bench.values()), ["in1"]);
}

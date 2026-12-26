//! TC-044-024 'The AudioEndpoints listed, none opened', verifying CL-044-20 at CaseLevel 3.
//!
//! It works with the OperatingSystem of the PC it runs on: the product's own filler
//! OperatingSystemPcAudio fills pcAudioPort, and the list at the shack's start reads the PC's
//! active AudioEndpoints within the real ReadAudioEndpoints::answerMaxSeconds.
//!
//! The ExpectedValues come from Windows' Core Audio interface (common::core_audio),
//! another way to the same AudioEndpoints than the product's: the active ones with their ids,
//! names and containers, and the device each belongs to. The same script watches Windows' audio
//! sessions while the product reads: an opened AudioEndpoint has a session of the process that
//! opened it.
//!
//! Needed on the PC: Windows PowerShell and one active AudioEndpoint at least.

mod common;

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use common::core_audio::{core_audio_endpoints, Place, Watch};
use common::*;
use wsjt_rust_settings::*;

// Proves: TC-044-024-P
#[test]
fn the_pcs_active_endpoints_are_listed_in_time_and_none_is_opened() {
    let mut known = core_audio_endpoints();
    assert!(!known.is_empty(), "this PC has an active AudioEndpoint");
    let watch = Watch::begin("read");

    let (sender, readings) = channel();
    let setup = Setup {
        start_endpoints: None,
        ..Setup::default()
    };
    let storage = StorageState::with_first_values();
    let asked = Instant::now();
    let mut bench = Bench::start_filled(setup, storage, |seams| {
        seams.pc_audio = Box::new(OperatingSystemPcAudio::new(sender))
    });
    let limit = Duration::from_secs(ReadAudioEndpoints::ANSWER_MAX_SECONDS as u64);
    let reading = readings.recv_timeout(limit.saturating_sub(asked.elapsed()));
    let took = asked.elapsed();
    let opened = watch.end();
    let reading = reading.unwrap_or_else(|e| panic!("no reading before {limit:?} pass: {e}"));
    eprintln!(
        "{} AudioEndpoints read of {} active, {} with a container, {} with a USB parent, in {took:?}",
        reading.endpoints.len(),
        known.len(),
        known.iter().filter(|k| k.place.container.is_some()).count(),
        known.iter().filter(|k| k.place.usb_parent.is_some()).count()
    );
    assert!(!reading.failed, "the reading failed after {took:?}");

    assert_eq!(opened, Vec::<String>::new(), "none opened for it");

    let mut faults: Vec<String> = Vec::new();
    for e in &reading.endpoints {
        let Some(at) = known.iter().position(|k| k.id == e.id) else {
            faults.push(format!("not active, or given twice: {e:?}"));
            continue;
        };
        let k = known.remove(at);
        if (e.friendly_name.as_str(), e.direction) != (k.name.as_str(), k.direction) {
            faults.push(format!("another name or direction: {e:?} of {k:?}"));
        }
        let place = Place {
            container: e.container_id.clone(),
            usb_parent: e.usb_parent.clone(),
        };
        if !place.is(&k.place) {
            faults.push(format!("another container or USB parent: {e:?} of {k:?}"));
        }
    }
    faults.extend(known.iter().map(|k| format!("active, and not read: {k:?}")));
    assert!(faults.is_empty(), "{faults:#?}");

    let ids: Vec<String> = reading.endpoints.iter().map(|e| e.id.clone()).collect();
    bench.settings.audio_endpoints_reading(reading);
    bench.finish_keepings();
    let v = bench.values();
    assert_eq!(v.audio_endpoint_failure, None);
    let listed: Vec<String> = v.audio_endpoints.iter().map(|e| e.id.clone()).collect();
    assert_eq!(listed, ids, "the list is the reading's, in its order");
    assert!(v.audio_endpoints.iter().all(|e| e.present));
}

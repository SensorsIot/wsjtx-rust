//! TC-044-006 'The names, labels and remembered names of the AudioEndpoints', verifying
//! CL-044-07.
//!
//! Base run: the operator's ListAudioEndpoints; no two present AudioEndpoints of a direction
//! share a name; exactly one of each direction is at the radio's place; the input the settings
//! name is present; no keeping of the names is open.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use wsjt_rust_settings::*;

const MODEL: &str = "IC-7300";

fn radio_place() -> RadioPlace {
    RadioPlace {
        container: Some("{radio-box}".into()),
        usb_parent: Some("USB\\VID_08BB&PID_2901\\5&1A2B".into()),
        model: Some(MODEL.into()),
    }
}

fn at_radio(mut e: ReadAudioEndpoint) -> ReadAudioEndpoint {
    e.container_id = Some("{radio-box}".into());
    e
}

/// Two inputs and two outputs; the second of each at the radio's place.
fn pc() -> Vec<ReadAudioEndpoint> {
    vec![
        input("in-1", "Microphone (Realtek Audio)"),
        at_radio(input("in-2", "  Line  In ( USB  Audio CODEC )  ")),
        output("out-1", "Speakers (Realtek Audio)"),
        at_radio(output("out-2", "Speakers ( USB Audio CODEC )")),
    ]
}

fn bench_at_radio() -> Bench {
    let setup = Setup {
        shack: ShackState {
            radio_place: Some(radio_place()),
            ..ShackState::default()
        },
        ..Setup::default()
    };
    Bench::with(setup)
}

fn entry(
    id: &str,
    name: &str,
    label: &str,
    direction: AudioDirection,
    radio: bool,
) -> AudioEndpointEntry {
    AudioEndpointEntry {
        id: id.into(),
        name: Some(name.into()),
        label: label.into(),
        direction,
        present: true,
        radio_model: radio.then(|| MODEL.to_string()),
    }
}

/// The audioLastNames of every keeping begun, in order.
fn names_kept(bench: &Bench) -> Vec<Vec<NamedAudioEndpoint>> {
    bench
        .steps()
        .into_iter()
        .filter_map(|step| match step {
            KeepStep::Parts { parts, .. } => parts.into_iter().find_map(|p| match p {
                KeptPart::AudioLastNames(n) => Some(n),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

fn named(direction: AudioDirection, id: &str, name: &str) -> NamedAudioEndpoint {
    NamedAudioEndpoint {
        direction,
        id: id.into(),
        name: name.into(),
    }
}

fn list_request() -> SettingsRequest {
    SettingsRequest::ListAudioEndpoints(ListAudioEndpoints)
}

// Proves: TC-044-006-P
#[test]
fn list_gives_names_labels_and_the_radios_and_keeps_the_named_ones_last_name() {
    let mut bench = bench_at_radio();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-2".into()))]));
    let rev = bench.values().revision;
    bench.send(op(), list_request());
    assert_eq!(bench.answer_count(), 1, "no answer before the list stands");
    let read = bench.last_read();
    bench.reading(read, pc(), false);
    assert_taken(&bench.answer_since(1, op(), &list_request()));
    let v = bench.values();
    use AudioDirection::{Input, Output};
    assert_eq!(
        v.audio_endpoints,
        vec![
            entry(
                "in-1",
                "Microphone (Realtek Audio)",
                "Microphone (Realtek Audio)",
                Input,
                false
            ),
            entry(
                "in-2",
                "Line In (USB Audio CODEC)",
                "Line In (USB Audio CODEC) — IC-7300",
                Input,
                true
            ),
            entry(
                "out-1",
                "Speakers (Realtek Audio)",
                "Speakers (Realtek Audio)",
                Output,
                false
            ),
            entry(
                "out-2",
                "Speakers (USB Audio CODEC)",
                "Speakers (USB Audio CODEC) — IC-7300",
                Output,
                true
            ),
        ]
    );
    assert_eq!(v.audio_endpoint_failure, None);
    assert_eq!(
        names_kept(&bench).last(),
        Some(&vec![named(Input, "in-2", "Line In (USB Audio CODEC)")]),
        "the last known name of the one named, no other"
    );
    assert_eq!(v.revision, rev, "a keeping of the names raises no revision");
}

// Proves: TC-044-006-E
#[test]
fn names_are_kept_anew_only_when_they_change() {
    let mut bench = bench_at_radio();
    assert_taken(&bench.save(vec![SettingChange::OutputAudioEndpoint(Some(
        "out-1".into(),
    ))]));
    assert_taken(&bench.list(pc()));
    let kept = names_kept(&bench).len();
    assert_taken(&bench.list(pc()));
    assert_eq!(
        names_kept(&bench).len(),
        kept,
        "unchanged names are not kept again"
    );
    let mut renamed = pc();
    renamed[2].friendly_name = "Lautsprecher".into();
    assert_taken(&bench.list(renamed));
    assert_eq!(
        names_kept(&bench).last(),
        Some(&vec![named(
            AudioDirection::Output,
            "out-1",
            "Lautsprecher"
        )])
    );
}

// Factor: trigger=shackStart
// Proves: TC-044-006-P
#[test]
fn list_at_the_start_is_read_before_the_first_request_is_taken() {
    let setup = Setup {
        shack: ShackState {
            radio_place: Some(radio_place()),
            ..ShackState::default()
        },
        start_endpoints: None,
        ..Setup::default()
    };
    let mut bench = Bench::with(setup);
    let request = save(Some(0), vec![SettingChange::HoldTx(true)]);
    bench.send(op(), request.clone());
    bench.finish_keepings();
    assert_eq!(
        bench.answer_count(),
        0,
        "held until the start's list stands"
    );
    let read = bench.last_read();
    bench.reading(read, pc(), false);
    assert_taken(&bench.answer_since(0, op(), &request));
    assert_eq!(bench.values().audio_endpoints.len(), 4);
    assert!(bench.values().audio_endpoints[1].radio_model.is_some());
}

// Factor: trigger=radioPlaceChanged
// Proves: TC-044-006-P
#[test]
fn change_of_the_radios_place_marks_the_last_list_anew_without_a_read() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_taken(&bench.list(pc()));
    assert!(bench
        .values()
        .audio_endpoints
        .iter()
        .all(|e| e.radio_model.is_none()));
    let (reads, kept) = (bench.reads().len(), names_kept(&bench).len());
    bench.shack(ShackAttribute::RadioPlace, |s| {
        s.radio_place = Some(radio_place())
    });
    let v = bench.values();
    assert_eq!(
        v.audio_endpoints[1].label,
        "Line In (USB Audio CODEC) — IC-7300"
    );
    assert_eq!(v.audio_endpoints[3].radio_model.as_deref(), Some(MODEL));
    assert_eq!(bench.reads().len(), reads, "without a read");
    assert_eq!(names_kept(&bench).len(), kept, "renews no name");
    bench.shack(ShackAttribute::RadioPlace, |s| s.radio_place = None);
    assert!(bench
        .values()
        .audio_endpoints
        .iter()
        .all(|e| e.radio_model.is_none()));
}

// Factor: trigger=radioPlaceChanged after a failed list
// Proves: TC-044-006-E
#[test]
fn failed_list_has_nothing_to_mark() {
    let mut bench = Bench::new();
    bench.send(op(), list_request());
    let read = bench.last_read();
    bench.reading(read, vec![], true);
    bench.shack(ShackAttribute::RadioPlace, |s| {
        s.radio_place = Some(radio_place())
    });
    let v = bench.values();
    assert!(v.audio_endpoints.is_empty());
    assert_eq!(
        v.audio_endpoint_failure,
        Some(AudioEndpointFailure::AudioUnavailable)
    );
}

// Factor: sharedName=true
// Proves: TC-044-006-P
#[test]
fn present_endpoints_of_one_direction_with_one_name_are_numbered_by_their_ids() {
    let mut bench = Bench::new();
    let reading = vec![
        input("mic-b", "USB  Mic"),
        input("mic-a", "USB Mic"),
        input("mic-B", "USB Mic "),
        output("spk", "USB Mic"),
    ];
    assert_taken(&bench.list(reading));
    let labels: Vec<(String, String)> = bench
        .values()
        .audio_endpoints
        .iter()
        .map(|e| (e.id.clone(), e.label.clone()))
        .collect();
    // The label of the n-th of a shared name: the name, a blank, "#" and n.
    let n = |id: &str, place: usize| (id.to_string(), format!("USB Mic #{place}"));
    assert_eq!(
        labels,
        vec![
            n("mic-b", 3),
            n("mic-a", 2),
            n("mic-B", 1),
            ("spk".to_string(), "USB Mic".to_string()),
        ],
        "in the byte order of the ids, each direction by itself"
    );
}

// Factor: radioMatch=notOne
// Proves: TC-044-006-N
#[test]
fn none_is_the_radios_with_two_at_its_place_or_without_its_model() {
    let mut bench = bench_at_radio();
    let mut two = pc();
    two[0] = at_radio(two[0].clone());
    assert_taken(&bench.list(two));
    let v = bench.values();
    assert!(
        v.audio_endpoints
            .iter()
            .filter(|e| e.direction == AudioDirection::Input)
            .all(|e| e.radio_model.is_none()),
        "two inputs at the place: none"
    );
    assert!(
        v.audio_endpoints[3].radio_model.is_some(),
        "each direction by itself"
    );

    bench.shack(ShackAttribute::RadioPlace, |s| {
        s.radio_place = Some(RadioPlace {
            model: None,
            ..radio_place()
        })
    });
    assert!(bench
        .values()
        .audio_endpoints
        .iter()
        .all(|e| e.radio_model.is_none()));
}

// Factor: radioMatch=one, by the USB parent
// Proves: TC-044-006-E
#[test]
fn usb_parent_marks_the_radios_without_regard_to_case_but_never_a_root_hub() {
    let place = |usb: &str| RadioPlace {
        container: None,
        usb_parent: Some(usb.into()),
        model: Some(MODEL.into()),
    };
    let with_parent = |usb: &str| {
        let mut e = input("in-r", "Line In");
        e.container_id = None;
        e.usb_parent = Some(usb.into());
        vec![input("in-1", "Mic"), e]
    };
    let rows = [
        (
            "USB\\VID_08BB&PID_2901\\5&1A2B",
            "usb\\vid_08bb&pid_2901\\5&1a2b",
            true,
        ),
        ("USB\\ROOT_HUB30\\4&1", "USB\\ROOT_HUB30\\4&1", false),
        ("USB\\Root_Hub\\4&1", "usb\\root_hub\\4&1", false),
        ("USB\\VID_1", "USB\\VID_2", false),
    ];
    for (radio, endpoint, marked) in rows {
        let mut bench = Bench::new();
        bench.shack(ShackAttribute::RadioPlace, |s| {
            s.radio_place = Some(place(radio))
        });
        assert_taken(&bench.list(with_parent(endpoint)));
        let r = bench.values().audio_endpoints[1].radio_model.clone();
        assert_eq!(r.is_some(), marked, "{radio} / {endpoint}");
    }
    // Containers both present and equal mark it; one absent does not.
    let mut bench = Bench::new();
    bench.shack(ShackAttribute::RadioPlace, |s| {
        s.radio_place = Some(RadioPlace {
            container: Some("{c}".into()),
            usb_parent: None,
            model: Some(MODEL.into()),
        })
    });
    let mut e = input("in-r", "Line In");
    e.container_id = None;
    e.usb_parent = None;
    assert_taken(&bench.list(vec![e]));
    assert!(bench.values().audio_endpoints[0].radio_model.is_none());
}

fn storage_naming(names: Vec<NamedAudioEndpoint>) -> Rc<RefCell<StorageState>> {
    let storage = storage_with_shack(|k| k.input_audio_endpoint = Some("gone".into()));
    if !names.is_empty() {
        storage
            .borrow_mut()
            .put(None, KeptPart::AudioLastNames(names));
    }
    storage
}

// Factor: named=absentNamed
// Proves: TC-044-006-P
#[test]
fn named_endpoint_not_present_stands_last_with_its_last_known_name() {
    let storage = storage_naming(vec![named(AudioDirection::Input, "gone", "Old Mic")]);
    let setup = Setup {
        start_endpoints: Some(pc()),
        ..Setup::default()
    };
    let v = Bench::start(setup, storage).values();
    assert_eq!(v.audio_endpoints.len(), 5);
    assert_eq!(
        v.audio_endpoints.last(),
        Some(&AudioEndpointEntry {
            id: "gone".into(),
            name: Some("Old Mic".into()),
            label: "Old Mic · not present".into(),
            direction: AudioDirection::Input,
            present: false,
            radio_model: None,
        })
    );
    assert_eq!(
        v.input_audio_endpoint.as_deref(),
        Some("gone"),
        "an id not present is taken"
    );
}

// Factor: named=absentUnnamed
// Proves: TC-044-006-E
#[test]
fn named_endpoint_never_seen_is_an_unknown_device() {
    let setup = Setup {
        start_endpoints: Some(pc()),
        ..Setup::default()
    };
    let v = Bench::start(setup, storage_naming(vec![])).values();
    let last = v.audio_endpoints.last().unwrap();
    assert_eq!(
        (
            last.id.as_str(),
            last.name.clone(),
            last.label.as_str(),
            last.present
        ),
        ("gone", None, "Unknown device · not present", false)
    );
}

// Factor: keepAt=whileKeeping
// Proves: TC-044-006-E
#[test]
fn renewal_while_a_keeping_is_open_is_kept_once_it_ends_with_the_newest_names() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    let kept = names_kept(&bench).len();
    let mut named_a = pc();
    named_a[0].friendly_name = "Mic A".into();
    let mut named_b = pc();
    named_b[0].friendly_name = "Mic B".into();

    bench.send(op(), list_request());
    let read = bench.last_read();
    bench
        .settings
        .audio_endpoints_reading(AudioEndpointsReading {
            read,
            endpoints: named_a,
            failed: false,
        });
    assert_eq!(
        names_kept(&bench).len(),
        kept + 1,
        "the first keeping begun"
    );
    assert!(bench.settings.saving(), "saving while a keeping is open");

    bench.send(op(), list_request());
    let read = bench.last_read();
    bench
        .settings
        .audio_endpoints_reading(AudioEndpointsReading {
            read,
            endpoints: named_b,
            failed: false,
        });
    assert_eq!(
        names_kept(&bench).len(),
        kept + 1,
        "one keeping open at a time"
    );

    bench.finish_one_keeping();
    assert_eq!(
        names_kept(&bench).last(),
        Some(&vec![named(AudioDirection::Input, "in-1", "Mic B")]),
        "kept once that one ends, with the names as they are then"
    );
    bench.finish_keepings();
    assert!(!bench.settings.saving());
}

/// "Mic A" kept as the name of in-1; then a list with "Mic B", whose keeping stays open, and a
/// list with "Mic A" again. Also the count of the keepings of the names begun so far.
fn kept_name_back_while_a_keeping_is_open() -> (Bench, usize) {
    let with_name = |name: &str| {
        let mut endpoints = pc();
        endpoints[0].friendly_name = name.into();
        endpoints
    };
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_taken(&bench.list(with_name("Mic A")));
    assert_eq!(
        names_kept(&bench).last(),
        Some(&vec![named(AudioDirection::Input, "in-1", "Mic A")]),
        "Mic A is the kept name"
    );
    let kept = names_kept(&bench).len();
    for name in ["Mic B", "Mic A"] {
        let answers = bench.answer_count();
        bench.send(op(), list_request());
        let read = bench.last_read();
        bench
            .settings
            .audio_endpoints_reading(AudioEndpointsReading {
                read,
                endpoints: with_name(name),
                failed: false,
            });
        assert_taken(&bench.answer_since(answers, op(), &list_request()));
        assert_eq!(bench.pending_keepings(), 1, "the keeping of Mic B open");
    }
    (bench, kept + 1)
}

/// The label of in-1 at the next start, which does not find it present.
fn label_at_the_next_start(bench: &Bench) -> Option<String> {
    let v = bench.restart_with(Some(vec![])).values();
    v.audio_endpoints.last().map(|e| e.label.clone())
}

// Factor: keepAt=whileKeeping
// Proves: TC-044-006-E
#[test]
fn kept_name_that_comes_back_while_another_is_being_kept_is_kept_again() {
    let (mut bench, begun) = kept_name_back_while_a_keeping_is_open();
    bench.finish_one_keeping();
    assert_eq!(
        names_kept(&bench)[begun..],
        [vec![named(AudioDirection::Input, "in-1", "Mic A")]],
        "Mic B is kept now, so the name as it is then is kept anew"
    );
    assert!(bench.settings.saving(), "saving while that keeping is open");
    bench.finish_keepings();
    assert!(!bench.settings.saving());
    assert_eq!(
        label_at_the_next_start(&bench).as_deref(),
        Some("Mic A · not present")
    );
}

// Factor: keepAt=whileKeeping, the open keeping fails
// Proves: TC-044-006-E
#[test]
fn kept_name_that_comes_back_while_a_keeping_fails_is_still_kept_and_not_kept_again() {
    let (mut bench, begun) = kept_name_back_while_a_keeping_is_open();
    bench.fail_keepings();
    bench.finish_one_keeping();
    assert_eq!(
        names_kept(&bench).len(),
        begun,
        "Mic A is still the kept name: nothing to keep"
    );
    assert!(!bench.settings.saving());
    bench.keep_keepings();
    assert_eq!(
        label_at_the_next_start(&bench).as_deref(),
        Some("Mic A · not present")
    );
}

// Proves: TC-044-006-E
#[test]
fn names_keeping_and_a_requests_keeping_are_open_together_and_neither_undoes_the_other() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    let mut renamed = pc();
    renamed[0].friendly_name = "Mic A".into();
    bench.send(op(), list_request());
    let read = bench.last_read();
    bench
        .settings
        .audio_endpoints_reading(AudioEndpointsReading {
            read,
            endpoints: renamed,
            failed: false,
        });
    assert_eq!(bench.pending_keepings(), 1, "the names' keeping open");

    let request = save(
        Some(bench.values().revision),
        vec![SettingChange::Callsign("HB9BLA".into())],
    );
    let answers = bench.answer_count();
    bench.send(op(), request.clone());
    assert_eq!(
        bench.pending_keepings(),
        2,
        "the request's keeping begun while the names' is open"
    );
    bench.finish_one_keeping();
    assert!(
        bench.settings.saving(),
        "saving while the request's is open"
    );
    bench.finish_keepings();
    assert!(!bench.settings.saving());
    assert_taken(&bench.answer_since(answers, op(), &request));

    let v = bench.restart_with(Some(vec![])).values();
    assert_eq!(v.callsign, "HB9BLA", "the names' keeping undid no change");
    assert_eq!(
        v.audio_endpoints.last().map(|e| e.label.clone()),
        Some("Mic A · not present".to_string()),
        "the request's keeping undid no name"
    );
    assert!(v.unusable_saved.is_empty());
}

// Proves: TC-044-006-N
#[test]
fn kept_names_that_cannot_be_used_count_as_none_and_are_not_named() {
    let storage = storage_with_shack(|k| k.input_audio_endpoint = Some("in-1".into()));
    storage
        .borrow_mut()
        .put_read(None, KeptPartKind::AudioLastNames, KeptRead::Unreadable);
    let v = Bench::start(Setup::default(), storage).values();
    assert!(v.unusable_saved.is_empty(), "{:?}", v.unusable_saved);
    assert_eq!(
        v.audio_endpoints
            .last()
            .map(|e| (e.label.clone(), e.name.clone())),
        Some(("Unknown device · not present".to_string(), None))
    );
}

// Proves: TC-044-006-N
#[test]
fn keeping_that_fails_is_not_reported_and_the_next_renewal_keeps_again() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    let kept = names_kept(&bench).len();
    bench.fail_keepings();
    let answers = bench.answer_count();
    assert_taken(&bench.list(pc()));
    assert_eq!(bench.answer_count(), answers + 1, "only the list's answer");
    assert_eq!(names_kept(&bench).len(), kept + 1);
    bench.keep_keepings();
    assert_taken(&bench.list(pc()));
    assert_eq!(names_kept(&bench).len(), kept + 2, "kept again");
    let next = bench.restart_with(Some(vec![]));
    let last = next.values().audio_endpoints.last().cloned().unwrap();
    assert_eq!(last.label, "Microphone (Realtek Audio) · not present");
}

// Proves: TC-044-006-N
#[test]
fn failed_list_renews_no_name() {
    let mut bench = Bench::new();
    assert_taken(&bench.save(vec![SettingChange::InputAudioEndpoint(Some("in-1".into()))]));
    assert_taken(&bench.list(pc()));
    let kept = names_kept(&bench).len();
    bench.send(op(), list_request());
    let read = bench.last_read();
    bench.reading(read, vec![], true);
    assert_eq!(names_kept(&bench).len(), kept);
    let mut too_long = pc();
    too_long[0].friendly_name = "x".repeat(audio_endpoint_naming::MAX_TEXT_BYTES + 1);
    assert_taken(&bench.list(too_long));
    assert_eq!(names_kept(&bench).len(), kept);
}

// Proves: TC-044-006-N
#[test]
fn entry_with_an_empty_or_too_long_id_or_name_fails_the_list() {
    let max = audio_endpoint_naming::MAX_TEXT_BYTES;
    let rows: Vec<(String, String)> = vec![
        (String::new(), "Mic".into()),
        ("x".repeat(max + 1), "Mic".into()),
        ("in-1".into(), String::new()),
        ("in-1".into(), "   ".into()),
        ("in-1".into(), "x".repeat(max + 1)),
        ("in-1".into(), format!("{}x", "é".repeat(max / 2))),
    ];
    for (id, name) in rows {
        let mut bench = Bench::new();
        assert_taken(&bench.list(vec![input("ok", "Fine"), input(&id, &name)]));
        let v = bench.values();
        assert_eq!(
            v.audio_endpoint_failure,
            Some(AudioEndpointFailure::AudioEndpointLimit),
            "{id:?} {name:?}"
        );
        assert!(v.audio_endpoints.is_empty());
    }
}

// Proves: TC-044-006-E
#[test]
fn id_and_name_of_exactly_the_limit_are_listed() {
    let max = audio_endpoint_naming::MAX_TEXT_BYTES;
    let mut bench = Bench::new();
    let id = "i".repeat(max);
    let name = "é".repeat(max / 2);
    assert_taken(&bench.list(vec![input(&id, &name)]));
    let v = bench.values();
    assert_eq!(v.audio_endpoint_failure, None);
    assert_eq!(v.audio_endpoints[0].name.as_deref(), Some(name.as_str()));
}

//! TC-010-059 'Each problem told once, errors first, also in a detached window' (CL-037-02), on the
//! page.

use crate::prelude::fit::{texts_of, Window};
use crate::prelude::*;
use crate::tc_010_021_frame::place_a;
use wsjt_rust_radiocontroller::{HaltCause, LevelWarning, RadioNotReady};
use wsjt_rust_shacklog::{UDPCondition, UDPTargetCondition};
use wsjt_rust_shacktime::ShackTimeCondition;
use wsjt_rust_transmit::{TransmissionRefusal, TransmitterRefusal};
use wsjt_rust_ui::TransmitCondition;

const RECEIVER: (&str, &str) = (
    "receiver_not_ready",
    "Receiver not ready · waiting for the radio",
);
const NO_LINK_TO_RADIO: (&str, &str) =
    ("radio_not_ready", "Radio not ready · no link to the radio");

/// A problem the operator sees: the name of its entry, its severity and its text.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub name: String,
    pub severity: String,
    pub text: String,
}

/// The problems seen in the document of this window: those in the field of OwnStation A, and those
/// anywhere else.
pub fn problems_seen(page: &mut Page, window: Window) -> (Vec<Problem>, Vec<Problem>) {
    let mut read = |is_in_field: bool| {
        let texts = texts_of(window.run(
            page,
            &format!(
                "const field = doc.querySelector({}); \
                 return [...doc.querySelectorAll('[data-entry]')].filter(shows) \
                   .filter((e) => (field !== null && field.contains(e)) === {is_in_field}) \
                   .flatMap((e) => [e.dataset.entry, e.dataset.severity ?? '', e.innerText.trim()]);",
                quoted(&a(".problems"))
            ),
        ));
        texts
            .chunks(3)
            .map(|one| Problem {
                name: one[0].clone(),
                severity: one[1].clone(),
                text: one[2].clone(),
            })
            .collect::<Vec<_>>()
    };
    (read(true), read(false))
}

/// The field of OwnStation A tells these problems, each once and nothing else, by the names of
/// their entries and what their texts say, errors before warnings and right of the special
/// activity. No other place of the window tells one.
#[track_caller]
fn assert_told(page: &mut Page, window: Window, when: &str, expected: &[(&str, &str)]) {
    page.settle();
    let (field, elsewhere) = problems_seen(page, window);
    assert!(
        elsewhere.is_empty(),
        "{window:?}, {when}: a problem beside the one field: {elsewhere:?}"
    );
    let mut left = field.clone();
    for (name, says) in expected {
        let at = left
            .iter()
            .position(|one| one.name == *name && one.text.contains(says));
        let at = at.unwrap_or_else(|| {
            panic!("{window:?}, {when}: the operator is not told {name} '{says}': {field:?}")
        });
        left.remove(at);
    }
    assert!(
        left.is_empty(),
        "{window:?}, {when}: told twice, or though it is no problem now: {left:?}"
    );
    let severities: Vec<&str> = field.iter().map(|one| one.severity.as_str()).collect();
    let mut sorted = severities.clone();
    sorted.sort_unstable();
    assert_eq!(
        severities, sorted,
        "{window:?}, {when}: errors before warnings"
    );
    assert!(severities.iter().all(|one| ["error", "warn"].contains(one)));
    if expected.is_empty() {
        let text = window.run(
            page,
            &format!(
                "return doc.querySelector({}).textContent.trim();",
                quoted(&a(".problems"))
            ),
        );
        assert_eq!(text, string(""), "{window:?}, {when}: the field is empty");
        return;
    }
    let is_right = window.run(
        page,
        &format!(
            "const activity = box(doc.querySelector({})); const field = box(doc.querySelector({})); \
             return field.left >= activity.right - near && field.top < activity.bottom && field.bottom > activity.top;",
            quoted(&a("select[data-act=\"set_special_activity\"]")),
            quoted(&a(".problems"))
        ),
    );
    assert_eq!(
        is_right,
        Json::Bool(true),
        "{window:?}, {when}: the field stands right of the special activity"
    );
}

/// How often the operator reads this text in the window.
fn times_read(page: &mut Page, window: Window, text: &str) -> usize {
    let count = window.run(
        page,
        &format!(
            "return doc.body.innerText.split({}).length - 1;",
            quoted(text)
        ),
    );
    number(&count) as usize
}

/// The reason of a halt stands once in the whole window, in the field.
#[track_caller]
fn assert_halt_told(page: &mut Page, window: Window, when: &str, reason: &str) {
    assert_told(page, window, when, &[("emergency_halt", reason)]);
    assert_eq!(
        times_read(page, window, reason),
        1,
        "{window:?}, {when}: '{reason}' stands once"
    );
}

fn halted_by(cause: HaltCause) -> Vec<StationValue> {
    vec![
        StationValue::TransmitCondition(TransmitCondition::Halted),
        StationValue::EmergencyHaltCause(Some(cause)),
    ]
}

fn halt_gone() -> Vec<StationValue> {
    vec![
        StationValue::TransmitCondition(TransmitCondition::On),
        StationValue::EmergencyHaltCause(None),
    ]
}

/// The course in one window: the radio off while the OwnStation transmits and on again, the clock,
/// the halts, a fault of the slice, the refusals, a LevelFinding that ended, the lost link, all
/// clear.
fn assert_course(window: Window) {
    let mut page = window.open();
    assert_told(&mut page, window, "at first", &[]);

    // The radio is switched off while the OwnStation transmits: its slice stays live.
    page.own_station(A, vec![StationValue::OnAir(true)]);
    page.shack(vec![ShackValue::RadioNotReady(vec![
        RadioNotReady::LinkMissing,
    ])]);
    page.own_station(
        A,
        vec![
            StationValue::OnAir(false),
            StationValue::SliceLive(true),
            StationValue::TransmitterRefusal(Some(TransmitterRefusal::RadioNotReady)),
            StationValue::Refusal(Some(TransmissionRefusal::NotApproved)),
        ],
    );
    let radio_off = [RECEIVER, NO_LINK_TO_RADIO];
    assert_told(&mut page, window, "the radio off, slice live", &radio_off);
    page.own_station(A, vec![StationValue::SliceLive(false)]);
    assert_told(&mut page, window, "the radio off, no slice", &radio_off);
    page.own_station(A, vec![StationValue::SliceLive(true)]);
    page.shack(vec![ShackValue::RadioNotReady(Vec::new())]);
    assert_told(
        &mut page,
        window,
        "the radio on again, both refusals still given",
        &[],
    );

    // The clock, with a warning of the OwnStation, which comes first where nothing is put in order.
    let log = ("external_log_failed", "192.168.1.10");
    let clock = ("shack_time_off", "not synchronized");
    page.shack(vec![ShackValue::TimeCondition(
        ShackTimeCondition::Unsynchronized,
    )]);
    page.own_station(
        A,
        vec![
            StationValue::SliceLive(false),
            StationValue::TransmitterRefusal(None),
            StationValue::Refusal(Some(TransmissionRefusal::ShackTimeNotSynchronized)),
            StationValue::UdpConditions(vec![UDPTargetCondition {
                address: "192.168.1.10".into(),
                port: 2237,
                condition: UDPCondition::SendFailed,
            }]),
        ],
    );
    assert_told(
        &mut page,
        window,
        "the clock wrong and no receiver",
        &[RECEIVER, clock, log],
    );
    page.shack(vec![ShackValue::TimeCondition(
        ShackTimeCondition::Synchronized,
    )]);
    assert_told(
        &mut page,
        window,
        "the clock right, its refusal still given",
        &[RECEIVER, log],
    );
    page.own_station(
        A,
        vec![
            StationValue::SliceLive(true),
            StationValue::Refusal(None),
            StationValue::UdpConditions(Vec::new()),
        ],
    );
    assert_told(&mut page, window, "receiver and log back", &[]);

    // The emergency halts, each with its exact cause.
    let asked = in_words(&mut page, "emergency_halt_cause", "operator_asked");
    page.own_station(A, halted_by(HaltCause::OperatorAsked));
    assert_halt_told(&mut page, window, "halted by the operator", &asked);
    let general = in_words(&mut page, "emergency_halt_cause", "radio_error");
    for (reason, literal) in [
        (RadioNotReady::LinkError, "link_error"),
        (RadioNotReady::KeyNotConfirmed, "key_not_confirmed"),
    ] {
        let exact = in_words(&mut page, "radio_not_ready", literal);
        page.shack(vec![ShackValue::RadioNotReady(vec![reason])]);
        page.own_station(A, halted_by(HaltCause::RadioError));
        assert_halt_told(&mut page, window, literal, &exact);
        if exact != general {
            assert_eq!(
                times_read(&mut page, window, &general),
                0,
                "{window:?}, {literal}: the exact reason stands in place of the general one"
            );
        }
    }
    page.shack(vec![
        ShackValue::RadioNotReady(Vec::new()),
        ShackValue::Warnings(vec![LevelWarning::SwrFault]),
    ]);
    page.own_station(A, halted_by(HaltCause::SwrFault));
    page.own_station(
        A,
        vec![StationValue::TransmitterRefusal(Some(
            TransmitterRefusal::SwrFaultLasts,
        ))],
    );
    assert_halt_told(&mut page, window, "halted by an SWR fault", "SWR fault");
    page.shack(vec![ShackValue::Warnings(Vec::new())]);
    page.own_station(A, halt_gone());
    assert_told(
        &mut page,
        window,
        "the SWR fault gone, its refusal still given",
        &[],
    );
    page.own_station(A, vec![StationValue::TransmitterRefusal(None)]);

    // A setting of the OwnStation's slice cannot be set back: the fault outlasts the halt.
    let Json::String(slice) = page.words("SLICE_NOT_SET_BACK") else {
        panic!("words.mjs has SLICE_NOT_SET_BACK");
    };
    page.own_station(A, vec![StationValue::ValueNotSetBack(true)]);
    page.own_station(A, halted_by(HaltCause::RadioDiffers));
    assert_halt_told(&mut page, window, "halted by the slice", &slice);
    page.own_station(A, halt_gone());
    assert_told(
        &mut page,
        window,
        "the halt gone, the fault of the slice not",
        &[("slice_value_not_set_back", &slice)],
    );
    page.own_station(A, vec![StationValue::ValueNotSetBack(false)]);
    assert_told(&mut page, window, "the slice set back", &[]);

    // The refusals of transmit and of the transmitter twin, until transmit clears each.
    let pack = in_words(&mut page, "refusal", "pack_refused");
    let other = in_words(&mut page, "transmitter_refusal", "other_station_transmits");
    page.own_station(
        A,
        vec![
            StationValue::Refusal(Some(TransmissionRefusal::PackRefused)),
            StationValue::TransmitterRefusal(Some(TransmitterRefusal::OtherStationTransmits)),
        ],
    );
    assert_told(
        &mut page,
        window,
        "two refusals",
        &[("tx_refused", &pack), ("tx_refused", &other)],
    );
    page.own_station(A, vec![StationValue::Refusal(None)]);
    assert_told(
        &mut page,
        window,
        "transmit has cleared its own",
        &[("tx_refused", &other)],
    );
    page.own_station(
        A,
        vec![StationValue::TransmitterRefusal(Some(
            TransmitterRefusal::FindingEnded,
        ))],
    );
    assert_told(&mut page, window, "a level finding has ended", &[]);

    // The connection to the program is lost while the receiver is missing, and comes back.
    page.own_station(A, vec![StationValue::SliceLive(false)]);
    assert_told(&mut page, window, "no receiver", &[RECEIVER]);
    page.eval("__wsjtRust.lose()");
    assert_told(
        &mut page,
        window,
        "the connection lost",
        &[("link_lost", "No link to the server")],
    );
    page.new_socket();
    page.eval("__wsjtRust.open()");
    let places = if window == Window::Detached {
        vec![place_a(true, Some("left=0,top=0,width=800,height=600"))]
    } else {
        Vec::new()
    };
    let shack = with_shack(shack_base(), ShackValue::StationUIPlaces(places));
    page.give_opening(&Opening::new(shack, station_base(A)));
    assert_told(&mut page, window, "connected again, all clear", &[]);
}

// The operator must learn from one field why his OwnStation does not work or send, and be told of
// no fault that is gone, or he looks for it in the wrong place.
// Proves: TC-010-059
#[test]
fn each_problem_stands_once_in_the_one_field_while_it_lasts_in_the_tab_and_in_a_detached_window() {
    for window in [Window::Wide, Window::Detached] {
        assert_course(window);
    }
}

//! TC-000-024 'The radio moved to another USB socket': its course, on the assembled program with
//! TestFakes at the OutsideThings and the test's clock. What holds in every course,
//! `common::course` checks at each step.

use wsjt_rust_radiocontroller::{HamlibExchange, RadioNotReady};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_ui::{ShackValue, ShackValueName};

use crate::common::course::Course;
use crate::common::program::{
    first_settings, kept_settings, put_settings, Happened, RadioInSocket, RadioSetup, Start,
    TestProgram, COM4, INPUT, OUTPUT, PERIOD_MS,
};
use crate::common::TestFolder;

const CQ: &str = "CQ K1ABC FN42";
/// The serial port of another device, which stands before the radio's in the list.
const OTHER_PORT: &str = "COM3";
const NEW_PORT: &str = "COM9";

/// What Windows gives the radio in the other socket.
fn other_socket() -> RadioInSocket {
    RadioInSocket {
        port: NEW_PORT.into(),
        input: "{new-input}".into(),
        output: "{new-output}".into(),
        container: "{new-container}".into(),
        usb_parent: "{new-parent}".into(),
    }
}

/// The serial ports asked from this place of the record on, in order.
fn asked(program: &TestProgram, from: usize) -> Vec<String> {
    let happened = program.record.all().into_iter().skip(from);
    let ports = happened.filter_map(|h| match h {
        Happened::Exchange(HamlibExchange::Open { serial_port, .. }) => Some(serial_port),
        _ => None,
    });
    ports.collect()
}

/// The Settings page shows both sound devices as chosen and as there.
fn shows_chosen(program: &TestProgram, input: &str, output: &str) -> bool {
    let shown_input = program.shack_value(ShackValueName::InputAudioEndpoint);
    let shown_output = program.shack_value(ShackValueName::OutputAudioEndpoint);
    let there = match program.shack_value(ShackValueName::AudioEndpoints) {
        Some(ShackValue::AudioEndpoints(list)) => list,
        _ => return false,
    };
    let is_there = |id: &str| there.iter().any(|e| e.id == id && e.present);
    shown_input == Some(ShackValue::InputAudioEndpoint(Some(input.into())))
        && shown_output == Some(ShackValue::OutputAudioEndpoint(Some(output.into())))
        && is_there(input)
        && is_there(output)
}

/// The OwnStation receives, may transmit, and has these sound devices chosen on the page.
#[track_caller]
fn in_operation_with(course: &Course, input: &str, output: &str) {
    course.run_until(
        "the OwnStation with the radio's sound",
        2 * PERIOD_MS,
        |p| {
            shows_chosen(p, input, output)
                && p.slice_live(A)
                && p.receive_ready(A)
                && p.radio_not_ready().is_empty()
        },
    );
}

/// The operator plugs the radio in, into any socket, and operates: else the OwnStation neither
/// hears nor transmits until he finds the right one of several sound devices with nearly the same
/// name.
// Proves: TC-000-024
#[test]
fn the_radio_in_another_socket_is_found_with_its_port_and_sound_and_a_restart_keeps_them() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    start.usb.other_port_comes(OTHER_PORT);
    let mut first = first_settings("127.0.0.1:8080".into());
    first.input_audio_endpoint = None;
    first.output_audio_endpoint = None;
    put_settings(&start.data_directory, first);

    // The first start, with no sound device chosen.
    let mut course = Course::start(&start, OperatingMode::Ft8);
    in_operation_with(&course, INPUT, OUTPUT);
    let place = course.program.settings_kept().cat_place;
    assert_eq!(place.expect("the port kept").serial_port, COM4);
    course.hears("CQ W9XYZ EN37");

    let unplugged = course.program.record.len();
    start.usb.radio_goes();
    course.run_until("the link missing on the page", PERIOD_MS, |p| {
        p.radio_not_ready().contains(&RadioNotReady::LinkMissing)
    });
    course.run_until("the search at the other port", 4 * PERIOD_MS, |p| {
        let asked = asked(p, unplugged);
        asked.iter().filter(|port| *port == OTHER_PORT).count() == 2
    });

    let socket = other_socket();
    let plugged_in = course.program.record.len();
    start.usb.radio_comes(socket.clone());
    in_operation_with(&course, &socket.input, &socket.output);
    assert_eq!(
        asked(&course.program, plugged_in),
        [NEW_PORT],
        "the new port is asked next and no other"
    );
    course.hears("CQ N5KO EM12");
    course.starts_cq();
    course.sends(CQ);
    course.halts_qso();
    course.closes();

    let kept = kept_settings(&start.data_directory).expect("the settings kept");
    assert_eq!(kept.cat_place.expect("the port kept").serial_port, NEW_PORT);
    let again = course.program.started_again(&start);
    let course = Course::of(again, OperatingMode::Ft8);
    in_operation_with(&course, &socket.input, &socket.output);
    let first_asked = asked(&course.program, 0);
    assert_eq!(
        first_asked.first().map(String::as_str),
        Some(NEW_PORT),
        "the kept port is asked first after a restart: {first_asked:?}"
    );
    course.hears("CQ W9XYZ EN37");
    course.ends();
}

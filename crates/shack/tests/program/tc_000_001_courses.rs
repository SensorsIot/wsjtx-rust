//! TC-000-001 'A QSO carried on and logged': its courses, on the assembled program with TestFakes at
//! the OutsideThings and the test's clock. What holds in every course, `common::course` checks at
//! each step.

use wsjt_rust_radiocontroller::split_rule;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode, SplitOperation, UDPMessage, UDPTarget};

use crate::common::adif::{adif_mode, adif_records, field};
use crate::common::course::{Course, OTHER_SNR_DB};
use crate::common::external_log::{self, Given};
use crate::common::program::{
    first_settings, put_settings, taken, RadioSetup, Start, DIAL_20M_FT4, OTHER, STEP_MS,
};
use crate::common::signal::signal;
use crate::common::TestFolder;

/// The port of the external log.
const EXTERNAL_LOG: u16 = 2237;

// The operator's DoubleClick must put one contact in each log without a duplicate.
// Proves: TC-000-001
#[test]
fn a_station_calling_cq_is_worked_by_a_double_click_and_each_log_gets_the_qso_once() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.udp_targets = vec![UDPTarget {
        address: "127.0.0.1".into(),
        port: EXTERNAL_LOG.into(),
        enabled: true,
        messages: vec![UDPMessage::QsoLogged, UDPMessage::LoggedAdif],
        multicast_ttl: 1,
        multicast_interface: None,
    }];
    put_settings(&start.data_directory, settings);
    let mut course = Course::start(&start, OperatingMode::Ft4);

    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    assert_eq!(course.program.other_callsign(A).as_deref(), Some(OTHER));
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("CQ W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC R{report}"));
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
    course.sends("W9XYZ K1ABC 73");
    course.sends_nothing(1);

    let offset = course.program.sent_items(A)[0].frequency_hz;
    let frequency = format!("{:.6}", (DIAL_20M_FT4 + offset) / 1e6);
    let records = course.records();
    let record = &records[0];
    assert_eq!(adif_mode(record).as_deref(), Some("FT4"));
    for (name, value) in [
        ("gridsquare", "EN37"),
        ("rst_sent", &report),
        ("rst_rcvd", "-10"),
        ("freq", &frequency),
    ] {
        assert_eq!(field(record, name), Some(value), "{name} of {record:?}");
    }

    let given = course.program.udp.sent_to(EXTERNAL_LOG);
    let given: Vec<Given> = given.iter().map(|d| external_log::read(d)).collect();
    let [Given::QsoLogged { id, dx_call }, Given::LoggedAdif { id: adif_id, text }] = &given[..]
    else {
        panic!("QSO Logged and then Logged ADIF, once each: {given:?}");
    };
    assert_eq!(dx_call, OTHER);
    assert!(
        id.ends_with(" - A") && adif_id == id,
        "of OwnStation A: {id}"
    );
    let adif = adif_records(text);
    assert_eq!(adif.len(), 1, "one record: {text}");
    assert_eq!(field(&adif[0], "call"), Some(OTHER));
    course.ends();
}

/// The Tx offset of the CQ, outside the range in which the audio is played.
const OFFSET_HZ: f64 = 700.0;

/// The last transmission went out at OFFSET_HZ over the dial shown, its audio in the split's range,
/// and the radio is on that dial again.
#[track_caller]
fn dial_moved_and_set_back(course: &Course) {
    let program = &course.program;
    let (keying, tone) = (program.cat.keyings().pop(), program.audio.tones().pop());
    let (keying, tone) = (keying.expect("keyed"), tone.expect("a tone"));
    let low = split_rule::TONE_LOW_HZ as f64;
    let range = low..low + split_rule::SHIFT_STEP_HZ as f64;
    assert!(range.contains(&tone.hz()), "played at {} Hz", tone.hz());
    // The mean of a signal lies above its lowest tone by less than its width.
    let above = keying.dial_hz + tone.hz() - (DIAL_20M_FT4 + OFFSET_HZ);
    assert!((0.0..84.0).contains(&above), "{keying:?}, {tone:?}");
    assert_ne!(keying.dial_hz, DIAL_20M_FT4, "the dial moved");
    course.run_until("the dial set back", 5 * STEP_MS, |p| {
        p.cat.get(|c| c.dial_hz) == DIAL_20M_FT4
    });
    assert_eq!(program.dial_shown(A), Some(DIAL_20M_FT4));
}

// A split CQ must end at the OtherStation that answers it, who is worked without a DoubleClick, and
// return the dial to the listening frequency.
// Proves: TC-000-001
#[test]
fn a_cq_with_split_goes_on_until_the_answer_is_double_clicked_and_the_dial_is_set_back() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.split = SplitOperation::FakeIt;
    put_settings(&start.data_directory, settings);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    let answer = course.program.set_tx_offset(A, OFFSET_HZ);
    assert!(taken(&answer), "the Tx offset: {answer:?}");

    course.starts_cq();
    course.sends("CQ K1ABC FN42");
    dial_moved_and_set_back(&course);
    course.sends("CQ K1ABC FN42");
    dial_moved_and_set_back(&course);
    course.hears("K1ABC W9XYZ EN37");
    let report = course.report_for("K1ABC W9XYZ EN37");
    course.sends(&format!("W9XYZ K1ABC {report}"));
    dial_moved_and_set_back(&course);
    course.hears("K1ABC W9XYZ R-10");
    course.logs(OTHER);
    course.sends("W9XYZ K1ABC RR73");
    dial_moved_and_set_back(&course);
    course.ends();
}

// A halt on the air must stop the signal and all sending after it. He may have copied our report all
// the same: his RR73 then says that the QSO was made, and it must not be missing in the log.
// Proves: TC-000-001
#[test]
fn an_emergency_halt_in_a_transmission_ends_all_sending_at_once_and_his_rr73_still_logs_the_qso() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.hears("CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.hears("K1ABC W9XYZ -10");
    let report = course.report_for("CQ W9XYZ EN37");
    course.begins(&format!("W9XYZ K1ABC R{report}"));
    course.run(2000);
    course.emergency_halt();
    course.logs(OTHER);
    course.hears("K1ABC W9XYZ RR73");
    course.sends_nothing(1);
    course.ends();
}

/// Where the DXpedition transmits.
const FOX_HZ: f64 = 600.0;

/// A Hound answers a DXpedition on the DXpedition's own frequency, also with Auto on and after it has
/// worked another OtherStation: elsewhere it does not hear the answer, and the QSO is lost.
// Proves: TC-000-001
#[test]
fn a_dxpedition_is_worked_by_the_hounds_rules_and_logged_once() {
    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat);
    let mut course = Course::start(&start, OperatingMode::Ft8);
    // Below the Hound's range, so that its own rule has to move it ('CL-024-04').
    let answer = course.program.set_tx_offset(A, 900.0);
    assert!(taken(&answer), "the Tx offset: {answer:?}");
    let answer = course
        .program
        .set_special_activity(A, Activity::Hound, None);
    assert!(taken(&answer), "the special activity: {answer:?}");
    course.run_until("the Hound", 10 * STEP_MS, |p| {
        p.activity_in_force(A) == Some(Activity::Hound)
    });
    let fox_sends = |course: &Course, content: &str| {
        course.hears_all(&[signal(content, FOX_HZ).snr(OTHER_SNR_DB)]);
    };

    fox_sends(&course, "CQ W9XYZ EN37");
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");
    course.sets_auto(true);
    fox_sends(&course, "K1ABC W9XYZ -10");
    let report = course.report_for("K1ABC W9XYZ -10");
    let answer = format!("W9XYZ K1ABC R{report}");
    course.sends(&answer);
    // The Fox works another OtherStation for a period, so the Hound answers again.
    fox_sends(&course, "N5KO W9XYZ -07");
    course.sends(&answer);
    // The Fox's RR73 completes it, and the Hound sends no 73.
    course.logs(OTHER);
    fox_sends(&course, "K1ABC W9XYZ RR73");
    course.sends_nothing(1);

    let sent = course.program.sent_items(A);
    let call = sent[0].frequency_hz;
    assert!((1000.0..=2998.0).contains(&call), "called at {call} Hz");
    for (which, answer) in [("first", &sent[1]), ("second", &sent[2])] {
        let hz = answer.frequency_hz;
        assert!(
            (hz - FOX_HZ).abs() <= 5.0,
            "the {which} answer went out at {hz} Hz: the Fox at {FOX_HZ} Hz does not hear it, and \
             the QSO is lost"
        );
    }
    course.ends();
}

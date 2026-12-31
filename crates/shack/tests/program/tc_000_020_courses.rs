//! TC-000-020 'A log of two callsigns imported, and the shack's callsign changed': its course, on
//! the assembled program with TestFakes at the OutsideThings and the test's clock. What holds in
//! every course, `common::course` checks at each step. PSK Reporter's collector is a socket of the
//! test.

use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_ranking::WorkedBeforeResult::{self, NotWorked, WorkedThisBandAndOperatingMode};
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shacklog::{CallsignLogCount, LogImport};
use wsjt_rust_ui::{ActAnswer, AnswerItem, ShackAct};

use crate::common::adif::{adif_records, field};
use crate::common::course::{Course, Other};
use crate::common::ipfix::Collector;
use crate::common::program::{log_file_of, period_ms, RadioSetup, Start, CALLSIGN, NEW_CALLSIGN};
use crate::common::TestFolder;

const ONE: Other = Other::new("W9XYZ", "EN37", 700.0);
const TWO: Other = Other::new("N5KO", "EM12", 1200.0);

/// A QSO in this mode on 20 m, as another log program writes it.
pub fn qso(mode: OperatingMode, own: &str, call: &str, time_on: &str) -> String {
    let mode = match mode {
        OperatingMode::Ft8 => "<mode:3>FT8",
        OperatingMode::Ft4 => "<mode:4>MFSK<submode:3>FT4",
    };
    let fields = [
        ("station_callsign", own),
        ("call", call),
        ("band", "20m"),
        ("qso_date", "20261201"),
        ("time_on", time_on),
    ];
    let fields = fields.map(|(name, value)| format!("<{name}:{}>{value}", value.len()));
    fields.concat() + mode + "<eor>\n"
}

/// Imports the file; the QSOs added and those already present, of each callsign.
#[track_caller]
pub fn imported(course: &mut Course, file: &str) -> Vec<CallsignLogCount> {
    let import = ShackAct::LogImport(LogImport { file: file.into() });
    let answer = course.program.shack_act(import);
    course.log_changed();
    match answer {
        ActAnswer::Item(item) => match *item {
            AnswerItem::ImportResult(result) => result.callsign_log_counts,
            other => panic!("the import: {other:?}"),
        },
        other => panic!("the import: {other:?}"),
    }
}

pub fn count(callsign: &str, added: usize, present: usize) -> CallsignLogCount {
    CallsignLogCount {
        callsign: callsign.into(),
        added,
        present,
    }
}

/// The calls of the log of the callsign.
fn calls(course: &Course, callsign: &str) -> Vec<String> {
    let log = log_file_of(&course.program.data_directory, callsign);
    let records = adif_records(&std::fs::read_to_string(log).expect("the log"));
    let calls = records.iter().map(|r| field(r, "call").expect("a call"));
    calls.map(str::to_owned).collect()
}

/// Both call CQ, and the page shows whether each was worked before.
#[track_caller]
fn heard_as(course: &Course, one: WorkedBeforeResult, two: WorkedBeforeResult) {
    course.hears_all(&[ONE.cq(""), TWO.cq("")]);
    for (other, standing) in [(ONE, one), (TWO, two)] {
        let ranking = course.program.ranking_of(A, &other.cq("").text);
        let shown = ranking.expect("ranked").callsign_standing;
        assert_eq!(shown, Some(standing), "{other:?}");
    }
}

// The operator must see only the new callsign's contacts after importing a mixed log and switching callsigns.
// Proves: TC-000-020
#[test]
fn a_log_of_two_callsigns_goes_to_the_log_of_each_and_the_shack_works_with_that_of_its_own() {
    let folder = TestFolder::new();
    let collector = Collector::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    start.collector = Some(collector.address());
    let mut course = Course::start(&start, OperatingMode::Ft4);
    course.sets_reports(true);
    heard_as(&course, NotWorked, NotWorked);

    let file = [
        qso(OperatingMode::Ft4, CALLSIGN, ONE.callsign, "120000"),
        qso(OperatingMode::Ft4, NEW_CALLSIGN, TWO.callsign, "120100"),
        qso(OperatingMode::Ft4, CALLSIGN, "K6ABC", "120200"),
    ];
    let file = format!("<eoh>\n{}", file.concat());
    let added = [count(CALLSIGN, 2, 0), count(NEW_CALLSIGN, 1, 0)];
    assert_eq!(imported(&mut course, &file), added);
    let present = [count(CALLSIGN, 0, 2), count(NEW_CALLSIGN, 0, 1)];
    assert_eq!(imported(&mut course, &file), present);
    assert_eq!(calls(&course, CALLSIGN), [ONE.callsign, "K6ABC"]);
    assert_eq!(calls(&course, NEW_CALLSIGN), [TWO.callsign]);
    heard_as(&course, WorkedThisBandAndOperatingMode, NotWorked);

    course.changes_callsign(NEW_CALLSIGN);
    let before = collector.reported().len();
    heard_as(&course, NotWorked, WorkedThisBandAndOperatingMode);
    let cq = ONE.cq("").text;
    course.double_clicks(&cq);
    course.sends("W9XYZ K2DEF FN42");
    course.hears_all(&[ONE.sends("K2DEF W9XYZ -10")]);
    let report = course.report_for(&cq);
    course.sends(&format!("W9XYZ K2DEF R{report}"));
    course.logs(ONE.callsign);
    course.hears_all(&[ONE.sends("K2DEF W9XYZ RR73")]);
    course.sends("W9XYZ K2DEF 73");
    let both = WorkedThisBandAndOperatingMode;
    heard_as(&course, both, both);
    assert_eq!(calls(&course, CALLSIGN), [ONE.callsign, "K6ABC"]);

    let sending = SEND_SECONDS * 1000 + period_ms(OperatingMode::Ft4);
    course.run_until("both in the reports after the change", sending, |_| {
        let since = collector.callsigns().split_off(before);
        [ONE, TWO]
            .iter()
            .all(|o| since.iter().any(|c| c == o.callsign))
    });
    for heard in &collector.reported()[before..] {
        assert_eq!(heard.receiver, NEW_CALLSIGN, "{heard:?}");
    }
    course.ends();
}

//! TC-000-022 'What was asked, what was done and why, read in the journal': its courses, on the
//! assembled program with TestFakes at the OutsideThings and the test's clock. The texts of the
//! journal are left open: a test asks for the words that carry the fact.

use std::fs;
use std::path::{Path, PathBuf};

use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{CabrilloHeader, OperatingMode, SettingChange, UDPMessage, UDPTarget};

use crate::common::course::{Course, Other};
use crate::common::program::{taken, RadioSetup, Start, TestProgram};
use crate::common::{wait_until, TestClock, TestFolder, T0};
use crate::tc_039_062_courses::{started, works, works_caller};
use crate::tc_039_063_courses::{
    finishes, our_call, started_with_worked_before, TOP, WORKED_BEFORE,
};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

/// The journal of the program on this dataDirectory.
fn journal(data_directory: &Path) -> PathBuf {
    data_directory.join("Logs").join("journal.log")
}

/// The UTC time as a line of the journal begins with it, for the days of December 2026 that these
/// tests use. Two of them stand in the order of their texts.
#[track_caller]
pub(crate) fn utc(ms: i64) -> String {
    // T0 is noon of 14 December 2026.
    let since = ms - (T0 - 12 * HOUR_MS);
    let day = 14 + since.div_euclid(DAY_MS);
    assert!((1..=31).contains(&day), "a day of December 2026");
    let of_day = since.rem_euclid(DAY_MS);
    let (hour, minute) = (of_day / HOUR_MS, of_day / MINUTE_MS % 60);
    let (second, ms) = (of_day / 1000 % 60, of_day % 1000);
    format!("2026-12-{day:02} {hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

/// The lines of the journal of a program that has ended.
pub(crate) struct Lines(Vec<String>);

impl Lines {
    #[track_caller]
    pub(crate) fn read(data_directory: &Path) -> Lines {
        let text = fs::read_to_string(journal(data_directory)).expect("the journal");
        Lines(text.lines().map(str::to_owned).collect())
    }

    /// The place of the first line from `from` on that is of this OwnStation, `-` for none, and has
    /// all these words.
    #[track_caller]
    fn told(&self, from: usize, own_station: &str, words: &[&str]) -> usize {
        let is_it = |line: &String| {
            let mut parts = line.splitn(4, ' ').skip(2);
            let is_of_it = parts.next() == Some(own_station);
            let text = parts.next().unwrap_or_default();
            is_of_it && words.iter().all(|word| text.contains(word))
        };
        let found = self.0[from..].iter().position(is_it);
        let found = found.unwrap_or_else(|| {
            let all = self.0.join("\n");
            panic!(
                "no line of {own_station} with {words:?} from line {from} on, counted from \
                 0:\n{all}"
            )
        });
        from + found
    }

    /// The same for several lines, one behind the other; the place of the last.
    #[track_caller]
    fn told_in_order(&self, from: usize, own_station: &str, lines: &[&[&str]]) -> usize {
        let mut next = from;
        for words in lines {
            next = self.told(next, own_station, words) + 1;
        }
        next - 1
    }

    pub(crate) fn with(&self, word: &str) -> Vec<&String> {
        self.0.iter().filter(|line| line.contains(word)).collect()
    }
}

/// The settings the operator changes, none of which a message carries, and the texts that would tell
/// one of them.
fn private_settings(course: &Course) -> (Vec<SettingChange>, [&'static str; 6]) {
    const OPERATOR: &str = "HB9PRV";
    const COMMENT: &str = "Greetings from Erika";
    const TQSL: &str = "C:/Users/Erika/tqsl.exe";
    const STREET: &str = "Seestrasse 77";
    const LOG_ADDRESS: &str = "127.0.0.99";
    const LOG_PORT: i64 = 47_113;

    let header = CabrilloHeader {
        address1: Some(STREET.into()),
        ..course.program.settings_kept().cabrillo_header
    };
    let external_log = UDPTarget {
        address: LOG_ADDRESS.into(),
        port: LOG_PORT,
        enabled: true,
        messages: vec![UDPMessage::QsoLogged],
        multicast_ttl: 1,
        multicast_interface: None,
    };
    let changes = vec![
        SettingChange::OperatorCallsign(Some(OPERATOR.into())),
        SettingChange::QsoComment(Some(COMMENT.into())),
        SettingChange::TqslPath(Some(TQSL.into())),
        SettingChange::CabrilloHeader(Box::new(header)),
        SettingChange::UdpTargets(vec![external_log]),
    ];
    let texts = [OPERATOR, "Erika", "tqsl", STREET, LOG_ADDRESS, "47113"];
    (changes, texts)
}

/// When something went wrong on the air, the operator finds its cause in the journal: what he asked
/// for, what came of it and why, in the order in which it happened, and nothing private he would give
/// away with the file.
// Proves: TC-000-022
#[test]
fn the_journal_tells_autos_calls_the_double_clicks_and_the_emergency_halt_in_order_with_their_reasons(
) {
    const CQ: &str = "CQ K1ABC FN42";
    /// Answers the operator's CQ.
    const ANSWERS: Other = Other::new("W9XYZ", "EN37", 1200.0);

    let folder = TestFolder::new();
    let mut course = started_with_worked_before(&folder);
    let chosen_cq = WORKED_BEFORE.cq("");
    course.sets_auto(true);
    course.hears_all(&[TOP.cq(""), chosen_cq.clone()]);
    let report = course.report_for(&TOP.cq("").text);
    course.sends(&our_call(&TOP));
    course.hears_all(&[TOP.says("-10"), chosen_cq.clone()]);
    finishes(&mut course, &TOP, &report, std::slice::from_ref(&chosen_cq));
    course.hears_all(std::slice::from_ref(&chosen_cq));
    let before_the_click = course.program.clock.now();
    course.double_clicks(&chosen_cq.text);
    let after_the_click = course.program.clock.now();
    works(&mut course, &WORKED_BEFORE, &[]);
    course.sets_auto(false);

    let his_73 = WORKED_BEFORE.says("73");
    course.hears_all(std::slice::from_ref(&his_73));
    let answer = course.double_click_answer(&his_73.text);
    assert!(!taken(&answer), "a 73 gets no answer: {answer:?}");

    course.starts_cq();
    course.sends(CQ);
    course.hears_all(&[ANSWERS.calls()]);
    let answers_report = course.report_for(&ANSWERS.calls().text);
    works_caller(&mut course, &ANSWERS, &[]);

    let (changes, private) = private_settings(&course);
    let answer = course.program.save(changes);
    assert!(taken(&answer), "the settings changed: {answer:?}");

    course.starts_cq();
    course.begins(CQ);
    course.run(1000);
    course.emergency_halt();
    course.closes();

    let lines = Lines::read(&course.program.data_directory);
    let version = env!("CARGO_PKG_VERSION");
    let start = lines.told(0, "-", &["program started", version]);
    assert_eq!(start, 0, "the journal begins with the program's start");

    let (top_cq_call, top_report) = (our_call(&TOP), format!("N5KO K1ABC R{report}"));
    let click = lines.told_in_order(
        start,
        "A",
        &[
            &["asked", "Auto on", "taken"],
            &["Auto calls N5KO", "top line"],
            &["transmitter on", "message"],
            &["sent", &top_cq_call],
            &["transmission ended", "message", "ran to end"],
            &["heard", "K1ABC N5KO -10"],
            &["sent", &top_report],
            &["heard", "K1ABC N5KO RR73"],
            &[
                "QSO with N5KO ended",
                "completed",
                "handed to the shack log",
            ],
            &["asked", "double-click", &chosen_cq.text, "taken"],
        ],
    );
    let at = &lines.0[click][..utc(T0).len()];
    let (earliest, latest) = (utc(before_the_click - 1000), utc(after_the_click + 1000));
    assert!(
        *earliest <= *at && *at <= *latest,
        "the UTC time of the double-click, from {earliest} to {latest}: {at}"
    );
    let first_cq = lines.told_in_order(
        click,
        "A",
        &[
            &["Auto calls DK5AB", "chosen by the operator"],
            &["sent", &our_call(&WORKED_BEFORE)],
            &[
                "QSO with DK5AB ended",
                "completed",
                "handed to the shack log",
            ],
            &["asked", "Auto off", "taken"],
            &[
                "asked",
                "double-click",
                &his_73.text,
                "refused",
                "nothing to answer",
            ],
            &["asked", "CQ", "taken"],
            &["transmitter on", "message"],
            &["sent", CQ],
        ],
    );
    // Nobody asked for the call to who answers the CQ: the journal says why the program sent it.
    let called = lines.told_in_order(
        first_cq,
        "A",
        &[
            &["heard", &ANSWERS.calls().text],
            &["CQ ended", "a station answers"],
            &["the program calls W9XYZ", "he answers the CQ"],
        ],
    );
    let first_to_him = lines.told(0, "A", &["sent", "W9XYZ K1ABC"]);
    assert!(
        called < first_to_him,
        "why, before the first message to him"
    );
    let worked = lines.told_in_order(
        called,
        "A",
        &[
            &["sent", &format!("W9XYZ K1ABC {answers_report}")],
            &["QSO with W9XYZ ended", "completed"],
        ],
    );
    let started_over = lines.with("another start took its place");
    assert!(
        started_over.is_empty(),
        "no start ended a CQ or a QSO: {started_over:?}"
    );

    let last_sent = lines.told(worked, "A", &["sent", CQ]);
    for call in ["Auto calls N5KO", "Auto calls DK5AB"] {
        assert_eq!(lines.with(call).len(), 1, "each is called once: {call}");
    }

    // The OwnStation and the transmitter are halted on two threads: either line can stand first.
    let halt = lines.told(last_sent, "-", &["asked", "emergency halt"]);
    let own_station = lines.told(
        halt,
        "A",
        &["station halted", "emergency halt", "operator asked"],
    );
    let transmission = lines.told(halt, "A", &["transmission ended", "message", "halted"]);
    let ended = lines.with("transmission ended");
    assert!(
        ended.iter().all(|line| !line.contains("refused")),
        "the halt is no fault of the radio: {ended:?}"
    );
    let end = lines.told(own_station.max(transmission), "-", &["program ended"]);
    assert_eq!(end, lines.0.len() - 1, "the program's end is the last line");

    let heard = lines.with("heard: ");
    assert!(
        heard.iter().all(|line| line.contains("\"K1ABC ")),
        "of the messages heard only those to the shack: {heard:?}"
    );
    for text in private {
        let telling = lines.with(text);
        assert!(telling.is_empty(), "a changed setting: {telling:?}");
    }
}

/// The journal only explains: where it cannot be written, no QSO may be lost for it.
// Proves: TC-000-022
#[test]
fn with_a_journal_that_cannot_be_written_a_qso_runs_to_its_end_and_is_logged() {
    const OTHER: Other = Other::new("W9XYZ", "EN37", 1200.0);

    let folder = TestFolder::new();
    // A folder stands where the file would be.
    let in_the_way = journal(&Start::in_folder(&folder, RadioSetup::Cat).data_directory);
    fs::create_dir_all(&in_the_way).expect("a folder in the journal's place");
    let mut course = started(&folder);
    course.hears_ranked(&OTHER);
    course.double_clicks(&OTHER.cq("").text);
    works(&mut course, &OTHER, &[]);
    course.sends_nothing(1);
    course.closes();
    assert_eq!(course.records().len(), 1, "the QSO in the shack log");
    assert!(in_the_way.is_dir(), "inconclusive: the journal was written");
}

/// The cause of what went wrong some days ago is still there, and the journal does not grow without
/// end, neither over many starts nor in a program that runs on for days.
// Proves: TC-000-022
#[test]
fn at_the_start_and_at_a_new_day_lines_older_than_seven_days_go_and_the_others_stay() {
    const SEVEN_DAYS_MS: i64 = 7 * DAY_MS;

    let folder = TestFolder::new();
    let start = Start::in_folder(&folder, RadioSetup::Cat).with_settings();
    let midnight = T0 + 12 * HOUR_MS;
    let started_ms = midnight - 2 * MINUTE_MS;
    let line = |ms: i64, text: &str| format!("{} A {text}\n", utc(ms));
    let too_old = [
        line(started_ms - 10 * DAY_MS, "ten days old"),
        line(started_ms - SEVEN_DAYS_MS - MINUTE_MS, "just too old"),
    ];
    let too_old_at_midnight = line(midnight - SEVEN_DAYS_MS - MINUTE_MS, "too old at midnight");
    let kept = [
        line(midnight - SEVEN_DAYS_MS + HOUR_MS, "nearly seven days old"),
        line(started_ms - DAY_MS, "a day old"),
    ];
    let path = journal(&start.data_directory);
    fs::create_dir_all(path.parent().expect("Logs")).expect("the folder of the journal");
    let earlier = too_old.concat() + &too_old_at_midnight + &kept.concat();
    fs::write(&path, earlier).expect("a journal of the days before");

    let mut program = TestProgram::start_at(&start, TestClock::at(started_ms));
    program.wait_in_service();
    program.name_radio();
    program.wait_stations_active();
    let journal_now = || fs::read_to_string(&path).unwrap_or_default();
    wait_until("the line of the program's start", || {
        journal_now().contains("program started")
    });
    let at_the_start = journal_now();
    let stay = too_old_at_midnight + &kept.concat();
    assert!(
        at_the_start.starts_with(&stay),
        "at the start the lines of the last seven days stay, and no older one: {at_the_start}"
    );
    assert!(
        program.clock.now() < midnight,
        "inconclusive: the start took until the next day"
    );

    program.run(midnight + 1000 - program.clock.now());
    let answer = program.set_mode(A, OperatingMode::Ft4);
    assert!(taken(&answer), "the OperatingMode: {answer:?}");
    program.close();
    let on_the_new_day = journal_now();
    let stay = kept.concat();
    assert!(
        on_the_new_day.starts_with(&stay),
        "on the new day the lines of the last seven days stay, and no older one: {on_the_new_day}"
    );
    for text in ["program started", "FT4", "program ended"] {
        assert!(
            on_the_new_day.contains(text),
            "the lines of this program stay, {text}: {on_the_new_day}"
        );
    }
}

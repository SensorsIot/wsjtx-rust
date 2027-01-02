//! TC-005-018 "Invented courses with faults from outside leave the messages of a QSO and their times
//! alone": the Hound's course with a Fox verifier that never answers. The other courses are in
//! `tc_005_018_invented_courses`.
//!
//! The product's own FoxVerificationLink asks an address of the test. It gives up after five
//! seconds of the PC's time, so the code comes in the period before a message of the Hound.

mod common;

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::course::{Course, OTHER_SNR_DB};
use common::program::{first_settings, put_settings, taken, RadioSetup, Start, PERIOD_MS, STEP_MS};
use common::signal::signal;
use common::{receive, TestFolder, HANGS};
use wsjt_rust_bandpicture::{AcceptedRootsSeam, BuiltInRoots};
use wsjt_rust_qso::{FoxCheckResult, FoxVerificationLink};
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_settings::{Activity, OperatingMode};
use wsjt_rust_shack::ShackLife;
use wsjt_rust_transmit::start_window::FT8_AUDIO_DELAY_MS;
use wsjt_rust_ui::{StationValue, StationValueName};

const FOX: &str = "W9XYZ";
const FOX_HZ: f64 = 600.0;
/// The Fox sends the code beside its report.
const CODE_HZ: f64 = 660.0;
const CODE: &str = "W9XYZ.123456";

/// Far more than the program needs for a step of the clock, and far less than the five seconds
/// after which the link gives up.
const STEP_TAKES_AT_MOST: Duration = Duration::from_millis(1_500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verifier {
    Answers,
    NeverAnswers,
}

/// One message of the Hound, its times from the start of the first one's period.
#[derive(Debug)]
struct Sent {
    text: String,
    period_ms: i64,
    tone: (f64, f64),
}

/// The Fox verifier takes one query. Gives its address, and the query's connection once the query
/// is there and, where the verifier answers, answered.
fn fox_verifier(verifier: Verifier) -> (String, Receiver<TcpStream>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port of the loopback");
    let address = listener.local_addr().expect("its address");
    let (asked, queries) = mpsc::channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().expect("the query's connection");
        let head = BufReader::new(&stream).lines();
        let head = head.map(|line| line.expect("a line of the query"));
        let head: Vec<String> = head.take_while(|line| !line.is_empty()).collect();
        assert!(
            head[0].starts_with(&format!("GET /check/{FOX}/")),
            "the query: {head:?}"
        );
        if verifier == Verifier::Answers {
            let body = format!("{FOX} VERIFIED");
            let length = body.len();
            write!(
                &stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{body}"
            )
            .expect("the answer taken");
        }
        let _ = asked.send(stream);
    });
    (format!("http://{address}"), queries)
}

/// The link has not given the query up.
fn is_open(mut query: &TcpStream) -> bool {
    query.set_nonblocking(true).expect("a look without a wait");
    let read = query.read(&mut [0]);
    matches!(read, Err(error) if error.kind() == ErrorKind::WouldBlock)
}

/// The clock goes on until the code is heard. A step that takes the program too long says that it
/// waits for the Fox verifier: the clock goes on without it, past the start of the message due.
#[track_caller]
fn hears_the_code(course: &Course, message_due: &str, due_ms: i64) {
    let program = &course.program;
    let over = || program.life() == ShackLife::Ended;
    let sent_before = program.sent(A).len();
    while program.heard(A, CODE).is_none() {
        let now = program.clock.now();
        assert!(
            now < due_ms,
            "inconclusive: the code was not heard in its period"
        );
        let step = || program.clock.step(STEP_MS);
        let followed = program
            .pace
            .try_follow(STEP_MS, step, over, STEP_TAKES_AT_MOST);
        if followed.is_ok() {
            continue;
        }
        let to_the_message = due_ms + FT8_AUDIO_DELAY_MS + STEP_MS - program.clock.now();
        let step = || program.clock.step(to_the_message);
        let followed = program
            .pace
            .try_follow(to_the_message, step, over, STEP_TAKES_AT_MOST);
        assert!(
            program.sent(A).len() > sent_before,
            "our message '{message_due}' is missing at its time: the OwnStation waits, and the Fox \
             verifier has not answered; {followed:?}"
        );
    }
}

/// The Hound's QSO; its messages.
fn hounds_qso(verifier: Verifier) -> Vec<Sent> {
    let folder = TestFolder::new();
    let mut start = Start::in_folder(&folder, RadioSetup::Cat);
    let (url, queries) = fox_verifier(verifier);
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.fox_verification_url = url;
    put_settings(&start.data_directory, settings);
    start.put_in = Some(Box::new(|seams, _, _| {
        seams.fox_verification = Arc::new(|| {
            Box::new(FoxVerificationLink::new(
                "test",
                BuiltInRoots.accepted_roots(),
            ))
        });
    }));
    let mut course = Course::start(&start, OperatingMode::Ft8);
    let answer = course
        .program
        .set_special_activity(A, Activity::Hound, None);
    assert!(taken(&answer), "the special activity: {answer:?}");
    course.run_until("the Hound", 10 * STEP_MS, |p| {
        p.activity_in_force(A) == Some(Activity::Hound)
    });
    let from_fox = |content: &str| signal(content, FOX_HZ).snr(OTHER_SNR_DB);

    course.hears_all(&[from_fox("CQ W9XYZ EN37")]);
    course.double_clicks("CQ W9XYZ EN37");
    course.sends("W9XYZ K1ABC FN42");

    let both_periods = 2 * PERIOD_MS;
    let fox_period = (course.program.clock.now().div_euclid(both_periods) + 1) * both_periods;
    let report = from_fox("K1ABC W9XYZ -10");
    let code = signal(CODE, CODE_HZ).snr(OTHER_SNR_DB);
    let band = &course.program.band;
    band.put(fox_period, OperatingMode::Ft8, &[report, code]);
    hears_the_code(
        &course,
        "W9XYZ K1ABC R and the report",
        fox_period + PERIOD_MS,
    );
    let query = receive(&queries, HANGS).expect("the query for the code");
    course.run_until("the Fox's report", PERIOD_MS, |p| {
        p.heard(A, "K1ABC W9XYZ -10").is_some()
    });
    let message = format!("W9XYZ K1ABC R{}", course.report_for("K1ABC W9XYZ -10"));
    course.begins(&message);
    assert!(
        verifier == Verifier::Answers || is_open(&query),
        "our message '{message}' began only once the query to the Fox verifier had ended"
    );
    course.transmission_ends();

    course.logs(FOX);
    course.hears_all(&[from_fox("K1ABC W9XYZ RR73")]);
    course.sends_nothing(1);
    let results = course
        .program
        .station_value(A, StationValueName::FoxVerificationResult);
    let is_verified = matches!(
        &results,
        Some(StationValue::FoxVerificationResult(results))
            if results.iter().any(|r| r.result == FoxCheckResult::Verified)
    );
    assert_eq!(
        is_verified,
        verifier == Verifier::Answers,
        "inconclusive: what the page shows of the Fox: {results:?}"
    );

    let sent = course.program.sent_items(A);
    let begins = sent[0].period_start_ms;
    let tones = course.program.audio.tones();
    assert_eq!(sent.len(), tones.len(), "one tone for each message");
    let of_message = |(message, tone): (&wsjt_rust_qso::Message, &common::program::Tone)| Sent {
        text: message.content.clone(),
        period_ms: message.period_start_ms - begins,
        tone: (tone.from_ms - begins as f64, tone.to_ms - begins as f64),
    };
    let sent = sent.iter().zip(&tones).map(of_message).collect();
    course.ends();
    sent
}

// A Fox's code is checked at a verifier on the internet, which may not answer. The Hound's next
// message is due a few seconds after the code: were it to wait for the verifier, the Fox would go on
// to another OtherStation and the QSO would be lost.
// Proves: TC-005-018
#[test]
fn a_fox_verifier_that_never_answers_changes_no_message_of_the_hounds_qso() {
    let answered = hounds_qso(Verifier::Answers);
    let unanswered = hounds_qso(Verifier::NeverAnswers);
    let is_same = |one: &Sent, other: &Sent| {
        let near = |a: f64, b: f64| (a - b).abs() <= 1.0;
        one.text == other.text
            && one.period_ms == other.period_ms
            && near(one.tone.0, other.tone.0)
            && near(one.tone.1, other.tone.1)
    };
    let same = answered.iter().zip(&unanswered).all(|(a, b)| is_same(a, b));
    assert!(
        same && answered.len() == unanswered.len(),
        "the Hound's messages while the Fox verifier does not answer: {unanswered:#?}\nand where \
         it answers: {answered:#?}"
    );
}

//! TC-024-016 "A Fox's code checked by the service". Base run: while hound is in force a SuperFox's
//! code is decoded, the Fox verifier answers that it is valid, the shack time is still in that
//! minute, and the QSO keeps no other result.
//!
//! The QSO works over its real FoxVerificationLink with an HTTPS server inside the test; nothing
//! must be prepared. The file needs the dev-dependencies rcgen and rustls and a [[test]] entry.

#[path = "../common/mod.rs"]
mod common;
mod fox_verifier;

use std::cell::Cell;
use std::net::TcpListener;
use std::rc::Rc;
use std::time::{Duration, Instant};

use common::*;
use fox_verifier::{accepted_roots, ok, until, FoxVerifier, Reply, Request, Shown};
use wsjt_rust_qso::fox_verification_limits::ANSWER_MAX_MS;
use wsjt_rust_qso::{
    FoxCheckResult, FoxVerificationAnswer, FoxVerificationLink, FoxVerificationQuery,
    FoxVerificationResult, FoxVerificationSeam,
};
use wsjt_rust_settings::SettingChange;

const FOX: &str = "K8R";
const CODE: &str = "920749";
/// The code of a query that shows that the one before it has had its answer.
const NEXT_CODE: &str = "111111";
const VERSION: &str = "1.2.3";
const SUPER_FOX_HZ: i64 = 750;
const VERIFIED: &str = "K8R 2025-08-12T12:00:00Z 920749 VERIFIED";
const INVALID: &str = "K8R 2025-08-12T12:00:00Z 920749 INVALID";

/// How many queries the QSO has given its link. The requests of several queries arrive in any
/// order, so only this says how many are still to come.
type Queries = Rc<Cell<usize>>;

/// The real link, with its queries counted.
struct CountedLink {
    link: FoxVerificationLink,
    queries: Queries,
}

impl FoxVerificationSeam for CountedLink {
    fn query(&mut self, url: &str, query: FoxVerificationQuery) {
        self.queries.set(self.queries.get() + 1);
        self.link.query(url, query);
    }
    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        self.link.answers()
    }
}

/// The shack under this activity whose Fox verifier is `server`, and the count of its queries.
fn counted_shack(server: &FoxVerifier, activity: Activity) -> (Bench, Queries) {
    let queries = Queries::default();
    let link = CountedLink {
        link: FoxVerificationLink::new(VERSION, accepted_roots()),
        queries: queries.clone(),
    };
    let bench = Bench::with(|s| {
        s.values.activity = activity;
        s.settings
            .push(SettingChange::FoxVerificationUrl(server.url()));
        s.fox_verification = Some(Box::new(link));
    });
    (bench, queries)
}

fn shack(server: &FoxVerifier, activity: Activity) -> Bench {
    counted_shack(server, activity).0
}

/// The requests of all queries so far, once each has arrived.
#[track_caller]
fn all_requests(b: &mut Bench, server: &FoxVerifier, queries: &Queries) -> Vec<Request> {
    until("a request for each query", || {
        b.run();
        server.requests().len() >= queries.get()
    });
    server.requests()
}

fn result(result: FoxCheckResult, period: i64, offset_hz: i64) -> FoxVerificationResult {
    FoxVerificationResult {
        result,
        fox_callsign: FOX.into(),
        period_start_ms: T0 + period,
        offset_hz,
    }
}

/// Runs until the QSO keeps this many results.
#[track_caller]
fn until_results(b: &mut Bench, count: usize) -> Vec<FoxVerificationResult> {
    until("the result", || {
        b.run();
        b.qso.fox_verification_result().len() == count
    });
    b.qso.fox_verification_result().to_vec()
}

/// Runs until a verified answer has come.
#[track_caller]
fn until_verified(b: &mut Bench) {
    until("the verified answer", || {
        b.run();
        b.qso.hound_verified()
    });
}

/// A Hound that has decoded this message of the first period, whose code gets this answer.
fn asked(
    server: &FoxVerifier,
    message: wsjt_rust_bandpicture::DecodedMessage,
    reply: Reply,
) -> Bench {
    server.answer(CODE, reply);
    let mut b = shack(server, Activity::Hound);
    b.hear_of(message, 0);
    b
}

// Proves: TC-024-016-P
#[test]
fn a_super_fox_s_code_is_asked_once_and_its_fox_is_verified() {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    let (mut b, queries) = counted_shack(&server, Activity::Hound);
    b.hear_of(super_fox_code(FOX, CODE), 0);
    let results = until_results(&mut b, 1);
    assert_eq!(results, [result(FoxCheckResult::Verified, 0, SUPER_FOX_HZ)]);
    assert!(b.qso.hound_verified());
    assert_eq!(b.values.borrow().fox_verified_minute_ms, Some(T0));
    b.to(b.now() + MINUTE_MS);
    let requests = all_requests(&mut b, &server, &queries);
    assert_eq!(requests.len(), 1, "{requests:?}");
    let request = &requests[0];
    let path = "/check/K8R/2025-08-12T12:00:00Z/920749.text";
    assert_eq!(request.line, format!("GET {path} HTTP/1.1"));
    let agent = format!("wsjt-rust/{VERSION} (+https://github.com/SensorsIot/wsjtx-rust)");
    assert_eq!(request.header("user-agent"), Some(agent.as_str()));
    assert_eq!(request.header("accept"), Some("*/*"));
    assert_eq!(request.body, "");
}

// Factor: form=foxFreeText
// Proves: TC-024-016-P
#[test]
fn the_code_in_a_fox_s_free_text_is_asked_and_kept_at_its_frequency() {
    let server = FoxVerifier::start();
    let message = free_text("K8R.920749").hz(312.6);
    let mut b = asked(&server, message, ok(VERIFIED));
    let results = until_results(&mut b, 1);
    assert_eq!(results, [result(FoxCheckResult::Verified, 0, 313)]);
    let line = server.requests()[0].line.clone();
    assert!(line.contains("/check/K8R/"), "{line}");
}

/// The requests for this message of a shack that decodes it and then one whose code is asked for.
#[track_caller]
fn asked_for(message: wsjt_rust_bandpicture::DecodedMessage) -> Vec<String> {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    server.answer(NEXT_CODE, ok(VERIFIED));
    let (mut b, queries) = counted_shack(&server, Activity::Hound);
    b.hear_of(message, 0);
    b.hear_of(super_fox_code(FOX, NEXT_CODE), 60_000);
    let requests = all_requests(&mut b, &server, &queries).into_iter();
    let (next, others): (Vec<_>, Vec<_>) = requests
        .map(|r| r.line)
        .partition(|line| line.contains(NEXT_CODE));
    assert_eq!(next.len(), 1, "the next code is asked: {next:?}");
    others
}

// Factor: form=zeroCode
// Proves: TC-024-016-N
#[test]
fn a_code_of_zeros_is_not_asked() {
    for message in [super_fox_code(FOX, "000000"), free_text("K8R.000000")] {
        assert_eq!(asked_for(message), [""; 0]);
    }
}

// Factor: form=foxFreeText; what is and what is no code of a Fox, from the requirement
// Proves: TC-024-016-E
#[test]
fn only_a_callsign_of_the_stated_length_and_six_digits_are_a_code() {
    let super_fox = |callsign: &str| super_fox_code(callsign, CODE);
    for (message, path) in [
        (free_text("K8.920749"), "/check/K8/"),
        (free_text("KB8XYZ.920749"), "/check/KB8XYZ/"),
        (super_fox("K8"), "/check/K8/"),
        (super_fox("PJ4/KB8ABCDEF"), "/check/PJ4%2FKB8ABCDEF/"),
    ] {
        let text = message.content.clone();
        let lines = asked_for(message);
        assert_eq!(lines.len(), 1, "{text}: {lines:?}");
        assert!(lines[0].contains(path), "{text}: {lines:?}");
    }
    for message in [
        free_text("K.920749"),
        free_text("KB8XYZA.920749"),
        free_text("K8/R.920749"),
        free_text("K8R.92074"),
        free_text("K8R.9207491"),
        free_text("K8R 920749"),
        super_fox("K"),
        super_fox("PJ4/KB8ABCDEFG"),
        super_fox_code(FOX, "92074"),
    ] {
        let text = message.content.clone();
        assert_eq!(asked_for(message), [""; 0], "{text}");
    }
}

// Factor: form=superFox; a period decoded after midnight, from the requirement
// Proves: TC-024-016-E
#[test]
fn the_time_has_the_date_of_the_shack_time_and_the_clock_time_of_the_period() {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    let mut b = shack(&server, Activity::Hound);
    let last = 12 * 60 * MINUTE_MS - b.period_ms();
    b.at_rest_to(last);
    b.hear_of(super_fox_code(FOX, CODE), last);
    until_results(&mut b, 1);
    let line = server.requests()[0].line.clone();
    assert!(line.contains("/2025-08-13T23:59:45Z/"), "{line}");
}

// Factor: serviceAnswer=invalid
// Proves: TC-024-016-P
#[test]
fn an_invalid_code_is_kept_as_such_and_verifies_nothing() {
    let server = FoxVerifier::start();
    let mut b = asked(&server, super_fox_code(FOX, CODE), ok(INVALID));
    let results = until_results(&mut b, 1);
    assert_eq!(results, [result(FoxCheckResult::Invalid, 0, SUPER_FOX_HZ)]);
    assert!(!b.qso.hound_verified());
    assert_eq!(b.values.borrow().fox_verified_minute_ms, None);
}

/// A QSO whose query had no answer that says anything: after the next one's result it keeps that
/// alone.
#[track_caller]
fn shows_nothing(b: &mut Bench, server: &FoxVerifier, why: &str) {
    assert_eq!(b.qso.fox_verification_result(), [], "{why}");
    assert!(!b.qso.hound_verified(), "{why}");
    server.answer(NEXT_CODE, ok(INVALID));
    // In the same period, so that the result before it would be kept too.
    b.hear_now(super_fox_code(FOX, NEXT_CODE), 0);
    let results = until_results(b, 1);
    assert_eq!(results[0].result, FoxCheckResult::Invalid, "{why}");
    assert_eq!(b.values.borrow().fox_verified_minute_ms, None, "{why}");
}

// Factor: serviceAnswer=nothingShown
// Proves: TC-024-016-N
#[test]
fn an_answer_that_says_neither_and_an_error_of_the_service_show_nothing() {
    for reply in [
        ok("K8R UNKNOWN"),
        ok(""),
        ok("NOTVERIFIED"),
        ok("K8R VERIFIED."),
        Reply::Say(300, VERIFIED.into()),
        Reply::Say(404, VERIFIED.into()),
        Reply::Say(500, VERIFIED.into()),
        Reply::Close,
    ] {
        let why = format!("{reply:?}");
        let server = FoxVerifier::start();
        let mut b = asked(&server, super_fox_code(FOX, CODE), reply);
        until("the answer", || {
            b.run();
            server.answered() == 1
        });
        shows_nothing(&mut b, &server, &why);
    }
}

// Factor: serviceAnswer=nothingShown; a certificate that fails the check, from the requirement
// Proves: TC-024-016-N
#[test]
fn a_service_whose_certificate_fails_the_check_is_asked_nothing_and_shows_nothing() {
    for shown in [Shown::OtherName, Shown::Expired, Shown::OtherRoot] {
        let server = FoxVerifier::start();
        server.show(shown);
        let mut b = asked(&server, super_fox_code(FOX, CODE), ok(VERIFIED));
        until("the refusal of the certificate", || {
            b.run();
            server.handshakes_failed() > 0
        });
        assert_eq!(server.requests(), [], "{shown:?}");
        server.show(Shown::Good);
        shows_nothing(&mut b, &server, &format!("{shown:?}"));
    }
}

// Factor: serviceAnswer=verified; the last status and the last byte that count, from the requirement
// Proves: TC-024-016-E
#[test]
fn status_299_counts_and_of_the_body_the_first_1024_bytes() {
    let kept = |reply: Reply| {
        let server = FoxVerifier::start();
        let mut b = asked(&server, super_fox_code(FOX, CODE), reply);
        until_results(&mut b, 1)[0].result
    };
    let exactly = |bytes: usize, end: &str| format!("{}{end}", "x".repeat(bytes - end.len()));
    let verified = FoxCheckResult::Verified;
    assert_eq!(kept(Reply::Say(299, VERIFIED.into())), verified);
    assert_eq!(kept(ok(&exactly(1024, " VERIFIED"))), verified);
    let longer = format!("{} INVALID", exactly(1024, " VERIFIED"));
    assert_eq!(kept(ok(&longer)), verified, "the bytes after 1024");
}

// Factor: serviceAnswer=nothingShown; redirects, from the requirement
// Proves: TC-024-016-P
#[test]
fn a_redirect_is_followed_over_https_and_not_to_http() {
    let server = FoxVerifier::start();
    server.answer(NEXT_CODE, ok(VERIFIED));
    let to = format!("{}/moved/{NEXT_CODE}.text", server.url());
    let mut b = asked(&server, super_fox_code(FOX, CODE), Reply::Redirect(to));
    until_verified(&mut b);
    let lines: Vec<String> = server.requests().into_iter().map(|r| r.line).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[1].starts_with("GET /moved/"), "{lines:?}");

    let plain = TcpListener::bind("127.0.0.1:0").expect("a free port");
    plain.set_nonblocking(true).expect("no blocking");
    let to = format!("http://{}/{CODE}.text", plain.local_addr().unwrap());
    let server = FoxVerifier::start();
    let mut b = asked(&server, super_fox_code(FOX, CODE), Reply::Redirect(to));
    until("the redirect", || {
        b.run();
        server.answered() == 1
    });
    shows_nothing(&mut b, &server, "a redirect to http");
    assert!(plain.accept().is_err(), "no connection to http");
}

/// The results after an answer that comes this long after its request.
fn answered_after(wait: Duration) -> (Bench, FoxVerifier) {
    let server = FoxVerifier::start();
    let mut b = shack(&server, Activity::Hound);
    b.hear_of(super_fox_code(FOX, CODE), 0);
    let asked = Instant::now();
    until("the request", || {
        b.run();
        server.requests().len() == 1
    });
    while asked.elapsed() < wait {
        b.run();
        std::thread::sleep(Duration::from_millis(20));
    }
    server.answer(CODE, ok(VERIFIED));
    until("the answer", || {
        b.run();
        server.answered() == 1
    });
    (b, server)
}

// Factor: serviceAnswer=nothingShown; an answer after the limit, from the requirement
// Proves: TC-024-016-E
#[test]
fn an_answer_counts_until_its_limit_and_not_after_it() {
    let limit = Duration::from_millis(ANSWER_MAX_MS);
    let (mut b, _server) = answered_after(limit - Duration::from_secs(1));
    until_results(&mut b, 1);
    let (mut b, server) = answered_after(limit + Duration::from_secs(1));
    shows_nothing(&mut b, &server, "after the limit");
}

// Factor: activity=notHound
// Proves: TC-024-016-N
#[test]
fn no_code_is_asked_without_the_hound() {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    server.answer(NEXT_CODE, ok(VERIFIED));
    let (mut b, queries) = counted_shack(&server, Activity::None);
    b.hear_of(super_fox_code(FOX, CODE), 0);
    b.hear_of(free_text("K8R.920749"), 30_000);
    b.set_activity(Activity::Hound);
    b.hear_of(super_fox_code(FOX, NEXT_CODE), 60_000);
    until_results(&mut b, 1);
    let requests = all_requests(&mut b, &server, &queries);
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].line.contains(NEXT_CODE));
}

// Factor: since=minutePassed
// Proves: TC-024-016-E
#[test]
fn a_hound_stays_verified_until_the_first_whole_minute_without_a_verified_answer() {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    let mut b = shack(&server, Activity::Hound);
    // The answer comes at 12:01:15.
    b.hear_of(super_fox_code(FOX, CODE), 60_000);
    until_verified(&mut b);
    assert_eq!(b.now(), 75_000);
    let minute = Some(T0 + MINUTE_MS);
    assert_eq!(b.values.borrow().fox_verified_minute_ms, minute);
    b.to(3 * MINUTE_MS - 1);
    assert!(b.qso.hound_verified(), "in the next minute");
    b.to(3 * MINUTE_MS);
    assert!(!b.qso.hound_verified());
    assert_eq!(b.qso.fox_verification_result().len(), 1, "the result stays");
}

// Factor: since=minutePassed; the Hound ends, from the requirement
// Proves: TC-024-016-P
#[test]
fn the_end_of_the_hound_ends_the_verified_minute() {
    let server = FoxVerifier::start();
    let mut b = asked(&server, super_fox_code(FOX, CODE), ok(VERIFIED));
    until_verified(&mut b);
    b.set_activity(Activity::None);
    assert_eq!(b.values.borrow().fox_verified_minute_ms, None);
    assert!(!b.qso.hound_verified());
}

/// The codes of two messages of these periods, each answered when the test says so: first with
/// "verified", the second with "invalid".
fn two(periods: [i64; 2]) -> (Bench, FoxVerifier) {
    let server = FoxVerifier::start();
    let mut b = shack(&server, Activity::Hound);
    b.hear_of(super_fox_code(FOX, CODE), periods[0]);
    b.hear_of(super_fox_code(FOX, NEXT_CODE), periods[1]);
    until("both requests", || {
        b.run();
        server.requests().len() == 2
    });
    (b, server)
}

// Factor: resultKept=ofOtherParity
// Proves: TC-024-016-P
#[test]
fn the_results_of_both_parities_are_kept() {
    let (mut b, server) = two([0, 15_000]);
    server.answer(CODE, ok(VERIFIED));
    until_results(&mut b, 1);
    server.answer(NEXT_CODE, ok(INVALID));
    let expected = [
        result(FoxCheckResult::Verified, 0, SUPER_FOX_HZ),
        result(FoxCheckResult::Invalid, 15_000, SUPER_FOX_HZ),
    ];
    assert_eq!(until_results(&mut b, 2), expected);
}

// Factor: resultKept=ofSamePeriod
// Proves: TC-024-016-P
#[test]
fn the_results_of_one_period_are_kept_in_the_order_of_their_answers() {
    let (mut b, server) = two([0, 0]);
    server.answer(NEXT_CODE, ok(INVALID));
    until_results(&mut b, 1);
    server.answer(CODE, ok(VERIFIED));
    let expected = [
        result(FoxCheckResult::Invalid, 0, SUPER_FOX_HZ),
        result(FoxCheckResult::Verified, 0, SUPER_FOX_HZ),
    ];
    assert_eq!(until_results(&mut b, 2), expected);
}

// Factor: resultKept=ofEarlierPeriod
// Proves: TC-024-016-P
#[test]
fn the_result_of_a_later_period_takes_the_place_of_the_earlier_one_of_its_parity() {
    let (mut b, server) = two([0, 30_000]);
    server.answer(CODE, ok(VERIFIED));
    until_results(&mut b, 1);
    server.answer(NEXT_CODE, ok(INVALID));
    let later = [result(FoxCheckResult::Invalid, 30_000, SUPER_FOX_HZ)];
    until("the later result", || {
        b.run();
        b.qso.fox_verification_result() == later
    });
}

// Factor: resultKept=ofLaterPeriod
// Proves: TC-024-016-P
#[test]
fn an_answer_for_an_earlier_period_adds_nothing_and_still_verifies() {
    let (mut b, server) = two([0, 30_000]);
    server.answer(NEXT_CODE, ok(INVALID));
    until_results(&mut b, 1);
    assert!(!b.qso.hound_verified());
    server.answer(CODE, ok(VERIFIED));
    until_verified(&mut b);
    assert_eq!(b.values.borrow().fox_verified_minute_ms, Some(T0));
    let later = [result(FoxCheckResult::Invalid, 30_000, SUPER_FOX_HZ)];
    assert_eq!(b.qso.fox_verification_result(), later);
}

// Factor: resultKept=qsoEndsAfter
// Proves: TC-024-016-P
#[test]
fn the_qso_after_the_end_of_a_qso_has_the_result() {
    let server = FoxVerifier::start();
    server.answer(CODE, ok(VERIFIED));
    let mut b = shack(&server, Activity::Hound);
    b.call(standard("CQ", FOX, "AH48"));
    b.hear(super_fox_code(FOX, CODE));
    let results = until_results(&mut b, 1);
    b.halt();
    assert_eq!(b.qso.fox_verification_result(), results);
    assert!(b.qso.hound_verified());
    b.call(standard("CQ", FOX, "AH48"));
    assert!(b.active());
    assert_eq!(b.qso.fox_verification_result(), results);
}

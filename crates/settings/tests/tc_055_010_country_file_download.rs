//! TC-055-010 'The CountryFile taken or refused from its download', verifying CL-055-06.
//!
//! Base run: the operator's UpdateCountryFile, answered by a download of status 200 whose body
//! reads as a CountryFile, before CountryFileQuery::answerMaxSeconds pass. The TestFake of
//! country-files.com records the query; the TestFake of the clock's TwinPart lets the timer of
//! the query elapse.

mod common;

use common::*;
use wsjt_rust_settings::*;

fn update() -> SettingsRequest {
    SettingsRequest::UpdateCountryFile(UpdateCountryFile)
}

/// The operator's UpdateCountryFile; its query.
fn ask(bench: &mut Bench) -> CountryFileQuery {
    bench.send(op(), update());
    let queries = bench.country_file_queries();
    queries.last().cloned().expect("a CountryFileQuery")
}

#[track_caller]
fn assert_download_failed(answer: &SettingsAnswer, detail: &str) {
    let f = failed(answer);
    assert_eq!(
        (f.reason, f.detail.as_deref()),
        (SettingsFailure::DownloadFailed, Some(detail))
    );
}

// Proves: TC-055-010-P
#[test]
fn fetched_file_is_kept_and_in_use_for_every_reader() {
    let mut bench = Bench::new();
    assert!(
        bench.country_file_queries().is_empty(),
        "none sent by themselves"
    );
    let query = ask(&mut bench);
    assert_eq!(
        bench.country_file_queries().len(),
        1,
        "one query for the request"
    );
    assert_eq!(query.source_url, CountryFileQuery::SOURCE_URL);
    assert_eq!(
        query.answer_max_seconds,
        CountryFileQuery::ANSWER_MAX_SECONDS
    );
    assert_eq!(bench.last_timer().1, CountryFileQuery::ANSWER_MAX_SECONDS);
    bench.settings.country_file_download(CountryFileDownload {
        query: query.query,
        status: Some(200),
        body: Some(AnswerBody {
            bytes: CTY_TEXT.as_bytes().to_vec(),
        }),
    });
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &update()));
    let v = bench.values();
    assert_eq!(v.country_file_status.source, CountryFileSource::Fetched);
    assert_eq!(v.country_file_status.version.as_deref(), Some(CTY_VERSION));
    let hb0 = dxcc_entity_of("HB0XYZ", &v.country_file_in_use).unwrap();
    assert_eq!(hb0.cq_zone, 15);
    let next = bench.restart();
    assert_eq!(
        next.values().country_file_in_use,
        v.country_file_in_use,
        "kept"
    );
    assert!(next.country_file_queries().is_empty(), "a start sends none");
}

// Proves: TC-055-010-N
#[test]
fn failed_download_gives_the_first_detail_that_holds_and_changes_nothing() {
    let mut bench = Bench::new();
    let bad_utf8: &[u8] = &[0x48, 0x42, 0xff, 0xfe];
    let text = CTY_TEXT.as_bytes();
    let rows: [DownloadRow; 9] = [
        (None, None, "no connection"),
        (None, Some(text), "no status line"),
        (None, Some(bad_utf8), "no status line"),
        (Some(404), Some(text), "status 404"),
        (Some(301), Some(text), "status 301"),
        (Some(404), None, "status 404"),
        (Some(500), Some(bad_utf8), "status 500"),
        (Some(200), None, "no body"),
        (Some(200), Some(bad_utf8), "not UTF-8"),
    ];
    let before = bench.values();
    for (status, body, detail) in rows {
        let answer = bench.fetch_country_file(status, body);
        assert_download_failed(&answer, detail);
        assert_eq!(bench.values(), before, "{detail}");
    }
}

// Proves: TC-055-010-E
#[test]
fn download_before_the_limit_is_taken_and_none_after_it() {
    // Just before the limit: the timer has not elapsed.
    let mut bench = Bench::new();
    let query = ask(&mut bench);
    let (timer, seconds) = bench.last_timer();
    assert_eq!(seconds, CountryFileQuery::ANSWER_MAX_SECONDS);
    bench.country_file_download(query.query, Some(200), Some(CTY_TEXT.as_bytes()));
    assert_taken(&bench.answer_since(0, op(), &update()));
    // Its timer elapsing later changes nothing.
    let n = bench.answer_count();
    bench.elapse(timer);
    assert_eq!(bench.answer_count(), n);
    assert_eq!(
        bench.values().country_file_status.source,
        CountryFileSource::Fetched
    );
}

// Proves: TC-055-010-N
#[test]
fn no_answer_before_the_limit_fails_and_a_late_country_file_download_is_not_taken() {
    let mut bench = Bench::new();
    let before = bench.values();
    let query = ask(&mut bench);
    let (timer, _) = bench.last_timer();
    bench.elapse(timer);
    assert_download_failed(&bench.answer_since(0, op(), &update()), "no answer");
    let n = bench.answer_count();
    let steps = bench.steps().len();
    bench.country_file_download(query.query, Some(200), Some(CTY_TEXT.as_bytes()));
    assert_eq!(bench.answer_count(), n, "it answers no request");
    assert_eq!(bench.steps().len(), steps, "it is not kept");
    assert_eq!(bench.values(), before, "it is not the file in use");
}

// Proves: TC-055-010-N
#[test]
fn country_file_download_naming_another_query_is_not_taken() {
    let mut bench = Bench::new();
    let query = ask(&mut bench);
    let other = CountryFileQueryId(query.query.0.wrapping_add(1));
    bench.country_file_download(other, Some(200), Some(CTY_TEXT.as_bytes()));
    assert_eq!(bench.answer_count(), 0);
    assert_eq!(
        bench.values().country_file_status.source,
        CountryFileSource::Bundled
    );
    bench.country_file_download(query.query, Some(200), Some(CTY_TEXT.as_bytes()));
    assert_taken(&bench.answer_since(0, op(), &update()));
}

// Proves: TC-055-010-E
#[test]
fn second_request_sends_its_query_once_the_first_is_answered() {
    let mut bench = Bench::new();
    let first = ask(&mut bench);
    bench.send(op(), update());
    assert_eq!(
        bench.country_file_queries().len(),
        1,
        "one query open at a time"
    );
    bench.country_file_download(first.query, Some(404), Some(b"x"));
    let queries = bench.country_file_queries();
    assert_eq!(queries.len(), 2);
    assert_ne!(queries[1].query, first.query, "each query has its identity");
    bench.country_file_download(queries[1].query, Some(200), Some(CTY_TEXT.as_bytes()));
    let answers: Vec<SettingsAnswer> = bench
        .port
        .borrow()
        .answers
        .iter()
        .map(|(_, a)| a.clone())
        .collect();
    assert_eq!(answers.len(), 2);
    assert!(matches!(answers[0], SettingsAnswer::Failed(_)));
    assert!(matches!(answers[1], SettingsAnswer::Taken(_)));
}

// Proves: TC-055-010-N
#[test]
fn text_that_does_not_read_fails_with_the_line_of_its_entity() {
    let hb = |cq: &str, itu: &str, cont: &str, lat: &str, lon: &str, prefix: &str| {
        entity_line("Switzerland", cq, itu, cont, lat, lon, prefix)
    };
    let good = (
        entity_line("Testland", "14", "28", "EU", "46.00", "-8.00", "TL"),
        "TL",
    );
    let rows: Vec<(String, &str)> = vec![
        (
            cty(&[(hb("41", "28", "EU", "46.87", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("x", "28", "EU", "46.87", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("-1", "28", "EU", "46.87", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("14", "91", "EU", "46.87", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("14", "28", "XX", "46.87", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("14", "28", "EU", "north", "-8.12", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("14", "28", "EU", "46.87", "", "HB"), "HB")]),
            "line 1",
        ),
        (
            cty(&[(hb("14", "28", "EU", "46.87", "-8.12", ""), "HB")]),
            "line 1",
        ),
        (
            cty(&[
                good.clone(),
                (hb("14", "28", "EU", "46.87", "-8.12", "HB"), "HB,HB0(41)"),
            ]),
            "line 3",
        ),
        (
            cty(&[
                good.clone(),
                (hb("14", "28", "EU", "46.87", "-8.12", "HB"), "HB,HB0[91]"),
            ]),
            "line 3",
        ),
        (
            cty(&[
                good.clone(),
                (hb("14", "28", "EU", "46.87", "-8.12", "HB"), "HB,HB0<x/1>"),
            ]),
            "line 3",
        ),
        (
            cty(&[
                good.clone(),
                (hb("14", "28", "EU", "46.87", "-8.12", "HB"), "HB,HB0~x~"),
            ]),
            "line 3",
        ),
        (
            cty(&[
                (hb("41", "28", "EU", "46.87", "-8.12", "HB"), "HB"),
                (hb("14", "91", "EU", "1", "1", "HB"), "HB"),
            ]),
            "line 1",
        ),
        (
            format!(
                "{}    HB,HB0\n",
                hb("14", "28", "EU", "46.87", "-8.12", "HB")
            ),
            "line 1",
        ),
        ("no entity here\nnone at all\n".to_string(), "line 1"),
        (String::new(), "line 1"),
        (
            cty(&[(
                entity_line(&"N".repeat(41), "14", "28", "EU", "1", "1", "NN"),
                "NN",
            )]),
            "line 1",
        ),
    ];
    let mut bench = Bench::new();
    let before = bench.values();
    for (text, detail) in rows {
        let f = failed(&bench.fetch_country_file(Some(200), Some(text.as_bytes())));
        assert_eq!(
            (f.reason, f.detail.as_deref()),
            (SettingsFailure::InvalidCountryFile, Some(detail)),
            "{text:?}"
        );
        assert_eq!(bench.values(), before);
    }
}

// Proves: TC-055-010-E
#[test]
fn values_at_the_edges_of_their_rules_read() {
    let rows = [
        entity_line("Edge", "0", "0", "EU", "46.87", "-8.12", "E1"),
        entity_line("Edge", "40", "90", "AN", "-999", "999", "E1"),
        entity_line(&"N".repeat(40), "14", "28", "EU", "1", "1", "E1"),
    ];
    let mut bench = Bench::new();
    for line in rows {
        let text = cty(&[(line.clone(), "E1")]);
        assert_taken(&bench.fetch_country_file(Some(200), Some(text.as_bytes())));
        assert_eq!(
            bench.values().country_file_status.source,
            CountryFileSource::Fetched,
            "{line}"
        );
    }
}

// Proves: TC-055-010-N
#[test]
fn file_that_cannot_be_kept_fails_and_leaves_the_file_in_use() {
    let mut bench = Bench::new();
    let before = bench.values();
    bench.fail_keepings();
    let f = failed(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
}

// Proves: TC-055-010-N
#[test]
fn failed_fetch_leaves_the_kept_file_in_use() {
    let mut bench = Bench::new();
    assert_taken(&bench.fetch_country_file(Some(200), Some(CTY_TEXT.as_bytes())));
    let kept = bench.values();
    assert_download_failed(
        &bench.fetch_country_file(Some(503), Some(b"busy")),
        "status 503",
    );
    assert_eq!(bench.values(), kept);
    assert_eq!(
        bench.restart().values().country_file_in_use,
        kept.country_file_in_use
    );
}

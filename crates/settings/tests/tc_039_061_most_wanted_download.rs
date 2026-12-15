//! TC-039-061 'The MostWantedList taken or refused from its download', verifying CL-039-30.
//!
//! Base run: the operator's UpdateMostWanted, answered by a download of status 200 whose body
//! is a Most Wanted list, before MostWantedQuery::answerMaxSeconds pass. The TestFake of Club
//! Log records the query; the TestFake of the clock's TwinPart lets the query's timer elapse.

mod common;

use common::*;
use wstx_settings::*;

fn update() -> SettingsRequest {
    SettingsRequest::UpdateMostWanted(UpdateMostWanted)
}

fn ask(bench: &mut Bench) -> MostWantedQuery {
    bench.send(op(), update());
    bench
        .most_wanted_queries()
        .last()
        .cloned()
        .expect("a MostWantedQuery")
}

fn rows(pairs: &[(i64, i64)]) -> Vec<MostWantedRow> {
    pairs
        .iter()
        .map(|&(r, a)| MostWantedRow {
            most_wanted_rank: r,
            adif_number: a,
        })
        .collect()
}

#[track_caller]
fn assert_download_failed(answer: &SettingsAnswer, detail: &str) {
    let f = failed(answer);
    assert_eq!(
        (f.reason, f.detail.as_deref()),
        (SettingsFailure::DownloadFailed, Some(detail))
    );
}

const NOT_A_LIST: &str = "the reply is not a Most Wanted list";

// Proves: TC-039-061-P
#[test]
fn list_taken_is_kept_with_its_date_and_in_use() {
    let mut bench = Bench::new();
    assert!(
        bench.most_wanted_queries().is_empty(),
        "none sent by themselves"
    );
    let query = ask(&mut bench);
    assert_eq!(bench.most_wanted_queries().len(), 1);
    assert_eq!(query.source_url, MostWantedQuery::SOURCE_URL);
    assert_eq!(
        query.answer_max_seconds,
        MostWantedQuery::ANSWER_MAX_SECONDS
    );
    assert_eq!(bench.last_timer().1, MostWantedQuery::ANSWER_MAX_SECONDS);
    let switzerland = dxcc_number("Switzerland").unwrap();
    let body = format!(r#"{{"2":"{switzerland}","1":246,"3":"9999"}}"#);
    bench.settings.most_wanted_download(MostWantedDownload {
        query: query.query,
        status: Some(200),
        body: Some(AnswerBody {
            bytes: body.into_bytes(),
        }),
    });
    assert_eq!(bench.answer_count(), 0, "answered only once kept");
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &update()));
    let list = bench
        .values()
        .most_wanted_list_in_use
        .expect("the list in use");
    assert_eq!(list.date, T0_DATE);
    assert_eq!(
        list.rows,
        rows(&[(1, 246), (2, switzerland), (3, 9999)]),
        "in the order of their rank"
    );
    let in_table = |n: i64| dxcc_numbers().iter().any(|(_, x)| *x == n);
    let unmapped = [246, switzerland, 9999]
        .iter()
        .filter(|n| !in_table(**n))
        .count() as i64;
    assert_eq!(list.unmapped, unmapped);
    assert!(!in_table(9999), "9999 is no number of DXCCEntityNumbers");
    let next = bench.restart();
    assert_eq!(next.values().most_wanted_list_in_use, Some(list), "kept");
    assert!(next.most_wanted_queries().is_empty(), "a start sends none");
}

// Proves: TC-039-061-E
#[test]
fn date_is_the_utc_date_of_the_shack_time_when_taken() {
    let mut bench = Bench::new();
    let midnight = T0 - T0 % DAY_MS + DAY_MS;
    let body = most_wanted_json(&[(1, 246)]);
    bench.set_time(midnight - 1);
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(body.as_bytes())));
    assert_eq!(
        bench.values().most_wanted_list_in_use.unwrap().date,
        T0_DATE
    );
    bench.set_time(midnight);
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(body.as_bytes())));
    assert_eq!(
        bench.values().most_wanted_list_in_use.unwrap().date,
        "2026-12-15"
    );
}

// Proves: TC-039-061-E
#[test]
fn rank_and_number_at_the_edges_of_their_rules_are_taken() {
    let mut bench = Bench::new();
    let body = r#"{"1":"1","7":9999}"#;
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(body.as_bytes())));
    assert_eq!(
        bench.values().most_wanted_list_in_use.unwrap().rows,
        rows(&[(1, 1), (7, 9999)])
    );
}

// Proves: TC-039-061-N
#[test]
fn reply_that_is_no_list_fails_and_leaves_the_list_in_use() {
    let mut bench = Bench::new();
    assert_taken(
        &bench.fetch_most_wanted(Some(200), Some(most_wanted_json(&[(1, 246)]).as_bytes())),
    );
    let before = bench.values();
    let bodies: [&[u8]; 13] = [
        b"{}",
        b"[]",
        b"[246]",
        b"not json",
        br#"{"1":"246","1":"518"}"#,
        br#"{"1":"246","2":"246"}"#,
        br#"{"0":"246"}"#,
        br#"{"x":"246"}"#,
        br#"{"1":"0"}"#,
        br#"{"1":"10000"}"#,
        br#"{"1":"two"}"#,
        br#"{"1":2.5}"#,
        &[0x7b, 0x22, 0x31, 0x22, 0x3a, 0xff, 0x7d],
    ];
    for body in bodies {
        let answer = bench.fetch_most_wanted(Some(200), Some(body));
        assert_download_failed(&answer, NOT_A_LIST);
        assert_eq!(bench.values(), before, "{}", String::from_utf8_lossy(body));
    }
}

// Proves: TC-039-061-E
#[test]
fn rank_or_number_not_written_as_plain_decimal_digits_makes_no_list() {
    let mut bench = Bench::new();
    assert_taken(&bench.fetch_most_wanted(Some(200), Some(br#"{"1":3,"2":"4"}"#)));
    let before = bench.values();
    let bodies: [&[u8]; 9] = [
        br#"{"1":3.0}"#,
        br#"{"1":3e0}"#,
        br#"{"1":"03"}"#,
        br#"{"1":"+3"}"#,
        br#"{"1":"3.0"}"#,
        br#"{"1":-3}"#,
        br#"{"01":"3"}"#,
        br#"{"+1":"3"}"#,
        br#"{"1.0":"3"}"#,
    ];
    for body in bodies {
        let answer = bench.fetch_most_wanted(Some(200), Some(body));
        assert_download_failed(&answer, NOT_A_LIST);
        assert_eq!(bench.values(), before, "{}", String::from_utf8_lossy(body));
    }
}

// Proves: TC-039-061-N
#[test]
fn failed_download_gives_the_first_detail_that_holds() {
    let mut bench = Bench::new();
    let good: &'static [u8] = br#"{"1":"246"}"#;
    let rows: [DownloadRow; 7] = [
        (None, None, "no connection"),
        (None, Some(good), "no status line"),
        (None, Some(b"[]"), "no status line"),
        (Some(404), Some(good), "status 404"),
        (Some(302), Some(good), "status 302"),
        (Some(404), None, "status 404"),
        (Some(200), None, "no body"),
    ];
    for (status, body, detail) in rows {
        assert_download_failed(&bench.fetch_most_wanted(status, body), detail);
        assert!(bench.values().most_wanted_list_in_use.is_none(), "{detail}");
    }
}

// Proves: TC-039-061-E
#[test]
fn download_before_the_limit_is_taken_and_its_late_timer_changes_nothing() {
    let mut bench = Bench::new();
    let query = ask(&mut bench);
    let (timer, seconds) = bench.last_timer();
    assert_eq!(seconds, MostWantedQuery::ANSWER_MAX_SECONDS);
    let body = most_wanted_json(&[(1, 246)]);
    bench.most_wanted_download(query.query, Some(200), Some(body.as_bytes()));
    assert_taken(&bench.answer_since(0, op(), &update()));
    let n = bench.answer_count();
    bench.elapse(timer);
    assert_eq!(bench.answer_count(), n);
    assert!(bench.values().most_wanted_list_in_use.is_some());
}

// Proves: TC-039-061-N
#[test]
fn no_answer_before_the_limit_fails_and_a_late_download_is_not_taken() {
    let mut bench = Bench::new();
    let query = ask(&mut bench);
    let (timer, _) = bench.last_timer();
    bench.elapse(timer);
    assert_download_failed(&bench.answer_since(0, op(), &update()), "no answer");
    let (n, steps) = (bench.answer_count(), bench.steps().len());
    let body = most_wanted_json(&[(1, 246)]);
    bench.most_wanted_download(query.query, Some(200), Some(body.as_bytes()));
    assert_eq!(bench.answer_count(), n, "it answers no request");
    assert_eq!(bench.steps().len(), steps, "it is not kept");
    assert!(
        bench.values().most_wanted_list_in_use.is_none(),
        "it is not the list in use"
    );
}

// Proves: TC-039-061-N
#[test]
fn download_naming_another_query_is_not_taken() {
    let mut bench = Bench::new();
    let query = ask(&mut bench);
    let other = MostWantedQueryId(query.query.0.wrapping_add(1));
    let body = most_wanted_json(&[(1, 246)]);
    bench.most_wanted_download(other, Some(200), Some(body.as_bytes()));
    assert_eq!(bench.answer_count(), 0);
    assert!(bench.values().most_wanted_list_in_use.is_none());
}

// Proves: TC-039-061-N
#[test]
fn list_that_cannot_be_kept_fails_and_leaves_the_kept_list() {
    let mut bench = Bench::new();
    assert_taken(
        &bench.fetch_most_wanted(Some(200), Some(most_wanted_json(&[(1, 246)]).as_bytes())),
    );
    let before = bench.values();
    bench.fail_keepings();
    let f =
        failed(&bench.fetch_most_wanted(Some(200), Some(most_wanted_json(&[(1, 518)]).as_bytes())));
    assert_eq!(f.reason, SettingsFailure::StorageUnavailable);
    assert_eq!(bench.values(), before);
}

// Proves: TC-039-061-P
#[test]
fn attribution_stands_with_a_list_and_without_one() {
    let mut bench = Bench::new();
    assert_eq!(
        bench.values().most_wanted_attribution,
        ShackSettings::MOST_WANTED_ATTRIBUTION
    );
    assert_taken(
        &bench.fetch_most_wanted(Some(200), Some(most_wanted_json(&[(1, 246)]).as_bytes())),
    );
    assert_eq!(
        bench.values().most_wanted_attribution,
        ShackSettings::MOST_WANTED_ATTRIBUTION
    );
}

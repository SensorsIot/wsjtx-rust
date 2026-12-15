//! The VerificationCases at CaseLevel 3 against the real Club Log and country-files.com:
//! TC-039-055 'The MostWantedList fetched from Club Log' (CL-039-30) and TC-055-009 'The
//! CountryFile fetched from country-files.com' (CL-055-06).
//!
//! They run only on request (`cargo test -p wstx-settings --test live_services -- --ignored`),
//! never in the gate's run: they reach two web services outside the factory, read-only. The
//! choice between this and a run in every gate stands open with the principal on #423.
//!
//! The ModuleAPI of the settings ends at the CodeSeams of mostWantedListPort and
//! countryFilePort; it holds no HTTP client. Each test fills that seam with curl, which sends
//! the query the settings sent to its sourceUrl within its answerMaxSeconds and gives the
//! settings the real status and body. What it proves: the settings' query names the real
//! service, and the settings take the real service's answer as the SysmlModel says. What it
//! does not prove: the product's own HTTP client, which the ModuleAPI does not hold.

mod common;

use std::process::Command;

use common::*;
use wstx_settings::*;

/// One GET by curl, no redirect followed: (status, body); (None, None) without an answer.
fn http_get(url: &str, max_seconds: i64) -> (Option<i64>, Option<Vec<u8>>) {
    let out = Command::new("curl")
        .args([
            "--silent",
            "--max-time",
            &max_seconds.to_string(),
            "--write-out",
            "\n%{http_code}",
            url,
        ])
        .output()
        .expect("curl runs");
    let text = out.stdout;
    let split = text
        .iter()
        .rposition(|b| *b == b'\n')
        .expect("the status line of curl");
    let code: i64 = String::from_utf8_lossy(&text[split + 1..])
        .trim()
        .parse()
        .unwrap_or(0);
    if code == 0 {
        return (None, None);
    }
    (Some(code), Some(text[..split].to_vec()))
}

// Proves: TC-039-055-P
#[test]
#[ignore = "reaches the live Club Log or country-files.com; run on request only (#423)"]
fn most_wanted_list_is_fetched_from_club_log_and_taken() {
    let mut bench = Bench::new();
    let request = SettingsRequest::UpdateMostWanted(UpdateMostWanted);
    bench.send(op(), request.clone());
    let queries = bench.most_wanted_queries();
    assert_eq!(queries.len(), 1);
    let query = queries[0].clone();
    assert_eq!(query.source_url, MostWantedQuery::SOURCE_URL);
    let (status, body) = http_get(&query.source_url, query.answer_max_seconds);
    eprintln!(
        "Club Log: status {status:?}, {} bytes",
        body.as_ref().map_or(0, |b| b.len())
    );
    bench.most_wanted_download(query.query, status, body.as_deref());
    let answer = bench.answer_since(0, op(), &request);
    assert_taken(&answer);
    let list = bench
        .values()
        .most_wanted_list_in_use
        .expect("the list in use");
    assert!(
        list.rows.len() > 100,
        "Club Log's list has its rows: {}",
        list.rows.len()
    );
    assert_eq!(list.rows[0].most_wanted_rank, 1);
    assert!(list
        .rows
        .windows(2)
        .all(|w| w[0].most_wanted_rank < w[1].most_wanted_rank));
    assert_eq!(list.date, T0_DATE);
    assert!(list.unmapped < list.rows.len() as i64);
}

// Proves: TC-055-009-P
#[test]
#[ignore = "reaches the live Club Log or country-files.com; run on request only (#423)"]
fn country_file_is_fetched_from_country_files_and_in_use() {
    let mut bench = Bench::new();
    let request = SettingsRequest::UpdateCountryFile(UpdateCountryFile);
    bench.send(op(), request.clone());
    let queries = bench.country_file_queries();
    assert_eq!(queries.len(), 1);
    let query = queries[0].clone();
    assert_eq!(query.source_url, CountryFileQuery::SOURCE_URL);
    let (status, body) = http_get(&query.source_url, query.answer_max_seconds);
    eprintln!(
        "country-files.com: status {status:?}, {} bytes",
        body.as_ref().map_or(0, |b| b.len())
    );
    bench.country_file_download(query.query, status, body.as_deref());
    let answer = bench.answer_since(0, op(), &request);
    assert_taken(&answer);
    let v = bench.values();
    let status = v.country_file_status;
    assert_eq!(status.source, CountryFileSource::Fetched);
    let version = status.version.expect("a version entry");
    assert!(
        version.as_str() >= CountryFile::BUNDLED_VERSION,
        "newer than the bundled: {version}"
    );
    assert!(
        status.dxcc_entity_count > 300,
        "{}",
        status.dxcc_entity_count
    );
    let hb = dxcc_entity_of("HB9BLA", &v.country_file_in_use).expect("an entity");
    assert_eq!(hb.name, "Switzerland");
    assert_eq!(hb.dxcc_number, dxcc_number("Switzerland"));
}

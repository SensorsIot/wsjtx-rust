//! The ignored VerificationCases against the real Club Log and country-files.com:
//! TC-039-055 'The MostWantedList fetched from Club Log' (CL-039-30) and TC-055-009 'The
//! CountryFile fetched from country-files.com' (CL-055-06).
//!
//! They run in the TestSuite settings-live, wherever a change selects it (`gate.py --suite
//! settings-live --device live-service`), never in the gate's own run: they reach two web services
//! outside the factory, read-only.
//!
//! The product's own fillers, HttpMostWantedList and HttpCountryFile, fill mostWantedListPort
//! and countryFilePort: the settings' query goes out through them to the real service, and the
//! download they give comes back to the settings. The time the settings wait is the real one.

mod common;

use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use common::*;
use wsjt_rust_settings::*;

/// The download that comes before the settings give up the query.
fn before_the_limit<T>(downloads: &Receiver<T>, max_seconds: i64) -> T {
    let asked = Instant::now();
    let limit = Duration::from_secs(max_seconds as u64);
    let download = downloads
        .recv_timeout(limit)
        .unwrap_or_else(|e| panic!("no answer before {max_seconds} s pass: {e}"));
    eprintln!("answered after {:?}", asked.elapsed());
    download
}

// A change at Club Log must be caught before it leaves operators without current DXCC ranks.
// Proves: TC-039-055
#[test]
#[ignore = "reaches the live Club Log; runs in the TestSuite settings-live"]
fn most_wanted_list_is_fetched_from_club_log_and_taken() {
    let (sender, downloads) = channel();
    let storage = StorageState::with_first_values();
    let mut bench = Bench::start_filled(Setup::default(), storage, |seams| {
        seams.most_wanted_list = Box::new(HttpMostWantedList::new(sender))
    });
    let request = SettingsRequest::UpdateMostWanted(UpdateMostWanted);
    bench.send(op(), request.clone());
    let download = before_the_limit(&downloads, MostWantedQuery::ANSWER_MAX_SECONDS);
    eprintln!(
        "Club Log: status {:?}, {:?} bytes",
        download.status,
        download.body.as_ref().map(|b| b.bytes.len())
    );
    bench.settings.most_wanted_download(download);
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &request));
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
}

// A change at country-files.com must be caught before the OwnStations lose callsign lookup.
// Proves: TC-055-009
#[test]
#[ignore = "reaches the live country-files.com; runs in the TestSuite settings-live"]
fn country_file_is_fetched_from_country_files_and_in_use() {
    let (sender, downloads) = channel();
    let storage = StorageState::with_first_values();
    let mut bench = Bench::start_filled(Setup::default(), storage, |seams| {
        seams.country_file = Box::new(HttpCountryFile::new(sender))
    });
    let request = SettingsRequest::UpdateCountryFile(UpdateCountryFile);
    bench.send(op(), request.clone());
    let download = before_the_limit(&downloads, CountryFileQuery::ANSWER_MAX_SECONDS);
    eprintln!(
        "country-files.com: status {:?}, {:?} bytes",
        download.status,
        download.body.as_ref().map(|b| b.bytes.len())
    );
    bench.settings.country_file_download(download);
    bench.finish_keepings();
    assert_taken(&bench.answer_since(0, op(), &request));
    let v = bench.values();
    let status = v.country_file_status;
    assert_eq!(status.source, CountryFileSource::Fetched);
    let version = status.version.expect("a version entry");
    assert!(
        version.as_str() >= CountryFile::BUNDLED_VERSION,
        "not older than the bundled: {version}"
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

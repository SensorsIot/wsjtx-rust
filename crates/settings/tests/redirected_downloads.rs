//! A redirect a server sends to the settings' query: TC-039-061 'The MostWantedList taken or
//! refused from its download' (CL-039-30) and TC-055-010 'The CountryFile taken or refused from
//! its download' (CL-055-06).
//!
//! The product's own fillers, HttpMostWantedList and HttpCountryFile, carry the query. The
//! settings always ask the real service, so a TestFake between them and the filler puts the
//! address of a server of the test, on 127.0.0.1, in the query's place. The page the redirect
//! names would be taken: each test shows that first, by asking for it directly.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use common::*;
use wstx_settings::*;

/// The statuses of RFC 9110 (15.4) whose Location a client may follow by itself to the answer.
const REDIRECTS: [i64; 5] = [301, 302, 303, 307, 308];

/// Gives the settings' query to the product's filler with another address.
struct AtAddress<F> {
    filler: F,
    address: String,
}

impl MostWantedListSeam for AtAddress<HttpMostWantedList> {
    fn most_wanted_query(&mut self, mut query: MostWantedQuery) {
        query.source_url = self.address.clone();
        self.filler.most_wanted_query(query);
    }
}

impl CountryFileSeam for AtAddress<HttpCountryFile> {
    fn country_file_query(&mut self, mut query: CountryFileQuery) {
        query.source_url = self.address.clone();
        self.filler.country_file_query(query);
    }
}

/// The filler's download. The time beyond `max_seconds` protects against hanging only.
fn next_download<T>(downloads: &Receiver<T>, max_seconds: i64) -> T {
    downloads
        .recv_timeout(Duration::from_secs(max_seconds as u64 + 30))
        .expect("a download")
}

/// The settings' answer to UpdateMostWanted with its query sent to `address`, and the download
/// the filler gave.
fn update_most_wanted_at(address: String) -> (SettingsAnswer, MostWantedDownload) {
    let (sender, downloads) = channel();
    let storage = Rc::new(RefCell::new(StorageState::default()));
    let mut bench = Bench::start_filled(Setup::default(), storage, |seams| {
        seams.most_wanted_list = Box::new(AtAddress {
            filler: HttpMostWantedList::new(sender),
            address,
        })
    });
    let request = SettingsRequest::UpdateMostWanted(UpdateMostWanted);
    bench.send(op(), request.clone());
    let download = next_download(&downloads, MostWantedQuery::ANSWER_MAX_SECONDS);
    bench.settings.most_wanted_download(download.clone());
    bench.finish_keepings();
    (bench.answer_since(0, op(), &request), download)
}

/// The settings' answer to UpdateCountryFile with its query sent to `address`, and the download
/// the filler gave.
fn update_country_file_at(address: String) -> (SettingsAnswer, CountryFileDownload) {
    let (sender, downloads) = channel();
    let storage = Rc::new(RefCell::new(StorageState::default()));
    let mut bench = Bench::start_filled(Setup::default(), storage, |seams| {
        seams.country_file = Box::new(AtAddress {
            filler: HttpCountryFile::new(sender),
            address,
        })
    });
    let request = SettingsRequest::UpdateCountryFile(UpdateCountryFile);
    bench.send(op(), request.clone());
    let download = next_download(&downloads, CountryFileQuery::ANSWER_MAX_SECONDS);
    bench.settings.country_file_download(download.clone());
    bench.finish_keepings();
    (bench.answer_since(0, op(), &request), download)
}

/// The redirect itself came as the download, the address it names was not asked, and the
/// request failed with its status.
#[track_caller]
fn assert_redirect_fails(
    server: &RedirectingServer,
    redirect: i64,
    answer: &SettingsAnswer,
    status: Option<i64>,
    body: Option<AnswerBody>,
) {
    assert_eq!(
        (status, body.map(|b| b.bytes)),
        (Some(redirect), Some(REDIRECT_BODY.as_bytes().to_vec())),
        "the redirect is the download"
    );
    assert_eq!(
        server.take_asked(),
        [format!("/{redirect}")],
        "the address the redirect names is not asked"
    );
    let f = failed(answer);
    assert_eq!(
        (f.reason, f.detail),
        (
            SettingsFailure::DownloadFailed,
            Some(format!("status {redirect}"))
        )
    );
}

// Proves: TC-039-061-N
#[test]
fn most_wanted_redirect_fails_with_its_status_and_its_address_is_not_asked() {
    let server = RedirectingServer::start(&most_wanted_json(&[(1, 246)]));
    assert_taken(&update_most_wanted_at(server.url("/moved")).0);
    assert_eq!(server.take_asked(), ["/moved"]);
    for redirect in REDIRECTS {
        let (answer, download) = update_most_wanted_at(server.url(&format!("/{redirect}")));
        assert_redirect_fails(&server, redirect, &answer, download.status, download.body);
    }
}

// Proves: TC-055-010-N
#[test]
fn country_file_redirect_fails_with_its_status_and_its_address_is_not_asked() {
    let server = RedirectingServer::start(CTY_TEXT);
    assert_taken(&update_country_file_at(server.url("/moved")).0);
    assert_eq!(server.take_asked(), ["/moved"]);
    for redirect in REDIRECTS {
        let (answer, download) = update_country_file_at(server.url(&format!("/{redirect}")));
        assert_redirect_fails(&server, redirect, &answer, download.status, download.body);
    }
}

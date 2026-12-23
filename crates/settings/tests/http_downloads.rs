//! What a server answers to the settings' query, a redirect and the longest body: TC-039-061 'The
//! MostWantedList taken or refused from its download' (CL-039-30) and TC-055-010 'The CountryFile
//! taken or refused from its download' (CL-055-06).
//!
//! The product's own fillers, HttpMostWantedList and HttpCountryFile, carry the query. The
//! settings always ask the real service, so a TestFake between them and the filler puts the
//! address of a server of the test, on 127.0.0.1, in the query's place. The page a redirect
//! names would be taken: its test shows that first, by asking for it directly.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use common::*;
use wsjt_rust_settings::*;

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

/// A body of this many bytes: `text` with blanks after it.
fn body_of(text: &str, length: usize) -> Vec<u8> {
    assert!(text.len() <= length);
    let mut body = text.as_bytes().to_vec();
    body.resize(length, b' ');
    body
}

/// A server whose answer at the path /<length> has the body of `text` of that length.
fn serve_lengths(end: BodyEnd, text: &str) -> String {
    let text = text.to_owned();
    serve(move |_, path| {
        let length = path[1..].parse().expect("a length");
        answer_with(end, &body_of(&text, length))
    })
}

/// The download of a body of the most bytes is whole, and one byte more counts as broken off;
/// the settings answer as to every such download.
fn assert_longest_body(text: &str, update_at: impl Fn(String) -> Update) {
    for end in [BodyEnd::ContentLength, BodyEnd::Closed, BodyEnd::Chunked] {
        let address = serve_lengths(end, text);
        let most = answer_body_max_bytes(end);

        let (answer, status, body) = update_at(format!("{address}/{most}"));
        assert_eq!(status, Some(200), "{end:?}");
        assert_whole(body, &body_of(text, most), &format!("{end:?}"));
        assert_taken(&answer);

        let (answer, status, body) = update_at(format!("{address}/{}", most + 1));
        assert_eq!(status, Some(200), "{end:?}");
        assert!(body.is_none(), "{end:?}: broken off");
        assert_eq!(download_failure(&answer), "no body", "{end:?}");
    }
}

/// The same for an answer without a status line, whose most bytes are fewer, with a line end in
/// it and without one. One far longer without a line end, which curl itself gives up, counts as
/// broken off too.
fn assert_longest_body_without_a_status_line(text: &str, update_at: impl Fn(String) -> Update) {
    let end = BodyEnd::ClosedWithoutStatusLine;
    let most = answer_body_max_bytes(end);
    let far_longer = 1 << 20;
    assert!(far_longer > most + 1);
    let one_line = text.replace(['\r', '\n'], "");
    assert!(text.contains('\n'));
    for (text, longer) in [
        (text, vec![most + 1]),
        (one_line.as_str(), vec![most + 1, far_longer]),
    ] {
        let address = serve_lengths(end, text);
        let row = format!("line end: {}", text.contains('\n'));

        let (answer, status, body) = update_at(format!("{address}/{most}"));
        assert_eq!(status, None, "{row}");
        assert_whole(body, &body_of(text, most), &row);
        assert_eq!(download_failure(&answer), "no status line", "{row}");

        for length in longer {
            let (answer, status, body) = update_at(format!("{address}/{length}"));
            assert_eq!(status, None, "{row}, {length}");
            assert!(body.is_none(), "{row}, {length}: broken off");
            assert_eq!(
                download_failure(&answer),
                "no connection",
                "{row}, {length}"
            );
        }
    }
}

/// The bytes that came are those sent; a failure does not print them.
#[track_caller]
fn assert_whole(body: Option<AnswerBody>, sent: &[u8], row: &str) {
    let came = body.unwrap_or_else(|| panic!("{row}: whole")).bytes;
    assert_eq!(came.len(), sent.len(), "{row}");
    assert!(came == sent, "{row}: the bytes that came");
}

/// The settings' answer, and the status and the body of the download it came from.
type Update = (SettingsAnswer, Option<i64>, Option<AnswerBody>);

/// The detail of a downloadFailed.
#[track_caller]
fn download_failure(answer: &SettingsAnswer) -> String {
    let f = failed(answer);
    assert_eq!(f.reason, SettingsFailure::DownloadFailed);
    f.detail.expect("a detail")
}

// Proves: TC-039-061-E
#[test]
fn most_wanted_body_of_the_most_bytes_is_taken_whole_and_one_byte_more_counts_as_broken_off() {
    let text = most_wanted_json(&[(1, 246)]) + "\n";
    assert_longest_body(&text, |address| {
        let (answer, download) = update_most_wanted_at(address);
        (answer, download.status, download.body)
    });
}

// Proves: TC-039-061-E
#[test]
fn most_wanted_without_a_status_line_comes_whole_up_to_its_most_bytes_and_a_longer_one_broken_off()
{
    let text = most_wanted_json(&[(1, 246)]) + "\n";
    assert_longest_body_without_a_status_line(&text, |address| {
        let (answer, download) = update_most_wanted_at(address);
        (answer, download.status, download.body)
    });
}

// Proves: TC-055-010-E
#[test]
fn country_file_without_a_status_line_comes_whole_up_to_its_most_bytes_and_a_longer_one_broken_off()
{
    assert_longest_body_without_a_status_line(CTY_TEXT, |address| {
        let (answer, download) = update_country_file_at(address);
        (answer, download.status, download.body)
    });
}

// Proves: TC-055-010-E
#[test]
fn country_file_body_of_the_most_bytes_is_taken_whole_and_one_byte_more_counts_as_broken_off() {
    assert_longest_body(CTY_TEXT, |address| {
        let (answer, download) = update_country_file_at(address);
        (answer, download.status, download.body)
    });
}

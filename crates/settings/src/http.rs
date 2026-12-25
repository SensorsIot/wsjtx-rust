//! WsjtRustCarriers::HTTP as the settings use it: the fillers of MostWantedListSeam and
//! CountryFileSeam, which fetch a query's address and give its answer as a download.
//!
//! The PC's own HTTP client, `curl.exe` of Windows, carries each fetch, with TLS where the
//! address is https and its certificate checked against the PC's certificate store.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

use crate::country::{AnswerBody, CountryFileDownload, CountryFileQuery};
use crate::most_wanted::{MostWantedDownload, MostWantedQuery};
use crate::operating_system::NO_WINDOW;
use crate::seams::{CountryFileSeam, MostWantedListSeam};

/// The filler of MostWantedListSeam: each query is fetched on a thread of its own, and its
/// MostWantedDownload goes to `downloads`, for ShackSettings::most_wanted_download.
pub struct HttpMostWantedList {
    downloads: Sender<MostWantedDownload>,
}

impl HttpMostWantedList {
    /// The filler that sends each download to `downloads`.
    pub fn new(downloads: Sender<MostWantedDownload>) -> Self {
        HttpMostWantedList { downloads }
    }
}

impl MostWantedListSeam for HttpMostWantedList {
    fn most_wanted_query(&mut self, query: MostWantedQuery) {
        let downloads = self.downloads.clone();
        spawn_named("most-wanted-download", move || {
            let answer = fetch(&query.source_url, query.answer_max_seconds);
            // The receiver is gone when the shack has ended; the download is then for nobody.
            let _ = downloads.send(MostWantedDownload {
                query: query.query,
                status: answer.status,
                body: answer.body,
            });
        });
    }
}

/// The filler of CountryFileSeam: each query is fetched on a thread of its own, and its
/// CountryFileDownload goes to `downloads`, for ShackSettings::country_file_download.
pub struct HttpCountryFile {
    downloads: Sender<CountryFileDownload>,
}

impl HttpCountryFile {
    /// The filler that sends each download to `downloads`.
    pub fn new(downloads: Sender<CountryFileDownload>) -> Self {
        HttpCountryFile { downloads }
    }
}

impl CountryFileSeam for HttpCountryFile {
    fn country_file_query(&mut self, query: CountryFileQuery) {
        let downloads = self.downloads.clone();
        spawn_named("country-file-download", move || {
            let answer = fetch(&query.source_url, query.answer_max_seconds);
            // The receiver is gone when the shack has ended; the download is then for nobody.
            let _ = downloads.send(CountryFileDownload {
                query: query.query,
                status: answer.status,
                body: answer.body,
            });
        });
    }
}

/// Starts a thread with a name, as `thread::spawn` starts one without.
fn spawn_named<T: Send + 'static>(
    name: &str,
    run: impl FnOnce() -> T + Send + 'static,
) -> thread::JoinHandle<T> {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(run)
        .expect("the PC starts the threads of the program")
}

/// An answer as a download carries it: its status and its body, each where it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) status: Option<i64>,
    pub(crate) body: Option<AnswerBody>,
}

/// The largest body taken; a longer one counts as broken off.
const BODY_MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The largest body of an answer without a status line. It is below the 100 KB at which curl
/// gives up an answer whose first line has no end yet, and then gives none of it.
const BARE_BODY_MAX_BYTES: usize = 64 * 1024;
/// How much longer than a query is open curl waits for its answer: the settings' own timer ends
/// the query first, and what curl then gives is not taken.
const SECONDS_BEYOND_THE_QUERY: i64 = 5;

/// The answer of a GET of `url` itself, a redirect among them, for a query open `max_seconds`.
pub(crate) fn fetch(url: &str, max_seconds: i64) -> Answer {
    let none = Answer {
        status: None,
        body: None,
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return none;
    }
    let child = Command::new(CURL)
        .args(curl_arguments(url, max_seconds))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn();
    let Ok(mut child) = child else {
        return none;
    };
    let mut stderr = child.stderr.take();
    let status_reader = spawn_named("curl-status", move || {
        let mut text = Vec::new();
        if let Some(stderr) = stderr.as_mut() {
            let _ = stderr.read_to_end(&mut text);
        }
        text
    });
    let mut body = Vec::new();
    // One byte more than the most shows that the body is longer; the pipe then closes, and curl
    // ends by itself.
    let read = child.stdout.take().map_or(Ok(0), |out| {
        out.take(BODY_MAX_BYTES + 1).read_to_end(&mut body)
    });
    let exit = child.wait();
    let status_text = status_reader.join().unwrap_or_default();
    match (read, exit) {
        (Ok(_), Ok(exit)) => answer_of(exit.code(), &status_text, body),
        _ => none,
    }
}

/// curl.exe of Windows: Command looks for a bare name in the program's own folder, then in
/// Windows' system folder, and only then in PATH.
const CURL: &str = "curl.exe";

/// The arguments of one fetch: the body to stdout, the status code alone to stderr.
///
/// `--disable` leaves the PC's `.curlrc` unread, which could follow redirects or leave the
/// certificate unchecked; curl takes it as the first argument only.
pub(crate) fn curl_arguments(url: &str, max_seconds: i64) -> Vec<String> {
    vec![
        "--disable".into(),
        "--silent".into(),
        "--globoff".into(),
        "--proto".into(),
        "=http,https".into(),
        "--http0.9".into(),
        "--max-time".into(),
        (max_seconds + SECONDS_BEYOND_THE_QUERY).to_string(),
        "--max-filesize".into(),
        BODY_MAX_BYTES.to_string(),
        "--output".into(),
        "-".into(),
        "--write-out".into(),
        "%{stderr}%{http_code}".into(),
        "--url".into(),
        url.to_owned(),
    ]
}

/// The answer from curl's exit code, the status code it wrote and the bytes of the body:
/// a whole answer gives its status and its body; an answer without a status line, its bytes as
/// the body; an answer that broke off after its status, the status alone; else neither.
pub(crate) fn answer_of(exit_code: Option<i32>, status_text: &[u8], body: Vec<u8>) -> Answer {
    let status = std::str::from_utf8(status_text)
        .ok()
        .map(str::trim)
        .filter(|t| t.len() == 3 && t.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|t| t.parse::<i64>().ok())
        .filter(|&code| code != 0);
    match (exit_code, status) {
        (Some(0), Some(code)) if body.len() as u64 <= BODY_MAX_BYTES => Answer {
            status: Some(code),
            body: Some(AnswerBody { bytes: body }),
        },
        (Some(0), None) if body.len() <= BARE_BODY_MAX_BYTES => Answer {
            status: None,
            body: Some(AnswerBody { bytes: body }),
        },
        (_, status) => Answer { status, body: None },
    }
}

#[cfg(test)]
mod tests;

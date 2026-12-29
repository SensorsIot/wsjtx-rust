//! WsjtRustQSO::FoxVerificationLink: the foxVerification connection over HTTP or HTTPS ('CL-024-07').

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use wsjt_rust_bandpicture::RootCertificate;

use crate::limits::fox_verification_limits;
use crate::port::{FoxVerificationAnswer, FoxVerificationQuery};
use crate::seams::FoxVerificationSeam;

/// The bytes of a body that an answer carries.
const BODY_BYTES: usize = 1024;
/// The most bytes of a line and of all the lines before a body, so that no service can fill the
/// memory.
const LINE_BYTES: u64 = 8192;
const HEAD_LINES: usize = 200;
const REDIRECTS: usize = 10;

/// The filler of FoxVerificationSeam. Each query is carried on a thread of its own.
pub struct FoxVerificationLink {
    user_agent: String,
    tls: Arc<ClientConfig>,
    answered: Sender<FoxVerificationAnswer>,
    answers: Receiver<FoxVerificationAnswer>,
}

impl FoxVerificationLink {
    /// The connection of a program of `program_version`, which its User-Agent names. The chain of
    /// the Fox verifier's certificate ends at one of `accepted_roots`.
    pub fn new(program_version: &str, accepted_roots: Vec<RootCertificate>) -> Self {
        let mut roots = RootCertStore::empty();
        for root in accepted_roots {
            // A root that is no certificate accepts no chain, as if it were not there.
            let _ = roots.add(CertificateDer::from(root.0));
        }
        // WSJT-X FoxVerifier.cpp ignores TLS errors. Require a trusted HTTPS peer so
        // a failed certificate check cannot vouch for a Fox.
        let tls = ClientConfig::builder_with_provider(Arc::new(default_provider()))
            .with_safe_default_protocol_versions()
            .expect("the provider has the cipher suites of the default versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let (answered, answers) = channel();
        Self {
            // WSJT-X sends its version and platform. Identify wsjt-rust as our other
            // requests do so the verifier can tell which client sent this query.
            user_agent: format!(
                "wsjt-rust/{program_version} (+https://github.com/SensorsIot/wsjtx-rust)"
            ),
            tls: Arc::new(tls),
            answered,
            answers,
        }
    }
}

impl FoxVerificationSeam for FoxVerificationLink {
    fn query(&mut self, url: &str, query: FoxVerificationQuery) {
        let address = format!(
            "{}/check/{}/{}/{}.text",
            url.trim().trim_end_matches('/'),
            percent_encoded(&query.fox_callsign),
            query.period_start_utc,
            query.code
        );
        let request = Request {
            user_agent: self.user_agent.clone(),
            tls: Arc::clone(&self.tls),
            deadline: Instant::now()
                + Duration::from_millis(fox_verification_limits::ANSWER_MAX_MS),
        };
        let answered = self.answered.clone();
        // A thread the PC does not give is a query without an answer.
        let _ = thread::Builder::new()
            .name("fox-verification".to_string())
            .spawn(move || {
                let Ok((status, body)) = request.get(&address) else {
                    return;
                };
                if Instant::now() <= request.deadline {
                    // The link is gone when the program ends.
                    let _ = answered.send(FoxVerificationAnswer {
                        query,
                        status,
                        body,
                    });
                }
            });
    }

    fn answers(&mut self) -> Vec<FoxVerificationAnswer> {
        self.answers.try_iter().collect()
    }
}

fn percent_encoded(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn refused(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why)
}

/// The parts of an absolute http or https URL.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Address {
    secure: bool,
    /// The host with its port where one is written, as the header Host has it.
    authority: String,
    host: String,
    port: u16,
    /// The path with the query, from its "/".
    path: String,
}

impl Address {
    fn parse(url: &str) -> Option<Self> {
        // Any other character could end the request line early.
        if !url.bytes().all(|c| c.is_ascii_graphic()) {
            return None;
        }
        let (scheme, rest) = url.split_once("://")?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let rest = rest.split('#').next().unwrap_or_default();
        let (authority, path) = match rest.find(['/', '?']) {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()?),
            _ => (authority, if secure { 443 } else { 80 }),
        };
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() || authority.contains('@') {
            return None;
        }
        Some(Self {
            secure,
            authority: authority.to_string(),
            host: host.to_string(),
            port,
            path,
        })
    }

    /// The address a redirect leads to; None for one that leads from https to http.
    fn redirected(&self, location: &str) -> Option<Self> {
        let scheme = if self.secure { "https" } else { "http" };
        let authority = &self.authority;
        let target = if location.contains("://") {
            location.to_string()
        } else if location.starts_with("//") {
            format!("{scheme}:{location}")
        } else if location.starts_with('/') {
            format!("{scheme}://{authority}{location}")
        } else {
            let path = self.path.split('?').next().unwrap_or_default();
            let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
            format!("{scheme}://{authority}{folder}/{location}")
        };
        Self::parse(&target).filter(|target| target.secure || !self.secure)
    }
}

/// One query under way.
struct Request {
    user_agent: String,
    tls: Arc<ClientConfig>,
    deadline: Instant,
}

/// What a response says before its body.
struct Head {
    status: u16,
    location: Option<String>,
    content_length: Option<usize>,
    chunked: bool,
}

impl Request {
    /// The status and the first bytes of the body, redirects followed.
    fn get(&self, url: &str) -> io::Result<(u16, String)> {
        let mut address = Address::parse(url).ok_or_else(|| refused("no address"))?;
        for _ in 0..=REDIRECTS {
            let mut response = BufReader::new(self.open(&address)?);
            let head = head(&mut response)?;
            let location = head
                .location
                .as_deref()
                .filter(|_| matches!(head.status, 301 | 302 | 303 | 307 | 308));
            match location {
                Some(location) => {
                    address = address
                        .redirected(location)
                        .ok_or_else(|| refused("a redirect that is not followed"))?;
                }
                None => {
                    let body = body(&mut response, &head)?;
                    return Ok((head.status, String::from_utf8_lossy(&body).into_owned()));
                }
            }
        }
        Err(refused("too many redirects"))
    }

    /// Sends the request; what is returned gives the response.
    fn open(&self, address: &Address) -> io::Result<Box<dyn Read>> {
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept: */*\r\n\
             Connection: close\r\n\r\n",
            address.path, address.authority, self.user_agent
        );
        let stream = self.connect(address)?;
        if !address.secure {
            let mut stream = stream;
            stream.write_all(request.as_bytes())?;
            return Ok(Box::new(stream));
        }
        let name = ServerName::try_from(address.host.clone())
            .map_err(|_| refused("a host that no certificate can name"))?;
        let client =
            ClientConnection::new(Arc::clone(&self.tls), name).map_err(io::Error::other)?;
        let mut stream = StreamOwned::new(client, stream);
        stream.write_all(request.as_bytes())?;
        stream.flush()?;
        Ok(Box::new(stream))
    }

    fn connect(&self, address: &Address) -> io::Result<UntilDeadline> {
        let mut error = refused("a host without an address");
        for address in (address.host.as_str(), address.port).to_socket_addrs()? {
            match TcpStream::connect_timeout(&address, remaining(self.deadline)?) {
                Ok(stream) => {
                    return Ok(UntilDeadline {
                        stream,
                        deadline: self.deadline,
                    })
                }
                Err(refusal) => error = refusal,
            }
        }
        Err(error)
    }
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|remaining| !remaining.is_zero())
        .ok_or_else(|| ErrorKind::TimedOut.into())
}

/// A connection whose reads and writes end at a deadline.
struct UntilDeadline {
    stream: TcpStream,
    deadline: Instant,
}

impl Read for UntilDeadline {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream
            .set_read_timeout(Some(remaining(self.deadline)?))?;
        self.stream.read(buffer)
    }
}

impl Write for UntilDeadline {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream
            .set_write_timeout(Some(remaining(self.deadline)?))?;
        self.stream.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// The next line, without its end.
fn line(response: &mut impl BufRead) -> io::Result<String> {
    let mut line = Vec::new();
    response
        .by_ref()
        .take(LINE_BYTES)
        .read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        return Err(refused("a line without an end"));
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

fn head(response: &mut impl BufRead) -> io::Result<Head> {
    let mut head: Option<Head> = None;
    for _ in 0..HEAD_LINES {
        let line = line(response)?;
        let Some(found) = &mut head else {
            let status = line
                .strip_prefix("HTTP/1.")
                .and_then(|rest| rest.split(' ').nth(1))
                .and_then(|status| status.parse().ok())
                .ok_or_else(|| refused("no HTTP response"))?;
            head = Some(Head {
                status,
                location: None,
                content_length: None,
                chunked: false,
            });
            continue;
        };
        if line.is_empty() {
            // A response of 1xx only announces the one that follows.
            if (100..200).contains(&found.status) {
                head = None;
                continue;
            }
            return head.ok_or_else(|| refused("no HTTP response"));
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "location" => found.location = Some(value.to_string()),
            "content-length" => {
                let length = value
                    .parse()
                    .map_err(|_| refused("a length of no number"))?;
                found.content_length = Some(length);
            }
            "transfer-encoding" => {
                found.chunked = value.to_ascii_lowercase().ends_with("chunked");
            }
            _ => {}
        }
    }
    Err(refused("too many header lines"))
}

/// The first bytes of the body.
fn body(response: &mut impl BufRead, head: &Head) -> io::Result<Vec<u8>> {
    let mut body = Vec::new();
    if matches!(head.status, 204 | 304) {
        return Ok(body);
    }
    if head.chunked {
        while body.len() < BODY_BYTES {
            let size = line(response)?;
            let size = size.split(';').next().unwrap_or_default().trim();
            let size =
                usize::from_str_radix(size, 16).map_err(|_| refused("a chunk without a size"))?;
            if size == 0 {
                break;
            }
            take_exactly(response, size, &mut body)?;
            if body.len() < BODY_BYTES {
                line(response)?;
            }
        }
    } else if let Some(length) = head.content_length {
        take_exactly(response, length, &mut body)?;
    } else {
        response
            .by_ref()
            .take(BODY_BYTES as u64)
            .read_to_end(&mut body)?;
    }
    Ok(body)
}

/// Adds the next `length` bytes to a body, as far as it takes them.
fn take_exactly(response: &mut impl BufRead, length: usize, body: &mut Vec<u8>) -> io::Result<()> {
    let start = body.len();
    body.resize(start + length.min(BODY_BYTES - start), 0);
    response.read_exact(&mut body[start..])
}

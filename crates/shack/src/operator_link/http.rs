//! HTTP/1.1 as a server speaks it (RFC 9110, RFC 9112): a request's head and body read, an answer
//! written. Which request is taken, `connection` says.

use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

use super::wire::Wire;
use crate::limits::answer_headers;

/// The most bytes of a request's target and header section, and of a chunked body's trailer.
const HEAD_BYTES_MAX: usize = 32 * 1024;
/// The most bytes of the line that begins a chunk.
const CHUNK_LINE_BYTES_MAX: usize = 1024;

/// What a request says before its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    pub(crate) method: String,
    /// The target up to its first `?`.
    pub(crate) path: String,
    /// What follows it.
    pub(crate) query: Option<String>,
    /// Each name in small letters.
    pub(crate) headers: Vec<(String, Vec<u8>)>,
    pub(crate) body: BodyLength,
}

/// How a body ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyLength {
    None,
    Bytes(u64),
    Chunked,
}

/// Why there is no head.
#[derive(Debug)]
pub(crate) enum NoHead {
    /// The connection ended, or stayed quiet.
    Ended,
    /// What came is no request the link speaks: the status of its answer.
    Malformed(u16),
}

/// A body as far as it was read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Body {
    pub(crate) bytes: Vec<u8>,
    /// Nothing of the body is left unread. Where it is longer than the bytes asked for, one more
    /// byte than those was read.
    pub(crate) whole: bool,
}

/// Why there is no body.
#[derive(Debug)]
pub(crate) enum NoBody {
    Ended,
    /// Its chunks are not of their form.
    Malformed,
}

impl From<io::Error> for NoBody {
    fn from(_: io::Error) -> Self {
        NoBody::Ended
    }
}

impl Head {
    /// The head in the lines before the empty one; else the status that refuses it.
    pub(crate) fn parse(lines: &[u8]) -> Result<Head, u16> {
        let mut lines = lines.split(|&byte| byte == b'\n').map(|line| {
            // A line without its carriage return is taken too (RFC 9112 section 2.2).
            line.strip_suffix(b"\r").unwrap_or(line)
        });
        let request = std::str::from_utf8(lines.next().unwrap_or_default()).map_err(|_| 400u16)?;
        let mut words = request.split(' ');
        let (Some(method), Some(target), Some(version), None) =
            (words.next(), words.next(), words.next(), words.next())
        else {
            return Err(400);
        };
        if !is_token(method) || target.is_empty() || !target.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(400);
        }
        if version != "HTTP/1.1" {
            return Err(if version.starts_with("HTTP/") {
                505
            } else {
                400
            });
        }

        let mut headers = Vec::new();
        for line in lines {
            let colon = line.iter().position(|&byte| byte == b':').ok_or(400u16)?;
            let name = std::str::from_utf8(&line[..colon]).map_err(|_| 400u16)?;
            let value = line[colon + 1..].trim_ascii_blank();
            if !is_token(name) || value.iter().any(|byte| matches!(byte, 0 | b'\r')) {
                return Err(400);
            }
            headers.push((name.to_ascii_lowercase(), value.to_vec()));
        }
        let target = origin_form(target);
        let (path, query) = match target.split_once('?') {
            Some((path, query)) => (path, Some(query.to_owned())),
            None => (target, None),
        };
        let mut head = Head {
            method: method.to_owned(),
            path: if path.is_empty() { "/" } else { path }.to_owned(),
            query,
            headers,
            body: BodyLength::None,
        };
        if head.values("host").count() != 1 {
            return Err(400);
        }
        head.body = head.body_length()?;
        Ok(head)
    }

    fn body_length(&self) -> Result<BodyLength, u16> {
        let mut codings = self.values("transfer-encoding");
        let mut lengths = self.values("content-length");
        match (codings.next(), lengths.next()) {
            (None, None) => Ok(BodyLength::None),
            (Some(coding), None) if codings.next().is_none() => {
                if coding.eq_ignore_ascii_case(b"chunked") {
                    Ok(BodyLength::Chunked)
                } else {
                    Err(501)
                }
            }
            (None, Some(length)) if lengths.next().is_none() => {
                let digits = std::str::from_utf8(length)
                    .ok()
                    .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()));
                match digits.and_then(|digits| digits.parse().ok()) {
                    Some(0) => Ok(BodyLength::None),
                    Some(length) => Ok(BodyLength::Bytes(length)),
                    None => Err(400),
                }
            }
            // Two lengths can tell two ends of one body.
            _ => Err(400),
        }
    }

    /// The values of a header, by its name in small letters.
    pub(crate) fn values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a [u8]> {
        values(&self.headers, name)
    }

    /// Whether a header that is a list has the word, whatever the case of its letters.
    pub(crate) fn lists(&self, name: &str, word: &str) -> bool {
        self.values(name)
            .flat_map(|value| value.split(|&byte| byte == b','))
            .any(|item| {
                item.trim_ascii_blank()
                    .eq_ignore_ascii_case(word.as_bytes())
            })
    }
}

/// The values of a header, by its name in small letters.
pub(crate) fn values<'a>(
    headers: &'a [(String, Vec<u8>)],
    name: &'a str,
) -> impl Iterator<Item = &'a [u8]> {
    headers
        .iter()
        .filter(move |(given, _)| given == name)
        .map(|(_, value)| value.as_slice())
}

/// The target without the scheme and the host a request to a proxy has before it
/// (RFC 9112 section 3.2.2).
fn origin_form(target: &str) -> &str {
    for scheme in ["http://", "https://"] {
        if let Some(start) = target.get(..scheme.len()) {
            if start.eq_ignore_ascii_case(scheme) {
                let rest = &target[scheme.len()..];
                return &rest[rest.find(['/', '?']).unwrap_or(rest.len())..];
            }
        }
    }
    target
}

fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

/// Blanks as a header has them: spaces and tabs.
pub(crate) trait TrimBlank {
    /// The bytes without the blanks around them.
    fn trim_ascii_blank(&self) -> &[u8];
}

impl TrimBlank for [u8] {
    fn trim_ascii_blank(&self) -> &[u8] {
        let is_blank = |byte: &u8| matches!(byte, b' ' | b'\t');
        let start = self.iter().take_while(|byte| is_blank(byte)).count();
        let rest = &self[start..];
        let end = rest.iter().rev().take_while(|byte| is_blank(byte)).count();
        &rest[..rest.len() - end]
    }
}

/// Whether the one Content-Type is application/json, with or without ;charset=utf-8, its letters in
/// any case and blanks around each part.
pub(crate) fn is_json<'a>(mut content_types: impl Iterator<Item = &'a [u8]>) -> bool {
    let (Some(given), None) = (content_types.next(), content_types.next()) else {
        return false;
    };
    let mut parts = given
        .split(|&byte| byte == b';')
        .map(|p| p.trim_ascii_blank());
    let media_type = parts.next().unwrap_or_default();
    let charset = parts.next();
    media_type.eq_ignore_ascii_case(b"application/json")
        && charset.map_or(true, |part| part.eq_ignore_ascii_case(b"charset=utf-8"))
        && parts.next().is_none()
}

/// One connection with the bytes that came and are not taken yet.
pub(crate) struct HttpWire {
    pub(crate) wire: Wire,
    pub(crate) came: Vec<u8>,
}

impl HttpWire {
    pub(crate) fn new(wire: Wire) -> Self {
        HttpWire {
            wire,
            came: Vec::new(),
        }
    }

    /// Waits for more bytes; false where no more come.
    fn more(&mut self) -> io::Result<bool> {
        let mut bytes = [0; 8192];
        let count = self.wire.read(&mut bytes)?;
        self.came.extend_from_slice(&bytes[..count]);
        Ok(count > 0)
    }

    /// Waits for the next request.
    pub(crate) fn head(&mut self) -> Result<Head, NoHead> {
        let mut looked_at = 0;
        loop {
            // An empty line before a request is passed over (RFC 9112 section 2.2).
            if looked_at == 0 {
                let empty = self.came.iter().take_while(|b| matches!(b, b'\r' | b'\n'));
                let empty = empty.count();
                self.came.drain(..empty);
            }
            if let Some((end, next)) = end_of_head(&self.came, looked_at) {
                if next > HEAD_BYTES_MAX {
                    return Err(NoHead::Malformed(431));
                }
                let head = Head::parse(&self.came[..end]).map_err(NoHead::Malformed);
                self.came.drain(..next);
                return head;
            }
            if self.came.len() > HEAD_BYTES_MAX {
                return Err(NoHead::Malformed(431));
            }
            looked_at = self.came.len();
            if !matches!(self.more(), Ok(true)) {
                return Err(NoHead::Ended);
            }
        }
    }

    /// Reads the body of the request, at most one byte more than `bytes_max`.
    pub(crate) fn body(&mut self, head: &Head, bytes_max: usize) -> Result<Body, NoBody> {
        if head.body != BodyLength::None
            && self.came.is_empty()
            && head.lists("expect", "100-continue")
        {
            self.wire.write(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        }
        let most = bytes_max.saturating_add(1);
        let mut bytes = Vec::new();
        let whole = match head.body {
            BodyLength::None => true,
            BodyLength::Bytes(length) => {
                let due = usize::try_from(length).unwrap_or(usize::MAX);
                self.bytes(due.min(most), &mut bytes)?;
                due <= most
            }
            BodyLength::Chunked => self.chunks(most, &mut bytes)?,
        };
        Ok(Body { bytes, whole })
    }

    fn bytes(&mut self, count: usize, into: &mut Vec<u8>) -> Result<(), NoBody> {
        let mut due = count;
        loop {
            let take = due.min(self.came.len());
            into.extend(self.came.drain(..take));
            due -= take;
            if due == 0 {
                return Ok(());
            }
            if !self.more()? {
                return Err(NoBody::Ended);
            }
        }
    }

    /// The chunks of a body (RFC 9112 section 7.1); false where more than `most` bytes are in them.
    fn chunks(&mut self, most: usize, into: &mut Vec<u8>) -> Result<bool, NoBody> {
        loop {
            let line = self.line(CHUNK_LINE_BYTES_MAX)?;
            let size = line.split(|&byte| byte == b';').next().unwrap_or_default();
            let size = std::str::from_utf8(size.trim_ascii_blank())
                .ok()
                .filter(|text| !text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|text| usize::from_str_radix(text, 16).ok())
                .ok_or(NoBody::Malformed)?;
            if size == 0 {
                let mut trailer = 0;
                loop {
                    let line = self.line(HEAD_BYTES_MAX)?;
                    trailer += line.len();
                    if line.is_empty() {
                        return Ok(true);
                    }
                    if trailer > HEAD_BYTES_MAX {
                        return Err(NoBody::Malformed);
                    }
                }
            }
            let room = most - into.len();
            self.bytes(size.min(room), into)?;
            if size >= room {
                // The body ends here only where nothing but its last chunk follows, which need not
                // be known: one byte more than asked for is already too many.
                return Ok(false);
            }
            if !self.line(0)?.is_empty() {
                return Err(NoBody::Malformed);
            }
        }
    }

    /// The bytes up to the next line end, which is taken too.
    fn line(&mut self, bytes_max: usize) -> Result<Vec<u8>, NoBody> {
        loop {
            if let Some(end) = self.came.windows(2).position(|pair| pair == b"\r\n") {
                if end > bytes_max {
                    return Err(NoBody::Malformed);
                }
                let line = self.came[..end].to_vec();
                self.came.drain(..end + 2);
                return Ok(line);
            }
            if self.came.len() > bytes_max + 1 {
                return Err(NoBody::Malformed);
            }
            if !self.more()? {
                return Err(NoBody::Ended);
            }
        }
    }
}

/// Where the lines of a head end, and where what follows its empty line begins.
fn end_of_head(came: &[u8], looked_at: usize) -> Option<(usize, usize)> {
    let from = looked_at.saturating_sub(3);
    (from..came.len()).find_map(|at| {
        let rest = &came[at..];
        if rest.starts_with(b"\n\r\n") {
            Some((at, at + 3))
        } else if rest.starts_with(b"\n\n") {
            Some((at, at + 2))
        } else {
            None
        }
    })
}

/// An answer; AnswerHeaders, the length and the date are added as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Response {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(&'static str, String)>,
    pub(crate) body: Vec<u8>,
}

impl Response {
    /// An answer without a body.
    pub(crate) fn empty(status: u16) -> Self {
        Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// An answer with one JSON object.
    pub(crate) fn json(status: u16, body: String) -> Self {
        Response {
            status,
            headers: vec![("Content-Type", "application/json".to_owned())],
            body: body.into_bytes(),
        }
    }

    /// The bytes of the answer, for a HEAD without the body; `last` tells the client that the
    /// connection ends after it.
    pub(crate) fn bytes(&self, for_head: bool, last: bool) -> Vec<u8> {
        let mut out = self.head();
        out.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
        if last {
            out.push_str("Connection: close\r\n");
        }
        out.push_str("\r\n");
        let mut out = out.into_bytes();
        if !for_head {
            out.extend_from_slice(&self.body);
        }
        out
    }

    /// The status line and the headers every answer has, and its own, without the empty line.
    pub(crate) fn head(&self) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let mut out = format!(
            "HTTP/1.1 {} {}\r\nDate: {}\r\nCache-Control: {}\r\nX-Content-Type-Options: {}\r\n\
             Content-Security-Policy: {}\r\n",
            self.status,
            reason(self.status),
            date(now),
            answer_headers::CACHE_CONTROL,
            answer_headers::CONTENT_TYPE_OPTIONS,
            answer_headers::CONTENT_SECURITY_POLICY,
        );
        for (name, value) in &self.headers {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        out
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        101 => "Switching Protocols",
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        505 => "HTTP Version Not Supported",
        _ => "",
    }
}

/// The date of an answer (RFC 9110 section 5.6.7) from the seconds since 1970.
fn date(unix_seconds: u64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = unix_seconds / 86_400;
    let seconds = unix_seconds % 86_400;
    // The days since 1 March 0000, so that a leap day is the last of its year, in cycles of 400
    // years.
    let shifted = days + 719_468;
    let cycle = shifted / 146_097;
    let of_cycle = shifted % 146_097;
    let year_of_cycle =
        (of_cycle - of_cycle / 1_460 + of_cycle / 36_524 - of_cycle / 146_096) / 365;
    let of_year = of_cycle - (365 * year_of_cycle + year_of_cycle / 4 - year_of_cycle / 100);
    let from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * from_march + 2) / 5 + 1;
    let month = (from_march + 2) % 12;
    let year = cycle * 400 + year_of_cycle + u64::from(month < 2);
    format!(
        "{}, {day:02} {} {year:04} {:02}:{:02}:{:02} GMT",
        DAYS[(days % 7) as usize],
        MONTHS[month as usize],
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
    )
}

#[cfg(test)]
mod tests;

//! The WebSocket of a BrowserPage as a server speaks it (RFC 6455): its opening and its frames.

use aws_lc_rs::digest::{digest, SHA1_FOR_LEGACY_USE_ONLY};

use super::http::Head;
use crate::limits::{link_limits, socket_protocol};
use crate::log_import::base64;

/// The text every server adds to the key of an opening (RFC 6455 section 1.3).
const KEY_SUFFIX: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const CONTINUATION: u8 = 0x0;
const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;

/// The codes with which the link closes a socket (RFC 6455 section 7.4.1).
const PROTOCOL_ERROR: u16 = 1002;
const UNSUPPORTED_DATA: u16 = 1003;
const INVALID_PAYLOAD: u16 = 1007;
const MESSAGE_TOO_BIG: u16 = 1009;

/// Sec-WebSocket-Accept for an opening of the subprotocol; `None` where the request is none.
pub(crate) fn accept(head: &Head) -> Option<String> {
    let one = |name| {
        let mut values = head.values(name);
        values.next().filter(|_| values.next().is_none())
    };
    let key = one("sec-websocket-key").and_then(|key| std::str::from_utf8(key).ok())?;
    let is_opening = head.lists("connection", "upgrade")
        && head.lists("upgrade", "websocket")
        && one("sec-websocket-version") == Some(&b"13"[..])
        && base64::decode(key).is_some_and(|key| key.len() == 16);
    // The name of a subprotocol counts with the case of its letters.
    let offers = head
        .values("sec-websocket-protocol")
        .filter_map(|value| std::str::from_utf8(value).ok())
        .flat_map(|value| value.split(','))
        .any(|offered| offered.trim_matches([' ', '\t']) == socket_protocol::SUBPROTOCOL);
    (is_opening && offers).then(|| accept_key(key))
}

fn accept_key(key: &str) -> String {
    let text = format!("{key}{KEY_SUFFIX}");
    base64::encode(digest(&SHA1_FOR_LEGACY_USE_ONLY, text.as_bytes()).as_ref())
}

/// What a BrowserPage sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FromPage {
    Text(String),
    Ping(Vec<u8>),
    Pong,
    /// It closes the socket, with the code it gave.
    Close(Option<u16>),
}

/// The frames a BrowserPage sends, put together to its messages.
#[derive(Debug, Default)]
pub(crate) struct FrameReader {
    /// The message begun and not ended yet.
    begun: Option<Vec<u8>>,
}

impl FrameReader {
    /// Takes the next message or control frame out of what came; `None` while it is not whole. An
    /// error is the code with which the socket closes.
    pub(crate) fn next(&mut self, came: &mut Vec<u8>) -> Result<Option<FromPage>, u16> {
        loop {
            let Some((frame, end)) = frame(came, self.begun.as_ref().map_or(0, Vec::len))? else {
                return Ok(None);
            };
            came.drain(..end);
            match (frame.opcode, frame.last) {
                (CONTINUATION, _) | (TEXT, _) => {
                    let mut message = match (frame.opcode, self.begun.take()) {
                        (CONTINUATION, Some(begun)) => begun,
                        (TEXT, None) => Vec::new(),
                        _ => return Err(PROTOCOL_ERROR),
                    };
                    message.extend_from_slice(&frame.payload);
                    if !frame.last {
                        self.begun = Some(message);
                        continue;
                    }
                    return match String::from_utf8(message) {
                        Ok(text) => Ok(Some(FromPage::Text(text))),
                        Err(_) => Err(INVALID_PAYLOAD),
                    };
                }
                (PING, _) => return Ok(Some(FromPage::Ping(frame.payload))),
                (PONG, _) => return Ok(Some(FromPage::Pong)),
                _ => {
                    return match frame.payload[..] {
                        [] => Ok(Some(FromPage::Close(None))),
                        [high, low, ref why @ ..] => {
                            let code = u16::from_be_bytes([high, low]);
                            if !matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999) {
                                Err(PROTOCOL_ERROR)
                            } else if std::str::from_utf8(why).is_err() {
                                Err(INVALID_PAYLOAD)
                            } else {
                                Ok(Some(FromPage::Close(Some(code))))
                            }
                        }
                        [_] => Err(PROTOCOL_ERROR),
                    };
                }
            }
        }
    }
}

struct Frame {
    last: bool,
    opcode: u8,
    payload: Vec<u8>,
}

/// The frame at the start of what came, unmasked, and where it ends; `None` while it is not whole.
/// What no frame of a BrowserPage can be is refused from its first bytes on, before more of it
/// is waited for.
fn frame(came: &[u8], begun_bytes: usize) -> Result<Option<(Frame, usize)>, u16> {
    let [first, second, rest @ ..] = came else {
        return Ok(None);
    };
    let last = first & 0x80 != 0;
    let opcode = first & 0x0f;
    let is_control = opcode >= CLOSE;
    if first & 0x70 != 0 || second & 0x80 == 0 {
        return Err(PROTOCOL_ERROR);
    }
    match opcode {
        BINARY => return Err(UNSUPPORTED_DATA),
        CONTINUATION | TEXT | CLOSE | PING | PONG => {}
        _ => return Err(PROTOCOL_ERROR),
    }
    let short = second & 0x7f;
    if is_control && (!last || short > 125) {
        return Err(PROTOCOL_ERROR);
    }
    let (length, rest) = match short {
        126 => match rest {
            [a, b, rest @ ..] => (u64::from(u16::from_be_bytes([*a, *b])), rest),
            _ => return Ok(None),
        },
        127 => match *rest {
            [a, b, c, d, e, f, g, h, ref rest @ ..] => {
                (u64::from_be_bytes([a, b, c, d, e, f, g, h]), rest)
            }
            _ => return Ok(None),
        },
        short => (u64::from(short), rest),
    };
    if !is_control && length > (link_limits::CONTROL_BYTES - begun_bytes) as u64 {
        return Err(MESSAGE_TOO_BIG);
    }
    let length = length as usize;
    let [a, b, c, d, ref rest @ ..] = *rest else {
        return Ok(None);
    };
    let mask = [a, b, c, d];
    let Some(masked) = rest.get(..length) else {
        return Ok(None);
    };
    let payload = masked.iter().zip(mask.iter().cycle());
    let frame = Frame {
        last,
        opcode,
        payload: payload.map(|(byte, mask)| byte ^ mask).collect(),
    };
    Ok(Some((frame, came.len() - rest.len() + length)))
}

/// The frame of a text message.
pub(crate) fn text_frame(text: &str) -> Vec<u8> {
    to_page(TEXT, text.as_bytes())
}

/// A ping.
pub(crate) fn ping_frame() -> Vec<u8> {
    to_page(PING, b"")
}

/// The answer to a ping.
pub(crate) fn pong_frame(payload: &[u8]) -> Vec<u8> {
    to_page(PONG, payload)
}

/// The close of the socket, with the code where there is one.
pub(crate) fn close_frame(code: Option<u16>) -> Vec<u8> {
    to_page(
        CLOSE,
        code.map(u16::to_be_bytes)
            .as_ref()
            .map_or(&[][..], |code| &code[..]),
    )
}

fn to_page(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len() + 10);
    frame.push(0x80 | opcode);
    match (u8::try_from(payload.len()), u16::try_from(payload.len())) {
        (Ok(length @ 0..=125), _) => frame.push(length),
        (_, Ok(length)) => {
            frame.push(126);
            frame.extend_from_slice(&length.to_be_bytes());
        }
        _ => {
            frame.push(127);
            frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(payload);
    frame
}

#[cfg(test)]
mod tests;

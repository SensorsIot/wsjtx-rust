//! The packets of MQTT 3.1.1 that a subscriber at QoS 0 sends and receives.

use crate::limits::feed_session::MAX_PACKET_BYTES;

/// A packet from the broker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FromBroker {
    ConnAck { accepted: bool },
    Publish { payload: Vec<u8> },
    SubAck { packet_id: u16, granted: bool },
    UnsubAck { packet_id: u16 },
    PingResp,
}

/// The bytes are no packet such a subscriber receives, or one longer than it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NotTaken;

pub(crate) const PINGREQ: [u8; 2] = [0xc0, 0];
pub(crate) const DISCONNECT: [u8; 2] = [0xe0, 0];

/// A CONNECT for a clean session without will, user name and password.
pub(crate) fn connect(client_id: &str, keep_alive_seconds: u16) -> Vec<u8> {
    const PROTOCOL_LEVEL: u8 = 4;
    const CLEAN_SESSION: u8 = 0b10;
    let mut body = Vec::new();
    push_text(&mut body, "MQTT");
    body.extend([PROTOCOL_LEVEL, CLEAN_SESSION]);
    body.extend(keep_alive_seconds.to_be_bytes());
    push_text(&mut body, client_id);
    packet(0x10, &body)
}

/// A SUBSCRIBE of one filter at QoS 0.
pub(crate) fn subscribe(packet_id: u16, filter: &str) -> Vec<u8> {
    let mut body = packet_id.to_be_bytes().to_vec();
    push_text(&mut body, filter);
    body.push(0);
    packet(0x82, &body)
}

/// An UNSUBSCRIBE of one filter.
pub(crate) fn unsubscribe(packet_id: u16, filter: &str) -> Vec<u8> {
    let mut body = packet_id.to_be_bytes().to_vec();
    push_text(&mut body, filter);
    packet(0xa2, &body)
}

/// Every text sent is a client identifier or a filter, far below the 65535 bytes of a field.
fn push_text(body: &mut Vec<u8>, text: &str) {
    let length = u16::try_from(text.len()).expect("a client identifier or a filter is short");
    body.extend(length.to_be_bytes());
    body.extend(text.as_bytes());
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut packet = vec![first];
    let mut rest = body.len();
    loop {
        let digit = (rest % 128) as u8;
        rest /= 128;
        packet.push(if rest > 0 { digit | 0x80 } else { digit });
        if rest == 0 {
            break;
        }
    }
    packet.extend(body);
    packet
}

/// The first packet of `bytes` and its length; none while it has not come in full.
pub(crate) fn first_packet(bytes: &[u8]) -> Result<Option<(FromBroker, usize)>, NotTaken> {
    let Some((&first, after)) = bytes.split_first() else {
        return Ok(None);
    };
    let Some((remaining, digits)) = remaining_length(after)? else {
        return Ok(None);
    };
    if remaining > MAX_PACKET_BYTES {
        return Err(NotTaken);
    }
    let start = 1 + digits;
    match bytes.get(start..start + remaining) {
        None => Ok(None),
        Some(body) => Ok(Some((from_broker(first, body)?, start + remaining))),
    }
}

/// The Remaining Length and the bytes it takes (MQTT 3.1.1, 2.2.3).
fn remaining_length(bytes: &[u8]) -> Result<Option<(usize, usize)>, NotTaken> {
    const MAX_DIGITS: usize = 4;
    let mut length = 0;
    for (place, &byte) in bytes.iter().take(MAX_DIGITS).enumerate() {
        length |= usize::from(byte & 0x7f) << (7 * place);
        if byte & 0x80 == 0 {
            return Ok(Some((length, place + 1)));
        }
    }
    if bytes.len() < MAX_DIGITS {
        Ok(None)
    } else {
        Err(NotTaken)
    }
}

fn from_broker(first: u8, body: &[u8]) -> Result<FromBroker, NotTaken> {
    match (first, body) {
        // A clean session is never already present, so the flags are 0 (3.2.2.2).
        (0x20, [0, code]) => Ok(FromBroker::ConnAck {
            accepted: *code == 0,
        }),
        // QoS 0, so no DUP and no packet identifier; RETAIN is either.
        (0x30 | 0x31, _) => published_payload(body).map(|payload| FromBroker::Publish {
            payload: payload.to_vec(),
        }),
        (0x90, [high, low, code @ (0 | 0x80)]) => Ok(FromBroker::SubAck {
            packet_id: u16::from_be_bytes([*high, *low]),
            granted: *code == 0,
        }),
        (0xb0, [high, low]) => Ok(FromBroker::UnsubAck {
            packet_id: u16::from_be_bytes([*high, *low]),
        }),
        (0xd0, []) => Ok(FromBroker::PingResp),
        _ => Err(NotTaken),
    }
}

/// What follows the topic of a PUBLISH at QoS 0.
fn published_payload(body: &[u8]) -> Result<&[u8], NotTaken> {
    let [high, low, rest @ ..] = body else {
        return Err(NotTaken);
    };
    let length = usize::from(u16::from_be_bytes([*high, *low]));
    let topic = rest.get(..length).ok_or(NotTaken)?;
    let topic = std::str::from_utf8(topic).map_err(|_| NotTaken)?;
    if topic.is_empty() || topic.contains(['+', '#', '\0']) {
        return Err(NotTaken);
    }
    Ok(&rest[length..])
}

#[cfg(test)]
mod tests;

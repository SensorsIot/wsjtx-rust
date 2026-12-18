//! The messages of the WSJT-X UDP protocol the shack log sends, and the header schema of a
//! datagram it receives ('CL-040-01'): big-endian QDataStream, the same bytes for schema 2
//! (Qt_5_2) and 3 (Qt_5_4) for every type sent here.

use crate::dates;
use crate::limits::protocol_values::SCHEMA_MAX;

/// The magic number of every datagram.
const MAGIC: u32 = 0xadbc_cbda;
/// The length a QByteArray gives for a null one.
const NULL_LENGTH: u32 = 0xffff_ffff;
/// QDateTime's time spec of UTC.
const UTC_SPEC: u8 = 1;

/// The message types the shack log sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageType {
    Heartbeat = 0,
    Status = 1,
    Decode = 2,
    Clear = 3,
    QsoLogged = 5,
    Close = 6,
    LoggedAdif = 12,
}

/// One datagram being written.
pub(crate) struct Datagram {
    bytes: Vec<u8>,
}

impl Datagram {
    /// The header of a message of `message_type` under `id`, in `schema`.
    pub(crate) fn new(schema: u32, message_type: MessageType, id: &str) -> Self {
        let mut datagram = Datagram { bytes: Vec::new() };
        datagram
            .u32(MAGIC)
            .u32(schema)
            .u32(message_type as u32)
            .utf8(id);
        datagram
    }

    pub(crate) fn u32(&mut self, value: u32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub(crate) fn u64(&mut self, value: u64) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub(crate) fn i32(&mut self, value: i32) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_be_bytes());
        self
    }

    pub(crate) fn u8(&mut self, value: u8) -> &mut Self {
        self.bytes.push(value);
        self
    }

    pub(crate) fn bool(&mut self, value: bool) -> &mut Self {
        self.u8(u8::from(value))
    }

    pub(crate) fn f64(&mut self, value: f64) -> &mut Self {
        self.bytes.extend_from_slice(&value.to_be_bytes());
        self
    }

    /// A utf8 field: a QByteArray, its length and its bytes; an empty one has length 0.
    pub(crate) fn utf8(&mut self, value: &str) -> &mut Self {
        // A value no message here can reach: 4 GiB would not fit a datagram anyway.
        let length = u32::try_from(value.len()).unwrap_or(NULL_LENGTH - 1);
        self.u32(length);
        self.bytes.extend_from_slice(value.as_bytes());
        self
    }

    /// A QTime of `ms` since midnight.
    pub(crate) fn time(&mut self, ms: i64) -> &mut Self {
        let ms = u32::try_from(ms.rem_euclid(dates::MS_PER_DAY)).unwrap_or(0);
        self.u32(ms)
    }

    /// A QDateTime in UTC of a Unix time in ms.
    pub(crate) fn date_time(&mut self, unix_ms: i64) -> &mut Self {
        self.bytes.extend_from_slice(
            &dates::julian_day(unix_ms.div_euclid(dates::MS_PER_DAY)).to_be_bytes(),
        );
        self.time(unix_ms);
        self.u8(UTC_SPEC)
    }

    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// The header schema of a datagram that can be read: the magic number, a schema the shack log
/// can read, a type and an Id.
pub(crate) fn readable_schema(datagram: &[u8]) -> Option<u32> {
    let word = |at: usize| -> Option<u32> {
        let bytes: [u8; 4] = datagram.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(bytes))
    };
    if word(0)? != MAGIC {
        return None;
    }
    let schema = word(4)?;
    word(8)?;
    let id_length = word(12)?;
    if id_length != NULL_LENGTH {
        let end = 16usize.checked_add(usize::try_from(id_length).ok()?)?;
        if end > datagram.len() {
            return None;
        }
    }
    (1..=SCHEMA_MAX).contains(&schema).then_some(schema)
}

#[cfg(test)]
mod tests;

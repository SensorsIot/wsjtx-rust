//! A reader of the datagrams of the WSJT-X UDP protocol, and a writer of the few a test sends to
//! the shack log, from WSJT-X's own description of the format (Network/NetworkMessage.hpp at the
//! behaviour baseline): big endian; a header of the magic number 0xadbccbda, the schema, the
//! message type and the Id; utf8 a quint32 length and the bytes, 0xffffffff for a null one;
//! bool one byte; a float serialized as a double; QTime a quint32 of ms since midnight; QDateTime
//! a qint64 Julian day, the QTime and a quint8 time spec (1 UTC), with a qint32 offset for spec 2.

pub const MAGIC: u32 = 0xadbc_cbda;

/// The message types this reader knows.
pub const HEARTBEAT: u32 = 0;
pub const STATUS: u32 = 1;
pub const DECODE: u32 = 2;
pub const CLEAR: u32 = 3;
pub const QSO_LOGGED: u32 = 5;
pub const CLOSE: u32 = 6;
pub const LOGGED_ADIF: u32 = 12;

/// A QDateTime as it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub julian_day: i64,
    pub ms_of_day: u32,
    pub time_spec: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Heartbeat {
        maximum_schema: u32,
        version: String,
        revision: String,
    },
    Status(Status),
    Decode(Decode),
    Clear,
    QsoLogged(QsoLogged),
    Close,
    LoggedAdif {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub dial_frequency_hz: u64,
    pub mode: String,
    pub dx_call: String,
    pub report: String,
    pub tx_mode: String,
    pub tx_enabled: bool,
    pub transmitting: bool,
    pub decoding: bool,
    pub rx_df: u32,
    pub tx_df: u32,
    pub de_call: String,
    pub de_grid: String,
    pub dx_grid: String,
    pub tx_watchdog: bool,
    pub sub_mode: String,
    pub fast_mode: bool,
    pub special_operation_mode: u8,
    pub frequency_tolerance: u32,
    pub tr_period: u32,
    pub configuration_name: String,
    pub tx_message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decode {
    pub new: bool,
    pub time_ms: u32,
    pub snr: i32,
    pub delta_time_s: f64,
    pub delta_frequency_hz: u32,
    pub mode: String,
    pub message: String,
    pub low_confidence: bool,
    pub off_air: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QsoLogged {
    pub time_off: DateTime,
    pub dx_call: String,
    pub dx_grid: String,
    pub tx_frequency_hz: u64,
    pub mode: String,
    pub report_sent: String,
    pub report_received: String,
    pub tx_power: String,
    pub comments: String,
    pub name: String,
    pub time_on: DateTime,
    pub operator_call: String,
    pub my_call: String,
    pub my_grid: String,
    pub exchange_sent: String,
    pub exchange_received: String,
    pub propagation_mode: String,
    pub satellite: String,
    pub satellite_mode: String,
    pub rx_frequency: String,
}

/// One datagram, read whole.
#[derive(Debug, Clone, PartialEq)]
pub struct Datagram {
    pub schema: u32,
    pub id: String,
    pub message: Message,
}

impl Datagram {
    pub fn kind(&self) -> &'static str {
        match self.message {
            Message::Heartbeat { .. } => "Heartbeat",
            Message::Status(_) => "Status",
            Message::Decode(_) => "Decode",
            Message::Clear => "Clear",
            Message::QsoLogged(_) => "QSO Logged",
            Message::Close => "Close",
            Message::LoggedAdif { .. } => "Logged ADIF",
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at + n;
        if end > self.bytes.len() {
            return Err(format!(
                "{n} bytes wanted at {} of {}",
                self.at,
                self.bytes.len()
            ));
        }
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("a bool of {other}")),
        }
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn i64(&mut self) -> Result<i64, String> {
        Ok(i64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn utf8(&mut self) -> Result<String, String> {
        let length = self.u32()?;
        if length == u32::MAX {
            return Ok(String::new());
        }
        let bytes = self.take(length as usize)?;
        String::from_utf8(bytes.to_vec()).map_err(|e| e.to_string())
    }
    fn date_time(&mut self) -> Result<DateTime, String> {
        let julian_day = self.i64()?;
        let ms_of_day = self.u32()?;
        let time_spec = self.u8()?;
        if time_spec == 2 {
            self.i32()?;
        }
        Ok(DateTime {
            julian_day,
            ms_of_day,
            time_spec,
        })
    }
}

/// Reads one datagram; every byte must belong to a field this reader knows.
pub fn read(bytes: &[u8]) -> Result<Datagram, String> {
    let mut r = Reader { bytes, at: 0 };
    let magic = r.u32()?;
    if magic != MAGIC {
        return Err(format!("magic {magic:#x}"));
    }
    let schema = r.u32()?;
    let kind = r.u32()?;
    let id = r.utf8()?;
    let message = match kind {
        HEARTBEAT => Message::Heartbeat {
            maximum_schema: r.u32()?,
            version: r.utf8()?,
            revision: r.utf8()?,
        },
        STATUS => Message::Status(Status {
            dial_frequency_hz: r.u64()?,
            mode: r.utf8()?,
            dx_call: r.utf8()?,
            report: r.utf8()?,
            tx_mode: r.utf8()?,
            tx_enabled: r.bool()?,
            transmitting: r.bool()?,
            decoding: r.bool()?,
            rx_df: r.u32()?,
            tx_df: r.u32()?,
            de_call: r.utf8()?,
            de_grid: r.utf8()?,
            dx_grid: r.utf8()?,
            tx_watchdog: r.bool()?,
            sub_mode: r.utf8()?,
            fast_mode: r.bool()?,
            special_operation_mode: r.u8()?,
            frequency_tolerance: r.u32()?,
            tr_period: r.u32()?,
            configuration_name: r.utf8()?,
            tx_message: r.utf8()?,
        }),
        DECODE => Message::Decode(Decode {
            new: r.bool()?,
            time_ms: r.u32()?,
            snr: r.i32()?,
            delta_time_s: r.f64()?,
            delta_frequency_hz: r.u32()?,
            mode: r.utf8()?,
            message: r.utf8()?,
            low_confidence: r.bool()?,
            off_air: r.bool()?,
        }),
        CLEAR => Message::Clear,
        QSO_LOGGED => Message::QsoLogged(QsoLogged {
            time_off: r.date_time()?,
            dx_call: r.utf8()?,
            dx_grid: r.utf8()?,
            tx_frequency_hz: r.u64()?,
            mode: r.utf8()?,
            report_sent: r.utf8()?,
            report_received: r.utf8()?,
            tx_power: r.utf8()?,
            comments: r.utf8()?,
            name: r.utf8()?,
            time_on: r.date_time()?,
            operator_call: r.utf8()?,
            my_call: r.utf8()?,
            my_grid: r.utf8()?,
            exchange_sent: r.utf8()?,
            exchange_received: r.utf8()?,
            propagation_mode: r.utf8()?,
            satellite: r.utf8()?,
            satellite_mode: r.utf8()?,
            rx_frequency: r.utf8()?,
        }),
        CLOSE => Message::Close,
        LOGGED_ADIF => Message::LoggedAdif { text: r.utf8()? },
        other => return Err(format!("a message type {other} no test expects")),
    };
    if r.at != bytes.len() {
        return Err(format!(
            "{} bytes after the fields of {kind}",
            bytes.len() - r.at
        ));
    }
    Ok(Datagram {
        schema,
        id,
        message,
    })
}

/// Reads a datagram the shack log sent, which must be readable.
#[track_caller]
pub fn read_sent(bytes: &[u8]) -> Datagram {
    read(bytes).unwrap_or_else(|e| panic!("{e}: {bytes:02x?}"))
}

/// A Heartbeat as an external log would send it, with this header schema and Id.
pub fn heartbeat_bytes(schema: u32, id: &str, maximum_schema: u32) -> Vec<u8> {
    let mut b = header(schema, HEARTBEAT, id);
    b.extend_from_slice(&maximum_schema.to_be_bytes());
    put_utf8(&mut b, "2.7.0");
    put_utf8(&mut b, "");
    b
}

/// The header of a datagram.
pub fn header(schema: u32, kind: u32, id: &str) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&MAGIC.to_be_bytes());
    b.extend_from_slice(&schema.to_be_bytes());
    b.extend_from_slice(&kind.to_be_bytes());
    put_utf8(&mut b, id);
    b
}

pub fn put_utf8(b: &mut Vec<u8>, text: &str) {
    b.extend_from_slice(&(text.len() as u32).to_be_bytes());
    b.extend_from_slice(text.as_bytes());
}

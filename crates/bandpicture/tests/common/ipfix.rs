//! The reader of a ReceptionReport's datagram in the IPFIX form ReceptionReportLink gives, as
//! WSJT-X writes it (Network/PSKReporterIPFIX.cpp at 0f7d5928). It refuses every byte that form
//! does not have, so that a datagram it reads sends nothing beyond a ReceptionReport.

use wsjt_rust_bandpicture::reception_report_link::MAX_PAYLOAD_BYTES;

const TEMPLATES: &str = include_str!("../vectors/ipfix/templates.hex");
pub const REPORT: &str = include_str!("../vectors/ipfix/report.hex");

/// The bytes of a vector file: hexadecimal digits; a line that begins with # is none.
pub fn bytes_of(vector: &str) -> Vec<u8> {
    let digits: Vec<u32> = vector
        .lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_digit(16).expect("a hexadecimal digit"))
        .collect();
    assert!(!digits.is_empty() && digits.len().is_multiple_of(2));
    digits
        .chunks(2)
        .map(|pair| (pair[0] * 16 + pair[1]) as u8)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receiver {
    pub callsign: String,
    pub grid: String,
    pub software: String,
    pub antenna: String,
    pub rig: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sender {
    pub callsign: String,
    pub frequency_hz: u64,
    pub snr_db: i8,
    pub mode: String,
    pub grid: String,
    pub flow_start_seconds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub export_time: u32,
    pub sequence_number: u32,
    pub observation_domain: u32,
    pub templates: bool,
    pub receiver: Receiver,
    pub senders: Vec<Sender>,
    /// The bytes before the sender set.
    base_bytes: usize,
    /// The bytes of each sender's record.
    record_bytes: Vec<usize>,
}

impl Report {
    pub fn callsigns(&self) -> Vec<&str> {
        self.senders.iter().map(|s| s.callsign.as_str()).collect()
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err(format!("{n} bytes wanted, {} left", self.0.len()));
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }
    fn number(&mut self, n: usize) -> Result<u64, String> {
        let bytes = self.take(n)?;
        Ok(bytes.iter().fold(0, |sum, b| sum << 8 | u64::from(*b)))
    }
    fn text(&mut self) -> Result<String, String> {
        let length = self.number(1)? as usize;
        String::from_utf8(self.take(length)?.to_vec()).map_err(|e| e.to_string())
    }
    /// What is left of a set is its padding: zeros, fewer than four.
    fn padding(self) -> Result<(), String> {
        match self.0.len() < 4 && self.0.iter().all(|b| *b == 0) {
            true => Ok(()),
            false => Err(format!("{:02X?} is no padding", self.0)),
        }
    }
}

fn padded(bytes: usize) -> usize {
    bytes.div_ceil(4) * 4
}

/// Reads one datagram; an error names what is not of the form.
pub fn read(datagram: &[u8]) -> Result<Report, String> {
    if datagram.len() > MAX_PAYLOAD_BYTES {
        return Err(format!("{} bytes", datagram.len()));
    }
    let mut all = Reader(datagram);
    let version = all.number(2)?;
    if version != 10 {
        return Err(format!("version {version}"));
    }
    let length = all.number(2)? as usize;
    if length != datagram.len() {
        return Err(format!("length {length} of {} bytes", datagram.len()));
    }
    let export_time = all.number(4)? as u32;
    let sequence_number = all.number(4)? as u32;
    let observation_domain = all.number(4)? as u32;

    let wanted = bytes_of(TEMPLATES);
    let templates = all.0.starts_with(&wanted);
    if templates {
        all.take(wanted.len())?;
    }

    let mut receiver_set = set(&mut all, 0x50E2)?;
    let receiver = Receiver {
        callsign: receiver_set.text()?,
        grid: receiver_set.text()?,
        software: receiver_set.text()?,
        antenna: receiver_set.text()?,
        rig: receiver_set.text()?,
    };
    receiver_set.padding()?;
    let base_bytes = datagram.len() - all.0.len();

    let mut senders = Vec::new();
    let mut record_bytes = Vec::new();
    if !all.0.is_empty() {
        let mut sender_set = set(&mut all, 0x50E3)?;
        // A record has more bytes than a padding.
        while sender_set.0.len() >= 4 {
            let before = sender_set.0.len();
            let callsign = sender_set.text()?;
            let frequency_hz = sender_set.number(5)?;
            let snr_db = sender_set.number(1)? as u8 as i8;
            let mode = sender_set.text()?;
            let grid = sender_set.text()?;
            let source = sender_set.number(1)?;
            if source != 1 {
                return Err(format!("information source {source}"));
            }
            let flow_start_seconds = sender_set.number(4)? as u32;
            senders.push(Sender {
                callsign,
                frequency_hz,
                snr_db,
                mode,
                grid,
                flow_start_seconds,
            });
            record_bytes.push(before - sender_set.0.len());
        }
        sender_set.padding()?;
        if senders.is_empty() {
            return Err("a sender set without a sender".into());
        }
    }
    if !all.0.is_empty() {
        return Err(format!("{} bytes after the sets", all.0.len()));
    }
    Ok(Report {
        export_time,
        sequence_number,
        observation_domain,
        templates,
        receiver,
        senders,
        base_bytes,
        record_bytes,
    })
}

/// The content of the next set, which has this id and fills whole words.
fn set<'a>(all: &mut Reader<'a>, id: u64) -> Result<Reader<'a>, String> {
    let found = all.number(2)?;
    if found != id {
        return Err(format!("set {found:04X} where {id:04X} is due"));
    }
    let length = all.number(2)? as usize;
    if length < 4 || !length.is_multiple_of(4) {
        return Err(format!("set {id:04X} of {length} bytes"));
    }
    Ok(Reader(all.take(length - 4)?))
}

/// The ReceptionReports of one send moment are as few as MAX_PAYLOAD_BYTES allows: the first
/// record of each would not have fitted the one before it.
#[track_caller]
pub fn assert_each_filled(reports: &[Report]) {
    for pair in reports.windows(2) {
        let records: usize = pair[0].record_bytes.iter().sum();
        let next = pair[1].record_bytes[0];
        assert!(
            pair[0].base_bytes + padded(4 + records + next) > MAX_PAYLOAD_BYTES,
            "a report of {} senders had room for one more",
            pair[0].senders.len()
        );
    }
}

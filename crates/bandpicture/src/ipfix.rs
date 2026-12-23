//! The IPFIX form of a ReceptionReport, as Network/PSKReporterIPFIX.cpp of WSJT-X writes it
//! (ReceptionReportLink).

use crate::limits::reception_report::ANTENNA_INFORMATION;
use crate::limits::reception_report_link::MAX_PAYLOAD_BYTES;
use crate::neighbours::OperatingMode;

/// What a ReceptionReport says of the shack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Receiver {
    pub callsign: String,
    pub grid: String,
    pub decoding_software: String,
    pub rig_information: String,
}

/// WsjtRustBandPicture::SenderRecord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SenderRecord {
    pub callsign: String,
    pub grid: Option<String>,
    pub frequency_hz: i64,
    pub snr_db: i32,
    pub operating_mode: OperatingMode,
    pub flow_start_seconds: i64,
}

/// A ReceptionReport without its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    sets: Vec<u8>,
    pub senders: u32,
}

const VERSION: u16 = 10;
const HEADER_BYTES: usize = 16;
const SET_HEADER_BYTES: usize = 4;
const TEMPLATE_SET_ID: u16 = 2;
const OPTIONS_TEMPLATE_SET_ID: u16 = 3;
const SENDER_TEMPLATE_ID: u16 = 0x50e3;
const RECEIVER_TEMPLATE_ID: u16 = 0x50e2;

const PSK_REPORTER_ENTERPRISE: u32 = 30351;
const ENTERPRISE_FIELD: u16 = 0x8000;
const VARIABLE_LENGTH: u16 = 0xffff;
/// The elements of PSK Reporter in a sender's record, each with its length.
const SENDER_FIELDS: [(u16, u16); 6] = [
    (1, VARIABLE_LENGTH),  // senderCallsign
    (5, 5),                // frequency
    (6, 1),                // sNR
    (10, VARIABLE_LENGTH), // mode
    (3, VARIABLE_LENGTH),  // senderLocator
    (11, 1),               // informationSource
];
/// The IANA element dateTimeSeconds, which ends a sender's record, and its length.
const DATE_TIME_SECONDS: (u16, u16) = (150, 4);
/// receiverCallsign, the scope, then receiverLocator, decodingSoftware, antennaInformation and
/// rigInformation.
const RECEIVER_FIELDS: [u16; 5] = [2, 4, 8, 9, 13];

const CALLSIGN_MAX_BYTES: usize = 32;
const LOCATOR_MAX_BYTES: usize = 16;
const MODE_MAX_BYTES: usize = 16;
const SOFTWARE_MAX_BYTES: usize = 80;
const ANTENNA_MAX_BYTES: usize = 128;
const RIG_MAX_BYTES: usize = 128;

/// informationSource: the spot is extracted automatically.
const AUTOMATIC: u8 = 1;
const FREQUENCY_MAX_HZ: i64 = (1 << 40) - 1;

/// The ReceptionReports of a send moment, each filled before the next; the first carries the
/// templates where the send moment does. Without records it is one, with the receiver alone.
pub(crate) fn reports(
    receiver: &Receiver,
    records: &[SenderRecord],
    with_templates: bool,
) -> Vec<Report> {
    let receiver_set = receiver_set(receiver);
    let mut base = if with_templates {
        templates()
    } else {
        Vec::new()
    };
    base.extend(&receiver_set);

    let mut reports = Vec::new();
    let mut senders = 0;
    let mut filled = Vec::new();
    for record in records {
        let record = sender_record(record);
        let set_bytes = SET_HEADER_BYTES + filled.len() + record.len();
        let payload_bytes = HEADER_BYTES + base.len() + set_bytes.next_multiple_of(4);
        if senders > 0 && payload_bytes > MAX_PAYLOAD_BYTES {
            base.extend(set(SENDER_TEMPLATE_ID, &filled));
            reports.push(Report {
                sets: std::mem::replace(&mut base, receiver_set.clone()),
                senders,
            });
            senders = 0;
            filled.clear();
        }
        filled.extend(record);
        senders += 1;
    }
    if senders > 0 {
        base.extend(set(SENDER_TEMPLATE_ID, &filled));
    }
    reports.push(Report {
        sets: base,
        senders,
    });
    reports
}

/// The payload of the datagram of a ReceptionReport: its header and its sets.
pub(crate) fn datagram(
    report: &Report,
    export_seconds: i64,
    sequence_number: u32,
    observation_domain: u32,
) -> Vec<u8> {
    let mut datagram = Vec::with_capacity(HEADER_BYTES + report.sets.len());
    datagram.extend(VERSION.to_be_bytes());
    datagram.extend(length_bytes(HEADER_BYTES + report.sets.len()));
    datagram.extend(seconds_bytes(export_seconds));
    datagram.extend(sequence_number.to_be_bytes());
    datagram.extend(observation_domain.to_be_bytes());
    datagram.extend(&report.sets);
    datagram
}

/// The two sets of templates.
fn templates() -> Vec<u8> {
    let mut sender = Vec::new();
    push_u16(&mut sender, SENDER_TEMPLATE_ID);
    push_u16(&mut sender, SENDER_FIELDS.len() as u16 + 1);
    for (element, length) in SENDER_FIELDS {
        push_enterprise_field(&mut sender, element, length);
    }
    push_u16(&mut sender, DATE_TIME_SECONDS.0);
    push_u16(&mut sender, DATE_TIME_SECONDS.1);

    let mut receiver = Vec::new();
    push_u16(&mut receiver, RECEIVER_TEMPLATE_ID);
    push_u16(&mut receiver, RECEIVER_FIELDS.len() as u16);
    push_u16(&mut receiver, 1); // The first field is the scope.
    for element in RECEIVER_FIELDS {
        push_enterprise_field(&mut receiver, element, VARIABLE_LENGTH);
    }

    let mut sets = set(TEMPLATE_SET_ID, &sender);
    sets.extend(set(OPTIONS_TEMPLATE_SET_ID, &receiver));
    sets
}

fn push_enterprise_field(bytes: &mut Vec<u8>, element: u16, length: u16) {
    push_u16(bytes, ENTERPRISE_FIELD | element);
    push_u16(bytes, length);
    bytes.extend(PSK_REPORTER_ENTERPRISE.to_be_bytes());
}

fn receiver_set(receiver: &Receiver) -> Vec<u8> {
    let mut record = Vec::new();
    push_text(&mut record, &receiver.callsign, CALLSIGN_MAX_BYTES);
    push_text(&mut record, &receiver.grid, LOCATOR_MAX_BYTES);
    push_text(&mut record, &receiver.decoding_software, SOFTWARE_MAX_BYTES);
    push_text(&mut record, ANTENNA_INFORMATION, ANTENNA_MAX_BYTES);
    push_text(&mut record, &receiver.rig_information, RIG_MAX_BYTES);
    set(RECEIVER_TEMPLATE_ID, &record)
}

fn sender_record(record: &SenderRecord) -> Vec<u8> {
    let mode = match record.operating_mode {
        OperatingMode::Ft8 => "FT8",
        OperatingMode::Ft4 => "FT4",
    };
    let frequency_hz = record.frequency_hz.clamp(0, FREQUENCY_MAX_HZ);
    let snr_db = record.snr_db.clamp(i8::MIN.into(), i8::MAX.into()) as i8;
    let mut bytes = Vec::new();
    push_text(&mut bytes, &record.callsign, CALLSIGN_MAX_BYTES);
    bytes.extend(&frequency_hz.to_be_bytes()[3..]);
    bytes.extend(snr_db.to_be_bytes());
    push_text(&mut bytes, mode, MODE_MAX_BYTES);
    push_text(
        &mut bytes,
        record.grid.as_deref().unwrap_or_default(),
        LOCATOR_MAX_BYTES,
    );
    bytes.push(AUTOMATIC);
    bytes.extend(seconds_bytes(record.flow_start_seconds));
    bytes
}

/// A set with its length, padded with zeros to a multiple of 4 bytes.
fn set(id: u16, body: &[u8]) -> Vec<u8> {
    let length = (SET_HEADER_BYTES + body.len()).next_multiple_of(4);
    let mut set = Vec::with_capacity(length);
    push_u16(&mut set, id);
    set.extend(length_bytes(length));
    set.extend(body);
    set.resize(length, 0);
    set
}

/// A text with its length before it, cut to `max_bytes` (below 255) at the end of a character.
fn push_text(bytes: &mut Vec<u8>, text: &str, max_bytes: usize) {
    let mut end = text.len().min(max_bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    bytes.push(end as u8);
    bytes.extend(&text.as_bytes()[..end]);
}

fn push_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend(value.to_be_bytes());
}

/// Every length is at most MAX_PAYLOAD_BYTES.
fn length_bytes(length: usize) -> [u8; 2] {
    (length as u16).to_be_bytes()
}

/// Seconds of Unix time as IPFIX holds them, in 32 bits.
fn seconds_bytes(seconds: i64) -> [u8; 4] {
    (seconds.clamp(0, u32::MAX.into()) as u32).to_be_bytes()
}

#[cfg(test)]
mod tests;

//! The reception reports to PSK Reporter ('CL-039-28'): the SenderRecords that wait, the send
//! moments, and the datagrams to the collector.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::mpsc::{Receiver as AnswerReceiver, TryRecvError};
use std::sync::Arc;

use crate::dial::Dial;
use crate::ipfix::{self, Receiver, Report, SenderRecord};
use crate::limits::reception_report_limits::{
    ECLIPSE_HOURS, FLUSH_SEND_MOMENTS, LIMIT_ABOVE_HZ, REPEAT_SECONDS, SEND_SECONDS,
    TEMPLATE_SECONDS, TEMPLATE_SEND_MOMENTS, WAITING_MAX,
};
use crate::limits::reception_report_link::{COLLECTOR_HOST, COLLECTOR_PORT};
use crate::limits::ECLIPSE_MOMENTS;
use crate::message::{CallsignFieldKind, DecodedMessage, PayloadFields, StandardFields};
use crate::neighbours::{OperatingMode, QSOExchangeKind};
use crate::operating_system::begin_to_resolve;
use crate::seams::{MonotonicMs, NameResolutionSeam, ShackTimeReading};

/// The receiver a send moment names; none while there is no send moment, because the shack has
/// no callsign or the station is not active.
pub(crate) type ReceiverNow<'a> = &'a dyn Fn() -> Option<Receiver>;

pub(crate) struct ReceptionReports {
    name_resolution: Arc<dyn NameResolutionSeam>,
    observation_domain: u32,
    eclipse_seconds: Vec<i64>,
    pub dial: Dial,
    /// When a SenderRecord of a callsign was last kept.
    last_kept_seconds: HashMap<String, i64>,
    sender_records: VecDeque<SenderRecord>,
    sending: Option<Sending>,
    /// How many times the sending has started.
    starts: u64,
    /// The number of the last send moment.
    send_moments: u64,
    /// The send moments whose collector is being resolved, in their order.
    outgoing: VecDeque<Outgoing>,
    collector: Collector,
    sequence_number: u32,
    reception_report_lost: bool,
}

/// The sending while the setting is on.
struct Sending {
    next_send: MonotonicMs,
    next_templates: MonotonicMs,
    templates_left: u64,
}

/// The ReceptionReports of a send moment, until the collector's name is resolved.
struct Outgoing {
    start: u64,
    export_seconds: i64,
    reports: Vec<Report>,
    addresses: AnswerReceiver<io::Result<Vec<SocketAddr>>>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Cause {
    SendSeconds,
    BandOrSwitch,
}

const SEND_MS: i64 = SEND_SECONDS * 1000;
const TEMPLATE_MS: i64 = TEMPLATE_SECONDS * 1000;

impl ReceptionReports {
    pub(crate) fn new(
        name_resolution: Arc<dyn NameResolutionSeam>,
        observation_domain: u32,
    ) -> Self {
        ReceptionReports {
            name_resolution,
            observation_domain,
            eclipse_seconds: ECLIPSE_MOMENTS
                .into_iter()
                .filter_map(utc_seconds)
                .collect(),
            dial: Dial::default(),
            last_kept_seconds: HashMap::new(),
            sender_records: VecDeque::new(),
            sending: None,
            starts: 0,
            send_moments: 0,
            outgoing: VecDeque::new(),
            collector: Collector::default(),
            sequence_number: 0,
            reception_report_lost: false,
        }
    }

    pub(crate) fn reception_report_lost(&self) -> bool {
        self.reception_report_lost
    }

    pub(crate) fn start_sending(&mut self, now: MonotonicMs) {
        self.starts += 1;
        self.sending = Some(Sending {
            next_send: MonotonicMs(now.0 + SEND_MS),
            next_templates: MonotonicMs(now.0 + TEMPLATE_MS),
            templates_left: TEMPLATE_SEND_MOMENTS,
        });
    }

    pub(crate) fn end_sending(&mut self, now: ShackTimeReading, receiver: ReceiverNow) {
        self.send_moment(now.monotonic, Cause::BandOrSwitch, now, receiver);
        self.sending = None;
        self.sender_records.clear();
        self.reception_report_lost = false;
    }

    pub(crate) fn band_changed(&mut self, now: ShackTimeReading, receiver: ReceiverNow) {
        self.send_moment(now.monotonic, Cause::BandOrSwitch, now, receiver);
    }

    /// Does what the clocks have brought; called before anything else of `now`.
    ///
    /// Of several send moments of sendSeconds that went by unseen, as while the PC slept, only
    /// the last one comes: what waits goes once, and the others are none and are not counted.
    pub(crate) fn advance(&mut self, now: ShackTimeReading, receiver: ReceiverNow) {
        self.dial.advance(now.monotonic);
        let Some(sending) = &mut self.sending else {
            return;
        };
        let late_ms = now.monotonic.0 - sending.next_send.0;
        if late_ms < 0 {
            return;
        }
        let last = MonotonicMs(now.monotonic.0 - late_ms % SEND_MS);
        sending.next_send = MonotonicMs(last.0 + SEND_MS);
        self.send_moment(last, Cause::SendSeconds, now, receiver);
    }

    fn send_moment(
        &mut self,
        moment: MonotonicMs,
        cause: Cause,
        now: ShackTimeReading,
        receiver: ReceiverNow,
    ) {
        let Some(sending) = &mut self.sending else {
            return;
        };
        let Some(receiver) = receiver() else {
            return;
        };
        self.send_moments += 1;
        let late_ms = moment.0 - sending.next_templates.0;
        if late_ms >= 0 {
            sending.next_templates = MonotonicMs(moment.0 - late_ms % TEMPLATE_MS + TEMPLATE_MS);
            sending.templates_left = TEMPLATE_SEND_MOMENTS;
        }
        let with_templates = sending.templates_left > 0;
        sending.templates_left = sending.templates_left.saturating_sub(1);

        if self.sender_records.is_empty()
            && cause == Cause::SendSeconds
            && !with_templates
            && !self.send_moments.is_multiple_of(FLUSH_SEND_MOMENTS)
        {
            return;
        }
        self.outgoing.push_back(Outgoing {
            start: self.starts,
            export_seconds: now.current_time.seconds(),
            reports: ipfix::reports(
                &receiver,
                self.sender_records.make_contiguous(),
                with_templates,
            ),
            addresses: begin_to_resolve(&self.name_resolution, COLLECTOR_HOST, COLLECTOR_PORT),
        });
        self.sender_records.clear();
    }

    /// Sends the ReceptionReports whose collector is resolved. A later send moment waits for
    /// the ones before it, as its sequence numbers count what they sent.
    pub(crate) fn deliver(&mut self) {
        while let Some(outgoing) = self.outgoing.front() {
            let addresses = match outgoing.addresses.try_recv() {
                Err(TryRecvError::Empty) => return,
                Ok(Ok(addresses)) => addresses,
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => Vec::new(),
            };
            let Some(outgoing) = self.outgoing.pop_front() else {
                return;
            };
            let of_this_sending = self.sending.is_some() && outgoing.start == self.starts;
            for report in &outgoing.reports {
                let mut sent = false;
                if !addresses.is_empty() {
                    let datagram = ipfix::datagram(
                        report,
                        outgoing.export_seconds,
                        self.sequence_number,
                        self.observation_domain,
                    );
                    sent = self.collector.take(&datagram, &addresses);
                    self.sequence_number = self.sequence_number.wrapping_add(report.senders);
                }
                if of_this_sending {
                    self.reception_report_lost = !sent;
                }
            }
        }
    }

    /// Keeps a SenderRecord of a decoded message where it is to be reported.
    pub(crate) fn decoded_message(
        &mut self,
        message: &DecodedMessage,
        callsign: &str,
        grid_locator: &str,
        operating_mode: OperatingMode,
        now: ShackTimeReading,
    ) {
        let now_seconds = now.current_time.seconds();
        let dial_hz = self.dial.holds_for_message(operating_mode, now_seconds);
        if self.sending.is_none() || callsign.is_empty() {
            return;
        }
        let Some(dial_hz) = dial_hz else {
            return;
        };
        let Some((sender, grid)) = sender_of(message) else {
            return;
        };
        if names_shack(&message.content, callsign, grid_locator) {
            return;
        }
        let frequency_hz = (dial_hz + message.frequency_hz + 0.5).floor() as i64;
        if !self.may_be_kept(sender, frequency_hz, now_seconds) {
            return;
        }
        self.last_kept_seconds
            .insert(sender.to_owned(), now_seconds);
        if self.sender_records.len() == WAITING_MAX {
            self.sender_records.pop_front();
        }
        self.sender_records.push_back(SenderRecord {
            callsign: sender.to_owned(),
            grid: grid.map(str::to_owned),
            frequency_hz,
            snr_db: message.snr_db,
            operating_mode,
            flow_start_seconds: message.period_start_ms.div_euclid(1000),
        });
    }

    fn may_be_kept(&self, callsign: &str, frequency_hz: i64, now_seconds: i64) -> bool {
        let repeated = self
            .last_kept_seconds
            .get(callsign)
            .is_some_and(|last| now_seconds - last <= REPEAT_SECONDS);
        !repeated
            || frequency_hz > LIMIT_ABOVE_HZ
            || self
                .eclipse_seconds
                .iter()
                .any(|moment| (now_seconds - moment).abs() <= ECLIPSE_HOURS * 3600)
    }
}

/// The callsign and the grid locator a decoded message reports; none when it reports no station.
fn sender_of(message: &DecodedMessage) -> Option<(&str, Option<&str>)> {
    let Some(PayloadFields::Standard(fields)) = &message.fields else {
        return None;
    };
    if message.low_confidence || fields.from_callsign.callsign_kind != CallsignFieldKind::IsCallsign
    {
        return None;
    }
    let callsign = fields.from_callsign.text.as_deref()?.trim();
    let grid = match fields.exchange.exchange_kind {
        QSOExchangeKind::Grid => fields.exchange.text_value.as_deref(),
        _ => None,
    }
    .map(str::trim)
    .filter(|text| !text.is_empty());
    (!callsign.is_empty() && (grid.is_some() || is_cq(fields))).then_some((callsign, grid))
}

/// The message goes to CQ, with or without a CQ directive.
fn is_cq(fields: &StandardFields) -> bool {
    fields.to_callsign.callsign_kind == CallsignFieldKind::IsToken
        && fields
            .to_callsign
            .text
            .as_deref()
            .and_then(|token| token.trim().strip_prefix("CQ"))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '_']))
}

/// The text holds the base of the shack's callsign and the first four characters of its grid
/// locator, which every text holds while the shack has none.
fn names_shack(content: &str, callsign: &str, grid_locator: &str) -> bool {
    let grid: String = grid_locator.chars().take(4).collect();
    content.contains(&base_callsign(callsign)) && content.contains(&grid.to_ascii_uppercase())
}

/// The endings of step 3 of 'CL-055-03' that are no single digit.
const ENDINGS: [&str; 13] = [
    "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
];

/// The base of a callsign ('CL-039-28').
fn base_callsign(callsign: &str) -> String {
    let callsign = callsign.trim().to_ascii_uppercase();
    let mut base = callsign.as_str();
    while let Some((before, ending)) = base.rsplit_once('/') {
        let is_digit = ending.len() == 1 && ending.bytes().all(|b| b.is_ascii_digit());
        if !is_digit && !ENDINGS.contains(&ending) {
            break;
        }
        base = before;
    }
    match base.split_once('/') {
        Some((before, after)) if after.len() >= before.len() => after,
        Some((before, _)) => before,
        None => base,
    }
    .to_owned()
}

/// The Unix time of a moment of eclipseMoments, "YYYY-MM-DDThh:mm:ssZ".
fn utc_seconds(moment: &str) -> Option<i64> {
    let (date, time) = moment.strip_suffix('Z')?.split_once('T')?;
    let [year, month, day] = three_numbers(date, '-')?;
    let [hour, minute, second] = three_numbers(time, ':')?;
    // The days since the Unix epoch, with the year taken from March to February.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1;
    const DAYS_TO_1970: i64 = 719_468;
    Some(((days - DAYS_TO_1970) * 24 + hour) * 3600 + minute * 60 + second)
}

fn three_numbers(text: &str, separator: char) -> Option<[i64; 3]> {
    let numbers: Option<Vec<i64>> = text.split(separator).map(|n| n.parse().ok()).collect();
    numbers?.try_into().ok()
}

/// The way to the collector. Each socket is kept for the run, because the collector knows the
/// templates by the port they came from.
#[derive(Default)]
struct Collector {
    ipv4: Option<UdpSocket>,
    ipv6: Option<UdpSocket>,
}

impl Collector {
    /// Sends a datagram to the first address to which the PC takes it. A UDP socket hands it to
    /// the PC and waits for no network.
    fn take(&mut self, datagram: &[u8], addresses: &[SocketAddr]) -> bool {
        addresses.iter().any(|address| {
            let (socket, own_address): (_, SocketAddr) = match address {
                SocketAddr::V4(_) => (&mut self.ipv4, (Ipv4Addr::UNSPECIFIED, 0).into()),
                SocketAddr::V6(_) => (&mut self.ipv6, (Ipv6Addr::UNSPECIFIED, 0).into()),
            };
            if socket.is_none() {
                *socket = UdpSocket::bind(own_address).ok();
            }
            socket
                .as_ref()
                .is_some_and(|socket| socket.send_to(datagram, address).is_ok())
        })
    }
}

#[cfg(test)]
mod tests;

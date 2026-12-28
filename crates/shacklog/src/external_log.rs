//! WsjtRustShackLog::ExternalLogLink: the links to the UDPTargets and what goes over them
//! ('CL-040-01', 'CL-040-07', 'CL-040-04', 'CL-040-10', 'CL-112-05').
//!
//! The fields of each message are those WSJT-X sends: Network/NetworkMessage.hpp describes them,
//! and statusUpdate, postDecode and acceptQSO of widgets/mainwindow.cpp fill them. WSJT-X has one
//! UDP server; here each UDPTarget of a list has a link, so that several log programs get the
//! messages at once.

use std::net::Ipv4Addr;

use wsjt_rust_bandpicture::{
    Activity, OperatingMode, QSOExchangeKind, StationDecode, StationStatus,
};
use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::{UDPMessage, UDPTarget};

use crate::dates;
use crate::figures::operating_mode_figures::{FT4_PERIOD_MS, FT8_PERIOD_MS};
use crate::limits::protocol_values::{
    DECODE_HOLD_SHARE, FIRST_SCHEMA, INSTANCE_NAME, PULSE_SECONDS, SCHEMA_MAX,
};
use crate::port::{UDPCondition, UDPTargetCondition};
use crate::protocol::{self, Datagram, MessageType};
use crate::record::{self, ADIF_VERSION, PROGRAM_ID};
use crate::seams::{
    LinkOpening, MulticastInterface, MulticastOptions, PassedTimeMs, UdpLink, UdpOpening, UdpSeam,
};

/// PULSE_SECONDS in ms.
const PULSE_MS: i64 = PULSE_SECONDS * 1000;
/// The value of Frequency Tolerance and T/R Period that the source reads as not applicable.
const NOT_APPLICABLE: u32 = u32::MAX;

/// One UDPTarget of the list and its link.
struct Link {
    target: UDPTarget,
    /// The opening while it has not ended.
    opening: Option<Box<dyn UdpOpening>>,
    socket: Option<Box<dyn UdpLink>>,
    schema: u32,
    condition: Option<UDPCondition>,
    next_pulse: PassedTimeMs,
}

/// What a station's Status carries, but its Id.
#[derive(Debug, Clone, PartialEq)]
struct StatusFields {
    dial_frequency_hz: u64,
    mode: &'static str,
    dx_call: String,
    report: String,
    tx_enabled: bool,
    transmitting: bool,
    decoding: bool,
    rx_df_hz: u32,
    tx_df_hz: u32,
    de_call: String,
    de_grid: String,
    dx_grid: String,
    special_operation_mode: u8,
    tx_message: String,
}

/// What the link keeps of a station for its Status.
struct Station {
    letter: String,
    other_callsign: Option<String>,
    clicked: Option<String>,
    dx_from_other: bool,
    status: Option<StatusFields>,
}

/// The externalLogMessages connection.
pub(crate) struct ExternalLog {
    links: Vec<Link>,
    conditions: Vec<UDPTargetCondition>,
    stations: Vec<Station>,
    cleared_at: Vec<(String, PassedTimeMs)>,
    version: String,
}

impl ExternalLog {
    /// The connection of the program of `version`, with no link.
    pub(crate) fn new(version: String) -> Self {
        ExternalLog {
            links: Vec::new(),
            conditions: Vec::new(),
            stations: Vec::new(),
            cleared_at: Vec::new(),
            version,
        }
    }

    /// ShackLog::udpConditions.
    pub(crate) fn conditions(&self) -> &[UDPTargetCondition] {
        &self.conditions
    }

    /// Opens a link to each of `targets`, as shackInService turns true.
    pub(crate) fn open_all(
        &mut self,
        targets: Vec<UDPTarget>,
        udp: &mut dyn UdpSeam,
        statuses: &[StationStatus],
        now: PassedTimeMs,
    ) {
        self.status_changed(statuses);
        for target in targets {
            self.open(target, udp, now);
        }
        self.update_conditions();
    }

    /// Close on each link that selects it, then every link closes, as shackInService turns false.
    pub(crate) fn close_all(&mut self) {
        for index in 0..self.links.len() {
            self.close_link(index);
        }
        self.links.clear();
        self.update_conditions();
    }

    /// The UDPTargets became `targets` while the shack is in service.
    pub(crate) fn targets_changed(
        &mut self,
        targets: Vec<UDPTarget>,
        udp: &mut dyn UdpSeam,
        statuses: &[StationStatus],
        now: PassedTimeMs,
    ) {
        self.status_changed(statuses);
        let mut old: Vec<Option<Link>> = std::mem::take(&mut self.links)
            .into_iter()
            .map(Some)
            .collect();
        let mut kept: Vec<Option<Link>> = Vec::with_capacity(targets.len());
        for target in &targets {
            let same = old
                .iter()
                .position(|l| l.as_ref().is_some_and(|l| same_link(&l.target, target)));
            kept.push(same.and_then(|index| old[index].take()).map(|mut link| {
                link.target = target.clone();
                link
            }));
        }
        // Those that left the list or changed get Close first, by their selection before.
        self.links = old.into_iter().flatten().collect();
        for index in 0..self.links.len() {
            self.close_link(index);
        }
        self.links.clear();
        for (target, link) in targets.into_iter().zip(kept) {
            match link {
                Some(link) => self.links.push(link),
                None => self.open(target, udp, now),
            }
        }
        self.update_conditions();
    }

    /// Opens the links whose opening has ended, takes the datagrams that arrived and gives each
    /// link due its Heartbeat.
    pub(crate) fn run(&mut self, now: PassedTimeMs) {
        for index in 0..self.links.len() {
            self.ask_opening(index, now);
        }
        for link in &mut self.links {
            let Some(socket) = link.socket.as_mut() else {
                continue;
            };
            for datagram in socket.received() {
                if let Some(schema) = protocol::readable_schema(&datagram) {
                    link.schema = link.schema.max(schema);
                }
            }
        }
        for index in 0..self.links.len() {
            let link = &self.links[index];
            if link.socket.is_some() && now >= link.next_pulse {
                self.links[index].next_pulse = PassedTimeMs(now.0.saturating_add(PULSE_MS));
                self.heartbeats(index);
            }
        }
        self.update_conditions();
    }

    /// The stations' Status after a change of a StationStatus.
    pub(crate) fn status_changed(&mut self, statuses: &[StationStatus]) {
        self.refresh(statuses);
        self.send_changed_statuses(statuses);
    }

    /// The station's DX call after a click in its Band Activity.
    pub(crate) fn dx_call_given(
        &mut self,
        letter: &str,
        callsign: &str,
        statuses: &[StationStatus],
    ) {
        self.refresh(statuses);
        if let Some(station) = self.stations.iter_mut().find(|s| s.letter == letter) {
            station.clicked = Some(callsign.to_owned());
            station.dx_from_other = false;
        } else {
            self.stations.push(Station {
                letter: letter.to_owned(),
                other_callsign: None,
                clicked: Some(callsign.to_owned()),
                dx_from_other: false,
                status: None,
            });
        }
        self.send_changed_statuses(statuses);
    }

    /// A decoded message of a station, sent as Decode unless its hold runs. The hold is that of
    /// no_decodes_to_UDP of WSJT-X (widgets/mainwindow.cpp): a message decoded late, after a band
    /// change, is of the band before, and the external log would show it on the new one.
    pub(crate) fn decode(&mut self, decode: &StationDecode, now: PassedTimeMs) {
        let period_ms = match decode.operating_mode {
            OperatingMode::Ft8 => FT8_PERIOD_MS,
            OperatingMode::Ft4 => FT4_PERIOD_MS,
        };
        // Rounded, since the product of a share can lie just beside the whole ms it means.
        let hold_ms = (DECODE_HOLD_SHARE * period_ms as f64).round() as i64;
        let held = self
            .cleared_at
            .iter()
            .find(|(letter, _)| *letter == decode.station_letter)
            .is_some_and(|(_, at)| now.0.saturating_sub(at.0) < hold_ms);
        if held {
            return;
        }
        let id = station_id(&decode.station_letter);
        let message = &decode.decoded_message;
        let time_ms = message.period_start_ms.rem_euclid(dates::MS_PER_DAY) / 1000 * 1000;
        let marker = match decode.operating_mode {
            OperatingMode::Ft8 => "~",
            OperatingMode::Ft4 => "+",
        };
        self.broadcast(UDPMessage::Decode, |schema| {
            let mut d = Datagram::new(schema, MessageType::Decode, &id);
            d.bool(true)
                .time(time_ms)
                .i32(message.snr_db)
                .f64(message.dt_s)
                .u32(whole_hz(message.frequency_hz))
                .utf8(marker)
                .utf8(&message.content)
                .bool(message.low_confidence)
                .bool(false);
            d.into_bytes()
        });
    }

    /// Clear for a station's DecodesCleared; its decode hold begins.
    pub(crate) fn cleared(&mut self, letter: &str, now: PassedTimeMs) {
        match self.cleared_at.iter_mut().find(|(l, _)| l == letter) {
            Some(entry) => entry.1 = now,
            None => self.cleared_at.push((letter.to_owned(), now)),
        }
        let id = station_id(letter);
        self.broadcast(UDPMessage::Clear, |schema| {
            Datagram::new(schema, MessageType::Clear, &id).into_bytes()
        });
    }

    /// QSO Logged and Logged ADIF of a record of the station `letter`. Logged ADIF has the header of
    /// WSJT-X (MessageClient::logged_ADIF) but for its programid, and leaves out what tells only of
    /// the shack log's own uploads to LoTW.
    pub(crate) fn logged(&mut self, letter: &str, record: &ShackLogRecord) {
        let id = station_id(letter);
        let start = dates::moment_ms(&record.qso_date, &record.time_on).unwrap_or(0);
        let end = match (&record.qso_date_off, &record.time_off) {
            (Some(date), Some(time)) => dates::moment_ms(date, time).unwrap_or(start),
            _ => start,
        };
        let text = |v: &Option<String>| v.clone().unwrap_or_default();
        let mode = record::adif_mode(&record.mode, record.submode.as_deref());
        let tx_hz = record
            .freq
            .as_deref()
            .and_then(record::freq_hz)
            .unwrap_or(0);
        self.broadcast(UDPMessage::QsoLogged, |schema| {
            let mut d = Datagram::new(schema, MessageType::QsoLogged, &id);
            d.date_time(end)
                .utf8(&record.call)
                .utf8(&text(&record.gridsquare))
                .u64(tx_hz)
                .utf8(&mode)
                .utf8(&text(&record.rst_sent))
                .utf8(&text(&record.rst_rcvd))
                .utf8(&text(&record.tx_pwr))
                .utf8(&text(&record.comment))
                .utf8(&text(&record.name))
                .date_time(start)
                .utf8(&text(&record.operator))
                .utf8(&text(&record.station_callsign))
                .utf8(&text(&record.my_gridsquare))
                .utf8(&text(&record.stx_string))
                .utf8(&text(&record.srx_string))
                .utf8(&text(&record.prop_mode))
                .utf8(&text(&record.sat_name))
                .utf8(&text(&record.sat_mode))
                .utf8(&text(&record.freq_rx));
            d.into_bytes()
        });
        let adif = format!(
            "\n{}\n{}\n<EOH>\n{} <EOR>",
            record::field("adif_ver", ADIF_VERSION),
            record::field("programid", PROGRAM_ID),
            record::fields_text(record, &["lotw_qsl_sent", "lotw_qslsdate"])
        );
        self.broadcast(UDPMessage::LoggedAdif, |schema| {
            let mut d = Datagram::new(schema, MessageType::LoggedAdif, &id);
            d.utf8(&adif);
            d.into_bytes()
        });
    }

    /// Adds the link of `target` and begins its opening; an opening that ends in this call
    /// opens the link in it.
    fn open(&mut self, target: UDPTarget, udp: &mut dyn UdpSeam, now: PassedTimeMs) {
        let mut link = Link {
            opening: None,
            socket: None,
            schema: FIRST_SCHEMA,
            condition: None,
            next_pulse: PassedTimeMs(now.0.saturating_add(PULSE_MS)),
            target,
        };
        if link.target.enabled && link.target.port != 0 {
            let opening = u16::try_from(link.target.port)
                .ok()
                .map(|port| LinkOpening {
                    address: link.target.address.clone(),
                    port,
                    multicast: MulticastOptions {
                        ttl: u32::try_from(link.target.multicast_ttl.clamp(0, 255)).unwrap_or(1),
                        // One interface, where WSJT-X sends each datagram through every one of
                        // its list (Network/MessageClient.cpp): a UDPTarget for each does the same.
                        interface: link
                            .target
                            .multicast_interface
                            .as_deref()
                            .and_then(multicast_interface),
                        loopback: true,
                    },
                });
            match opening {
                Some(opening) => link.opening = Some(udp.open(&opening)),
                None => link.condition = Some(UDPCondition::SocketUnavailable),
            }
        }
        self.links.push(link);
        self.ask_opening(self.links.len() - 1, now);
    }

    /// Asks the opening of the link at `index` whether it has ended; a link that opens sends its
    /// Heartbeat and the Status of each station, and pulses from `now`.
    fn ask_opening(&mut self, index: usize, now: PassedTimeMs) {
        let link = &mut self.links[index];
        let Some(ended) = link.opening.as_mut().and_then(|opening| opening.ended()) else {
            return;
        };
        link.opening = None;
        match ended {
            Ok(socket) => link.socket = Some(socket),
            Err(_) => {
                link.condition = Some(UDPCondition::SocketUnavailable);
                return;
            }
        }
        link.next_pulse = PassedTimeMs(now.0.saturating_add(PULSE_MS));
        self.heartbeats(index);
        let statuses: Vec<(String, StatusFields)> = self
            .stations
            .iter()
            .filter_map(|s| Some((s.letter.clone(), s.status.clone()?)))
            .collect();
        for (letter, fields) in statuses {
            self.send_status(index, &letter, &fields);
        }
    }

    /// Close for each station on the link at `index` where it selects Close; the link closes.
    fn close_link(&mut self, index: usize) {
        let letters: Vec<String> = self.stations.iter().map(|s| s.letter.clone()).collect();
        for letter in letters {
            let id = station_id(&letter);
            self.send(index, UDPMessage::Close, &|schema| {
                Datagram::new(schema, MessageType::Close, &id).into_bytes()
            });
        }
        self.links[index].socket = None;
    }

    fn heartbeats(&mut self, index: usize) {
        let letters: Vec<String> = self.stations.iter().map(|s| s.letter.clone()).collect();
        let version = self.version.clone();
        for letter in letters {
            let id = station_id(&letter);
            self.send(index, UDPMessage::Heartbeat, &|schema| {
                let mut d = Datagram::new(schema, MessageType::Heartbeat, &id);
                d.u32(SCHEMA_MAX).utf8(&version).utf8("");
                d.into_bytes()
            });
        }
    }

    /// Takes the stations and their QSO's other station from `statuses`.
    fn refresh(&mut self, statuses: &[StationStatus]) {
        for status in statuses {
            let station = match self
                .stations
                .iter_mut()
                .position(|s| s.letter == status.station_letter)
            {
                Some(index) => &mut self.stations[index],
                None => {
                    self.stations.push(Station {
                        letter: status.station_letter.clone(),
                        other_callsign: None,
                        clicked: None,
                        dx_from_other: false,
                        status: None,
                    });
                    self.stations.last_mut().expect("a station was just pushed")
                }
            };
            if station.other_callsign != status.other_callsign {
                station.other_callsign = status.other_callsign.clone();
                station.dx_from_other = true;
            }
        }
    }

    fn send_changed_statuses(&mut self, statuses: &[StationStatus]) {
        for status in statuses {
            let Some(index) = self
                .stations
                .iter()
                .position(|s| s.letter == status.station_letter)
            else {
                continue;
            };
            let fields = status_fields(status, &self.stations[index]);
            if self.stations[index].status.as_ref() == Some(&fields) {
                continue;
            }
            self.stations[index].status = Some(fields.clone());
            for link in 0..self.links.len() {
                self.send_status(link, &status.station_letter, &fields);
            }
        }
        self.update_conditions();
    }

    fn send_status(&mut self, index: usize, letter: &str, fields: &StatusFields) {
        let id = station_id(letter);
        self.send(index, UDPMessage::Status, &|schema| {
            let mut d = Datagram::new(schema, MessageType::Status, &id);
            d.u64(fields.dial_frequency_hz)
                .utf8(fields.mode)
                .utf8(&fields.dx_call)
                .utf8(&fields.report)
                .utf8(fields.mode)
                .bool(fields.tx_enabled)
                .bool(fields.transmitting)
                .bool(fields.decoding)
                .u32(fields.rx_df_hz)
                .u32(fields.tx_df_hz)
                .utf8(&fields.de_call)
                .utf8(&fields.de_grid)
                .utf8(&fields.dx_grid)
                .bool(false)
                .utf8("")
                .bool(false)
                .u8(fields.special_operation_mode)
                .u32(NOT_APPLICABLE)
                .u32(NOT_APPLICABLE)
                .utf8(&id)
                .utf8(&fields.tx_message);
            d.into_bytes()
        });
    }

    fn broadcast(&mut self, message: UDPMessage, build: impl Fn(u32) -> Vec<u8>) {
        for index in 0..self.links.len() {
            self.send(index, message, &build);
        }
        self.update_conditions();
    }

    /// Sends a datagram, built for the link's header schema, where the link is open and its
    /// UDPTarget selects `message`.
    fn send(&mut self, index: usize, message: UDPMessage, build: &dyn Fn(u32) -> Vec<u8>) {
        let link = &mut self.links[index];
        if !link.target.messages.contains(&message) {
            return;
        }
        let Some(socket) = link.socket.as_mut() else {
            return;
        };
        match socket.send(&build(link.schema)) {
            Ok(()) => {
                if link.condition == Some(UDPCondition::SendFailed) {
                    link.condition = None;
                }
            }
            Err(_) => link.condition = Some(UDPCondition::SendFailed),
        }
    }

    fn update_conditions(&mut self) {
        self.conditions = self
            .links
            .iter()
            .filter_map(|l| {
                Some(UDPTargetCondition {
                    address: l.target.address.clone(),
                    port: l.target.port,
                    condition: l.condition?,
                })
            })
            .collect();
    }
}

/// Two UDPTargets that share a link: the same address, port, enabled, multicastTtl and
/// multicastInterface.
fn same_link(a: &UDPTarget, b: &UDPTarget) -> bool {
    a.address == b.address
        && a.port == b.port
        && a.enabled == b.enabled
        && a.multicast_ttl == b.multicast_ttl
        && a.multicast_interface == b.multicast_interface
}

/// UDPTarget::multicastInterface: an IPv4 address in dotted decimal form, or an IPv6 interface
/// index from 1.
fn multicast_interface(text: &str) -> Option<MulticastInterface> {
    if let Ok(address) = text.parse::<Ipv4Addr>() {
        return Some(MulticastInterface::V4Address(address));
    }
    text.parse::<u32>()
        .ok()
        .filter(|index| *index >= 1)
        .map(MulticastInterface::V6Index)
}

/// A station's Id: the instance name, " - " and its letter ('CL-040-01').
fn station_id(letter: &str) -> String {
    format!("{INSTANCE_NAME} - {letter}")
}

/// A frequency or an offset in whole Hz, as the protocol's quint32 carries it.
fn whole_hz(hz: f64) -> u32 {
    // The cast saturates and gives 0 for NaN.
    hz.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn status_fields(status: &StationStatus, station: &Station) -> StatusFields {
    let dx_call = if station.dx_from_other {
        station.other_callsign.clone().unwrap_or_default()
    } else {
        station.clicked.clone().unwrap_or_default()
    };
    let dx_grid = if station.dx_from_other && station.other_callsign.is_some() {
        status.other_grid.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let report = status
        .report_sent
        .as_ref()
        .filter(|r| r.exchange_kind == QSOExchangeKind::Report)
        .and_then(|r| r.numeric_value)
        // A plain decimal number, as WSJT-X's statusUpdate sends it, without a plus sign.
        .map(|n| n.to_string())
        .unwrap_or_default();
    StatusFields {
        dial_frequency_hz: status
            .dial_frequency_hz
            .map(|hz| hz.round().clamp(0.0, u64::MAX as f64) as u64)
            .unwrap_or(0),
        mode: match status.operating_mode {
            OperatingMode::Ft8 => "FT8",
            OperatingMode::Ft4 => "FT4",
        },
        dx_call,
        report,
        tx_enabled: status.auto_on,
        transmitting: status.on_air,
        decoding: status.decoding,
        rx_df_hz: whole_hz(status.rx_offset_hz),
        tx_df_hz: whole_hz(status.tx_offset_hz),
        de_call: status.callsign.clone(),
        de_grid: status.grid_locator.clone(),
        dx_grid,
        special_operation_mode: match status.activity_in_force {
            Activity::None => 0,
            Activity::NaVhf => 1,
            Activity::EuVhf => 2,
            Activity::FieldDay => 3,
            Activity::Rtty => 4,
            Activity::WwDigi => 5,
            Activity::Hound => 7,
            Activity::ArrlDigi => 8,
        },
        tx_message: status.message_to_send.clone().unwrap_or_default(),
    }
}

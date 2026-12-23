//! WsjtRustBandPicture::PSKSpotLink: the session with the broker of PSK Reporter's spots.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use rustls::ClientConfig;

use crate::broker_connection::{tls_config, BrokerConnection, Opening};
use crate::limits::feed_session::{
    BROKER_HOST, BROKER_PORT, FIRST_RETRY_SECONDS, KEEP_ALIVE_SECONDS, MAX_RETRY_SECONDS,
    STABLE_SESSION_SECONDS, STEP_WAIT_SECONDS,
};
use crate::mqtt::{self, FromBroker, NotTaken};
use crate::operating_system::begin_to_resolve;
use crate::port::{FeedCondition, PSKSpot};
use crate::seams::{
    AcceptedRootsSeam, FeedInputs, FeedSpotsWanted, MonotonicMs, NameResolutionSeam, PskSpotsSeam,
    RootCertificate,
};

/// WsjtRustBandPicture::PSKSpotLink ('CL-039-27'), the filler of PskSpotsSeam. Each band picture
/// has one of its own.
pub struct PSKSpotLink {
    name_resolution: Arc<dyn NameResolutionSeam>,
    accepted_roots: Box<dyn AcceptedRootsSeam>,
    condition: FeedCondition,
    stage: Stage,
    /// The values of the last `run` whose changes end an attempt or a session.
    slice_live: bool,
    callsign: String,
    /// The next attempt is the first since the station became active.
    first_since_active: bool,
    /// When the wait since the last end is over, and how long it was.
    wait: Option<(MonotonicMs, i64)>,
}

/// How far the attempt or the session has come.
enum Stage {
    /// No attempt runs and no session is held.
    Idle,
    /// The broker's name is being resolved.
    Resolving {
        target: Target,
        addresses: Receiver<io::Result<Vec<SocketAddr>>>,
    },
    /// An address is asked to take the connection; `others` are tried after it.
    Opening {
        target: Target,
        opening: Opening,
        others: VecDeque<SocketAddr>,
        since: MonotonicMs,
    },
    /// The connection is open.
    Open(Box<Open>),
}

/// The broker of an attempt, as it was named when the attempt began.
struct Target {
    host: String,
    tls: Arc<ClientConfig>,
}

struct Open {
    connection: BrokerConnection,
    opened: MonotonicMs,
    phase: Phase,
}

enum Phase {
    /// The TLS handshake runs; its next answer is awaited since then.
    Securing { since: MonotonicMs },
    /// The CONNECT is sent; the CONNACK is awaited since then.
    Asking { since: MonotonicMs },
    /// The session is held.
    Held(Session),
}

struct Session {
    /// The filters of the subscriptions the connection holds or has asked for.
    filters: Vec<String>,
    last_packet_id: u16,
    /// The SUBSCRIBEs and UNSUBSCRIBEs not answered yet, by packet identifier.
    unanswered: HashMap<u16, Asked>,
    pings_unanswered: u32,
    last_came: MonotonicMs,
    last_sent: MonotonicMs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    Subscribe,
    Unsubscribe,
}

/// The attempt or the session has ended by itself.
struct EndedByItself;

/// The connection's own silence after which a PINGREQ goes, well before keepAliveSeconds.
const PING_AFTER_MS: i64 = KEEP_ALIVE_SECONDS * 1000 * 3 / 4;
/// One and a half times keepAliveSeconds.
const BROKER_SILENCE_MS: i64 = KEEP_ALIVE_SECONDS * 1000 * 3 / 2;
const STEP_WAIT_MS: i64 = STEP_WAIT_SECONDS * 1000;

impl PSKSpotLink {
    /// The connection before its first attempt, its FeedCondition off. It reaches the network
    /// in `run` only.
    ///
    /// The TCP connection goes to the addresses `name_resolution` gives. The certificate chain
    /// is checked for the host the resolution was asked for, whatever its addresses, and for
    /// the PC clock's date.
    pub fn new(
        name_resolution: Arc<dyn NameResolutionSeam>,
        accepted_roots: Box<dyn AcceptedRootsSeam>,
    ) -> Self {
        PSKSpotLink {
            name_resolution,
            accepted_roots,
            condition: FeedCondition::Off,
            stage: Stage::Idle,
            slice_live: false,
            callsign: String::new(),
            first_since_active: false,
            wait: None,
        }
    }

    /// Ends what runs or is held because the band picture's inputs changed.
    fn end_by_change(&mut self, now: MonotonicMs) {
        match std::mem::replace(&mut self.stage, Stage::Idle) {
            Stage::Idle => {}
            Stage::Resolving { .. } | Stage::Opening { .. } => self.begin_wait(None, now),
            Stage::Open(mut open) => {
                if matches!(open.phase, Phase::Held(_)) {
                    open.connection.send(&mqtt::DISCONNECT);
                }
                open.connection.close();
                self.begin_wait(Some(open.opened), now);
            }
        }
    }

    /// Begins the wait after an end; `opened` is when its connection opened, if it had one.
    fn begin_wait(&mut self, opened: Option<MonotonicMs>, now: MonotonicMs) {
        let stable = opened.is_some_and(|o| now.0 - o.0 >= STABLE_SESSION_SECONDS * 1000);
        let seconds = match self.wait {
            Some((_, last)) if !stable => (2 * last).min(MAX_RETRY_SECONDS),
            _ => FIRST_RETRY_SECONDS,
        };
        self.wait = Some((MonotonicMs(now.0 + seconds * 1000), seconds));
    }

    fn attempt_may_begin(&self, now: MonotonicMs) -> bool {
        matches!(self.stage, Stage::Idle)
            && !self.callsign.is_empty()
            && (self.first_since_active || self.wait.map_or(true, |(over, _)| now >= over))
    }

    fn begin_attempt(&mut self, inputs: &FeedInputs) {
        let (host, port) = broker(inputs.psk_spots_broker.as_deref());
        self.first_since_active = false;
        self.condition = FeedCondition::Connecting;
        self.stage = Stage::Resolving {
            addresses: begin_to_resolve(&self.name_resolution, &host, port),
            target: Target {
                host,
                tls: tls_config(self.accepted_roots.accepted_roots()),
            },
        };
    }

    /// Takes the attempt or the session as far as the network lets it go now.
    fn go_on(&mut self, inputs: &FeedInputs, now: MonotonicMs, spots: &mut Vec<PSKSpot>) {
        loop {
            let mut opened = None;
            let next = match std::mem::replace(&mut self.stage, Stage::Idle) {
                Stage::Idle => return,
                Stage::Resolving { target, addresses } => match addresses.try_recv() {
                    Err(TryRecvError::Empty) => {
                        self.stage = Stage::Resolving { target, addresses };
                        return;
                    }
                    Ok(Ok(addresses)) => open_next(target, addresses.into(), now),
                    Ok(Err(_)) | Err(TryRecvError::Disconnected) => Err(EndedByItself),
                },
                Stage::Opening {
                    target,
                    mut opening,
                    others,
                    since,
                } => match opening.is_taken() {
                    Ok(false) if now.0 - since.0 < STEP_WAIT_MS => {
                        self.stage = Stage::Opening {
                            target,
                            opening,
                            others,
                            since,
                        };
                        return;
                    }
                    Ok(true) => secure(target, opening, now),
                    _ => {
                        // Given up before the next address is asked.
                        drop(opening);
                        open_next(target, others, now)
                    }
                },
                Stage::Open(mut open) => {
                    opened = Some(open.opened);
                    let went_on = open.go_on(inputs, now, spots);
                    if matches!(open.phase, Phase::Held(_)) {
                        self.condition = FeedCondition::Connected;
                    }
                    match went_on {
                        Ok(()) => {
                            self.stage = Stage::Open(open);
                            return;
                        }
                        Err(ended) => {
                            open.connection.close();
                            Err(ended)
                        }
                    }
                }
            };
            match next {
                Ok(stage) => self.stage = stage,
                Err(EndedByItself) => {
                    self.condition = FeedCondition::Error;
                    self.begin_wait(opened, now);
                    return;
                }
            }
        }
    }
}

impl PskSpotsSeam for PSKSpotLink {
    fn run(&mut self, inputs: &FeedInputs, now: MonotonicMs) -> Vec<PSKSpot> {
        let mut spots = Vec::new();
        if inputs.slice_live && !self.slice_live {
            self.first_since_active = true;
        }
        self.slice_live = inputs.slice_live;
        let callsign_changed = self.callsign != inputs.callsign;
        self.callsign.clone_from(&inputs.callsign);

        // The order of FeedLife for what comes at one moment.
        if !(inputs.slice_live && inputs.psk_spots_read) {
            self.end_by_change(now);
            self.condition = FeedCondition::Off;
            return spots;
        }
        if self.condition == FeedCondition::Off {
            self.condition = FeedCondition::Connecting;
        }
        if callsign_changed {
            self.end_by_change(now);
            if self.condition == FeedCondition::Connected {
                self.condition = FeedCondition::Connecting;
            }
        }
        self.go_on(inputs, now, &mut spots);
        if self.attempt_may_begin(now) {
            self.begin_attempt(inputs);
        }
        spots
    }

    fn feed_condition(&self) -> FeedCondition {
        self.condition
    }
}

/// Asks the first of `addresses` that can be asked to take a connection.
fn open_next(
    target: Target,
    mut addresses: VecDeque<SocketAddr>,
    now: MonotonicMs,
) -> Result<Stage, EndedByItself> {
    while let Some(address) = addresses.pop_front() {
        if let Ok(opening) = Opening::begin(address) {
            return Ok(Stage::Opening {
                target,
                opening,
                others: addresses,
                since: now,
            });
        }
    }
    Err(EndedByItself)
}

fn secure(target: Target, opening: Opening, now: MonotonicMs) -> Result<Stage, EndedByItself> {
    let connection =
        BrokerConnection::secure(opening, &target.host, target.tls).map_err(|_| EndedByItself)?;
    Ok(Stage::Open(Box::new(Open {
        connection,
        opened: now,
        phase: Phase::Securing { since: now },
    })))
}

impl Open {
    /// Takes what came, sends what is due, and ends what waited too long.
    fn go_on(
        &mut self,
        inputs: &FeedInputs,
        now: MonotonicMs,
        spots: &mut Vec<PSKSpot>,
    ) -> Result<(), EndedByItself> {
        let exchange = self.connection.exchange();
        if let Phase::Securing { since } = &mut self.phase {
            if exchange.handshake_answer {
                *since = now;
            }
            if !exchange.ended && self.connection.is_secured() {
                self.connection.send(&mqtt::connect(
                    &client_id(inputs),
                    KEEP_ALIVE_SECONDS as u16,
                ));
                self.phase = Phase::Asking { since: now };
            }
        }
        if let (Phase::Held(session), true) = (&mut self.phase, exchange.came) {
            session.last_came = now;
        }
        while let Some(packet) = self.next_packet()? {
            self.take(packet, now, spots)?;
        }
        if exchange.ended {
            return Err(EndedByItself);
        }
        match &mut self.phase {
            Phase::Securing { since } | Phase::Asking { since } => {
                if now.0 - since.0 >= STEP_WAIT_MS {
                    return Err(EndedByItself);
                }
            }
            Phase::Held(session) => {
                if now.0 - session.last_came.0 >= BROKER_SILENCE_MS {
                    return Err(EndedByItself);
                }
                session.subscribe(&filters(&inputs.spots_wanted), &mut self.connection, now);
                if now.0 - session.last_sent.0 >= PING_AFTER_MS {
                    self.connection.send(&mqtt::PINGREQ);
                    session.pings_unanswered += 1;
                    session.last_sent = now;
                }
            }
        }
        // What was written above leaves now; what came meanwhile is taken by the next run.
        self.connection.flush().map_err(|_| EndedByItself)
    }

    fn next_packet(&mut self) -> Result<Option<FromBroker>, EndedByItself> {
        let received = &mut self.connection.received;
        match mqtt::first_packet(received.make_contiguous()) {
            Ok(None) => Ok(None),
            Ok(Some((packet, length))) => {
                received.drain(..length);
                Ok(Some(packet))
            }
            Err(NotTaken) => Err(EndedByItself),
        }
    }

    /// Takes a packet, or ends by one a subscriber at QoS 0 does not receive at this point.
    fn take(
        &mut self,
        packet: FromBroker,
        now: MonotonicMs,
        spots: &mut Vec<PSKSpot>,
    ) -> Result<(), EndedByItself> {
        let session = match &mut self.phase {
            Phase::Held(session) => session,
            Phase::Asking { .. } if packet == (FromBroker::ConnAck { accepted: true }) => {
                self.phase = Phase::Held(Session {
                    filters: Vec::new(),
                    last_packet_id: 0,
                    unanswered: HashMap::new(),
                    pings_unanswered: 0,
                    last_came: now,
                    last_sent: now,
                });
                return Ok(());
            }
            Phase::Asking { .. } | Phase::Securing { .. } => return Err(EndedByItself),
        };
        match packet {
            FromBroker::Publish { payload } => {
                spots.extend(PSKSpot::from_payload(&payload));
                Ok(())
            }
            FromBroker::SubAck { packet_id, granted } => {
                match session.unanswered.remove(&packet_id) {
                    Some(Asked::Subscribe) if granted => Ok(()),
                    _ => Err(EndedByItself),
                }
            }
            FromBroker::UnsubAck { packet_id } => match session.unanswered.remove(&packet_id) {
                Some(Asked::Unsubscribe) => Ok(()),
                _ => Err(EndedByItself),
            },
            FromBroker::PingResp if session.pings_unanswered > 0 => {
                session.pings_unanswered -= 1;
                Ok(())
            }
            FromBroker::PingResp | FromBroker::ConnAck { .. } => Err(EndedByItself),
        }
    }
}

impl Session {
    /// Removes each subscription that is not in `wanted` and makes each that is missing.
    fn subscribe(
        &mut self,
        wanted: &[String],
        connection: &mut BrokerConnection,
        now: MonotonicMs,
    ) {
        for filter in std::mem::take(&mut self.filters) {
            if wanted.contains(&filter) {
                self.filters.push(filter);
            } else {
                let packet_id = self.ask(Asked::Unsubscribe);
                connection.send(&mqtt::unsubscribe(packet_id, &filter));
                self.last_sent = now;
            }
        }
        for filter in wanted {
            if !self.filters.contains(filter) {
                let packet_id = self.ask(Asked::Subscribe);
                connection.send(&mqtt::subscribe(packet_id, filter));
                self.filters.push(filter.clone());
                self.last_sent = now;
            }
        }
    }

    /// A packet identifier that is in no use, not 0 (MQTT 3.1.1, 2.3.1).
    fn ask(&mut self, asked: Asked) -> u16 {
        loop {
            self.last_packet_id = self.last_packet_id.wrapping_add(1);
            if self.last_packet_id != 0 && !self.unanswered.contains_key(&self.last_packet_id) {
                self.unanswered.insert(self.last_packet_id, asked);
                return self.last_packet_id;
            }
        }
    }
}

/// The host and the port of the broker the settings name, else PSK Reporter's own.
fn broker(named: Option<&str>) -> (String, u16) {
    let Some(named) = named else {
        return (BROKER_HOST.to_owned(), BROKER_PORT);
    };
    let (host, port) = match named.strip_prefix('[').and_then(|n| n.split_once(']')) {
        Some((ipv6, after)) => (ipv6, after.strip_prefix(':')),
        None => match named.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (named, None),
        },
    };
    // The settings take no other port than 1 to 65535.
    let port = port.and_then(|p| p.parse().ok()).unwrap_or(BROKER_PORT);
    (host.to_owned(), port)
}

/// The client identifier of the CONNECT.
fn client_id(inputs: &FeedInputs) -> String {
    const CALLSIGN_CHARS: usize = 7;
    let callsign: String = inputs
        .callsign
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(CALLSIGN_CHARS)
        .collect();
    format!(
        "wsjtrust{callsign}{}{}",
        inputs.shack_id, inputs.station_letter
    )
}

/// The filters of the subscriptions for the callsigns wanted.
fn filters(wanted: &FeedSpotsWanted) -> Vec<String> {
    let heard = wanted
        .heard
        .iter()
        .map(|c| format!("pskr/filter/v2/+/+/{}/+/#", c.replace('/', ".")));
    let received_by = wanted
        .received_by
        .iter()
        .map(|c| format!("pskr/filter/v2/+/+/+/{}/#", c.replace('/', ".")));
    heard.chain(received_by).collect()
}

/// The filler of AcceptedRootsSeam: ISRG Root X1 and X2, built into the program.
#[derive(Debug, Clone, Copy)]
pub struct BuiltInRoots;

impl AcceptedRootsSeam for BuiltInRoots {
    fn accepted_roots(&self) -> Vec<RootCertificate> {
        let x1: &[u8] = include_bytes!("../data/isrg-root-x1.der");
        let x2: &[u8] = include_bytes!("../data/isrg-root-x2.der");
        [x1, x2]
            .map(|certificate| RootCertificate(certificate.to_vec()))
            .into()
    }
}

#[cfg(test)]
mod tests;

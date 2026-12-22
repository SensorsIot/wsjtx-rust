//! The messages of WsjtRustShack::SocketProtocol, each one JSON object with `v`, the constant 1,
//! and `type`.

use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::Features;

use crate::limits::link_limits::MAX_COUNT;
use crate::operator_link::answers::{
    message, number, string, INVALID_JSON, INVALID_REQUEST, NOT_FOUND, UNKNOWN_COMMAND,
    UNSUPPORTED_VERSION,
};
use crate::operator_link::requests::{letter, letter_text};

/// How much of a station's waterfall a socket gets. A socket has one for each station, and what
/// follows of a station goes by that station's: its rows, its Tune's seconds and its
/// `station.tick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpectrumDetail {
    /// off: no row; every socket starts with it for every station.
    Off,
    /// thin: a spectrum_row at most once per thinRowMs.
    Thin,
    /// detail: every detailed_spectrum_row.
    Detail,
}

/// What a BrowserPage sends: `{"v":1,"type":"spectrum.thin","id":4,"station":"A"}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientMessage {
    /// type: spectrum.off, spectrum.thin or spectrum.detail.
    pub spectrum: SpectrumDetail,
    /// id, from 0 to LinkLimits::maxCount.
    pub id: u64,
    /// station: the station whose detail it sets; every other station keeps its own.
    pub station: StationLetter,
}

/// What the shack sends.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerMessage {
    /// `station.status`, the first message: `{"v":1,"type":"station.status","version":"…",
    /// "build":"…"}`.
    StationStatus {
        /// The program's version.
        version: String,
        /// The program's ClientBuild.
        build: String,
    },
    /// `values`: `{"v":1,"type":"values","station":"A","values":{"band":"20m","left":null}}`, the
    /// values of one UI that changed, gathered within eventDelayMs, and at the opening all that
    /// are given. Without `station` they are the ShackUI's; a station's values name a setting
    /// nowhere.
    Values {
        /// The station; absent for the ShackUI.
        station: Option<StationLetter>,
        /// Each value under its name; `null` where it is absent.
        values: Vec<(&'static str, Json)>,
    },
    /// `item`: `{"v":1,"type":"item","station":"A","name":"decoded_message",
    /// "item":{"source":3,…}}`, one item of a StationUI as it comes, and at the opening those of
    /// wsjt_rust_ui::StationUI::shown.
    Item {
        /// The station.
        station: StationLetter,
        /// The item's name.
        name: &'static str,
        /// The item's features, `source` among them where it has one. The items of the opening can
        /// be of several sources.
        item: Features,
    },
    /// `values.whole`: every value and every item of the opening has been sent; a page shows the
    /// new socket's from here on.
    Whole,
    /// `spectrum.subscription`, the answer to a ClientMessage.
    SpectrumSubscription {
        /// The id of the ClientMessage.
        id: u64,
        /// The station of the ClientMessage.
        station: StationLetter,
        /// What the socket gets of this station from now on.
        spectrum: SpectrumDetail,
    },
    /// `station.tick`: current_time_ms of the shack and period_gone_pct of each station whose
    /// detail has it due. Neither goes as a `values` after the opening.
    StationTick {
        /// TimeConditionPort::currentTimeMs.
        current_time_ms: i64,
        /// TunePort::periodGonePct of each station whose detail has it due.
        period_gone_pct: Vec<(StationLetter, i64)>,
    },
    /// `heartbeat`.
    Heartbeat,
    /// `refusal` of a text message: invalidJSON, invalidRequest, unsupportedVersion,
    /// unknownCommand or notFound.
    Refusal {
        /// The id, where the message had one.
        id: Option<u64>,
        /// The code.
        code: &'static str,
        /// Its message ('CL-003-12').
        message: &'static str,
    },
}

impl ClientMessage {
    /// The message of a text; else the refusal to answer it with, the first check of 'CL-003-02'
    /// that fails. A `station` that is no letter from A to F is `notFound` here; a letter of no
    /// station of the shack the link refuses so after it (UisSeam::has_station).
    pub fn read(text: &str) -> Result<Self, ServerMessage> {
        let refusal = |id, code| ServerMessage::Refusal {
            id,
            code,
            message: message(code),
        };
        let Some(json) = Json::parse(text) else {
            return Err(refusal(None, INVALID_JSON));
        };
        let Json::Object(members) = json else {
            return Err(refusal(None, INVALID_REQUEST));
        };
        // A name given twice has no value.
        let of = |name: &str| {
            let mut values = members.iter().filter(|(given, _)| given == name);
            values.next().filter(|_| values.next().is_none())
        };
        let id = match of("id") {
            Some((_, Json::Number(id))) => id.parse().ok().filter(|&id| id <= MAX_COUNT),
            _ => None,
        };
        let (Some((_, v)), Some((_, Json::String(kind))), Some((_, Json::String(station))), 4) =
            (of("v"), of("type"), of("station"), members.len())
        else {
            return Err(refusal(id, INVALID_REQUEST));
        };
        let Some(id) = id else {
            return Err(refusal(None, INVALID_REQUEST));
        };
        if !matches!(v, Json::Number(v) if v == "1") {
            return Err(refusal(Some(id), UNSUPPORTED_VERSION));
        }
        let spectrum = kind.strip_prefix("spectrum.").and_then(|given| {
            DETAILS
                .iter()
                .find(|(name, _)| *name == given)
                .map(|(_, detail)| *detail)
        });
        let Some(spectrum) = spectrum else {
            return Err(refusal(Some(id), UNKNOWN_COMMAND));
        };
        let Some(station) = letter(station) else {
            return Err(refusal(Some(id), NOT_FOUND));
        };
        Ok(ClientMessage {
            spectrum,
            id,
            station,
        })
    }
}

/// Each detail with its name on the socket.
const DETAILS: [(&str, SpectrumDetail); 3] = [
    ("off", SpectrumDetail::Off),
    ("thin", SpectrumDetail::Thin),
    ("detail", SpectrumDetail::Detail),
];

fn detail_text(detail: SpectrumDetail) -> &'static str {
    match detail {
        SpectrumDetail::Off => "off",
        SpectrumDetail::Thin => "thin",
        SpectrumDetail::Detail => "detail",
    }
}

impl ServerMessage {
    /// The text of the message.
    pub fn text(&self) -> String {
        let mut members = vec![("v", number(1)), ("type", string(self.kind()))];
        let station_of = |station: &StationLetter| ("station", string(letter_text(*station)));
        match self {
            ServerMessage::StationStatus { version, build } => {
                members.extend([("version", string(version)), ("build", string(build))]);
            }
            ServerMessage::Values { station, values } => {
                members.extend(station.as_ref().map(station_of));
                let values = values
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), value.clone()));
                members.push(("values", Json::Object(values.collect())));
            }
            ServerMessage::Item {
                station,
                name,
                item,
            } => members.extend([
                station_of(station),
                ("name", string(name)),
                ("item", Json::Object(item.clone())),
            ]),
            ServerMessage::Whole | ServerMessage::Heartbeat => {}
            ServerMessage::SpectrumSubscription {
                id,
                station,
                spectrum,
            } => members.extend([
                ("id", number(id)),
                station_of(station),
                ("spectrum", string(detail_text(*spectrum))),
            ]),
            ServerMessage::StationTick {
                current_time_ms,
                period_gone_pct,
            } => {
                let of_each = period_gone_pct
                    .iter()
                    .map(|(station, gone)| (letter_text(*station).to_owned(), number(gone)));
                members.extend([
                    ("current_time_ms", number(current_time_ms)),
                    ("period_gone_pct", Json::Object(of_each.collect())),
                ]);
            }
            ServerMessage::Refusal { id, code, message } => {
                members.extend(id.map(|id| ("id", number(id))));
                members.extend([("code", string(code)), ("message", string(message))]);
            }
        }
        let members = members
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value));
        Json::Object(members.collect()).text()
    }

    fn kind(&self) -> &'static str {
        match self {
            ServerMessage::StationStatus { .. } => "station.status",
            ServerMessage::Values { .. } => "values",
            ServerMessage::Item { .. } => "item",
            ServerMessage::Whole => "values.whole",
            ServerMessage::SpectrumSubscription { .. } => "spectrum.subscription",
            ServerMessage::StationTick { .. } => "station.tick",
            ServerMessage::Heartbeat => "heartbeat",
            ServerMessage::Refusal { .. } => "refusal",
        }
    }
}

#[cfg(test)]
mod tests;

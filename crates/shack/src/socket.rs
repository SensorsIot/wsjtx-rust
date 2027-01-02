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

mod section;

pub use section::SettingsSection;
pub(crate) use section::{names_in, CONTEST_NAMES, STRATEGY_NAMES};

/// How much of an OwnStation's waterfall a socket gets. A socket has one for each OwnStation, and
/// what follows of an OwnStation goes by that OwnStation's: its rows, its Tune's seconds and its
/// `station.tick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpectrumDetail {
    /// off: no row; every socket starts with it for every OwnStation.
    Off,
    /// thin: a spectrum_row at most once per thinRowMs.
    Thin,
    /// detail: every detailed_spectrum_row.
    Detail,
}

/// What a BrowserPage sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientMessage {
    /// id, from 0 to LinkLimits::maxCount.
    pub id: u64,
    /// type, with the OwnStation where it is of one.
    pub request: ClientRequest,
}

/// What a ClientMessage asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClientRequest {
    /// spectrum.off, spectrum.thin or spectrum.detail:
    /// `{"v":1,"type":"spectrum.thin","id":4,"station":"A"}`. It sets the detail of that
    /// OwnStation; every other OwnStation keeps its own.
    Spectrum(StationLetter, SpectrumDetail),
    /// `{"v":1,"type":"settings.radio","id":4}` opens that tab of Settings in place of the one
    /// before; settings.off, here without a section, closes it.
    Settings(Option<SettingsSection>),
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
    /// values of one UI gathered within socket_protocol::EVENT_DELAY_MS, or the opening set.
    /// Without `station` they are the ShackUI's; an OwnStation's values name a setting
    /// nowhere.
    Values {
        /// The OwnStation; absent for the ShackUI.
        own_station: Option<StationLetter>,
        /// Each value under its name; `null` where it is absent.
        values: Vec<(&'static str, Json)>,
    },
    /// `item`: `{"v":1,"type":"item","station":"A","name":"decoded_message",
    /// "item":{"source":3,…}}`, one item of a StationUI as it comes, and at the opening those of
    /// wsjt_rust_ui::StationUI::shown.
    Item {
        /// The OwnStation.
        own_station: StationLetter,
        /// The item's name.
        name: &'static str,
        /// The item's features, `source` among them where it has one. The items of the opening can
        /// be of several sources.
        item: Features,
    },
    /// `values.whole`: every value and every item of the opening has been sent; a page shows the
    /// new socket's from here on.
    Whole,
    /// `spectrum.subscription`, the answer to a ClientRequest::Spectrum.
    SpectrumSubscription {
        /// The id of the ClientMessage.
        id: u64,
        /// The OwnStation of the ClientMessage.
        own_station: StationLetter,
        /// What the socket gets of this OwnStation from now on.
        spectrum: SpectrumDetail,
    },
    /// `settings.subscription`, the answer to a ClientRequest::Settings:
    /// `{"v":1,"type":"settings.subscription","id":4,"section":"radio","values":{"split":"none"}}`
    /// for a tab opened, `{"v":1,"type":"settings.subscription","id":4,"section":"off"}` for
    /// settings.off. From then on a change of one of these values goes as a `values`.
    SettingsSubscription {
        /// The id of the ClientMessage.
        id: u64,
        /// The tab opened with each of its values that is given; absent where it was closed.
        tab: Option<(SettingsSection, Vec<(&'static str, Json)>)>,
    },
    /// `station.tick`: current_time_ms of the shack and period_gone_pct of each OwnStation whose
    /// detail has it due. Neither goes as a `values` after the opening.
    StationTick {
        current_time_ms: i64,
        /// TunePort::periodGonePct of each OwnStation whose detail has it due.
        period_gone_pct: Vec<(StationLetter, i64)>,
    },
    /// `station.ended`: `{"v":1,"type":"station.ended","station":"A"}`, the OwnStation of that
    /// letter has ended. What follows of the letter is of another OwnStation, which begins with
    /// nothing shown and with SpectrumDetail::Off.
    StationEnded(StationLetter),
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
    /// The message of a text; else the refusal to answer it with, the first failed check.
    /// A `station` that is no letter from A to F is `notFound` here; a letter of no
    /// OwnStation of the shack the link refuses so after it (UisSeam::has_station).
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
        let (Some((_, v)), Some((_, Json::String(kind)))) = (of("v"), of("type")) else {
            return Err(refusal(id, INVALID_REQUEST));
        };
        let settings = kind.strip_prefix(SETTINGS);
        let own_station = match (settings, of("station"), members.len()) {
            (Some(_), None, 3) => None,
            (None, Some((_, Json::String(own_station))), 4) => Some(own_station),
            _ => return Err(refusal(id, INVALID_REQUEST)),
        };
        let Some(id) = id else {
            return Err(refusal(None, INVALID_REQUEST));
        };
        if !matches!(v, Json::Number(v) if v == "1") {
            return Err(refusal(Some(id), UNSUPPORTED_VERSION));
        }
        let unknown = || refusal(Some(id), UNKNOWN_COMMAND);
        let request = match (settings, own_station) {
            (Some(OFF), _) => ClientRequest::Settings(None),
            (Some(section), _) => {
                let section = SettingsSection::from_link(section).ok_or_else(unknown)?;
                ClientRequest::Settings(Some(section))
            }
            (None, own_station) => {
                let spectrum = kind
                    .strip_prefix("spectrum.")
                    .and_then(|given| DETAILS.iter().find(|(name, _)| *name == given))
                    .map(|(_, detail)| *detail)
                    .ok_or_else(unknown)?;
                let own_station = own_station
                    .and_then(|own_station| letter(own_station))
                    .ok_or_else(|| refusal(Some(id), NOT_FOUND))?;
                ClientRequest::Spectrum(own_station, spectrum)
            }
        };
        Ok(ClientMessage { id, request })
    }
}

/// How the type of each message about the tabs of Settings begins.
const SETTINGS: &str = "settings.";
/// The name for no tab and for no rows.
const OFF: &str = "off";

/// Each detail with its name on the socket.
const DETAILS: [(&str, SpectrumDetail); 3] = [
    (OFF, SpectrumDetail::Off),
    ("thin", SpectrumDetail::Thin),
    ("detail", SpectrumDetail::Detail),
];

fn detail_text(detail: SpectrumDetail) -> &'static str {
    match detail {
        SpectrumDetail::Off => OFF,
        SpectrumDetail::Thin => "thin",
        SpectrumDetail::Detail => "detail",
    }
}

impl ServerMessage {
    /// The text of the message.
    pub fn text(&self) -> String {
        let mut members = vec![("v", number(1)), ("type", string(self.kind()))];
        let station_of =
            |own_station: &StationLetter| ("station", string(letter_text(*own_station)));
        let values_of = |values: &[(&'static str, Json)]| {
            let values = values
                .iter()
                .map(|(name, value)| ((*name).to_owned(), value.clone()));
            ("values", Json::Object(values.collect()))
        };
        match self {
            ServerMessage::StationStatus { version, build } => {
                members.extend([("version", string(version)), ("build", string(build))]);
            }
            ServerMessage::Values {
                own_station,
                values,
            } => {
                members.extend(own_station.as_ref().map(station_of));
                members.push(values_of(values));
            }
            ServerMessage::Item {
                own_station,
                name,
                item,
            } => members.extend([
                station_of(own_station),
                ("name", string(name)),
                ("item", Json::Object(item.clone())),
            ]),
            ServerMessage::Whole | ServerMessage::Heartbeat => {}
            ServerMessage::StationEnded(own_station) => members.push(station_of(own_station)),
            ServerMessage::SpectrumSubscription {
                id,
                own_station,
                spectrum,
            } => members.extend([
                ("id", number(id)),
                station_of(own_station),
                ("spectrum", string(detail_text(*spectrum))),
            ]),
            ServerMessage::SettingsSubscription { id, tab } => {
                let section = tab.as_ref().map_or(OFF, |(section, _)| section.as_str());
                members.extend([("id", number(id)), ("section", string(section))]);
                members.extend(tab.as_ref().map(|(_, values)| values_of(values)));
            }
            ServerMessage::StationTick {
                current_time_ms,
                period_gone_pct,
            } => {
                let of_each = period_gone_pct.iter().map(|(own_station, gone)| {
                    (letter_text(*own_station).to_owned(), number(gone))
                });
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
            ServerMessage::SettingsSubscription { .. } => "settings.subscription",
            ServerMessage::StationTick { .. } => "station.tick",
            ServerMessage::StationEnded(_) => "station.ended",
            ServerMessage::Heartbeat => "heartbeat",
            ServerMessage::Refusal { .. } => "refusal",
        }
    }
}

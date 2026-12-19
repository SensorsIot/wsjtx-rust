//! The messages of WstxShack::SocketProtocol, each one JSON object with `v`, the constant 1, and
//! `type`.

use serde_json::Value;
use wstx_settings::StationLetter;

/// How much of the waterfall a socket gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpectrumDetail {
    /// off: no row; every socket starts with it.
    Off,
    /// thin: a spectrum_row at most once per thinRowMs.
    Thin,
    /// detail: every detailed_spectrum_row.
    Detail,
}

/// What a BrowserPage sends: `{"v":1,"type":"spectrum.thin","id":4}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientMessage {
    /// type: spectrum.off, spectrum.thin or spectrum.detail.
    pub spectrum: SpectrumDetail,
    /// id, from 0 to LinkLimits::maxCount.
    pub id: u64,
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
        values: Vec<(&'static str, Value)>,
    },
    /// `item`: `{"v":1,"type":"item","station":"A","source":3,"name":"decoded_message",
    /// "item":{…}}`, one item as it comes, and at the opening the messages the band picture keeps.
    Item {
        /// The station; absent for the ShackUI.
        station: Option<StationLetter>,
        /// The source in which its message numbers count; absent for an item without one. A page
        /// that meets a higher one drops the messages it has.
        source: Option<u64>,
        /// The item's name.
        name: &'static str,
        /// The item's features.
        item: Value,
    },
    /// `values.whole`: every value of the opening has been sent; a page shows the new socket's
    /// values from here on.
    Whole,
    /// `spectrum.subscription`, the answer to a ClientMessage.
    SpectrumSubscription {
        /// The id of the ClientMessage.
        id: u64,
        /// What the socket gets from now on.
        spectrum: SpectrumDetail,
    },
    /// `station.tick`: current_time_ms of the shack and period_gone_pct of each station. Neither
    /// goes as a `values` after the opening.
    StationTick {
        /// TimeConditionPort::currentTimeMs.
        current_time_ms: i64,
        /// TunePort::periodGonePct of each station.
        period_gone_pct: Vec<(StationLetter, i64)>,
    },
    /// `heartbeat`.
    Heartbeat,
    /// `refusal` of a text message: invalidJSON, invalidRequest, unsupportedVersion or
    /// unknownCommand.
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
    /// The message of a text; else the refusal to answer it with.
    pub fn read(text: &str) -> Result<Self, ServerMessage> {
        todo!()
    }
}

impl ServerMessage {
    /// The text of the message.
    pub fn text(&self) -> String {
        todo!()
    }
}

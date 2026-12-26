//! The tabs of the ShackUI's Settings and the values given with each
//! (WsjtRustUIRequirements::ShackSettingsSection), and the two values the links make of the
//! settings' own ('CL-003-08').

use wsjt_rust_settings::Json;
use wsjt_rust_ui::{ShackValue, ShackValueName};

use crate::operator_link::answers::{object, string};

/// strategyNames: the name of each of the operating strategies, in the settings' order.
pub(crate) const STRATEGY_NAMES: &str = "strategy_names";
/// contestNames: the id and the name of each of the contests, in the settings' order.
pub(crate) const CONTEST_NAMES: &str = "contest_names";

/// ShackSettingsSection: a tab of the ShackUI's Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsSection {
    /// shack.
    Shack,
    /// radio.
    Radio,
    /// operating.
    Operating,
    /// wantedAndContests.
    WantedAndContests,
    /// files.
    Files,
    /// pskReporter.
    PskReporter,
    /// strategies.
    Strategies,
    /// display.
    Display,
}

impl SettingsSection {
    /// Every section, in the order of the tabs.
    pub const ALL: [SettingsSection; 8] = [
        SettingsSection::Shack,
        SettingsSection::Radio,
        SettingsSection::Operating,
        SettingsSection::WantedAndContests,
        SettingsSection::Files,
        SettingsSection::PskReporter,
        SettingsSection::Strategies,
        SettingsSection::Display,
    ];

    /// The section as the socket names it.
    pub const fn as_str(self) -> &'static str {
        match self {
            SettingsSection::Shack => "shack",
            SettingsSection::Radio => "radio",
            SettingsSection::Operating => "operating",
            SettingsSection::WantedAndContests => "wanted_and_contests",
            SettingsSection::Files => "files",
            SettingsSection::PskReporter => "psk_reporter",
            SettingsSection::Strategies => "strategies",
            SettingsSection::Display => "display",
        }
    }

    /// The section of a name, matched exactly.
    pub(crate) fn from_link(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|section| section.as_str() == text)
    }

    /// The section a value is given with; none where it is given at the opening.
    pub const fn of(value: ShackValueName) -> Option<Self> {
        use ShackValueName as Name;
        Some(match value {
            Name::Callsign
            | Name::GridLocator
            | Name::ShackContinent
            | Name::CqWords
            | Name::OperatorCallsign
            | Name::QsoComment
            | Name::RetainQsoComment
            | Name::RetainTxPower
            | Name::RetainPropagationMode => SettingsSection::Shack,
            Name::GuiClient
            | Name::FlexRadioAddress
            | Name::FlexDiscoveryAddress
            | Name::FlexRegisterPort
            | Name::Split
            | Name::RememberTuneLevel
            | Name::WorkingFrequencies
            | Name::InputAudioEndpoint
            | Name::OutputAudioEndpoint
            | Name::AudioEndpoints
            | Name::AudioEndpointFailure
            | Name::AudioDrives
            | Name::TxPowers
            | Name::TuneLevels
            | Name::ToneLevel
            | Name::LevelMode
            | Name::Finding
            | Name::Result => SettingsSection::Radio,
            Name::CallFirst
            | Name::HoldTx
            | Name::RepetitionLimit
            | Name::EnableAp
            | Name::DecodeDepth
            | Name::SuperFoxTolerance
            | Name::FoxVerificationUrl => SettingsSection::Operating,
            Name::MostWantedListInUse | Name::MostWantedAttribution => {
                SettingsSection::WantedAndContests
            }
            Name::CabrilloHeader
            | Name::CountryFileStatus
            | Name::UdpTargets
            | Name::WebBind
            | Name::WebOrigin
            | Name::SettingsDirectory
            | Name::TqslPath
            | Name::LotwNotSignedQsos => SettingsSection::Files,
            Name::PskSpotsRead
            | Name::PskSpotsUsed
            | Name::PskSpotsBroker
            | Name::ReceptionReportsSent => SettingsSection::PskReporter,
            Name::OperatingStrategies | Name::Contests | Name::StrategiesRevision => {
                SettingsSection::Strategies
            }
            _ => return None,
        })
    }
}

/// The value the links make of this one: its name and its JSON.
pub(crate) fn names_in(value: &ShackValue) -> Option<(&'static str, Json)> {
    match value {
        ShackValue::OperatingStrategies(strategies) => {
            let names = strategies.iter().map(|strategy| string(&strategy.name));
            Some((STRATEGY_NAMES, Json::Array(names.collect())))
        }
        ShackValue::Contests(contests) => {
            let names = contests.iter().map(|contest| {
                object([("id", string(&contest.id)), ("name", string(&contest.name))])
            });
            Some((CONTEST_NAMES, Json::Array(names.collect())))
        }
        _ => None,
    }
}

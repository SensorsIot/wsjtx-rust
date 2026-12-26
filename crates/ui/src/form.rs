//! The JSON of what crosses the links, as WsjtRustSettings::SettingsFiles writes a value
//! ('CL-003-08').
//!
//! A feature is a member under its name in snake case; an absent one has no member; one that can
//! have more than one value is an array. A frequency or an offset is its number of Hz, under the
//! name of its feature (`frequency`, not `frequency_hz`). A value the settings keep has the form
//! wsjt_rust_settings::ToJson and wsjt_rust_settings::FromJson give it.
//!
//! `changes` of a SaveShack is an array of objects, each with the one member that names the value:
//! `[{"callsign":"HB9BLA"},{"display_settings.zero_db":3},{"qso_comment":null}]`, `null` for a
//! value set to absent.

mod message;
mod read;
mod written;

use crate::flows::{
    AnswerItem, ShackAct, ShackActName, ShackValue, StationAct, StationActName, StationItem,
    StationValue,
};
use crate::part::SourcedItem;
use written::{members_of, OnLink};
use wsjt_rust_settings::{FaultyField, Json, StationLetter};

/// The features of an item, by their names; without `v`, which the link adds and checks.
pub type Features = Vec<(String, Json)>;

impl ShackAct {
    /// The act of a request's name and body, else the first fault (`invalidRequest`): a member no
    /// feature has, then a missing one, then one of the wrong kind.
    ///
    /// Not for `log_import`: the body of each of them is a part of the act, and the link gives the
    /// act with the file whole (WsjtRustShack 'CL-003-13').
    pub fn read(name: ShackActName, body: Features) -> Result<Self, FaultyField> {
        read::shack_act(name, body)
    }
}

impl StationAct {
    /// The act of a request's name and body at the station, else the first fault
    /// (`invalidRequest`), as ShackAct::read; after them a `station_letter` that is not `station`;
    /// and last, of a `set_log_fields`, a `tx_power` that is no positive decimal of at most 16
    /// characters, then a `propagation_mode` that is no value of the ADIF enumeration Propagation
    /// Mode, in capitals (WsjtRustShack::OwnStation). An absent one of the two is no fault.
    pub fn read(
        name: StationActName,
        station: StationLetter,
        body: Features,
    ) -> Result<Self, FaultyField> {
        read::station_act(name, station, body)
    }
}

/// The JSON of what a variant carries; the list of the variants is checked by the match.
macro_rules! carried {
    ($value:expr, $kind:ident { $($variant:ident),+ $(,)? }) => {
        match $value {
            $($kind::$variant(carried) => carried.json(),)+
        }
    };
}

impl ShackValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Json {
        carried!(
            self,
            ShackValue {
                ShackClosing,
                AudioDrives,
                ToneLevel,
                TuneLevels,
                TxPowers,
                LevelMode,
                Finding,
                Result,
                Meters,
                Warnings,
                RadioNotReady,
                RetryAfterMs,
                RadioFound,
                RadioDiffers,
                NoRadio,
                SlicesOffered,
                AttachedLetters,
                SlicesLost,
                CurrentTimeMs,
                TimeCondition,
                LotwUploadFailures,
                LogsWithoutStationLocation,
                LotwNotSigned,
                LotwNotSignedQsos,
                LogFileRead,
                UnreadableCallsignLogs,
                NotLoggedQsos,
                Callsign,
                GridLocator,
                OperatingStrategies,
                Contests,
                SelectedContest,
                ContestSelectedAt,
                SelectionEnd,
                WorkingFrequencies,
                CallFirst,
                HoldTx,
                RepetitionLimit,
                FoxVerificationUrl,
                EnableAp,
                DecodeDepth,
                SuperFoxTolerance,
                Split,
                RememberTuneLevel,
                MostWantedListInUse,
                WantedList,
                ShackContinent,
                CqWords,
                CabrilloHeader,
                OperatorCallsign,
                QsoComment,
                RetainQsoComment,
                RetainTxPower,
                RetainPropagationMode,
                Radio,
                SliceCount,
                GuiClient,
                StationUIPlaces,
                StationUIShown,
                SettingsDirectory,
                RunDirectory,
                SettingsQuestion,
                QuestionDirectory,
                DisplaySettings,
                PskSpotsRead,
                PskSpotsUsed,
                PskSpotsBroker,
                ReceptionReportsSent,
                Revision,
                StrategiesRevision,
                WantedListRevision,
                UnusableSaved,
                RenamedStrategies,
                MostWantedAttribution,
                CountryFileStatus,
                InputAudioEndpoint,
                OutputAudioEndpoint,
                AudioEndpoints,
                AudioEndpointFailure,
                CatPlace,
                FlexRadioAddress,
                FlexDiscoveryAddress,
                FlexRegisterPort,
                UdpTargets,
                TqslPath,
                LotwStationLocations,
                WebBind,
                WebOrigin,
            }
        )
    }
}

impl StationValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Json {
        carried!(
            self,
            StationValue {
                StationLetter,
                OperatingMode,
                Band,
                ActivityInForce,
                AutoOn,
                OffReason,
                EmergencyHaltCause,
                TransmitCondition,
                SliceLive,
                OnAir,
                HoundVerified,
                FoxVerificationResult,
                MessageToSend,
                OtherCallsign,
                BusyWith,
                RepetitionCount,
                RepetitionLimitReached,
                HoundLimitReached,
                WaitingStart,
                HeldStartRefused,
                SelectedStrategy,
                SpecialActivity,
                QsoExchange,
                TxPower,
                PropagationMode,
                IgnoreList,
                OwnContinent,
                OperatorAlertHistory,
                HeardBy,
                HeardByCount,
                OtherStationHearing,
                FeedCondition,
                ReceptionReportLost,
                FreeSlotStatus,
                RxOffset,
                ReceiveLevelDb,
                LevelMark,
                ReceiveReady,
                NotReadyReason,
                TxOffset,
                TuneOn,
                TuneRemainingSeconds,
                Refusal,
                TransmitterRefusal,
                PeriodGonePct,
                WaitReason,
                Left,
                RetryPauses,
                LeaveCount,
                CqPauseLeft,
                TxChoice,
                UdpConditions,
                ActualDialFrequency,
                BandRefusal,
                BandOffers,
                RadioAbilities,
                AudioCondition,
            }
        )
    }
}

impl SourcedItem {
    /// The features of the item, with `source` where the item has one, and `hidden`, true, in the
    /// RankedList of a hidden period alone.
    ///
    /// A RankedMessage carries its decoded message whole, and a RankedList its PeriodDecoded. A
    /// RankedMessage inside a RankedList is shorter: `message_number`, `dxpedition_addressee`,
    /// `rank`, `result_kind`, `grey`, `why` and `contest_result`, and its `decoded_message` whole
    /// and its `highlight` only where that message names no other station, since ranking gives no
    /// other RankedMessage of it.
    pub fn json(&self) -> Features {
        let item = carried!(
            &self.item,
            StationItem {
                DecodedMessage,
                RankedMessage,
                RankedList,
                SentMessage,
                QsoKept,
                SpectrumRow,
                DetailedSpectrumRow,
            }
        );
        let source = self.source.member();
        let mut features: Features = source
            .map(|source| ("source".to_owned(), source))
            .into_iter()
            .collect();
        if self.hidden {
            features.push(("hidden".to_owned(), true.json()));
        }
        features.extend(members_of(item));
        features
    }
}

impl AnswerItem {
    /// The features of the item, the request it answers (its `ref item`) left out.
    pub fn json(&self) -> Features {
        members_of(carried!(
            self,
            AnswerItem {
                SettingsTaken,
                SettingsRefused,
                SettingsFailed,
                CabrilloFile,
                CabrilloRefused,
                AdifFile,
                ImportResult,
                ImportRefused,
                RankingRefused,
                NotForStation,
                NoFreeSlot,
                StartRefused,
                OperatingModeRefused,
                StrategySelectionRefused,
                LogAgainAnswer,
            }
        ))
    }

    /// The code of a refusal or a failure: its item's code or reason, else the item's name with a
    /// small first letter (`operatingModeRefused`); absent for an item that is neither.
    pub fn code(&self) -> Option<String> {
        message::refusal(self).map(|(code, _)| code.to_owned())
    }

    /// The one fixed text of the refusal's or the failure's code and reason ('CL-003-12').
    pub fn message(&self) -> Option<&'static str> {
        message::refusal(self).map(|(_, text)| text)
    }
}

#[cfg(test)]
mod tests;

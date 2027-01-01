//! WsjtRustSettings::ShackSettings.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod audio;
mod contest;
mod country;
mod defaults;
mod files;
mod http;
mod json;
mod kept_form;
mod most_wanted;
mod neighbours;
mod operating_system;
mod part;
mod port;
mod requests;
mod rules;
mod seams;
mod storage;
mod store;
mod strategy;
mod values;

pub use audio::{
    at_same_place, audio_endpoint_naming, AudioDirection, AudioEndpointEntry, AudioEndpointFailure,
    AudioEndpointsReading, NamedAudioEndpoint, RadioPlace, ReadAudioEndpoint, ReadAudioEndpoints,
    ReadId,
};
pub use contest::{
    contest_table, Contest, ContestKeys, CountedModes, DuplicateQSORule, KeptContestKeys,
    MultiplierRule, PointsRule,
};
pub use country::{
    dxcc_entity_of, nearest_dxcc_entity, AnswerBody, CountryFile, CountryFileDownload,
    CountryFileEntry, CountryFileQuery, CountryFileQueryId, CountryFileSource, CountryFileStatus,
    DXCCEntity,
};
pub use defaults::{default_frequency_kind, DefaultFrequencyKind};
pub use files::FileStorage;
pub use http::{HttpCountryFile, HttpMostWantedList};
pub use json::Json;
pub use kept_form::{FaultyField, FromJson, ToJson};
pub use most_wanted::{
    MostWantedDownload, MostWantedList, MostWantedQuery, MostWantedQueryId, MostWantedRow,
    NOT_A_LIST,
};
pub use neighbours::{
    audio_drive, display_levels, log_limits, protocol_values, Activity, BandLevel, BandPower,
    HamlibRig, SplitOperation,
};
pub use operating_system::{OperatingSystemPcAudio, OperatingSystemRandom, OperatingSystemTimer};
pub use part::{SettingsSeams, ShackSettings};
pub use port::{
    CreateEntry, CreateSettings, DeleteEntry, DisplaySettingChange, ListAudioEndpoints,
    ReplaceContestFile, ResetFrequencies, SaveShack, SelectContest, SelectionEnd, SettingChange,
    SettingsAnswer, SettingsCollection, SettingsConnection, SettingsFailed, SettingsFailure,
    SettingsRefusal, SettingsRefused, SettingsRequest, SettingsTaken, SettingsValues,
    UpdateCountryFile, UpdateEntry, UpdateMostWanted, UseShippedContests, WantedWorked, WhatRuns,
};
pub use rules::amateur_band_at;
pub use seams::{
    CountryFileSeam, MostWantedListSeam, PcAudioSeam, RandomSeam, SettingsPortSeam, ShackAttribute,
    ShackSeam, ShackTimeSeam, StorageSeam, TimerId, TimerSeam,
};
pub use storage::{
    KeepOutcome, KeepStep, KeepingId, KeptPart, KeptPartKind, KeptRead, KeptShackSettings,
    NamedDirectory,
};
pub use strategy::{
    builtin_operating_strategies, strategy_limits, AutoKeys, CQDirectiveList, DXCCEntityEntry,
    DXCCEntityEntryKind, DXCCEntityList, HighlightClass, HighlightEntry, LeaveMode,
    OperatingStrategy, OperatingStrategyBands, OperatorAlertSound, QSOValueCriterion, RankingKeys,
    RegionKind, USStateFilter, WindowKind, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
    WorkedSince,
};
pub use values::{
    AnswerCallers, CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings,
    LoTWStationLocation, OperatingMode, OperatingModeProperties, RadioChoice, RadioKind,
    RunDirectory, SavedPart, SettingsQuestion, StationLetter, StationRecord, StationUIPlace, Theme,
    UDPMessage, UDPTarget, WantedEntry, WaterfallRows, WorkingFrequency, SERIAL_RATES,
};

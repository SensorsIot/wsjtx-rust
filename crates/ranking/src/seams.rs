use std::sync::Arc;

use crate::qso::{Activity, Leaving, WaitingCaller};
use crate::settings::{
    Contest, Continent, CountryFile, DisplaySettings, MostWantedList, OperatingMode,
    OperatingStrategy, WantedEntry, WantedWorked,
};
use crate::shack_log::{ShackLogRecord, StationLoggedLast};
use crate::types::{RankedList, RankedMessage};

/// Ranking::settingsPort (~WsjtRustSettings::SettingsPort), connection rankingSettings.
pub trait SettingsSeam {
    fn callsign(&self) -> String;
    fn grid_locator(&self) -> String;
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    fn contests(&self) -> Vec<Contest>;
    fn selected_contest(&self) -> Option<Contest>;
    fn contest_selected_at(&self) -> Option<String>;
    fn most_wanted_list_in_use(&self) -> Option<MostWantedList>;
    /// SettingsPort::countryFileInUse: the same `Arc` while the file is unchanged, another
    /// after each change. Ranking tells a change by it, and keeps what it forms of the file.
    fn country_file_in_use(&self) -> Arc<CountryFile>;
    fn wanted_list(&self) -> Vec<WantedEntry>;
    fn shack_continent(&self) -> Option<Continent>;
    fn cq_words(&self) -> Vec<String>;
    fn display_settings(&self) -> DisplaySettings;
    fn wanted_worked(&mut self, wanted_worked: WantedWorked);
}

/// The attributes of Ranking::settingsPort whose changes Ranking is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    GridLocator,
    OperatingStrategies,
    Contests,
    SelectedContest,
    ContestSelectedAt,
    MostWantedListInUse,
    CountryFileInUse,
    WantedList,
    ShackContinent,
    CqWords,
    DisplaySettings,
}

/// Ranking::bandPicturePort (~WsjtRustBandPicture::BandPicturePort), its attributes. Ranking is told
/// of a change of receiveReady alone; it reads the others when it evaluates.
pub trait BandPictureSeam {
    fn receive_ready(&self) -> bool;
    fn psk_spots_in_use(&self) -> bool;
    fn heard_by(&self) -> Vec<String>;
}

/// Ranking::workedBeforePort (~WsjtRustShackLog::WorkedBeforePort).
pub trait WorkedBeforeSeam {
    /// WorkedBeforePort::records: the same `Arc` while the records are unchanged, another after
    /// each change, also one not reported. Ranking tells a change by it, and keeps what it
    /// forms of the records.
    fn records(&self) -> Arc<Vec<ShackLogRecord>>;
}

/// The attributes of Ranking the station binds (WsjtRustShack, the station's binds of ranking).
pub trait StationSeam {
    fn selected_strategy(&self) -> OperatingStrategy;
    fn band(&self) -> Option<String>;
    fn operating_mode(&self) -> OperatingMode;
    fn auto_on(&self) -> bool;
    fn other_callsign(&self) -> Option<String>;
    /// Ranking::left. Ranking reads it when it is told of a change of otherCallsign.
    fn left(&self) -> Option<Leaving>;
    /// Ranking::activityInForce. Ranking reads it when it evaluates and is told of no change.
    fn activity_in_force(&self) -> Activity;
    /// Ranking::waitingCallers, as they are now.
    fn waiting_callers(&self) -> Vec<WaitingCaller>;
    /// Ranking::stationLoggedLast. Ranking reads it when it evaluates and is told of no change.
    fn station_logged_last(&self) -> Option<StationLoggedLast>;
    /// Whether the QSO's messages can go to a station of this callsign, in capitals, under
    /// activityInForce ('CL-097-02'). The rule is the QSO's, whose crate ranking cannot name.
    fn callsign_callable(&self, other_callsign: &str) -> bool;
}

/// The attributes of StationSeam whose changes Ranking is told. A change of otherCallsign is told
/// once waitingCallers and left have what the end of the QSO made of them, and before one of
/// waitingCallers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    SelectedStrategy,
    Band,
    OperatingMode,
    AutoOn,
    OtherCallsign,
    WaitingCallers,
}

/// Ranking::rankedListPort (RankedListPort), to the QSO and to Auto.
pub trait AutoSeam {
    fn ranked_list(&mut self, ranked_list: RankedList);
}

/// Ranking::rankingPort (RankingPort), its out items, connection rankingUI.
pub trait BandActivitySeam {
    fn ranked_list(&mut self, ranked_list: RankedList);
    fn ranked_message(&mut self, ranked_message: RankedMessage);
}

/// Ranking::rxFrequencyRankingPort (RankedMessagePort), connection rxFrequencyRanking.
pub trait RxFrequencySeam {
    fn ranked_message(&mut self, ranked_message: RankedMessage);
}

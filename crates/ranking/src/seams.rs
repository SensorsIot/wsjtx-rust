use std::sync::Arc;

use crate::settings::{
    Contest, Continent, CountryFile, DisplaySettings, MostWantedList, OperatingMode,
    OperatingStrategy, WantedEntry, WantedWorked,
};
use crate::shack_log::ShackLogRecord;
use crate::types::{RankedList, RankedMessage};

/// Ranking::settingsPort (~WsjtRustSettings::SettingsPort), connection rankingSettings.
pub trait SettingsSeam {
    /// SettingsPort::callsign.
    fn callsign(&self) -> String;
    /// SettingsPort::gridLocator.
    fn grid_locator(&self) -> String;
    /// SettingsPort::operatingStrategies.
    fn operating_strategies(&self) -> Vec<OperatingStrategy>;
    /// SettingsPort::contests.
    fn contests(&self) -> Vec<Contest>;
    /// SettingsPort::selectedContest.
    fn selected_contest(&self) -> Option<Contest>;
    /// SettingsPort::contestSelectedAt.
    fn contest_selected_at(&self) -> Option<String>;
    /// SettingsPort::mostWantedListInUse.
    fn most_wanted_list_in_use(&self) -> Option<MostWantedList>;
    /// SettingsPort::countryFileInUse: the same `Arc` while the file is unchanged, another
    /// after each change. Ranking tells a change by it, and keeps what it forms of the file.
    fn country_file_in_use(&self) -> Arc<CountryFile>;
    /// SettingsPort::wantedList.
    fn wanted_list(&self) -> Vec<WantedEntry>;
    /// SettingsPort::shackContinent.
    fn shack_continent(&self) -> Option<Continent>;
    /// SettingsPort::cqWords.
    fn cq_words(&self) -> Vec<String>;
    /// SettingsPort::displaySettings.
    fn display_settings(&self) -> DisplaySettings;
    /// SettingsPort::wantedWorked.
    fn wanted_worked(&mut self, wanted_worked: WantedWorked);
}

/// The attributes of Ranking::settingsPort that SettingsSeam reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsAttribute {
    /// SettingsPort::callsign.
    Callsign,
    /// SettingsPort::gridLocator.
    GridLocator,
    /// SettingsPort::operatingStrategies.
    OperatingStrategies,
    /// SettingsPort::contests.
    Contests,
    /// SettingsPort::selectedContest.
    SelectedContest,
    /// SettingsPort::contestSelectedAt.
    ContestSelectedAt,
    /// SettingsPort::mostWantedListInUse.
    MostWantedListInUse,
    /// SettingsPort::countryFileInUse.
    CountryFileInUse,
    /// SettingsPort::wantedList.
    WantedList,
    /// SettingsPort::shackContinent.
    ShackContinent,
    /// SettingsPort::cqWords.
    CqWords,
    /// SettingsPort::displaySettings.
    DisplaySettings,
}

/// Ranking::bandPicturePort (~WsjtRustBandPicture::BandPicturePort), its attributes.
pub trait BandPictureSeam {
    /// BandPicturePort::receiveReady.
    fn receive_ready(&self) -> bool;
    /// BandPicturePort::pskSpotsInUse.
    fn psk_spots_in_use(&self) -> bool;
    /// BandPicturePort::heardBy.
    fn heard_by(&self) -> Vec<String>;
    /// BandPicturePort::sendingPSKSpots.
    fn sending_psk_spots(&self) -> Vec<String>;
}

/// The attributes of Ranking::bandPicturePort that BandPictureSeam reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BandPictureAttribute {
    /// BandPicturePort::receiveReady.
    ReceiveReady,
    /// BandPicturePort::pskSpotsInUse.
    PskSpotsInUse,
    /// BandPicturePort::heardBy.
    HeardBy,
    /// BandPicturePort::sendingPSKSpots.
    SendingPskSpots,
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
    /// Ranking::selectedStrategy.
    fn selected_strategy(&self) -> OperatingStrategy;
    /// Ranking::band.
    fn band(&self) -> Option<String>;
    /// Ranking::operatingMode.
    fn operating_mode(&self) -> OperatingMode;
    /// Ranking::autoOn.
    fn auto_on(&self) -> bool;
    /// Ranking::otherCallsign.
    fn other_callsign(&self) -> Option<String>;
    /// Ranking::keptCallsigns. Ranking reads it when it evaluates and is told of no change.
    fn kept_callsigns(&self) -> Vec<String>;
}

/// The attributes of StationSeam whose changes Ranking is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationAttribute {
    /// Ranking::selectedStrategy.
    SelectedStrategy,
    /// Ranking::band.
    Band,
    /// Ranking::operatingMode.
    OperatingMode,
    /// Ranking::autoOn.
    AutoOn,
    /// Ranking::otherCallsign.
    OtherCallsign,
}

/// Ranking::rankedListPort (RankedListPort), connection autoRanking.
pub trait AutoSeam {
    /// RankedListPort::rankedList.
    fn ranked_list(&mut self, ranked_list: RankedList);
}

/// Ranking::rankingPort (RankingPort), its out items, connection rankingUI.
pub trait BandActivitySeam {
    /// RankingPort::rankedList.
    fn ranked_list(&mut self, ranked_list: RankedList);
    /// RankingPort::rankedMessage.
    fn ranked_message(&mut self, ranked_message: RankedMessage);
}

/// Ranking::rxFrequencyRankingPort (RankedMessagePort), connection rxFrequencyRanking.
pub trait RxFrequencySeam {
    /// RankedMessagePort::rankedMessage.
    fn ranked_message(&mut self, ranked_message: RankedMessage);
}

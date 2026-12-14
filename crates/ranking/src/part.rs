use crate::band_picture::DecodedMessage;
use crate::receive::{NewSource, PeriodDecoded};
use crate::seams::{
    AutoSeam, BandActivitySeam, BandPictureAttribute, BandPictureSeam, RxFrequencySeam,
    SettingsAttribute, SettingsSeam, StationAttribute, StationSeam, WorkedBeforeAttribute,
    WorkedBeforeSeam,
};
use crate::settings::Continent;
use crate::types::{
    ClearIgnoreList, ClearOperatorAlerts, IgnoreCommand, OperatorAlertEntry, RankingRefused,
};

/// The ports and bound attributes of WstxRanking::Ranking, filled by the entry point.
pub struct RankingSeams {
    /// Ranking::settingsPort.
    pub settings: Box<dyn SettingsSeam>,
    /// Ranking::bandPicturePort.
    pub band_picture: Box<dyn BandPictureSeam>,
    /// Ranking::workedBeforePort.
    pub worked_before: Box<dyn WorkedBeforeSeam>,
    /// The attributes of Ranking the station binds.
    pub station: Box<dyn StationSeam>,
    /// Ranking::rankedListPort.
    pub auto: Box<dyn AutoSeam>,
    /// Ranking::rankingPort.
    pub band_activity: Box<dyn BandActivitySeam>,
    /// Ranking::rxFrequencyRankingPort.
    pub rx_frequency: Box<dyn RxFrequencySeam>,
}

/// WstxRanking::Ranking.
pub struct Ranking {
    _seams: RankingSeams,
}

impl Ranking {
    /// WstxRanking::Ranking, at the shack's start.
    pub fn new(_seams: RankingSeams) -> Self {
        todo!()
    }

    /// Ranking::bandPicturePort.decodedMessage.
    pub fn decoded_message(&mut self, _decoded_message: DecodedMessage) {
        todo!()
    }

    /// Ranking::bandPicturePort.periodDecoded.
    pub fn period_decoded(&mut self, _period_decoded: PeriodDecoded) {
        todo!()
    }

    /// Ranking::bandPicturePort.newSource.
    pub fn new_source(&mut self, _new_source: NewSource) {
        todo!()
    }

    /// A change of an attribute of Ranking::bandPicturePort.
    pub fn band_picture_changed(&mut self, _changed: BandPictureAttribute) {
        todo!()
    }

    /// A change of an attribute of Ranking::settingsPort.
    pub fn settings_changed(&mut self, _changed: SettingsAttribute) {
        todo!()
    }

    /// A change of an attribute of Ranking::workedBeforePort.
    pub fn worked_before_changed(&mut self, _changed: WorkedBeforeAttribute) {
        todo!()
    }

    /// A change of an attribute of Ranking the station binds.
    pub fn station_changed(&mut self, _changed: StationAttribute) {
        todo!()
    }

    /// Ranking::rankingPort.ignoreCommand; the error is RankingPort::rankingRefused.
    pub fn ignore_command(&mut self, _ignore_command: IgnoreCommand) -> Result<(), RankingRefused> {
        todo!()
    }

    /// Ranking::rankingPort.clearIgnoreList; the error is RankingPort::rankingRefused.
    pub fn clear_ignore_list(
        &mut self,
        _clear_ignore_list: ClearIgnoreList,
    ) -> Result<(), RankingRefused> {
        todo!()
    }

    /// Ranking::rankingPort.clearOperatorAlerts; the error is RankingPort::rankingRefused.
    pub fn clear_operator_alerts(
        &mut self,
        _clear_operator_alerts: ClearOperatorAlerts,
    ) -> Result<(), RankingRefused> {
        todo!()
    }

    /// Ranking::rankingPort.ignoreList.
    pub fn ignore_list(&self) -> &[String] {
        todo!()
    }

    /// Ranking::rankingPort.ownContinent.
    pub fn own_continent(&self) -> Option<Continent> {
        todo!()
    }

    /// Ranking::rankingPort.derivedContinent.
    pub fn derived_continent(&self) -> Option<Continent> {
        todo!()
    }

    /// Ranking::rankingPort.operatorAlertHistory.
    pub fn operator_alert_history(&self) -> &[OperatorAlertEntry] {
        todo!()
    }
}

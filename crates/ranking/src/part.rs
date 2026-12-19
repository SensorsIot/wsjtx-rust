use std::collections::HashMap;

use crate::band_picture::DecodedMessage;
use crate::callsign::{has_entry_form, is_exact, named_entry, views};
use crate::evaluate::{first_of_two, Entry, Evaluation, Inputs, Selection};
use crate::geo::locator_centre;
use crate::receive::{NewSource, PeriodDecoded};
use crate::seams::{
    AutoSeam, BandActivitySeam, BandPictureAttribute, BandPictureSeam, RxFrequencySeam,
    SettingsAttribute, SettingsSeam, StationAttribute, StationSeam, WorkedBeforeSeam,
};
use crate::sets::Sets;
use crate::settings::{Continent, OperatorAlertSound, WantedWorked, WorkedSince};
use crate::types::{
    ClearIgnoreList, ClearOperatorAlerts, IgnoreCommand, OperatorAlertEntry, RankedList,
    RankedMessage, RankingLimits, RankingRefusalReason, RankingRefused, RankingRequest,
    RankingResultKind,
};

const MS_PER_MINUTE: i64 = 60_000;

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

/// A decoded message ranking keeps, with the OperatorAlert it caused.
struct Kept {
    message: DecodedMessage,
    alert: Option<OperatorAlertEntry>,
    /// The drops before the message was kept.
    drops: u64,
}

/// What a worked set depends on of the selection: its window, its contest and the moment
/// of the contest's selection ('CL-010-13').
#[derive(Debug, Clone, PartialEq)]
struct SetsBasis {
    window: Option<WorkedSince>,
    contest: Option<String>,
    selected_at: Option<String>,
}

/// WstxRanking::Ranking.
pub struct Ranking {
    seams: RankingSeams,
    ignore_list: Vec<String>,
    own_continent: Option<Continent>,
    derived_continent: Option<Continent>,
    alert_history: Vec<OperatorAlertEntry>,
    last_alert_id: u64,
    /// Of each callsign and station band, the latest period start of an OperatorAlert.
    alerted: HashMap<(String, Option<String>), i64>,
    /// The latest PeriodDecoded, with the drops before it was given.
    latest_period: Option<(PeriodDecoded, u64)>,
    kept: Vec<Kept>,
    /// The drops so far: each NewSource and each receiveReady going false. Receive numbers
    /// each source from 0, so a kept message counts for the latest PeriodDecoded only when
    /// no drop lies between them ('CL-039-02').
    drops: u64,
    sets_basis: SetsBasis,
    sets: Sets,
}

impl Ranking {
    /// WstxRanking::Ranking, at the shack's start.
    pub fn new(seams: RankingSeams) -> Self {
        let sets = Sets::new(&seams.settings.country_file_in_use());
        let mut ranking = Self {
            seams,
            sets,
            ignore_list: Vec::new(),
            own_continent: None,
            derived_continent: None,
            alert_history: Vec::new(),
            last_alert_id: 0,
            alerted: HashMap::new(),
            latest_period: None,
            kept: Vec::new(),
            drops: 0,
            sets_basis: SetsBasis {
                window: None,
                contest: None,
                selected_at: None,
            },
        };
        ranking.sets_basis = ranking.current_sets_basis();
        ranking.update_continents();
        ranking
    }

    /// Ranking::bandPicturePort.decodedMessage.
    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let inputs = self.inputs();
        self.renew_sets(&inputs, decoded_message.period_start_ms);
        let evaluated =
            Evaluation::new(&inputs, &self.sets).evaluate(std::slice::from_ref(&decoded_message));
        let first = first_of_two(&views(&decoded_message), &inputs.my_call);
        let alert = evaluated
            .entries
            .iter()
            .find(|e| e.message.dxpedition_addressee == first)
            .and_then(|entry| self.judge(entry, &decoded_message, &inputs));
        if let Some(alert) = &alert {
            self.record(alert.clone());
        }
        self.give_direct(evaluated.entries, first, alert.as_ref());
        if self.seams.band_picture.receive_ready() {
            self.kept.push(Kept {
                message: decoded_message,
                alert,
                drops: self.drops,
            });
        }
    }

    /// Ranking::bandPicturePort.periodDecoded.
    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        self.latest_period = Some((period_decoded, self.drops));
        self.give_ranked_list();
        self.kept
            .retain(|k| k.message.message_number >= period_decoded.first_number);
    }

    /// Ranking::bandPicturePort.newSource.
    pub fn new_source(&mut self, _new_source: NewSource) {
        self.drop_kept();
    }

    /// A change of an attribute of Ranking::bandPicturePort.
    pub fn band_picture_changed(&mut self, changed: BandPictureAttribute) {
        if changed == BandPictureAttribute::ReceiveReady && !self.seams.band_picture.receive_ready()
        {
            self.drop_kept();
        }
    }

    /// The kept messages dropped: none kept before or after counts for the latest
    /// PeriodDecoded ('CL-039-02').
    fn drop_kept(&mut self) {
        self.kept.clear();
        self.drops += 1;
    }

    /// A change of an attribute of Ranking::settingsPort.
    pub fn settings_changed(&mut self, changed: SettingsAttribute) {
        match changed {
            SettingsAttribute::Callsign
            | SettingsAttribute::GridLocator
            | SettingsAttribute::ShackContinent => self.update_continents(),
            SettingsAttribute::CountryFileInUse => {
                self.update_continents();
                self.sets_changed();
            }
            SettingsAttribute::WantedList => self.report_wanted_worked(),
            SettingsAttribute::OperatingStrategies
            | SettingsAttribute::Contests
            | SettingsAttribute::MostWantedListInUse
            | SettingsAttribute::CqWords
            | SettingsAttribute::DisplaySettings => {}
        }
    }

    /// A change of WorkedBeforePort::records. The records the shack log reads at the shack's
    /// start are no change: the caller reports none for that read, also when it ends after `new`
    /// ('CL-124-03').
    pub fn worked_before_changed(&mut self) {
        self.sets_changed();
        self.report_wanted_worked();
    }

    /// A change of an attribute of Ranking the station binds.
    pub fn station_changed(&mut self, changed: StationAttribute) {
        match changed {
            StationAttribute::SelectedStrategy
            | StationAttribute::SelectedContest
            | StationAttribute::ContestSelectedAt => {
                if self.current_sets_basis() != self.sets_basis {
                    self.sets_changed();
                }
            }
            StationAttribute::Band => self.give_facts_again(),
            StationAttribute::OperatingMode
            | StationAttribute::AutoOn
            | StationAttribute::OtherCallsign
            | StationAttribute::ActivityInForce => {}
        }
    }

    /// Ranking::rankingPort.ignoreCommand; the error is RankingPort::rankingRefused.
    pub fn ignore_command(&mut self, ignore_command: IgnoreCommand) -> Result<(), RankingRefused> {
        let entry = ignore_command.ignore_entry.clone();
        let listed = self.ignore_list.contains(&entry);
        let reason = if self.seams.station.auto_on() {
            Some(RankingRefusalReason::AutoIsOn)
        } else if ignore_command.ignore && !has_entry_form(&entry) {
            Some(RankingRefusalReason::InvalidEntry)
        } else if ignore_command.ignore
            && !listed
            && self.ignore_list.len() >= RankingLimits::IGNORE_LIST_MAX
        {
            Some(RankingRefusalReason::IgnoreListFull)
        } else {
            None
        };
        if let Some(refusal_reason) = reason {
            return Err(RankingRefused {
                request: RankingRequest::IgnoreCommand(ignore_command),
                refusal_reason,
            });
        }
        self.ignore_list.retain(|e| *e != entry);
        if ignore_command.ignore {
            self.ignore_list.push(entry);
        }
        Ok(())
    }

    /// Ranking::rankingPort.clearIgnoreList; the error is RankingPort::rankingRefused.
    pub fn clear_ignore_list(
        &mut self,
        clear_ignore_list: ClearIgnoreList,
    ) -> Result<(), RankingRefused> {
        if self.seams.station.auto_on() {
            return Err(RankingRefused {
                request: RankingRequest::ClearIgnoreList(clear_ignore_list),
                refusal_reason: RankingRefusalReason::AutoIsOn,
            });
        }
        self.ignore_list.clear();
        Ok(())
    }

    /// Ranking::rankingPort.clearOperatorAlerts; the error is RankingPort::rankingRefused.
    pub fn clear_operator_alerts(
        &mut self,
        clear_operator_alerts: ClearOperatorAlerts,
    ) -> Result<(), RankingRefused> {
        if self.seams.station.auto_on() {
            return Err(RankingRefused {
                request: RankingRequest::ClearOperatorAlerts(clear_operator_alerts),
                refusal_reason: RankingRefusalReason::AutoIsOn,
            });
        }
        self.alert_history.clear();
        Ok(())
    }

    /// Ranking::rankingPort.ignoreList.
    pub fn ignore_list(&self) -> &[String] {
        &self.ignore_list
    }

    /// Ranking::rankingPort.ownContinent.
    pub fn own_continent(&self) -> Option<Continent> {
        self.own_continent
    }

    /// Ranking::rankingPort.derivedContinent.
    pub fn derived_continent(&self) -> Option<Continent> {
        self.derived_continent
    }

    /// Ranking::rankingPort.operatorAlertHistory.
    pub fn operator_alert_history(&self) -> &[OperatorAlertEntry] {
        &self.alert_history
    }

    /// The sets an evaluation at `period_start_ms` with these inputs works with.
    fn renew_sets(&mut self, inputs: &Inputs, period_start_ms: i64) {
        self.sets.renew(
            &self.seams.settings.country_file_in_use(),
            self.seams.worked_before.records(),
            inputs,
            period_start_ms,
        );
    }

    /// What ranking reads for an evaluation, at this moment.
    fn inputs(&self) -> Inputs {
        let settings = &self.seams.settings;
        let station = &self.seams.station;
        let band_picture = &self.seams.band_picture;
        Inputs {
            my_call: settings.callsign().trim().to_ascii_uppercase(),
            my_grid: settings.grid_locator(),
            band: station.band(),
            mode: station.operating_mode(),
            selection: self.selection(),
            ignore: self.ignore_list.clone(),
            wanted: settings.wanted_list(),
            heard_by: band_picture.heard_by(),
            psk_spots_in_use: band_picture.psk_spots_in_use(),
            cq_words: settings.cq_words(),
            own_continent: self.own_continent,
            most_wanted: settings.most_wanted_list_in_use(),
            miles: settings.display_settings().distance_in_miles,
        }
    }

    /// The selected strategy or contest with its keys as the settings hold them.
    fn selection(&self) -> Option<Selection> {
        let station = &self.seams.station;
        if let Some(strategy) = station.selected_strategy() {
            let held = self
                .seams
                .settings
                .operating_strategies()
                .into_iter()
                .find(|s| s.name == strategy.name);
            return Some(Selection::Strategy(held.unwrap_or(strategy)));
        }
        let contest = station.selected_contest()?;
        let held = self
            .seams
            .settings
            .contests()
            .into_iter()
            .find(|c| c.id == contest.id);
        Some(Selection::Contest {
            contest: held.unwrap_or(contest),
            selected_at: station.contest_selected_at(),
        })
    }

    fn current_sets_basis(&self) -> SetsBasis {
        match self.selection() {
            Some(Selection::Strategy(s)) => SetsBasis {
                window: s.ranking_keys.worked_since,
                contest: None,
                selected_at: None,
            },
            Some(Selection::Contest {
                contest,
                selected_at,
            }) => SetsBasis {
                window: None,
                contest: Some(contest.id),
                selected_at,
            },
            None => SetsBasis {
                window: None,
                contest: None,
                selected_at: None,
            },
        }
    }

    /// ownContinent and derivedContinent ('CL-039-33').
    fn update_continents(&mut self) {
        let settings = &self.seams.settings;
        self.sets.renew_country(&settings.country_file_in_use());
        let index = self.sets.country();
        self.derived_continent = index.entity_of(&settings.callsign()).map(|e| e.continent);
        self.own_continent = settings
            .shack_continent()
            .or(self.derived_continent)
            .or_else(|| {
                locator_centre(&settings.grid_locator())
                    .and_then(|point| index.nearest(point))
                    .map(|e| e.continent)
            });
    }

    /// A worked set changed: the latest period evaluated again, and its facts given again.
    fn sets_changed(&mut self) {
        self.sets_basis = self.current_sets_basis();
        if self.latest_period.is_some() {
            self.give_ranked_list();
            self.give_facts_again();
        }
    }

    /// The kept decoded messages of the latest PeriodDecoded's span, of its source and
    /// receive readiness.
    fn span(&self) -> impl Iterator<Item = &Kept> {
        let period = self.latest_period;
        self.kept
            .iter()
            .filter(move |k| in_span(period, k.drops, k.message.message_number))
    }

    /// The RankedList of the latest PeriodDecoded, on rankedListPort and rankingPort.
    fn give_ranked_list(&mut self) {
        let Some((period, _)) = self.latest_period else {
            return;
        };
        let messages: Vec<DecodedMessage> = self.span().map(|k| k.message.clone()).collect();
        let alerts: HashMap<u32, OperatorAlertEntry> = self
            .span()
            .filter_map(|k| Some((k.message.message_number, k.alert.clone()?)))
            .collect();
        let inputs = self.inputs();
        self.renew_sets(&inputs, period.period_start_ms);
        let evaluated = Evaluation::new(&inputs, &self.sets).evaluate(&messages);
        let ranked_messages = evaluated
            .entries
            .into_iter()
            .map(|entry| {
                let mut rm = entry.message;
                let first = first_of_two(&views(&rm.decoded_message), &inputs.my_call);
                if rm.dxpedition_addressee == first {
                    rm.operator_alert = alerts.get(&rm.decoded_message.message_number).cloned();
                }
                rm
            })
            .collect();
        let list = RankedList {
            period_decoded: period,
            ranked_messages,
            off_band: evaluated.off_band,
            tally: evaluated.tally,
        };
        self.seams.auto.ranked_list(list.clone());
        self.seams.band_activity.ranked_list(list);
    }

    /// The RankedMessages of every decoded message of the latest PeriodDecoded, again.
    fn give_facts_again(&mut self) {
        let again: Vec<(DecodedMessage, Option<OperatorAlertEntry>)> = self
            .span()
            .map(|k| (k.message.clone(), k.alert.clone()))
            .collect();
        let inputs = self.inputs();
        for (message, alert) in again {
            self.renew_sets(&inputs, message.period_start_ms);
            let evaluated =
                Evaluation::new(&inputs, &self.sets).evaluate(std::slice::from_ref(&message));
            let first = first_of_two(&views(&message), &inputs.my_call);
            self.give_direct(evaluated.entries, first, alert.as_ref());
        }
    }

    /// The RankedMessages of a decoded message evaluated alone, on rankingPort and
    /// rxFrequencyRankingPort: none for one that names no other station ('CL-055-02').
    fn give_direct(
        &mut self,
        entries: Vec<Entry>,
        first: Option<crate::types::DXpeditionAddressee>,
        alert: Option<&OperatorAlertEntry>,
    ) {
        let mut direct: Vec<RankedMessage> = entries
            .into_iter()
            .filter(|e| e.other.is_some())
            .map(|e| {
                let mut rm = e.message;
                rm.rank = None;
                rm.result_kind = None;
                rm.contest_result = None;
                if !rm.grey {
                    rm.why = None;
                }
                if rm.dxpedition_addressee == first {
                    rm.operator_alert = alert.cloned();
                }
                rm
            })
            .collect();
        direct.sort_by_key(|rm| rm.dxpedition_addressee != first);
        for rm in direct {
            self.seams.band_activity.ranked_message(rm.clone());
            self.seams.rx_frequency.ranked_message(rm);
        }
    }

    /// The OperatorAlert a newly decoded message causes ('CL-042-04'), judged by its
    /// RankedMessage evaluated alone.
    fn judge(
        &self,
        entry: &Entry,
        message: &DecodedMessage,
        inputs: &Inputs,
    ) -> Option<OperatorAlertEntry> {
        let call = entry.other.clone()?;
        let selection = inputs.selection.as_ref()?;
        let (selection_name, selection_sound) = match selection {
            Selection::Strategy(s) => (s.name.clone(), s.operator_alert_sound),
            Selection::Contest { contest, .. } => {
                (contest.name.clone(), contest.operator_alert_sound)
            }
        };
        let band = inputs
            .band
            .as_deref()
            .map(|b| b.trim().to_ascii_lowercase())
            .filter(|b| !b.is_empty());
        let rm = &entry.message;
        let sound = if entry.calls_station {
            let in_qso = self
                .seams
                .station
                .other_callsign()
                .is_some_and(|other| other.trim().eq_ignore_ascii_case(&call));
            let ignored = named_entry(inputs.ignore.iter().map(String::as_str), &call).is_some();
            if in_qso || ignored {
                return None;
            }
            Some(OperatorAlertSound::OldPhone)
        } else {
            rm.rank?;
            let kind = rm.result_kind?;
            let alerts = match (selection, kind) {
                (_, RankingResultKind::Wanted) => true,
                (Selection::Strategy(_), RankingResultKind::Candidate) => true,
                (Selection::Contest { .. }, RankingResultKind::Candidate) => {
                    rm.contest_result.is_some_and(|r| r.new_multiplier)
                }
                (_, RankingResultKind::CallsOwnCallsign) => false,
            };
            if !alerts {
                return None;
            }
            if kind == RankingResultKind::Candidate {
                let dedupe_ms = RankingLimits::OPERATOR_ALERT_DEDUPE_MINUTES * MS_PER_MINUTE;
                let recent = self
                    .alerted
                    .get(&(call.clone(), band.clone()))
                    .is_some_and(|start| message.period_start_ms - start < dedupe_ms);
                if recent {
                    return None;
                }
            }
            selection_sound
        };
        Some(OperatorAlertEntry {
            id: self.last_alert_id + 1,
            period_start_ms: message.period_start_ms,
            callsign: call,
            message_text: message.content.clone(),
            selection_name,
            band,
            operating_mode: inputs.mode,
            calls_own_station: entry.calls_station,
            snr_db: message.snr_db,
            dxcc_entity_name: entry.dxcc_name.clone(),
            sound,
        })
    }

    /// An OperatorAlert at the end of the history, the oldest dropped beyond its maximum.
    fn record(&mut self, alert: OperatorAlertEntry) {
        self.last_alert_id = alert.id;
        let latest = self
            .alerted
            .entry((alert.callsign.clone(), alert.band.clone()))
            .or_insert(alert.period_start_ms);
        *latest = (*latest).max(alert.period_start_ms);
        self.alert_history.push(alert);
        if self.alert_history.len() > RankingLimits::OPERATOR_ALERT_HISTORY_MAX {
            let over = self.alert_history.len() - RankingLimits::OPERATOR_ALERT_HISTORY_MAX;
            self.alert_history.drain(..over);
        }
    }

    /// WantedWorked for each exact entry of the wanted list worked since it was added
    /// ('CL-124-03').
    fn report_wanted_worked(&mut self) {
        self.sets.renew_log(
            &self.seams.settings.country_file_in_use(),
            self.seams.worked_before.records(),
        );
        let worked: Vec<String> = self
            .seams
            .settings
            .wanted_list()
            .into_iter()
            .filter(|entry| is_exact(&entry.pattern))
            .filter(|entry| self.sets.worked_since(&entry.pattern, entry.added_utc_ms))
            .map(|entry| entry.pattern)
            .collect();
        for pattern in worked {
            self.seams.settings.wanted_worked(WantedWorked { pattern });
        }
    }
}

/// Whether a kept message, kept after `drops` drops and numbered `number`, is of the span of
/// the latest PeriodDecoded: of the same source and receive readiness, and numbered inside it.
fn in_span(latest_period: Option<(PeriodDecoded, u64)>, drops: u64, number: u32) -> bool {
    latest_period.is_some_and(|(p, period_drops)| {
        period_drops == drops && (p.first_number..p.next_number).contains(&number)
    })
}

#[cfg(test)]
mod tests;

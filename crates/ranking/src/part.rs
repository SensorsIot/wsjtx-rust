use std::collections::HashMap;

use crate::band_picture::DecodedMessage;
use crate::callsign::{has_entry_form, is_exact, views, EndedQSO, Withheld};
use crate::evaluate::{
    first_of_two, highlight, is_same_message, Entry, Evaluation, Inputs, Selection,
};
use crate::geo::locator_centre;
use crate::qso::{Activity, LeaveReason};
use crate::receive::{NewSource, PeriodDecoded};
use crate::seams::{
    AutoSeam, BandActivitySeam, BandPictureSeam, RxFrequencySeam, SettingsAttribute, SettingsSeam,
    StationAttribute, StationSeam, WorkedBeforeSeam,
};
use crate::sets::Sets;
use crate::settings::{
    Continent, HighlightEntry, OperatingMode, OperatorAlertSound, WantedWorked, WorkedSince,
};
use crate::types::{
    ClearIgnoreList, ClearOperatorAlerts, DXpeditionAddressee, IgnoreCommand, OperatorAlertEntry,
    RankedList, RankedMessage, RankingLimits, RankingRefusalReason, RankingRefused, RankingRequest,
    RankingResultKind, RetryPause,
};

const MS_PER_MINUTE: i64 = 60_000;

/// The ports and bound attributes of WsjtRustRanking::Ranking, filled by the entry point.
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

/// A decoded message ranking keeps.
struct Kept {
    message: DecodedMessage,
    /// The drops before the message was kept.
    drops: u64,
    /// Its RankedMessages by its latest evaluation, alone or in a RankedList, in the order given by
    /// themselves and with the rank, which says what is worth a call.
    latest: Vec<RankedMessage>,
}

/// What a worked set depends on of the selection: the window of the strategy, or the contest
/// and the moment of its selection.
#[derive(Debug, Clone, PartialEq)]
struct SetsBasis {
    window: Option<WorkedSince>,
    contest: Option<String>,
    selected_at: Option<String>,
}

/// The station's QSO with a station, as long as it is active.
struct ActiveQSO {
    other_callsign: String,
    /// The band and the OperatingMode read last while it is active.
    band: Option<String>,
    mode: OperatingMode,
}

pub struct Ranking {
    seams: RankingSeams,
    ignore_list: Vec<String>,
    own_continent: Option<Continent>,
    alert_history: Vec<OperatorAlertEntry>,
    last_alert_id: u64,
    /// Of each callsign and station band, the latest period start of an OperatorAlert.
    alerted: HashMap<(String, Option<String>), i64>,
    active_qso: Option<ActiveQSO>,
    /// The band known last.
    band: Option<String>,
    /// The latest ended QSO of each station, band and OperatingMode, as long as his rank is withheld
    /// after it.
    ended_qsos: Vec<EndedQSO>,
    /// Of each callsign, as it was sent, the grid square of its newest message with a grid locator
    /// ('CL-055-02').
    last_grid_squares: HashMap<String, String>,
    /// The start of the newest period of a DecodedMessage or a PeriodDecoded.
    newest_period_ms: Option<i64>,
    /// The latest PeriodDecoded, with the drops before it was given.
    latest_period: Option<(PeriodDecoded, u64)>,
    /// The RankedList last given.
    latest_list: Option<RankedList>,
    kept: Vec<Kept>,
    /// The drops so far: each NewSource, each receiveReady going false and each change to another
    /// band. Receive numbers each source from 0, so a kept message counts for the latest
    /// PeriodDecoded only when no drop lies between them ('CL-039-02').
    drops: u64,
    sets_basis: SetsBasis,
    sets: Sets,
    /// The selection's highlights at their last change that ranking took in.
    highlights: Vec<HighlightEntry>,
}

impl Ranking {
    /// WsjtRustRanking::Ranking, at the shack's start, with an empty ignoreList.
    pub fn new(seams: RankingSeams) -> Self {
        let sets = Sets::new(&seams.settings.country_file_in_use());
        let band = seams.station.band();
        let mut ranking = Self {
            seams,
            sets,
            ignore_list: Vec::new(),
            own_continent: None,
            alert_history: Vec::new(),
            last_alert_id: 0,
            alerted: HashMap::new(),
            active_qso: None,
            band,
            ended_qsos: Vec::new(),
            last_grid_squares: HashMap::new(),
            newest_period_ms: None,
            latest_period: None,
            latest_list: None,
            kept: Vec::new(),
            drops: 0,
            sets_basis: SetsBasis {
                window: None,
                contest: None,
                selected_at: None,
            },
            highlights: Vec::new(),
        };
        ranking.highlights = ranking.selection().highlights().to_vec();
        ranking.sets_basis = ranking.current_sets_basis();
        ranking.update_own_continent();
        ranking
    }

    /// Ranking::ignoreList as the record of its station kept it ('CL-045-01').
    pub fn with_ignore_list(mut self, ignore_list: Vec<String>) -> Self {
        self.ignore_list = ignore_list;
        self
    }

    pub fn decoded_message(&mut self, decoded_message: DecodedMessage) {
        let inputs = self.inputs();
        self.follow_periods(decoded_message.period_start_ms);
        self.follow_grid_squares(&decoded_message);
        let entries = self.evaluate_alone(&inputs, &decoded_message);
        let first = first_of_two(&views(&decoded_message), &inputs.my_call);
        let alert = entries
            .iter()
            .find(|e| e.message.dxpedition_addressee == first)
            .and_then(|entry| self.judge(entry, &decoded_message, &inputs));
        if let Some(alert) = alert {
            self.record(alert);
        }
        let latest = first_before_second(entries, first);
        self.give_by_themselves(&latest);
        if self.seams.band_picture.receive_ready() {
            self.kept.push(Kept {
                message: decoded_message,
                drops: self.drops,
                latest,
            });
        }
    }

    pub fn period_decoded(&mut self, period_decoded: PeriodDecoded) {
        let start_ms = period_decoded.period_start_ms;
        self.follow_periods(start_ms);
        self.latest_period = Some((period_decoded, self.drops));
        self.end_withholding(start_ms);
        self.give_latest_period();
        self.kept
            .retain(|k| k.message.message_number >= period_decoded.first_number);
    }

    /// Drops each ended QSO whose station has his rank withheld no more, by the messages of the
    /// latest PeriodDecoded.
    fn end_withholding(&mut self, period_start_ms: i64) {
        let mut ended_qsos = std::mem::take(&mut self.ended_qsos);
        let my_call = self.my_call();
        let period: Vec<&DecodedMessage> = self.span().map(|kept| &kept.message).collect();
        ended_qsos.retain(|ended| !ended.is_over(period_start_ms, &period, &my_call));
        self.ended_qsos = ended_qsos;
    }

    fn my_call(&self) -> String {
        let callsign = self.seams.settings.callsign();
        callsign.trim().to_ascii_uppercase()
    }

    pub fn new_source(&mut self, _new_source: NewSource) {
        self.drop_kept();
    }

    /// A change of Ranking::bandPicturePort.receiveReady.
    pub fn receive_ready_changed(&mut self) {
        if !self.seams.band_picture.receive_ready() {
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
            SettingsAttribute::GridLocator | SettingsAttribute::ShackContinent => {
                self.update_own_continent()
            }
            SettingsAttribute::CountryFileInUse => {
                self.update_own_continent();
                self.sets_changed();
            }
            SettingsAttribute::WantedList => self.report_wanted_worked(),
            SettingsAttribute::SelectedContest | SettingsAttribute::ContestSelectedAt => {
                self.selection_changed()
            }
            SettingsAttribute::OperatingStrategies | SettingsAttribute::Contests => {
                self.highlights_changed()
            }
            SettingsAttribute::MostWantedListInUse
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
            StationAttribute::SelectedStrategy => self.selection_changed(),
            StationAttribute::Band => {
                self.follow_band_and_mode();
                self.follow_band();
            }
            StationAttribute::OperatingMode => self.follow_band_and_mode(),
            StationAttribute::OtherCallsign => self.follow_qso(),
            StationAttribute::WaitingCallers => self.follow_waiting_callers(),
            StationAttribute::AutoOn => {}
        }
    }

    fn follow_periods(&mut self, period_start_ms: i64) {
        self.newest_period_ms = self.newest_period_ms.max(Some(period_start_ms));
    }

    /// Gives the latest period again where a caller of its list waits no more ('CL-039-02'). One who
    /// has come since waits for the list of his period.
    fn follow_waiting_callers(&mut self) {
        if self.seams.station.activity_in_force() == Activity::Hound {
            return;
        }
        let waiting = self.seams.station.waiting_callers();
        let waits = |ranked: &RankedMessage| {
            waiting
                .iter()
                .any(|caller| is_same_message(&caller.received_message, &ranked.decoded_message))
        };
        let has_left = self.latest_list.as_ref().is_some_and(|list| {
            list.ranked_messages
                .iter()
                .take_while(|r| r.result_kind == Some(RankingResultKind::CallsOwnCallsign))
                .any(|ranked| !waits(ranked))
        });
        if has_left {
            self.give_latest_period();
        }
    }

    fn follow_grid_squares(&mut self, message: &DecodedMessage) {
        for view in views(message) {
            if let (Some(other), Some(grid)) = (view.other, view.grid) {
                self.last_grid_squares.insert(other, grid);
            }
        }
    }

    fn follow_band_and_mode(&mut self) {
        if let Some(active) = &mut self.active_qso {
            active.band = self.seams.station.band();
            active.mode = self.seams.station.operating_mode();
        }
    }

    /// Begins the ranking anew on another band ('CL-039-02'). A band that is unknown for a time and
    /// comes back the same is no change.
    fn follow_band(&mut self) {
        let Some(band) = self.seams.station.band() else {
            return;
        };
        let before = self.band.replace(band);
        if before.is_some() && before != self.band {
            self.drop_kept();
        }
    }

    /// Takes the other station of the station's QSO: another one, or none, ends the QSO with the
    /// one before ('CL-097-15').
    fn follow_qso(&mut self) {
        let other = self
            .seams
            .station
            .other_callsign()
            .map(|other| other.trim().to_ascii_uppercase());
        if self.active_qso.as_ref().map(|qso| &qso.other_callsign) == other.as_ref() {
            return;
        }
        let ended = self.active_qso.take();
        let has_ended = ended.is_some();
        if let Some(ended) = ended {
            self.withhold_rank(ended);
        }
        if let Some(other_callsign) = other {
            self.ended_qsos
                .retain(|ended| ended.other_callsign != other_callsign);
            self.active_qso = Some(ActiveQSO {
                other_callsign,
                band: self.seams.station.band(),
                mode: self.seams.station.operating_mode(),
            });
        }
        if has_ended {
            self.give_latest_period();
        }
    }

    /// Withholds the rank of the station of a QSO that has ended ('CL-097-15').
    fn withhold_rank(&mut self, qso: ActiveQSO) {
        // Before the first period no QSO with a station can have begun.
        let Some(newest_period_ms) = self.newest_period_ms else {
            return;
        };
        let works_another = self.seams.station.left().is_some_and(|left| {
            left.leave_reason == LeaveReason::WorksAnother
                && left
                    .other_callsign
                    .trim()
                    .eq_ignore_ascii_case(&qso.other_callsign)
        });
        let withheld = if works_another {
            Withheld::UntilFree
        } else {
            let retry_minutes = self.selection().auto_keys().retry_minutes;
            Withheld::UntilMs(newest_period_ms + i64::from(retry_minutes) * MS_PER_MINUTE)
        };
        self.ended_qsos.retain(|ended| {
            ended.other_callsign != qso.other_callsign
                || ended.band != qso.band
                || ended.operating_mode != qso.mode
        });
        self.ended_qsos.push(EndedQSO {
            other_callsign: qso.other_callsign,
            band: qso.band,
            operating_mode: qso.mode,
            withheld,
            newest_period_ms,
        });
    }

    /// Ranking::rankingPort.ignoreCommand; the error is RankingPort::rankingRefused.
    pub fn ignore_command(&mut self, ignore_command: IgnoreCommand) -> Result<(), RankingRefused> {
        let country = self.sets.country();
        let given = &ignore_command.ignore_entry;
        // First a country: in capitals ITALY has the form of a callsign too.
        let entity = country.named_by_entry(given);
        let is_it = |listed: &String| match entity {
            Some(entity) => country.is_named_by(entity, listed),
            None => listed == given,
        };
        let others: Vec<String> = self
            .ignore_list
            .iter()
            .filter(|listed| !is_it(listed))
            .cloned()
            .collect();
        let reason = if self.seams.station.auto_on() {
            Some(RankingRefusalReason::AutoIsOn)
        } else if ignore_command.ignore && entity.is_none() && !has_entry_form(given) {
            Some(RankingRefusalReason::InvalidEntry)
        } else if ignore_command.ignore && others.len() >= RankingLimits::IGNORE_LIST_MAX {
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
        let entry = entity.map_or(given.as_str(), |entity| country.ignore_entry(entity));
        let added = ignore_command.ignore.then(|| entry.to_owned());
        self.ignore_list = others;
        self.ignore_list.extend(added);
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

    pub fn ignore_list(&self) -> &[String] {
        &self.ignore_list
    }

    /// Ranking::retryPauses, in the order in which they began.
    pub fn retry_pauses(&self) -> Vec<RetryPause> {
        self.ended_qsos.iter().filter_map(EndedQSO::pause).collect()
    }

    pub fn own_continent(&self) -> Option<Continent> {
        self.own_continent
    }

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
            my_call: self.my_call(),
            my_grid: settings.grid_locator(),
            band: station.band(),
            mode: station.operating_mode(),
            selection: self.selection(),
            ignore: self.ignore_list.clone(),
            activity: station.activity_in_force(),
            waiting_callers: station.waiting_callers(),
            station_logged_last: station.station_logged_last(),
            ended_qsos: self.ended_qsos.clone(),
            wanted: settings.wanted_list(),
            heard_by: band_picture.heard_by(),
            psk_spots_in_use: band_picture.psk_spots_in_use(),
            cq_words: settings.cq_words(),
            contest_words: settings
                .contests()
                .into_iter()
                .flat_map(|contest| contest.cq_words)
                .collect(),
            own_continent: self.own_continent,
            most_wanted: settings.most_wanted_list_in_use(),
            miles: settings.display_settings().distance_in_miles,
        }
    }

    /// The contest selected for the shack while there is one, else the station's operating
    /// strategy with its keys as the settings hold them.
    fn selection(&self) -> Selection {
        let settings = &self.seams.settings;
        if let Some(contest) = settings.selected_contest() {
            return Selection::Contest {
                contest,
                selected_at: settings.contest_selected_at(),
            };
        }
        let strategy = self.seams.station.selected_strategy();
        let held = settings
            .operating_strategies()
            .into_iter()
            .find(|s| s.name == strategy.name);
        Selection::Strategy(held.unwrap_or(strategy))
    }

    fn current_sets_basis(&self) -> SetsBasis {
        match self.selection() {
            Selection::Strategy(s) => SetsBasis {
                window: s.ranking_keys.worked_since,
                contest: None,
                selected_at: None,
            },
            Selection::Contest {
                contest,
                selected_at,
            } => SetsBasis {
                window: None,
                contest: Some(contest.id),
                selected_at,
            },
        }
    }

    /// ownContinent ('CL-039-33').
    fn update_own_continent(&mut self) {
        let settings = &self.seams.settings;
        self.sets.renew_country(&settings.country_file_in_use());
        let index = self.sets.country();
        self.own_continent = settings
            .shack_continent()
            .or_else(|| index.entity_of(&settings.callsign()).map(|e| e.continent))
            .or_else(|| {
                locator_centre(&settings.grid_locator())
                    .and_then(|point| index.nearest(point))
                    .map(|e| e.continent)
            });
    }

    /// The contest of the shack or the station's strategy changed; the worked sets change with
    /// it only when they rest on something else from now on.
    fn selection_changed(&mut self) {
        if self.current_sets_basis() != self.sets_basis {
            self.sets_changed();
        } else {
            self.highlights_changed();
        }
    }

    // WSJT-X DisplayText looks up the log and colours the line when it prints it.
    // Another station can log a QSO in our shared log during this period. Refresh the
    // rows as well as the order so a worked station does not still look new.
    fn sets_changed(&mut self) {
        self.sets_basis = self.current_sets_basis();
        self.highlights = self.selection().highlights().to_vec();
        if let Some((list, _)) = self.rank_latest_period() {
            self.give_ranked_list(list);
        }
        // Every kept message is given again here, so none for its grey or its highlight alone.
        self.give_facts_again();
    }

    /// What gives the highlights changed, and no worked set with it: where the selection's are
    /// others now, the latest RankedList and the RankedMessages of the kept messages are given
    /// again with their highlight anew and otherwise as last evaluated ('CL-055-02').
    fn highlights_changed(&mut self) {
        let inputs = self.inputs();
        if inputs.selection.highlights() == self.highlights {
            return;
        }
        self.highlights = inputs.selection.highlights().to_vec();
        self.give_list_with_highlights_anew(&inputs);
        for at in 0..self.kept.len() {
            let mut latest = std::mem::take(&mut self.kept[at].latest);
            renew_highlights(&inputs, &mut latest);
            self.give_by_themselves(&latest);
            self.kept[at].latest = latest;
        }
    }

    /// The latest RankedList with its highlights anew, on rankingPort alone; none once its messages
    /// are dropped ('CL-055-02').
    fn give_list_with_highlights_anew(&mut self, inputs: &Inputs) {
        if !matches!(self.latest_period, Some((_, drops)) if drops == self.drops) {
            return;
        }
        let Some(mut list) = self.latest_list.take() else {
            return;
        };
        renew_highlights(inputs, &mut list.ranked_messages);
        self.latest_list = Some(list.clone());
        self.seams.band_activity.ranked_list(list);
    }

    /// The kept decoded messages of the latest PeriodDecoded's span, of its source and
    /// receive readiness.
    fn span(&self) -> impl Iterator<Item = &Kept> {
        let period = self.latest_period;
        self.kept
            .iter()
            .filter(move |k| in_span(period, k.drops, k.message.message_number))
    }

    /// The latest PeriodDecoded evaluated: its RankedList, and the RankedMessages whose grey, the
    /// why of it or the highlight is another than given last by themselves. None before the first
    /// PeriodDecoded. The callers of earlier periods stand in the list too ('CL-039-40').
    fn rank_latest_period(&mut self) -> Option<(RankedList, Vec<RankedMessage>)> {
        let (period, _) = self.latest_period?;
        let inputs = self.inputs();
        self.renew_sets(&inputs, period.period_start_ms);
        let messages: Vec<&DecodedMessage> = self.span().map(|k| &k.message).collect();
        let of_earlier_periods = inputs
            .waiting_callers
            .iter()
            .map(|caller| &caller.received_message)
            .filter(|waits| {
                !messages
                    .iter()
                    .any(|message| is_same_message(waits, message))
            });
        let listed: Vec<&DecodedMessage> =
            messages.iter().copied().chain(of_earlier_periods).collect();
        let evaluated = self.evaluation(&inputs).evaluate(&listed, &messages);
        let shown_otherwise = self.keep_latest(&evaluated.entries, &inputs.my_call);
        let list = RankedList {
            period_decoded: period,
            ranked_messages: evaluated.entries.into_iter().map(|e| e.message).collect(),
            off_band: evaluated.off_band,
            tally: evaluated.tally,
        };
        Some((list, shown_otherwise))
    }

    /// The latest PeriodDecoded evaluated and given: the RankedMessages it shows otherwise by
    /// themselves, then its RankedList.
    fn give_latest_period(&mut self) {
        if let Some((list, shown_otherwise)) = self.rank_latest_period() {
            self.give_by_themselves(&shown_otherwise);
            self.give_ranked_list(list);
        }
    }

    fn evaluation<'a>(&'a self, inputs: &'a Inputs) -> Evaluation<'a> {
        Evaluation::new(
            inputs,
            &self.sets,
            self.seams.station.as_ref(),
            &self.last_grid_squares,
        )
    }

    /// A RankedList on rankedListPort and rankingPort.
    fn give_ranked_list(&mut self, list: RankedList) {
        self.latest_list = Some(list.clone());
        self.seams.auto.ranked_list(list.clone());
        self.seams.band_activity.ranked_list(list);
    }

    /// The kept messages of an evaluation have it as their latest. Gives those of their
    /// RankedMessages whose grey, its why or the highlight is another than by the evaluation before.
    fn keep_latest(&mut self, entries: &[Entry], my_call: &str) -> Vec<RankedMessage> {
        // Each source numbers its messages from 0, and a list has callers of earlier ones.
        let key = |message: &DecodedMessage| (message.period_start_ms, message.message_number);
        let mut of_message: HashMap<(i64, u32), Vec<Entry>> = HashMap::new();
        for entry in entries {
            let of_entry = of_message.entry(key(&entry.message.decoded_message));
            of_entry.or_default().push(entry.clone());
        }
        let period = self.latest_period;
        let mut shown_otherwise = Vec::new();
        for kept in &mut self.kept {
            if !in_span(period, kept.drops, kept.message.message_number) {
                continue;
            }
            if let Some(entries) = of_message.remove(&key(&kept.message)) {
                let first = first_of_two(&views(&kept.message), my_call);
                let latest = first_before_second(entries, first);
                let before = std::mem::replace(&mut kept.latest, latest);
                // Two classes may share a colour, and the row tells the class.
                let is_as_before = |ranked: &&RankedMessage| {
                    before.iter().any(|b| {
                        b.dxpedition_addressee == ranked.dxpedition_addressee
                            && (b.grey, why_given(b)) == (ranked.grey, why_given(ranked))
                            && b.highlight == ranked.highlight
                            && b.highlight_class == ranked.highlight_class
                    })
                };
                shown_otherwise.extend(kept.latest.iter().filter(|r| !is_as_before(r)).cloned());
            }
        }
        shown_otherwise
    }

    /// The RankedMessages of every kept message, those of the latest PeriodDecoded and those given
    /// since it, evaluated and given again. `highlights` stays as it is: a change of them not
    /// reported yet still owes its RankedList.
    fn give_facts_again(&mut self) {
        let inputs = self.inputs();
        for at in 0..self.kept.len() {
            let message = self.kept[at].message.clone();
            let entries = self.evaluate_alone(&inputs, &message);
            let first = first_of_two(&views(&message), &inputs.my_call);
            let latest = first_before_second(entries, first);
            self.give_by_themselves(&latest);
            self.kept[at].latest = latest;
        }
    }

    /// One message judged as in a list of its period, as far as ranking has the period.
    fn evaluate_alone(&mut self, inputs: &Inputs, message: &DecodedMessage) -> Vec<Entry> {
        self.renew_sets(inputs, message.period_start_ms);
        let period: Vec<&DecodedMessage> = self
            .kept
            .iter()
            .map(|k| &k.message)
            .filter(|kept| kept.period_start_ms == message.period_start_ms)
            .chain([message])
            .collect();
        self.evaluation(inputs)
            .evaluate(&[message], &period)
            .entries
    }

    /// RankedMessages on rankingPort and rxFrequencyRankingPort, without what only a RankedList says
    /// ('CL-055-02').
    fn give_by_themselves(&mut self, ranked_messages: &[RankedMessage]) {
        for ranked in ranked_messages {
            let given = RankedMessage {
                rank: None,
                result_kind: None,
                contest_result: None,
                why: why_given(ranked).cloned(),
                ..ranked.clone()
            };
            self.seams.band_activity.ranked_message(given.clone());
            self.seams.rx_frequency.ranked_message(given);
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
        let selection = &inputs.selection;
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
            if in_qso || entry.is_ignored {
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

/// Each highlight and its class anew by the selection's highlights now, the rest as last evaluated,
/// so that the colour and the grey of a row agree.
fn renew_highlights(inputs: &Inputs, ranked_messages: &mut [RankedMessage]) {
    for ranked in ranked_messages {
        ranked.set_highlight(highlight(inputs, ranked));
    }
}

/// The why of a RankedMessage given by itself: that of its grey.
fn why_given(ranked: &RankedMessage) -> Option<&String> {
    ranked.why.as_ref().filter(|_| ranked.grey)
}

/// The RankedMessages of one decoded message in the order in which they are given by themselves.
fn first_before_second(
    entries: Vec<Entry>,
    first: Option<DXpeditionAddressee>,
) -> Vec<RankedMessage> {
    let mut ranked_messages: Vec<RankedMessage> = entries.into_iter().map(|e| e.message).collect();
    ranked_messages.sort_by_key(|rm| rm.dxpedition_addressee != first);
    ranked_messages
}

/// Whether a kept message, kept after `drops` drops and numbered `number`, is of the span of
/// the latest PeriodDecoded: of the same source and receive readiness, and numbered inside it.
fn in_span(latest_period: Option<(PeriodDecoded, u64)>, drops: u64, number: u32) -> bool {
    latest_period.is_some_and(|(p, period_drops)| {
        period_drops == drops && (p.first_number..p.next_number).contains(&number)
    })
}

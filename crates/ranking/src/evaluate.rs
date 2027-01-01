//! One evaluation: the decoded messages of a span, or one message alone, ranked under the
//! station's operating strategy ('CL-097-02', 'CL-097-03') or the shack's contest
//! ('CL-063-04'), with the facts of each ('CL-055-02').

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::band_picture::{DecodedMessage, PayloadFields};
use crate::callsign::{
    entry_matches, is_exact, named_entry, passes_guard, prefix_key, views, EndedQSO, Signoff, View,
};
use crate::contest::{Count, ModeClass};
use crate::country::{position, US_STATE_ENTITIES};
use crate::geo::{
    azimuth_deg, distance_km, locator_centre, square_centre, whole_km, whole_miles, whole_steps,
};
use crate::qso::{Activity, WaitingCaller};
use crate::seams::StationSeam;
use crate::sets::Sets;
use crate::settings::{
    AutoKeys, Contest, Continent, DXCCEntity, DXCCEntityEntry, DXCCEntityEntryKind, HighlightClass,
    HighlightEntry, MostWantedList, OperatingMode, OperatingStrategy, QSOValueCriterion,
    RankingKeys, RegionKind, WantedEntry, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
};
use crate::shack_log::StationLoggedLast;
use crate::types::{
    ContestRankingResult, ContestTally, DXpeditionAddressee, DisplayedDXCCEntity, GridDistance,
    NotWorkedBeforeFlag, QSOValueOrder, RankedMessage, RankingResultKind, WhyText,
    WorkedBeforeResult, WorkedBeforeThingNames,
};
use crate::worked::{Key, WorkedSet};

/// The CQ word of the ARRL RTTY Roundup, which stands at no contest of the settings.
const RTTY_ROUNDUP_WORD: &str = "RU";

/// The selection ranking evaluates by, with the keys as the settings hold them.
#[derive(Debug, Clone)]
pub(crate) enum Selection {
    Strategy(OperatingStrategy),
    Contest {
        contest: Contest,
        selected_at: Option<String>,
    },
}

impl Selection {
    pub(crate) fn ranking_keys(&self) -> &RankingKeys {
        match self {
            Selection::Strategy(s) => &s.ranking_keys,
            Selection::Contest { contest, .. } => &contest.ranking_keys,
        }
    }

    pub(crate) fn auto_keys(&self) -> &AutoKeys {
        match self {
            Selection::Strategy(s) => &s.auto_keys,
            Selection::Contest { contest, .. } => &contest.auto_keys,
        }
    }

    // WSJT-X uses one decode highlighting list. Keeping the colours with the selection
    // lets the operator change contest priorities without disturbing ordinary operation.
    pub(crate) fn highlights(&self) -> &[HighlightEntry] {
        match self {
            Selection::Strategy(s) => &s.highlights,
            Selection::Contest { contest, .. } => &contest.highlights,
        }
    }
}

/// What ranking reads for an evaluation, beside the CountryFile and the shack log's records.
#[derive(Debug, Clone)]
pub(crate) struct Inputs {
    pub my_call: String,
    pub my_grid: String,
    pub band: Option<String>,
    pub mode: OperatingMode,
    pub selection: Selection,
    pub ignore: Vec<String>,
    pub activity: Activity,
    pub waiting_callers: Vec<WaitingCaller>,
    pub station_logged_last: Option<StationLoggedLast>,
    pub ended_qsos: Vec<EndedQSO>,
    pub wanted: Vec<WantedEntry>,
    pub heard_by: Vec<String>,
    pub psk_spots_in_use: bool,
    pub cq_words: Vec<String>,
    /// The CQ words of every contest of the settings.
    pub contest_words: Vec<String>,
    pub own_continent: Option<Continent>,
    pub most_wanted: Option<MostWantedList>,
    pub miles: bool,
}

/// One RankedMessage of an evaluation, with what an OperatorAlert needs of it.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub message: RankedMessage,
    /// The other station's callsign.
    pub other: Option<String>,
    /// Its message rings where it is newly decoded ('CL-042-04').
    pub calls_station: bool,
    /// The other station is on the ignoreList ('CL-042-09').
    pub is_ignored: bool,
    pub dxcc_name: Option<String>,
}

/// The result of an evaluation.
#[derive(Debug, Clone)]
pub(crate) struct Evaluated {
    pub entries: Vec<Entry>,
    pub off_band: bool,
    pub tally: Option<ContestTally>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Caller,
    Wanted,
    Candidate,
}

/// How the tests of a selection left a RankedMessage.
#[derive(Debug, Clone, Default)]
struct Outcome {
    group: Option<Group>,
    why: Option<String>,
    contest: Option<ContestRankingResult>,
}

impl Outcome {
    fn unranked(why: impl Into<String>) -> Self {
        Self {
            why: Some(why.into()),
            ..Self::default()
        }
    }

    fn ranked(group: Group, why: impl Into<String>) -> Self {
        Self {
            group: Some(group),
            why: Some(why.into()),
            ..Self::default()
        }
    }

    fn with_contest(mut self, contest: Option<ContestRankingResult>) -> Self {
        self.contest = contest;
        self
    }
}

/// What ranking knows of the other station of a view.
struct Station<'v> {
    call: &'v str,
    entity: Option<DXCCEntity>,
    /// He waits for an answer with this decoded message ('CL-039-40').
    waits: bool,
    is_logged_last: bool,
    /// Why he is ignored ('CL-042-09'); none where he is not.
    ignored_why: Option<String>,
    /// The why of his rank withheld after a QSO ('CL-097-15').
    withheld_why: Option<&'static str>,
}

/// One RankedMessage on its way to the list, with the keys of its order.
struct Item {
    entry: Entry,
    group: Option<Group>,
    /// The decoded message names an other station.
    names_station: bool,
    criteria: Vec<i64>,
    number: u32,
    second_of_two: bool,
    most_wanted: Option<u32>,
}

/// An evaluation at one moment, with what it read then.
pub(crate) struct Evaluation<'a> {
    inputs: &'a Inputs,
    sets: &'a Sets,
    band: Option<String>,
    shack_centre: Option<crate::geo::Point>,
    /// The shack's own country, by its callsign alone: the DXCCEntity nearest to its grid locator can
    /// be a neighbour's.
    own_entity: Option<DXCCEntity>,
    /// The worked set of what counts for the selection.
    selection_set: &'a WorkedSet,
    /// The worked set of every record of the shack log.
    all_set: &'a WorkedSet,
    /// The count of the selected contest; absent without one.
    count: Option<&'a Count>,
    station: &'a dyn StationSeam,
    /// The grid square each callsign gave last. For RankedMessage::gridSquare alone: nothing here
    /// ranks or judges by it ('CL-055-02').
    last_grid_squares: &'a HashMap<String, String>,
}

impl<'a> Evaluation<'a> {
    /// An evaluation with the sets as renewed for these inputs.
    pub(crate) fn new(
        inputs: &'a Inputs,
        sets: &'a Sets,
        station: &'a dyn StationSeam,
        last_grid_squares: &'a HashMap<String, String>,
    ) -> Self {
        let band = inputs
            .band
            .as_deref()
            .map(|b| b.trim().to_ascii_lowercase())
            .filter(|b| !b.is_empty());
        Self {
            inputs,
            band,
            shack_centre: locator_centre(&inputs.my_grid),
            own_entity: sets.country().entity_of(&inputs.my_call),
            sets,
            selection_set: sets.of_selection(),
            all_set: sets.all(),
            count: sets.count(),
            station,
            last_grid_squares,
        }
    }

    /// Ranks the decoded messages and orders their RankedMessages. `period` are the messages of
    /// their period, of which one can tell the US state of another's sender.
    pub(crate) fn evaluate(
        &self,
        messages: &[&DecodedMessage],
        period: &[&DecodedMessage],
    ) -> Evaluated {
        let mut items = Vec::new();
        for message in messages {
            let message_views = views(message);
            let first = first_of_two(&message_views, &self.inputs.my_call);
            for view in &message_views {
                items.push(self.item(message, view, period, first));
            }
        }
        // WSJT-X can answer the first eligible reply in "CQ: First". Sort the whole
        // period once so Auto and the operator use the same strategy even when the
        // station the operator prefers is decoded late.
        items.sort_by(compare);
        let order = &self.inputs.selection.ranking_keys().order;
        let is_by_most_wanted = order.contains(&QSOValueCriterion::MostWanted);
        let mut rank = 0u32;
        let entries = items
            .into_iter()
            .map(|mut item| {
                if let Some(group) = item.group {
                    item.entry.message.rank = Some(rank);
                    rank += 1;
                    item.entry.message.result_kind = Some(match group {
                        Group::Wanted => RankingResultKind::Wanted,
                        Group::Caller => RankingResultKind::CallsOwnCallsign,
                        Group::Candidate => RankingResultKind::Candidate,
                    });
                    if let (true, Some(mw)) = (is_by_most_wanted, item.most_wanted) {
                        let why = item.entry.message.why.get_or_insert_with(String::new);
                        why.push_str(&format!("{}{mw}", WhyText::MOST_WANTED_MARK));
                    }
                }
                let entry = highlight(self.inputs, &item.entry.message);
                item.entry.message.set_highlight(entry);
                item.entry
            })
            .collect();
        Evaluated {
            entries,
            off_band: self.off_band(),
            tally: self.count.map(|c| c.tally),
        }
    }

    fn off_band(&self) -> bool {
        match &self.inputs.selection {
            Selection::Strategy(_) => false,
            Selection::Contest { contest, .. } => !self.on_contest_bands(contest),
        }
    }

    fn on_contest_bands(&self, contest: &Contest) -> bool {
        self.band.as_deref().is_some_and(|band| {
            let mut bands = contest.bands.iter();
            bands.any(|b| b.trim().eq_ignore_ascii_case(band))
        })
    }

    fn item(
        &self,
        message: &DecodedMessage,
        view: &View,
        period: &[&DecodedMessage],
        first: Option<DXpeditionAddressee>,
    ) -> Item {
        let station = view.other.as_deref().map(|call| {
            let entity = self.sets.country().entity_of(call);
            Station {
                call,
                waits: self.waits(view, call, message),
                is_logged_last: self.is_logged_last(view, call),
                ignored_why: self.ignored_why(call, entity.as_ref()),
                withheld_why: self.withheld_why(call, message.period_start_ms, period),
                entity,
            }
        });
        let outcome = match (&station, &self.inputs.selection, self.count) {
            (None, _, _) => Outcome::unranked(WhyText::NO_OTHER_STATION),
            (Some(st), Selection::Strategy(s), _) => {
                self.strategy(&s.ranking_keys, view, st, message, period)
            }
            (Some(st), Selection::Contest { contest, .. }, Some(count)) => {
                let result = self.contest_result(count, view, st.call);
                self.contest(contest, result, view, st, period)
            }
            // The sets renewed for these inputs hold the count of their contest.
            (Some(_), Selection::Contest { .. }, None) => Outcome::default(),
        };
        let entity = station.as_ref().and_then(|s| s.entity.as_ref());
        let distance = self.distance_km(view, entity);
        let mut rm = RankedMessage {
            decoded_message: message.clone(),
            dxpedition_addressee: view.addressee,
            rank: None,
            result_kind: None,
            // WSJT-X shows every CQ alike. Here one that Auto passes over is grey, whatever the reason.
            grey: view.cq && outcome.group.is_none(),
            why: outcome.why,
            contest_result: outcome.contest,
            dxcc_entity: None,
            grid_distance: None,
            grid_square: self.grid_square(view),
            flags: Vec::new(),
            callsign_standing: None,
            highlight: None,
            highlight_class: None,
        };
        self.add_facts(&mut rm, view, station.as_ref());
        // A message that names no other station is ordered by its own key, not by criteria.
        let mut criteria = match (&self.inputs.selection, &station) {
            (Selection::Contest { contest, .. }, Some(_))
                if contest.ranking_keys.order.is_empty() =>
            {
                // WSJT-X's "CQ: First" gives the first reply priority. A later reply
                // can increase the score more, so compare new multipliers and points
                // before signal strength and decoding order.
                let (new_multiplier, points) = rm
                    .contest_result
                    .map_or((false, 0), |r| (r.new_multiplier, r.points.unwrap_or(0)));
                vec![
                    i64::from(!new_multiplier),
                    -i64::from(points),
                    -i64::from(message.snr_db),
                ]
            }
            (selection, Some(st)) => {
                let order = &selection.ranking_keys().order;
                self.criteria(order, message, view, st, period, distance)
            }
            (_, None) => Vec::new(),
        };
        if let (Some(Group::Caller), Some(st)) = (outcome.group, &station) {
            // A wanted caller stays among the callers, before the others.
            criteria.insert(0, i64::from(self.wanted_entry(st.call).is_none()));
        }
        Item {
            most_wanted: entity.and_then(|e| self.most_wanted_rank(e)),
            entry: Entry {
                message: rm,
                other: view.other.clone(),
                calls_station: self.calls(view),
                is_ignored: station.as_ref().is_some_and(|s| s.ignored_why.is_some()),
                dxcc_name: entity.map(|e| e.name.clone()),
            },
            group: outcome.group,
            names_station: station.is_some(),
            criteria,
            number: message.message_number,
            second_of_two: view.addressee.is_some() && view.addressee != first,
        }
    }

    /// Where the other station is: by its message, else by what it sent last.
    fn grid_square(&self, view: &View) -> Option<String> {
        view.grid
            .as_ref()
            .or_else(|| self.last_grid_squares.get(view.other.as_deref()?))
            .cloned()
    }

    /// Whether a message calls the station: it is to the shack and needs an answer ('CL-010-02'),
    /// under the Hound any but RR73 and 73 ('CL-024-04').
    fn calls(&self, view: &View) -> bool {
        let is_answered = match view.signoff {
            Some(Signoff::SeventyThree) => true,
            Some(Signoff::Rr73) => {
                self.inputs.activity == Activity::Hound || view.addressee.is_some()
            }
            Some(Signoff::Rrr) | None => false,
        };
        view.to(&self.inputs.my_call) && !is_answered
    }

    /// Whether the station waits for an answer with this message ('CL-039-40'); under the Hound
    /// everyone does who calls.
    fn waits(&self, view: &View, call: &str, message: &DecodedMessage) -> bool {
        if self.inputs.activity == Activity::Hound {
            return self.calls(view);
        }
        self.inputs.waiting_callers.iter().any(|caller| {
            caller.callsign == call && is_same_message(&caller.received_message, message)
        })
    }

    /// The other station is the LoggedLast station, for the grid locator in its message
    /// ('CL-010-51').
    fn is_logged_last(&self, view: &View, call: &str) -> bool {
        self.inputs
            .station_logged_last
            .as_ref()
            .is_some_and(|last| {
                let grids = last.grid_locator.as_deref().zip(view.grid.as_deref());
                last.callsign.trim().eq_ignore_ascii_case(call)
                    && self
                        .band
                        .as_deref()
                        .is_some_and(|band| band.eq_ignore_ascii_case(last.band.trim()))
                    && last.operating_mode == self.inputs.mode
                    && grids.is_none_or(|(logged, his)| logged.eq_ignore_ascii_case(his))
            })
    }

    fn ended_with<'e>(&'e self, call: &'e str) -> impl Iterator<Item = &'e EndedQSO> {
        self.inputs
            .ended_qsos
            .iter()
            .filter(move |ended| ended.other_callsign == call)
    }

    /// The QSO was on the station's band and in its OperatingMode.
    fn is_here(&self, ended: &EndedQSO) -> bool {
        ended.band == self.inputs.band && ended.operating_mode == self.inputs.mode
    }

    /// Why the rank of a station is withheld in a period after a QSO with him ('CL-097-15').
    /// `period`: the messages of that period.
    fn withheld_why(
        &self,
        call: &str,
        period_start_ms: i64,
        period: &[&DecodedMessage],
    ) -> Option<&'static str> {
        self.ended_with(call)
            .filter(|ended| self.is_here(ended))
            .find(|ended| !ended.is_over(period_start_ms, period, &self.inputs.my_call))
            .map(EndedQSO::why)
    }

    /// The other station cannot be called, by its callsign or by the DXpedition message
    /// ('CL-097-02').
    fn cannot_be_called(&self, view: &View, call: &str) -> bool {
        self.inputs.activity != Activity::Hound
            && (view.addressee.is_some() || !self.station.callsign_callable(call))
    }

    /// The first applicable decision supplies the strategy's tip.
    fn strategy(
        &self,
        keys: &RankingKeys,
        view: &View,
        st: &Station<'_>,
        message: &DecodedMessage,
        period: &[&DecodedMessage],
    ) -> Outcome {
        let my_call = self.inputs.my_call.as_str();
        let call = st.call;
        if let Some(why) = &st.ignored_why {
            return Outcome::unranked(why);
        }
        if let Some(why) = self.not_for_us_why(view, st, keys, None) {
            return Outcome::unranked(why);
        }
        if call == my_call {
            return Outcome::unranked(WhyText::OWN_MESSAGE);
        }
        let wanted_why = self.wanted_why(view, st, !below_minimum(keys, message));
        let set = self.selection_set;
        let skipped = keys.skip_worked.unwrap_or(false)
            && (st.is_logged_last
                || (self.band.is_some()
                    && set.result(call, self.band.as_deref(), self.inputs.mode)
                        == WorkedBeforeResult::WorkedThisBandAndOperatingMode));
        if self.cannot_be_called(view, call) {
            return Outcome::unranked(WhyText::CANNOT_BE_CALLED);
        }
        if st.waits {
            return Outcome::ranked(Group::Caller, WhyText::CALLS_OWN_CALLSIGN_TEXT);
        }
        if st.is_logged_last {
            return Outcome::unranked(WhyText::WORKED);
        }
        if let Some(why) = st.withheld_why {
            return Outcome::unranked(why);
        }
        if let Some(why) = wanted_why {
            return Outcome::ranked(Group::Wanted, why);
        }
        if skipped {
            return Outcome::unranked(WhyText::WORKED);
        }
        if !passes_guard(call) {
            return Outcome::unranked(WhyText::CALLSIGN_GUARD);
        }
        let treat73 = keys.treat73_as_cq.unwrap_or(false);
        if !view.cq && !(treat73 && view.signoff_to_other(my_call, false)) {
            return Outcome::unranked(WhyText::NOT_CQ);
        }
        if !self.region_passes(keys, st) {
            return Outcome::unranked(WhyText::REGION_TEXT);
        }
        if below_minimum(keys, message) {
            return Outcome::unranked(WhyText::BELOW_MIN_SNR);
        }
        let scope = keys
            .worked_before_scope
            .unwrap_or(WorkedBeforeScope::ThisBand);
        let basis = keys
            .worked_before_basis
            .unwrap_or(WorkedBeforeBasis::NotWorked);
        let new_things: Vec<WorkedBeforeThing> = keys
            .worked_before_thing
            .iter()
            .copied()
            .filter(|t| self.not_worked_before(set, *t, view, st, scope, basis))
            .collect();
        if !keys.worked_before_thing.is_empty() && new_things.is_empty() {
            return Outcome::unranked(WhyText::NOT_NEW);
        }
        if let Some(why) = self.lists_why(keys, view, st, period) {
            return Outcome::unranked(why);
        }
        Outcome::ranked(
            Group::Candidate,
            candidate_why(&new_things, scope, self.band.as_deref(), self.inputs.mode),
        )
    }

    /// The why of the DXCCEntity, the US-state or the CQDirective list that fails.
    fn lists_why(
        &self,
        keys: &RankingKeys,
        view: &View,
        st: &Station<'_>,
        period: &[&DecodedMessage],
    ) -> Option<&'static str> {
        if Self::dxcc_list_fails(keys, st) {
            Some(WhyText::DXCC_ENTITY_LIST)
        } else if self.state_list_fails(keys, st, period) {
            Some(WhyText::STATE_LIST)
        } else if cq_directive_fails(keys, view) {
            Some(WhyText::CQ_DIRECTIVE)
        } else {
            None
        }
    }

    /// The first applicable decision supplies the contest tip and determines which facts survive.
    fn contest(
        &self,
        contest: &Contest,
        result: ContestRankingResult,
        view: &View,
        st: &Station<'_>,
        period: &[&DecodedMessage],
    ) -> Outcome {
        let keys = &contest.ranking_keys;
        let my_call = self.inputs.my_call.as_str();
        let call = st.call;
        if let Some(why) = &st.ignored_why {
            return Outcome::unranked(why);
        }
        if let Some(why) = self.not_for_us_why(view, st, keys, Some(contest)) {
            return Outcome::unranked(why);
        }
        if call == my_call {
            return Outcome::unranked(WhyText::OWN_MESSAGE);
        }
        // A contest has no minimum SNR.
        let wanted_why = self.wanted_why(view, st, true);
        let is_on_contest_bands = self.on_contest_bands(contest);
        // Who calls and cannot be called has that reason on every band, since the bands hinder nobody
        // who calls.
        if self.calls(view) && self.cannot_be_called(view, call) {
            return Outcome::unranked(WhyText::CANNOT_BE_CALLED);
        }
        if !st.waits {
            if self.band.is_none() {
                return Outcome::unranked(WhyText::UNKNOWN_BAND);
            }
            if !is_on_contest_bands {
                return Outcome::unranked(WhyText::BAND_NOT_IN_CONTEST);
            }
        }
        if self.cannot_be_called(view, call) {
            return Outcome::unranked(WhyText::CANNOT_BE_CALLED);
        }
        if st.waits {
            // Off the contest's bands a QSO with him counts nothing in it.
            return if is_on_contest_bands {
                Outcome::ranked(Group::Caller, worth_why(result, true)).with_contest(Some(result))
            } else {
                Outcome::ranked(Group::Caller, WhyText::CALLS_OWN_CALLSIGN_TEXT)
            };
        }
        if st.is_logged_last {
            return Outcome::unranked(WhyText::WORKED).with_contest(Some(result));
        }
        if let Some(why) = st.withheld_why {
            return Outcome::unranked(why).with_contest(Some(result));
        }
        if let Some(why) = wanted_why {
            return Outcome::ranked(Group::Wanted, why).with_contest(Some(result));
        }
        if result.duplicate_qso {
            return Outcome::unranked(WhyText::DUPLICATE_QSO_TEXT).with_contest(Some(result));
        }
        if !passes_guard(call) {
            return Outcome::unranked(WhyText::CALLSIGN_GUARD);
        }
        if !view.cq && !view.signoff_to_other(my_call, false) {
            return Outcome::unranked(WhyText::NOT_CQ);
        }
        if let Some(why) = self.lists_why(keys, view, st, period) {
            return Outcome::unranked(why).with_contest(Some(result));
        }
        Outcome::ranked(Group::Candidate, worth_why(result, false)).with_contest(Some(result))
    }

    /// What a QSO with the station would bring by the count, on the station's band, in
    /// the class of modes digital, from the grid locator in its message.
    fn contest_result(&self, count: &Count, view: &View, call: &str) -> ContestRankingResult {
        let band = self.band.as_deref().unwrap_or_default();
        let grid = view.grid.as_deref();
        if count.duplicate(call, band, ModeClass::Digital, grid) {
            return ContestRankingResult {
                duplicate_qso: true,
                new_multiplier: false,
                points: None,
            };
        }
        ContestRankingResult {
            duplicate_qso: false,
            new_multiplier: count.new_multiplier(grid, band),
            points: count.points(&self.inputs.my_grid, grid, band, ModeClass::Digital),
        }
    }

    /// The why of an ignored station ('CL-042-09'): his callsign, else the pattern or the DXCCEntity
    /// by which he is.
    fn ignored_why(&self, call: &str, entity: Option<&DXCCEntity>) -> Option<String> {
        let entries = || self.inputs.ignore.iter().map(String::as_str);
        let of_country = || {
            let entity = entity?;
            entries().find(|entry| self.sets.country().is_named_by(entity, entry))
        };
        let by = match named_entry(entries(), call) {
            Some(entry) if is_exact(entry) => {
                return Some(format!("{call}{}", WhyText::IGNORED_TEXT));
            }
            pattern => pattern.or_else(of_country)?,
        };
        let (ignored_by, close) = (WhyText::IGNORED_BY, WhyText::CLOSE);
        Some(format!("{call}{ignored_by}{by}{close}"))
    }

    /// The why of a CQ whose directive names somebody else ('CL-039-39'); none for one for the
    /// station. WSJT-X judges DX and the continents alone.
    fn not_for_us_why(
        &self,
        view: &View,
        st: &Station<'_>,
        keys: &RankingKeys,
        contest: Option<&Contest>,
    ) -> Option<String> {
        if !view.cq {
            return None;
        }
        let directive = view.cq_directive.as_deref()?;
        let listed = |words: &[String]| words.iter().any(|w| w.eq_ignore_ascii_case(directive));
        if listed(&self.inputs.cq_words)
            || listed(&keys.cq_directives.included)
            || contest.is_some_and(|c| listed(&c.cq_words))
        {
            return None;
        }
        let own = self.inputs.own_continent;
        let not_for = |us: Option<&str>| {
            let us = us.unwrap_or(WhyText::THIS_STATION);
            Some(format!(
                "{}{directive}{}{us}",
                WhyText::CQ_PREFIX,
                WhyText::NOT_FOR
            ))
        };
        let because = |why: &str| Some(format!("{}{directive}{why}", WhyText::CQ_PREFIX));
        // Before the countries: the CountryFile has DX, some continents and contest words as prefixes.
        if directive == "DX" {
            let other = st.entity.as_ref().map(|e| e.continent);
            let differ = own.is_some() && other.is_some() && own != other;
            return if differ {
                None
            } else {
                not_for(own.map(continent_code))
            };
        }
        if let Some(named) = continent_named(directive) {
            let is_own = own == Some(named);
            return if is_own {
                None
            } else {
                not_for(own.map(continent_code))
            };
        }
        if directive.len() == 3 && directive.bytes().all(|b| b.is_ascii_digit()) {
            return because(WhyText::LISTENS_ELSEWHERE);
        }
        if directive == RTTY_ROUNDUP_WORD || listed(&self.inputs.contest_words) {
            return because(WhyText::CONTEST_NOT_SELECTED);
        }
        let own = self.own_entity.as_ref();
        match self.sets.country().names_own_country(directive, own) {
            Some(false) => not_for(own.map(|e| e.shown_name.as_str())),
            Some(true) | None => None,
        }
    }

    /// The why of a wanted station that has its priority and whose decoded message can be called.
    /// The strategy and contest check the band. A message to the shack counts by the waiting of its
    /// station alone ('CL-039-40').
    fn wanted_why(&self, view: &View, st: &Station<'_>, snr_ok: bool) -> Option<String> {
        // A QSO with the LoggedLast station would give no entry.
        if st.is_logged_last || st.withheld_why.is_some() {
            return None;
        }
        let my_call = self.inputs.my_call.as_str();
        let call = st.call;
        let callable =
            passes_guard(call) && snr_ok && (view.cq || view.signoff_to_other(my_call, true));
        if !callable {
            return None;
        }
        let entry = self.wanted_entry(call)?;
        Some(format!("{}{entry}{}", WhyText::WANTED_TEXT, WhyText::CLOSE))
    }

    /// The entry of the wanted list that gives a callsign its priority: none that was added before a
    /// QSO with the callsign ended ('CL-042-04').
    fn wanted_entry(&self, call: &str) -> Option<&str> {
        let wanted = self.inputs.wanted.iter().filter(|entry| {
            entry_matches(&entry.pattern, call) && !self.sets.worked_since(call, entry.added_utc_ms)
        });
        named_entry(wanted.map(|e| e.pattern.as_str()), call)
    }

    fn region_passes(&self, keys: &RankingKeys, st: &Station<'_>) -> bool {
        let other = st.entity.as_ref().map(|e| e.continent);
        match keys.region.unwrap_or(RegionKind::All) {
            RegionKind::All => true,
            RegionKind::Dx => {
                let own = self.inputs.own_continent;
                own.is_some() && other.is_some() && own != other
            }
            RegionKind::Selected => other.is_some_and(|c| keys.region_continents.contains(&c)),
        }
    }

    /// Whether not WorkedBefore is true for a WorkedBeforeThing of a station ('CL-042-01').
    fn not_worked_before(
        &self,
        set: &WorkedSet,
        thing: WorkedBeforeThing,
        view: &View,
        st: &Station<'_>,
        scope: WorkedBeforeScope,
        basis: WorkedBeforeBasis,
    ) -> bool {
        key_of(set, thing, view, st).is_some_and(|key| {
            set.not_worked_before(key, scope, basis, self.band.as_deref(), self.inputs.mode)
        })
    }

    fn dxcc_list_fails(keys: &RankingKeys, st: &Station<'_>) -> bool {
        let list = &keys.dxcc_entities;
        let matches = |e: &DXCCEntityEntry| match e.kind {
            DXCCEntityEntryKind::Prefix => {
                st.call.starts_with(&e.value.trim().to_ascii_uppercase())
            }
            DXCCEntityEntryKind::DxccEntity => st
                .entity
                .as_ref()
                .is_some_and(|en| en.name.eq_ignore_ascii_case(e.value.trim())),
        };
        list.excluded.iter().any(matches)
            || (!list.included.is_empty() && !list.included.iter().any(matches))
    }

    fn state_list_fails(
        &self,
        keys: &RankingKeys,
        st: &Station<'_>,
        period: &[&DecodedMessage],
    ) -> bool {
        let filter = &keys.states;
        if filter.included.is_empty() && filter.excluded.is_empty() {
            return false;
        }
        let state = self.us_state(st, period);
        let listed = |list: &[String], s: &str| list.iter().any(|x| x.eq_ignore_ascii_case(s));
        state
            .as_deref()
            .is_some_and(|s| listed(&filter.excluded, s))
            || (!filter.included.is_empty()
                && state
                    .as_deref()
                    .is_none_or(|s| !listed(&filter.included, s)))
    }

    /// The latest state sent in the period takes precedence over the log.
    fn us_state(&self, st: &Station<'_>, period: &[&DecodedMessage]) -> Option<String> {
        let entity = st.entity.as_ref()?;
        if !US_STATE_ENTITIES.contains(&entity.name.as_str()) {
            return None;
        }
        let sent = period
            .iter()
            .filter(|m| matches!(m.fields, Some(PayloadFields::RttyRoundup(_))))
            .filter_map(|m| {
                let view = views(m).into_iter().next()?;
                (view.other.as_deref() == Some(st.call))
                    .then_some(())
                    .and(view.state.map(|s| (m.message_number, s)))
            })
            .max_by_key(|(number, _)| *number)
            .map(|(_, s)| s);
        sent.or_else(|| self.all_set.state(st.call).map(str::to_string))
    }

    /// The Most Wanted rank of a DXCCEntity ('CL-039-10').
    fn most_wanted_rank(&self, entity: &DXCCEntity) -> Option<u32> {
        let number = entity.dxcc_number?;
        self.inputs
            .most_wanted
            .as_ref()?
            .rows
            .iter()
            .find(|row| row.adif_number == number)
            .map(|row| row.most_wanted_rank)
    }

    /// The distance before rounding to the square of the grid locator
    /// in the message, else to the station's DXCCEntity.
    fn distance_km(&self, view: &View, entity: Option<&DXCCEntity>) -> Option<f64> {
        let shack = self.shack_centre?;
        let target = match view.grid.as_deref().and_then(square_centre) {
            Some(point) => point,
            None => position(entity?),
        };
        Some(distance_km(shack, target))
    }

    /// Whether a key of the other station is new for the order: ever, or `on_band` by 'FR-071'. An
    /// unknown key and an unknown band claim nothing new ('CL-042-01').
    fn is_new(&self, key: Option<Key>, on_band: bool) -> bool {
        let scope = match (on_band, &self.inputs.selection) {
            (false, _) => WorkedBeforeScope::Ever,
            (true, Selection::Strategy(_)) => WorkedBeforeScope::BandOperatingMode,
            (true, Selection::Contest { .. }) => WorkedBeforeScope::ThisBand,
        };
        // Worked and not confirmed is not new, whatever the selection's basis says.
        let basis = WorkedBeforeBasis::NotWorked;
        let (band, mode) = (self.band.as_deref(), self.inputs.mode);
        let set = self.selection_set;
        key.is_some_and(|key| set.not_worked_before(key, scope, basis, band, mode))
    }

    /// The order keys of 'CL-097-03' from RankingKeys::order, each lower first. `period`: the
    /// messages of the period, of which one can tell the US state of another's sender.
    fn criteria(
        &self,
        order: &[QSOValueCriterion],
        message: &DecodedMessage,
        view: &View,
        st: &Station<'_>,
        period: &[&DecodedMessage],
        distance: Option<f64>,
    ) -> Vec<i64> {
        use QSOValueCriterion as C;
        use WorkedBeforeThing as T;
        let not_new = |thing, on_band| {
            let key = key_of(self.selection_set, thing, view, st);
            i64::from(!self.is_new(key, on_band))
        };
        let field_not_new = |on_band| {
            let square = known_grid(self.selection_set, view, st);
            let key = square.map(|square| Key::GridField(square[..2].to_string()));
            i64::from(!self.is_new(key, on_band))
        };
        let state_not_new = |on_band| {
            let key = self.us_state(st, period).map(Key::USState);
            i64::from(!self.is_new(key, on_band))
        };
        let steps = |step_km| distance.map_or(i64::MAX, |d| -i64::from(whole_steps(d, step_km)));
        order
            .iter()
            .map(|criterion| match criterion {
                C::MostWanted => st
                    .entity
                    .as_ref()
                    .and_then(|e| self.most_wanted_rank(e))
                    .map_or(i64::MAX, i64::from),
                C::NotWorkedBeforeDXCCEntity => not_new(T::Dxcc, false),
                C::NotWorkedBeforeDXCCEntityBand => not_new(T::Dxcc, true),
                C::NotWorkedBeforeCallsign => not_new(T::CallsignKey, false),
                C::NotWorkedBeforeCallsignBand => not_new(T::CallsignKey, true),
                C::NotWorkedBeforeGrid => not_new(T::GridKey, false),
                C::NotWorkedBeforeGridBand => not_new(T::GridKey, true),
                C::NotWorkedBeforeGridField => field_not_new(false),
                C::NotWorkedBeforeGridFieldBand => field_not_new(true),
                C::NotWorkedBeforeCQZone => not_new(T::CqZone, false),
                C::NotWorkedBeforeCQZoneBand => not_new(T::CqZone, true),
                C::NotWorkedBeforeItuZone => not_new(T::ItuZone, false),
                C::NotWorkedBeforeItuZoneBand => not_new(T::ItuZone, true),
                C::NotWorkedBeforeContinent => not_new(T::Continent, false),
                C::NotWorkedBeforeContinentBand => not_new(T::Continent, true),
                C::NotWorkedBeforePrefix => not_new(T::Prefix, false),
                C::NotWorkedBeforePrefixBand => not_new(T::Prefix, true),
                C::NotWorkedBeforeUSState => state_not_new(false),
                C::NotWorkedBeforeUSStateBand => state_not_new(true),
                C::SnrBucket => {
                    if message.snr_db > QSOValueOrder::SNR_BUCKET_UPPER_DB {
                        0
                    } else if message.snr_db >= QSOValueOrder::SNR_BUCKET_LOWER_DB {
                        1
                    } else {
                        2
                    }
                }
                C::Snr => -i64::from(message.snr_db),
                C::Distance => distance.map_or(i64::MAX, |d| -i64::from(whole_km(d))),
                C::DistanceSteps3000Km => steps(3000.0),
                C::DistanceSteps500Km => steps(500.0),
                C::HearsUs => {
                    let heard = self.inputs.psk_spots_in_use
                        && self
                            .inputs
                            .heard_by
                            .iter()
                            .any(|h| h.trim().eq_ignore_ascii_case(st.call));
                    i64::from(self.inputs.psk_spots_in_use && !heard)
                }
                C::Cq => i64::from(!view.cq),
            })
            .collect()
    }

    /// The facts of 'CL-055-02' but the highlight.
    fn add_facts(&self, rm: &mut RankedMessage, view: &View, station: Option<&Station<'_>>) {
        let miles = self.inputs.miles;
        if let Some(entity) = station.and_then(|s| s.entity.as_ref()) {
            let km = self
                .shack_centre
                .map(|shack| distance_km(shack, position(entity)));
            rm.dxcc_entity = Some(DisplayedDXCCEntity {
                shown_name: entity.shown_name.clone(),
                ignore_entry: self.sets.country().ignore_entry(entity).to_owned(),
                continent: entity.continent,
                cq_zone: entity.cq_zone,
                itu_zone: entity.itu_zone,
                km: km.map(whole_km),
                miles: km.filter(|_| miles).map(whole_miles),
            });
        }
        if let (Some(shack), Some(target)) = (
            self.shack_centre,
            view.grid.as_deref().and_then(square_centre),
        ) {
            let km = distance_km(shack, target);
            rm.grid_distance = Some(GridDistance {
                km: whole_km(km),
                azimuth_deg: azimuth_deg(shack, target),
                miles: miles.then(|| whole_miles(km)),
            });
        }
        if let Some(st) = station {
            let set = self.all_set;
            use NotWorkedBeforeFlag as F;
            use WorkedBeforeThing as T;
            let pairs = [
                (
                    T::CallsignKey,
                    F::NotWorkedBeforeCallsign,
                    F::NotWorkedBeforeCallsignBand,
                ),
                (
                    T::GridKey,
                    F::NotWorkedBeforeGrid,
                    F::NotWorkedBeforeGridBand,
                ),
                (
                    T::Dxcc,
                    F::NotWorkedBeforeDXCCEntity,
                    F::NotWorkedBeforeDXCCEntityBand,
                ),
                (
                    T::Continent,
                    F::NotWorkedBeforeContinent,
                    F::NotWorkedBeforeContinentBand,
                ),
                (
                    T::CqZone,
                    F::NotWorkedBeforeCQZone,
                    F::NotWorkedBeforeCQZoneBand,
                ),
                (
                    T::ItuZone,
                    F::NotWorkedBeforeItuZone,
                    F::NotWorkedBeforeItuZoneBand,
                ),
            ];
            let basis = WorkedBeforeBasis::NotWorked;
            for (thing, ever, band) in pairs {
                if self.not_worked_before(set, thing, view, st, WorkedBeforeScope::Ever, basis) {
                    rm.flags.push(ever);
                }
                if self.not_worked_before(set, thing, view, st, WorkedBeforeScope::ThisBand, basis)
                {
                    rm.flags.push(band);
                }
            }
            if self.band.is_some() {
                rm.callsign_standing =
                    Some(set.result(st.call, self.band.as_deref(), self.inputs.mode));
            }
        }
    }
}

/// The key of a WorkedBeforeThing of a station; none while it is not known.
fn key_of(set: &WorkedSet, thing: WorkedBeforeThing, view: &View, st: &Station<'_>) -> Option<Key> {
    let entity = st.entity.as_ref();
    match thing {
        WorkedBeforeThing::Dxcc => entity.map(|e| Key::Dxcc(e.name.clone())),
        WorkedBeforeThing::CqZone => entity.map(|e| Key::CqZone(e.cq_zone)),
        WorkedBeforeThing::ItuZone => entity.map(|e| Key::ItuZone(e.itu_zone)),
        WorkedBeforeThing::Continent => entity.map(|e| Key::Continent(e.continent)),
        WorkedBeforeThing::CallsignKey => Some(Key::Callsign(st.call.to_string())),
        WorkedBeforeThing::GridKey => known_grid(set, view, st).map(Key::Grid),
        WorkedBeforeThing::Prefix => prefix_key(st.call).map(Key::Prefix),
    }
}

/// The grid square in the message of a station, by which a square or a field can be new; none while a
/// record of the set with its callsign lacks a grid locator ('CL-042-01').
fn known_grid(set: &WorkedSet, view: &View, st: &Station<'_>) -> Option<String> {
    (!set.has_gridless(st.call))
        .then(|| view.grid.clone())
        .flatten()
}

/// The entry that highlights a RankedMessage as it stands in a list, with its rank, its facts and
/// its contest result ('CL-055-07'): the selection's first that is on and applies.
pub(crate) fn highlight<'a>(inputs: &'a Inputs, rm: &RankedMessage) -> Option<&'a HighlightEntry> {
    let my_call = inputs.my_call.as_str();
    let message_views = views(&rm.decoded_message);
    // Both RankedMessages of a DXpedition message go to the shack when either does.
    let to_shack = message_views.iter().any(|v| v.to(my_call));
    let names_shack = message_views
        .iter()
        .any(|v| v.named.iter().any(|c| c == my_call));
    // WSJT-X colours every CQ. Here a colour means a station Auto may call, so that the operator sees
    // whom he can still work.
    let is_worth_a_call = !to_shack && rm.rank.is_some();
    let applies = |class: HighlightClass| match class {
        HighlightClass::ToOwnCallsign => to_shack,
        HighlightClass::NamesOwnCallsign => !to_shack && names_shack,
        HighlightClass::Cq => is_worth_a_call,
        // WSJT-X has no new multiplier colour. A contest station can add a multiplier
        // even in a country already worked, which the usual colours cannot show.
        HighlightClass::NewMultiplier => {
            is_worth_a_call && rm.contest_result.is_some_and(|r| r.new_multiplier)
        }
        _ => is_worth_a_call && flag_of(class).is_some_and(|flag| rm.flags.contains(&flag)),
    };
    inputs
        .selection
        .highlights()
        .iter()
        .find(|entry| entry.on && applies(entry.highlight_class))
}

/// The why of a station that calls the station and of a candidate under a contest ('CL-063-04').
fn worth_why(result: ContestRankingResult, calls: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if calls {
        parts.push(WhyText::CALLS_OWN_CALLSIGN_TEXT.to_string());
    }
    if result.new_multiplier {
        parts.push(WhyText::NEW_MULTIPLIER_TEXT.to_string());
    }
    if let Some(points) = result.points {
        parts.push(format!("{points}{}", WhyText::POINTS_TEXT));
    }
    if result.duplicate_qso {
        parts.push(WhyText::DUPLICATE_QSO_TEXT.to_string());
    }
    parts.join(WhyText::JOINER)
}

/// The NotWorkedBeforeFlag a HighlightClass stands for; none for a class of another kind.
fn flag_of(class: HighlightClass) -> Option<NotWorkedBeforeFlag> {
    use HighlightClass as H;
    use NotWorkedBeforeFlag as F;
    Some(match class {
        H::NotWorkedBeforeContinent => F::NotWorkedBeforeContinent,
        H::NotWorkedBeforeContinentBand => F::NotWorkedBeforeContinentBand,
        H::NotWorkedBeforeCQZone => F::NotWorkedBeforeCQZone,
        H::NotWorkedBeforeCQZoneBand => F::NotWorkedBeforeCQZoneBand,
        H::NotWorkedBeforeItuZone => F::NotWorkedBeforeItuZone,
        H::NotWorkedBeforeItuZoneBand => F::NotWorkedBeforeItuZoneBand,
        H::NotWorkedBeforeDXCCEntity => F::NotWorkedBeforeDXCCEntity,
        H::NotWorkedBeforeDXCCEntityBand => F::NotWorkedBeforeDXCCEntityBand,
        H::NotWorkedBeforeGrid => F::NotWorkedBeforeGrid,
        H::NotWorkedBeforeGridBand => F::NotWorkedBeforeGridBand,
        H::NotWorkedBeforeCallsign => F::NotWorkedBeforeCallsign,
        H::NotWorkedBeforeCallsignBand => F::NotWorkedBeforeCallsignBand,
        H::ToOwnCallsign | H::NamesOwnCallsign | H::Cq | H::NewMultiplier => return None,
    })
}

/// The first of the two RankedMessages of a DXpedition message: the one to the shack's
/// callsign, else the one to its first callsign ('CL-039-02').
pub(crate) fn first_of_two(views: &[View], my_call: &str) -> Option<DXpeditionAddressee> {
    views.first()?.addressee?;
    let to_shack = views
        .iter()
        .find(|v| v.to(my_call))
        .and_then(|v| v.addressee);
    Some(to_shack.unwrap_or(DXpeditionAddressee::FirstCallsign))
}

/// Whether two are the same decoded message. Each source numbers its messages from 0.
pub(crate) fn is_same_message(a: &DecodedMessage, b: &DecodedMessage) -> bool {
    (a.period_start_ms, a.message_number) == (b.period_start_ms, b.message_number)
        && a.content == b.content
}

/// The order of 'CL-097-03', 'CL-063-04' and 'CL-039-40': the groups, a message that names no
/// other station after every one that names one, the criteria (of a caller whether he is wanted
/// before those of the selection), then only the order of decoding (the messageNumber, and of a
/// DXpedition message the first of its two).
fn compare(a: &Item, b: &Item) -> Ordering {
    let group = |i: &Item| i.group.map_or(3, |g| g as u8);
    group(a)
        .cmp(&group(b))
        .then_with(|| b.names_station.cmp(&a.names_station))
        .then_with(|| a.criteria.cmp(&b.criteria))
        .then_with(|| a.number.cmp(&b.number))
        .then_with(|| a.second_of_two.cmp(&b.second_of_two))
}

/// The SNR is below the strategy's minimumSnrDb.
fn below_minimum(keys: &RankingKeys, message: &DecodedMessage) -> bool {
    keys.minimum_snr_db.is_some_and(|min| message.snr_db < min)
}

/// The CQDirective list fails.
fn cq_directive_fails(keys: &RankingKeys, view: &View) -> bool {
    let list = &keys.cq_directives;
    let directive = view.cq_directive.as_deref().filter(|_| view.cq);
    let listed = |words: &[String]| {
        directive.is_some_and(|d| words.iter().any(|w| w.eq_ignore_ascii_case(d)))
    };
    listed(&list.excluded) || (!list.included.is_empty() && !listed(&list.included))
}

/// A candidate's tip names each new thing once, in a stable order across strategies.
fn candidate_why(
    things: &[WorkedBeforeThing],
    scope: WorkedBeforeScope,
    band: Option<&str>,
    mode: OperatingMode,
) -> String {
    if things.is_empty() {
        return String::new();
    }
    let mut ordered = things.to_vec();
    ordered.sort_by_key(|t| thing_order(*t));
    ordered.dedup();
    let names: Vec<&str> = ordered.iter().map(|t| thing_name(*t)).collect();
    let mut why = format!(
        "{}{}",
        WhyText::NEW_TEXT,
        names.join(WhyText::THING_SEPARATOR)
    );
    match (scope, band) {
        (WorkedBeforeScope::ThisBand, Some(band)) => {
            why.push_str(&format!("{}{band}", WhyText::ON_TEXT));
        }
        (WorkedBeforeScope::BandOperatingMode, Some(band)) => {
            why.push_str(&format!(
                "{}{band} {}",
                WhyText::ON_TEXT,
                mode.properties().name()
            ));
        }
        _ => {}
    }
    why
}

/// The place of a WorkedBeforeThing in a candidate's tip.
fn thing_order(thing: WorkedBeforeThing) -> u8 {
    match thing {
        WorkedBeforeThing::Dxcc => 0,
        WorkedBeforeThing::CallsignKey => 1,
        WorkedBeforeThing::GridKey => 2,
        WorkedBeforeThing::CqZone => 3,
        WorkedBeforeThing::ItuZone => 4,
        WorkedBeforeThing::Continent => 5,
        WorkedBeforeThing::Prefix => 6,
    }
}

fn thing_name(thing: WorkedBeforeThing) -> &'static str {
    match thing {
        WorkedBeforeThing::Dxcc => WorkedBeforeThingNames::DXCC,
        WorkedBeforeThing::CallsignKey => WorkedBeforeThingNames::CALLSIGN_KEY,
        WorkedBeforeThing::GridKey => WorkedBeforeThingNames::GRID_KEY,
        WorkedBeforeThing::CqZone => WorkedBeforeThingNames::CQ_ZONE,
        WorkedBeforeThing::ItuZone => WorkedBeforeThingNames::ITU_ZONE,
        WorkedBeforeThing::Continent => WorkedBeforeThingNames::CONTINENT,
        WorkedBeforeThing::Prefix => WorkedBeforeThingNames::PREFIX,
    }
}

/// A continent as the CountryFile writes it.
pub(crate) fn continent_code(continent: Continent) -> &'static str {
    match continent {
        Continent::Af => "AF",
        Continent::An => "AN",
        Continent::As => "AS",
        Continent::Eu => "EU",
        Continent::Na => "NA",
        Continent::Oc => "OC",
        Continent::Sa => "SA",
    }
}

/// The continent the word of a CQ names: by its code, and Asia also by its name.
fn continent_named(word: &str) -> Option<Continent> {
    use Continent::{Af, An, As, Eu, Na, Oc, Sa};
    if word == "ASIA" {
        return Some(As);
    }
    [Af, An, As, Eu, Na, Oc, Sa]
        .into_iter()
        .find(|continent| continent_code(*continent) == word)
}

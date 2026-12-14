//! One evaluation: the decoded messages of a span, or one message alone, ranked under the
//! selected operating strategy ('CL-097-02', 'CL-097-03') or contest ('CL-063-04'), with
//! the facts of each ('CL-055-02').

use std::cmp::Ordering;

use crate::band_picture::{DecodedMessage, PayloadFields};
use crate::callsign::{
    entry_matches, is_exact, named_entry, passes_guard, prefix_key, views, View,
};
use crate::contest::{Count, ModeClass};
use crate::country::{position, CountryIndex};
use crate::geo::{azimuth_deg, distance_km, locator_centre, square_centre, whole_km, whole_miles};
use crate::settings::{
    Contest, Continent, CountryFile, DXCCEntity, DXCCEntityEntry, DXCCEntityEntryKind,
    MostWantedList, OperatingMode, OperatingStrategy, QSOValueCriterion, RankingKeys, RegionKind,
    WantedEntry, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
};
use crate::shack_log::ShackLogRecord;
use crate::types::{
    ContestRankingResult, ContestTally, DXpeditionAddressee, DisplayedDXCCEntity, GridDistance,
    Highlight, NotWorkedBeforeFlag, OperatingModeNames, QSOValueOrder, RankedMessage,
    RankingResultKind, WhyText, WorkedBeforeResult, WorkedBeforeThingNames,
};
use crate::worked::{record_start_ms, Key, WorkedSet};

/// The DXCCEntities whose stations have a US state ('CL-097-02'), as the CountryFile names
/// them.
const US_STATE_ENTITIES: [&str; 3] = ["United States", "Alaska", "Hawaii"];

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
    pub(crate) fn keys(&self) -> &RankingKeys {
        match self {
            Selection::Strategy(s) => &s.ranking_keys,
            Selection::Contest { contest, .. } => &contest.ranking_keys,
        }
    }
}

/// What ranking reads for an evaluation.
#[derive(Debug, Clone)]
pub(crate) struct Inputs {
    pub my_call: String,
    pub my_grid: String,
    pub country: CountryFile,
    pub band: Option<String>,
    pub mode: OperatingMode,
    pub selection: Option<Selection>,
    pub ignore: Vec<String>,
    pub wanted: Vec<WantedEntry>,
    /// The shack log's records; none while it is not ready.
    pub records: Option<Vec<ShackLogRecord>>,
    pub heard_by: Vec<String>,
    pub psk_spots_in_use: bool,
    pub cq_words: Vec<String>,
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
    pub calls_station: bool,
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
    Wanted,
    Caller,
    Candidate,
}

/// How the tests of a selection left a RankedMessage.
#[derive(Debug, Clone, Default)]
struct Outcome {
    group: Option<Group>,
    grey: bool,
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
}

/// One RankedMessage on its way to the list, with the keys of its order.
struct Item {
    entry: Entry,
    group: Option<Group>,
    /// The decoded message names an other station.
    names_station: bool,
    criteria: Vec<i64>,
    snr: i32,
    frequency_hz: f64,
    call: String,
    number: u32,
    second_of_two: bool,
    most_wanted: Option<u32>,
}

/// An evaluation at one moment, with what it read then.
pub(crate) struct Evaluation<'a> {
    inputs: &'a Inputs,
    country: CountryIndex<'a>,
    band: Option<String>,
    shack_centre: Option<crate::geo::Point>,
    /// The worked set of the window of the selected strategy.
    window_set: Option<WorkedSet>,
    /// The worked set of every record of the shack log.
    all_set: Option<WorkedSet>,
    count: Option<Count>,
}

impl<'a> Evaluation<'a> {
    /// An evaluation whose moment is the start of the period `period_start_ms`.
    pub(crate) fn new(inputs: &'a Inputs, period_start_ms: i64) -> Self {
        let country = CountryIndex::new(&inputs.country);
        let band = inputs
            .band
            .as_deref()
            .map(|b| b.trim().to_ascii_lowercase())
            .filter(|b| !b.is_empty());
        let (window_set, all_set, count) = match &inputs.records {
            None => (None, None, None),
            Some(records) => {
                let all = WorkedSet::new(records, &country, None, period_start_ms);
                let window = match &inputs.selection {
                    Some(Selection::Strategy(s)) => s
                        .ranking_keys
                        .worked_since
                        .as_ref()
                        .map(|w| WorkedSet::new(records, &country, Some(w), period_start_ms)),
                    _ => None,
                };
                let count = match &inputs.selection {
                    Some(Selection::Contest {
                        contest,
                        selected_at,
                    }) => Some(Count::new(
                        records,
                        contest,
                        selected_at.as_deref(),
                        &inputs.my_grid,
                    )),
                    _ => None,
                };
                (window, Some(all), count)
            }
        };
        Self {
            inputs,
            band,
            shack_centre: locator_centre(&inputs.my_grid),
            country,
            window_set,
            all_set,
            count,
        }
    }

    /// Ranks the decoded messages and orders their RankedMessages.
    pub(crate) fn evaluate(&self, messages: &[DecodedMessage]) -> Evaluated {
        let mut items = Vec::new();
        for message in messages {
            let message_views = views(message);
            let first = first_of_two(&message_views, &self.inputs.my_call);
            let calls_shack = message_views.iter().any(|v| v.to(&self.inputs.my_call));
            for view in &message_views {
                items.push(self.item(message, view, messages, first, calls_shack));
            }
        }
        items.sort_by(compare);
        let under_strategy_with_most_wanted = match &self.inputs.selection {
            Some(Selection::Strategy(s)) => s
                .ranking_keys
                .order
                .contains(&QSOValueCriterion::MostWanted),
            _ => false,
        };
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
                    if let (true, Some(mw)) = (under_strategy_with_most_wanted, item.most_wanted) {
                        let why = item.entry.message.why.get_or_insert_with(String::new);
                        why.push_str(&format!("{}{mw}", WhyText::MOST_WANTED_MARK));
                    }
                }
                item.entry
            })
            .collect();
        Evaluated {
            entries,
            off_band: self.off_band(),
            tally: match &self.inputs.selection {
                Some(Selection::Contest { .. }) => self.count.as_ref().map(|c| c.tally),
                _ => None,
            },
        }
    }

    /// RankedList::offBand.
    fn off_band(&self) -> bool {
        let Some(selection) = &self.inputs.selection else {
            return false;
        };
        let off_keys = self.off_bands(selection.keys());
        match selection {
            Selection::Strategy(_) => off_keys,
            Selection::Contest { contest, .. } => off_keys || !self.on_contest_bands(contest),
        }
    }

    /// The rankingKeys have bands and the station's band is unknown or none of them.
    fn off_bands(&self, keys: &RankingKeys) -> bool {
        match (&keys.bands, &self.band) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(bands), Some(band)) => !has_band(&bands.bands, band),
        }
    }

    fn on_contest_bands(&self, contest: &Contest) -> bool {
        self.band
            .as_deref()
            .is_some_and(|band| has_band(&contest.bands, band))
    }

    fn item(
        &self,
        message: &DecodedMessage,
        view: &View,
        messages: &[DecodedMessage],
        first: Option<DXpeditionAddressee>,
        calls_shack: bool,
    ) -> Item {
        let my_call = &self.inputs.my_call;
        let station = view.other.as_deref().map(|call| Station {
            call,
            entity: self.country.entity_of(call),
        });
        let outcome = match (&station, &self.inputs.selection) {
            (None, _) => Outcome::unranked(WhyText::NO_OTHER_STATION),
            (Some(_), None) => Outcome::default(),
            (Some(st), Some(Selection::Strategy(s))) => {
                self.strategy(&s.ranking_keys, view, st, message, messages)
            }
            (Some(st), Some(Selection::Contest { contest, .. })) => {
                self.contest(contest, view, st, messages)
            }
        };
        let entity = station.as_ref().and_then(|s| s.entity.as_ref());
        let distance = self.distance_km(view, entity);
        let mut rm = RankedMessage {
            decoded_message: message.clone(),
            dxpedition_addressee: view.addressee,
            rank: None,
            result_kind: None,
            grey: outcome.grey,
            why: outcome.why,
            contest_result: outcome.contest,
            dxcc_entity: None,
            grid_distance: None,
            flags: Vec::new(),
            callsign_standing: None,
            highlight: None,
            operator_alert: None,
        };
        self.add_facts(&mut rm, view, station.as_ref(), calls_shack);
        // A message that names no other station is ordered by its own key, not by criteria.
        let criteria = match (&self.inputs.selection, &station) {
            (_, None) => Vec::new(),
            (Some(Selection::Strategy(s)), Some(st)) => {
                self.criteria(&s.ranking_keys, message, view, st, distance)
            }
            (Some(Selection::Contest { .. }), Some(_)) => {
                let (new_multiplier, points) = rm
                    .contest_result
                    .map_or((false, 0), |r| (r.new_multiplier, r.points.unwrap_or(0)));
                vec![i64::from(!new_multiplier), -i64::from(points)]
            }
            _ => Vec::new(),
        };
        Item {
            most_wanted: entity.and_then(|e| self.most_wanted_rank(e)),
            entry: Entry {
                message: rm,
                other: view.other.clone(),
                calls_station: view.calls(my_call),
                dxcc_name: entity.map(|e| e.name.clone()),
            },
            group: outcome.group,
            names_station: station.is_some(),
            criteria,
            snr: message.snr_db,
            frequency_hz: message.frequency_hz,
            call: view.other.clone().unwrap_or_default(),
            number: message.message_number,
            second_of_two: view.addressee.is_some() && view.addressee != first,
        }
    }

    /// The tests of 'CL-097-02', in their order.
    fn strategy(
        &self,
        keys: &RankingKeys,
        view: &View,
        st: &Station<'_>,
        message: &DecodedMessage,
        messages: &[DecodedMessage],
    ) -> Outcome {
        let my_call = self.inputs.my_call.as_str();
        let call = st.call;
        if let Some(why) = self.ignored_why(call) {
            return Outcome::unranked(why);
        }
        if let Some(why) = self.grey_why(view, st, keys, None) {
            return Outcome {
                grey: true,
                ..Outcome::unranked(why)
            };
        }
        if call == my_call {
            return Outcome::unranked(WhyText::OWN_MESSAGE);
        }
        if let Some(bands) = &keys.bands {
            match &self.band {
                None => return Outcome::unranked(WhyText::UNKNOWN_BAND),
                Some(band) if !has_band(&bands.bands, band) => {
                    return Outcome::unranked(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
                }
                Some(_) => {}
            }
        }
        if let Some(why) = self.wanted_why(view, call) {
            return Outcome::ranked(Group::Wanted, why);
        }
        let calls = view.calls(my_call);
        let prefixed = |why: &str| {
            if calls {
                format!(
                    "{}{}{why}",
                    WhyText::CALLS_OWN_CALLSIGN_TEXT,
                    WhyText::JOINER
                )
            } else {
                why.to_string()
            }
        };
        let Some(all_set) = &self.all_set else {
            return Outcome::unranked(WhyText::LOG_UNREADABLE);
        };
        let set = self.window_set.as_ref().unwrap_or(all_set);
        if self.band.is_some()
            && set.result(call, self.band.as_deref(), self.inputs.mode)
                == WorkedBeforeResult::WorkedThisBandAndOperatingMode
        {
            return Outcome::unranked(prefixed(WhyText::WORKED));
        }
        if !calls {
            if !passes_guard(call) {
                return Outcome::unranked(WhyText::CALLSIGN_GUARD);
            }
            let treat73 = keys.treat73_as_cq.unwrap_or(false);
            if !view.cq && !(treat73 && view.signoff_to_other(my_call, false)) {
                return Outcome::unranked(WhyText::NOT_CQ);
            }
        }
        if !self.region_passes(keys, st) {
            return Outcome::unranked(prefixed(WhyText::REGION_TEXT));
        }
        if keys.minimum_snr_db.is_some_and(|min| message.snr_db < min) {
            return Outcome::unranked(prefixed(WhyText::BELOW_MIN_SNR));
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
            .filter(|t| self.not_worked_before(Some(set), *t, view, st, scope, basis))
            .collect();
        if !keys.worked_before_thing.is_empty() && new_things.is_empty() {
            return Outcome::unranked(prefixed(WhyText::NOT_NEW));
        }
        if self.dxcc_list_fails(keys, st) {
            return Outcome::unranked(prefixed(WhyText::DXCC_ENTITY_LIST));
        }
        if self.state_list_fails(keys, st, messages) {
            return Outcome::unranked(prefixed(WhyText::STATE_LIST));
        }
        if !calls && cq_directive_fails(keys, view) {
            return Outcome::unranked(WhyText::CQ_DIRECTIVE);
        }
        if calls {
            return if keys.calling_stations_first {
                Outcome::ranked(Group::Caller, WhyText::CALLS_OWN_CALLSIGN_TEXT)
            } else {
                Outcome::unranked(prefixed(WhyText::NOT_ANSWERED))
            };
        }
        Outcome::ranked(
            Group::Candidate,
            candidate_why(&new_things, scope, self.band.as_deref(), self.inputs.mode),
        )
    }

    /// The tests of 'CL-063-04', in their order.
    fn contest(
        &self,
        contest: &Contest,
        view: &View,
        st: &Station<'_>,
        messages: &[DecodedMessage],
    ) -> Outcome {
        let keys = &contest.ranking_keys;
        let my_call = self.inputs.my_call.as_str();
        let call = st.call;
        if let Some(why) = self.ignored_why(call) {
            return Outcome::unranked(why);
        }
        if let Some(why) = self.grey_why(view, st, keys, Some(contest)) {
            return Outcome {
                grey: true,
                ..Outcome::unranked(why)
            };
        }
        if call == my_call {
            return Outcome::unranked(WhyText::OWN_MESSAGE);
        }
        let Some(band) = self.band.as_deref() else {
            return Outcome::unranked(WhyText::UNKNOWN_BAND);
        };
        if !has_band(&contest.bands, band) {
            return Outcome::unranked(WhyText::BAND_NOT_IN_CONTEST);
        }
        if let Some(why) = self.wanted_why(view, call) {
            let result = self
                .count
                .as_ref()
                .map(|c| self.contest_result(c, view, call));
            // Of the contest's rankingKeys only their bands take a wanted rank.
            if self.off_bands(keys) {
                return Outcome::unranked(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
                    .with_contest(result);
            }
            return Outcome::ranked(Group::Wanted, why).with_contest(result);
        }
        let Some(count) = &self.count else {
            return Outcome::unranked(WhyText::LOG_UNREADABLE);
        };
        let result = self.contest_result(count, view, call);
        if result.duplicate_qso {
            return Outcome::unranked(WhyText::DUPLICATE_QSO_TEXT).with_contest(Some(result));
        }
        let calls = view.calls(my_call);
        if !calls {
            let guarded = match contest.duplicate_qso_rule {
                crate::settings::DuplicateQSORule::PerBandGrid => {
                    call.strip_suffix("/R").unwrap_or(call)
                }
                _ => call,
            };
            if !passes_guard(guarded) {
                return Outcome::unranked(WhyText::CALLSIGN_GUARD);
            }
            if !view.cq && !view.signoff_to_other(my_call, false) {
                return Outcome::unranked(WhyText::NOT_CQ);
            }
        }
        let prefixed = |why: &str| {
            if calls {
                format!(
                    "{}{}{why}",
                    WhyText::CALLS_OWN_CALLSIGN_TEXT,
                    WhyText::JOINER
                )
            } else {
                why.to_string()
            }
        };
        if self.off_bands(keys) {
            return Outcome::unranked(WhyText::BAND_NOT_IN_OPERATING_STRATEGY)
                .with_contest(Some(result));
        }
        let taken = if self.dxcc_list_fails(keys, st) {
            Some(prefixed(WhyText::DXCC_ENTITY_LIST))
        } else if self.state_list_fails(keys, st, messages) {
            Some(prefixed(WhyText::STATE_LIST))
        } else if !calls && cq_directive_fails(keys, view) {
            Some(WhyText::CQ_DIRECTIVE.to_string())
        } else if calls && !keys.calling_stations_first {
            Some(prefixed(WhyText::NOT_ANSWERED))
        } else {
            None
        };
        if let Some(why) = taken {
            return Outcome::unranked(why).with_contest(Some(result));
        }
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
        let group = if calls {
            Group::Caller
        } else {
            Group::Candidate
        };
        Outcome::ranked(group, parts.join(WhyText::JOINER)).with_contest(Some(result))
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

    /// The why of an ignored station ('CL-042-09').
    fn ignored_why(&self, call: &str) -> Option<String> {
        let entry = named_entry(self.inputs.ignore.iter().map(String::as_str), call)?;
        Some(if is_exact(entry) {
            format!("{call}{}", WhyText::IGNORED_TEXT)
        } else {
            format!("{call}{}{entry}{}", WhyText::IGNORED_BY, WhyText::CLOSE)
        })
    }

    /// The why of a CQ that leaves the station out ('CL-039-03'); none for one for it.
    fn grey_why(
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
        let own = self.inputs.own_continent;
        let other = st.entity.as_ref().map(|e| e.continent);
        let differ = own.is_some() && other.is_some() && own != other;
        let listed = |words: &[String]| words.iter().any(|w| w.eq_ignore_ascii_case(directive));
        if (directive == "DX" && differ)
            || listed(&self.inputs.cq_words)
            || listed(&keys.cq_directives.included)
            || contest.is_some_and(|c| listed(&c.cq_words))
        {
            return None;
        }
        Some(format!(
            "{}{directive}{}{}",
            WhyText::CQ_PREFIX,
            WhyText::NOT_FOR,
            own.map_or(WhyText::THIS_STATION, continent_code)
        ))
    }

    /// The why of a wanted station whose decoded message can be called ('CL-124-02').
    /// The tests before the wanted line, the bands among them, are the caller's.
    fn wanted_why(&self, view: &View, call: &str) -> Option<String> {
        let my_call = self.inputs.my_call.as_str();
        let callable = passes_guard(call)
            && (view.cq || view.signoff_to_other(my_call, true) || view.to(my_call));
        if !callable {
            return None;
        }
        let wanted = self.inputs.wanted.iter().filter(|entry| {
            entry_matches(&entry.pattern, call)
                && self.inputs.records.as_ref().map_or(true, |records| {
                    !records.iter().any(|r| {
                        r.call.trim().eq_ignore_ascii_case(call)
                            && record_start_ms(r).is_some_and(|s| s >= entry.added_utc_ms)
                    })
                })
        });
        let entry = named_entry(wanted.map(|e| e.pattern.as_str()), call)?;
        Some(format!("{}{entry}{}", WhyText::WANTED_TEXT, WhyText::CLOSE))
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
        set: Option<&WorkedSet>,
        thing: WorkedBeforeThing,
        view: &View,
        st: &Station<'_>,
        scope: WorkedBeforeScope,
        basis: WorkedBeforeBasis,
    ) -> bool {
        let Some(set) = set else {
            return false;
        };
        let entity = st.entity.as_ref();
        let key = match thing {
            WorkedBeforeThing::Dxcc => entity.map(|e| Key::Dxcc(e.name.clone())),
            WorkedBeforeThing::CqZone => entity.map(|e| Key::CqZone(e.cq_zone)),
            WorkedBeforeThing::ItuZone => entity.map(|e| Key::ItuZone(e.itu_zone)),
            WorkedBeforeThing::Continent => entity.map(|e| Key::Continent(e.continent)),
            WorkedBeforeThing::CallsignKey => Some(Key::Callsign(st.call.to_string())),
            WorkedBeforeThing::GridKey => {
                if set.has_gridless(st.call) {
                    None
                } else {
                    view.grid.clone().map(Key::Grid)
                }
            }
            WorkedBeforeThing::Prefix => prefix_key(st.call).map(Key::Prefix),
        };
        key.is_some_and(|key| {
            set.not_worked_before(key, scope, basis, self.band.as_deref(), self.inputs.mode)
        })
    }

    fn dxcc_list_fails(&self, keys: &RankingKeys, st: &Station<'_>) -> bool {
        let list = &keys.dxcc_entities;
        let matches = |e: &DXCCEntityEntry| {
            let on_band = e.bands.as_ref().map_or(true, |b| {
                self.band
                    .as_deref()
                    .is_some_and(|band| has_band(&b.bands, band))
            });
            on_band
                && match e.kind {
                    DXCCEntityEntryKind::Prefix => {
                        st.call.starts_with(&e.value.trim().to_ascii_uppercase())
                    }
                    DXCCEntityEntryKind::DxccEntity => st
                        .entity
                        .as_ref()
                        .is_some_and(|en| en.name.eq_ignore_ascii_case(e.value.trim())),
                }
        };
        list.excluded.iter().any(matches)
            || (!list.included.is_empty() && !list.included.iter().any(matches))
    }

    fn state_list_fails(
        &self,
        keys: &RankingKeys,
        st: &Station<'_>,
        messages: &[DecodedMessage],
    ) -> bool {
        let filter = &keys.states;
        if filter.included.is_empty() && filter.excluded.is_empty() {
            return false;
        }
        let state = self.us_state(st, messages);
        let listed = |list: &[String], s: &str| list.iter().any(|x| x.eq_ignore_ascii_case(s));
        state
            .as_deref()
            .is_some_and(|s| listed(&filter.excluded, s))
            || (!filter.included.is_empty()
                && state
                    .as_deref()
                    .map_or(true, |s| !listed(&filter.included, s)))
    }

    /// The US state of a station ('CL-097-02').
    fn us_state(&self, st: &Station<'_>, messages: &[DecodedMessage]) -> Option<String> {
        let entity = st.entity.as_ref()?;
        if !US_STATE_ENTITIES.contains(&entity.name.as_str()) {
            return None;
        }
        let sent = messages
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
        sent.or_else(|| {
            self.all_set
                .as_ref()
                .and_then(|set| set.state(st.call))
                .map(str::to_string)
        })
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

    /// The distance of 'CL-097-03' before it is rounded: to the square of the grid locator
    /// in the message, else to the station's DXCCEntity.
    fn distance_km(&self, view: &View, entity: Option<&DXCCEntity>) -> Option<f64> {
        let shack = self.shack_centre?;
        let target = match view.grid.as_deref().and_then(square_centre) {
            Some(point) => point,
            None => position(entity?),
        };
        Some(distance_km(shack, target))
    }

    /// The order keys of 'CL-097-03' from RankingKeys::order, each lower first.
    fn criteria(
        &self,
        keys: &RankingKeys,
        message: &DecodedMessage,
        view: &View,
        st: &Station<'_>,
        distance: Option<f64>,
    ) -> Vec<i64> {
        let basis = keys
            .worked_before_basis
            .unwrap_or(WorkedBeforeBasis::NotWorked);
        let set = self.window_set.as_ref().or(self.all_set.as_ref());
        let not_new =
            |thing, scope| i64::from(!self.not_worked_before(set, thing, view, st, scope, basis));
        use QSOValueCriterion as C;
        use WorkedBeforeScope::{BandOperatingMode, Ever, ThisBand};
        use WorkedBeforeThing as T;
        keys.order
            .iter()
            .map(|criterion| match criterion {
                C::MostWanted => st
                    .entity
                    .as_ref()
                    .and_then(|e| self.most_wanted_rank(e))
                    .map_or(i64::MAX, i64::from),
                C::NotWorkedBeforeDXCCEntity => not_new(T::Dxcc, Ever),
                C::NotWorkedBeforeDXCCEntityBand => not_new(T::Dxcc, ThisBand),
                C::NotWorkedBeforeDXCCEntityBandOperatingMode => {
                    not_new(T::Dxcc, BandOperatingMode)
                }
                C::NotWorkedBeforeCallsign => not_new(T::CallsignKey, Ever),
                C::NotWorkedBeforeCallsignBand => not_new(T::CallsignKey, ThisBand),
                C::NotWorkedBeforeGrid => not_new(T::GridKey, Ever),
                C::NotWorkedBeforeGridBand => not_new(T::GridKey, ThisBand),
                C::NotWorkedBeforeCQZone => not_new(T::CqZone, Ever),
                C::NotWorkedBeforeItuZone => not_new(T::ItuZone, Ever),
                C::NotWorkedBeforeContinent => not_new(T::Continent, Ever),
                C::NotWorkedBeforePrefix => not_new(T::Prefix, Ever),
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
                C::HearsUs => {
                    let heard = self.inputs.psk_spots_in_use
                        && self
                            .inputs
                            .heard_by
                            .iter()
                            .any(|h| h.trim().eq_ignore_ascii_case(st.call));
                    i64::from(self.inputs.psk_spots_in_use && !heard)
                }
            })
            .collect()
    }

    /// The facts of 'CL-055-02'.
    fn add_facts(
        &self,
        rm: &mut RankedMessage,
        view: &View,
        station: Option<&Station<'_>>,
        calls_shack: bool,
    ) {
        let my_call = self.inputs.my_call.as_str();
        let miles = self.inputs.miles;
        if let Some(entity) = station.and_then(|s| s.entity.as_ref()) {
            let km = self
                .shack_centre
                .map(|shack| distance_km(shack, position(entity)));
            rm.dxcc_entity = Some(DisplayedDXCCEntity {
                shown_name: entity.shown_name.clone(),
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
        if let (Some(st), Some(set)) = (station, self.all_set.as_ref()) {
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
                if self.not_worked_before(
                    Some(set),
                    thing,
                    view,
                    st,
                    WorkedBeforeScope::Ever,
                    basis,
                ) {
                    rm.flags.push(ever);
                }
                if self.not_worked_before(
                    Some(set),
                    thing,
                    view,
                    st,
                    WorkedBeforeScope::ThisBand,
                    basis,
                ) {
                    rm.flags.push(band);
                }
            }
            if self.band.is_some() {
                rm.callsign_standing =
                    Some(set.result(st.call, self.band.as_deref(), self.inputs.mode));
            }
        }
        // Both RankedMessages of a DXpedition message go to the shack when either does.
        let to_shack = view.to(my_call) || (view.addressee.is_some() && calls_shack);
        rm.highlight = if to_shack {
            Some(Highlight::MyCall)
        } else if view.named.iter().any(|c| c == my_call) {
            Some(Highlight::Tx)
        } else if view.cq {
            use NotWorkedBeforeFlag as F;
            [
                (F::NotWorkedBeforeContinent, Highlight::Continent),
                (F::NotWorkedBeforeContinentBand, Highlight::ContinentBand),
                (F::NotWorkedBeforeCQZone, Highlight::CqZone),
                (F::NotWorkedBeforeCQZoneBand, Highlight::CqZoneBand),
                (F::NotWorkedBeforeDXCCEntity, Highlight::Dxcc),
                (F::NotWorkedBeforeDXCCEntityBand, Highlight::DxccBand),
            ]
            .into_iter()
            .find(|(flag, _)| rm.flags.contains(flag))
            .map_or(Some(Highlight::Cq), |(_, h)| Some(h))
        } else {
            None
        };
    }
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

/// The order of 'CL-097-03' and 'CL-063-04': the groups, a message that names no other
/// station after every one that names one, the criteria, the SNR, the frequency, the
/// callsign, the messageNumber, and of a DXpedition message the first of its two.
fn compare(a: &Item, b: &Item) -> Ordering {
    let group = |i: &Item| i.group.map_or(3, |g| g as u8);
    group(a)
        .cmp(&group(b))
        .then_with(|| b.names_station.cmp(&a.names_station))
        .then_with(|| a.criteria.cmp(&b.criteria))
        .then_with(|| b.snr.cmp(&a.snr))
        .then_with(|| {
            a.frequency_hz
                .partial_cmp(&b.frequency_hz)
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| a.call.as_bytes().cmp(b.call.as_bytes()))
        .then_with(|| a.number.cmp(&b.number))
        .then_with(|| a.second_of_two.cmp(&b.second_of_two))
}

/// The CQ directive list fails ('CL-097-02').
fn cq_directive_fails(keys: &RankingKeys, view: &View) -> bool {
    let list = &keys.cq_directives;
    let directive = view.cq_directive.as_deref().filter(|_| view.cq);
    let listed = |words: &[String]| {
        directive.is_some_and(|d| words.iter().any(|w| w.eq_ignore_ascii_case(d)))
    };
    listed(&list.excluded) || (!list.included.is_empty() && !listed(&list.included))
}

/// A candidate's why ('CL-097-02'): WhyText::newText, the names of the WorkedBeforeThings
/// not WorkedBefore in the order of WorkedBeforeThingNames, and the band, or the band and
/// the OperatingMode, of the scope; empty when it names none.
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
            why.push_str(&format!("{}{band} {}", WhyText::ON_TEXT, mode_name(mode)));
        }
        _ => {}
    }
    why
}

/// The place of a WorkedBeforeThing in WorkedBeforeThingNames.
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

/// The name of an OperatingMode in a candidate's why ('CL-097-02').
fn mode_name(mode: OperatingMode) -> &'static str {
    match mode {
        OperatingMode::Ft8 => OperatingModeNames::FT8,
        OperatingMode::Ft4 => OperatingModeNames::FT4,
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

fn has_band(bands: &[String], band: &str) -> bool {
    bands.iter().any(|b| b.trim().eq_ignore_ascii_case(band))
}

#[cfg(test)]
mod tests;

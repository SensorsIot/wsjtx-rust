//! One evaluation: the decoded messages of a span, or one message alone, each given its class
//! ('CL-097-02') and then sorted by the criteria of the OwnStation's operating strategy or of the
//! shack's contest ('CL-097-03'), with the facts of each ('CL-055-02').

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::band_picture::{DecodedMessage, PayloadFields};
use crate::callsign::{is_exact, named_entry, passes_guard, prefix_key, views, Signoff, View};
use crate::contest::{Count, ModeClass};
use crate::country::{position, US_STATE_ENTITIES};
use crate::geo::{
    azimuth_deg, distance_km, locator_centre, square_centre, whole_km, whole_miles, whole_steps,
};
use crate::qso::{Activity, WaitingCaller};
use crate::seams::StationSeam;
use crate::sets::Sets;
use crate::settings::{
    Contest, Continent, DXCCEntity, DXCCEntityEntry, DXCCEntityEntryKind, HighlightClass,
    HighlightEntry, MostWantedList, OperatingMode, OperatingStrategy, QSOValueCriterion,
    RankingKeys, RegionKind,
};
use crate::types::{
    ContestRankingResult, ContestTally, DXpeditionAddressee, DisplayedDXCCEntity, GridDistance,
    NotWorkedBeforeFlag, RankedMessage, RankingClass, RankingResultKind, RetryPause, WhyText,
    WorkedBeforeThingNames,
};
use crate::worked::{Key, KeyScope, Standing, WorkedSet};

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
    pub retry_pauses: Vec<RetryPause>,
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
    /// The OtherStation's callsign.
    pub other: Option<String>,
    /// Its message rings where it is newly decoded ('CL-042-04').
    pub calls_station: bool,
    /// The OtherStation is on the ignoreList ('CL-042-09').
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

/// The OtherStation of a decoded message, with what ranking knows of him.
struct OtherStation<'v> {
    call: &'v str,
    message: &'v DecodedMessage,
    view: &'v View,
    /// The messages of the message's period.
    period: &'v [&'v DecodedMessage],
    entity: Option<DXCCEntity>,
    /// He waits for an answer with this decoded message ('CL-039-40').
    waits: bool,
    /// Why he is ignored ('CL-042-09'); none where he is not.
    ignored_why: Option<String>,
    /// His RetryPause runs ('CL-097-15').
    is_paused: bool,
}

/// The kind of a Key: what a criterion or a flag finds new of an OtherStation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyKind {
    Dxcc,
    Callsign,
    Grid,
    GridField,
    CqZone,
    ItuZone,
    Continent,
    Prefix,
    USState,
}

/// What one "New ..." criterion looks for of an OtherStation ('FR-076').
struct Sought {
    kind: KeyKind,
    on_band: bool,
    /// The OtherStation has it, by what is known of him.
    is_known: bool,
    /// Absent where `is_known` is false, and on a band that is not known.
    standing: Option<Standing>,
}

impl Sought {
    fn is_new(&self) -> bool {
        self.standing.is_some_and(|standing| !standing.worked)
    }
}

/// One RankedMessage on its way to the list, with the keys of its order.
struct Item {
    entry: Entry,
    criteria: Vec<i64>,
    number: u32,
    second_of_two: bool,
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
    own_station: &'a dyn StationSeam,
    /// The grid square each callsign gave last. For RankedMessage::gridSquare alone: nothing here
    /// ranks or judges by it ('CL-055-02').
    last_grid_squares: &'a HashMap<String, String>,
}

impl<'a> Evaluation<'a> {
    /// An evaluation with the sets as renewed for these inputs.
    pub(crate) fn new(
        inputs: &'a Inputs,
        sets: &'a Sets,
        own_station: &'a dyn StationSeam,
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
            own_station,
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
        // OtherStation the operator prefers is decoded late.
        items.sort_by(compare);
        let entries = items
            .into_iter()
            .zip(0u32..)
            .map(|(mut item, place)| {
                let ranked = &mut item.entry.message;
                ranked.rank = ranked.ranking_class.map(|_| place);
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
        let other_station = view.other.as_deref().map(|call| {
            let entity = self.sets.country().entity_of(call);
            OtherStation {
                call,
                message,
                view,
                period,
                waits: self.waits(view, call, message),
                ignored_why: self.ignored_why(call, entity.as_ref()),
                is_paused: self.is_paused(call, message.period_start_ms),
                entity,
            }
        });
        let other_station = other_station.as_ref();
        let contest_result = other_station.and_then(|st| self.contest_result(st));
        let (ranking_class, mut why) = match other_station {
            Some(st) => self.class_of(st, contest_result),
            None => (None, WhyText::NO_OTHER_STATION.to_owned()),
        };
        let result_kind = match ranking_class {
            Some(RankingClass::CallsUs) => Some(RankingResultKind::CallsOwnCallsign),
            Some(class) if class.may_be_called() => Some(RankingResultKind::Candidate),
            _ => None,
        };
        let entity = other_station.and_then(|s| s.entity.as_ref());
        let order = &self.inputs.selection.ranking_keys().order;
        if result_kind.is_some() && order.contains(&QSOValueCriterion::MostWanted) {
            if let Some(mw) = entity.and_then(|e| self.most_wanted_rank(e)) {
                why.push_str(&format!("{}{mw}", WhyText::MOST_WANTED_MARK));
            }
        }
        let mut rm = RankedMessage {
            decoded_message: message.clone(),
            dxpedition_addressee: view.addressee,
            ranking_class,
            rank: None,
            result_kind,
            grey: ranking_class.is_some_and(RankingClass::is_grey),
            why: Some(why),
            contest_result,
            dxcc_entity: None,
            grid_distance: None,
            grid_square: self.grid_square(view),
            flags: Vec::new(),
            callsign_standing: None,
            highlight: None,
            highlight_class: None,
        };
        self.add_facts(&mut rm, view, other_station);
        let entry = highlight(self.inputs, &rm);
        rm.set_highlight(entry);
        // Messages without a class follow in the order of decoding alone.
        let criteria = match other_station.filter(|_| ranking_class.is_some()) {
            Some(st) => self.criteria(order, st),
            None => Vec::new(),
        };
        Item {
            entry: Entry {
                message: rm,
                other: view.other.clone(),
                calls_station: self.calls(view),
                is_ignored: other_station.is_some_and(|s| s.ignored_why.is_some()),
                dxcc_name: entity.map(|e| e.name.clone()),
            },
            criteria,
            number: message.message_number,
            second_of_two: view.addressee.is_some() && view.addressee != first,
        }
    }

    /// Where the OtherStation is: by its message, else by what it sent last.
    fn grid_square(&self, view: &View) -> Option<String> {
        view.grid
            .as_ref()
            .or_else(|| self.last_grid_squares.get(view.other.as_deref()?))
            .cloned()
    }

    /// Whether a message calls the OwnStation: it is to the shack and needs an answer
    /// ('CL-010-02'), under the Hound any but RR73 and 73 ('CL-024-04').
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

    /// Whether the OtherStation waits for an answer with this message ('CL-039-40'); under the
    /// Hound everyone does who calls.
    fn waits(&self, view: &View, call: &str, message: &DecodedMessage) -> bool {
        if self.inputs.activity == Activity::Hound {
            return self.calls(view);
        }
        self.inputs.waiting_callers.iter().any(|caller| {
            caller.callsign == call && is_same_message(&caller.received_message, message)
        })
    }

    /// Whether the RetryPause of an OtherStation runs in a period, on the OwnStation's band and in
    /// its OperatingMode ('CL-097-15').
    fn is_paused(&self, call: &str, period_start_ms: i64) -> bool {
        self.inputs.retry_pauses.iter().any(|pause| {
            pause.other_callsign == call
                && pause.band == self.inputs.band
                && pause.operating_mode == self.inputs.mode
                && period_start_ms < pause.end_ms
        })
    }

    /// The OtherStation cannot be called: a fragment of text, or, outside the Hound, by its
    /// callsign or by the DXpedition message ('CL-097-02').
    fn cannot_be_called(&self, st: &OtherStation<'_>) -> bool {
        let is_for_qso =
            || st.view.addressee.is_none() && self.own_station.callsign_callable(st.call);
        !passes_guard(st.call) || (self.inputs.activity != Activity::Hound && !is_for_qso())
    }

    /// The class of an OtherStation with the reason that decides it ('FR-064', 'FR-065'); no class
    /// for the OwnStation itself. The highest number comes first, but for a caller, who gives way
    /// to 7 alone.
    fn class_of(
        &self,
        st: &OtherStation<'_>,
        contest_result: Option<ContestRankingResult>,
    ) -> (Option<RankingClass>, String) {
        let my_call = self.inputs.my_call.as_str();
        if st.call == my_call {
            return (None, WhyText::OWN_MESSAGE.to_owned());
        }
        let (class, why) = if let Some(why) = &st.ignored_why {
            (RankingClass::Ignored, why.clone())
        } else if self.cannot_be_called(st) {
            (RankingClass::Ignored, WhyText::CANNOT_BE_CALLED.to_owned())
        } else if st.waits {
            // Off the contest's bands a QSO with him brings nothing.
            let brings = contest_result.filter(|_| !self.off_band());
            (RankingClass::CallsUs, worth_why(brings, true))
        } else if let Some(why) = self.not_suitable_why(st) {
            (RankingClass::NotSuitable, why)
        } else if let Some(worked) = self.worked_class(st, contest_result) {
            worked
        } else if st.is_paused {
            (RankingClass::Wait, WhyText::RETRY_PAUSE_TEXT.to_owned())
        } else if st.view.cq {
            (
                RankingClass::CallsCQ,
                self.candidate_why(st, contest_result),
            )
        } else if self.treats73_as_cq() && st.view.signoff_to_other(my_call) {
            (
                RankingClass::Finishing,
                self.candidate_why(st, contest_result),
            )
        } else {
            (RankingClass::Wait, WhyText::NOT_CQ.to_owned())
        };
        (Some(class), why)
    }

    /// "Treat 73 as CQ"; a contest has no such setting and takes it as on.
    fn treats73_as_cq(&self) -> bool {
        match &self.inputs.selection {
            Selection::Strategy(s) => s.ranking_keys.treat73_as_cq.unwrap_or(false),
            Selection::Contest { .. } => true,
        }
    }

    /// Why a message is of class 6; none where it is not.
    fn not_suitable_why(&self, st: &OtherStation<'_>) -> Option<String> {
        if let Some(why) = self.not_for_us_why(st) {
            return Some(why);
        }
        if self.off_band() {
            let why = match self.band {
                Some(_) => WhyText::BAND_NOT_IN_CONTEST,
                None => WhyText::UNKNOWN_BAND,
            };
            return Some(why.to_owned());
        }
        let minimum = self.inputs.selection.ranking_keys().minimum_snr_db;
        let is_below = minimum.is_some_and(|minimum| st.message.snr_db < minimum);
        is_below.then(|| WhyText::BELOW_MIN_SNR.to_owned())
    }

    /// Class 4 or 5 with its reason, by the OtherStation's entity ('FR-076') or the rules of the
    /// contest; none for an OtherStation still wanted.
    fn worked_class(
        &self,
        st: &OtherStation<'_>,
        contest_result: Option<ContestRankingResult>,
    ) -> Option<(RankingClass, String)> {
        if let Some(result) = contest_result {
            let why = || WhyText::DUPLICATE_QSO_TEXT.to_owned();
            return result
                .duplicate_qso
                .then(|| (RankingClass::Confirmed, why()));
        }
        let sought = self.sought(st);
        if sought.iter().any(Sought::is_new) {
            return None;
        }
        let (known, unknown): (Vec<_>, Vec<_>) =
            sought.iter().partition(|part| part.standing.is_some());
        let is_confirmed = |part: &&Sought| part.standing.is_some_and(|s| s.confirmed);
        let (class, text) = if unknown.is_empty() && known.iter().all(is_confirmed) {
            (RankingClass::Confirmed, WhyText::CONFIRMED_TEXT)
        } else {
            (RankingClass::WorkedBefore, WhyText::WORKED_TEXT)
        };
        let mut reasons = Vec::new();
        if !known.is_empty() {
            reasons.push(format!("{text}{}", self.names_of(&known)));
        }
        for part in unknown {
            let reason = if part.is_known {
                WhyText::UNKNOWN_BAND.to_owned()
            } else {
                format!("{}{}", kind_name(part.kind), WhyText::UNKNOWN_TEXT)
            };
            if !reasons.contains(&reason) {
                reasons.push(reason);
            }
        }
        Some((class, reasons.join(WhyText::JOINER)))
    }

    /// The entity of an OtherStation ('FR-076'): what the "New ..." criteria of the operating
    /// strategy look for, else the callsign on this band in the current OperatingMode.
    fn sought(&self, st: &OtherStation<'_>) -> Vec<Sought> {
        let order = &self.inputs.selection.ranking_keys().order;
        let mut looked_for: Vec<_> = order.iter().copied().filter_map(new_of).collect();
        if looked_for.is_empty() {
            looked_for.push((KeyKind::Callsign, true));
        }
        let part = |(kind, on_band)| {
            let key = self.key_of(self.selection_set, kind, st);
            Sought {
                kind,
                on_band,
                is_known: key.is_some(),
                standing: key.and_then(|key| self.standing(&key, on_band)),
            }
        };
        looked_for.into_iter().map(part).collect()
    }

    /// What is sought by its names, each with the band and the OperatingMode it is meant for.
    fn names_of(&self, sought: &[&Sought]) -> String {
        let here = format!(
            "{}{} {}",
            WhyText::ON_TEXT,
            self.band.as_deref().unwrap_or_default(),
            self.inputs.mode.properties().name()
        );
        let name = |part: &&Sought| {
            let end = if part.on_band { here.as_str() } else { "" };
            format!("{}{end}", kind_name(part.kind))
        };
        let names: Vec<String> = sought.iter().map(name).collect();
        names.join(WhyText::THING_SEPARATOR)
    }

    /// What a QSO with an OtherStation worth a call brings.
    fn candidate_why(
        &self,
        st: &OtherStation<'_>,
        contest_result: Option<ContestRankingResult>,
    ) -> String {
        if contest_result.is_some() {
            return worth_why(contest_result, false);
        }
        let sought = self.sought(st);
        let new: Vec<&Sought> = sought.iter().filter(|part| part.is_new()).collect();
        // What is new at all is new on the band too.
        let is_said = |part: &&&Sought| {
            let is_at_all = |other: &&Sought| other.kind == part.kind && !other.on_band;
            !part.on_band || !new.iter().any(is_at_all)
        };
        let said: Vec<&Sought> = new.iter().filter(is_said).copied().collect();
        format!("{}{}", WhyText::NEW_TEXT, self.names_of(&said))
    }

    /// What a QSO with the OtherStation would bring by the count of the selected contest, on the
    /// OwnStation's band, in the class of modes digital, from the grid locator in its message;
    /// absent without a contest. Off the contest's bands it brings nothing.
    fn contest_result(&self, st: &OtherStation<'_>) -> Option<ContestRankingResult> {
        let count = self.count?;
        let band = self.band.as_deref().unwrap_or_default();
        let grid = st.view.grid.as_deref();
        let is_off_band = self.off_band();
        if !is_off_band && count.duplicate(st.call, band, ModeClass::Digital, grid) {
            return Some(ContestRankingResult {
                duplicate_qso: true,
                new_multiplier: false,
                points: None,
            });
        }
        Some(ContestRankingResult {
            duplicate_qso: false,
            new_multiplier: !is_off_band && count.new_multiplier(grid, band),
            points: if is_off_band {
                Some(0)
            } else {
                count.points(&self.inputs.my_grid, grid, band, ModeClass::Digital)
            },
        })
    }

    /// The why of an ignored OtherStation ('CL-042-09'): his callsign, else the pattern or the
    /// DXCCEntity by which he is.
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
    /// OwnStation. WSJT-X judges DX and the continents alone.
    fn not_for_us_why(&self, st: &OtherStation<'_>) -> Option<String> {
        let directive = st.view.cq_directive.as_deref().filter(|_| st.view.cq)?;
        let listed = |words: &[String]| words.iter().any(|w| w.eq_ignore_ascii_case(directive));
        let contest_words = match &self.inputs.selection {
            Selection::Strategy(_) => &[],
            Selection::Contest { contest, .. } => contest.cq_words.as_slice(),
        };
        if listed(&self.inputs.cq_words)
            || listed(&self.inputs.selection.ranking_keys().cq_directives.included)
            || listed(contest_words)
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

    /// Whether an OtherStation is what the setting Region selects; the same for everyone where it
    /// selects nothing, as in the three that follow.
    fn is_of_region(&self, st: &OtherStation<'_>) -> bool {
        let keys = self.inputs.selection.ranking_keys();
        let other = st.entity.as_ref().map(|e| e.continent);
        match keys.region {
            None | Some(RegionKind::All) => true,
            Some(RegionKind::Dx) => {
                let own = self.inputs.own_continent;
                own.is_some() && other.is_some() && own != other
            }
            Some(RegionKind::Selected) => {
                other.is_some_and(|c| keys.region_continents.contains(&c))
            }
        }
    }

    fn is_of_dxcc_entities(&self, st: &OtherStation<'_>) -> bool {
        let keys = self.inputs.selection.ranking_keys();
        let matches = |e: &DXCCEntityEntry| match e.kind {
            DXCCEntityEntryKind::Prefix => {
                st.call.starts_with(&e.value.trim().to_ascii_uppercase())
            }
            DXCCEntityEntryKind::DxccEntity => st
                .entity
                .as_ref()
                .is_some_and(|en| en.name.eq_ignore_ascii_case(e.value.trim())),
        };
        keys.dxcc_entities.included.iter().any(matches)
    }

    fn is_of_states(&self, st: &OtherStation<'_>) -> bool {
        let listed = &self.inputs.selection.ranking_keys().states.included;
        // Without a list nobody's state is looked for.
        !listed.is_empty()
            && self
                .us_state(st)
                .is_some_and(|state| listed.iter().any(|s| s.eq_ignore_ascii_case(&state)))
    }

    fn is_of_cq_directives(&self, st: &OtherStation<'_>) -> bool {
        let keys = self.inputs.selection.ranking_keys();
        let directive = st.view.cq_directive.as_deref().filter(|_| st.view.cq);
        directive.is_some_and(|directive| {
            let mut words = keys.cq_directives.included.iter();
            words.any(|word| word.eq_ignore_ascii_case(directive))
        })
    }

    /// The latest state sent in the period takes precedence over the log.
    fn us_state(&self, st: &OtherStation<'_>) -> Option<String> {
        let entity = st.entity.as_ref()?;
        if !US_STATE_ENTITIES.contains(&entity.name.as_str()) {
            return None;
        }
        let sent = st
            .period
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
    /// in the message, else to the OtherStation's DXCCEntity.
    fn distance_km(&self, view: &View, entity: Option<&DXCCEntity>) -> Option<f64> {
        let shack = self.shack_centre?;
        let target = match view.grid.as_deref().and_then(square_centre) {
            Some(point) => point,
            None => position(entity?),
        };
        Some(distance_km(shack, target))
    }

    /// The standing of a key among the records that count for the selection: ever, or `on_band` by
    /// 'FR-071'; absent on a band that is not known.
    fn standing(&self, key: &Key, on_band: bool) -> Option<Standing> {
        let scope = match (on_band, &self.inputs.selection) {
            (false, _) => KeyScope::Ever,
            (true, Selection::Strategy(_)) => KeyScope::BandAndMode,
            (true, Selection::Contest { .. }) => KeyScope::Band,
        };
        let (band, mode) = (self.band.as_deref(), self.inputs.mode);
        self.selection_set.standing(key, scope, band, mode)
    }

    /// The key of a kind of an OtherStation, by a worked set; none while it is not known.
    fn key_of(&self, set: &WorkedSet, kind: KeyKind, st: &OtherStation<'_>) -> Option<Key> {
        let entity = st.entity.as_ref();
        match kind {
            KeyKind::Dxcc => entity.map(|e| Key::Dxcc(e.name.clone())),
            KeyKind::CqZone => entity.map(|e| Key::CqZone(e.cq_zone)),
            KeyKind::ItuZone => entity.map(|e| Key::ItuZone(e.itu_zone)),
            KeyKind::Continent => entity.map(|e| Key::Continent(e.continent)),
            KeyKind::Callsign => Some(Key::Callsign(st.call.to_string())),
            KeyKind::Grid => known_grid(set, st).map(Key::Grid),
            KeyKind::GridField => {
                known_grid(set, st).map(|square| Key::GridField(square[..2].to_string()))
            }
            KeyKind::Prefix => prefix_key(st.call).map(Key::Prefix),
            KeyKind::USState => self.us_state(st).map(Key::USState),
        }
    }

    /// The order keys of 'CL-097-03' from RankingKeys::order, each lower first.
    fn criteria(&self, order: &[QSOValueCriterion], st: &OtherStation<'_>) -> Vec<i64> {
        use QSOValueCriterion as C;
        let distance = self.distance_km(st.view, st.entity.as_ref());
        let steps = |step_km| distance.map_or(i64::MAX, |d| -i64::from(whole_steps(d, step_km)));
        let key_for = |criterion: &QSOValueCriterion| {
            if let Some((kind, on_band)) = new_of(*criterion) {
                let key = self.key_of(self.selection_set, kind, st);
                let standing = key.and_then(|key| self.standing(&key, on_band));
                return i64::from(standing.is_none_or(|standing| standing.worked));
            }
            match criterion {
                C::MostWanted => st
                    .entity
                    .as_ref()
                    .and_then(|e| self.most_wanted_rank(e))
                    .map_or(i64::MAX, i64::from),
                C::CqDirectives => i64::from(!self.is_of_cq_directives(st)),
                C::DxccEntities => i64::from(!self.is_of_dxcc_entities(st)),
                C::States => i64::from(!self.is_of_states(st)),
                C::Region => i64::from(!self.is_of_region(st)),
                C::Snr => -i64::from(st.message.snr_db),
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
                // Those for something new have their key above.
                _ => 0,
            }
        };
        order.iter().map(key_for).collect()
    }

    /// The facts of 'CL-055-02' but the highlight.
    fn add_facts(
        &self,
        rm: &mut RankedMessage,
        view: &View,
        other_station: Option<&OtherStation<'_>>,
    ) {
        let miles = self.inputs.miles;
        if let Some(entity) = other_station.and_then(|s| s.entity.as_ref()) {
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
        if let Some(st) = other_station {
            let set = self.all_set;
            use KeyKind as K;
            use NotWorkedBeforeFlag as F;
            let pairs = [
                (
                    K::Callsign,
                    F::NotWorkedBeforeCallsign,
                    F::NotWorkedBeforeCallsignBand,
                ),
                (K::Grid, F::NotWorkedBeforeGrid, F::NotWorkedBeforeGridBand),
                (
                    K::Dxcc,
                    F::NotWorkedBeforeDXCCEntity,
                    F::NotWorkedBeforeDXCCEntityBand,
                ),
                (
                    K::Continent,
                    F::NotWorkedBeforeContinent,
                    F::NotWorkedBeforeContinentBand,
                ),
                (
                    K::CqZone,
                    F::NotWorkedBeforeCQZone,
                    F::NotWorkedBeforeCQZoneBand,
                ),
                (
                    K::ItuZone,
                    F::NotWorkedBeforeItuZone,
                    F::NotWorkedBeforeItuZoneBand,
                ),
            ];
            for (kind, ever, on_band) in pairs {
                let Some(key) = self.key_of(set, kind, st) else {
                    continue;
                };
                let (band, mode) = (self.band.as_deref(), self.inputs.mode);
                for (scope, flag) in [(KeyScope::Ever, ever), (KeyScope::Band, on_band)] {
                    let standing = set.standing(&key, scope, band, mode);
                    if standing.is_some_and(|standing| !standing.worked) {
                        rm.flags.push(flag);
                    }
                }
            }
            if self.band.is_some() {
                rm.callsign_standing =
                    Some(set.result(st.call, self.band.as_deref(), self.inputs.mode));
            }
        }
    }
}

/// What a "New ..." criterion looks for, and whether it does so on the band; none for another one.
fn new_of(criterion: QSOValueCriterion) -> Option<(KeyKind, bool)> {
    use KeyKind as K;
    use QSOValueCriterion as C;
    Some(match criterion {
        C::NotWorkedBeforeDXCCEntity => (K::Dxcc, false),
        C::NotWorkedBeforeDXCCEntityBand => (K::Dxcc, true),
        C::NotWorkedBeforeCallsign => (K::Callsign, false),
        C::NotWorkedBeforeCallsignBand => (K::Callsign, true),
        C::NotWorkedBeforeGrid => (K::Grid, false),
        C::NotWorkedBeforeGridBand => (K::Grid, true),
        C::NotWorkedBeforeGridField => (K::GridField, false),
        C::NotWorkedBeforeGridFieldBand => (K::GridField, true),
        C::NotWorkedBeforeCQZone => (K::CqZone, false),
        C::NotWorkedBeforeCQZoneBand => (K::CqZone, true),
        C::NotWorkedBeforeItuZone => (K::ItuZone, false),
        C::NotWorkedBeforeItuZoneBand => (K::ItuZone, true),
        C::NotWorkedBeforeContinent => (K::Continent, false),
        C::NotWorkedBeforeContinentBand => (K::Continent, true),
        C::NotWorkedBeforePrefix => (K::Prefix, false),
        C::NotWorkedBeforePrefixBand => (K::Prefix, true),
        C::NotWorkedBeforeUSState => (K::USState, false),
        C::NotWorkedBeforeUSStateBand => (K::USState, true),
        C::MostWanted
        | C::CqDirectives
        | C::DxccEntities
        | C::States
        | C::Region
        | C::Snr
        | C::Distance
        | C::DistanceSteps3000Km
        | C::DistanceSteps500Km
        | C::HearsUs => return None,
    })
}

/// The grid square in the message of an OtherStation, by which a square or a field can be new; none
/// while a record of the set with its callsign lacks a grid locator ('CL-042-01').
fn known_grid(set: &WorkedSet, st: &OtherStation<'_>) -> Option<String> {
    (!set.has_gridless(st.call))
        .then(|| st.view.grid.clone())
        .flatten()
}

/// The entry that highlights a RankedMessage as it stands in a list, with its class, its facts and
/// its contest result ('CL-055-07'): the selection's first that is on and applies.
pub(crate) fn highlight<'a>(inputs: &'a Inputs, rm: &RankedMessage) -> Option<&'a HighlightEntry> {
    let my_call = inputs.my_call.as_str();
    let message_views = views(&rm.decoded_message);
    // Both RankedMessages of a DXpedition message go to the shack when either does.
    let to_shack = message_views.iter().any(|v| v.to(my_call));
    let names_shack = message_views
        .iter()
        .any(|v| v.named.iter().any(|c| c == my_call));
    // WSJT-X colours every CQ. Here a colour means an OtherStation Auto may call, so that the
    // operator sees whom he can still work.
    let is_worth_a_call = !to_shack && rm.ranking_class.is_some_and(RankingClass::may_be_called);
    let applies = |class: HighlightClass| match class {
        HighlightClass::ToOwnCallsign => to_shack,
        HighlightClass::NamesOwnCallsign => !to_shack && names_shack,
        HighlightClass::Cq => is_worth_a_call,
        // WSJT-X has no new multiplier colour. An OtherStation in a contest can add a multiplier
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

/// The why of an OtherStation that calls the OwnStation and of a candidate under a contest
/// ('CL-063-04').
fn worth_why(result: Option<ContestRankingResult>, calls: bool) -> String {
    let mut parts: Vec<String> = Vec::new();
    if calls {
        parts.push(WhyText::CALLS_OWN_CALLSIGN_TEXT.to_string());
    }
    if let Some(result) = result {
        if result.new_multiplier {
            parts.push(WhyText::NEW_MULTIPLIER_TEXT.to_string());
        }
        if let Some(points) = result.points {
            parts.push(format!("{points}{}", WhyText::POINTS_TEXT));
        }
        if result.duplicate_qso {
            parts.push(WhyText::DUPLICATE_QSO_TEXT.to_string());
        }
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

/// The order of 'CL-097-03': the classes, the criteria of the selection, then only the order of
/// decoding (the messageNumber, and of a DXpedition message the first of its two). What has no class
/// comes last.
fn compare(a: &Item, b: &Item) -> Ordering {
    let class = |item: &Item| item.entry.message.ranking_class;
    class(a)
        .is_none()
        .cmp(&class(b).is_none())
        .then_with(|| class(a).cmp(&class(b)))
        .then_with(|| a.criteria.cmp(&b.criteria))
        .then_with(|| a.number.cmp(&b.number))
        .then_with(|| a.second_of_two.cmp(&b.second_of_two))
}

fn kind_name(kind: KeyKind) -> &'static str {
    match kind {
        KeyKind::Dxcc => WorkedBeforeThingNames::DXCC,
        KeyKind::Callsign => WorkedBeforeThingNames::CALLSIGN_KEY,
        KeyKind::Grid => WorkedBeforeThingNames::GRID_KEY,
        KeyKind::GridField => WorkedBeforeThingNames::GRID_FIELD,
        KeyKind::CqZone => WorkedBeforeThingNames::CQ_ZONE,
        KeyKind::ItuZone => WorkedBeforeThingNames::ITU_ZONE,
        KeyKind::Continent => WorkedBeforeThingNames::CONTINENT,
        KeyKind::Prefix => WorkedBeforeThingNames::PREFIX,
        KeyKind::USState => WorkedBeforeThingNames::US_STATE,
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

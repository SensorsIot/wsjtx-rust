//! What a StationUI keeps of its items: for a BrowserPage that opens, and for the StationChosen that
//! names a RankedMessage.

use crate::flows::StationItem;
use crate::limits::rx_frequency_rows::AT_OPENING;
use crate::part::SourcedItem;
use crate::port::RankedMessageRef;
use std::collections::{HashMap, HashSet, VecDeque};
use wsjt_rust_bandpicture::kept_messages::MAXIMUM_KEPT;
use wsjt_rust_ranking::{RankedList, RankedMessage};
use wsjt_rust_settings::OperatingMode;

/// The RankedMessages held before those that nobody can name or show are dropped: more than the two
/// a decoded message can have of every one the band picture keeps.
const RANKED_HELD: usize = 4 * MAXIMUM_KEPT;

/// The periods remembered as come: far more than the latest ones, of which alone ranking gives
/// something again.
const PERIODS_REMEMBERED: usize = 64;

/// A period of Band Activity, from its first RankedMessage or its RankedList on.
struct Period {
    source: u64,
    start_ms: i64,
    /// Its RankedMessages that came by themselves, in the order they came.
    ranked: Vec<RankedMessageRef>,
    /// Its latest RankedList, with the RankedMessages and the source of the last one that had any
    /// ('CL-003-08'); absent until one has come.
    list: Option<SourcedItem>,
    transmit: bool,
}

/// A period of which a RankedMessage or a RankedList has come, shown or not.
struct Come {
    source: u64,
    start_ms: i64,
    /// Its RankedList has come.
    listed: bool,
    /// A change of the band or OperatingMode has hidden it ('CL-057-03').
    hidden: bool,
}

struct Ranked {
    /// As ranking gave it last, by itself or inside a RankedList.
    item: SourcedItem,
    /// As ranking gave it last by itself, whose highlight its row has ('CL-010-09'); absent while it
    /// came only inside a RankedList.
    by_itself: Option<SourcedItem>,
}

/// The items kept.
#[derive(Default)]
pub(super) struct ShownItems {
    /// The source that counts; 0 until the first one begins.
    source: u64,
    operating_mode: Option<OperatingMode>,
    ranked: HashMap<RankedMessageRef, Ranked>,
    /// The number after the latest of the source.
    next_number: usize,
    /// The periods in the order they came.
    periods: Vec<Period>,
    /// The latest periods that have come, in the order they came.
    come: VecDeque<Come>,
    rows: VecDeque<SourcedItem>,
}

impl ShownItems {
    pub(super) fn new_source(&mut self) {
        self.source += 1;
        self.next_number = 0;
    }

    /// The OperatingMode, by which a period has its parity.
    pub(super) fn set_operating_mode(&mut self, mode: OperatingMode) {
        self.operating_mode = Some(mode);
    }

    /// Band Activity begins empty, and every period that has come stays hidden ('CL-057-03').
    pub(super) fn begin_empty(&mut self) {
        self.periods.clear();
        for period in &mut self.come {
            period.hidden = true;
        }
    }

    /// Keeps the item as far as it is shown later, and gives it with its source.
    pub(super) fn item(&mut self, item: StationItem) -> SourcedItem {
        let counted = matches!(
            item,
            StationItem::DecodedMessage(_)
                | StationItem::RankedMessage(_)
                | StationItem::RankedList(_)
        );
        if counted {
            // The first source has begun, also where its NewSource is not given.
            self.source = self.source.max(1);
        }
        let (period_source, hidden) = match &item {
            StationItem::RankedList(list) => {
                let period = self.comes(list.period_decoded.period_start_ms, Some(list));
                (period.source, period.hidden)
            }
            _ => (self.source, false),
        };
        let sourced = SourcedItem {
            source: counted.then_some(self.source),
            hidden,
            item,
        };
        match &sourced.item {
            StationItem::DecodedMessage(message) if message.for_rx_frequency => self.row(&sourced),
            StationItem::SentMessage(_) => self.row(&sourced),
            StationItem::RankedMessage(ranked) => self.ranked(ranked, &sourced),
            StationItem::RankedList(list) => self.list(list, &sourced, period_source),
            _ => {}
        }
        sourced
    }

    /// Takes in that something of the period has come, its RankedList or, without one, a
    /// RankedMessage by itself, and gives the period it is of.
    fn comes(&mut self, start_ms: i64, list: Option<&RankedList>) -> &Come {
        let source = self.source;
        // Ranking gives the latest RankedList again, without its RankedMessages once the source it
        // was heard in has ended.
        let is_empty = list.is_some_and(|list| list.ranked_messages.is_empty());
        // The source that counts is the latest, so its own period comes before those of earlier ones.
        let known = self.come.iter().rposition(|period| {
            period.start_ms == start_ms && (period.source == source || (is_empty && period.listed))
        });
        let at = known.unwrap_or_else(|| {
            if self.come.len() == PERIODS_REMEMBERED {
                self.come.pop_front();
            }
            self.come.push_back(Come {
                source,
                start_ms,
                listed: false,
                hidden: false,
            });
            self.come.len() - 1
        });
        let period = &mut self.come[at];
        period.listed |= list.is_some();
        period
    }

    fn row(&mut self, row: &SourcedItem) {
        if self.rows.len() == AT_OPENING {
            self.rows.pop_front();
        }
        self.rows.push_back(row.clone());
    }

    fn ranked(&mut self, message: &RankedMessage, item: &SourcedItem) {
        let key = self.hold(message, item.clone(), true);
        let start_ms = message.decoded_message.period_start_ms;
        if self.comes(start_ms, None).hidden {
            return;
        }
        let source = self.source;
        let known = self
            .periods
            .iter()
            .position(|p| p.source == source && p.start_ms == start_ms);
        let at = known.unwrap_or_else(|| {
            // One period at a time waits for its RankedList.
            self.periods.retain(|period| period.list.is_some());
            self.periods.push(Period {
                source,
                start_ms,
                ranked: Vec::new(),
                list: None,
                transmit: false,
            });
            self.periods.len() - 1
        });
        let period = &mut self.periods[at];
        if !period.ranked.contains(&key) {
            period.ranked.push(key);
        }
    }

    /// Keeps the RankedList with the period of its start and `period_source`.
    fn list(&mut self, list: &RankedList, item: &SourcedItem, period_source: u64) {
        for message in &list.ranked_messages {
            let alone = SourcedItem {
                source: item.source,
                hidden: false,
                item: StationItem::RankedMessage(Box::new(message.clone())),
            };
            self.hold(message, alone, false);
        }
        if item.hidden {
            return;
        }
        let start_ms = list.period_decoded.period_start_ms;
        let known = self
            .periods
            .iter()
            .position(|period| period.source == period_source && period.start_ms == start_ms);
        if let Some(before) = known.and_then(|at| self.periods[at].list.as_mut()) {
            *before = with_rows_of(before, item);
            return;
        }
        let ranked = known.map_or_else(Vec::new, |at| self.periods.remove(at).ranked);
        let parity = self.parity(start_ms);
        let length_ms = self.period_ms();
        self.periods.retain(|shown| {
            let shown_parity = shown.start_ms.div_euclid(length_ms).rem_euclid(2);
            shown.list.is_none() || (shown_parity != parity && !shown.transmit)
        });
        let come = Period {
            source: period_source,
            start_ms,
            ranked,
            list: Some(item.clone()),
            transmit: list.period_decoded.transmit_period,
        };
        // A later period whose RankedMessages have begun to come stays the latest.
        let waits = self.periods.iter().position(|period| period.list.is_none());
        self.periods
            .insert(waits.unwrap_or(self.periods.len()), come);
    }

    /// OperatingModeFigures: 15 s in FT8 and 7.5 s in FT4.
    fn period_ms(&self) -> i64 {
        match self.operating_mode {
            Some(OperatingMode::Ft4) => 7_500,
            Some(OperatingMode::Ft8) | None => 15_000,
        }
    }

    fn parity(&self, start_ms: i64) -> i64 {
        start_ms.div_euclid(self.period_ms()).rem_euclid(2)
    }

    fn hold(
        &mut self,
        message: &RankedMessage,
        item: SourcedItem,
        by_itself: bool,
    ) -> RankedMessageRef {
        let key = RankedMessageRef {
            source: self.source,
            message_number: message.decoded_message.message_number,
            dxpedition_addressee: message.dxpedition_addressee,
        };
        self.next_number = self.next_number.max(key.message_number as usize + 1);
        let by_itself = if by_itself {
            Some(item.clone())
        } else {
            self.ranked.remove(&key).and_then(|held| held.by_itself)
        };
        self.ranked.insert(key, Ranked { item, by_itself });
        if self.ranked.len() > RANKED_HELD {
            self.let_go();
        }
        key
    }

    fn let_go(&mut self) {
        let periods = self.periods.iter().flat_map(|period| &period.ranked);
        let rows = self.rows.iter().flat_map(|row| self.ranked_of(row));
        let shown: HashSet<RankedMessageRef> = periods.copied().chain(rows).collect();
        let (source, next_number) = (self.source, self.next_number);
        self.ranked.retain(|key, _| {
            shown.contains(key)
                || (key.source == source
                    && key.message_number as usize + MAXIMUM_KEPT >= next_number)
        });
    }

    /// The RankedMessages of a row that came by themselves.
    fn ranked_of(&self, row: &SourcedItem) -> Vec<RankedMessageRef> {
        use wsjt_rust_ranking::DXpeditionAddressee::{FirstCallsign, SecondCallsign};
        let (Some(source), StationItem::DecodedMessage(message)) = (row.source, &row.item) else {
            return Vec::new();
        };
        [None, Some(FirstCallsign), Some(SecondCallsign)]
            .into_iter()
            .map(|dxpedition_addressee| RankedMessageRef {
                source,
                message_number: message.message_number,
                dxpedition_addressee,
            })
            .filter(|key| self.by_itself(key).is_some())
            .collect()
    }

    /// The RankedMessage of the key as ranking gave it last by itself.
    fn by_itself(&self, key: &RankedMessageRef) -> Option<&SourcedItem> {
        self.ranked.get(key)?.by_itself.as_ref()
    }

    /// StationUI::shown, its items.
    pub(super) fn shown(&self) -> Vec<&SourcedItem> {
        let mut given = HashSet::new();
        let mut items = Vec::new();
        for period in &self.periods {
            for key in &period.ranked {
                if let Some(ranked) = self.by_itself(key).filter(|_| given.insert(*key)) {
                    items.push(ranked);
                }
            }
            items.extend(&period.list);
        }
        for row in &self.rows {
            items.push(row);
            for key in self.ranked_of(row) {
                if let Some(ranked) = self.by_itself(&key).filter(|_| given.insert(key)) {
                    items.push(ranked);
                }
            }
        }
        items
    }

    pub(super) fn ranked_message(&self, named: RankedMessageRef) -> Option<&RankedMessage> {
        if named.source != self.source {
            return None;
        }
        match &self.ranked.get(&named)?.item.item {
            StationItem::RankedMessage(message) => Some(message),
            _ => None,
        }
    }
}

/// The latest RankedList of a period; where it came without a RankedMessage, with those of the one
/// kept before and their source, by which a page finds their rows.
fn with_rows_of(before: &SourcedItem, latest: &SourcedItem) -> SourcedItem {
    let mut kept = latest.clone();
    if let (StationItem::RankedList(before_list), StationItem::RankedList(list)) =
        (&before.item, &mut kept.item)
    {
        if list.ranked_messages.is_empty() && !before_list.ranked_messages.is_empty() {
            list.ranked_messages = before_list.ranked_messages.clone();
            kept.source = before.source;
        }
    }
    kept
}

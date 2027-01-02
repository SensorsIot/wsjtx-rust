//! What one socket sends and when ('CL-003-02', WsjtRustShack::SocketProtocol): the opening, then
//! each change at its pace. It reads no clock and sends nothing itself.

use std::collections::VecDeque;
use std::sync::Arc;

use wsjt_rust_settings::{Json, StationLetter};
use wsjt_rust_ui::{Features, ShackValueName, StationItemName, StationValueName};

use super::UiChange;
use crate::limits::socket_protocol::{
    COUNTDOWN_THIN_MS, DETAIL_RECENT_ROWS, EVENT_DELAY_MS, HEARTBEAT_MS, SILENT_MS, THIN_ROW_MS,
    TICK_DETAIL_MS, TICK_THIN_MS,
};
use crate::socket::{
    names_in, ServerMessage, SettingsSection, SpectrumDetail, CONTEST_NAMES, STRATEGY_NAMES,
};

const SHACK_CLOSING: &str = ShackValueName::ShackClosing.as_str();
const CURRENT_TIME: &str = ShackValueName::CurrentTimeMs.as_str();
const PERIOD_GONE: &str = StationValueName::PeriodGonePct.as_str();
const COUNTDOWN: &str = StationValueName::TuneRemainingSeconds.as_str();
const THIN_ROW: &str = StationItemName::SpectrumRow.as_str();
const DETAILED_ROW: &str = StationItemName::DetailedSpectrumRow.as_str();

/// A change in the form the socket gives it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shown {
    /// A value, of the ShackUI where there is no OwnStation.
    Value(Option<StationLetter>, &'static str, Json),
    /// A value of the ShackUI given with a tab of Settings.
    OfTab(SettingsSection, &'static str, Json),
    Item(StationLetter, &'static str, Features),
    OwnStation(StationLetter, bool),
}

impl Shown {
    /// What the socket gives of a change: it, and the value the link makes of it.
    pub(crate) fn of(change: &UiChange) -> impl Iterator<Item = Shown> {
        let mut made = None;
        let shown = match change {
            UiChange::ShackValue(value) => {
                made = names_in(value).map(|(name, names)| Shown::Value(None, name, names));
                let name = value.name();
                match SettingsSection::of(name) {
                    Some(section) => Shown::OfTab(section, name.as_str(), value.json()),
                    None => Shown::Value(None, name.as_str(), value.json()),
                }
            }
            UiChange::StationValue(own_station, value) => {
                Shown::Value(Some(*own_station), value.name().as_str(), value.json())
            }
            UiChange::StationItem(own_station, item) => {
                Shown::Item(*own_station, item.item.name().as_str(), item.json())
            }
            UiChange::OwnStation(own_station, is_there) => {
                Shown::OwnStation(*own_station, *is_there)
            }
        };
        std::iter::once(shown).chain(made)
    }
}

/// What the socket does next.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Next {
    Message(ServerMessage),
    /// The heartbeat, with a ping.
    Heartbeat,
    /// The socket answered no ping for silentMs: it is closed in place of this heartbeat.
    Silent,
}

/// The feed of one socket. A time is the passed time in ms.
pub(crate) struct PageFeed {
    opening: VecDeque<ServerMessage>,
    /// When the opening was whole; absent before.
    opened: Option<i64>,
    heartbeat_at: i64,
    /// When the last ping was answered; before the first answer, the opening.
    answered_at: i64,
    ping_waits: bool,
    ticked_at: i64,
    replies: VecDeque<ServerMessage>,
    /// The items, and where an OwnStation has ended, in their order.
    items: VecDeque<ServerMessage>,
    current_time_ms: Option<i64>,
    shack: Gathered,
    /// The latest of each value given with a tab of Settings.
    of_tabs: Vec<(SettingsSection, &'static str, Json)>,
    /// The tab the page has open; none at the opening.
    open_tab: Option<SettingsSection>,
    /// The names the link made last: a change of their list that leaves them does not go.
    made_names: Vec<(&'static str, Json)>,
    own_stations: Vec<StationFeed>,
    /// Which OwnStation's rows go first, so that no OwnStation's rows hold up another's.
    rows_from: usize,
    /// The shack has ended: that it closes waits for no pace.
    shack_ended: bool,
    /// The message that is going out tells that the shack closes.
    tells_closing: bool,
}

struct StationFeed {
    letter: StationLetter,
    detail: SpectrumDetail,
    values: Gathered,
    period_gone_pct: Option<i64>,
    /// At thin the latest row, at detail those that wait.
    rows: VecDeque<Features>,
    thin_row_at: Option<i64>,
}

/// The changed values of one UI that wait to go.
#[derive(Default)]
struct Gathered {
    changed: Vec<(&'static str, Json)>,
    sent_at: Option<i64>,
    countdown_at: Option<i64>,
}

impl Gathered {
    fn change(&mut self, name: &'static str, value: Json) {
        match self.changed.iter_mut().find(|(given, _)| *given == name) {
            Some((_, waiting)) => *waiting = value,
            None => self.changed.push((name, value)),
        }
    }

    /// Whether it waits to go that the shack closes.
    fn has_closing(&self) -> bool {
        self.changed.iter().any(is_closing)
    }

    /// That the shack closes, alone and whatever the pace; what else waits keeps it.
    fn take_closing(&mut self, now: i64) -> Option<(&'static str, Json)> {
        let at = self.changed.iter().position(is_closing)?;
        self.sent_at = Some(now);
        Some(self.changed.remove(at))
    }

    /// The values to send now. `thin`: the Tune's seconds alone go at the pace of a thin link.
    fn due(&mut self, now: i64, thin: bool) -> Option<Vec<(&'static str, Json)>> {
        if self.changed.is_empty() || !passed(self.sent_at, now, EVENT_DELAY_MS) {
            return None;
        }
        let countdown = self.changed.iter().any(|(name, _)| *name == COUNTDOWN);
        let alone = countdown && self.changed.len() == 1;
        if alone && thin && !passed(self.countdown_at, now, COUNTDOWN_THIN_MS) {
            return None;
        }
        self.sent_at = Some(now);
        if countdown {
            self.countdown_at = Some(now);
        }
        Some(std::mem::take(&mut self.changed))
    }
}

fn is_closing((name, value): &(&'static str, Json)) -> bool {
    *name == SHACK_CLOSING && *value == Json::Bool(true)
}

/// Whether the message tells that the shack closes.
fn tells_closing(message: &ServerMessage) -> bool {
    matches!(message, ServerMessage::Values { own_station: None, values }
        if values.iter().any(is_closing))
}

/// Whether the time since the last one, if any, has passed.
fn passed(last: Option<i64>, now: i64, ms: i64) -> bool {
    last.is_none_or(|last| now - last >= ms)
}

impl PageFeed {
    /// The feed of a socket that opens, with what the UIs show now.
    pub(crate) fn new(version: &str, build: &str, shown: Vec<Shown>) -> Self {
        let mut feed = PageFeed {
            opening: VecDeque::new(),
            opened: None,
            heartbeat_at: 0,
            answered_at: 0,
            ping_waits: false,
            ticked_at: 0,
            replies: VecDeque::new(),
            items: VecDeque::new(),
            current_time_ms: None,
            shack: Gathered::default(),
            of_tabs: Vec::new(),
            open_tab: None,
            made_names: Vec::new(),
            own_stations: Vec::new(),
            rows_from: 0,
            shack_ended: false,
            tells_closing: false,
        };
        let mut values: Vec<(Option<StationLetter>, Vec<_>)> = vec![(None, Vec::new())];
        let mut items = Vec::new();
        for shown in shown {
            match shown {
                Shown::OfTab(section, name, value) => feed.keep_of_tab(section, name, value),
                Shown::Value(own_station, name, value) => {
                    feed.keep_for_tick(own_station, name, &value);
                    feed.are_same_names(name, &value);
                    if let Some(letter) = own_station {
                        feed.own_station(letter);
                    }
                    match values.iter_mut().find(|(of, _)| *of == own_station) {
                        Some((_, values)) => values.push((name, value)),
                        None => values.push((own_station, vec![(name, value)])),
                    }
                }
                Shown::Item(own_station, name, item) => {
                    feed.own_station(own_station);
                    // Every socket starts without a row.
                    if name != THIN_ROW && name != DETAILED_ROW {
                        items.push(ServerMessage::Item {
                            own_station,
                            name,
                            item,
                        });
                    }
                }
                Shown::OwnStation(letter, is_there) => feed.change_station(letter, is_there),
            }
        }
        feed.opening.push_back(ServerMessage::StationStatus {
            version: version.to_owned(),
            build: build.to_owned(),
        });
        feed.opening.extend(
            values
                .into_iter()
                .filter(|(_, values)| !values.is_empty())
                .map(|(own_station, values)| ServerMessage::Values {
                    own_station,
                    values,
                }),
        );
        feed.opening.extend(items);
        feed.opening.push_back(ServerMessage::Whole);
        feed
    }

    /// Whether the change is a row this socket does not get, which need not be written as JSON.
    pub(crate) fn passes_over(&self, change: &Arc<UiChange>) -> bool {
        match &**change {
            UiChange::StationItem(own_station, item) => {
                let name = item.item.name().as_str();
                (name == THIN_ROW || name == DETAILED_ROW) && !self.takes_row(*own_station, name)
            }
            _ => false,
        }
    }

    fn takes_row(&self, own_station: StationLetter, name: &str) -> bool {
        let detail = self
            .own_stations
            .iter()
            .find(|feed| feed.letter == own_station)
            .map_or(SpectrumDetail::Off, |feed| feed.detail);
        match detail {
            SpectrumDetail::Off => false,
            SpectrumDetail::Thin => name == THIN_ROW,
            SpectrumDetail::Detail => name == DETAILED_ROW,
        }
    }

    /// Takes a change of what the UIs show.
    pub(crate) fn change(&mut self, shown: Shown) {
        match shown {
            Shown::OfTab(section, name, value) => {
                if self.open_tab == Some(section) {
                    self.shack.change(name, value.clone());
                }
                self.keep_of_tab(section, name, value);
            }
            Shown::Value(own_station, name, value) => {
                if self.keep_for_tick(own_station, name, &value)
                    || self.are_same_names(name, &value)
                {
                    return;
                }
                match own_station {
                    None => self.shack.change(name, value),
                    Some(letter) => self.own_station(letter).values.change(name, value),
                }
            }
            Shown::Item(own_station, name, item) if name == THIN_ROW || name == DETAILED_ROW => {
                if self.takes_row(own_station, name) {
                    let most = if name == THIN_ROW {
                        1
                    } else {
                        DETAIL_RECENT_ROWS
                    };
                    let rows = &mut self.own_station(own_station).rows;
                    rows.push_back(item);
                    if rows.len() > most {
                        rows.pop_front();
                    }
                }
            }
            Shown::Item(own_station, name, item) => self.items.push_back(ServerMessage::Item {
                own_station,
                name,
                item,
            }),
            Shown::OwnStation(letter, is_there) => self.change_station(letter, is_there),
        }
    }

    /// At DETAIL_RECENT_ROWS, one more detailed row would drop the oldest.
    pub(crate) fn detail_rows_full(&self) -> bool {
        self.own_stations.iter().any(|feed| {
            feed.detail == SpectrumDetail::Detail && feed.rows.len() >= DETAIL_RECENT_ROWS
        })
    }

    /// Sets how much of an OwnStation's waterfall goes, and answers it.
    pub(crate) fn subscribe(
        &mut self,
        id: u64,
        own_station: StationLetter,
        spectrum: SpectrumDetail,
    ) {
        let feed = self.own_station(own_station);
        if feed.detail != spectrum {
            feed.detail = spectrum;
            feed.rows.clear();
        }
        self.reply(ServerMessage::SpectrumSubscription {
            id,
            own_station,
            spectrum,
        });
    }

    /// Opens a tab of Settings in place of the one before, or closes it, and answers it: a tab
    /// opened with its values whole, which is ahead of what waits to go of them.
    pub(crate) fn open_tab(&mut self, id: u64, tab: Option<SettingsSection>) {
        self.open_tab = tab;
        let of_tabs = &self.of_tabs;
        let of_a_tab = |name| of_tabs.iter().any(|(_, kept, _)| *kept == name);
        self.shack.changed.retain(|(name, _)| !of_a_tab(*name));
        let tab = tab.map(|tab| {
            let values = of_tabs.iter().filter(|(section, ..)| *section == tab);
            let values = values.map(|(_, name, value)| (*name, value.clone()));
            (tab, values.collect())
        });
        self.reply(ServerMessage::SettingsSubscription { id, tab });
    }

    pub(crate) fn reply(&mut self, message: ServerMessage) {
        self.replies.push_back(message);
    }

    /// The shack has ended: where it closed, the page is told so ahead of all but the opening.
    pub(crate) fn shack_ended(&mut self) {
        self.shack_ended = true;
    }

    /// Whether the page is still to be told that the shack closes, of what the feed has taken.
    pub(crate) fn owes_closing(&self) -> bool {
        self.tells_closing || self.shack.has_closing() || self.opening.iter().any(tells_closing)
    }

    /// A message was going out for this time, in which nothing else could: it counts as no silence.
    pub(crate) fn went_out(&mut self, since: i64, now: i64) {
        self.tells_closing = false;
        let silent = (since - self.answered_at).max(0);
        self.answered_at = now - silent;
    }

    /// The page answered a ping.
    pub(crate) fn ping_answered(&mut self, now: i64) {
        self.ping_waits = false;
        self.answered_at = now;
    }

    /// What goes now, if anything. `current_time` is read where the UIs have given none.
    pub(crate) fn next(&mut self, now: i64, current_time: impl FnOnce() -> i64) -> Option<Next> {
        let next = self.next_due(now, current_time);
        self.tells_closing |=
            matches!(&next, Some(Next::Message(message)) if tells_closing(message));
        next
    }

    fn next_due(&mut self, now: i64, current_time: impl FnOnce() -> i64) -> Option<Next> {
        if let Some(message) = self.opening.pop_front() {
            if self.opening.is_empty() {
                self.opened = Some(now);
                self.heartbeat_at = now;
                self.answered_at = now;
                self.ticked_at = now;
            }
            return Some(Next::Message(message));
        }
        if self.shack_ended {
            if let Some(closing) = self.shack.take_closing(now) {
                return Some(Next::Message(ServerMessage::Values {
                    own_station: None,
                    values: vec![closing],
                }));
            }
        }
        if now - self.heartbeat_at >= HEARTBEAT_MS {
            if self.ping_waits && now - self.answered_at >= SILENT_MS {
                return Some(Next::Silent);
            }
            self.heartbeat_at = now;
            self.ping_waits = true;
            return Some(Next::Heartbeat);
        }
        self.replies
            .pop_front()
            .or_else(|| self.items.pop_front())
            .or_else(|| self.values(now))
            .or_else(|| self.tick(now, current_time))
            .or_else(|| self.row(now))
            .map(Next::Message)
    }

    fn values(&mut self, now: i64) -> Option<ServerMessage> {
        if let Some(values) = self.shack.due(now, false) {
            return Some(ServerMessage::Values {
                own_station: None,
                values,
            });
        }
        self.own_stations.iter_mut().find_map(|feed| {
            let thin = feed.detail != SpectrumDetail::Detail;
            let values = feed.values.due(now, thin)?;
            Some(ServerMessage::Values {
                own_station: Some(feed.letter),
                values,
            })
        })
    }

    /// The tick of every OwnStation that has it due, on one grid from the opening on, so that those
    /// due together go in one message.
    fn tick(&mut self, now: i64, current_time: impl FnOnce() -> i64) -> Option<ServerMessage> {
        let opened = self.opened?;
        let last = self.ticked_at;
        let due = |every: i64| (now - opened) / every > (last - opened) / every;
        let (detail_due, thin_due) = (due(TICK_DETAIL_MS), due(TICK_THIN_MS));
        if !detail_due {
            return None;
        }
        self.ticked_at = now;
        let is_due = |feed: &&StationFeed| thin_due || feed.detail == SpectrumDetail::Detail;
        let own_stations = self.own_stations.iter().filter(is_due);
        if !thin_due && own_stations.clone().next().is_none() {
            return None;
        }
        let period_gone_pct = own_stations
            .filter_map(|feed| Some((feed.letter, feed.period_gone_pct?)))
            .collect();
        Some(ServerMessage::StationTick {
            current_time_ms: self.current_time_ms.unwrap_or_else(current_time),
            period_gone_pct,
        })
    }

    fn row(&mut self, now: i64) -> Option<ServerMessage> {
        let count = self.own_stations.len();
        (0..count).find_map(|step| {
            let at = (self.rows_from + step) % count;
            let feed = &mut self.own_stations[at];
            let thin = feed.detail == SpectrumDetail::Thin;
            if thin && !passed(feed.thin_row_at, now, THIN_ROW_MS) {
                return None;
            }
            let item = feed.rows.pop_front()?;
            if thin {
                feed.thin_row_at = Some(now);
            }
            self.rows_from = at + 1;
            Some(ServerMessage::Item {
                own_station: feed.letter,
                name: if thin { THIN_ROW } else { DETAILED_ROW },
                item,
            })
        })
    }

    fn keep_of_tab(&mut self, section: SettingsSection, name: &'static str, value: Json) {
        match self.of_tabs.iter_mut().find(|(_, kept, _)| *kept == name) {
            Some((.., kept)) => *kept = value,
            None => self.of_tabs.push((section, name, value)),
        }
    }

    /// Whether the value is one of names the link makes and is as it was made last.
    fn are_same_names(&mut self, name: &'static str, value: &Json) -> bool {
        if name != STRATEGY_NAMES && name != CONTEST_NAMES {
            return false;
        }
        match self.made_names.iter_mut().find(|(kept, _)| *kept == name) {
            Some((_, kept)) if kept == value => return true,
            Some((_, kept)) => *kept = value.clone(),
            None => self.made_names.push((name, value.clone())),
        }
        false
    }

    /// Keeps the two values that change all the time; they go in `station.tick` alone.
    fn keep_for_tick(
        &mut self,
        own_station: Option<StationLetter>,
        name: &'static str,
        value: &Json,
    ) -> bool {
        let number = match value {
            Json::Number(number) => number.parse().ok(),
            _ => None,
        };
        match own_station {
            None if name == CURRENT_TIME => self.current_time_ms = number,
            Some(letter) if name == PERIOD_GONE => {
                self.own_station(letter).period_gone_pct = number
            }
            _ => return false,
        }
        true
    }

    fn change_station(&mut self, letter: StationLetter, is_there: bool) {
        if is_there {
            self.own_station(letter);
        } else {
            // What waits of an OwnStation that has ended would show it again.
            self.own_stations.retain(|feed| feed.letter != letter);
            self.items.retain(|message| match message {
                ServerMessage::Item { own_station, .. }
                | ServerMessage::StationEnded(own_station) => *own_station != letter,
                _ => true,
            });
            // Its letter can be another's before the page learns of it by a value.
            self.items.push_back(ServerMessage::StationEnded(letter));
        }
    }

    fn own_station(&mut self, letter: StationLetter) -> &mut StationFeed {
        let at = match self
            .own_stations
            .iter()
            .position(|feed| feed.letter == letter)
        {
            Some(at) => at,
            None => {
                self.own_stations.push(StationFeed {
                    letter,
                    detail: SpectrumDetail::Off,
                    values: Gathered::default(),
                    period_gone_pct: None,
                    rows: VecDeque::new(),
                    thin_row_at: None,
                });
                self.own_stations.len() - 1
            }
        };
        &mut self.own_stations[at]
    }
}

//! What stays of the OtherStations beside the QSO in progress: the unlogged QSOs that go on
//! ('CL-010-34'), which QSOs are logged, and of each OtherStation whether it waits for an answer
//! ('CL-010-55') and what has been counted for it ('CL-010-44').

use std::collections::BTreeMap;

use wsjt_rust_bandpicture::DecodedMessage;
use wsjt_rust_ranking::RankingLimits;
use wsjt_rust_settings::{Activity, OperatingModeProperties};

use crate::active::{Active, Step};
use crate::counts::Counts;
use crate::limits::unlogged_qso_limits;
use crate::messages::Number;
use crate::port::WaitingCaller;

const MS_PER_MINUTE: i64 = 60_000;

/// What a start must have alike with a kept QSO for it to go on.
#[derive(Debug, Clone, PartialEq)]
pub struct Alike {
    pub other_callsign: String,
    pub band: String,
    pub operating_mode: &'static OperatingModeProperties,
    pub activity: Activity,
    /// The selected contest's id and the moment of its selection; None: none is selected.
    pub contest: Option<(String, Option<String>)>,
}

fn is_kept_at(ended_ms: i64, now_ms: i64) -> bool {
    now_ms - ended_ms <= unlogged_qso_limits::KEPT_MINUTES * MS_PER_MINUTE
}

#[derive(Debug, Clone)]
struct Unlogged {
    alike: Alike,
    qso: Active,
    ended_ms: i64,
}

/// WSJT-X keeps reports for one DX call and resets the start on Tx1. Keep several
/// full callsigns briefly so going back to one OtherStation cannot borrow another's reports.
#[derive(Debug, Clone, Default)]
pub struct UnloggedQSOs(Vec<Unlogged>);

impl UnloggedQSOs {
    /// Keeps a QSO that ends unlogged, in place of the one kept before it.
    pub fn keep(&mut self, alike: Alike, qso: Active, now_ms: i64) {
        self.0
            .retain(|kept| is_kept_at(kept.ended_ms, now_ms) && kept.alike != alike);
        self.0.push(Unlogged {
            alike,
            qso,
            ended_ms: now_ms,
        });
    }

    /// The QSO that can go on.
    pub fn get(&self, alike: &Alike, now_ms: i64) -> Option<&Active> {
        self.0
            .iter()
            .find(|kept| kept.alike == *alike && is_kept_at(kept.ended_ms, now_ms))
            .map(|kept| &kept.qso)
    }

    /// The same, for a message of its OtherStation that comes meanwhile.
    pub fn get_mut(&mut self, alike: &Alike, now_ms: i64) -> Option<&mut Active> {
        self.0
            .iter_mut()
            .find(|kept| kept.alike == *alike && is_kept_at(kept.ended_ms, now_ms))
            .map(|kept| &mut kept.qso)
    }

    /// Gives the QSO that goes on, or drops the one a completed QSO leaves behind.
    pub fn take(&mut self, alike: &Alike, now_ms: i64) -> Option<Active> {
        let place = self.0.iter().position(|kept| kept.alike == *alike)?;
        let kept = self.0.remove(place);
        is_kept_at(kept.ended_ms, now_ms).then_some(kept.qso)
    }
}

/// The logged QSOs to which the R and report, RR73, RRR and 73 of their OtherStation still belong
/// ('CL-010-34').
#[derive(Debug, Default)]
pub struct LoggedQSOs(Vec<Alike>);

impl LoggedQSOs {
    pub fn add(&mut self, alike: Alike) {
        if !self.has(&alike) {
            self.0.push(alike);
        }
    }

    pub fn has(&self, alike: &Alike) -> bool {
        self.0.contains(alike)
    }

    /// The shack has sent him a SignalReport or QSO exchange in a new QSO.
    pub fn remove(&mut self, alike: &Alike) {
        self.0.retain(|logged| logged != alike);
    }
}

/// Where the shack is heard and called: a change ends the waiting of everybody.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub own_callsign: String,
    pub band: String,
    pub operating_mode: &'static OperatingModeProperties,
}

/// What a decoded message of an OtherStation means for its waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// To the shack, with the answer it asks for; None: none.
    Shack(Option<Step>),
    Another,
    /// A CQ, QRZ or DE.
    Everybody,
}

impl Heard {
    /// Of several messages of one period the one with the highest counts.
    fn progress(self) -> u8 {
        match self {
            Self::Shack(Some(step)) => step.progress(),
            Self::Shack(None) => u8::MAX,
            Self::Another | Self::Everybody => 0,
        }
    }
}

/// The counts of an OtherStation that is not the QSO's.
#[derive(Debug, Clone)]
pub struct LeftCounts {
    pub counts: Counts,
    /// His QSO is complete, and he may repeat ('CL-010-45').
    pub is_complete: bool,
}

impl LeftCounts {
    /// Whether they go on at a call that Auto or the QSO makes: he has asked for nothing but the last
    /// message sent to him. `to_shack`: he is called on a message to the shack.
    pub fn go_on_at(&self, number: Number, to_shack: bool) -> bool {
        if to_shack {
            self.counts.newest_sent().is_none_or(|sent| sent == number)
        } else {
            !self.is_complete
        }
    }
}

/// The message by which an OtherStation waits.
#[derive(Debug, Clone)]
struct Call {
    message: DecodedMessage,
    answer: Step,
}

/// After the giving up or the halt of his QSO.
#[derive(Debug, Clone, Copy)]
struct Exclusion {
    /// The newest period known then: no message up to it makes him wait.
    after_ms: i64,
    until_ms: i64,
    /// The answer his last message to the shack asked for; None: none.
    asked: Option<Step>,
}

#[derive(Debug, Default)]
struct OtherStation {
    /// His newest message; of one period the furthest to the shack.
    last: Option<(DecodedMessage, Heard)>,
    /// The period and the kind of his newest message to the shack.
    to_shack: Option<(i64, Heard)>,
    call: Option<Call>,
    exclusion: Option<Exclusion>,
    left: Option<LeftCounts>,
}

/// The OtherStations heard at the present place.
#[derive(Debug, Default)]
pub struct OtherStations {
    place: Option<Place>,
    by_callsign: BTreeMap<String, OtherStation>,
}

impl OtherStations {
    /// Takes the present place; None: its band is unknown, which is no change.
    pub fn follow(&mut self, place: Option<Place>) {
        let Some(place) = place else {
            return;
        };
        if self.place.as_ref().is_some_and(|known| *known != place) {
            self.by_callsign.clear();
        }
        self.place = Some(place);
    }

    pub fn clear(&mut self) {
        self.by_callsign.clear();
    }

    /// Takes a decoded message of an OtherStation. The same one a second time changes nothing.
    pub fn heard(&mut self, callsign: &str, message: &DecodedMessage, heard: Heard) {
        let other_station = self.of(callsign);
        let period_ms = message.period_start_ms;
        let is_newer = other_station.last.as_ref().is_none_or(|(last, before)| {
            (last.period_start_ms, before.progress()) < (period_ms, heard.progress())
        });
        if is_newer {
            other_station.last = Some((message.clone(), heard));
        }
        match heard {
            Heard::Shack(answer) => {
                let is_newer = other_station.to_shack.is_none_or(|(before_ms, before)| {
                    (before_ms, before.progress()) < (period_ms, heard.progress())
                });
                if is_newer {
                    other_station.to_shack = Some((period_ms, heard));
                    other_station.call = answer
                        .filter(|answer| other_station.lets_wait(period_ms, *answer))
                        .map(|answer| Call {
                            message: message.clone(),
                            answer,
                        });
                }
            }
            Heard::Another => {
                other_station
                    .call
                    .take_if(|call| call.message.period_start_ms < period_ms);
            }
            Heard::Everybody => {}
        }
    }

    /// The message that decides the answer to an OtherStation chosen by `given` ('CL-010-01'): the
    /// one he waits with, else his last one.
    pub fn deciding_message<'a>(
        &'a self,
        callsign: &str,
        given: &'a DecodedMessage,
    ) -> &'a DecodedMessage {
        let Some(other_station) = self.by_callsign.get(callsign) else {
            return given;
        };
        if let Some(call) = &other_station.call {
            return &call.message;
        }
        match &other_station.last {
            Some((last, _)) if last.period_start_ms >= given.period_start_ms => last,
            _ => given,
        }
    }

    /// The message an OtherStation waits with.
    pub fn waiting_message(&self, callsign: &str) -> Option<&DecodedMessage> {
        let call = self.by_callsign.get(callsign)?.call.as_ref()?;
        Some(&call.message)
    }

    /// QSO::waitingCallers at `place`; `other`: the QSO's OtherStation.
    pub fn waiting_callers(
        &self,
        place: Option<&Place>,
        other: Option<&str>,
    ) -> Vec<WaitingCaller> {
        if place.is_some() && place != self.place.as_ref() {
            return Vec::new();
        }
        self.by_callsign
            .iter()
            .filter(|(callsign, _)| Some(callsign.as_str()) != other)
            .filter_map(|(callsign, other_station)| {
                Some(WaitingCaller {
                    callsign: callsign.clone(),
                    received_message: other_station.call.as_ref()?.message.clone(),
                })
            })
            .collect()
    }

    /// A message to an OtherStation goes on the air: he has his answer if it is the one he waits
    /// for.
    pub fn sent(&mut self, callsign: &str, number: Number) {
        if let Some(other_station) = self.by_callsign.get_mut(callsign) {
            other_station
                .call
                .take_if(|call| call.answer.message() == number);
        }
    }

    /// He has ended the exchange by a 73 that names nobody.
    pub fn signed_off(&mut self, callsign: &str) {
        self.of(callsign).call = None;
    }

    /// He is called: what shut him out is over.
    pub fn called(&mut self, callsign: &str) {
        self.of(callsign).exclusion = None;
    }

    /// He is given up at the limit or halted ('CL-010-55').
    pub fn exclude(&mut self, callsign: &str, newest_period_ms: i64) {
        let other_station = self.of(callsign);
        other_station.call = None;
        other_station.left = None;
        other_station.exclusion = Some(Exclusion {
            after_ms: newest_period_ms,
            until_ms: newest_period_ms + RankingLimits::RETRY_PAUSE_MINUTES * MS_PER_MINUTE,
            asked: other_station.to_shack.and_then(|(_, heard)| match heard {
                Heard::Shack(answer) => answer,
                Heard::Another | Heard::Everybody => None,
            }),
        });
    }

    pub fn leave_counts(&mut self, callsign: &str, left: LeftCounts) {
        self.of(callsign).left = Some(left);
    }

    pub fn take_counts(&mut self, callsign: &str) -> Option<LeftCounts> {
        self.by_callsign.get_mut(callsign)?.left.take()
    }

    /// The OtherStations to which a transmission started in this period while they were the QSO's.
    pub fn left_after(&self, sent_ms: i64) -> Vec<String> {
        self.by_callsign
            .iter()
            .filter(|(_, other_station)| {
                let left = other_station.left.as_ref();
                left.is_some_and(|left| left.counts.has_transmitted_in(sent_ms))
            })
            .map(|(callsign, _)| callsign.clone())
            .collect()
    }

    /// The counts of each OtherStation that has some, with its callsign.
    pub fn counts_left(&mut self) -> impl Iterator<Item = (&str, &mut Counts)> {
        self.by_callsign
            .iter_mut()
            .filter_map(|(callsign, other_station)| {
                Some((callsign.as_str(), &mut other_station.left.as_mut()?.counts))
            })
    }

    pub fn begin_counts_anew(&mut self) {
        for (_, counts) in self.counts_left() {
            counts.begin_anew();
        }
    }

    fn of(&mut self, callsign: &str) -> &mut OtherStation {
        self.by_callsign.entry(callsign.to_string()).or_default()
    }
}

impl OtherStation {
    /// Whether a message of this period that asks for `answer` makes him wait.
    fn lets_wait(&self, period_start_ms: i64, answer: Step) -> bool {
        self.exclusion.is_none_or(|exclusion| {
            period_start_ms > exclusion.after_ms
                && (period_start_ms >= exclusion.until_ms || exclusion.asked != Some(answer))
        })
    }
}

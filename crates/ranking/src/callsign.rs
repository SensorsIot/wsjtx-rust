//! What a decoded message names, and the rules of callsigns and entries ranking applies.

use crate::band_picture::{CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields};
use crate::geo::grid4;
use crate::qso::{Activity, QSOExchangeKind};
use crate::settings::OperatingMode;
use crate::types::{DXpeditionAddressee, RetryPause, WhyText};

/// Dropping these callsign parts keeps portable operation from creating a new WPX prefix.
const PREFIX_DROPPED_PARTS: [&str; 10] = ["P", "M", "MM", "AM", "A", "E", "J", "QRP", "B", "R"];

/// The longest entry of the ignore list and the wanted list (WantedEntry::pattern).
const ENTRY_MAX_CHARS: usize = 13;

/// The end of a message: RRR, RR73 or 73.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signoff {
    Rrr,
    Rr73,
    SeventyThree,
}

/// The QSO exchange of a message; `roger`: with R before it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Exchanged {
    #[default]
    Nothing,
    Grid {
        roger: bool,
    },
    Report {
        roger: bool,
    },
    /// That of the messages of a contest's activity.
    Contest {
        activity: Activity,
        roger: bool,
    },
}

/// The kinds of a message to the shack's callsign, by the classing of 'CL-010-02'.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageKind {
    /// Also a message of no other kind.
    Grid,
    Report,
    RogerReport,
    Rogers,
    SeventyThree,
}

/// How long ranking withholds the rank of the station of an ended QSO ('CL-097-15').
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Withheld {
    /// His retry pause, which ends then.
    UntilMs(i64),
    /// He was left as he began with another station.
    UntilFree,
}

/// A QSO with a station that has ended: how long his rank is withheld on its band and in its
/// OperatingMode, and what tells a call of his from a message of that QSO ('CL-097-02',
/// 'CL-097-15').
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EndedQSO {
    pub other_callsign: String,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    pub withheld: Withheld,
    /// The newest period at its end.
    pub newest_period_ms: i64,
    /// The kind of his newest message to the shack's callsign in it.
    pub last_kind: Option<MessageKind>,
}

impl EndedQSO {
    /// Whether a message of his of the period of `period_start_ms` is of that QSO still.
    pub(crate) fn has_period(&self, period_start_ms: i64) -> bool {
        period_start_ms <= self.newest_period_ms
    }

    /// His RetryPause; none where his rank is withheld until he is free.
    pub(crate) fn pause(&self) -> Option<RetryPause> {
        let Withheld::UntilMs(end_ms) = self.withheld else {
            return None;
        };
        Some(RetryPause {
            other_callsign: self.other_callsign.clone(),
            band: self.band.clone(),
            operating_mode: self.operating_mode,
            end_ms,
        })
    }

    /// Whether his rank is withheld no more in the period of `period_start_ms`, of which these
    /// are the messages.
    pub(crate) fn is_over(
        &self,
        period_start_ms: i64,
        period: &[&DecodedMessage],
        my_call: &str,
    ) -> bool {
        match self.withheld {
            Withheld::UntilMs(end_ms) => end_ms <= period_start_ms,
            Withheld::UntilFree => {
                !self.has_period(period_start_ms) && is_free(&self.other_callsign, period, my_call)
            }
        }
    }

    /// The why of the rank withheld.
    pub(crate) fn why(&self) -> &'static str {
        match self.withheld {
            Withheld::UntilMs(_) => WhyText::RETRY_PAUSE_TEXT,
            Withheld::UntilFree => WhyText::WORKS_ANOTHER_TEXT,
        }
    }
}

/// One decoded message as one RankedMessage reads it; a DXpedition message gives two.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct View {
    pub addressee: Option<DXpeditionAddressee>,
    /// The other station's callsign, in capitals.
    pub other: Option<String>,
    /// The callsign the message goes to, in capitals.
    pub first: Option<String>,
    /// Every callsign the fields name, in capitals.
    pub named: Vec<String>,
    pub cq: bool,
    pub cq_directive: Option<String>,
    pub signoff: Option<Signoff>,
    pub exchanged: Exchanged,
    /// The first four characters of the grid locator in the message.
    pub grid: Option<String>,
    /// The state or province of a QSO exchange.
    pub state: Option<String>,
}

impl View {
    /// The kind of the message under an activity.
    pub(crate) fn kind(&self, activity: Activity) -> MessageKind {
        match self.signoff {
            Some(Signoff::Rrr | Signoff::Rr73) => return MessageKind::Rogers,
            Some(Signoff::SeventyThree) => return MessageKind::SeventyThree,
            None => {}
        }
        let report = |roger: bool| {
            if roger {
                MessageKind::RogerReport
            } else {
                MessageKind::Report
            }
        };
        let exchanges_grids = matches!(
            activity,
            Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi
        );
        match self.exchanged {
            Exchanged::Report { roger } => report(roger),
            Exchanged::Grid { roger } if exchanges_grids => report(roger),
            Exchanged::Contest {
                activity: own,
                roger,
            } if own == activity => report(roger),
            Exchanged::Nothing | Exchanged::Grid { .. } | Exchanged::Contest { .. } => {
                MessageKind::Grid
            }
        }
    }

    /// The message goes to the shack's callsign.
    pub(crate) fn to(&self, my_call: &str) -> bool {
        self.first.as_deref() == Some(my_call)
    }

    /// An RR73 or a 73, with `rrr` also an RRR, to another callsign than the shack's.
    pub(crate) fn signoff_to_other(&self, my_call: &str, rrr: bool) -> bool {
        let signoff = match self.signoff {
            Some(Signoff::Rr73 | Signoff::SeventyThree) => true,
            Some(Signoff::Rrr) => rrr,
            None => false,
        };
        signoff && self.first.is_some() && !self.to(my_call)
    }
}

/// Whether a station works no other one by his messages of a period ('CL-097-15'): he calls CQ, or
/// he sends RR73 or 73 to another one than the shack and no other message to one. A station that
/// works several at once ends with one while he goes on with the next.
fn is_free(callsign: &str, period: &[&DecodedMessage], my_call: &str) -> bool {
    let views = period.iter().flat_map(|message| views(message));
    let his: Vec<View> = views
        .filter(|view| view.other.as_deref() == Some(callsign))
        .collect();
    // By the messages not to the shack: an unresolved callsign (<...>) is another station too.
    let to_others = his.iter().filter(|view| !view.cq && !view.to(my_call));
    let mut to_others = to_others.peekable();
    his.iter().any(|view| view.cq)
        || (to_others.peek().is_some()
            && to_others
                .all(|view| matches!(view.signoff, Some(Signoff::Rr73 | Signoff::SeventyThree))))
}

/// The views of a decoded message: one, or two for a DXpedition message, in the order of
/// their DXpeditionAddressee.
pub(crate) fn views(message: &DecodedMessage) -> Vec<View> {
    let Some(fields) = &message.fields else {
        return vec![View::default()];
    };
    let content_signoff = signoff_word(message.content.split_whitespace().last());
    match fields {
        // WSJT-X DisplayText searches the line for our callsign, even in free text.
        // Only callsign fields identify a station here, so a mention in a note cannot
        // light up the row as a call to us.
        PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) => vec![View::default()],
        PayloadFields::Standard(f) => {
            let other = field_call(&f.from_callsign);
            let (cq, cq_directive) = cq_of(&f.to_callsign, &message.content, other.as_deref());
            let signoff = match f.exchange.exchange_kind {
                QSOExchangeKind::RogerOr73 => {
                    signoff_word(f.exchange.text_value.as_deref()).or(content_signoff)
                }
                _ => None,
            };
            let grid = match f.exchange.exchange_kind {
                QSOExchangeKind::Grid => f
                    .exchange
                    .text_value
                    .as_deref()
                    .and_then(|t| grid4(t.trim_start_matches("R "))),
                _ => None,
            };
            let exchanged = match f.exchange.exchange_kind {
                QSOExchangeKind::Grid => Exchanged::Grid { roger: f.ack },
                QSOExchangeKind::Report => Exchanged::Report { roger: f.ack },
                _ => Exchanged::Nothing,
            };
            vec![View {
                cq,
                cq_directive,
                signoff,
                exchanged,
                grid,
                ..pair_view(&f.to_callsign, &f.from_callsign)
            }]
        }
        PayloadFields::RttyRoundup(f) => {
            let state = match f.exchange.exchange_kind {
                QSOExchangeKind::StateOrProvince => f
                    .exchange
                    .text_value
                    .as_deref()
                    .map(|s| s.trim().to_ascii_uppercase()),
                _ => None,
            };
            vec![View {
                exchanged: Exchanged::Contest {
                    activity: Activity::Rtty,
                    roger: f.ack,
                },
                state,
                ..pair_view(&f.to_callsign, &f.from_callsign)
            }]
        }
        PayloadFields::FieldDay(f) => vec![View {
            exchanged: Exchanged::Contest {
                activity: Activity::FieldDay,
                roger: f.ack,
            },
            ..pair_view(&f.to_callsign, &f.from_callsign)
        }],
        PayloadFields::EuVhf(f) => vec![View {
            exchanged: Exchanged::Contest {
                activity: Activity::EuVhf,
                roger: f.ack,
            },
            grid: grid4(&f.locator),
            ..pair_view(&f.to_callsign, &f.from_callsign)
        }],
        PayloadFields::Nonstandard(f) => {
            let (sender, to) = if f.cq {
                (&f.full_callsign, None)
            } else if f.hash_second {
                (&f.hashed_callsign, Some(&f.full_callsign))
            } else {
                (&f.full_callsign, Some(&f.hashed_callsign))
            };
            let other = field_call(sender);
            let cq_directive = if f.cq {
                content_directive(&message.content, other.as_deref())
            } else {
                None
            };
            let mut named: Vec<String> = Vec::new();
            named.extend(to.and_then(field_call));
            named.extend(other.clone());
            vec![View {
                other,
                first: to.and_then(field_call),
                named,
                cq: f.cq,
                cq_directive,
                signoff: signoff_word(Some(f.roger_word.as_str())),
                ..View::default()
            }]
        }
        PayloadFields::Dxpedition(f) => {
            let other = field_call(&f.hashed_callsign);
            let first = field_call(&f.first_callsign);
            let second = field_call(&f.second_callsign);
            let named: Vec<String> = [first.clone(), second.clone(), other.clone()]
                .into_iter()
                .flatten()
                .collect();
            let view = |addressee, to: &Option<String>| View {
                addressee: Some(addressee),
                other: other.clone(),
                first: to.clone(),
                named: named.clone(),
                ..View::default()
            };
            vec![
                View {
                    signoff: Some(Signoff::Rr73),
                    ..view(DXpeditionAddressee::FirstCallsign, &first)
                },
                View {
                    exchanged: Exchanged::Report { roger: false },
                    ..view(DXpeditionAddressee::SecondCallsign, &second)
                },
            ]
        }
    }
}

/// A view of a message with a callsign it goes to and one that sends it.
fn pair_view(to: &CallsignField, from: &CallsignField) -> View {
    let other = field_call(from);
    let first = field_call(to);
    let named = [first.clone(), other.clone()]
        .into_iter()
        .flatten()
        .collect();
    View {
        other,
        first,
        named,
        ..View::default()
    }
}

/// The callsign a field names: a callsign, or a hashed callsign receive has filled in.
pub(crate) fn field_call(field: &CallsignField) -> Option<String> {
    let text = field.text.as_deref()?.trim();
    let call = match field.callsign_kind {
        CallsignFieldKind::IsCallsign => text,
        CallsignFieldKind::IsHash => text.trim_start_matches('<').trim_end_matches('>'),
        CallsignFieldKind::IsToken => return None,
    };
    if call.is_empty() || call.contains("...") {
        None
    } else {
        Some(call.to_ascii_uppercase())
    }
}

/// Whether a field is a CQ token, and the CQ directive of the CQ.
fn cq_of(field: &CallsignField, content: &str, other: Option<&str>) -> (bool, Option<String>) {
    if field.callsign_kind != CallsignFieldKind::IsToken {
        return (false, None);
    }
    let token = field
        .text
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let Some(rest) = token.strip_prefix("CQ") else {
        return (false, None);
    };
    if rest.is_empty() {
        return (true, content_directive(content, other));
    }
    match rest.strip_prefix(' ').or_else(|| rest.strip_prefix('_')) {
        Some(word) if !word.trim().is_empty() => (true, Some(word.trim().to_string())),
        _ => (false, None),
    }
}

/// The words between CQ and the other station's callsign in a message's text.
fn content_directive(content: &str, other: Option<&str>) -> Option<String> {
    let words: Vec<String> = content
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .collect();
    let start = words.iter().position(|w| w == "CQ")? + 1;
    let other = other?;
    let end = words
        .iter()
        .skip(start)
        .position(|w| w.trim_start_matches('<').trim_end_matches('>') == other)?
        + start;
    if end > start {
        Some(words[start..end].join(" "))
    } else {
        None
    }
}

fn signoff_word(word: Option<&str>) -> Option<Signoff> {
    match word?.trim().to_ascii_uppercase().as_str() {
        "RRR" => Some(Signoff::Rrr),
        "RR73" => Some(Signoff::Rr73),
        "73" => Some(Signoff::SeventyThree),
        _ => None,
    }
}

/// A WantedEntry pattern matches the whole callsign, with '*' for any run and '?' for one.
pub(crate) fn entry_matches(entry: &str, callsign: &str) -> bool {
    let p: Vec<char> = entry.to_ascii_uppercase().chars().collect();
    let s: Vec<char> = callsign.to_ascii_uppercase().chars().collect();
    let (mut pi, mut si) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || (p[pi] != '*' && p[pi] == s[si])) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, si));
            pi += 1;
        } else if let Some((sp, ss)) = star {
            pi = sp + 1;
            si = ss + 1;
            star = Some((sp, ss + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// An exact entry has neither '*' nor '?'.
pub(crate) fn is_exact(entry: &str) -> bool {
    !entry.contains(['*', '?'])
}

/// The form of WantedEntry::pattern: 1 to 13 characters of A to Z, 0 to 9, "/", "*" and "?"
/// with at least one letter.
pub(crate) fn has_entry_form(entry: &str) -> bool {
    let len = entry.chars().count();
    (1..=ENTRY_MAX_CHARS).contains(&len)
        && entry
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '/' | '*' | '?'))
        && entry.chars().any(|c| c.is_ascii_uppercase())
}

/// The entry to name among those that match a callsign: the callsign itself before a
/// pattern, of several patterns the first in the order of callsigns.
pub(crate) fn named_entry<'a>(
    entries: impl Iterator<Item = &'a str>,
    callsign: &str,
) -> Option<&'a str> {
    let mut best: Option<&str> = None;
    for entry in entries.filter(|e| entry_matches(e, callsign)) {
        let exact = is_exact(entry);
        best = match best {
            None => Some(entry),
            Some(b) if is_exact(b) => Some(b),
            Some(_) if exact => Some(entry),
            Some(b) => Some(if entry.as_bytes() < b.as_bytes() {
                entry
            } else {
                b
            }),
        };
    }
    best
}

/// Keep fragments of decoded text out of the candidates without excluding rovers.
pub(crate) fn passes_guard(callsign: &str) -> bool {
    callsign.chars().count() >= 3
        && callsign.chars().any(|c| c.is_ascii_digit())
        && callsign.chars().any(|c| c.is_ascii_alphabetic())
}

/// The prefix key of a callsign, absent when no part is left.
pub(crate) fn prefix_key(callsign: &str) -> Option<String> {
    let upper = callsign.trim().to_ascii_uppercase();
    let parts: Vec<&str> = upper
        .split('/')
        .filter(|p| !p.is_empty() && !PREFIX_DROPPED_PARTS.contains(p))
        .collect();
    match parts.as_slice() {
        [] => None,
        [one] => Some(part_prefix(one)),
        [a, b] if is_single_digit(b) || is_single_digit(a) => {
            let (part, digit) = if is_single_digit(b) { (a, b) } else { (b, a) };
            let mut prefix = part_prefix(part);
            prefix.pop();
            prefix.push_str(digit);
            Some(prefix)
        }
        [a, b, ..] => Some(part_prefix(if b.len() < a.len() { b } else { a })),
    }
}

fn is_single_digit(part: &str) -> bool {
    part.len() == 1 && part.as_bytes()[0].is_ascii_digit()
}

/// One part: its letters and digits up to its last digit; without a digit its first two
/// characters and 0.
fn part_prefix(part: &str) -> String {
    match part.rfind(|c: char| c.is_ascii_digit()) {
        Some(last) => part[..=last].to_string(),
        None => {
            let mut p: String = part.chars().take(2).collect();
            p.push('0');
            p
        }
    }
}

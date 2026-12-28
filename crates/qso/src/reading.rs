//! What a decoded message says to whom, and its class for the QSO ('CL-010-02').

use wsjt_rust_bandpicture::{
    CallsignField, CallsignFieldKind, DecodedMessage, PayloadFields, QSOExchange, QSOExchangeKind,
};
use wsjt_rust_settings::Activity;

use crate::limits::signal_report_range;
use crate::messages::exchanges_grids;

/// A callsign field of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Party {
    /// A callsign, without the angle brackets of a hashed one.
    Station {
        /// The callsign.
        callsign: String,
        /// It is sent as a hash.
        hashed: bool,
    },
    /// CQ, QRZ or DE.
    Everybody,
    /// A hash that stands for no known callsign.
    Unresolved,
}

/// What a message says after its callsigns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// No QSO exchange.
    Nothing,
    /// A grid locator, with R before it or without.
    Grid { roger: bool, grid: String },
    /// A signal report, with R before it or without.
    Report { roger: bool, report_db: i32 },
    /// RRR or RR73.
    Rogers { rr73: bool },
    /// 73.
    SeventyThree,
    /// The QSO exchange of the contest messages of an activity.
    Contest {
        activity: Activity,
        roger: bool,
        exchange: QSOExchange,
        grid: Option<String>,
    },
}

/// The classes of the messages to the shack's callsign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// GridReceived.
    Grid,
    /// SignalReportReceived.
    Report,
    /// RogerSignalReportReceived.
    RogerReport,
    /// RogersReceived.
    Rogers,
    /// SignoffReceived.
    Signoff,
    /// None of them.
    Other,
}

/// A message taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// Who sends it.
    pub from: Party,
    /// To whom it says what; a multi-message speaks to two stations.
    pub to: Vec<(Party, Said)>,
    /// It is a DXpedition message.
    pub multi_message: bool,
}

impl Party {
    fn of(field: &CallsignField) -> Self {
        match (field.callsign_kind, &field.text) {
            (CallsignFieldKind::IsToken, _) => Self::Everybody,
            (_, None) => Self::Unresolved,
            (kind, Some(text)) => {
                let callsign = text.replace(['<', '>'], "").to_ascii_uppercase();
                if callsign == "..." {
                    return Self::Unresolved;
                }
                Self::Station {
                    callsign,
                    hashed: kind == CallsignFieldKind::IsHash,
                }
            }
        }
    }

    /// Whether it is the station of this callsign.
    pub fn is(&self, other: &str) -> bool {
        matches!(self, Self::Station { callsign, .. } if callsign == other)
    }

    /// Its callsign.
    pub fn callsign(&self) -> Option<&str> {
        match self {
            Self::Station { callsign, .. } => Some(callsign),
            _ => None,
        }
    }

    /// The other callsign as a message shows it, at most 13 characters; None for everybody.
    pub fn shown(&self) -> Option<String> {
        let shown = match self {
            Self::Everybody => return None,
            Self::Unresolved => "<...>".to_string(),
            Self::Station {
                callsign,
                hashed: true,
            } => format!("<{callsign}>"),
            Self::Station { callsign, .. } => callsign.clone(),
        };
        Some(shown.chars().take(13).collect())
    }
}

impl Said {
    fn of_standard(ack: bool, exchange: &QSOExchange) -> Self {
        let text = exchange.text_value.as_deref();
        match (exchange.exchange_kind, text, exchange.numeric_value) {
            (QSOExchangeKind::Grid, Some(grid), _) => Self::Grid {
                roger: ack,
                grid: grid.to_ascii_uppercase(),
            },
            (QSOExchangeKind::Report, _, Some(report_db)) => Self::Report {
                roger: ack,
                report_db,
            },
            (QSOExchangeKind::RogerOr73, Some(word), _) => Self::of_word(word),
            _ => Self::Nothing,
        }
    }

    fn of_word(word: &str) -> Self {
        match word {
            "RRR" => Self::Rogers { rr73: false },
            "RR73" => Self::Rogers { rr73: true },
            "73" => Self::SeventyThree,
            _ => Self::Nothing,
        }
    }

    /// Its class under `activity`; None for what counts as no message: a contest's QSO exchange
    /// under another activity.
    pub fn class(&self, activity: Activity) -> Option<Class> {
        let report = |roger: bool| {
            if roger {
                Class::RogerReport
            } else {
                Class::Report
            }
        };
        Some(match self {
            Self::Nothing => Class::Other,
            Self::Grid { roger, .. } if exchanges_grids(activity) => report(*roger),
            Self::Grid { .. } => Class::Grid,
            Self::Report { roger, .. } => report(*roger),
            Self::Rogers { .. } => Class::Rogers,
            Self::SeventyThree => Class::Signoff,
            Self::Contest {
                activity: own,
                roger,
                ..
            } => {
                if *own != activity {
                    return None;
                }
                report(*roger)
            }
        })
    }

    /// The grid locator in it.
    pub fn grid(&self) -> Option<&str> {
        match self {
            Self::Grid { grid, .. } => Some(grid),
            Self::Contest { grid, .. } => grid.as_deref(),
            _ => None,
        }
    }

    /// What it gives as qsoExchangeRcvd: a signal report within its range, or the QSO exchange of
    /// the activity.
    pub fn exchange(&self, activity: Activity) -> Option<QSOExchange> {
        match self {
            Self::Report { report_db, .. } => Some(QSOExchange {
                exchange_kind: QSOExchangeKind::Report,
                text_value: None,
                numeric_value: Some(within_report_range(*report_db)),
            }),
            Self::Grid { grid, .. } if exchanges_grids(activity) => Some(QSOExchange {
                exchange_kind: QSOExchangeKind::Grid,
                text_value: Some(grid.clone()),
                numeric_value: None,
            }),
            Self::Contest { exchange, .. } => Some(exchange.clone()),
            _ => None,
        }
    }

    /// Whether it gives the station it is sent to a QSO exchange.
    pub fn carries_exchange(&self) -> bool {
        matches!(
            self,
            Self::Grid { .. } | Self::Report { .. } | Self::Contest { .. }
        )
    }
}

/// Whether a free text says 73: 73 or RR73 is a word of it, and not its only one, since WSJT-X
/// passes over a text of one word (`analyzeEntry` in DecodedMessageReaction.cpp).
pub fn free_text_says_73(text: &str) -> bool {
    text.split_whitespace().count() >= 2
        && text
            .split_whitespace()
            .any(|word| matches!(word, "73" | "RR73"))
}

/// A signal report brought into signalReportRange.
pub fn within_report_range(report_db: i32) -> i32 {
    report_db.clamp(
        signal_report_range::MINIMUM_DB,
        signal_report_range::MAXIMUM_DB,
    )
}

impl Reading {
    /// The message taken apart; None where it names no station that sends it.
    pub fn of(message: &DecodedMessage) -> Option<Self> {
        let one = |from: &CallsignField, to: &CallsignField, said: Said| Self {
            from: Party::of(from),
            to: vec![(Party::of(to), said)],
            multi_message: false,
        };
        Some(match message.fields.as_ref()? {
            PayloadFields::FreeText(_) | PayloadFields::Telemetry(_) => return None,
            PayloadFields::Standard(f) => one(
                &f.from_callsign,
                &f.to_callsign,
                Said::of_standard(f.ack, &f.exchange),
            ),
            PayloadFields::Nonstandard(f) => {
                let word = Said::of_word(&f.roger_word);
                if f.cq {
                    Self {
                        from: Party::of(&f.full_callsign),
                        to: vec![(Party::Everybody, word)],
                        multi_message: false,
                    }
                } else if f.hash_second {
                    one(&f.hashed_callsign, &f.full_callsign, word)
                } else {
                    one(&f.full_callsign, &f.hashed_callsign, word)
                }
            }
            PayloadFields::FieldDay(f) => one(
                &f.from_callsign,
                &f.to_callsign,
                Said::Contest {
                    activity: Activity::FieldDay,
                    roger: f.ack,
                    exchange: QSOExchange {
                        exchange_kind: QSOExchangeKind::StateOrProvince,
                        text_value: Some(format!("{}{} {}", f.transmitters, f.class, f.section)),
                        numeric_value: None,
                    },
                    grid: None,
                },
            ),
            PayloadFields::RttyRoundup(f) => {
                let word = match (&f.exchange.text_value, f.exchange.numeric_value) {
                    (Some(text), _) => text.clone(),
                    (None, number) => format!("{:04}", number.unwrap_or_default()),
                };
                one(
                    &f.from_callsign,
                    &f.to_callsign,
                    Said::Contest {
                        activity: Activity::Rtty,
                        roger: f.ack,
                        exchange: QSOExchange {
                            exchange_kind: f.exchange.exchange_kind,
                            text_value: Some(format!("{} {word}", f.rst)),
                            numeric_value: f.exchange.numeric_value,
                        },
                        grid: None,
                    },
                )
            }
            PayloadFields::EuVhf(f) => one(
                &f.from_callsign,
                &f.to_callsign,
                Said::Contest {
                    activity: Activity::EuVhf,
                    roger: f.ack,
                    exchange: QSOExchange {
                        exchange_kind: QSOExchangeKind::Serial,
                        text_value: Some(format!("{}{:04} {}", f.rs, f.contest_serial, f.locator)),
                        numeric_value: i32::try_from(f.contest_serial).ok(),
                    },
                    grid: Some(f.locator.clone()),
                },
            ),
            PayloadFields::Dxpedition(f) => Self {
                from: Party::of(&f.hashed_callsign),
                to: vec![
                    (Party::of(&f.first_callsign), Said::Rogers { rr73: true }),
                    (
                        Party::of(&f.second_callsign),
                        Said::Report {
                            roger: false,
                            report_db: f.report_db,
                        },
                    ),
                ],
                multi_message: true,
            },
        })
    }

    /// What it says to the station of this callsign.
    pub fn said_to(&self, callsign: &str) -> Option<&Said> {
        self.to
            .iter()
            .find(|(to, _)| to.is(callsign))
            .map(|(_, said)| said)
    }
}

//! The same definition of the SysmlModel as the crates of its readers write it: one value, taken from
//! the crate of its owner to the crate of its reader.
//!
//! Every conversion names each field and each variant, so a definition that differs between two
//! crates does not compile.

use wsjt_rust_bandpicture as band_picture;
use wsjt_rust_qso as qso;
use wsjt_rust_receive as receive;
use wsjt_rust_settings as settings;
use wsjt_rust_shacklog as shack_log;
use wsjt_rust_shacktime as shack_time;

/// The definitions of ranking's neighbours, as ranking writes them.
mod ranking {
    pub use wsjt_rust_ranking::band_picture::*;
    pub use wsjt_rust_ranking::qso::*;
    pub use wsjt_rust_ranking::receive::*;
    pub use wsjt_rust_ranking::settings::*;
    pub use wsjt_rust_ranking::shack_log::StationLoggedLast;
}

/// Gives the value as another crate writes it.
pub(crate) trait Convert<T> {
    /// The same value.
    fn convert(self) -> T;
}

macro_rules! same {
    ($($type:ty),+ $(,)?) => {
        $(impl Convert<$type> for $type {
            fn convert(self) -> $type {
                self
            }
        })+
    };
}

same!(
    bool,
    u8,
    u32,
    i32,
    i64,
    f64,
    String,
    settings::OperatingMode
);

// The settings hold every number as Integer; those the readers narrow are in a range the settings
// have checked, so the limits of the type are never reached.
impl Convert<u32> for i64 {
    fn convert(self) -> u32 {
        u32::try_from(self.max(0)).unwrap_or(u32::MAX)
    }
}

impl Convert<i32> for i64 {
    fn convert(self) -> i32 {
        i32::try_from(self).unwrap_or(if self < 0 { i32::MIN } else { i32::MAX })
    }
}

impl<A: Convert<B>, B> Convert<Option<B>> for Option<A> {
    fn convert(self) -> Option<B> {
        self.map(Convert::convert)
    }
}

impl<A: Convert<B>, B> Convert<Vec<B>> for Vec<A> {
    fn convert(self) -> Vec<B> {
        self.into_iter().map(Convert::convert).collect()
    }
}

macro_rules! convert_enum {
    ($from:ident::$name:ident => $to:ident { $($variant:ident),+ $(,)? }) => {
        impl Convert<$to::$name> for $from::$name {
            fn convert(self) -> $to::$name {
                match self {
                    $($from::$name::$variant => $to::$name::$variant,)+
                }
            }
        }
    };
}

macro_rules! convert_struct {
    ($from:ident::$name:ident => $to:ident { $($field:ident),+ $(,)? }) => {
        impl Convert<$to::$name> for $from::$name {
            fn convert(self) -> $to::$name {
                let $from::$name { $($field),+ } = self;
                $to::$name { $($field: $field.convert()),+ }
            }
        }
    };
}

macro_rules! convert_activity {
    ($($from:ident => $to:ident),+ $(,)?) => {
        $(convert_enum!($from::Activity => $to {
            None, NaVhf, EuVhf, WwDigi, ArrlDigi, FieldDay, Rtty, Hound,
        });)+
    };
}

convert_activity!(settings => receive, settings => band_picture, settings => ranking);

/// DecodedMessage with all it holds.
macro_rules! convert_decoded_message {
    ($($from:ident => $to:ident),+ $(,)?) => {
        $(
            convert_struct!($from::DecodedMessage => $to {
                content, frequency_hz, period_start_ms, snr_db, dt_s, a_priori, low_confidence,
                family, fields, message_number, for_rx_frequency,
            });
            convert_enum!($from::MessageFamily => $to {
                FreeText, Dxpedition, FieldDay, Telemetry, Wspr, Standard, Portable, RttyRoundup,
                Nonstandard, EuVhf,
            });
            impl Convert<$to::PayloadFields> for $from::PayloadFields {
                fn convert(self) -> $to::PayloadFields {
                    use $from::PayloadFields as From;
                    use $to::PayloadFields as To;
                    match self {
                        From::FreeText(fields) => To::FreeText(fields.convert()),
                        From::Telemetry(fields) => To::Telemetry(fields.convert()),
                        From::Standard(fields) => To::Standard(fields.convert()),
                        From::RttyRoundup(fields) => To::RttyRoundup(fields.convert()),
                        From::Dxpedition(fields) => To::Dxpedition(fields.convert()),
                        From::FieldDay(fields) => To::FieldDay(fields.convert()),
                        From::Nonstandard(fields) => To::Nonstandard(fields.convert()),
                        From::EuVhf(fields) => To::EuVhf(fields.convert()),
                    }
                }
            }
            convert_struct!($from::FreeTextFields => $to { value });
            convert_struct!($from::TelemetryFields => $to { value });
            convert_struct!($from::StandardFields => $to {
                to_callsign, from_callsign, ack, exchange,
            });
            convert_struct!($from::RTTYRoundupFields => $to {
                tu, to_callsign, from_callsign, ack, rst, exchange,
            });
            convert_struct!($from::DXpeditionFields => $to {
                first_callsign, second_callsign, hashed_callsign, report_db,
            });
            convert_struct!($from::FieldDayFields => $to {
                to_callsign, from_callsign, ack, transmitters, class, section,
            });
            convert_struct!($from::NonstandardFields => $to {
                full_callsign, hashed_callsign, hash_second, cq, roger_word,
            });
            convert_struct!($from::EuVHFFields => $to {
                to_callsign, from_callsign, ack, rs, contest_serial, locator,
            });
            convert_struct!($from::CallsignField => $to {
                callsign_kind, text, hash_bits, hash_value,
            });
            convert_enum!($from::CallsignFieldKind => $to { IsCallsign, IsToken, IsHash });
            convert_struct!($from::QSOExchange => $to { exchange_kind, text_value, numeric_value });
            convert_enum!($from::QSOExchangeKind => $to {
                Blank, Grid, Report, RogerOr73, StateOrProvince, Serial,
            });
        )+
    };
}

convert_decoded_message!(
    receive => band_picture,
    band_picture => ranking,
    ranking => band_picture,
);

macro_rules! convert_period {
    ($($from:ident => $to:ident),+ $(,)?) => {
        $(
            convert_struct!($from::PeriodDecoded => $to {
                period_start_ms, first_number, next_number, complete, transmit_period, decoded_late,
            });
            impl Convert<$to::NewSource> for $from::NewSource {
                fn convert(self) -> $to::NewSource {
                    $to::NewSource
                }
            }
        )+
    };
}

convert_period!(receive => band_picture, band_picture => ranking);

convert_enum!(settings::DecodeDepth => receive { Fast, Normal, Deep });

convert_struct!(qso::WaitingCaller => ranking { callsign, received_message });
convert_struct!(qso::Leaving => ranking { other_callsign, leave_reason });
convert_enum!(qso::LeaveReason => ranking { Repetitions, TxChangesUsed, WorksAnother });

convert_struct!(shack_log::StationLoggedLast => ranking {
    callsign, band, operating_mode, grid_locator,
});

// What ranking reads of the settings.
convert_struct!(settings::OperatingStrategy => ranking {
    name, ranking_keys, auto_keys, operator_alert_sound, highlights,
});
convert_struct!(settings::Contest => ranking {
    id, adif_contest_id, name, contest_special_activity, cq_words, bands, duplicate_qso_rule,
    points_rule, multiplier_rule, counted_modes, automation_text, notes, ranking_keys, auto_keys,
    operator_alert_sound, highlights,
});
convert_struct!(settings::HighlightEntry => ranking { highlight_class, on, background });
convert_enum!(settings::HighlightClass => ranking {
    ToOwnCallsign, NamesOwnCallsign, NotWorkedBeforeContinent, NotWorkedBeforeContinentBand,
    NotWorkedBeforeCQZone, NotWorkedBeforeCQZoneBand, NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand, NotWorkedBeforeDXCCEntity, NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeGrid, NotWorkedBeforeGridBand, NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand, Cq, NewMultiplier,
});
convert_struct!(settings::RankingKeys => ranking {
    skip_worked, worked_before_thing, worked_before_scope, worked_before_basis, region,
    region_continents, minimum_snr_db, worked_since, treat73_as_cq, dxcc_entities, states,
    cq_directives, order,
});
convert_enum!(settings::WorkedBeforeThing => ranking {
    Dxcc, CallsignKey, GridKey, CqZone, ItuZone, Continent, Prefix,
});
convert_enum!(settings::WorkedBeforeScope => ranking { Ever, ThisBand, BandOperatingMode });
convert_enum!(settings::WorkedBeforeBasis => ranking { NotWorked, NotConfirmed });
convert_enum!(settings::RegionKind => ranking { All, Dx, Selected });
convert_enum!(settings::WindowKind => ranking { All, Today, FromTo });
convert_struct!(settings::WorkedSince => ranking { kind, first_date, last_date });
convert_enum!(settings::DXCCEntityEntryKind => ranking { Prefix, DxccEntity });
convert_struct!(settings::DXCCEntityEntry => ranking { kind, value });
convert_struct!(settings::DXCCEntityList => ranking { included, excluded });
convert_struct!(settings::USStateFilter => ranking { included, excluded });
convert_struct!(settings::CQDirectiveList => ranking { included, excluded });
convert_enum!(settings::QSOValueCriterion => ranking {
    MostWanted, NotWorkedBeforeDXCCEntity, NotWorkedBeforeDXCCEntityBand, NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand, NotWorkedBeforeGrid, NotWorkedBeforeGridBand,
    NotWorkedBeforeGridField, NotWorkedBeforeGridFieldBand, NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand, NotWorkedBeforeItuZone, NotWorkedBeforeItuZoneBand,
    NotWorkedBeforeContinent, NotWorkedBeforeContinentBand, NotWorkedBeforePrefix,
    NotWorkedBeforePrefixBand, NotWorkedBeforeUSState, NotWorkedBeforeUSStateBand, SnrBucket, Snr,
    Distance, DistanceSteps3000Km, DistanceSteps500Km, HearsUs, Cq,
});
convert_struct!(settings::AutoKeys => ranking {
    leave_mode, leave_calls, tx_changes, leave_when_working_another, move_every_psk_heard,
    move_every_psk_not_heard, move_every_no_psk_spots, cq_when_idle, cq_wait_periods, retry_minutes,
    cq_quiet_periods, cq_calls,
});
convert_enum!(settings::LeaveMode => ranking { Calls, Contest });
convert_enum!(settings::OperatorAlertSound => ranking { OldPhone, Bell, Chime, Beep });
convert_enum!(settings::DuplicateQSORule => ranking {
    PerBand, PerBandClassMode, PerCallsign, PerBandGrid,
});
convert_enum!(settings::PointsRule => ranking {
    OnePlusPer3000Km, OnePlusPer500KmUp, FieldDayPoints, VhfJanuary, VhfJuneSeptember, Kilometres,
    OnePerCallsign,
});
convert_enum!(settings::MultiplierRule => ranking { NoMultiplier, FieldPerBand, GridPerBand });
convert_enum!(settings::CountedModes => ranking { Ft8Ft4, Digital, DigitalNoRtty, Any });
convert_struct!(settings::MostWantedList => ranking { date, rows });
convert_struct!(settings::MostWantedRow => ranking { most_wanted_rank, adif_number });
convert_struct!(settings::CountryFile => ranking { dxcc_entities, entries });
convert_struct!(settings::CountryFileEntry => ranking {
    key, exact, dxcc_entity, cq_zone, itu_zone, continent, latitude_deg, longitude_deg,
});
convert_struct!(settings::DXCCEntity => ranking {
    name, shown_name, primary_prefix, continent, cq_zone, itu_zone, latitude_deg, longitude_deg,
    dxcc_number,
});
convert_enum!(settings::Continent => ranking { Af, An, As, Eu, Na, Oc, Sa });
convert_struct!(settings::WantedEntry => ranking { pattern, added_utc_ms });
convert_struct!(settings::DisplaySettings => ranking {
    theme, waterfall_rows, zero_db, gain_db, speed, flatten, spectrum_line, signal_height_px,
    distance_in_miles, alert_sound, alert_notification, tx_messages_to_rx_frequency,
    show_fox_codes, waterfall_callsigns,
});
convert_enum!(settings::Theme => ranking { Day, Dark, Night });
convert_enum!(settings::WaterfallRows => ranking { Detailed, Thin, Off });

// What ranking gives the settings and the UI.
convert_struct!(ranking::WantedWorked => settings { pattern });
convert_enum!(ranking::Continent => settings { Af, An, As, Eu, Na, Oc, Sa });

// The shack time.
convert_enum!(settings::StationLetter => shack_time { A, B, C, D, E, F });
convert_enum!(receive::TimingEvidence => shack_time { StationDecoded, RhythmOff, NoEvidence });
convert_struct!(receive::BandTiming => shack_time { evidence });
convert_struct!(receive::ClockCorrectionRequest => shack_time { clock_correction });

impl Convert<shack_time::ClockCorrectionMs> for receive::ClockCorrectionMs {
    fn convert(self) -> shack_time::ClockCorrectionMs {
        shack_time::ClockCorrectionMs(self.0)
    }
}

impl Convert<receive::ClockCorrectionMs> for shack_time::ClockCorrectionMs {
    fn convert(self) -> receive::ClockCorrectionMs {
        receive::ClockCorrectionMs(self.0)
    }
}

/// The letter as ranking, the band picture and the shack log write it.
impl Convert<String> for settings::StationLetter {
    fn convert(self) -> String {
        crate::station::letter_name(self).to_owned()
    }
}

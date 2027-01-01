//! What crosses the connections of the shack, from the type of the part that gives it to the same
//! definition's type of the part that takes it: each crate has its own copy of the definition.

use wsjt_rust_bandpicture as b;
use wsjt_rust_receive as r;
use wsjt_rust_settings as s;

/// The definitions of Ranking, which stand in its modules.
mod k {
    pub use wsjt_rust_ranking::band_picture::*;
    pub use wsjt_rust_ranking::qso::*;
    pub use wsjt_rust_ranking::receive::*;
    pub use wsjt_rust_ranking::settings::*;
}

pub trait To<T> {
    fn to(self) -> T;
}

impl<A: To<B>, B> To<Option<B>> for Option<A> {
    fn to(self) -> Option<B> {
        self.map(To::to)
    }
}

impl<A: To<B>, B> To<Vec<B>> for Vec<A> {
    fn to(self) -> Vec<B> {
        self.into_iter().map(To::to).collect()
    }
}

macro_rules! same {
    ($($type:ty)*) => {$(
        impl To<$type> for $type {
            fn to(self) -> $type {
                self
            }
        }
    )*};
}
same!(String bool f64 i64 u8 u32 i32);

impl To<u32> for i64 {
    fn to(self) -> u32 {
        self.try_into().expect("a number of the other definition")
    }
}

impl To<i32> for i64 {
    fn to(self) -> i32 {
        self.try_into().expect("a number of the other definition")
    }
}

macro_rules! structs {
    ($from:ident, $to:ident; $($name:ident { $($field:ident),* $(,)? })*) => {$(
        impl To<$to::$name> for $from::$name {
            fn to(self) -> $to::$name {
                $to::$name { $($field: self.$field.to()),* }
            }
        }
    )*};
}

macro_rules! enums {
    ($from:ident, $to:ident; $($name:ident { $($member:ident),* $(,)? })*) => {$(
        impl To<$to::$name> for $from::$name {
            fn to(self) -> $to::$name {
                match self {
                    $($from::$name::$member => $to::$name::$member),*
                }
            }
        }
    )*};
}

macro_rules! decoding {
    ($from:ident, $to:ident) => {
        structs! { $from, $to;
            PeriodDecoded {
                period_start_ms, first_number, next_number, complete, transmit_period, decoded_late,
            }
            DecodedMessage {
                content, frequency_hz, period_start_ms, snr_db, dt_s, a_priori, low_confidence,
                family, fields, message_number, for_rx_frequency,
            }
            CallsignField { callsign_kind, text, hash_bits, hash_value }
            QSOExchange { exchange_kind, text_value, numeric_value }
            FreeTextFields { value }
            TelemetryFields { value }
            StandardFields { to_callsign, from_callsign, ack, exchange }
            RTTYRoundupFields { tu, to_callsign, from_callsign, ack, rst, exchange }
            DXpeditionFields { first_callsign, second_callsign, hashed_callsign, report_db }
            FieldDayFields { to_callsign, from_callsign, ack, transmitters, class, section }
            NonstandardFields { full_callsign, hashed_callsign, hash_second, cq, roger_word }
            EuVHFFields { to_callsign, from_callsign, ack, rs, contest_serial, locator }
        }
        enums! { $from, $to;
            MessageFamily {
                FreeText, Dxpedition, FieldDay, Telemetry, Wspr, Standard, Portable, RttyRoundup,
                Nonstandard, EuVhf,
            }
            CallsignFieldKind { IsCallsign, IsToken, IsHash }
            QSOExchangeKind { Blank, Grid, Report, RogerOr73, StateOrProvince, Serial }
        }
        impl To<$to::PayloadFields> for $from::PayloadFields {
            fn to(self) -> $to::PayloadFields {
                use $from::PayloadFields as From;
                use $to::PayloadFields as Into;
                match self {
                    From::FreeText(f) => Into::FreeText(f.to()),
                    From::Telemetry(f) => Into::Telemetry(f.to()),
                    From::Standard(f) => Into::Standard(f.to()),
                    From::RttyRoundup(f) => Into::RttyRoundup(f.to()),
                    From::Dxpedition(f) => Into::Dxpedition(f.to()),
                    From::FieldDay(f) => Into::FieldDay(f.to()),
                    From::Nonstandard(f) => Into::Nonstandard(f.to()),
                    From::EuVhf(f) => Into::EuVhf(f.to()),
                }
            }
        }
    };
}
decoding!(r, b);
decoding!(b, k);

macro_rules! of_the_station {
    ($($from:ident, $to:ident;)*) => {$(
        enums! { $from, $to;
            Activity { None, NaVhf, EuVhf, WwDigi, ArrlDigi, FieldDay, Rtty, Hound }
        }
    )*};
}
of_the_station!(r, b; r, k; s, k;);

enums! { s, r;
    DecodeDepth { Fast, Normal, Deep }
}

structs! { s, k;
    OperatingStrategy { name, ranking_keys, auto_keys, operator_alert_sound, highlights }
    Contest {
        id, adif_contest_id, name, contest_special_activity, cq_words, bands, duplicate_qso_rule,
        points_rule, multiplier_rule, counted_modes, automation_text, notes, ranking_keys,
        auto_keys, operator_alert_sound, highlights,
    }
    HighlightEntry { highlight_class, on, background }
    RankingKeys {
        worked_before_thing, worked_before_scope, worked_before_basis, region,
        region_continents, minimum_snr_db, skip_worked, worked_since, treat73_as_cq,
        dxcc_entities, states, cq_directives, order,
    }
    WorkedSince { kind, first_date, last_date }
    DXCCEntityEntry { kind, value }
    DXCCEntityList { included, excluded }
    USStateFilter { included, excluded }
    CQDirectiveList { included, excluded }
    AutoKeys {
        leave_mode, leave_calls, tx_changes, leave_when_working_another, move_every_psk_heard,
        move_every_psk_not_heard, move_every_no_psk_spots, cq_when_idle, cq_wait_periods,
        retry_minutes, cq_quiet_periods, cq_calls,
    }
    MostWantedList { date, rows }
    MostWantedRow { most_wanted_rank, adif_number }
    CountryFile { dxcc_entities, entries }
    CountryFileEntry {
        key, exact, dxcc_entity, cq_zone, itu_zone, continent, latitude_deg, longitude_deg,
    }
    DXCCEntity {
        name, shown_name, primary_prefix, continent, cq_zone, itu_zone, latitude_deg,
        longitude_deg, dxcc_number,
    }
    WantedEntry { pattern, added_utc_ms }
    DisplaySettings {
        theme, waterfall_rows, zero_db, gain_db, speed, flatten, spectrum_line, signal_height_px,
        distance_in_miles, alert_sound, alert_notification, tx_messages_to_rx_frequency,
        show_fox_codes, waterfall_callsigns,
    }
}

enums! { s, k;
    WorkedBeforeThing { Dxcc, CallsignKey, GridKey, CqZone, ItuZone, Continent, Prefix }
    WorkedBeforeScope { Ever, ThisBand, BandOperatingMode }
    WorkedBeforeBasis { NotWorked, NotConfirmed }
    RegionKind { All, Dx, Selected }
    WindowKind { All, Today, FromTo }
    DXCCEntityEntryKind { Prefix, DxccEntity }
    QSOValueCriterion {
        MostWanted, NotWorkedBeforeDXCCEntity, NotWorkedBeforeDXCCEntityBand,
        NotWorkedBeforeCallsign, NotWorkedBeforeCallsignBand, NotWorkedBeforeGrid,
        NotWorkedBeforeGridBand, NotWorkedBeforeGridField, NotWorkedBeforeGridFieldBand,
        NotWorkedBeforeCQZone, NotWorkedBeforeCQZoneBand, NotWorkedBeforeItuZone,
        NotWorkedBeforeItuZoneBand, NotWorkedBeforeContinent, NotWorkedBeforeContinentBand,
        NotWorkedBeforePrefix, NotWorkedBeforePrefixBand, NotWorkedBeforeUSState,
        NotWorkedBeforeUSStateBand, SnrBucket, Snr, Distance, DistanceSteps3000Km,
        DistanceSteps500Km, HearsUs, Cq,
    }
    LeaveMode { Calls, Contest }
    OperatorAlertSound { OldPhone, Bell, Chime, Beep }
    HighlightClass {
        ToOwnCallsign, NamesOwnCallsign, NotWorkedBeforeContinent, NotWorkedBeforeContinentBand,
        NotWorkedBeforeCQZone, NotWorkedBeforeCQZoneBand, NotWorkedBeforeItuZone,
        NotWorkedBeforeItuZoneBand, NotWorkedBeforeDXCCEntity, NotWorkedBeforeDXCCEntityBand,
        NotWorkedBeforeGrid, NotWorkedBeforeGridBand, NotWorkedBeforeCallsign,
        NotWorkedBeforeCallsignBand, Cq, NewMultiplier,
    }
    DuplicateQSORule { PerBand, PerBandClassMode, PerCallsign, PerBandGrid }
    PointsRule {
        OnePlusPer3000Km, OnePlusPer500KmUp, FieldDayPoints, VhfJanuary, VhfJuneSeptember,
        Kilometres, OnePerCallsign,
    }
    MultiplierRule { NoMultiplier, FieldPerBand, GridPerBand }
    CountedModes { Ft8Ft4, Digital, DigitalNoRtty, Any }
    Continent { Af, An, As, Eu, Na, Oc, Sa }
    Theme { Day, Dark, Night }
    WaterfallRows { Detailed, Thin, Off }
}

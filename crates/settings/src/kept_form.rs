//! WstxSettings::SettingsFiles: each kept part as the text of its file, and back.

use crate::audio::{AudioDirection, NamedAudioEndpoint};
use crate::contest::{
    Contest, ContestKeys, CountedModes, DuplicateQSORule, KeptContestKeys, MultiplierRule,
    PointsRule,
};
use crate::defaults;
use crate::json::{self, Json};
use crate::most_wanted::{unmapped, whole, MostWantedList, MostWantedRow};
use crate::neighbours::{Activity, BandLevel, BandPower, SplitOperation};
use crate::storage::{KeptPart, KeptPartKind, KeptShackSettings};
use crate::store::Store;
use crate::strategy::{
    AutoKeys, CQDirectiveList, DXCCEntityEntry, DXCCEntityEntryKind, DXCCEntityList, LeaveMode,
    OperatingStrategy, OperatingStrategyBands, OperatorAlertSound, QSOValueCriterion, RankingKeys,
    RegionKind, USStateFilter, WindowKind, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
    WorkedSince,
};
use crate::values::{
    CabrilloHeader, Continent, DecodeDepth, DisplaySettings, OperatingMode, RadioChoice, RadioKind,
    StationRecord, StationUIPlace, Theme, UDPMessage, UDPTarget, WantedEntry, WaterfallRows,
    WorkingFrequency,
};

/// The text of a kept part's file.
pub(crate) fn text_of(part: &KeptPart) -> String {
    match part {
        KeptPart::ShackSettings(kept) => kept.to_json().text(),
        KeptPart::OperatingStrategies {
            strategies,
            strategies_revision,
        } => object(&[
            ("operating_strategies", strategies),
            ("strategies_revision", strategies_revision),
        ]),
        KeptPart::WantedList {
            entries,
            wanted_list_revision,
        } => object(&[
            ("wanted_list", entries),
            ("wanted_list_revision", wanted_list_revision),
        ]),
        KeptPart::MostWantedList(list) => object(&[("date", &list.date), ("rows", &list.rows)]),
        KeptPart::ContestFile(contests) => object(&[("contests", contests)]),
        KeptPart::CountryFile(text) => text.clone(),
        KeptPart::AudioLastNames(names) => object(&[("audio_last_names", names)]),
    }
}

/// The part of a kind its file's bytes hold; `None` where they are not of its form.
pub(crate) fn part_of(kind: KeptPartKind, bytes: Vec<u8>) -> Option<KeptPart> {
    let text = String::from_utf8(bytes).ok()?;
    if kind == KeptPartKind::CountryFile {
        return Some(KeptPart::CountryFile(text));
    }
    let Json::Object(mut members) = json::parse(&text)? else {
        return None;
    };
    let part = match kind {
        KeptPartKind::ShackSettings => {
            // The two settings that are never taken from the first start.
            for name in ["shack_id", "revision"] {
                members.iter().find(|(n, _)| n == name)?;
            }
            let kept = Form::from_json(Json::Object(std::mem::take(&mut members)))?;
            KeptPart::ShackSettings(Box::new(kept))
        }
        KeptPartKind::MostWantedList => {
            let rows: Vec<MostWantedRow> = take(&mut members, "rows")?;
            KeptPart::MostWantedList(MostWantedList {
                date: take(&mut members, "date")?,
                unmapped: unmapped(&rows),
                rows,
            })
        }
        KeptPartKind::OperatingStrategies => KeptPart::OperatingStrategies {
            strategies: take(&mut members, "operating_strategies")?,
            strategies_revision: take(&mut members, "strategies_revision")?,
        },
        KeptPartKind::WantedList => KeptPart::WantedList {
            entries: take(&mut members, "wanted_list")?,
            wanted_list_revision: take(&mut members, "wanted_list_revision")?,
        },
        KeptPartKind::ContestFile => KeptPart::ContestFile(take(&mut members, "contests")?),
        KeptPartKind::AudioLastNames => {
            KeptPart::AudioLastNames(take(&mut members, "audio_last_names")?)
        }
        KeptPartKind::CountryFile => return None,
    };
    members.is_empty().then_some(part)
}

/// The text of the small file that names settingsDirectory.
pub(crate) fn directory_text(directory: &str) -> String {
    object(&[("settings_directory", &directory.to_owned())])
}

/// The directory the small file's bytes name; `None` where they are not of its form.
pub(crate) fn directory_of(bytes: Vec<u8>) -> Option<String> {
    let Json::Object(mut members) = json::parse(&String::from_utf8(bytes).ok()?)? else {
        return None;
    };
    let directory = take(&mut members, "settings_directory")?;
    members.is_empty().then_some(directory)
}

/// A value as JSON, and read back from it.
pub(crate) trait Form: ToJson + Sized {
    /// The value; `None` where the JSON is not of its form.
    fn from_json(json: Json) -> Option<Self>;
    /// The value of a feature without a member, where its absence is of the form.
    fn absent() -> Option<Self> {
        None
    }
}

/// The half of Form that writes.
pub(crate) trait ToJson {
    /// The value as JSON; `None` for an absent value, which has no member.
    fn member(&self) -> Option<Json> {
        Some(self.to_json())
    }
    fn to_json(&self) -> Json;
}

fn object(members: &[(&str, &dyn ToJson)]) -> String {
    let members = members
        .iter()
        .filter_map(|(name, value)| Some(((*name).to_owned(), value.member()?)));
    Json::Object(members.collect()).text()
}

/// Takes the member of a name out of an object's members; `None` where it is not of its form.
pub(crate) fn take<T: Form>(members: &mut Vec<(String, Json)>, name: &str) -> Option<T> {
    match take_json(members, name) {
        Some(json) => T::from_json(json),
        None => T::absent(),
    }
}

fn take_json(members: &mut Vec<(String, Json)>, name: &str) -> Option<Json> {
    let at = members.iter().position(|(n, _)| n == name)?;
    Some(members.remove(at).1)
}

impl ToJson for String {
    fn to_json(&self) -> Json {
        Json::String(self.clone())
    }
}

impl Form for String {
    fn from_json(json: Json) -> Option<Self> {
        match json {
            Json::String(text) => Some(text),
            _ => None,
        }
    }
}

impl ToJson for bool {
    fn to_json(&self) -> Json {
        Json::Bool(*self)
    }
}

impl Form for bool {
    fn from_json(json: Json) -> Option<Self> {
        match json {
            Json::Bool(value) => Some(value),
            _ => None,
        }
    }
}

impl ToJson for i64 {
    fn to_json(&self) -> Json {
        Json::Number(self.to_string())
    }
}

impl Form for i64 {
    fn from_json(json: Json) -> Option<Self> {
        match json {
            Json::Number(number) => number.parse().ok(),
            _ => None,
        }
    }
}

impl ToJson for f64 {
    fn to_json(&self) -> Json {
        Json::Number(self.to_string())
    }
}

impl Form for f64 {
    fn from_json(json: Json) -> Option<Self> {
        match json {
            Json::Number(number) => number.parse().ok().filter(|n: &f64| n.is_finite()),
            _ => None,
        }
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Json {
        Json::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: Form> Form for Vec<T> {
    fn from_json(json: Json) -> Option<Self> {
        match json {
            Json::Array(items) => items.into_iter().map(T::from_json).collect(),
            _ => None,
        }
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn member(&self) -> Option<Json> {
        self.as_ref().map(ToJson::to_json)
    }
    fn to_json(&self) -> Json {
        self.member().unwrap_or(Json::Null)
    }
}

impl<T: Form> Form for Option<T> {
    fn from_json(json: Json) -> Option<Self> {
        T::from_json(json).map(Some)
    }
    fn absent() -> Option<Self> {
        Some(None)
    }
}

macro_rules! member_name {
    ($field:ident) => {
        stringify!($field)
    };
    ($field:ident $name:literal) => {
        $name
    };
}

/// The form of a struct: an object with a member for each field, by the field's name or the one
/// given for it. With `else $first`, a field without a member has its value in `$first`.
macro_rules! record {
    ($type:ident { $($field:ident $(as $name:literal)?),* $(,)? }) => {
        record!(@write $type { $($field $($name)?),* });

        impl Form for $type {
            fn from_json(json: Json) -> Option<Self> {
                let Json::Object(mut members) = json else {
                    return None;
                };
                let value = $type {
                    $($field: take(&mut members, member_name!($field $($name)?))?),*
                };
                members.is_empty().then_some(value)
            }
        }
    };
    ($type:ident { $($field:ident),* $(,)? } else $first:expr) => {
        record!(@write $type { $($field),* });

        impl Form for $type {
            fn from_json(json: Json) -> Option<Self> {
                let Json::Object(mut members) = json else {
                    return None;
                };
                let first: $type = $first;
                let value = $type {
                    $($field: match take_json(&mut members, stringify!($field)) {
                        Some(json) => Form::from_json(json)?,
                        None => first.$field,
                    }),*
                };
                members.is_empty().then_some(value)
            }
        }
    };
    (@write $type:ident { $($field:ident $($name:literal)?),* }) => {
        impl ToJson for $type {
            fn to_json(&self) -> Json {
                let members = [
                    $((member_name!($field $($name)?), self.$field.member())),*
                ];
                Json::Object(
                    members
                        .into_iter()
                        .filter_map(|(name, value)| Some((name.to_owned(), value?)))
                        .collect(),
                )
            }
        }
    };
}
pub(crate) use {member_name, record};

/// A row's numbers are kept as text ('CL-039-30').
impl ToJson for MostWantedRow {
    fn to_json(&self) -> Json {
        let member = |name: &str, number: i64| (name.to_owned(), Json::String(number.to_string()));
        Json::Object(vec![
            member("most_wanted_rank", self.most_wanted_rank),
            member("adif_number", self.adif_number),
        ])
    }
}

impl Form for MostWantedRow {
    fn from_json(json: Json) -> Option<Self> {
        let Json::Object(mut members) = json else {
            return None;
        };
        let mut number = |name| whole(&take::<String>(&mut members, name)?);
        let row = MostWantedRow {
            most_wanted_rank: number("most_wanted_rank")?,
            adif_number: number("adif_number")?,
        };
        members.is_empty().then_some(row)
    }
}

/// The form of an enum: the name of its value in snake case.
macro_rules! choice {
    ($type:ident { $($value:ident),* $(,)? }) => {
        impl ToJson for $type {
            fn to_json(&self) -> Json {
                Json::String(snake_case(match self {
                    $($type::$value => stringify!($value)),*
                }))
            }
        }

        impl Form for $type {
            fn from_json(json: Json) -> Option<Self> {
                [$($type::$value),*]
                    .into_iter()
                    .find(|value| value.to_json() == json)
            }
        }
    };
}

/// A name in snake case: a word begins at a capital after a small letter or a digit, and at the
/// last capital of a run before a small letter.
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (at, ch) in chars.iter().enumerate() {
        let begins = at > 0
            && ch.is_ascii_uppercase()
            && (!chars[at - 1].is_ascii_uppercase()
                || chars.get(at + 1).is_some_and(char::is_ascii_lowercase));
        if begins {
            out.push('_');
        }
        out.push(ch.to_ascii_lowercase());
    }
    out
}

record!(KeptShackSettings {
    callsign,
    grid_locator,
    operator_callsign,
    qso_comment,
    retain_qso_comment,
    retain_tx_power,
    retain_propagation_mode,
    station_records,
    display_settings,
    radio,
    slice_count,
    gui_client,
    station_ui_places,
    station_ui_shown,
    stations_paused_at_end,
    shack_id,
    psk_spots_read,
    psk_spots_used,
    psk_spots_broker,
    reception_reports_sent,
    revision,
    contest_keys,
    shack_continent,
    cq_words,
    cabrillo_header,
    working_frequencies,
    call_first,
    hold_tx,
    repetition_limit,
    fox_verification_url,
    enable_ap,
    decode_depth,
    super_fox_tolerance,
    split,
    remember_tx_level,
    remember_tune_level,
    kept_tx_levels,
    kept_tune_levels,
    kept_tx_powers,
    kept_common_tx_level,
    input_audio_endpoint,
    output_audio_endpoint,
    flex_radio_address,
    flex_discovery_address,
    flex_register_port,
    udp_targets,
    tqsl_path,
    lotw_station_location,
    web_bind,
    web_origin,
} else Store::first_shack_settings());
record!(StationRecord {
    station_letter,
    band,
    operating_mode,
    selected_strategy,
    selected_contest,
    contest_selected_at,
    special_activity,
    qso_exchange,
    rx_offset_hz as "rx_offset",
    tx_offset_hz as "tx_offset",
    tx_power,
    propagation_mode,
});
record!(DisplaySettings {
    theme,
    waterfall_rows,
    zero_db,
    gain_db,
    speed,
    flatten,
    spectrum_line,
    signal_height_px,
    distance_in_miles,
    alert_sound,
    alert_notification,
    tx_messages_to_rx_frequency,
    show_fox_codes,
} else defaults::display_settings());
record!(RadioChoice {
    model,
    kind,
    slices_offered
});
record!(StationUIPlace {
    station_letter,
    detached,
    window_place
});
record!(UDPTarget {
    address,
    port,
    enabled,
    messages,
    multicast_ttl,
    multicast_interface,
});
record!(CabrilloHeader {
    location,
    contest_name,
    header_callsign,
    category_operator,
    category_transmitter,
    category_power,
    category_assisted,
    category_band,
    claimed_score,
    operators,
    club,
    operator_name,
    address1,
    address2,
});
record!(WorkingFrequency {
    operating_mode,
    band,
    dial_frequency_hz as "dial_frequency",
});
record!(WantedEntry {
    pattern,
    added_utc_ms
});
record!(BandLevel { band, drive_db });
record!(BandPower { band, power_pct });
record!(NamedAudioEndpoint {
    direction,
    id,
    name
});
record!(KeptContestKeys { contest_id, keys });
record!(ContestKeys {
    ranking_keys,
    auto_keys,
    operator_alert_sound
});
record!(Contest {
    id,
    adif_contest_id,
    name,
    contest_special_activity,
    cq_words,
    bands,
    duplicate_qso_rule,
    points_rule,
    multiplier_rule,
    counted_modes,
    automation_text,
    notes,
    ranking_keys,
    auto_keys,
    operator_alert_sound,
});
record!(OperatingStrategy {
    name,
    ranking_keys,
    auto_keys,
    operator_alert_sound
});
record!(RankingKeys {
    bands,
    worked_before_thing,
    worked_before_scope,
    worked_before_basis,
    region,
    region_continents,
    minimum_snr_db,
    worked_since,
    treat73_as_cq,
    dxcc_entities,
    states,
    cq_directives,
    order,
    calling_stations_first,
});
record!(AutoKeys {
    leave_mode,
    leave_calls,
    leave_calls_heard,
    gone_minutes,
    tx_changes,
    move_every_heard,
    move_every_not_heard,
    move_every_no_reports,
    cq_when_idle,
    cq_wait_periods,
    retry_minutes,
    cq_quiet_periods,
    cq_calls,
});
record!(WorkedSince {
    kind,
    first_date,
    last_date
});
record!(OperatingStrategyBands { bands });
record!(DXCCEntityEntry { kind, value, bands });
record!(DXCCEntityList { included, excluded });
record!(USStateFilter { included, excluded });
record!(CQDirectiveList { included, excluded });

choice!(AudioDirection { Input, Output });
choice!(Continent {
    Af,
    An,
    As,
    Eu,
    Na,
    Oc,
    Sa
});
choice!(OperatingMode { Ft8, Ft4 });
choice!(DecodeDepth { Fast, Normal, Deep });
choice!(Theme { Day, Dark, Night });
choice!(WaterfallRows {
    Detailed,
    Thin,
    Off
});
choice!(RadioKind { Cat, FlexRadio });
choice!(UDPMessage {
    Heartbeat,
    Status,
    Decode,
    Clear,
    QsoLogged,
    LoggedAdif,
    Close,
});
choice!(Activity {
    None,
    NaVhf,
    EuVhf,
    WwDigi,
    ArrlDigi,
    FieldDay,
    Rtty,
    Hound,
});
choice!(SplitOperation {
    NoSplit,
    Rig,
    FakeIt
});
choice!(DuplicateQSORule {
    PerBand,
    PerBandClassMode,
    PerCallsign,
    PerBandGrid,
});
choice!(PointsRule {
    OnePlusPer3000Km,
    OnePlusPer500KmUp,
    FieldDayPoints,
    VhfJanuary,
    VhfJuneSeptember,
    Kilometres,
    OnePerCallsign,
});
choice!(MultiplierRule {
    NoMultiplier,
    FieldPerBand,
    GridPerBand
});
choice!(CountedModes {
    Ft8Ft4,
    Digital,
    DigitalNoRtty,
    Any
});
choice!(WorkedBeforeThing {
    Dxcc,
    CallsignKey,
    GridKey,
    CqZone,
    ItuZone,
    Continent,
    Prefix,
});
choice!(WorkedBeforeScope {
    Ever,
    ThisBand,
    BandOperatingMode
});
choice!(WorkedBeforeBasis {
    NotWorked,
    NotConfirmed
});
choice!(RegionKind { All, Dx, Selected });
choice!(WindowKind { All, Today, FromTo });
choice!(DXCCEntityEntryKind { Prefix, DxccEntity });
choice!(QSOValueCriterion {
    MostWanted,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeDXCCEntityBandOperatingMode,
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeContinent,
    NotWorkedBeforePrefix,
    SnrBucket,
    Snr,
    Distance,
    HearsUs,
});
choice!(LeaveMode {
    Calls,
    UntilLogged,
    Contest
});
choice!(OperatorAlertSound {
    OldPhone,
    Bell,
    Chime,
    Beep
});

#[cfg(test)]
mod tests;

//! WsjtRustSettings::SettingsFiles: each kept part as the text of its file, and back; and the form
//! of each value in these files, for whoever else gives or takes the values of the settings as
//! JSON.

use crate::audio::{AudioDirection, NamedAudioEndpoint};
use crate::contest::{
    contest_highlights, Contest, ContestKeys, CountedModes, DuplicateQSORule, KeptContestKeys,
    MultiplierRule, PointsRule,
};
use crate::defaults;
use crate::json::{self, Json};
use crate::most_wanted::{whole, MostWantedList, MostWantedRow};
use crate::neighbours::{Activity, BandLevel, BandPower, SplitOperation};
use crate::storage::{KeptPart, KeptPartKind, KeptShackSettings};
use crate::store::{audio_last_names_ok, Store};
use crate::strategy::{
    builtin_operating_strategies, shipped_highlights, AutoKeys, CQDirectiveList, DXCCEntityEntry,
    DXCCEntityEntryKind, DXCCEntityList, HighlightClass, HighlightEntry, LeaveMode,
    OperatingStrategy, OperatorAlertSound, QSOValueCriterion, RankingKeys, RegionKind,
    USStateFilter, WindowKind, WorkedBeforeBasis, WorkedBeforeScope, WorkedBeforeThing,
    WorkedSince,
};
use crate::values::{
    AnswerCallers, CabrilloHeader, CatPlace, Continent, DecodeDepth, DisplaySettings,
    LoTWStationLocation, OperatingMode, RadioChoice, RadioKind, StationRecord, StationUIPlace,
    Theme, UDPMessage, UDPTarget, WantedEntry, WaterfallRows, WorkingFrequency,
};

/// The present FormNumber of the settings' files.
const FORM_NUMBER: i64 = 12;
/// The FormNumber of a file that carries none.
const FIRST_FORM_NUMBER: i64 = 1;
/// The last form in which shackSettings hold one station location, that of the callsign kept.
const LAST_FORM_OF_ONE_LOCATION: i64 = 2;
/// The last form with the former names of the kept AudioDrives.
const LAST_FORM_OF_FORMER_DRIVE_NAMES: i64 = 3;
/// The last form without the highlights of an operating strategy, a contest and its keys.
const LAST_FORM_WITHOUT_HIGHLIGHTS: i64 = 4;
/// The last form whose StationRecords hold a whole operating strategy.
const LAST_FORM_OF_WHOLE_STRATEGIES: i64 = 5;
/// The last form whose AutoKeys may give up a station by time.
const LAST_FORM_OF_GIVING_UP_BY_TIME: i64 = 6;
/// The last form whose AutoKeys do not say whether a station that works another one is left.
const LAST_FORM_WITHOUT_LEAVING_AT_ANOTHER: i64 = 7;
/// The last form with the former names of the "Move every" settings of AutoKeys.
const LAST_FORM_OF_FORMER_MOVE_NAMES: i64 = 8;
/// The last form with two criteria for a new DXCCEntity on the band.
const LAST_FORM_OF_TWO_DXCC_ON_BAND: i64 = 10;
/// leaveCalls of AutoKeys that gave up by time.
const LEAVE_CALLS_IN_PLACE_OF_TIME: i64 = 10;
/// The member that holds the FormNumber.
const FORM_NUMBER_MEMBER: &str = "form_number";

/// What a file holds, with the FormNumber it was written in where that is an earlier one
/// ('CL-005-21').
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct InForm<T> {
    pub(crate) value: T,
    pub(crate) earlier_form: Option<i64>,
}

/// The members of a file of the form `form` as the present form has them, `part` the kind of its
/// part, absent for the small file; `None` where they cannot be converted, those of a newer form
/// among them. The one place that knows what a member was once named or how it was once written.
fn converted(
    form: i64,
    part: Option<KeptPartKind>,
    mut members: Vec<(String, Json)>,
) -> Option<Vec<(String, Json)>> {
    if !(FIRST_FORM_NUMBER..=FORM_NUMBER).contains(&form) {
        return None;
    }
    if part == Some(KeptPartKind::ShackSettings) {
        if form <= LAST_FORM_OF_ONE_LOCATION {
            locations_of_one(&mut members)?;
        }
        if form <= LAST_FORM_OF_FORMER_DRIVE_NAMES {
            drives_of_former_names(&mut members);
        }
        if form <= LAST_FORM_OF_WHOLE_STRATEGIES {
            names_of_whole_strategies(&mut members)?;
        }
        one_switch_of_spots(&mut members);
    }
    if form <= LAST_FORM_WITHOUT_HIGHLIGHTS {
        for (_, value) in &mut members {
            drop_highlights(value);
        }
    }
    if form <= LAST_FORM_OF_GIVING_UP_BY_TIME {
        for (_, value) in &mut members {
            calls_in_place_of_time(value);
        }
    }
    if form <= LAST_FORM_WITHOUT_LEAVING_AT_ANOTHER {
        let of_strategies = part == Some(KeptPartKind::OperatingStrategies);
        for (_, value) in &mut members {
            leaving_at_another_as_shipped(value, of_strategies);
        }
    }
    if form <= LAST_FORM_OF_FORMER_MOVE_NAMES {
        for (_, value) in &mut members {
            moves_of_former_names(value);
        }
    }
    if form <= LAST_FORM_OF_TWO_DXCC_ON_BAND {
        for (_, value) in &mut members {
            one_dxcc_on_band(value);
        }
    }
    Some(members)
}

/// Gives the two former criteria for a new DXCCEntity on the band their one present name in the
/// order of every RankingKeys in the value, whether they are of an operating strategy, a contest or
/// the keys kept for one. Of both in one order the first keeps its place.
fn one_dxcc_on_band(value: &mut Json) {
    const FORMER: &str = "not_worked_before_dxcc_entity_band_operating_mode";
    match value {
        Json::Object(members) => {
            for (name, value) in members {
                match value {
                    Json::Array(order) if name == "order" => {
                        let present = QSOValueCriterion::NotWorkedBeforeDXCCEntityBand.to_json();
                        let former = Json::String(FORMER.to_owned());
                        let mut is_there = false;
                        order.retain_mut(|criterion| {
                            if *criterion == former {
                                *criterion = present.clone();
                            }
                            *criterion != present || !std::mem::replace(&mut is_there, true)
                        });
                    }
                    value => one_dxcc_on_band(value),
                }
            }
        }
        Json::Array(values) => values.iter_mut().for_each(one_dxcc_on_band),
        _ => {}
    }
}

/// Gives the "Move every" settings of every AutoKeys in the value their present names, whether they
/// are of an operating strategy, a contest or the keys kept for one.
fn moves_of_former_names(value: &mut Json) {
    match value {
        Json::Object(members) => {
            for (former, present) in [
                ("move_every_heard", "move_every_psk_heard"),
                ("move_every_not_heard", "move_every_psk_not_heard"),
                ("move_every_no_reports", "move_every_no_psk_spots"),
            ] {
                // No member of these forms.
                let _ = take_json(members, present);
                if let Some(json) = take_json(members, former) {
                    members.push((present.to_owned(), json));
                }
            }
            for (_, value) in members {
                moves_of_former_names(value);
            }
        }
        Json::Array(values) => values.iter_mut().for_each(moves_of_former_names),
        _ => {}
    }
}

/// Takes `highlights`, no member of these forms, out of every object in the value; reading gives
/// each the shipped ones of its kind (`FromJson`).
fn drop_highlights(value: &mut Json) {
    match value {
        Json::Object(members) => {
            members.retain(|(name, _)| name != "highlights");
            for (_, value) in members {
                drop_highlights(value);
            }
        }
        Json::Array(values) => values.iter_mut().for_each(drop_highlights),
        _ => {}
    }
}

/// Lets every AutoKeys in the value that gives up by time give up by the count of calls, whether
/// they are of an operating strategy, a contest or the keys kept for one.
fn calls_in_place_of_time(value: &mut Json) {
    const MODE: &str = "leave_mode";
    match value {
        Json::Object(members) => {
            let by_time = |(name, value): &(String, Json)| {
                name == MODE && *value == Json::String("until_logged".to_owned())
            };
            if members.iter().any(by_time) {
                members.retain(|(name, _)| {
                    !matches!(name.as_str(), MODE | "gone_minutes" | "leave_calls")
                });
                members.push((MODE.to_owned(), LeaveMode::Calls.to_json()));
                members.push((
                    "leave_calls".to_owned(),
                    LEAVE_CALLS_IN_PLACE_OF_TIME.to_json(),
                ));
            }
            for (_, value) in members {
                calls_in_place_of_time(value);
            }
        }
        Json::Array(values) => values.iter_mut().for_each(calls_in_place_of_time),
        _ => {}
    }
}

/// Gives every AutoKeys in the value leaveWhenWorkingAnother as shipped: on in the operating
/// strategy Default, off in every other one, a contest and the keys kept for one. `of_strategies`:
/// the value is of the operating strategies; a contest may be named Default too.
fn leaving_at_another_as_shipped(value: &mut Json, of_strategies: bool) {
    const MEMBER: &str = "leave_when_working_another";
    match value {
        Json::Object(members) => {
            let is_default = of_strategies
                && members.iter().any(|(name, value)| {
                    name == "name"
                        && *value
                            == Json::String(builtin_operating_strategies::DEFAULT_NAME.to_owned())
                });
            for (name, value) in members {
                match value {
                    Json::Object(keys) if name == "auto_keys" => {
                        // No member of these forms.
                        let _ = take_json(keys, MEMBER);
                        keys.push((MEMBER.to_owned(), Json::Bool(is_default)));
                    }
                    value => leaving_at_another_as_shipped(value, of_strategies),
                }
            }
        }
        Json::Array(values) => {
            for value in values {
                leaving_at_another_as_shipped(value, of_strategies);
            }
        }
        _ => {}
    }
}

/// Gives the kept AudioDrives of an earlier form their present names.
fn drives_of_former_names(members: &mut Vec<(String, Json)>) {
    for (former, present) in [
        ("kept_tx_levels", "kept_audio_drives"),
        ("kept_common_tx_level", "kept_common_audio_drive"),
    ] {
        // No member of these forms.
        let _ = take_json(members, present);
        if let Some(json) = take_json(members, former) {
            members.push((present.to_owned(), json));
        }
    }
}

/// Takes `psk_spots_used`, a former second switch of the spots in every form up to the present
/// one, together with `psk_spots_read`: the one switch is on only where both were.
fn one_switch_of_spots(members: &mut Vec<(String, Json)>) {
    const READ: &str = "psk_spots_read";
    if take_json(members, "psk_spots_used") == Some(Json::Bool(false)) {
        let _ = take_json(members, READ);
        members.push((READ.to_owned(), Json::Bool(false)));
    }
}

/// Puts the name of the operating strategy in the place of the whole one in each StationRecord of
/// an earlier form. A value of another kind than a list of objects is left to the reading, which
/// refuses it.
fn names_of_whole_strategies(members: &mut [(String, Json)]) -> Option<()> {
    const NAME: &str = "selected_strategy_name";
    let records = members.iter_mut().find_map(|(member, value)| match value {
        Json::Array(records) if member == "station_records" => Some(records),
        _ => None,
    });
    for record in records.into_iter().flatten() {
        let Json::Object(record) = record else {
            continue;
        };
        // No member of these forms.
        let _ = take_json(record, NAME);
        if let Some(strategy) = take_json(record, "selected_strategy") {
            let name = take_json(&mut object_of(strategy).ok()?, "name");
            record.extend(name.map(|name| (NAME.to_owned(), name)));
        }
    }
    Some(())
}

/// Puts `lotw_station_locations` in the place of the one location of an earlier form, which is that
/// of the callsign kept; without a callsign it is passed over.
fn locations_of_one(members: &mut Vec<(String, Json)>) -> Option<()> {
    const LOCATIONS: &str = "lotw_station_locations";
    // No member of these forms.
    let _ = take_json(members, LOCATIONS);
    let name = take::<Option<String>>(members, "lotw_station_location").ok()?;
    let callsign = members.iter().find_map(|(member, value)| match value {
        Json::String(callsign) if member == "callsign" => Some(callsign.clone()),
        _ => None,
    });
    let given = |text: &String| !text.is_empty();
    if let (Some(callsign), Some(name)) = (callsign.filter(given), name.filter(given)) {
        let locations = vec![LoTWStationLocation { callsign, name }];
        members.push((LOCATIONS.to_owned(), locations.to_json()));
    }
    Some(())
}

/// The text of a kept part's file.
pub(crate) fn text_of(part: &KeptPart) -> String {
    match part {
        KeptPart::ShackSettings(kept) => match kept.to_json() {
            Json::Object(members) => file_text(members),
            _ => unreachable!("shackSettings are written as an object"),
        },
        KeptPart::OperatingStrategies {
            strategies,
            strategies_revision,
        } => object(&[
            ("operating_strategies", strategies),
            ("strategies_revision", strategies_revision),
        ]),
        KeptPart::WantedList {
            wanted_list,
            wanted_list_revision,
        } => object(&[
            ("wanted_list", wanted_list),
            ("wanted_list_revision", wanted_list_revision),
        ]),
        KeptPart::MostWantedList(list) => object(&[("date", &list.date), ("rows", &list.rows)]),
        KeptPart::ContestFile(contests) => object(&[("contests", contests)]),
        KeptPart::CountryFile(text) => text.clone(),
        KeptPart::AudioLastNames(names) => object(&[("audio_last_names", names)]),
    }
}

/// The part of a kind its file's bytes hold; `None` where they are not of its form.
pub(crate) fn part_of(kind: KeptPartKind, bytes: Vec<u8>) -> Option<InForm<KeptPart>> {
    if kind == KeptPartKind::CountryFile {
        return Some(InForm {
            value: KeptPart::CountryFile(String::from_utf8(bytes).ok()?),
            earlier_form: None,
        });
    }
    let read = members_of(Some(kind), bytes)?;
    Some(InForm {
        value: part_with(kind, read.value).ok()?,
        earlier_form: read.earlier_form,
    })
}

fn part_with(
    kind: KeptPartKind,
    mut members: Vec<(String, Json)>,
) -> Result<KeptPart, FaultyField> {
    Ok(match kind {
        KeptPartKind::ShackSettings => {
            KeptPart::ShackSettings(Box::new(FromJson::read(Json::Object(members))?))
        }
        KeptPartKind::MostWantedList => KeptPart::MostWantedList(MostWantedList {
            rows: take(&mut members, "rows")?,
            date: take(&mut members, "date")?,
        }),
        KeptPartKind::OperatingStrategies => KeptPart::OperatingStrategies {
            strategies: take(&mut members, "operating_strategies")?,
            strategies_revision: take(&mut members, "strategies_revision")?,
        },
        KeptPartKind::WantedList => KeptPart::WantedList {
            wanted_list: take(&mut members, "wanted_list")?,
            wanted_list_revision: take(&mut members, "wanted_list_revision")?,
        },
        KeptPartKind::ContestFile => KeptPart::ContestFile(take(&mut members, "contests")?),
        KeptPartKind::AudioLastNames => {
            let names: Vec<NamedAudioEndpoint> = take(&mut members, "audio_last_names")?;
            // Whether the file can be used decides whether its first change owes a copy.
            if !audio_last_names_ok(&names) {
                return Err(FaultyField::default().in_member("audio_last_names"));
            }
            KeptPart::AudioLastNames(names)
        }
        // Its file is no JSON.
        KeptPartKind::CountryFile => return Err(FaultyField::default()),
    })
}

/// The members of a file's one object in the present form, `part` the kind of its part, absent for
/// the small file; `None` where the bytes are not one, an object in it has one name twice, or its
/// form cannot be read. A member the form does not name stays untaken, and so is passed over.
fn members_of(part: Option<KeptPartKind>, bytes: Vec<u8>) -> Option<InForm<Vec<(String, Json)>>> {
    let mut members = match json::parse(&String::from_utf8(bytes).ok()?)? {
        json if !json.names_once() => return None,
        Json::Object(members) => members,
        _ => return None,
    };
    let form = take::<Option<i64>>(&mut members, FORM_NUMBER_MEMBER).ok()?;
    let form = form.unwrap_or(FIRST_FORM_NUMBER);
    Some(InForm {
        value: converted(form, part, members)?,
        earlier_form: (form < FORM_NUMBER).then_some(form),
    })
}

/// The text of the small file that names settingsDirectory.
pub(crate) fn directory_text(directory: &str) -> String {
    object(&[("settings_directory", &directory.to_owned())])
}

/// The directory the small file's bytes name; `None` where they are not of its form.
pub(crate) fn directory_of(bytes: Vec<u8>) -> Option<InForm<String>> {
    let mut read = members_of(None, bytes)?;
    Some(InForm {
        value: take(&mut read.value, "settings_directory").ok()?,
        earlier_form: read.earlier_form,
    })
}

/// Where a JSON value is not of the form asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FaultyField {
    /// The path from the value read down to the faulty one: the names of the members as the JSON
    /// has them, joined by ".", with the place of an item of a list in brackets, counted from 1
    /// (`working_frequencies[2].band`, `[3]`). A member that is missing is named, and of a name
    /// twice in one object the second. Empty: the value read itself.
    pub path: String,
}

impl FaultyField {
    /// The same field seen from the object that has the value read as its member `name`.
    pub fn in_member(self, name: &str) -> FaultyField {
        self.below(name)
    }

    /// The same field seen from the list that has the value read at `index`, counted from 0.
    pub fn in_list(self, index: usize) -> FaultyField {
        self.below(&format!("[{}]", index + 1))
    }

    fn below(self, step: &str) -> FaultyField {
        let joint = match self.path.chars().next() {
            None | Some('[') => "",
            Some(_) => ".",
        };
        FaultyField {
            path: format!("{step}{joint}{}", self.path),
        }
    }
}

/// A value read from the JSON the files of the settings keep it in
/// (WsjtRustSettings::SettingsFiles). Only the form is checked; the rules of the values are those
/// of a request to the settings.
pub trait FromJson: Sized {
    /// The value; where the JSON is not of its form or an object in it has one name twice, the
    /// first such field. A member the form does not name is passed over. A value of
    /// DisplaySettings or KeptShackSettings without a member has its value of the first start,
    /// a StationRecord without selected_strategy_name has the name of Default, one without
    /// ignore_list an empty one, and an OperatingStrategy, a Contest or ContestKeys without
    /// highlights has those its kind ships with.
    fn from_json(json: Json) -> Result<Self, FaultyField> {
        match json.name_twice() {
            Some(twice) => Err(twice),
            None => Self::read(json),
        }
    }

    /// `from_json` for JSON in which no object has one name twice.
    fn read(json: Json) -> Result<Self, FaultyField>;

    /// The value of a feature without a member, where its absence is of the form.
    fn absent() -> Option<Self> {
        None
    }
}

/// A value written as the JSON the files of the settings keep it in
/// (WsjtRustSettings::SettingsFiles).
pub trait ToJson {
    /// The value as the member of an object; `None` for an absent value, which has no member.
    fn member(&self) -> Option<Json> {
        Some(self.to_json())
    }

    /// The value as JSON.
    fn to_json(&self) -> Json;
}

fn object(members: &[(&str, &dyn ToJson)]) -> String {
    let members = members
        .iter()
        .filter_map(|(name, value)| Some(((*name).to_owned(), value.member()?)));
    file_text(members.collect())
}

/// The text of a file with these members and the present FormNumber.
fn file_text(mut members: Vec<(String, Json)>) -> String {
    members.insert(0, (FORM_NUMBER_MEMBER.to_owned(), FORM_NUMBER.to_json()));
    Json::Object(members).text()
}

/// Takes the member of a name out of an object's members.
pub(crate) fn take<T: FromJson>(
    members: &mut Vec<(String, Json)>,
    name: &str,
) -> Result<T, FaultyField> {
    let value = match take_json(members, name) {
        Some(json) => T::read(json),
        None => T::absent().ok_or_else(FaultyField::default),
    };
    value.map_err(|faulty| faulty.in_member(name))
}

/// The members of an object.
pub(crate) fn object_of(json: Json) -> Result<Vec<(String, Json)>, FaultyField> {
    match json {
        Json::Object(members) => Ok(members),
        _ => Err(FaultyField::default()),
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

impl FromJson for String {
    fn read(json: Json) -> Result<Self, FaultyField> {
        match json {
            Json::String(text) => Ok(text),
            _ => Err(FaultyField::default()),
        }
    }
}

impl ToJson for bool {
    fn to_json(&self) -> Json {
        Json::Bool(*self)
    }
}

impl FromJson for bool {
    fn read(json: Json) -> Result<Self, FaultyField> {
        match json {
            Json::Bool(value) => Ok(value),
            _ => Err(FaultyField::default()),
        }
    }
}

impl ToJson for i64 {
    fn to_json(&self) -> Json {
        Json::Number(self.to_string())
    }
}

impl FromJson for i64 {
    fn read(json: Json) -> Result<Self, FaultyField> {
        let value = match json {
            Json::Number(number) => number.parse().ok(),
            _ => None,
        };
        value.ok_or_else(FaultyField::default)
    }
}

impl ToJson for f64 {
    fn to_json(&self) -> Json {
        Json::Number(self.to_string())
    }
}

impl FromJson for f64 {
    fn read(json: Json) -> Result<Self, FaultyField> {
        let value = match json {
            Json::Number(number) => number.parse().ok().filter(|n: &f64| n.is_finite()),
            _ => None,
        };
        value.ok_or_else(FaultyField::default)
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Json {
        Json::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn read(json: Json) -> Result<Self, FaultyField> {
        let Json::Array(items) = json else {
            return Err(FaultyField::default());
        };
        let items = items.into_iter().enumerate();
        items
            .map(|(at, item)| T::read(item).map_err(|faulty| faulty.in_list(at)))
            .collect()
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

impl<T: FromJson> FromJson for Option<T> {
    fn read(json: Json) -> Result<Self, FaultyField> {
        T::read(json).map(Some)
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
/// given for it. A field with `or $absent` has that value without a member. With `else $first`,
/// a field without a member has its value in `$first`, but not
/// one named after `except`.
macro_rules! record {
    ($type:ident { $($field:ident $(as $name:literal)? $(or $absent:expr)?),* $(,)? }) => {
        record!(@write $type { $($field $($name)?),* });

        impl FromJson for $type {
            fn read(json: Json) -> Result<Self, FaultyField> {
                let mut members = object_of(json)?;
                Ok($type {
                    $($field: record!(
                        @take members, member_name!($field $($name)?) $(, $absent)?
                    )),*
                })
            }
        }
    };
    ($type:ident { $($field:ident),* $(,)? } else $first:expr $(, except $($always:ident),*)?) => {
        record!(@write $type { $($field),* });

        impl FromJson for $type {
            fn read(json: Json) -> Result<Self, FaultyField> {
                let mut members = object_of(json)?;
                let first: $type = $first;
                let always: &[&str] = &[$($(stringify!($always)),*)?];
                Ok($type {
                    $($field: {
                        let name = stringify!($field);
                        if always.contains(&name) || members.iter().any(|(n, _)| n == name) {
                            take(&mut members, name)?
                        } else {
                            first.$field
                        }
                    }),*
                })
            }
        }
    };
    (@take $members:ident, $name:expr) => {
        take(&mut $members, $name)?
    };
    (@take $members:ident, $name:expr, $absent:expr) => {
        take::<Option<_>>(&mut $members, $name)?.unwrap_or_else(|| $absent)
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

/// A row's numbers are kept as text (SettingsFiles).
impl ToJson for MostWantedRow {
    fn to_json(&self) -> Json {
        let member = |name: &str, number: i64| (name.to_owned(), Json::String(number.to_string()));
        Json::Object(vec![
            member("most_wanted_rank", self.most_wanted_rank),
            member("adif_number", self.adif_number),
        ])
    }
}

impl FromJson for MostWantedRow {
    fn read(json: Json) -> Result<Self, FaultyField> {
        let mut members = object_of(json)?;
        let mut number = |name| {
            whole(&take::<String>(&mut members, name)?)
                .ok_or_else(|| FaultyField::default().in_member(name))
        };
        Ok(MostWantedRow {
            most_wanted_rank: number("most_wanted_rank")?,
            adif_number: number("adif_number")?,
        })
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

        impl FromJson for $type {
            fn read(json: Json) -> Result<Self, FaultyField> {
                [$($type::$value),*]
                    .into_iter()
                    .find(|value| value.to_json() == json)
                    .ok_or_else(FaultyField::default)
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
    shack_id,
    psk_spots_read,
    psk_spots_broker,
    reception_reports_sent,
    revision,
    contest_keys,
    shack_continent,
    cq_words,
    cabrillo_header,
    working_frequencies,
    hold_tx,
    answer_callers,
    fox_verification_url,
    enable_ap,
    decode_depth,
    super_fox_tolerance,
    split,
    remember_tune_level,
    kept_audio_drives,
    kept_tune_levels,
    kept_tx_powers,
    kept_common_audio_drive,
    input_audio_endpoint,
    output_audio_endpoint,
    cat_place,
    flex_radio_address,
    flex_discovery_address,
    flex_register_port,
    udp_targets,
    tqsl_path,
    lotw_station_locations,
    web_bind,
    web_origin,
    selected_contest,
    contest_selected_at,
} else Store::first_shack_settings(), except shack_id, revision);
record!(StationRecord {
    station_letter,
    band,
    operating_mode,
    selected_strategy_name or builtin_operating_strategies::DEFAULT_NAME.to_owned(),
    special_activity,
    qso_exchange,
    rx_offset_hz as "rx_offset",
    tx_offset_hz as "tx_offset",
    tx_power,
    propagation_mode,
    ignore_list or Vec::new(),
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
    waterfall_callsigns,
} else defaults::display_settings());
record!(RadioChoice {
    model,
    kind,
    slices_offered
});
record!(CatPlace {
    container,
    usb_parent,
    serial_port,
    serial_rate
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
record!(LoTWStationLocation { callsign, name });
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
    operator_alert_sound,
    highlights or contest_highlights(),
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
    highlights or contest_highlights(),
});
record!(@write OperatingStrategy {
    name,
    ranking_keys,
    auto_keys,
    operator_alert_sound,
    highlights
});

/// The RankingKeys of an operating strategy kept without minimum_snr_db or skip_worked have the
/// shipped one; those of a contest, read as RankingKeys alone, keep none.
impl FromJson for OperatingStrategy {
    fn read(json: Json) -> Result<Self, FaultyField> {
        let mut members = object_of(json)?;
        let name = take(&mut members, "name")?;
        let mut ranking_keys: RankingKeys = take(&mut members, "ranking_keys")?;
        ranking_keys
            .minimum_snr_db
            .get_or_insert(builtin_operating_strategies::MINIMUM_SNR_DB);
        ranking_keys
            .skip_worked
            .get_or_insert(builtin_operating_strategies::SKIP_WORKED);
        Ok(OperatingStrategy {
            name,
            ranking_keys,
            auto_keys: take(&mut members, "auto_keys")?,
            operator_alert_sound: take(&mut members, "operator_alert_sound")?,
            highlights: take::<Option<_>>(&mut members, "highlights")?
                .unwrap_or_else(shipped_highlights),
        })
    }
}
record!(HighlightEntry {
    highlight_class,
    on,
    background
});
record!(RankingKeys {
    skip_worked,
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
});
record!(AutoKeys {
    leave_mode,
    leave_calls,
    tx_changes,
    leave_when_working_another,
    move_every_psk_heard,
    move_every_psk_not_heard,
    move_every_no_psk_spots,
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
record!(DXCCEntityEntry { kind, value });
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
choice!(AnswerCallers { AfterCq, Always });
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
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeGridField,
    NotWorkedBeforeGridFieldBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforePrefix,
    NotWorkedBeforePrefixBand,
    NotWorkedBeforeUSState,
    NotWorkedBeforeUSStateBand,
    SnrBucket,
    Snr,
    Distance,
    DistanceSteps3000Km,
    DistanceSteps500Km,
    HearsUs,
    Cq,
});
choice!(LeaveMode { Calls, Contest });
choice!(HighlightClass {
    ToOwnCallsign,
    NamesOwnCallsign,
    NotWorkedBeforeContinent,
    NotWorkedBeforeContinentBand,
    NotWorkedBeforeCQZone,
    NotWorkedBeforeCQZoneBand,
    NotWorkedBeforeItuZone,
    NotWorkedBeforeItuZoneBand,
    NotWorkedBeforeDXCCEntity,
    NotWorkedBeforeDXCCEntityBand,
    NotWorkedBeforeGrid,
    NotWorkedBeforeGridBand,
    NotWorkedBeforeCallsign,
    NotWorkedBeforeCallsignBand,
    Cq,
    NewMultiplier,
});
choice!(OperatorAlertSound {
    OldPhone,
    Bell,
    Chime,
    Beep
});

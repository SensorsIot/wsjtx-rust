//! How the body of a request is read as an act.

use super::Features;
use crate::flows::{ShackAct, ShackActName, StationAct, StationActName};
use crate::neighbours::{SetLogFields, SetOperatingMode, SetOperatingStrategy, SetSpecialActivity};
use crate::port::{
    EmergencyHaltRequest, RankedMessageRef, SetAuto, ShackCloseAnswer, StationChosen,
};
use wsjt_rust_qso::{HaltQSO, MoveToFreeSlot, SetTxOffset, StartCQ};
use wsjt_rust_radiocontroller::{ChooseBand, SetAudioDrive, SetTxPower, SliceLostAnswer};
use wsjt_rust_ranking::{ClearIgnoreList, ClearOperatorAlerts, DXpeditionAddressee, IgnoreCommand};
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::{
    CreateEntry, CreateSettings, DeleteEntry, DisplaySettingChange, FaultyField, FromJson, Json,
    ListAudioEndpoints, ReplaceContestFile, ResetFrequencies, SaveShack, SelectContest,
    SettingChange, SettingsCollection, StationLetter, ToJson, UpdateCountryFile, UpdateEntry,
    UpdateMostWanted, UseShippedContests,
};
use wsjt_rust_shacklog::{DXCallGiven, ExportCabrillo, ExportLog, LogAgain};
use wsjt_rust_transmit::{FindLevel, SetTune};

type Read<T> = Result<T, FaultyField>;

fn fault(name: &str) -> FaultyField {
    FaultyField::default().in_member(name)
}

/// The features of a request, each taken once.
struct Body(Features);

impl Body {
    /// The body of a request with these features and no other, in the order of their definition; a
    /// "?" stands after one that may be absent. A name that comes twice is a member no feature has.
    fn of(mut given: Features, features: &[&str]) -> Read<Self> {
        let mut taken = Features::new();
        let mut missing = None;
        for feature in features {
            let name = feature.trim_end_matches('?');
            match given.iter().position(|(given, _)| given == name) {
                Some(at) => taken.push(given.remove(at)),
                None if name == *feature => missing = missing.or(Some(name)),
                None => {}
            }
        }
        if let Some((unknown, _)) = given.first() {
            return Err(fault(unknown));
        }
        match missing {
            Some(name) => Err(fault(name)),
            None => Ok(Self(taken)),
        }
    }

    fn json(&mut self, name: &str) -> Option<Json> {
        let at = self.0.iter().position(|(given, _)| given == name)?;
        Some(self.0.remove(at).1)
    }

    /// A feature read by `read`; one that is absent is `fault`, since `of` has let it through only
    /// where `may` takes it.
    fn with<T>(&mut self, name: &str, read: impl FnOnce(Json) -> Read<T>) -> Read<T> {
        let json = self.json(name).ok_or_else(|| fault(name))?;
        read(json).map_err(|faulty| faulty.in_member(name))
    }

    /// A feature that must be there.
    fn must<T: FromJson + ToJson>(&mut self, name: &str) -> Read<T> {
        self.with(name, value)
    }

    /// A feature that may be absent.
    fn may<T: FromJson + ToJson>(&mut self, name: &str) -> Read<Option<T>> {
        match self.json(name) {
            Some(json) => value(json)
                .map(Some)
                .map_err(|faulty| faulty.in_member(name)),
            None => Ok(None),
        }
    }
}

/// A value in the form of the settings' files, without a member the form does not name: a file's
/// reader passes over one, a request with one is refused.
fn value<T: FromJson + ToJson>(json: Json) -> Read<T> {
    let value = T::from_json(json.clone())?;
    match unnamed(&json, &value.to_json()) {
        Some(faulty) => Err(faulty),
        None => Ok(value),
    }
}

/// The first member of `given` that the same value as it is written has not.
fn unnamed(given: &Json, written: &Json) -> Option<FaultyField> {
    match (given, written) {
        (Json::Object(given), Json::Object(written)) => given.iter().find_map(|(name, value)| {
            let within = match written.iter().find(|(known, _)| known == name) {
                Some((_, written)) => unnamed(value, written)?,
                None => FaultyField::default(),
            };
            Some(within.in_member(name))
        }),
        (Json::Array(given), Json::Array(written)) => given
            .iter()
            .zip(written)
            .enumerate()
            .find_map(|(at, (given, written))| Some(unnamed(given, written)?.in_list(at))),
        _ => None,
    }
}

/// A value that may be set to absent, which `null` says.
fn may_be_absent<T: FromJson + ToJson>(json: Json) -> Read<Option<T>> {
    match json {
        Json::Null => Ok(None),
        json => value(json).map(Some),
    }
}

/// A frequency or an offset: a whole number of Hz, as SettingsFiles writes one.
fn hz(json: Json) -> Read<f64> {
    let whole: i64 = value(json)?;
    // Every whole number of Hz a radio or an offset can have is one an f64 holds exactly.
    Ok(whole as f64)
}

/// One of the literals, by its name on the link.
fn literal<T: Copy>(json: Json, literals: &[(&str, T)]) -> Read<T> {
    let name: String = value(json)?;
    let found = literals.iter().find(|(literal, _)| *literal == name);
    found
        .map(|(_, literal)| *literal)
        .ok_or_else(FaultyField::default)
}

fn letter(json: Json) -> Read<StationLetter> {
    use StationLetter::{A, B, C, D, E, F};
    literal(
        json,
        &[("A", A), ("B", B), ("C", C), ("D", D), ("E", E), ("F", F)],
    )
}

fn collection(json: Json) -> Read<SettingsCollection> {
    use SettingsCollection as C;
    literal(
        json,
        &[
            ("operating_strategies", C::OperatingStrategies),
            ("wanted_list", C::WantedList),
            ("working_frequencies", C::WorkingFrequencies),
            ("station_records", C::StationRecords),
            ("contest_keys", C::ContestKeys),
        ],
    )
}

/// The act of the ShackUI.
pub(super) fn shack_act(name: ShackActName, given: Features) -> Read<ShackAct> {
    let none = |given| Body::of(given, &[]);
    Ok(match name {
        ShackActName::EmergencyHaltRequest => {
            none(given)?;
            ShackAct::EmergencyHaltRequest(EmergencyHaltRequest)
        }
        ShackActName::ShackCloseAnswer => {
            none(given)?;
            ShackAct::ShackCloseAnswer(ShackCloseAnswer)
        }
        ShackActName::SetAudioDrive => {
            let mut body = Body::of(given, &["band", "drive_db"])?;
            ShackAct::SetAudioDrive(SetAudioDrive {
                band: body.must("band")?,
                drive_db: body.must("drive_db")?,
            })
        }
        ShackActName::SetTxPower => {
            let mut body = Body::of(given, &["band", "power_pct"])?;
            ShackAct::SetTxPower(SetTxPower {
                band: body.must("band")?,
                power_pct: body.must("power_pct")?,
            })
        }
        ShackActName::SliceLostAnswer => {
            let mut body = Body::of(given, &["letter", "open_new"])?;
            ShackAct::SliceLostAnswer(SliceLostAnswer {
                letter: body.with("letter", letter)?,
                open_new: body.must("open_new")?,
            })
        }
        ShackActName::ExportCabrillo => {
            let mut body = Body::of(given, &["contest_id"])?;
            ShackAct::ExportCabrillo(ExportCabrillo {
                contest_id: body.must("contest_id")?,
            })
        }
        ShackActName::ExportLog => {
            none(given)?;
            ShackAct::ExportLog(ExportLog)
        }
        // The link reads its parts itself; a body is none of them here.
        ShackActName::LogImport => return Err(fault("file")),
        ShackActName::ListAudioEndpoints => {
            none(given)?;
            ShackAct::ListAudioEndpoints(ListAudioEndpoints)
        }
        ShackActName::CreateSettings => {
            none(given)?;
            ShackAct::CreateSettings(CreateSettings)
        }
        ShackActName::SaveShack => ShackAct::SaveShack(save_shack(given)?),
        ShackActName::CreateEntry => ShackAct::CreateEntry(Box::new(create_entry(given)?)),
        ShackActName::UpdateEntry => {
            let mut body = Body::of(
                given,
                &[
                    "collection",
                    "expected_revision?",
                    "key",
                    "operating_strategy?",
                    "frequency?",
                    "station_record?",
                    "contest_keys?",
                ],
            )?;
            ShackAct::UpdateEntry(Box::new(UpdateEntry {
                collection: body.with("collection", collection)?,
                expected_revision: body.may("expected_revision")?,
                key: body.must("key")?,
                operating_strategy: body.may("operating_strategy")?,
                frequency: body.may("frequency")?,
                station_record: body.may("station_record")?,
                contest_keys: body.may("contest_keys")?,
            }))
        }
        ShackActName::DeleteEntry => ShackAct::DeleteEntry(delete_entry(given)?),
        ShackActName::ResetFrequencies => {
            let mut body = Body::of(given, &["expected_revision?"])?;
            ShackAct::ResetFrequencies(ResetFrequencies {
                expected_revision: body.may("expected_revision")?,
            })
        }
        ShackActName::ReplaceContestFile => {
            let mut body = Body::of(given, &["contests"])?;
            ShackAct::ReplaceContestFile(ReplaceContestFile {
                contests: body.must("contests")?,
            })
        }
        ShackActName::UseShippedContests => {
            none(given)?;
            ShackAct::UseShippedContests(UseShippedContests)
        }
        ShackActName::UpdateMostWanted => {
            none(given)?;
            ShackAct::UpdateMostWanted(UpdateMostWanted)
        }
        ShackActName::UpdateCountryFile => {
            none(given)?;
            ShackAct::UpdateCountryFile(UpdateCountryFile)
        }
    })
}

/// The act at the station.
pub(super) fn station_act(
    name: StationActName,
    station: StationLetter,
    given: Features,
) -> Read<StationAct> {
    let none = |given| Body::of(given, &[]);
    Ok(match name {
        StationActName::IgnoreCommand => {
            let mut body = Body::of(given, &["ignore_entry", "ignore"])?;
            StationAct::IgnoreCommand(IgnoreCommand {
                ignore_entry: body.must("ignore_entry")?,
                ignore: body.must("ignore")?,
            })
        }
        StationActName::ClearIgnoreList => {
            none(given)?;
            StationAct::ClearIgnoreList(ClearIgnoreList)
        }
        StationActName::ClearOperatorAlerts => {
            none(given)?;
            StationAct::ClearOperatorAlerts(ClearOperatorAlerts)
        }
        StationActName::StationChosen => {
            let mut body = Body::of(given, &["ranked_message", "cq_directive_confirmed"])?;
            StationAct::StationChosen(StationChosen {
                ranked_message: body.with("ranked_message", ranked_message)?,
                cq_directive_confirmed: body.must("cq_directive_confirmed")?,
            })
        }
        StationActName::DxCallGiven => {
            let mut body = Body::of(given, &["station_letter", "callsign"])?;
            let (station_letter, callsign) = (body.must("station_letter")?, body.must("callsign")?);
            StationAct::DxCallGiven(DXCallGiven {
                station_letter: own_letter(station_letter, station)?,
                callsign,
            })
        }
        StationActName::SetRxOffset => {
            let mut body = Body::of(given, &["frequency"])?;
            StationAct::SetRxOffset(SetRxOffset {
                frequency_hz: body.with("frequency", hz)?,
            })
        }
        StationActName::SetTxOffset => {
            let mut body = Body::of(given, &["frequency"])?;
            StationAct::SetTxOffset(SetTxOffset {
                frequency_hz: body.with("frequency", hz)?,
            })
        }
        StationActName::MoveToFreeSlot => {
            none(given)?;
            StationAct::MoveToFreeSlot(MoveToFreeSlot)
        }
        StationActName::HaltQso => {
            none(given)?;
            StationAct::HaltQso(HaltQSO)
        }
        StationActName::SetOperatingMode => {
            let mut body = Body::of(given, &["operating_mode"])?;
            StationAct::SetOperatingMode(SetOperatingMode {
                operating_mode: body.must("operating_mode")?,
            })
        }
        StationActName::SetOperatingStrategy => {
            let mut body = Body::of(given, &["name"])?;
            StationAct::SetOperatingStrategy(SetOperatingStrategy {
                name: body.must("name")?,
            })
        }
        StationActName::SetSpecialActivity => {
            let mut body = Body::of(given, &["special_activity", "qso_exchange?"])?;
            StationAct::SetSpecialActivity(SetSpecialActivity {
                special_activity: body.must("special_activity")?,
                qso_exchange: body.may("qso_exchange")?,
            })
        }
        StationActName::SetLogFields => {
            let mut body = Body::of(given, &["tx_power?", "propagation_mode?"])?;
            let fields = SetLogFields {
                tx_power: body.may("tx_power")?,
                propagation_mode: body.may("propagation_mode")?,
            };
            if !fields.tx_power.as_deref().map_or(true, is_tx_power) {
                return Err(fault("tx_power"));
            }
            let mode = fields.propagation_mode.as_deref();
            if !mode.map_or(true, |mode| PROPAGATION_MODES.contains(&mode)) {
                return Err(fault("propagation_mode"));
            }
            StationAct::SetLogFields(fields)
        }
        StationActName::SetTune => {
            let mut body = Body::of(given, &["enabled", "tx_offset?"])?;
            let enabled = body.must("enabled")?;
            let offset = body.json("tx_offset").map(hz).transpose();
            StationAct::SetTune(SetTune {
                enabled,
                tx_offset_hz: offset.map_err(|faulty| faulty.in_member("tx_offset"))?,
            })
        }
        StationActName::FindLevel => {
            none(given)?;
            StationAct::FindLevel(FindLevel)
        }
        StationActName::EmergencyHaltRequest => {
            none(given)?;
            StationAct::EmergencyHaltRequest(EmergencyHaltRequest)
        }
        StationActName::StartCq => {
            none(given)?;
            StationAct::StartCq(StartCQ)
        }
        StationActName::SetAuto => {
            let mut body = Body::of(given, &["on"])?;
            StationAct::SetAuto(SetAuto {
                on: body.must("on")?,
            })
        }
        StationActName::LogAgain => {
            let mut body = Body::of(given, &["station_letter"])?;
            let station_letter = body.must("station_letter")?;
            StationAct::LogAgain(LogAgain {
                station_letter: own_letter(station_letter, station)?,
            })
        }
        StationActName::SaveShack => StationAct::SaveShack(save_shack(given)?),
        StationActName::CreateEntry => StationAct::CreateEntry(Box::new(create_entry(given)?)),
        StationActName::DeleteEntry => StationAct::DeleteEntry(delete_entry(given)?),
        StationActName::SelectContest => {
            let mut body = Body::of(given, &["contest_id?"])?;
            StationAct::SelectContest(SelectContest {
                contest_id: body.may("contest_id")?,
            })
        }
        StationActName::ChooseBand => {
            let mut body = Body::of(given, &["band", "dial_frequency?"])?;
            StationAct::ChooseBand(ChooseBand {
                band: body.must("band")?,
                dial_frequency_hz: body.may("dial_frequency")?,
            })
        }
    })
}

/// The letter in a body, which is that of its route.
fn own_letter(given: String, station: StationLetter) -> Read<String> {
    if given == format!("{station:?}") {
        Ok(given)
    } else {
        Err(fault("station_letter"))
    }
}

/// The RankedMessage a StationChosen names.
fn ranked_message(json: Json) -> Read<RankedMessageRef> {
    let Json::Object(given) = json else {
        return Err(FaultyField::default());
    };
    let mut body = Body::of(
        given,
        &["source", "message_number", "dxpedition_addressee?"],
    )?;
    fn count<T: TryFrom<i64>>(json: Json) -> Read<T> {
        T::try_from(value(json)?).map_err(|_| FaultyField::default())
    }
    let source = body.with("source", count)?;
    let message_number = body.with("message_number", count)?;
    let addressee = |json| {
        literal(
            json,
            &[
                ("first_callsign", DXpeditionAddressee::FirstCallsign),
                ("second_callsign", DXpeditionAddressee::SecondCallsign),
            ],
        )
    };
    let dxpedition_addressee = body.json("dxpedition_addressee").map(addressee);
    Ok(RankedMessageRef {
        source,
        message_number,
        dxpedition_addressee: dxpedition_addressee
            .transpose()
            .map_err(|faulty| faulty.in_member("dxpedition_addressee"))?,
    })
}

/// OwnStation::txPower: a positive decimal of at most 16 characters.
fn is_tx_power(text: &str) -> bool {
    const CHARACTERS_MAX: usize = 16;
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    text.len() <= CHARACTERS_MAX
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
        && text.bytes().any(|b| (b'1'..=b'9').contains(&b))
}

/// The ADIF enumeration Propagation Mode, of which OwnStation::propagationMode is a value.
const PROPAGATION_MODES: [&str; 20] = [
    "AS", "AUE", "AUR", "BS", "ECH", "EME", "ES", "F2", "FAI", "GWAVE", "INTERNET", "ION", "IRL",
    "LOS", "MS", "RPT", "RS", "SAT", "TEP", "TR",
];

fn save_shack(given: Features) -> Read<SaveShack> {
    let mut body = Body::of(given, &["expected_revision?", "changes"])?;
    Ok(SaveShack {
        expected_revision: body.may("expected_revision")?,
        changes: body.with("changes", changes)?,
    })
}

fn create_entry(given: Features) -> Read<CreateEntry> {
    let mut body = Body::of(
        given,
        &[
            "collection",
            "expected_revision?",
            "operating_strategy?",
            "wanted?",
            "frequency?",
        ],
    )?;
    Ok(CreateEntry {
        collection: body.with("collection", collection)?,
        expected_revision: body.may("expected_revision")?,
        operating_strategy: body.may("operating_strategy")?,
        wanted: body.may("wanted")?,
        frequency: body.may("frequency")?,
    })
}

fn delete_entry(given: Features) -> Read<DeleteEntry> {
    let mut body = Body::of(given, &["collection", "expected_revision?", "key"])?;
    Ok(DeleteEntry {
        collection: body.with("collection", collection)?,
        expected_revision: body.may("expected_revision")?,
        key: body.must("key")?,
    })
}

fn changes(json: Json) -> Read<Vec<SettingChange>> {
    let Json::Array(changes) = json else {
        return Err(FaultyField::default());
    };
    let changes = changes.into_iter().enumerate().map(|(at, change)| {
        let one = match change {
            Json::Object(mut members) if members.len() == 1 => members.pop(),
            _ => None,
        };
        let (name, value) = one.ok_or_else(|| FaultyField::default().in_list(at))?;
        setting_change(&name, value).map_err(|faulty| faulty.in_member(&name).in_list(at))
    });
    changes.collect()
}

/// One change, by the name of its value. A name no kind of SettingChange carries is the settings' to
/// refuse ('CL-005-02').
fn setting_change(name: &str, json: Json) -> Read<SettingChange> {
    use DisplaySettingChange as D;
    use SettingChange as C;
    if let Some(display) = name.strip_prefix("display_settings.") {
        let change = match display {
            "theme" => D::Theme(value(json)?),
            "waterfall_rows" => D::WaterfallRows(value(json)?),
            "zero_db" => D::ZeroDb(value(json)?),
            "gain_db" => D::GainDb(value(json)?),
            "speed" => D::Speed(value(json)?),
            "flatten" => D::Flatten(value(json)?),
            "spectrum_line" => D::SpectrumLine(value(json)?),
            "signal_height_px" => D::SignalHeightPx(may_be_absent(json)?),
            "distance_in_miles" => D::DistanceInMiles(value(json)?),
            "alert_sound" => D::AlertSound(value(json)?),
            "alert_notification" => D::AlertNotification(value(json)?),
            "tx_messages_to_rx_frequency" => D::TxMessagesToRxFrequency(value(json)?),
            "show_fox_codes" => D::ShowFoxCodes(value(json)?),
            _ => return Ok(C::OtherName(name.to_owned())),
        };
        return Ok(C::DisplaySetting(change));
    }
    Ok(match name {
        "callsign" => C::Callsign(value(json)?),
        "grid_locator" => C::GridLocator(value(json)?),
        "operator_callsign" => C::OperatorCallsign(may_be_absent(json)?),
        "qso_comment" => C::QsoComment(may_be_absent(json)?),
        "retain_qso_comment" => C::RetainQsoComment(value(json)?),
        "retain_tx_power" => C::RetainTxPower(value(json)?),
        "retain_propagation_mode" => C::RetainPropagationMode(value(json)?),
        "radio" => C::Radio(may_be_absent(json)?),
        "slice_count" => C::SliceCount(value(json)?),
        "gui_client" => C::GuiClient(may_be_absent(json)?),
        "station_ui_places" => C::StationUIPlaces(value(json)?),
        "station_ui_shown" => C::StationUIShown(may_be_absent(json)?),
        "settings_directory" => C::SettingsDirectory(may_be_absent(json)?),
        "psk_spots_read" => C::PskSpotsRead(value(json)?),
        "psk_spots_used" => C::PskSpotsUsed(value(json)?),
        "psk_spots_broker" => C::PskSpotsBroker(may_be_absent(json)?),
        "reception_reports_sent" => C::ReceptionReportsSent(value(json)?),
        "shack_continent" => C::ShackContinent(may_be_absent(json)?),
        "cq_words" => C::CqWords(value(json)?),
        "cabrillo_header" => C::CabrilloHeader(Box::new(value(json)?)),
        "call_first" => C::CallFirst(value(json)?),
        "hold_tx" => C::HoldTx(value(json)?),
        "repetition_limit" => C::RepetitionLimit(value(json)?),
        "fox_verification_url" => C::FoxVerificationUrl(value(json)?),
        "enable_ap" => C::EnableAp(value(json)?),
        "decode_depth" => C::DecodeDepth(value(json)?),
        "super_fox_tolerance" => C::SuperFoxTolerance(value(json)?),
        "split" => C::Split(value(json)?),
        "remember_tune_level" => C::RememberTuneLevel(value(json)?),
        "kept_audio_drives" => C::KeptAudioDrives(value(json)?),
        "kept_tune_levels" => C::KeptTuneLevels(value(json)?),
        "kept_tx_powers" => C::KeptTxPowers(value(json)?),
        "kept_common_audio_drive" => C::KeptCommonAudioDrive(value(json)?),
        "input_audio_endpoint" => C::InputAudioEndpoint(may_be_absent(json)?),
        "output_audio_endpoint" => C::OutputAudioEndpoint(may_be_absent(json)?),
        "flex_radio_address" => C::FlexRadioAddress(may_be_absent(json)?),
        "flex_discovery_address" => C::FlexDiscoveryAddress(may_be_absent(json)?),
        "flex_register_port" => C::FlexRegisterPort(may_be_absent(json)?),
        "udp_targets" => C::UdpTargets(value(json)?),
        "tqsl_path" => C::TqslPath(may_be_absent(json)?),
        "lotw_station_location" => C::LotwStationLocation(may_be_absent(json)?),
        _ => C::OtherName(name.to_owned()),
    })
}

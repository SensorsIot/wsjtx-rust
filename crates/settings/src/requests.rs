//! Each request of settingsPort: what refuses it, in the order its rule gives, and the change
//! it makes ('CL-005-02', 'CL-005-07', 'CL-039-01', 'CL-005-18', 'CL-063-10').

use std::collections::HashSet;

use crate::contest::KeptContestKeys;
use crate::defaults;
use crate::most_wanted::utc_moment;
use crate::port::{
    CreateEntry, DeleteEntry, DisplaySettingChange, SaveShack, SelectContest, SettingChange,
    SettingsCollection, SettingsConnection, SettingsRefusal, SettingsRequest, UpdateEntry,
    WantedWorked, WhatRuns,
};
use crate::rules::{self, builtin_name_of, rule, Check};
use crate::seams::ShackSeam;
use crate::storage::KeptPartKind;
use crate::store::Store;
use crate::strategy::strategy_limits;
use crate::values::WantedEntry;

/// Why a request is refused.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Refusal {
    pub(crate) reason: SettingsRefusal,
    pub(crate) field: Option<String>,
    pub(crate) what_runs: Option<WhatRuns>,
}

fn invalid(field: Option<String>) -> Refusal {
    Refusal {
        reason: SettingsRefusal::InvalidSettings,
        field,
        what_runs: None,
    }
}

fn refused(reason: SettingsRefusal) -> Refusal {
    Refusal {
        reason,
        field: None,
        what_runs: None,
    }
}

fn in_use(what_runs: WhatRuns) -> Refusal {
    Refusal {
        reason: SettingsRefusal::InUse,
        field: None,
        what_runs: Some(what_runs),
    }
}

fn invalid_at(check: Check) -> Result<(), Refusal> {
    check.map_err(|field| invalid(Some(field)))
}

/// What a request not refused does.
#[derive(Debug)]
pub(crate) enum Action {
    /// The settings as `after` holds them, the parts that changed kept; with `directory` the small file
    /// names that settingsDirectory too.
    Keep {
        after: Box<Store>,
        parts: Vec<KeptPartKind>,
        directory: Option<Option<String>>,
    },
    /// Read the AudioEndpoints anew.
    List,
    /// Answer the question for new settings ('CL-005-24').
    Create,
    /// Fetch the MostWantedList.
    FetchMostWanted,
    /// Fetch the CountryFile.
    FetchCountryFile,
}

/// What a request is judged against.
pub(crate) struct Context<'a> {
    pub(crate) store: &'a Store,
    pub(crate) shack: &'a dyn ShackSeam,
    pub(crate) now_ms: i64,
}

fn is_operator(connection: SettingsConnection) -> bool {
    matches!(
        connection,
        SettingsConnection::SettingsUI(_) | SettingsConnection::ShackSettingsUI
    )
}

/// The request judged; the change it makes where none refuses it.
pub(crate) fn decide(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    request: &SettingsRequest,
) -> Result<Action, Refusal> {
    let operator_only = |action: Action| operator_connection(connection).map(|()| action);
    match request {
        SettingsRequest::ListAudioEndpoints(_) => operator_only(Action::List),
        SettingsRequest::CreateSettings(_) => operator_only(Action::Create),
        SettingsRequest::UpdateMostWanted(_) => operator_only(Action::FetchMostWanted),
        SettingsRequest::UpdateCountryFile(_) => operator_only(Action::FetchCountryFile),
        SettingsRequest::SaveShack(save) => save_shack(ctx, connection, save),
        SettingsRequest::WantedWorked(worked) => wanted_worked(ctx, connection, worked),
        SettingsRequest::CreateEntry(create) => create_entry(ctx, connection, create),
        SettingsRequest::UpdateEntry(update) => update_entry(ctx, connection, update),
        SettingsRequest::DeleteEntry(delete) => delete_entry(ctx, connection, delete),
        SettingsRequest::ResetFrequencies(reset) => {
            operator_connection(connection)?;
            revision_form(connection, reset.expected_revision)?;
            revision_matches(reset.expected_revision, ctx.store.values.revision)?;
            let mut after = ctx.store.clone();
            after.values.working_frequencies = defaults::working_frequencies();
            after.values.revision += 1;
            Ok(keep(after, KeptPartKind::ShackSettings))
        }
        SettingsRequest::ReplaceContestFile(replace) => {
            operator_connection(connection)?;
            no_contest_selected(ctx.store)?;
            invalid_at(rules::contest_file(&replace.contests, "contests"))?;
            let mut after = ctx.store.clone();
            after.contest_file = Some(replace.contests.clone());
            Ok(keep(after, KeptPartKind::ContestFile))
        }
        SettingsRequest::UseShippedContests(_) => {
            operator_connection(connection)?;
            no_contest_selected(ctx.store)?;
            let mut after = ctx.store.clone();
            after.contest_file = None;
            Ok(keep(after, KeptPartKind::ContestFile))
        }
        SettingsRequest::SelectContest(select) => select_contest(ctx, connection, select),
    }
}

/// The contest selected keeps the ContestFile it is of ('CL-005-18').
fn no_contest_selected(store: &Store) -> Result<(), Refusal> {
    match store.selected_contest {
        Some(_) => Err(refused(SettingsRefusal::ContestInForce)),
        None => Ok(()),
    }
}

/// The contest of the shack selected or ended ('CL-063-10'); a request that changes nothing keeps
/// no part.
fn select_contest(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    select: &SelectContest,
) -> Result<Action, Refusal> {
    if !matches!(connection, SettingsConnection::SettingsUI(_)) {
        return Err(invalid(None));
    }
    if any(ctx.shack.auto_on_at_stations()) {
        return Err(in_use(WhatRuns::Auto));
    }
    let store = ctx.store;
    let id = &select.contest_id;
    let known = |id: &String| store.values.contests.iter().any(|c| c.id == *id);
    if !id.as_ref().is_none_or(known) {
        return Err(refused(SettingsRefusal::EntryUnknown));
    }
    let mut after = store.clone();
    if *id == store.selected_contest {
        return Ok(Action::Keep {
            after: Box::new(after),
            parts: Vec::new(),
            directory: None,
        });
    }
    after.selected_contest = id.clone();
    after.values.contest_selected_at = id.as_ref().map(|_| utc_moment(ctx.now_ms));
    after.values.selection_end = None;
    Ok(keep(after, KeptPartKind::ShackSettings))
}

fn any(at_stations: Vec<bool>) -> bool {
    at_stations.into_iter().any(|on| on)
}

/// A request of a kind only the operator's and an agent's ShackUI carries.
fn operator_connection(connection: SettingsConnection) -> Result<(), Refusal> {
    if connection == SettingsConnection::ShackSettingsUI {
        Ok(())
    } else {
        Err(invalid(None))
    }
}

/// A CreateEntry or a DeleteEntry over a connection that carries it: the ShackUI's for every
/// collection, a StationUI's for the wanted list alone ('CL-005-07').
fn entry_connection(
    connection: SettingsConnection,
    collection: SettingsCollection,
) -> Result<(), Refusal> {
    match connection {
        SettingsConnection::ShackSettingsUI => Ok(()),
        SettingsConnection::SettingsUI(_) if collection == SettingsCollection::WantedList => Ok(()),
        _ => Err(invalid(Some("collection".into()))),
    }
}

fn keep(mut after: Store, part: KeptPartKind) -> Action {
    after.derive();
    Action::Keep {
        after: Box::new(after),
        parts: vec![part],
        directory: None,
    }
}

/// expectedRevision present exactly on the operator's and an agent's request.
fn revision_form(connection: SettingsConnection, expected: Option<i64>) -> Result<(), Refusal> {
    let wanted = is_operator(connection);
    rule(expected.is_some() == wanted, || "expectedRevision".into()).map_err(|f| invalid(Some(f)))
}

fn revision_matches(expected: Option<i64>, revision: i64) -> Result<(), Refusal> {
    match expected {
        Some(r) if r != revision => Err(refused(SettingsRefusal::RevisionConflict)),
        _ => Ok(()),
    }
}

/// The name a SaveShack writes for a change.
pub(crate) fn change_name(change: &SettingChange) -> String {
    use SettingChange as C;
    let name = match change {
        C::OtherName(name) => return name.clone(),
        C::DisplaySetting(d) => return format!("displaySettings.{}", display_name(d)),
        C::Callsign(_) => "callsign",
        C::GridLocator(_) => "gridLocator",
        C::OperatorCallsign(_) => "operatorCallsign",
        C::QsoComment(_) => "qsoComment",
        C::RetainQsoComment(_) => "retainQSOComment",
        C::RetainTxPower(_) => "retainTxPower",
        C::RetainPropagationMode(_) => "retainPropagationMode",
        C::Radio(_) => "radio",
        C::SliceCount(_) => "sliceCount",
        C::GuiClient(_) => "guiClient",
        C::StationUIPlaces(_) => "stationUIPlaces",
        C::StationUIShown(_) => "stationUIShown",
        C::SettingsDirectory(_) => "settingsDirectory",
        C::PskSpotsRead(_) => "pskSpotsRead",
        C::PskSpotsBroker(_) => "pskSpotsBroker",
        C::ReceptionReportsSent(_) => "receptionReportsSent",
        C::ShackContinent(_) => "shackContinent",
        C::CqWords(_) => "cqWords",
        C::CabrilloHeader(_) => "cabrilloHeader",
<<<<<<< HEAD
=======
        C::HoldTx(_) => "holdTx",
        C::AnswerCallers(_) => "answerCallers",
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
        C::FoxVerificationUrl(_) => "foxVerificationURL",
        C::EnableAp(_) => "enableAP",
        C::DecodeDepth(_) => "decodeDepth",
        C::SuperFoxTolerance(_) => "superFoxTolerance",
        C::Split(_) => "split",
        C::RememberTuneLevel(_) => "rememberTuneLevel",
        C::KeptAudioDrives(_) => "keptAudioDrives",
        C::KeptTuneLevels(_) => "keptTuneLevels",
        C::KeptTxPowers(_) => "keptTxPowers",
        C::KeptCommonAudioDrive(_) => "keptCommonAudioDrive",
        C::InputAudioEndpoint(_) => "inputAudioEndpoint",
        C::OutputAudioEndpoint(_) => "outputAudioEndpoint",
        C::CatPlace(_) => "catPlace",
        C::FlexRadioAddress(_) => "flexRadioAddress",
        C::FlexDiscoveryAddress(_) => "flexDiscoveryAddress",
        C::FlexRegisterPort(_) => "flexRegisterPort",
        C::UdpTargets(_) => "udpTargets",
        C::TqslPath(_) => "tqslPath",
        C::LotwStationLocations(_) => "lotwStationLocations",
    };
    name.to_owned()
}

fn display_name(change: &DisplaySettingChange) -> &'static str {
    use DisplaySettingChange as D;
    match change {
        D::Theme(_) => "theme",
        D::WaterfallRows(_) => "waterfallRows",
        D::ZeroDb(_) => "zeroDb",
        D::GainDb(_) => "gainDb",
        D::Speed(_) => "speed",
        D::Flatten(_) => "flatten",
        D::SpectrumLine(_) => "spectrumLine",
        D::SignalHeightPx(_) => "signalHeightPx",
        D::DistanceInMiles(_) => "distanceInMiles",
        D::AlertSound(_) => "alertSound",
        D::AlertNotification(_) => "alertNotification",
        D::TxMessagesToRxFrequency(_) => "txMessagesToRxFrequency",
        D::ShowFoxCodes(_) => "showFoxCodes",
        D::WaterfallCallsigns(_) => "waterfallCallsigns",
    }
}

/// The place of a change's value among the values of ShackSettings, a value of
/// displaySettings at its place in DisplaySettings.
fn change_order(change: &SettingChange) -> (u8, u8) {
    use SettingChange as C;
    let display = |d: &DisplaySettingChange| {
        use DisplaySettingChange as D;
        match d {
            D::Theme(_) => 0,
            D::WaterfallRows(_) => 1,
            D::ZeroDb(_) => 2,
            D::GainDb(_) => 3,
            D::Speed(_) => 4,
            D::Flatten(_) => 5,
            D::SpectrumLine(_) => 6,
            D::SignalHeightPx(_) => 7,
            D::DistanceInMiles(_) => 8,
            D::AlertSound(_) => 9,
            D::AlertNotification(_) => 10,
            D::TxMessagesToRxFrequency(_) => 11,
            D::ShowFoxCodes(_) => 12,
            D::WaterfallCallsigns(_) => 13,
        }
    };
    let major = match change {
        C::OtherName(_) => 0,
        C::Callsign(_) => 1,
        C::GridLocator(_) => 2,
        C::OperatorCallsign(_) => 3,
        C::QsoComment(_) => 4,
        C::RetainQsoComment(_) => 5,
        C::RetainTxPower(_) => 6,
        C::RetainPropagationMode(_) => 7,
        C::DisplaySetting(d) => return (8, display(d)),
        C::Radio(_) => 9,
        C::SliceCount(_) => 10,
        C::GuiClient(_) => 11,
        C::StationUIPlaces(_) => 12,
        C::StationUIShown(_) => 13,
        C::SettingsDirectory(_) => 14,
        C::PskSpotsRead(_) => 15,
        C::PskSpotsBroker(_) => 17,
        C::ReceptionReportsSent(_) => 18,
        C::ShackContinent(_) => 19,
        C::CqWords(_) => 20,
        C::CabrilloHeader(_) => 21,
<<<<<<< HEAD
=======
        C::HoldTx(_) => 23,
        C::AnswerCallers(_) => 24,
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
        C::FoxVerificationUrl(_) => 25,
        C::EnableAp(_) => 26,
        C::DecodeDepth(_) => 27,
        C::SuperFoxTolerance(_) => 28,
        C::Split(_) => 29,
        C::RememberTuneLevel(_) => 31,
        C::KeptAudioDrives(_) => 32,
        C::KeptTuneLevels(_) => 33,
        C::KeptTxPowers(_) => 34,
        C::KeptCommonAudioDrive(_) => 35,
        C::InputAudioEndpoint(_) => 36,
        C::OutputAudioEndpoint(_) => 37,
        // catPlace stands between outputAudioEndpoint and flexRadioAddress.
        C::CatPlace(_) => return (37, 1),
        C::FlexRadioAddress(_) => 38,
        C::FlexDiscoveryAddress(_) => 39,
        C::FlexRegisterPort(_) => 40,
        C::UdpTargets(_) => 41,
        C::TqslPath(_) => 42,
        C::LotwStationLocations(_) => 43,
    };
    (major, 0)
}

fn view_value(change: &SettingChange) -> bool {
    use DisplaySettingChange as D;
    matches!(
        change,
        SettingChange::StationUIShown(_)
            | SettingChange::StationUIPlaces(_)
            | SettingChange::DisplaySetting(
                D::ZeroDb(_)
                    | D::GainDb(_)
                    | D::Speed(_)
                    | D::SignalHeightPx(_)
                    | D::WaterfallCallsigns(_)
            )
    )
}

/// Whether the radio controller's keeping of this value counts as no change of the settings, so
/// that it refuses no change the operator makes meanwhile ('CL-005-07').
fn kept_uncounted(change: &SettingChange) -> bool {
    use SettingChange as C;
    matches!(
        change,
        C::CatPlace(_)
            | C::KeptAudioDrives(_)
            | C::KeptTuneLevels(_)
            | C::KeptTxPowers(_)
            | C::KeptCommonAudioDrive(_)
    )
}

/// Whether a connection carries a change of this value in a SaveShack.
fn carries(connection: SettingsConnection, change: &SettingChange) -> bool {
    use DisplaySettingChange as D;
    use SettingChange as C;
    match connection {
        SettingsConnection::ShackSettingsUI => true,
        SettingsConnection::SettingsUI(_) => matches!(
            change,
            C::DisplaySetting(
                D::ZeroDb(_)
                    | D::GainDb(_)
                    | D::Speed(_)
                    | D::SignalHeightPx(_)
                    | D::WaterfallCallsigns(_)
            )
        ),
        SettingsConnection::RadioControllerSettings => matches!(
            change,
            C::Radio(_)
                | C::CatPlace(_)
                | C::SliceCount(_)
                | C::KeptAudioDrives(_)
                | C::KeptTuneLevels(_)
                | C::KeptTxPowers(_)
                | C::KeptCommonAudioDrive(_)
        ),
        _ => false,
    }
}

fn save_shack(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    save: &SaveShack,
) -> Result<Action, Refusal> {
    let changes = &save.changes;
    if let Some(change) = changes.iter().find(|c| !carries(connection, c)) {
        return Err(invalid(Some(change_name(change))));
    }
    if changes.is_empty() && connection != SettingsConnection::ShackSettingsUI {
        return Err(invalid(Some("changes".into())));
    }
    let operator = is_operator(connection);
    let view = operator && !changes.is_empty() && changes.iter().all(view_value);
    let wants_revision = connection == SettingsConnection::ShackSettingsUI && !view;
    if save.expected_revision.is_some() != wants_revision {
        return Err(invalid(Some("expectedRevision".into())));
    }
    if changes.is_empty() {
        return Err(invalid(Some("changes".into())));
    }
    let mut ordered: Vec<&SettingChange> = changes.iter().collect();
    ordered.sort_by_key(|c| change_order(c));
    if operator {
        if let Some(what) = ordered.iter().find_map(|c| runs_for(ctx.shack, c)) {
            return Err(in_use(what));
        }
    }
    // A name the SaveShack may not name: catPlace is the radio controller's alone.
    let not_named = |c: &&SettingChange| match c {
        SettingChange::OtherName(_) => true,
        SettingChange::CatPlace(_) => operator,
        _ => false,
    };
    if let Some(change) = changes.iter().find(not_named) {
        return Err(invalid(Some(change_name(change))));
    }
    let mut names = HashSet::new();
    if let Some(change) = changes.iter().find(|c| !names.insert(change_name(c))) {
        return Err(invalid(Some(change_name(change))));
    }
    for change in ordered {
        invalid_at(change_rule(ctx, operator, change))?;
    }
    if !view {
        revision_matches(save.expected_revision, ctx.store.values.revision)?;
    }
    let mut after = ctx.store.clone();
    let mut directory = None;
    for change in changes {
        if let SettingChange::SettingsDirectory(d) = change {
            directory = Some(d.clone());
        }
        apply_change(&mut after, change);
    }
    // Another radio named forgets where the one before answered ('CL-005-02').
    if after.values.radio != ctx.store.values.radio {
        after.values.cat_place = None;
    }
    let uncounted = connection == SettingsConnection::RadioControllerSettings
        && changes.iter().all(kept_uncounted);
    if !view && !uncounted {
        after.values.revision += 1;
    }
    after.derive();
    Ok(Action::Keep {
        after: Box::new(after),
        parts: vec![KeptPartKind::ShackSettings],
        directory,
    })
}

/// What runs that uses the value of a change ('CL-119-09').
fn runs_for(shack: &dyn ShackSeam, change: &SettingChange) -> Option<WhatRuns> {
    let auto_or_qso = || {
        if any(shack.auto_on_at_stations()) {
            Some(WhatRuns::Auto)
        } else if any(shack.qso_active_at_stations()) {
            Some(WhatRuns::Qso)
        } else {
            None
        }
    };
    match change {
        SettingChange::Callsign(_) => auto_or_qso(),
        SettingChange::Radio(_)
        | SettingChange::FlexRadioAddress(_)
        | SettingChange::FlexDiscoveryAddress(_)
        | SettingChange::FlexRegisterPort(_)
        | SettingChange::GuiClient(_) => auto_or_qso().or_else(|| {
            if any(shack.on_air_at_stations()) {
                Some(WhatRuns::Transmission)
            } else if any(shack.tune_on_at_stations()) {
                Some(WhatRuns::Tune)
            } else {
                None
            }
        }),
        _ => None,
    }
}

/// The rule of the value a change names, its path from the setting's name.
fn change_rule(ctx: &Context<'_>, operator: bool, change: &SettingChange) -> Check {
    use DisplaySettingChange as D;
    use SettingChange as C;
    let name = change_name(change);
    let at = |ok: bool| rule(ok, || name.clone());
    let present = |value: &Option<String>, ok: fn(&str) -> bool| value.as_deref().is_none_or(ok);
    let not_empty: fn(&str) -> bool = |t| !t.is_empty();
    match change {
        C::OtherName(_) => at(false),
        C::Callsign(c) => at(rules::callsign_ok(c)),
        C::GridLocator(g) => at(rules::grid_ok(g)),
        C::OperatorCallsign(c) => at(present(c, rules::operator_callsign_ok)),
        C::QsoComment(c) => at(present(c, rules::qso_comment_ok)),
        C::DisplaySetting(d) => at(match *d {
            D::ZeroDb(v) => rules::zero_db_ok(v),
            D::GainDb(v) => rules::gain_db_ok(v),
            D::Speed(v) => rules::speed_ok(v),
            D::SignalHeightPx(v) => rules::signal_height_ok(v),
            _ => true,
        }),
        C::Radio(None) => Ok(()),
        C::Radio(Some(r)) if operator => at(ctx.store.values.radio_list.contains(r)),
        C::Radio(Some(r)) => rules::radio_choice(r, &name),
        C::SliceCount(n) => at(*n >= 1 && *n <= ctx.shack.slices_offered().min(6)),
        C::GuiClient(g) => at(present(g, not_empty)),
        C::StationUIPlaces(places) => rules::station_ui_places(places, &name),
        C::StationUIShown(s) => at(present(s, rules::letter_ok)),
        C::PskSpotsBroker(b) => at(present(b, rules::host_port_ok)),
        C::CqWords(words) => rules::cq_words(words, &name),
        C::CabrilloHeader(header) => rules::cabrillo_header(header, &name),
        C::FoxVerificationUrl(url) => at(rules::url_ok(url)),
        C::SuperFoxTolerance(n) => at(rules::super_fox_tolerance_ok(*n)),
        C::KeptAudioDrives(levels) | C::KeptTuneLevels(levels) => rules::band_levels(levels, &name),
        C::KeptTxPowers(powers) => rules::band_powers(powers, &name),
        C::KeptCommonAudioDrive(db) => at(rules::level_ok(*db)),
        C::InputAudioEndpoint(id) | C::OutputAudioEndpoint(id) => {
            at(present(id, rules::endpoint_id_ok))
        }
        C::CatPlace(p) => p.as_ref().map_or(Ok(()), |p| rules::cat_place(p, &name)),
        C::FlexRadioAddress(a) | C::FlexDiscoveryAddress(a) => at(present(a, rules::ipv4_ok)),
        C::FlexRegisterPort(p) => at(rules::flex_register_port_ok(*p)),
        C::UdpTargets(targets) => rules::udp_targets(targets, &name),
        C::TqslPath(p) => at(present(p, not_empty)),
        C::LotwStationLocations(locations) => rules::lotw_station_locations(locations, &name),
        C::SettingsDirectory(d) => at(present(d, rules::settings_directory_ok)),
        C::RetainQsoComment(_)
        | C::RetainTxPower(_)
        | C::RetainPropagationMode(_)
        | C::PskSpotsRead(_)
        | C::ReceptionReportsSent(_)
        | C::ShackContinent(_)
<<<<<<< HEAD
=======
        | C::HoldTx(_)
        | C::AnswerCallers(_)
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
        | C::EnableAp(_)
        | C::DecodeDepth(_)
        | C::Split(_)
        | C::RememberTuneLevel(_) => Ok(()),
    }
}

fn apply_change(store: &mut Store, change: &SettingChange) {
    use DisplaySettingChange as D;
    use SettingChange as C;
    let v = &mut store.values;
    match change.clone() {
        C::OtherName(_) => {}
        C::Callsign(x) => v.callsign = x,
        C::GridLocator(x) => v.grid_locator = x,
        C::OperatorCallsign(x) => v.operator_callsign = x,
        C::QsoComment(x) => v.qso_comment = x,
        C::RetainQsoComment(x) => v.retain_qso_comment = x,
        C::RetainTxPower(x) => v.retain_tx_power = x,
        C::RetainPropagationMode(x) => v.retain_propagation_mode = x,
        C::DisplaySetting(d) => {
            let s = &mut v.display_settings;
            match d {
                D::Theme(x) => s.theme = x,
                D::WaterfallRows(x) => s.waterfall_rows = x,
                D::ZeroDb(x) => s.zero_db = x,
                D::GainDb(x) => s.gain_db = x,
                D::Speed(x) => s.speed = x,
                D::Flatten(x) => s.flatten = x,
                D::SpectrumLine(x) => s.spectrum_line = x,
                D::SignalHeightPx(x) => s.signal_height_px = x,
                D::DistanceInMiles(x) => s.distance_in_miles = x,
                D::AlertSound(x) => s.alert_sound = x,
                D::AlertNotification(x) => s.alert_notification = x,
                D::TxMessagesToRxFrequency(x) => s.tx_messages_to_rx_frequency = x,
                D::ShowFoxCodes(x) => s.show_fox_codes = x,
                D::WaterfallCallsigns(x) => s.waterfall_callsigns = x,
            }
        }
        C::Radio(x) => v.radio = x,
        C::SliceCount(x) => v.slice_count = x,
        C::GuiClient(x) => v.gui_client = x,
        C::StationUIPlaces(x) => v.station_ui_places = x,
        C::StationUIShown(x) => v.station_ui_shown = x,
        C::SettingsDirectory(x) => v.settings_directory = x,
        C::PskSpotsRead(x) => v.psk_spots_read = x,
        C::PskSpotsBroker(x) => v.psk_spots_broker = x,
        C::ReceptionReportsSent(x) => v.reception_reports_sent = x,
        C::ShackContinent(x) => v.shack_continent = x,
        C::CqWords(x) => v.cq_words = x,
        C::CabrilloHeader(x) => v.cabrillo_header = *x,
<<<<<<< HEAD
=======
        C::HoldTx(x) => v.hold_tx = x,
        C::AnswerCallers(x) => v.answer_callers = x,
>>>>>>> 054f4c937df71ec89a59fee492a90585ea5e50ad
        C::FoxVerificationUrl(x) => v.fox_verification_url = x,
        C::EnableAp(x) => v.enable_ap = x,
        C::DecodeDepth(x) => v.decode_depth = x,
        C::SuperFoxTolerance(x) => v.super_fox_tolerance = x,
        C::Split(x) => v.split = x,
        C::RememberTuneLevel(x) => v.remember_tune_level = x,
        C::KeptAudioDrives(x) => v.kept_audio_drives = x,
        C::KeptTuneLevels(x) => v.kept_tune_levels = x,
        C::KeptTxPowers(x) => v.kept_tx_powers = x,
        C::KeptCommonAudioDrive(x) => v.kept_common_audio_drive = x,
        C::InputAudioEndpoint(x) => v.input_audio_endpoint = x,
        C::OutputAudioEndpoint(x) => v.output_audio_endpoint = x,
        C::CatPlace(x) => v.cat_place = x,
        C::FlexRadioAddress(x) => v.flex_radio_address = x,
        C::FlexDiscoveryAddress(x) => v.flex_discovery_address = x,
        C::FlexRegisterPort(x) => v.flex_register_port = x,
        C::UdpTargets(x) => v.udp_targets = x,
        C::TqslPath(x) => v.tqsl_path = x,
        C::LotwStationLocations(x) => v.lotw_station_locations = x,
    }
}

fn wanted_worked(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    worked: &WantedWorked,
) -> Result<Action, Refusal> {
    if !matches!(connection, SettingsConnection::RankingSettings(_)) {
        return Err(invalid(None));
    }
    let pattern = &worked.pattern;
    let exact = rules::wanted_pattern_ok(pattern) && !pattern.contains(['*', '?']);
    if !exact {
        return Err(invalid(Some("pattern".into())));
    }
    let list = &ctx.store.values.wanted_list;
    let Some(at) = list.iter().position(|e| &e.pattern == pattern) else {
        return Err(refused(SettingsRefusal::EntryUnknown));
    };
    let mut after = ctx.store.clone();
    after.values.wanted_list.remove(at);
    after.values.wanted_list_revision += 1;
    Ok(keep(after, KeptPartKind::WantedList))
}

/// The revision a collection is counted by.
fn collection_revision(store: &Store, collection: SettingsCollection) -> i64 {
    match collection {
        SettingsCollection::OperatingStrategies => store.values.strategies_revision,
        SettingsCollection::WantedList => store.values.wanted_list_revision,
        _ => store.values.revision,
    }
}

/// The part a collection is kept with, its revision raised by one change.
fn count_change(store: &mut Store, collection: SettingsCollection) -> KeptPartKind {
    match collection {
        SettingsCollection::OperatingStrategies => {
            store.values.strategies_revision += 1;
            KeptPartKind::OperatingStrategies
        }
        SettingsCollection::WantedList => {
            store.values.wanted_list_revision += 1;
            KeptPartKind::WantedList
        }
        SettingsCollection::StationRecords => KeptPartKind::ShackSettings,
        SettingsCollection::WorkingFrequencies | SettingsCollection::ContestKeys => {
            store.values.revision += 1;
            KeptPartKind::ShackSettings
        }
    }
}

/// The member features of an entry request against its collection: (name, present, taken).
fn member_features(
    collection: SettingsCollection,
    features: &[(&str, bool, SettingsCollection)],
) -> Result<(), Refusal> {
    for &(name, present, of) in features {
        if present != (of == collection) {
            return Err(invalid(Some(name.into())));
        }
    }
    Ok(())
}

/// Whether a station has selected the operator's own strategy of this name ('CL-119-09').
fn selected(shack: &dyn ShackSeam, name: &str) -> bool {
    shack
        .selected_strategies()
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(name))
}

fn own_index(store: &Store, key: &str) -> Option<usize> {
    store
        .own_strategies
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(key))
}

fn frequency_index(store: &Store, key: &str) -> Option<usize> {
    store
        .values
        .working_frequencies
        .iter()
        .position(|row| rules::frequency_key(row) == key)
}

fn create_entry(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    create: &CreateEntry,
) -> Result<Action, Refusal> {
    use SettingsCollection as S;
    entry_connection(connection, create.collection)?;
    if matches!(create.collection, S::StationRecords | S::ContestKeys) {
        return Err(invalid(Some("collection".into())));
    }
    revision_form(connection, create.expected_revision)?;
    member_features(
        create.collection,
        &[
            (
                "operatingStrategy",
                create.operating_strategy.is_some(),
                S::OperatingStrategies,
            ),
            ("wanted", create.wanted.is_some(), S::WantedList),
            (
                "frequency",
                create.frequency.is_some(),
                S::WorkingFrequencies,
            ),
        ],
    )?;
    let store = ctx.store;
    let mut after = store.clone();
    match create.collection {
        S::OperatingStrategies => {
            let strategy = create
                .operating_strategy
                .clone()
                .unwrap_or_else(|| unreachable!());
            if store.own_strategies.len() >= strategy_limits::OPERATING_STRATEGIES_MAX {
                return Err(refused(SettingsRefusal::CollectionFull));
            }
            invalid_at(rules::operating_strategy(
                &strategy,
                "",
                rules::strategy_name_ok,
            ))?;
            if builtin_name_of(&strategy.name).is_some()
                || own_index(store, &strategy.name).is_some()
            {
                return Err(refused(SettingsRefusal::EntryExists));
            }
            after.own_strategies.push(strategy);
        }
        S::WantedList => {
            let wanted = create.wanted.clone().unwrap_or_else(|| unreachable!());
            if store.values.wanted_list.len() >= strategy_limits::WANTED_LIST_MAX {
                return Err(refused(SettingsRefusal::CollectionFull));
            }
            invalid_at(rules::wanted_entry(&wanted, ""))?;
            if store
                .values
                .wanted_list
                .iter()
                .any(|e| e.pattern == wanted.pattern)
            {
                return Err(refused(SettingsRefusal::EntryExists));
            }
            after.values.wanted_list.push(WantedEntry {
                pattern: wanted.pattern,
                added_utc_ms: ctx.now_ms,
            });
        }
        S::WorkingFrequencies => {
            let row = create.frequency.clone().unwrap_or_else(|| unreachable!());
            invalid_at(rules::working_frequency(&row, ""))?;
            if frequency_index(store, &rules::frequency_key(&row)).is_some() {
                return Err(refused(SettingsRefusal::EntryExists));
            }
            after.values.working_frequencies.push(row);
        }
        S::StationRecords | S::ContestKeys => unreachable!(),
    }
    revision_matches(
        create.expected_revision,
        collection_revision(store, create.collection),
    )?;
    let part = count_change(&mut after, create.collection);
    Ok(keep(after, part))
}

fn update_entry(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    update: &UpdateEntry,
) -> Result<Action, Refusal> {
    use SettingsCollection as S;
    let station = match connection {
        SettingsConnection::ShackSettingsUI => None,
        SettingsConnection::StationSettings(letter) if update.collection == S::StationRecords => {
            Some(letter)
        }
        _ => return Err(invalid(Some("collection".into()))),
    };
    if station.is_none() && matches!(update.collection, S::WantedList | S::StationRecords) {
        return Err(invalid(Some("collection".into())));
    }
    revision_form(connection, update.expected_revision)?;
    if let Some(letter) = station {
        if update.key != format!("{letter:?}") {
            return Err(invalid(Some("key".into())));
        }
    }
    member_features(
        update.collection,
        &[
            (
                "operatingStrategy",
                update.operating_strategy.is_some(),
                S::OperatingStrategies,
            ),
            (
                "frequency",
                update.frequency.is_some(),
                S::WorkingFrequencies,
            ),
            (
                "stationRecord",
                update.station_record.is_some(),
                S::StationRecords,
            ),
            ("contestKeys", update.contest_keys.is_some(), S::ContestKeys),
        ],
    )?;
    let store = ctx.store;
    let key = update.key.as_str();
    let mut after = store.clone();
    match update.collection {
        S::OperatingStrategies => {
            let strategy = update
                .operating_strategy
                .clone()
                .unwrap_or_else(|| unreachable!());
            if let Some(builtin) = builtin_name_of(key) {
                invalid_at(rule(strategy.name == builtin, || "name".into()))?;
                invalid_at(rules::operating_strategy(&strategy, "", |_| true))?;
                after.builtin_changes.retain(|s| s.name != builtin);
                after.builtin_changes.push(strategy);
            } else {
                let at = own_index(store, key);
                if let Some(i) = at {
                    let own = &store.own_strategies[i];
                    if strategy.name != own.name && selected(ctx.shack, &own.name) {
                        return Err(in_use(WhatRuns::Selection));
                    }
                }
                let Some(i) = at else {
                    return Err(refused(SettingsRefusal::EntryUnknown));
                };
                invalid_at(rules::operating_strategy(
                    &strategy,
                    "",
                    rules::strategy_name_ok,
                ))?;
                let taken_elsewhere = builtin_name_of(&strategy.name).is_some()
                    || own_index(store, &strategy.name).is_some_and(|j| j != i);
                if taken_elsewhere {
                    return Err(refused(SettingsRefusal::EntryExists));
                }
                after.own_strategies[i] = strategy;
            }
        }
        S::WorkingFrequencies => {
            let row = update.frequency.clone().unwrap_or_else(|| unreachable!());
            let Some(i) = frequency_index(store, key) else {
                return Err(refused(SettingsRefusal::EntryUnknown));
            };
            invalid_at(rules::working_frequency(&row, ""))?;
            if frequency_index(store, &rules::frequency_key(&row)).is_some_and(|j| j != i) {
                return Err(refused(SettingsRefusal::EntryExists));
            }
            after.values.working_frequencies[i] = row;
        }
        S::StationRecords => {
            let record = update
                .station_record
                .clone()
                .unwrap_or_else(|| unreachable!());
            invalid_at(rules::station_record(&record, "", Some(key)))?;
            let records = &mut after.values.station_records;
            match records.iter().position(|r| r.station_letter == key) {
                Some(i) => records[i] = record,
                None => records.push(record),
            }
        }
        S::ContestKeys => {
            let keys = update
                .contest_keys
                .clone()
                .unwrap_or_else(|| unreachable!());
            if !store.file_in_use().iter().any(|c| c.id == key) {
                return Err(refused(SettingsRefusal::EntryUnknown));
            }
            invalid_at(rules::contest_keys(&keys, ""))?;
            let kept = &mut after.contest_keys;
            match kept.iter().position(|k| k.contest_id == key) {
                Some(i) => kept[i].keys = keys,
                None => kept.push(KeptContestKeys {
                    contest_id: key.to_owned(),
                    keys,
                }),
            }
        }
        S::WantedList => unreachable!(),
    }
    if station.is_none() {
        revision_matches(
            update.expected_revision,
            collection_revision(store, update.collection),
        )?;
    }
    let part = count_change(&mut after, update.collection);
    Ok(keep(after, part))
}

fn delete_entry(
    ctx: &Context<'_>,
    connection: SettingsConnection,
    delete: &DeleteEntry,
) -> Result<Action, Refusal> {
    use SettingsCollection as S;
    entry_connection(connection, delete.collection)?;
    if delete.collection == S::StationRecords {
        return Err(invalid(Some("collection".into())));
    }
    revision_form(connection, delete.expected_revision)?;
    let store = ctx.store;
    let key = delete.key.as_str();
    let mut after = store.clone();
    match delete.collection {
        S::OperatingStrategies => {
            if let Some(builtin) = builtin_name_of(key) {
                after.builtin_changes.retain(|s| s.name != builtin);
            } else {
                let Some(i) = own_index(store, key) else {
                    return Err(refused(SettingsRefusal::EntryUnknown));
                };
                if selected(ctx.shack, &store.own_strategies[i].name) {
                    return Err(in_use(WhatRuns::Selection));
                }
                after.own_strategies.remove(i);
            }
        }
        S::WantedList => {
            let Some(i) = store
                .values
                .wanted_list
                .iter()
                .position(|e| e.pattern == key)
            else {
                return Err(refused(SettingsRefusal::EntryUnknown));
            };
            after.values.wanted_list.remove(i);
        }
        S::WorkingFrequencies => {
            let Some(i) = frequency_index(store, key) else {
                return Err(refused(SettingsRefusal::EntryUnknown));
            };
            after.values.working_frequencies.remove(i);
        }
        S::ContestKeys => {
            if !store.file_in_use().iter().any(|c| c.id == key) {
                return Err(refused(SettingsRefusal::EntryUnknown));
            }
            after.contest_keys.retain(|k| k.contest_id != key);
        }
        S::StationRecords => unreachable!(),
    }
    revision_matches(
        delete.expected_revision,
        collection_revision(store, delete.collection),
    )?;
    let part = count_change(&mut after, delete.collection);
    Ok(keep(after, part))
}

//! What the settings hold, the parts they keep made of it, and those parts read back at the
//! shack's start.

use std::collections::HashSet;

use crate::audio::{AudioDirection, NamedAudioEndpoint};
use crate::contest::{contest_table, with_kept_keys, Contest, KeptContestKeys};
use crate::country::{bundled_country_file, read_country_file, status_of, CountryFileSource};
use crate::defaults;
use crate::most_wanted::kept_list_ok;
use crate::neighbours::HamlibRig;
use crate::part::ShackSettings;
use crate::port::{SelectionEnd, SettingsValues};
use crate::rules::{self, builtin_name_of, rule, Check};
use crate::storage::{KeptPart, KeptPartKind, KeptRead, KeptShackSettings};
use crate::strategy::{builtin_operating_strategies, strategy_limits, OperatingStrategy};
use crate::values::{
    CabrilloHeader, RenamedStrategy, RunDirectory, SavedPart, SettingsQuestion, WantedEntry,
};

/// What the settings hold: the values of the port and what they are made of.
#[derive(Debug, Clone)]
pub(crate) struct Store {
    pub(crate) values: SettingsValues,
    pub(crate) contest_keys: Vec<KeptContestKeys>,
    /// The saved values of the built-ins, each under its built-in's name.
    pub(crate) builtin_changes: Vec<OperatingStrategy>,
    /// The operator's own operating strategies, in their order.
    pub(crate) own_strategies: Vec<OperatingStrategy>,
    /// The operator's ContestFile in use; absent: the shipped one.
    pub(crate) contest_file: Option<Vec<Contest>>,
    /// The id of selectedContest.
    pub(crate) selected_contest: Option<String>,
    /// The text of the CountryFile fetched and kept; absent: the bundled one is in use.
    pub(crate) country_text: Option<String>,
}

impl Store {
    /// The settings at the first start, shackId `shack_id`.
    pub(crate) fn first_start(shack_id: String, rigs: &[HamlibRig]) -> Store {
        let country = bundled_country_file().clone();
        let status = status_of(&country, CountryFileSource::Bundled);
        let values = SettingsValues {
            callsign: ShackSettings::CALLSIGN.to_owned(),
            grid_locator: ShackSettings::GRID_LOCATOR.to_owned(),
            operating_strategies: Vec::new(),
            contests: Vec::new(),
            selected_contest: None,
            contest_selected_at: None,
            selection_end: None,
            working_frequencies: defaults::working_frequencies(),
            call_first: ShackSettings::CALL_FIRST,
            hold_tx: ShackSettings::HOLD_TX,
            repetition_limit: ShackSettings::REPETITION_LIMIT,
            fox_verification_url: ShackSettings::FOX_VERIFICATION_URL.to_owned(),
            enable_ap: ShackSettings::ENABLE_AP,
            decode_depth: ShackSettings::DECODE_DEPTH,
            super_fox_tolerance: ShackSettings::SUPER_FOX_TOLERANCE,
            split: ShackSettings::SPLIT,
            remember_tune_level: ShackSettings::REMEMBER_TUNE_LEVEL,
            kept_audio_drives: Vec::new(),
            kept_tune_levels: Vec::new(),
            kept_tx_powers: Vec::new(),
            kept_common_audio_drive: ShackSettings::KEPT_COMMON_AUDIO_DRIVE,
            most_wanted_list_in_use: None,
            country_file_in_use: country,
            wanted_list: Vec::new(),
            shack_continent: None,
            cq_words: Vec::new(),
            cabrillo_header: empty_cabrillo_header(),
            operator_callsign: None,
            qso_comment: None,
            retain_qso_comment: ShackSettings::RETAIN_QSO_COMMENT,
            retain_tx_power: ShackSettings::RETAIN_TX_POWER,
            retain_propagation_mode: ShackSettings::RETAIN_PROPAGATION_MODE,
            station_records: Vec::new(),
            radio: None,
            radio_list: defaults::radio_list(rigs),
            slice_count: ShackSettings::SLICE_COUNT,
            gui_client: None,
            station_ui_places: Vec::new(),
            station_ui_shown: None,
            settings_directory: None,
            // ShackSettings::new sets the run's.
            run_directory: RunDirectory {
                path: None,
                missing: false,
            },
            settings_question: SettingsQuestion::None,
            question_directory: None,
            display_settings: defaults::display_settings(),
            psk_spots_read: ShackSettings::PSK_SPOTS_READ,
            psk_spots_used: ShackSettings::PSK_SPOTS_USED,
            shack_id,
            psk_spots_broker: None,
            reception_reports_sent: ShackSettings::RECEPTION_REPORTS_SENT,
            revision: ShackSettings::REVISION,
            strategies_revision: ShackSettings::STRATEGIES_REVISION,
            wanted_list_revision: ShackSettings::WANTED_LIST_REVISION,
            unusable_saved: Vec::new(),
            renamed_strategies: Vec::new(),
            most_wanted_attribution: ShackSettings::MOST_WANTED_ATTRIBUTION.to_owned(),
            country_file_status: status,
            input_audio_endpoint: None,
            output_audio_endpoint: None,
            audio_endpoints: Vec::new(),
            audio_endpoint_failure: None,
            cat_place: None,
            flex_radio_address: None,
            flex_discovery_address: None,
            flex_register_port: None,
            udp_targets: defaults::udp_targets(),
            tqsl_path: None,
            lotw_station_location: None,
            web_bind: ShackSettings::WEB_BIND.to_owned(),
            web_origin: None,
        };
        let mut store = Store {
            values,
            contest_keys: Vec::new(),
            builtin_changes: Vec::new(),
            own_strategies: Vec::new(),
            contest_file: None,
            selected_contest: None,
            country_text: None,
        };
        store.derive();
        store
    }

    /// operatingStrategies, contests and selectedContest made anew from what they are made of; a
    /// selected contest the file in use lacks is deselected ('CL-063-10').
    pub(crate) fn derive(&mut self) {
        let mut strategies: Vec<OperatingStrategy> = builtin_operating_strategies()
            .into_iter()
            .map(|b| {
                self.builtin_changes
                    .iter()
                    .find(|c| c.name == b.name)
                    .cloned()
                    .unwrap_or(b)
            })
            .collect();
        strategies.extend(self.own_strategies.iter().cloned());
        self.values.operating_strategies = strategies;
        self.values.contests = self
            .file_in_use()
            .iter()
            .map(|c| with_kept_keys(c, &self.contest_keys))
            .collect();
        let selected = self.selected_contest.as_ref();
        self.values.selected_contest =
            selected.and_then(|id| self.values.contests.iter().find(|c| c.id == *id).cloned());
        if selected.is_some() && self.values.selected_contest.is_none() {
            self.selected_contest = None;
            self.values.contest_selected_at = None;
            self.values.selection_end = Some(SelectionEnd::ContestLeftOut);
        }
    }

    /// The contests of the ContestFile in use, without kept keys.
    pub(crate) fn file_in_use(&self) -> Vec<Contest> {
        self.contest_file.clone().unwrap_or_else(contest_table)
    }

    /// The kept part of a kind, as the settings now hold it; absent for a part with nothing
    /// to keep.
    pub(crate) fn part(
        &self,
        kind: KeptPartKind,
        audio_last_names: &[NamedAudioEndpoint],
    ) -> Option<KeptPart> {
        let v = &self.values;
        Some(match kind {
            KeptPartKind::ShackSettings => {
                KeptPart::ShackSettings(Box::new(self.kept_shack_settings()))
            }
            KeptPartKind::OperatingStrategies => KeptPart::OperatingStrategies {
                strategies: self
                    .builtin_changes
                    .iter()
                    .chain(&self.own_strategies)
                    .cloned()
                    .collect(),
                strategies_revision: v.strategies_revision,
            },
            KeptPartKind::WantedList => KeptPart::WantedList {
                wanted_list: v.wanted_list.clone(),
                wanted_list_revision: v.wanted_list_revision,
            },
            KeptPartKind::MostWantedList => {
                KeptPart::MostWantedList(v.most_wanted_list_in_use.clone()?)
            }
            KeptPartKind::ContestFile => KeptPart::ContestFile(self.contest_file.clone()?),
            KeptPartKind::CountryFile => KeptPart::CountryFile(self.country_text.clone()?),
            KeptPartKind::AudioLastNames => KeptPart::AudioLastNames(audio_last_names.to_vec()),
        })
    }

    /// Every part the settings hold, as they are written to a directory without settings.
    pub(crate) fn all_parts(&self, audio_last_names: &[NamedAudioEndpoint]) -> Vec<KeptPart> {
        [
            KeptPartKind::ShackSettings,
            KeptPartKind::OperatingStrategies,
            KeptPartKind::WantedList,
            KeptPartKind::MostWantedList,
            KeptPartKind::ContestFile,
            KeptPartKind::CountryFile,
            KeptPartKind::AudioLastNames,
        ]
        .into_iter()
        .filter_map(|kind| self.part(kind, audio_last_names))
        .collect()
    }

    /// shackSettings with the values at the first start, but for shackId, which is empty.
    pub(crate) fn first_shack_settings() -> KeptShackSettings {
        Store::first_start(String::new(), &[]).kept_shack_settings()
    }

    pub(crate) fn kept_shack_settings(&self) -> KeptShackSettings {
        let v = self.values.clone();
        KeptShackSettings {
            callsign: v.callsign,
            grid_locator: v.grid_locator,
            operator_callsign: v.operator_callsign,
            qso_comment: v.qso_comment,
            retain_qso_comment: v.retain_qso_comment,
            retain_tx_power: v.retain_tx_power,
            retain_propagation_mode: v.retain_propagation_mode,
            station_records: v.station_records,
            display_settings: v.display_settings,
            radio: v.radio,
            slice_count: v.slice_count,
            gui_client: v.gui_client,
            station_ui_places: v.station_ui_places,
            station_ui_shown: v.station_ui_shown,
            shack_id: v.shack_id,
            psk_spots_read: v.psk_spots_read,
            psk_spots_used: v.psk_spots_used,
            psk_spots_broker: v.psk_spots_broker,
            reception_reports_sent: v.reception_reports_sent,
            revision: v.revision,
            contest_keys: self.contest_keys.clone(),
            shack_continent: v.shack_continent,
            cq_words: v.cq_words,
            cabrillo_header: v.cabrillo_header,
            working_frequencies: v.working_frequencies,
            call_first: v.call_first,
            hold_tx: v.hold_tx,
            repetition_limit: v.repetition_limit,
            fox_verification_url: v.fox_verification_url,
            enable_ap: v.enable_ap,
            decode_depth: v.decode_depth,
            super_fox_tolerance: v.super_fox_tolerance,
            split: v.split,
            remember_tune_level: v.remember_tune_level,
            kept_audio_drives: v.kept_audio_drives,
            kept_tune_levels: v.kept_tune_levels,
            kept_tx_powers: v.kept_tx_powers,
            kept_common_audio_drive: v.kept_common_audio_drive,
            input_audio_endpoint: v.input_audio_endpoint,
            output_audio_endpoint: v.output_audio_endpoint,
            cat_place: v.cat_place,
            flex_radio_address: v.flex_radio_address,
            flex_discovery_address: v.flex_discovery_address,
            flex_register_port: v.flex_register_port,
            udp_targets: v.udp_targets,
            tqsl_path: v.tqsl_path,
            lotw_station_location: v.lotw_station_location,
            web_bind: v.web_bind,
            web_origin: v.web_origin,
            selected_contest: self.selected_contest.clone(),
            contest_selected_at: v.contest_selected_at,
        }
    }

    /// The kept shackSettings taken in the place of the values at the first start.
    fn take_shack_settings(&mut self, k: KeptShackSettings) {
        let v = &mut self.values;
        v.callsign = k.callsign;
        v.grid_locator = k.grid_locator;
        v.operator_callsign = k.operator_callsign;
        v.qso_comment = if k.retain_qso_comment {
            k.qso_comment
        } else {
            None
        };
        v.retain_qso_comment = k.retain_qso_comment;
        v.retain_tx_power = k.retain_tx_power;
        v.retain_propagation_mode = k.retain_propagation_mode;
        v.station_records = k.station_records;
        v.display_settings = k.display_settings;
        v.radio = k.radio;
        v.slice_count = k.slice_count;
        v.gui_client = k.gui_client;
        v.station_ui_places = k.station_ui_places;
        v.station_ui_shown = k.station_ui_shown;
        v.shack_id = k.shack_id;
        v.psk_spots_read = k.psk_spots_read;
        v.psk_spots_used = k.psk_spots_used;
        v.psk_spots_broker = k.psk_spots_broker;
        v.reception_reports_sent = k.reception_reports_sent;
        v.revision = k.revision;
        self.contest_keys = k.contest_keys;
        v.shack_continent = k.shack_continent;
        v.cq_words = k.cq_words;
        v.cabrillo_header = k.cabrillo_header;
        v.working_frequencies = k.working_frequencies;
        v.call_first = k.call_first;
        v.hold_tx = k.hold_tx;
        v.repetition_limit = k.repetition_limit;
        v.fox_verification_url = k.fox_verification_url;
        v.enable_ap = k.enable_ap;
        v.decode_depth = k.decode_depth;
        v.super_fox_tolerance = k.super_fox_tolerance;
        v.split = k.split;
        v.remember_tune_level = k.remember_tune_level;
        v.kept_audio_drives = k.kept_audio_drives;
        v.kept_tune_levels = k.kept_tune_levels;
        v.kept_tx_powers = k.kept_tx_powers;
        v.kept_common_audio_drive = k.kept_common_audio_drive;
        v.input_audio_endpoint = k.input_audio_endpoint;
        v.output_audio_endpoint = k.output_audio_endpoint;
        v.cat_place = k.cat_place;
        v.flex_radio_address = k.flex_radio_address;
        v.flex_discovery_address = k.flex_discovery_address;
        v.flex_register_port = k.flex_register_port;
        v.udp_targets = k.udp_targets;
        v.tqsl_path = k.tqsl_path;
        v.lotw_station_location = k.lotw_station_location;
        v.web_bind = k.web_bind;
        v.web_origin = k.web_origin;
        self.selected_contest = k.selected_contest;
        v.contest_selected_at = k.contest_selected_at;
    }
}

pub(crate) fn empty_cabrillo_header() -> CabrilloHeader {
    CabrilloHeader {
        location: None,
        contest_name: None,
        header_callsign: None,
        category_operator: None,
        category_transmitter: None,
        category_power: None,
        category_assisted: None,
        category_band: None,
        claimed_score: None,
        operators: None,
        club: None,
        operator_name: None,
        address1: None,
        address2: None,
    }
}

/// What a start read from the settingsDirectory.
pub(crate) struct Started {
    pub(crate) store: Store,
    /// The parts that could not be used, kept aside at their next change.
    pub(crate) unusable: Vec<KeptPartKind>,
    pub(crate) audio_last_names: Vec<NamedAudioEndpoint>,
}

/// The settings at the shack's start from the parts `read` finds ('CL-005-01'); `draw` gives a
/// shackId.
pub(crate) fn start(
    read: impl Fn(KeptPartKind) -> KeptRead,
    mut draw: impl FnMut() -> String,
    rigs: &[HamlibRig],
) -> Started {
    let mut unusable = Vec::new();
    let mut store = match read(KeptPartKind::ShackSettings) {
        KeptRead::Absent => Store::first_start(draw(), rigs),
        KeptRead::Read(KeptPart::ShackSettings(kept)) if kept_shack_settings_ok(&kept).is_ok() => {
            let mut store = Store::first_start(String::new(), rigs);
            store.take_shack_settings(*kept);
            store
        }
        _ => {
            unusable.push(KeptPartKind::ShackSettings);
            Store::first_start(draw(), rigs)
        }
    };
    match read(KeptPartKind::OperatingStrategies) {
        KeptRead::Absent => {}
        KeptRead::Read(KeptPart::OperatingStrategies {
            strategies,
            strategies_revision,
        }) => match read_strategies(&strategies) {
            Some(read) if strategies_revision >= 0 => {
                store.builtin_changes = read.builtin_changes;
                store.own_strategies = read.own;
                store.values.renamed_strategies = read.renamed;
                store.values.strategies_revision = strategies_revision;
            }
            _ => unusable.push(KeptPartKind::OperatingStrategies),
        },
        _ => unusable.push(KeptPartKind::OperatingStrategies),
    }
    match read(KeptPartKind::WantedList) {
        KeptRead::Absent => {}
        KeptRead::Read(KeptPart::WantedList {
            wanted_list,
            wanted_list_revision,
        }) if wanted_list_ok(&wanted_list) && wanted_list_revision >= 0 => {
            store.values.wanted_list = wanted_list;
            store.values.wanted_list_revision = wanted_list_revision;
        }
        _ => unusable.push(KeptPartKind::WantedList),
    }
    match read(KeptPartKind::MostWantedList) {
        KeptRead::Absent => {}
        KeptRead::Read(KeptPart::MostWantedList(list)) if kept_list_ok(&list) => {
            store.values.most_wanted_list_in_use = Some(list);
        }
        _ => unusable.push(KeptPartKind::MostWantedList),
    }
    match read(KeptPartKind::ContestFile) {
        KeptRead::Absent => {}
        KeptRead::Read(KeptPart::ContestFile(contests))
            if rules::contest_file(&contests, "contests").is_ok() =>
        {
            store.contest_file = Some(contests);
        }
        _ => unusable.push(KeptPartKind::ContestFile),
    }
    match read(KeptPartKind::CountryFile) {
        KeptRead::Absent => {}
        KeptRead::Read(KeptPart::CountryFile(text)) => match read_country_file(&text) {
            Ok(file) => {
                store.values.country_file_status = status_of(&file, CountryFileSource::Fetched);
                store.values.country_file_in_use = file;
                store.country_text = Some(text);
            }
            Err(_) => unusable.push(KeptPartKind::CountryFile),
        },
        _ => unusable.push(KeptPartKind::CountryFile),
    }
    let audio_last_names = match read(KeptPartKind::AudioLastNames) {
        KeptRead::Read(KeptPart::AudioLastNames(names)) if audio_last_names_ok(&names) => names,
        _ => Vec::new(),
    };
    store.values.unusable_saved = unusable.iter().filter_map(|&k| saved_part(k)).collect();
    store.derive();
    Started {
        store,
        unusable,
        audio_last_names,
    }
}

/// The SavedPart of a kind of kept part.
pub(crate) fn saved_part(kind: KeptPartKind) -> Option<SavedPart> {
    Some(match kind {
        KeptPartKind::ShackSettings => SavedPart::ShackSettings,
        KeptPartKind::OperatingStrategies => SavedPart::OperatingStrategies,
        KeptPartKind::WantedList => SavedPart::WantedList,
        KeptPartKind::MostWantedList => SavedPart::MostWantedList,
        KeptPartKind::ContestFile => SavedPart::ContestFile,
        KeptPartKind::CountryFile => SavedPart::CountryFile,
        KeptPartKind::AudioLastNames => return None,
    })
}

/// audioLastNames held to their rule: at most one for each direction.
pub(crate) fn audio_last_names_ok(names: &[NamedAudioEndpoint]) -> bool {
    let input = names
        .iter()
        .filter(|n| n.direction == AudioDirection::Input)
        .count();
    names.len() <= 2 && input <= 1 && names.len() - input <= 1
}

/// The wanted list held to its rules: each entry of its form, each pattern once, at most
/// wantedListMax.
pub(crate) fn wanted_list_ok(entries: &[WantedEntry]) -> bool {
    let mut seen = HashSet::new();
    entries.len() <= strategy_limits::WANTED_LIST_MAX
        && entries
            .iter()
            .all(|e| rules::wanted_pattern_ok(&e.pattern) && seen.insert(e.pattern.as_str()))
}

/// The saved operating strategies as they are read ('CL-005-01').
pub(crate) struct ReadStrategies {
    pub(crate) builtin_changes: Vec<OperatingStrategy>,
    pub(crate) own: Vec<OperatingStrategy>,
    pub(crate) renamed: Vec<RenamedStrategy>,
}

/// The saved operating strategies read, or `None` where they cannot be taken.
pub(crate) fn read_strategies(saved: &[OperatingStrategy]) -> Option<ReadStrategies> {
    let builtins = rules::builtin_names();
    let mut taken: Vec<String> = builtins.iter().map(|b| b.to_ascii_lowercase()).collect();
    let saved_names: Vec<String> = saved.iter().map(|s| s.name.to_ascii_lowercase()).collect();
    let mut read = ReadStrategies {
        builtin_changes: Vec::new(),
        own: Vec::new(),
        renamed: Vec::new(),
    };
    let mut names = HashSet::new();
    for strategy in saved {
        let mut strategy = strategy.clone();
        if builtins.contains(&strategy.name) {
            rules::operating_strategy(&strategy, "", |_| true).ok()?;
            if !names.insert(strategy.name.to_ascii_lowercase()) {
                return None;
            }
            read.builtin_changes.push(strategy);
            continue;
        }
        if builtin_name_of(&strategy.name).is_some() {
            let read_name = (1..=strategy_limits::OPERATING_STRATEGIES_MAX + builtins.len() + 1)
                .map(|n| {
                    if n == 1 {
                        format!("{} copy", strategy.name)
                    } else {
                        format!("{} copy {n}", strategy.name)
                    }
                })
                .find(|name| {
                    let lower = name.to_ascii_lowercase();
                    !taken.contains(&lower) && !saved_names.contains(&lower)
                })?;
            read.renamed.push(RenamedStrategy {
                saved_name: strategy.name.clone(),
                read_name: read_name.clone(),
            });
            strategy.name = read_name;
        }
        taken.push(strategy.name.to_ascii_lowercase());
        rules::operating_strategy(&strategy, "", rules::strategy_name_ok).ok()?;
        if !names.insert(strategy.name.to_ascii_lowercase()) {
            return None;
        }
        read.own.push(strategy);
    }
    (read.own.len() <= strategy_limits::OPERATING_STRATEGIES_MAX).then_some(read)
}

/// The kept shackSettings held to the rules of its values, but for the two of a change only.
pub(crate) fn kept_shack_settings_ok(k: &KeptShackSettings) -> Check {
    rule(rules::callsign_ok(&k.callsign), || "callsign".into())?;
    rule(rules::grid_ok(&k.grid_locator), || "gridLocator".into())?;
    rule(
        k.operator_callsign
            .as_deref()
            .map_or(true, rules::operator_callsign_ok),
        || "operatorCallsign".into(),
    )?;
    rule(
        k.qso_comment.as_deref().map_or(true, rules::qso_comment_ok),
        || "qsoComment".into(),
    )?;
    rules::station_records(&k.station_records, "stationRecords")?;
    rules::display_settings(&k.display_settings, "displaySettings")?;
    if let Some(radio) = &k.radio {
        rules::radio_choice(radio, "radio")?;
    }
    rule(k.slice_count >= 1, || "sliceCount".into())?;
    rule(
        k.gui_client.as_deref().map_or(true, |g| !g.is_empty()),
        || "guiClient".into(),
    )?;
    rules::station_ui_places(&k.station_ui_places, "stationUIPlaces")?;
    rule(
        k.station_ui_shown.as_deref().map_or(true, rules::letter_ok),
        || "stationUIShown".into(),
    )?;
    rule(rules::shack_id_ok(&k.shack_id), || "shackId".into())?;
    rule(
        k.psk_spots_broker
            .as_deref()
            .map_or(true, rules::host_port_ok),
        || "pskSpotsBroker".into(),
    )?;
    rule(k.revision >= 0, || "revision".into())?;
    rules::kept_contest_keys(&k.contest_keys, "contestKeys")?;
    rules::cq_words(&k.cq_words, "cqWords")?;
    rules::cabrillo_header(&k.cabrillo_header, "cabrilloHeader")?;
    let mut keys = HashSet::new();
    for (i, row) in k.working_frequencies.iter().enumerate() {
        let at = format!("workingFrequencies[{}]", i + 1);
        rules::working_frequency(row, &at)?;
        rule(keys.insert(rules::frequency_key(row)), || at.clone())?;
    }
    rule(rules::repetition_limit_ok(k.repetition_limit), || {
        "repetitionLimit".into()
    })?;
    rule(rules::url_ok(&k.fox_verification_url), || {
        "foxVerificationURL".into()
    })?;
    rule(rules::super_fox_tolerance_ok(k.super_fox_tolerance), || {
        "superFoxTolerance".into()
    })?;
    rules::band_levels(&k.kept_audio_drives, "keptAudioDrives")?;
    rules::band_levels(&k.kept_tune_levels, "keptTuneLevels")?;
    rules::band_powers(&k.kept_tx_powers, "keptTxPowers")?;
    rule(rules::level_ok(k.kept_common_audio_drive), || {
        "keptCommonAudioDrive".into()
    })?;
    rule(
        k.input_audio_endpoint
            .as_deref()
            .map_or(true, rules::endpoint_id_ok),
        || "inputAudioEndpoint".into(),
    )?;
    rule(
        k.output_audio_endpoint
            .as_deref()
            .map_or(true, rules::endpoint_id_ok),
        || "outputAudioEndpoint".into(),
    )?;
    if let Some(place) = &k.cat_place {
        rules::cat_place(place, "catPlace")?;
    }
    rule(
        k.flex_radio_address.as_deref().map_or(true, rules::ipv4_ok),
        || "flexRadioAddress".into(),
    )?;
    rule(
        k.flex_discovery_address
            .as_deref()
            .map_or(true, rules::ipv4_ok),
        || "flexDiscoveryAddress".into(),
    )?;
    rule(rules::flex_register_port_ok(k.flex_register_port), || {
        "flexRegisterPort".into()
    })?;
    rules::udp_targets(&k.udp_targets, "udpTargets")?;
    rule(
        k.tqsl_path.as_deref().map_or(true, |p| !p.is_empty()),
        || "tqslPath".into(),
    )?;
    rule(
        k.lotw_station_location
            .as_deref()
            .map_or(true, |p| !p.is_empty()),
        || "lotwStationLocation".into(),
    )?;
    rule(rules::web_bind_ok(&k.web_bind), || "webBind".into())?;
    rule(
        k.web_origin.as_deref().map_or(true, rules::web_origin_ok),
        || "webOrigin".into(),
    )?;
    let moment_ok = match (&k.selected_contest, &k.contest_selected_at) {
        (Some(_), Some(at)) => rules::moment_ok(at),
        (None, None) => true,
        _ => false,
    };
    rule(moment_ok, || "contestSelectedAt".into())
}

#[cfg(test)]
mod tests;

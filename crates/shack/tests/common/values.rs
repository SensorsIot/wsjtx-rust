//! A value for every name the ShackUI is given, by WsjtRustUIRequirements::ShackSettingsSection:
//! those of each tab of Settings, and those given at the opening of a socket.

use wsjt_rust_radiocontroller::{LevelMode, LevelResult};
use wsjt_rust_settings::{
    builtin_operating_strategies, contest_table, AudioDirection, AudioEndpointEntry,
    AudioEndpointFailure, BandLevel, BandPower, CabrilloHeader, Continent, CountryFileSource,
    CountryFileStatus, DecodeDepth, DisplaySettings, OperatingMode, OperatingStrategy,
    RunDirectory, SettingsQuestion, SplitOperation, UDPMessage, UDPTarget, WorkingFrequency,
};
use wsjt_rust_shacklog::LoTWNotSignedQSO;
use wsjt_rust_shacktime::{CurrentTimeMs, ShackTimeCondition};
use wsjt_rust_ui::{MostWantedListDate, ShackValue};

use super::T0;

/// A value given with a tab: its name on the link, the value, and its JSON there. The JSON is empty
/// where the value is too long to write here.
pub type TabValue = (&'static str, ShackValue, &'static str);

/// The tabs in the order of ShackSettingsSection, each by its name on the socket and with the
/// values it names as given with it.
pub fn tab_values() -> Vec<(&'static str, Vec<TabValue>)> {
    use ShackValue as V;
    let some = |text: &str| Some(text.to_string());
    vec![
        (
            "shack",
            vec![
                ("callsign", V::Callsign("K1ABC".into()), r#""K1ABC""#),
                ("grid_locator", V::GridLocator("FN42".into()), r#""FN42""#),
                (
                    "shack_continent",
                    V::ShackContinent(Some(Continent::Na)),
                    r#""na""#,
                ),
                ("cq_words", V::CqWords(vec!["TEST".into()]), r#"["TEST"]"#),
                (
                    "operator_callsign",
                    V::OperatorCallsign(some("W9XYZ")),
                    r#""W9XYZ""#,
                ),
                (
                    "qso_comment",
                    V::QsoComment(some("vertical")),
                    r#""vertical""#,
                ),
                ("retain_qso_comment", V::RetainQsoComment(true), "true"),
                ("retain_tx_power", V::RetainTxPower(false), "false"),
                (
                    "retain_propagation_mode",
                    V::RetainPropagationMode(true),
                    "true",
                ),
            ],
        ),
        (
            "radio",
            vec![
                (
                    "gui_client",
                    V::GuiClient(some("SmartSDR")),
                    r#""SmartSDR""#,
                ),
                (
                    "flex_radio_address",
                    V::FlexRadioAddress(some("192.0.2.7")),
                    r#""192.0.2.7""#,
                ),
                (
                    "flex_discovery_address",
                    V::FlexDiscoveryAddress(some("192.0.2.255")),
                    r#""192.0.2.255""#,
                ),
                (
                    "flex_register_port",
                    V::FlexRegisterPort(Some(4994)),
                    "4994",
                ),
                ("split", V::Split(SplitOperation::Rig), r#""rig""#),
                ("remember_tune_level", V::RememberTuneLevel(true), "true"),
                (
                    "working_frequencies",
                    V::WorkingFrequencies(vec![WorkingFrequency {
                        operating_mode: OperatingMode::Ft8,
                        band: "20m".into(),
                        dial_frequency_hz: 14_074_000,
                    }]),
                    "",
                ),
                (
                    "input_audio_endpoint",
                    V::InputAudioEndpoint(some("{in}")),
                    r#""{in}""#,
                ),
                (
                    "output_audio_endpoint",
                    V::OutputAudioEndpoint(some("{out}")),
                    r#""{out}""#,
                ),
                (
                    "audio_endpoints",
                    V::AudioEndpoints(vec![AudioEndpointEntry {
                        id: "{in}".into(),
                        name: some("USB Audio CODEC"),
                        label: "USB Audio CODEC".into(),
                        direction: AudioDirection::Input,
                        present: true,
                        radio_model: some("IC-7300"),
                    }]),
                    r#"[{"id":"{in}","name":"USB Audio CODEC","label":"USB Audio CODEC",
                        "direction":"input","present":true,"radio_model":"IC-7300"}]"#,
                ),
                (
                    "audio_endpoint_failure",
                    V::AudioEndpointFailure(Some(AudioEndpointFailure::AudioUnavailable)),
                    r#""audio_unavailable""#,
                ),
                ("audio_drives", V::AudioDrives(vec![level(-12)]), LEVEL_12),
                (
                    "tx_powers",
                    V::TxPowers(vec![BandPower {
                        band: "20m".into(),
                        power_pct: 80,
                    }]),
                    r#"[{"band":"20m","power_pct":80}]"#,
                ),
                (
                    "tune_levels",
                    V::TuneLevels(vec![level(-15)]),
                    r#"[{"band":"20m","drive_db":-15}]"#,
                ),
                ("tone_level", V::ToneLevel(Some(-15)), "-15"),
                (
                    "level_mode",
                    V::LevelMode(LevelMode::Automatic),
                    r#""automatic""#,
                ),
                ("finding", V::Finding(false), "false"),
                (
                    "result",
                    V::Result(Some(LevelResult::LevelSet)),
                    r#""level_set""#,
                ),
            ],
        ),
        (
            "operating",
            vec![
                ("call_first", V::CallFirst(true), "true"),
                ("hold_tx", V::HoldTx(false), "false"),
                ("repetition_limit", V::RepetitionLimit(6), "6"),
                ("enable_ap", V::EnableAp(true), "true"),
                (
                    "decode_depth",
                    V::DecodeDepth(DecodeDepth::Deep),
                    r#""deep""#,
                ),
                ("super_fox_tolerance", V::SuperFoxTolerance(50), "50"),
                (
                    "fox_verification_url",
                    V::FoxVerificationUrl("https://example.org/".into()),
                    r#""https://example.org/""#,
                ),
            ],
        ),
        (
            "wanted_and_contests",
            vec![
                (
                    "most_wanted_list_in_use",
                    V::MostWantedListInUse(Some(MostWantedListDate {
                        date: "2026-12-01".into(),
                    })),
                    r#"{"date":"2026-12-01"}"#,
                ),
                (
                    "most_wanted_attribution",
                    V::MostWantedAttribution("Club Log".into()),
                    r#""Club Log""#,
                ),
            ],
        ),
        (
            "files",
            vec![
                (
                    "cabrillo_header",
                    V::CabrilloHeader(Box::new(header())),
                    HEADER,
                ),
                (
                    "country_file_status",
                    V::CountryFileStatus(CountryFileStatus {
                        source: CountryFileSource::Fetched,
                        version: some("VER20261201"),
                        dxcc_entity_count: 1,
                        dxcc_entity_names: vec!["Switzerland".into()],
                    }),
                    r#"{"source":"fetched","version":"VER20261201","dxcc_entity_count":1,
                        "dxcc_entity_names":["Switzerland"]}"#,
                ),
                (
                    "udp_targets",
                    V::UdpTargets(vec![UDPTarget {
                        address: "224.0.0.1".into(),
                        port: 2237,
                        enabled: true,
                        messages: vec![UDPMessage::Status, UDPMessage::Decode],
                        multicast_ttl: 1,
                        multicast_interface: some("192.0.2.1"),
                    }]),
                    r#"[{"address":"224.0.0.1","port":2237,"enabled":true,
                        "messages":["status","decode"],"multicast_ttl":1,
                        "multicast_interface":"192.0.2.1"}]"#,
                ),
                (
                    "web_bind",
                    V::WebBind("127.0.0.1:8080".into()),
                    r#""127.0.0.1:8080""#,
                ),
                (
                    "web_origin",
                    V::WebOrigin(some("https://shack.example")),
                    r#""https://shack.example""#,
                ),
                (
                    "settings_directory",
                    V::SettingsDirectory(some("D:/Shack")),
                    r#""D:/Shack""#,
                ),
                (
                    "tqsl_path",
                    V::TqslPath(some("C:/tqsl.exe")),
                    r#""C:/tqsl.exe""#,
                ),
                (
                    "lotw_not_signed_qs_os",
                    V::LotwNotSignedQsos(vec![LoTWNotSignedQSO {
                        callsign: "K1ABC".into(),
                        call: "W9XYZ".into(),
                        qso_date: "20261214".into(),
                        time_on: "120130".into(),
                        band: some("20m"),
                        mode: "FT8".into(),
                    }]),
                    r#"[{"callsign":"K1ABC","call":"W9XYZ","qso_date":"20261214",
                        "time_on":"120130","band":"20m","mode":"FT8"}]"#,
                ),
            ],
        ),
        (
            "psk_reporter",
            vec![
                ("psk_spots_read", V::PskSpotsRead(true), "true"),
                ("psk_spots_used", V::PskSpotsUsed(false), "false"),
                (
                    "psk_spots_broker",
                    V::PskSpotsBroker(some("broker.example")),
                    r#""broker.example""#,
                ),
                (
                    "reception_reports_sent",
                    V::ReceptionReportsSent(true),
                    "true",
                ),
            ],
        ),
        (
            "strategies",
            vec![
                (
                    "operating_strategies",
                    V::OperatingStrategies(builtin_operating_strategies()),
                    "",
                ),
                ("contests", V::Contests(contest_table()), ""),
                ("strategies_revision", V::StrategiesRevision(12), "12"),
            ],
        ),
        ("display", Vec::new()),
    ]
}

/// Every value of the ShackUI given at the opening of a socket: those of its ports that
/// ShackSettingsSection gives with no tab.
pub fn opening_values() -> Vec<(&'static str, ShackValue)> {
    use ShackValue as V;
    let directory = RunDirectory {
        path: None,
        missing: false,
    };
    vec![
        ("shack_closing", V::ShackClosing(false)),
        ("meters", V::Meters(None)),
        ("warnings", V::Warnings(Vec::new())),
        ("radio_not_ready", V::RadioNotReady(Vec::new())),
        ("retry_after_ms", V::RetryAfterMs(None)),
        ("radio_found", V::RadioFound(None)),
        ("radio_differs", V::RadioDiffers(false)),
        ("no_radio", V::NoRadio(false)),
        ("slices_offered", V::SlicesOffered(1)),
        ("attached_letters", V::AttachedLetters(vec!["A".into()])),
        ("slices_lost", V::SlicesLost(Vec::new())),
        ("current_time_ms", V::CurrentTimeMs(CurrentTimeMs(T0))),
        (
            "time_condition",
            V::TimeCondition(ShackTimeCondition::Synchronized),
        ),
        ("lotw_upload_failures", V::LotwUploadFailures(Vec::new())),
        (
            "logs_without_station_location",
            V::LogsWithoutStationLocation(Vec::new()),
        ),
        ("lotw_not_signed", V::LotwNotSigned(Vec::new())),
        (
            "unreadable_callsign_logs",
            V::UnreadableCallsignLogs(Vec::new()),
        ),
        ("log_file_read", V::LogFileRead(None)),
        ("not_logged_qs_os", V::NotLoggedQsos(Vec::new())),
        ("selected_contest", V::SelectedContest(Box::new(None))),
        ("contest_selected_at", V::ContestSelectedAt(None)),
        ("selection_end", V::SelectionEnd(None)),
        ("wanted_list", V::WantedList(Vec::new())),
        ("radio", V::Radio(None)),
        ("slice_count", V::SliceCount(1)),
        (
            "lotw_station_locations",
            V::LotwStationLocations(Vec::new()),
        ),
        ("station_ui_places", V::StationUIPlaces(Vec::new())),
        ("station_ui_shown", V::StationUIShown(None)),
        ("run_directory", V::RunDirectory(directory)),
        (
            "settings_question",
            V::SettingsQuestion(SettingsQuestion::None),
        ),
        ("question_directory", V::QuestionDirectory(None)),
        (
            "display_settings",
            V::DisplaySettings(first_display_settings()),
        ),
        ("revision", V::Revision(7)),
        ("wanted_list_revision", V::WantedListRevision(3)),
        ("unusable_saved", V::UnusableSaved(Vec::new())),
        ("renamed_strategies", V::RenamedStrategies(Vec::new())),
        ("cat_place", V::CatPlace(None)),
    ]
}

/// WsjtRustSettings::DisplaySettings at the first start.
pub fn first_display_settings() -> DisplaySettings {
    DisplaySettings {
        theme: DisplaySettings::THEME,
        waterfall_rows: DisplaySettings::WATERFALL_ROWS,
        zero_db: DisplaySettings::ZERO_DB,
        gain_db: DisplaySettings::GAIN_DB,
        speed: DisplaySettings::SPEED,
        flatten: DisplaySettings::FLATTEN,
        spectrum_line: DisplaySettings::SPECTRUM_LINE,
        signal_height_px: None,
        distance_in_miles: DisplaySettings::DISTANCE_IN_MILES,
        alert_sound: DisplaySettings::ALERT_SOUND,
        alert_notification: DisplaySettings::ALERT_NOTIFICATION,
        tx_messages_to_rx_frequency: DisplaySettings::TX_MESSAGES_TO_RX_FREQUENCY,
        show_fox_codes: DisplaySettings::SHOW_FOX_CODES,
    }
}

/// An operating strategy of the operator's own with this name.
pub fn own_strategy(name: &str) -> OperatingStrategy {
    let mut strategy = builtin_operating_strategies().remove(0);
    strategy.name = name.into();
    strategy
}

fn level(drive_db: i64) -> BandLevel {
    BandLevel {
        band: "20m".into(),
        drive_db,
    }
}

const LEVEL_12: &str = r#"[{"band":"20m","drive_db":-12}]"#;

const HEADER: &str = r#"{"location":"a","contest_name":"b","header_callsign":"c",
    "category_operator":"d","category_transmitter":"e","category_power":"f",
    "category_assisted":"g","category_band":"h","claimed_score":"i","operators":"j","club":"k",
    "operator_name":"l","address1":"m","address2":"n"}"#;

/// The header of HEADER, every field with a text of its own.
fn header() -> CabrilloHeader {
    let field = |text: &str| Some(text.to_string());
    CabrilloHeader {
        location: field("a"),
        contest_name: field("b"),
        header_callsign: field("c"),
        category_operator: field("d"),
        category_transmitter: field("e"),
        category_power: field("f"),
        category_assisted: field("g"),
        category_band: field("h"),
        claimed_score: field("i"),
        operators: field("j"),
        club: field("k"),
        operator_name: field("l"),
        address1: field("m"),
        address2: field("n"),
    }
}

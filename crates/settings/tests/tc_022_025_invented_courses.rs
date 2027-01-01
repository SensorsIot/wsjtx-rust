//! TC-022-025 "Invented courses of the settings keep what was entered last".
//!
//! The operator, a station's page, the radio controller and ranking change settings in any order,
//! while stations work, files cannot be written and the program ends and starts again; after every
//! step the rules must hold. A course goes from a start of the program to what the next start finds.
//! It is made from its number, so every run plays the same ones. One that breaks a rule is cut down,
//! with those before it over the same files, until nothing more can be left out.
//!
//! What the settings should be comes from a list of the test's own: the values of the first start,
//! altered by each change that was answered with "taken". It is never read from the product. Two
//! losses are promised: the QSO comment goes at a start without retainQSOComment ('CL-005-01'), and
//! another radio clears catPlace ('CL-005-02').

mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File};
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use common::files::{
    hold_against_renaming, COUNTRY_FILE, OPERATING_STRATEGIES, SHACK_SETTINGS, WANTED_LIST,
};
use common::*;
use wsjt_rust_settings::*;

/// The rows of courses on the FakeStorage, from row 0, and those on real files after them.
const ROWS: u64 = 256;
const ROWS_ON_FILES: u64 = 16;
/// The courses of a row. A start takes far longer than anything else, so the one that ends a course
/// begins the next, which then finds other settings than the first start's.
const COURSES_IN_A_ROW: u64 = 8;

// The rules, as a failure prints them.
const LAST: &str = "each setting holds the value taken last, and nothing else has changed";
const NOTHING: &str = "a change that is refused or could not be saved alters nothing";
const REVISION: &str =
    "a revision counts each change of its settings once, and a level, a power or \
                        a catPlace that the radio controller saves not at all";
const ONE_ANSWER: &str =
    "each change gets exactly one answer over its own connection, in the order \
                          given";
const SAVED: &str = "\"taken\" comes only once the change is saved";
const UNSAVED: &str =
    "a change that could not be saved is answered with storageUnavailable, and no \
                       other is";
const STALE: &str = "a change made from an older revision is refused";
const REFUSED: &str = "a change that is not valid, or of a setting that is in use, is refused";
const NO_REASON: &str = "a change is refused only for a reason that applies: a valid one from the \
                         newest revision only while something runs that uses the setting";
const SAVING: &str = "when saving() says false, every change given has been answered";
const NEXT_START: &str = "after an end in order the next start has each setting as it was taken \
                          last, and nothing else";
const ABRUPT: &str = "after an abrupt end the settings are those of the changes answered, with or \
                      without the one being saved, never a mixture";

/// A rule that does not hold, and what was seen.
struct Broken {
    rule: String,
    what: String,
}

type Holds = Result<(), Broken>;

fn hold(holds: bool, rule: &str, what: impl FnOnce() -> String) -> Holds {
    match holds {
        true => Ok(()),
        false => Err(Broken {
            rule: rule.into(),
            what: what(),
        }),
    }
}

// ---------------------------------------------------------------------------------------------
// The settings by name.

/// A value in at most 160 characters.
fn short(value: &impl std::fmt::Debug) -> String {
    let text = format!("{value:?}");
    match text.char_indices().nth(160) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text,
    }
}

macro_rules! settings {
    (
        changed { $($change:ident $field:ident,)* }
        display { $($part:ident $shown:ident,)* }
        others { $($other:ident,)* }
    ) => {
        /// Puts the value of a change into the list.
        fn put(values: &mut SettingsValues, change: &SettingChange) {
            match change {
                $(SettingChange::$change(new) => values.$field = new.clone(),)*
                SettingChange::CabrilloHeader(new) => values.cabrillo_header = (**new).clone(),
                SettingChange::DisplaySetting(change) => match *change {
                    $(DisplaySettingChange::$part(new) => values.display_settings.$shown = new,)*
                },
                SettingChange::OtherName(_) | SettingChange::SettingsDirectory(_) => {
                    unreachable!("no course has it taken: {change:?}")
                }
            }
        }

        /// Whether the settings hold the value of a change.
        fn stands(values: &SettingsValues, change: &SettingChange) -> bool {
            match change {
                $(SettingChange::$change(new) => values.$field == *new,)*
                SettingChange::CabrilloHeader(new) => values.cabrillo_header == **new,
                SettingChange::DisplaySetting(change) => match *change {
                    $(DisplaySettingChange::$part(new) => values.display_settings.$shown == new,)*
                },
                SettingChange::OtherName(_) | SettingChange::SettingsDirectory(_) => false,
            }
        }

        fn name_of(change: &SettingChange) -> &'static str {
            match change {
                $(SettingChange::$change(_) => stringify!($field),)*
                SettingChange::CabrilloHeader(_) => "cabrillo_header",
                SettingChange::DisplaySetting(change) => match change {
                    $(DisplaySettingChange::$part(_) => stringify!($shown),)*
                },
                SettingChange::OtherName(_) => "a name no setting has",
                SettingChange::SettingsDirectory(_) => "settings_directory",
            }
        }

        /// Each setting that is not as it should be, by its name, with both values. The list of the
        /// PC's AudioEndpoints is no setting.
        fn differences(
            is: &SettingsValues,
            should: &SettingsValues,
        ) -> Vec<(&'static str, String)> {
            // Every value the settings give stands here, so that a new one is not forgotten.
            let SettingsValues {
                audio_endpoints: _,
                audio_endpoint_failure: _,
                operating_strategies: _,
                display_settings: _,
                cabrillo_header: _,
                $($field: _,)*
                $($other: _,)*
            } = is;
            let DisplaySettings { $($shown: _,)* } = is.display_settings;
            let mut all = Vec::new();
            macro_rules! compare {
                ($name:expr, $is:expr, $should:expr, $text:expr) => {
                    if $is != $should {
                        let (is, should) = ($text(&$is), $text(&$should));
                        all.push(($name, format!("{} is {is}, not {should}", $name)));
                    }
                };
            }
            $(compare!(stringify!($field), is.$field, should.$field, short);)*
            $(compare!(stringify!($other), is.$other, should.$other, short);)*
            $(compare!(
                stringify!($shown),
                is.display_settings.$shown,
                should.display_settings.$shown,
                short
            );)*
            compare!("cabrillo_header", is.cabrillo_header, should.cabrillo_header, short);
            compare!(
                "operating_strategies",
                is.operating_strategies,
                should.operating_strategies,
                strategies_text
            );
            all
        }
    };
}

settings! {
    changed {
        Callsign callsign,
        GridLocator grid_locator,
        OperatorCallsign operator_callsign,
        QsoComment qso_comment,
        RetainQsoComment retain_qso_comment,
        RetainTxPower retain_tx_power,
        RetainPropagationMode retain_propagation_mode,
        Radio radio,
        SliceCount slice_count,
        GuiClient gui_client,
        StationUIPlaces station_ui_places,
        StationUIShown station_ui_shown,
        PskSpotsRead psk_spots_read,
        PskSpotsBroker psk_spots_broker,
        ReceptionReportsSent reception_reports_sent,
        ShackContinent shack_continent,
        CqWords cq_words,
        HoldTx hold_tx,
        AnswerCallers answer_callers,
        FoxVerificationUrl fox_verification_url,
        EnableAp enable_ap,
        DecodeDepth decode_depth,
        SuperFoxTolerance super_fox_tolerance,
        Split split,
        RememberTuneLevel remember_tune_level,
        KeptAudioDrives kept_audio_drives,
        KeptTuneLevels kept_tune_levels,
        KeptTxPowers kept_tx_powers,
        KeptCommonAudioDrive kept_common_audio_drive,
        InputAudioEndpoint input_audio_endpoint,
        OutputAudioEndpoint output_audio_endpoint,
        CatPlace cat_place,
        FlexRadioAddress flex_radio_address,
        FlexDiscoveryAddress flex_discovery_address,
        FlexRegisterPort flex_register_port,
        UdpTargets udp_targets,
        TqslPath tqsl_path,
        LotwStationLocations lotw_station_locations,
    }
    display {
        Theme theme,
        WaterfallRows waterfall_rows,
        ZeroDb zero_db,
        GainDb gain_db,
        Speed speed,
        Flatten flatten,
        SpectrumLine spectrum_line,
        SignalHeightPx signal_height_px,
        DistanceInMiles distance_in_miles,
        AlertSound alert_sound,
        AlertNotification alert_notification,
        TxMessagesToRxFrequency tx_messages_to_rx_frequency,
        ShowFoxCodes show_fox_codes,
        WaterfallCallsigns waterfall_callsigns,
    }
    others {
        contests,
        selected_contest,
        contest_selected_at,
        selection_end,
        working_frequencies,
        most_wanted_list_in_use,
        country_file_in_use,
        wanted_list,
        station_records,
        radio_list,
        settings_directory,
        run_directory,
        settings_question,
        question_directory,
        shack_id,
        revision,
        strategies_revision,
        wanted_list_revision,
        unusable_saved,
        most_wanted_attribution,
        country_file_status,
        web_bind,
        web_origin,
    }
}

const REVISIONS: [&str; 3] = ["revision", "strategies_revision", "wanted_list_revision"];

/// A waterfall adjustment, which a station's page may make too ('CL-005-07').
fn is_waterfall_adjustment(change: &SettingChange) -> bool {
    use DisplaySettingChange::{GainDb, SignalHeightPx, Speed, WaterfallCallsigns, ZeroDb};
    matches!(
        change,
        SettingChange::DisplaySetting(
            ZeroDb(_) | GainDb(_) | Speed(_) | SignalHeightPx(_) | WaterfallCallsigns(_)
        )
    )
}

/// A change that solely consists of such values has no revision ('CL-005-07').
fn is_of_the_view(change: &SettingChange) -> bool {
    let places = matches!(
        change,
        SettingChange::StationUIPlaces(_) | SettingChange::StationUIShown(_)
    );
    places || is_waterfall_adjustment(change)
}

/// Which of RUNS use the value of a change ('CL-119-09').
fn used_by(change: &SettingChange) -> [bool; 4] {
    match change {
        SettingChange::Callsign(_) => [true, true, false, false],
        SettingChange::Radio(_)
        | SettingChange::FlexRadioAddress(_)
        | SettingChange::FlexDiscoveryAddress(_)
        | SettingChange::FlexRegisterPort(_)
        | SettingChange::GuiClient(_) => [true; 4],
        _ => [false; 4],
    }
}

/// What can run at a station.
const RUNS: [(WhatRuns, &str); 4] = [
    (WhatRuns::Auto, "Auto"),
    (WhatRuns::Qso, "a QSO"),
    (WhatRuns::Transmission, "a transmission"),
    (WhatRuns::Tune, "a Tune"),
];

// ---------------------------------------------------------------------------------------------
// The values a course can enter.

/// One setting with values inside its rule (Settings.sysml), the one of the first start among them,
/// and values outside.
struct Kind {
    fit: Vec<SettingChange>,
    unfit: Vec<SettingChange>,
}

fn s(text: &str) -> String {
    text.into()
}

fn kind<T>(
    change: impl Fn(T) -> SettingChange,
    fit: impl IntoIterator<Item = T>,
    unfit: impl IntoIterator<Item = T>,
) -> Kind {
    Kind {
        fit: fit.into_iter().map(&change).collect(),
        unfit: unfit.into_iter().map(&change).collect(),
    }
}

fn some_texts<const N: usize>(texts: [&str; N]) -> Vec<Option<String>> {
    texts.iter().map(|text| Some(s(text))).collect()
}

/// Absent and these texts.
fn or_none<const N: usize>(texts: [&str; N]) -> Vec<Option<String>> {
    let mut all = some_texts(texts);
    all.push(None);
    all
}

fn levels(of: &[(&str, i64)]) -> Vec<BandLevel> {
    let level = |&(band, drive_db): &(&str, i64)| BandLevel {
        band: s(band),
        drive_db,
    };
    of.iter().map(level).collect()
}

fn powers(of: &[(&str, i64)]) -> Vec<BandPower> {
    let power = |&(band, power_pct): &(&str, i64)| BandPower {
        band: s(band),
        power_pct,
    };
    of.iter().map(power).collect()
}

/// The levels and powers, which the radio controller saves too.
fn kinds_of_levels() -> Vec<Kind> {
    use SettingChange as C;
    let (least, most) = (audio_drive::LEVEL_MIN_DB, audio_drive::LEVEL_MAX_DB);
    let fit = || {
        [
            levels(&[]),
            levels(&[("20m", least)]),
            levels(&[("40m", -12), ("20m", most)]),
        ]
    };
    let unfit = || {
        [
            levels(&[("20m", most + 1)]),
            levels(&[("20m", -3), ("20m", -4)]),
        ]
    };
    let fit_powers = [
        powers(&[]),
        powers(&[("20m", 1)]),
        powers(&[("40m", 100), ("20m", 40)]),
    ];
    vec![
        kind(C::KeptAudioDrives, fit(), unfit()),
        kind(C::KeptTuneLevels, fit(), unfit()),
        kind(C::KeptTxPowers, fit_powers, [powers(&[("20m", 101)])]),
        kind(C::KeptCommonAudioDrive, [least, -7, most], [most + 1]),
    ]
}

fn flex(model: &str, slices_offered: i64) -> RadioChoice {
    RadioChoice {
        model: s(model),
        kind: RadioKind::FlexRadio,
        slices_offered,
    }
}

const SLICES_OFFERED: i64 = 4;

/// What the radio controller may save: the kinds that count as a change, then the others.
fn kinds_of_the_radio_controller() -> &'static (Vec<Kind>, Vec<Kind>) {
    static KINDS: OnceLock<(Vec<Kind>, Vec<Kind>)> = OnceLock::new();
    KINDS.get_or_init(|| {
        let found = [cat("Icom IC-7300"), cat("Found Rig"), flex("FLEX-9999", 9)];
        let counted = vec![
            kind(SettingChange::Radio, found.map(Some), [Some(cat(""))]),
            kind(SettingChange::SliceCount, 1..=SLICES_OFFERED, [0]),
        ];
        let mut others = kinds_of_levels();
        let mut by_name = cat_place("COM256", 1200);
        by_name.container = None;
        by_name.usb_parent = None;
        others.push(kind(
            SettingChange::CatPlace,
            [Some(cat_place("COM4", 9600)), Some(by_name), None],
            [Some(cat_place("COM0", 9600)), Some(cat_place("COM4", 9601))],
        ));
        (counted, others)
    })
}

/// What a running station uses, then everything else a SaveShack of the operator can name but
/// settingsDirectory.
fn kinds_of_the_operator() -> &'static (Vec<Kind>, Vec<Kind>) {
    static KINDS: OnceLock<(Vec<Kind>, Vec<Kind>)> = OnceLock::new();
    KINDS.get_or_init(|| (kinds_in_use(), other_kinds()))
}

fn kinds_in_use() -> Vec<Kind> {
    use SettingChange as C;
    let calls = ["", "HB9BLA", "DL1ABC/P", "K1A"].map(s);
    let radios = [
        None,
        Some(cat("Icom IC-7300")),
        Some(cat("Icom IC-705")),
        Some(flex("FLEX-6700", 8)),
    ];
    vec![
        kind(C::Callsign, calls, ["hb9bla", "K1"].map(s)),
        kind(C::Radio, radios, [Some(cat("Found Rig"))]),
        kind(
            C::FlexRadioAddress,
            or_none(["192.168.1.20", "10.0.0.7"]),
            some_texts(["192.168.1.256"]),
        ),
        kind(
            C::FlexDiscoveryAddress,
            or_none(["192.168.1.2", "0.0.0.0"]),
            some_texts(["radio"]),
        ),
        kind(
            C::FlexRegisterPort,
            [None, Some(1), Some(65535)],
            [Some(0), Some(65536)],
        ),
        kind(
            C::GuiClient,
            or_none(["Shack PC", "Büro \"2\""]),
            some_texts([""]),
        ),
    ]
}

fn other_kinds() -> Vec<Kind> {
    use DisplaySettingChange as D;
    use SettingChange as C;
    let on_or_off = |change: fn(bool) -> C| kind(change, [true, false], []);
    let shown_or_not =
        |change: fn(bool) -> D| kind(|on| C::DisplaySetting(change(on)), [true, false], []);
    let speed = display_levels::SPEED_STEP;
    let comment_max = log_limits::FIELD_CHARACTERS_MAX;
    let id_max = audio_endpoint_naming::MAX_TEXT_BYTES;
    let mut too_many_targets = Vec::new();
    too_many_targets.resize(protocol_values::UDP_TARGETS_MAX + 1, udp("127.0.0.1", 2237));
    let mut multicast = udp("239.255.0.1", 0);
    multicast.enabled = false;
    multicast.multicast_ttl = 255;
    multicast.multicast_interface = Some(s("192.168.1.2"));
    multicast.messages = {
        use UDPMessage::*;
        vec![
            Heartbeat, Status, Decode, Clear, QsoLogged, LoggedAdif, Close,
        ]
    };
    let place_b = StationUIPlace {
        station_letter: s("B"),
        detached: true,
        window_place: Some(s("10,20 800x600")),
    };
    let location = |callsign: &str, name: &str| LoTWStationLocation {
        callsign: s(callsign),
        name: s(name),
    };
    let ids = || {
        let longest = Some("i".repeat(id_max));
        [None, Some(s("{0.0.1.00000000}.{in-1}")), longest]
    };
    let too_long = || [Some(s("")), Some("i".repeat(id_max + 1))];
    let continents = {
        use Continent::*;
        [Af, An, As, Eu, Na, Oc, Sa]
            .map(Some)
            .into_iter()
            .chain([None])
    };
    let mut kinds = vec![
        kind(
            C::GridLocator,
            ["", "JN47", "JN47PK", "RR99XX99"].map(s),
            ["jn47", "SN47"].map(s),
        ),
        kind(
            C::OperatorCallsign,
            or_none(["HB9XYZ", "K1A"]),
            some_texts(["k1abc", ""]),
        ),
        kind(
            C::QsoComment,
            or_none(["TNX \\ QSO", "73 ~"]),
            [Some("x".repeat(comment_max + 1)), Some(s("two\nlines"))],
        ),
        on_or_off(C::RetainQsoComment),
        on_or_off(C::RetainTxPower),
        on_or_off(C::RetainPropagationMode),
        kind(C::SliceCount, 1..=SLICES_OFFERED, [0, SLICES_OFFERED + 1]),
        kind(
            C::StationUIPlaces,
            [vec![], vec![place("A"), place_b.clone()], vec![place_b]],
            [vec![place("G")], vec![place("A"), place("A")]],
        ),
        kind(C::StationUIShown, or_none(["A", "F"]), some_texts(["G"])),
        on_or_off(C::PskSpotsRead),
        kind(
            C::PskSpotsBroker,
            or_none(["broker.local:1883", "[::1]"]),
            some_texts(["bad host", "broker.local:0"]),
        ),
        on_or_off(C::ReceptionReportsSent),
        kind(C::ShackContinent, continents, []),
        kind(
            C::CqWords,
            [vec![], vec![s("DX")], vec![s("TEST"), s("ABCDEFG8")]],
            [vec![s("dx")], vec![s("DX"), s("DX")]],
        ),
        on_or_off(C::HoldTx),
        kind(
            C::AnswerCallers,
            [AnswerCallers::AfterCq, AnswerCallers::Always],
            [],
        ),
        kind(
            C::FoxVerificationUrl,
            ["https://www.9dx.cc", "http://fox.example"].map(s),
            ["ftp://fox.example", ""].map(s),
        ),
        on_or_off(C::EnableAp),
        kind(
            C::DecodeDepth,
            [DecodeDepth::Fast, DecodeDepth::Normal, DecodeDepth::Deep],
            [],
        ),
        kind(C::SuperFoxTolerance, [1, 50, 100], [0, 101]),
        kind(
            C::Split,
            [
                SplitOperation::NoSplit,
                SplitOperation::Rig,
                SplitOperation::FakeIt,
            ],
            [],
        ),
        on_or_off(C::RememberTuneLevel),
        kind(C::InputAudioEndpoint, ids(), too_long()),
        kind(C::OutputAudioEndpoint, ids(), too_long()),
        kind(
            C::UdpTargets,
            [
                vec![],
                vec![udp("127.0.0.1", 2237)],
                vec![multicast, udp("::1", 65534)],
            ],
            [too_many_targets, vec![udp("127.0.0.1", 65535)]],
        ),
        kind(
            C::TqslPath,
            or_none(["C:\\TQSL\\tqsl.exe", "D:/tqsl.exe"]),
            some_texts([""]),
        ),
        kind(
            C::LotwStationLocations,
            [
                vec![],
                vec![location("HB9BLA", "Home")],
                vec![location("HB9BLA/P", "Hut"), location("HB9BLA", "Attic")],
            ],
            [vec![location("HB9BLA", "")]],
        ),
        kind(
            |header| C::CabrilloHeader(Box::new(header)),
            headers(),
            [CabrilloHeader {
                club: Some(s("one\ntwo")),
                ..no_header()
            }],
        ),
        kind(
            |theme| C::DisplaySetting(D::Theme(theme)),
            [Theme::Day, Theme::Dark, Theme::Night],
            [],
        ),
        kind(
            |rows| C::DisplaySetting(D::WaterfallRows(rows)),
            [
                WaterfallRows::Detailed,
                WaterfallRows::Thin,
                WaterfallRows::Off,
            ],
            [],
        ),
        shown_or_not(D::Flatten),
        shown_or_not(D::SpectrumLine),
        shown_or_not(D::DistanceInMiles),
        shown_or_not(D::AlertSound),
        shown_or_not(D::AlertNotification),
        shown_or_not(D::TxMessagesToRxFrequency),
        shown_or_not(D::ShowFoxCodes),
        // The waterfall adjustments, which a station's page makes too.
        kind(|db| C::DisplaySetting(D::ZeroDb(db)), [-30, 0, 30], [31]),
        kind(|db| C::DisplaySetting(D::GainDb(db)), [10, 50, 80], [9]),
        kind(
            |factor| C::DisplaySetting(D::Speed(factor)),
            [0.5, 1.0, 1.0 + speed, 8.0],
            [1.0 + speed / 2.0],
        ),
        kind(
            |height| C::DisplaySetting(D::SignalHeightPx(height)),
            [None, Some(1), Some(240)],
            [Some(0)],
        ),
        shown_or_not(D::WaterfallCallsigns),
    ];
    kinds.extend(kinds_of_levels());
    kinds
}

fn no_header() -> CabrilloHeader {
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

/// None of the values, each with another, and only some.
fn headers() -> [CabrilloHeader; 3] {
    let whole = CabrilloHeader {
        location: Some(s("DX")),
        contest_name: Some(s("WW-DIGI")),
        header_callsign: Some(s("HB9BLA")),
        category_operator: Some(s("SINGLE-OP")),
        category_transmitter: Some(s("ONE")),
        category_power: Some(s("LOW")),
        category_assisted: Some(s("ASSISTED")),
        category_band: Some(s("ALL")),
        claimed_score: Some(s("1234")),
        operators: Some(s("HB9BLA HB9XYZ")),
        club: Some(s("USKA")),
        operator_name: Some(s("Änni")),
        address1: Some(s("Street 1")),
        address2: Some(s("Town \"2\"")),
    };
    let some = CabrilloHeader {
        club: Some(s("Club \\ 2")),
        address2: Some(s("Town")),
        ..no_header()
    };
    [no_header(), whole, some]
}

/// The names of the operator's own strategies.
const OWN: [&str; 3] = ["Mine", "DX only", "Field"];
/// The contents a strategy can have; the one after them is outside its rule.
const FORMS: usize = 4;

/// A strategy of the operator's own with one of its contents.
fn strategy(name: &str, form: usize) -> OperatingStrategy {
    let mut strategy = own_strategy(name);
    let bands = |bands: &[&str]| OperatingStrategyBands {
        bands: bands.iter().map(|band| s(band)).collect(),
    };
    let (ranking, auto) = (&mut strategy.ranking_keys, &mut strategy.auto_keys);
    match form {
        0 => {}
        1 => {
            strategy.operator_alert_sound = Some(OperatorAlertSound::Bell);
            ranking.bands = Some(bands(&["20m", "40m"]));
            ranking.skip_worked = Some(false);
            ranking.worked_before_thing = vec![WorkedBeforeThing::GridKey, WorkedBeforeThing::Dxcc];
            ranking.worked_before_scope = Some(WorkedBeforeScope::Ever);
            ranking.minimum_snr_db = Some(-20);
            ranking.treat73_as_cq = Some(false);
        }
        2 => {
            strategy.operator_alert_sound = Some(OperatorAlertSound::OldPhone);
            ranking.worked_before_basis = Some(WorkedBeforeBasis::NotWorked);
            ranking.region = Some(RegionKind::Selected);
            ranking.region_continents = vec![Continent::Oc, Continent::Af];
            ranking.worked_since = Some(WorkedSince {
                kind: WindowKind::FromTo,
                first_date: Some(s("2026-01-01")),
                last_date: Some(s("2026-12-31")),
            });
            ranking.dxcc_entities.included = vec![DXCCEntityEntry {
                kind: DXCCEntityEntryKind::Prefix,
                value: s("HB"),
                bands: Some(bands(&["20m"])),
            }];
            ranking.dxcc_entities.excluded = vec![DXCCEntityEntry {
                kind: DXCCEntityEntryKind::DxccEntity,
                value: s("Sicily"),
                bands: None,
            }];
            ranking.states.included = vec![s("CA")];
            ranking.states.excluded = vec![s("NY")];
            ranking.cq_directives.included = vec![s("DX")];
            ranking.cq_directives.excluded = vec![s("TEST")];
            ranking.order = vec![QSOValueCriterion::HearsUs, QSOValueCriterion::Snr];
        }
        3 => {
            auto.leave_mode = LeaveMode::Contest;
            auto.leave_calls = None;
            auto.tx_changes = Some(3);
            auto.move_every_psk_heard = 20;
            auto.move_every_psk_not_heard = 0;
            auto.move_every_no_psk_spots = 7;
            auto.cq_when_idle = true;
            auto.cq_wait_periods = 20;
            auto.retry_minutes = 120;
            auto.cq_quiet_periods = 0;
            auto.cq_calls = 99;
            strategy.highlights.swap(0, 14);
            strategy.highlights[1].on = false;
            strategy.highlights[2].background = s("#012abc");
        }
        _ => ranking.minimum_snr_db = Some(50),
    }
    strategy
}

fn strategies_text(strategies: &[OperatingStrategy]) -> String {
    let own = strategies.iter().skip(builtins());
    let own = own.map(
        |is| match (0..FORMS).find(|form| strategy(&is.name, *form) == *is) {
            Some(form) => format!("{:?} with content {form}", is.name),
            None => format!("{:?} with a content nobody entered", is.name),
        },
    );
    let own: Vec<String> = own.collect();
    format!("[the built-in ones, {}]", own.join(", "))
}

fn builtins() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| builtin_operating_strategies().len())
}

const WANTED: [&str; 4] = ["K1ABC", "W1AW", "HB9*", "DL?XY/P"];
const NO_PATTERNS: [&str; 3] = ["k1abc", "123", ""];

// ---------------------------------------------------------------------------------------------
// A course.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Who {
    Operator,
    Page(StationLetter),
    RadioController,
    Ranking(StationLetter),
}

impl Who {
    fn connection(self) -> SettingsConnection {
        match self {
            Who::Operator => op(),
            Who::Page(letter) => SettingsConnection::SettingsUI(letter),
            Who::RadioController => SettingsConnection::RadioControllerSettings,
            Who::Ranking(letter) => SettingsConnection::RankingSettings(letter),
        }
    }

    fn text(self) -> String {
        match self {
            Who::Operator => "the operator".into(),
            Who::Page(letter) => format!("the page of station {letter:?}"),
            Who::RadioController => "the radio controller".into(),
            Who::Ranking(letter) => format!("the ranking of station {letter:?}"),
        }
    }
}

/// A value in a SaveShack, and whether its sender may enter it.
#[derive(Debug, Clone, PartialEq)]
struct Named {
    change: SettingChange,
    fits: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Save(Vec<Named>),
    AddWanted(&'static str),
    RemoveWanted(&'static str),
    Worked(&'static str),
    Create(&'static str, usize),
    Change(&'static str, usize),
    Rename(&'static str, &'static str),
    Delete(&'static str),
}

impl What {
    /// The file that is written.
    fn file(&self) -> &'static str {
        match self {
            What::Save(_) => SHACK_SETTINGS,
            What::AddWanted(_) | What::RemoveWanted(_) | What::Worked(_) => WANTED_LIST,
            _ => OPERATING_STRATEGIES,
        }
    }

    fn text(&self) -> String {
        match self {
            What::Save(named) => {
                let named = named.iter().map(|Named { change, .. }| {
                    let text = match change {
                        SettingChange::DisplaySetting(change) => short(change),
                        change => short(change),
                    };
                    let value = text.split_once('(').map_or("", |(_, value)| value);
                    let value = value.strip_suffix(')').unwrap_or(value);
                    format!("{} to {value}", name_of(change))
                });
                let named: Vec<String> = named.collect();
                format!("changes {}", named.join(" and "))
            }
            What::AddWanted(pattern) => format!("puts {pattern:?} on the wanted list"),
            What::RemoveWanted(pattern) => format!("takes {pattern:?} off the wanted list"),
            What::Worked(pattern) => format!("says that the wanted {pattern:?} is worked"),
            What::Create(name, form) => format!("creates strategy {name:?} with content {form}"),
            What::Change(name, form) => format!("gives strategy {name:?} the content {form}"),
            What::Rename(name, new) => format!("renames strategy {name:?} to {new:?}"),
            What::Delete(name) => format!("deletes strategy {name:?}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// The program waits until saving() is false.
    InOrder,
    /// At once: the open keeping is in the files, or nothing of it.
    Applied,
    Dropped,
}

#[derive(Debug, Clone, PartialEq)]
enum Step {
    /// `old`: made from the revisions read at the start of the program, which each change taken
    /// since makes older ones.
    Gives { who: Who, what: What, old: bool },
    /// The open keeping ends; on real files each that is open and each that follows it.
    KeepingEnds,
    /// This of RUNS begins or ends at the station.
    Runs(usize, bool),
    /// Whether the files can be written.
    Files(bool),
    /// The program ends and starts again. With `reading` the PC has not yet given its AudioEndpoints
    /// after that start, and until it does every change waits.
    End { how: End, reading: bool },
    /// The PC gives its AudioEndpoints, or says that it cannot.
    Reading { failed: bool },
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    on_files: bool,
    /// It begins with collections that take one more entry each.
    nearly_full: bool,
    steps: Vec<Step>,
}

/// SplitMix64, with what it needs so that few changes come to nothing.
struct Dice {
    state: u64,
    /// The entries that are there if every change so far is taken.
    wanted: Vec<&'static str>,
    own: Vec<&'static str>,
}

impl Dice {
    fn roll(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.roll() % n as u64) as usize
    }
    fn percent(&mut self, n: usize) -> bool {
        self.below(100) < n
    }
    fn one_of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }

    fn named(&mut self, kinds: &[Kind]) -> Named {
        let kind = self.one_of(kinds);
        let fits = kind.unfit.is_empty() || !self.percent(8);
        let values = if fits { &kind.fit } else { &kind.unfit };
        let change = self.one_of(values).clone();
        Named { change, fits }
    }

    /// Values of a SaveShack from the first kinds, or else from the others.
    fn save(&mut self, (first, others): &(Vec<Kind>, Vec<Kind>), first_percent: usize) -> What {
        let count = match self.below(10) {
            0..=5 => 1,
            6..=7 => 2,
            _ => 3 + self.below(3),
        };
        let mut all: Vec<Named> = Vec::new();
        for _ in 0..count {
            let kinds = if self.percent(first_percent) {
                first
            } else {
                others
            };
            let named = self.named(kinds);
            // Now and then a name stands twice, which is refused.
            let is_new = all
                .iter()
                .all(|n| name_of(&n.change) != name_of(&named.change));
            if is_new || self.percent(10) {
                all.push(named);
            }
        }
        What::Save(all)
    }

    fn strategy_name(&mut self) -> &'static str {
        match self.percent(8) {
            true => "Default",
            false => self.one_of(&OWN),
        }
    }

    /// Mostly one of those that are there, else any.
    fn there_or(&mut self, there: &[&'static str], any: &[&'static str]) -> &'static str {
        match there.is_empty() || self.percent(10) {
            true => self.one_of(any),
            false => self.one_of(there),
        }
    }

    fn wanted(&mut self) -> What {
        match self.below(10) {
            0 => What::AddWanted(self.one_of(&NO_PATTERNS)),
            n if n < 5 || self.wanted.is_empty() => {
                let pattern = *self.one_of(&WANTED);
                self.wanted.push(pattern);
                What::AddWanted(pattern)
            }
            _ => {
                let pattern = self.there_or(&self.wanted.clone(), &WANTED);
                self.wanted.retain(|there| *there != pattern);
                What::RemoveWanted(pattern)
            }
        }
    }

    fn strategies(&mut self) -> What {
        // Now and then one outside a strategy's rule.
        let form = if self.percent(8) {
            FORMS
        } else {
            self.below(FORMS)
        };
        let name = self.there_or(&self.own.clone(), &OWN);
        match self.below(10) {
            n if n < 4 || self.own.is_empty() => {
                let name = self.strategy_name();
                self.own.extend(OWN.contains(&name).then_some(name));
                What::Create(name, form)
            }
            4..=6 => What::Change(name, form),
            7 => {
                let new = self.strategy_name();
                self.own.retain(|there| *there != name);
                self.own.extend(OWN.contains(&new).then_some(new));
                What::Rename(name, new)
            }
            _ => {
                self.own.retain(|there| *there != name);
                What::Delete(name)
            }
        }
    }

    fn act_of_the_operator(&mut self) -> What {
        match self.below(20) {
            0..=10 => {
                let mut what = self.save(kinds_of_the_operator(), 25);
                let What::Save(all) = &mut what else {
                    unreachable!("a SaveShack")
                };
                if self.percent(50) {
                    keep_the_comment(all);
                }
                if self.percent(3) {
                    let change = match self.percent(50) {
                        true => SettingChange::CatPlace(Some(cat_place("COM5", 9600))),
                        false => SettingChange::OtherName("shackId".into()),
                    };
                    let fits = false;
                    all.push(Named { change, fits });
                }
                what
            }
            11..=13 => self.wanted(),
            _ => self.strategies(),
        }
    }

    fn act_of_a_page(&mut self) -> What {
        if self.percent(35) {
            return self.wanted();
        }
        let (_, others) = kinds_of_the_operator();
        let adjustments = others.iter().filter(|k| is_waterfall_adjustment(&k.fit[0]));
        let adjustments: Vec<&Kind> = adjustments.collect();
        let first = self.below(adjustments.len());
        let count = 1 + self.below(2);
        let mut all = Vec::new();
        for i in first..first + count {
            let kind = adjustments[i % adjustments.len()];
            let fits = kind.unfit.is_empty() || !self.percent(8);
            let values = if fits { &kind.fit } else { &kind.unfit };
            let change = self.one_of(values).clone();
            all.push(Named { change, fits });
        }
        // The ShackUI alone edits it.
        if self.percent(5) {
            let change = SettingChange::Callsign("K9XYZ".into());
            let fits = false;
            all.push(Named { change, fits });
        }
        What::Save(all)
    }

    fn gives(&mut self) -> Step {
        let letter = *self.one_of(&[StationLetter::A, StationLetter::B]);
        let (who, what) = match self.below(20) {
            0..=11 => (Who::Operator, self.act_of_the_operator()),
            12..=14 => (Who::Page(letter), self.act_of_a_page()),
            15..=18 => {
                let mut what = self.save(kinds_of_the_radio_controller(), 20);
                if let What::Save(all) = &mut what {
                    // The radio controller saves a radio before it searches for its place.
                    let has = |all: &[Named], name| all.iter().any(|n| name_of(&n.change) == name);
                    if has(all, "radio") {
                        all.retain(|n| name_of(&n.change) != "cat_place");
                    }
                }
                (Who::RadioController, what)
            }
            _ => {
                let pattern = self.there_or(&self.wanted.clone(), &WANTED);
                (Who::Ranking(letter), What::Worked(pattern))
            }
        };
        let old = self.percent(12);
        Step::Gives { who, what, old }
    }
}

/// A QSO comment is entered together with retainQSOComment, else hardly one lives through a start.
fn keep_the_comment(all: &mut Vec<Named>) {
    let has = |all: &[Named], name| all.iter().any(|n| name_of(&n.change) == name);
    if has(all, "qso_comment") && !has(all, "retain_qso_comment") {
        let change = SettingChange::RetainQsoComment(true);
        all.push(Named { change, fits: true });
    }
}

fn invent(row: u64) -> Row {
    let on_files = row >= ROWS;
    let mut dice = Dice {
        state: (row + 1).wrapping_mul(0xD134_2543_DE82_EF95),
        wanted: Vec::new(),
        own: Vec::new(),
    };
    let nearly_full = !on_files && dice.percent(5);
    let mut writable = true;
    let mut steps = Vec::new();
    for course in 0..COURSES_IN_A_ROW {
        if on_files {
            // There the courses are few: the settings come in turn, each time with another value,
            // so that each is written with one that is not the first start's.
            let (in_use, others) = kinds_of_the_operator();
            let turn = ((row - ROWS) * COURSES_IN_A_ROW + course) as usize;
            let count = in_use.len() + others.len();
            let mut kinds = in_use.iter().chain(others);
            let kind = kinds.nth(turn % count).expect("a kind");
            let change = kind.fit[turn / count % kind.fit.len()].clone();
            let mut all = vec![Named { change, fits: true }];
            keep_the_comment(&mut all);
            let (who, what) = (Who::Operator, What::Save(all));
            let old = false;
            steps.push(Step::Gives { who, what, old });
        }
        // How often a change waits for its answer, and how often something runs.
        let ends = 15 + dice.below(35);
        let busy = 4 + dice.below(12);
        let length = 6 + dice.below(18);
        let mut runs = [false; RUNS.len()];
        for _ in 0..length {
            steps.push(match dice.below(100) {
                n if n < ends => Step::KeepingEnds,
                n if n < ends + busy => {
                    let which = dice.below(RUNS.len());
                    runs[which] = !runs[which];
                    Step::Runs(which, runs[which])
                }
                n if n < ends + busy + if writable { 4 } else { 16 } => {
                    writable = !writable;
                    Step::Files(writable)
                }
                _ => dice.gives(),
            });
        }
        let how = match dice.below(4) {
            _ if on_files => End::InOrder,
            0..=1 => End::InOrder,
            2 => End::Applied,
            _ => End::Dropped,
        };
        let reading = false;
        steps.push(Step::End { how, reading });
    }
    if !on_files {
        steps = with_open_readings(steps, row);
    }
    Row {
        on_files,
        nearly_full,
        steps,
    }
}

/// The steps with some starts whose reading of the AudioEndpoints comes some steps later, or not
/// before the next end.
fn with_open_readings(steps: Vec<Step>, row: u64) -> Vec<Step> {
    let mut dice = Dice {
        state: (row + 1).wrapping_mul(0xA076_1D64_78BD_642F),
        wanted: Vec::new(),
        own: Vec::new(),
    };
    let mut all = Vec::new();
    // The steps left until the reading comes.
    let mut comes_after = None;
    for mut step in steps {
        if comes_after == Some(0) {
            let failed = dice.percent(30);
            all.push(Step::Reading { failed });
        }
        comes_after = comes_after.and_then(|left: usize| left.checked_sub(1));
        if let Step::End { reading, .. } = &mut step {
            *reading = dice.percent(25);
            comes_after = reading.then(|| 1 + dice.below(12));
        }
        all.push(step);
    }
    all
}

// ---------------------------------------------------------------------------------------------
// A course played.

/// What the courses must have shown, so that there was something to judge.
mod shown {
    pub const WAITING: &str = "a change given before the one before it was answered";
    pub const SAME_SENDER: &str = "a change given before the same sender's one was answered";
    pub const THREE: &str = "a third change given before the first was answered";
    pub const TAKEN_BY: [&str; 4] = [
        "the operator's change taken",
        "a station page's change taken",
        "the radio controller's change taken",
        "a worked call of ranking taken",
    ];
    pub const LEVEL_BETWEEN: &str =
        "the operator's change taken that waited behind a level, a power or a catPlace";
    pub const IN_USE: [&str; 4] = [
        "refused because Auto is on",
        "refused because of a QSO",
        "refused because of a transmission",
        "refused because of a Tune",
    ];
    pub const TAKEN_WHILE_RUNNING: &str = "a change taken while something runs";
    pub const INVALID: &str = "refused with invalidSettings";
    pub const CONFLICT: &str = "refused with revisionConflict";
    pub const EXISTS: &str = "refused with entryExists";
    pub const UNKNOWN: &str = "refused with entryUnknown";
    pub const FULL: &str = "refused with collectionFull";
    pub const UNSAVED: &str = "a change that could not be saved";
    pub const SAVED_AGAIN: &str = "a change taken after one that could not be saved";
    pub const IN_ORDER_OPEN: &str = "an end in order with changes still open";
    pub const APPLIED: &str = "an abrupt end with the open change in the files";
    pub const DROPPED: &str = "an abrupt end with nothing of the open change in the files";
    pub const MIDDLE: &str = "a change taken after a start in the middle";
    pub const READING: &str = "a change that waits for the AudioEndpoints alone";
    pub const READING_GIVEN: &str = "the AudioEndpoints given while changes wait for them";
    pub const READING_FAILED: &str = "the reading of the AudioEndpoints failed while changes wait";
    pub const READING_IN_ORDER: &str = "an end in order while changes wait for the AudioEndpoints";
    pub const READING_ABRUPT: &str = "an abrupt end while changes wait for the AudioEndpoints";
    pub const COMMENT_GONE: &str = "a QSO comment gone at the start";
    pub const COMMENT_KEPT: &str = "a QSO comment kept over the start";
    pub const PLACE_CLEARED: &str = "a catPlace cleared by another radio";

    /// What the courses on real files must show too.
    pub const ON_FILES: [&str; 9] = [
        WAITING,
        SAME_SENDER,
        THREE,
        LEVEL_BETWEEN,
        CONFLICT,
        UNSAVED,
        SAVED_AGAIN,
        IN_ORDER_OPEN,
        MIDDLE,
    ];

    /// What the courses on the FakeStorage must show.
    pub fn all() -> Vec<&'static str> {
        let more = [
            TAKEN_WHILE_RUNNING,
            INVALID,
            EXISTS,
            UNKNOWN,
            FULL,
            APPLIED,
            DROPPED,
            READING,
            READING_GIVEN,
            READING_FAILED,
            READING_IN_ORDER,
            READING_ABRUPT,
            COMMENT_GONE,
            COMMENT_KEPT,
            PLACE_CLEARED,
        ];
        [&ON_FILES[..], &TAKEN_BY, &IN_USE, &more].concat()
    }
}

/// The changes of the collections, as `Seen::lived` names them.
const COLLECTION_CHANGES: [&str; 7] = [
    "a wanted entry added",
    "a wanted entry removed",
    "a wanted entry worked",
    "a strategy created",
    "a strategy changed",
    "a strategy renamed",
    "a strategy deleted",
];

#[derive(Debug, Default)]
struct Seen {
    /// How often each of `shown` came.
    times: BTreeMap<&'static str, usize>,
    /// The kinds of changes that were taken and that a next start then had.
    lived: BTreeSet<&'static str>,
}

/// A change given and not answered.
struct Open {
    who: Who,
    what: What,
    request: SettingsRequest,
    /// Which of RUNS ran at some time since it was given, and which the whole time.
    ran: [bool; 4],
    ran_always: [bool; 4],
    behind_a_level: bool,
}

impl Open {
    /// Whether it solely has values that carry no revision.
    fn is_of_the_view(&self) -> bool {
        matches!(&self.what, What::Save(all) if all.iter().all(|n| is_of_the_view(&n.change)))
    }

    /// The radio controller's saving that leaves the revision.
    fn is_uncounted_saving(&self) -> bool {
        self.who == Who::RadioController && !self.is_counted()
    }

    /// Whether it raises the revision of its settings ('CL-005-07').
    fn is_counted(&self) -> bool {
        match (&self.what, self.who) {
            (What::Save(_), Who::Operator) => !self.is_of_the_view(),
            (What::Save(all), Who::RadioController) => all
                .iter()
                .any(|n| matches!(name_of(&n.change), "radio" | "slice_count")),
            (What::Save(_), _) => false,
            _ => true,
        }
    }
}

/// Which keepings have ended when answers come.
#[derive(Clone, Copy, PartialEq)]
enum Ended {
    None,
    One(KeepOutcome),
    /// On real files: every one.
    All,
}

struct Play {
    b: Bench,
    /// On real files: their directory and those another program holds.
    directory: Option<PathBuf>,
    held: Vec<(&'static str, File)>,
    /// What the settings should be by the changes given and answered.
    should: SettingsValues,
    first: SettingsValues,
    /// The revisions at the start of this run: settings, strategies, wanted list.
    read_at_start: [i64; 3],
    open: VecDeque<Open>,
    /// The reading of the AudioEndpoints the PC has not yet answered.
    reading: Option<ReadId>,
    runs: [bool; 4],
    writable: bool,
    /// The settings themselves were saved once: until then each start draws another shackId.
    settings_saved: bool,
    starts: usize,
    /// A change could not be saved, and none was taken since.
    failed_last: bool,
    /// Taken in this run.
    fresh: Vec<SettingChange>,
    fresh_in_collections: BTreeSet<&'static str>,
    seen: Seen,
    /// The course in plain words.
    log: Vec<String>,
}

fn setup() -> Setup {
    let rigs = vec![rig("Icom", "IC-7300", true), rig("Icom", "IC-705", true)];
    Setup {
        shack: ShackState {
            slices_offered: SLICES_OFFERED,
            hamlib_rigs: rigs,
            ..ShackState::default()
        },
        ..Setup::default()
    }
}

/// The parts of the settings before a course on the FakeStorage.
fn fake_files(nearly_full: bool) -> std::rc::Rc<std::cell::RefCell<StorageState>> {
    let storage = StorageState::with_first_values();
    let mut files = storage.borrow_mut();
    files.put(None, KeptPart::CountryFile(CTY_TEXT.into()));
    if nearly_full {
        let names = 1..strategy_limits::OPERATING_STRATEGIES_MAX;
        let strategies = names.map(|n| own_strategy(&format!("Kept {n}"))).collect();
        files.put(
            None,
            KeptPart::OperatingStrategies {
                strategies,
                strategies_revision: 20,
            },
        );
        let entry = |n| WantedEntry {
            pattern: format!("Q{n}A"),
            added_utc_ms: T0 - 1000,
        };
        let wanted_list = (1..strategy_limits::WANTED_LIST_MAX).map(entry).collect();
        files.put(
            None,
            KeptPart::WantedList {
                wanted_list,
                wanted_list_revision: 120,
            },
        );
    }
    drop(files);
    storage
}

fn revisions(values: &SettingsValues) -> [i64; 3] {
    [
        values.revision,
        values.strategies_revision,
        values.wanted_list_revision,
    ]
}

impl Play {
    fn new(course: &Row, folder: &TestFolder) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = course.on_files.then(|| {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let directory = folder.join(&n.to_string());
            fs::create_dir(&directory).expect("a directory of the course");
            // Small, since every request copies the whole CountryFile.
            fs::write(directory.join(COUNTRY_FILE), CTY_TEXT).expect("a kept country file");
            directory
        });
        let b = match &directory {
            Some(directory) => Bench::start_on_files(setup(), directory),
            None => Bench::start(setup(), fake_files(course.nearly_full)),
        };
        let first = b.values();
        assert_eq!(first.settings_question, SettingsQuestion::None);
        assert!(
            first.unusable_saved.is_empty() && first.country_file_status.dxcc_entity_count < 10,
            "inconclusive: the files before the course are not read"
        );
        Play {
            b,
            directory,
            held: Vec::new(),
            should: first.clone(),
            read_at_start: revisions(&first),
            first,
            open: VecDeque::new(),
            reading: None,
            runs: [false; 4],
            writable: true,
            settings_saved: false,
            starts: 1,
            failed_last: false,
            fresh: Vec::new(),
            fresh_in_collections: BTreeSet::new(),
            seen: Seen::default(),
            log: Vec::new(),
        }
    }

    fn says(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
    }

    fn saw(&mut self, what: &'static str) {
        *self.seen.times.entry(what).or_default() += 1;
    }

    // The rules.

    /// The reasons for which this change may be refused now, each with whether it must be.
    fn reasons(&self, open: &Open) -> Vec<(SettingsRefusal, bool)> {
        use SettingsRefusal::*;
        let should = &self.should;
        let own = |name: &str| {
            let mut own = should.operating_strategies.iter().skip(builtins());
            own.any(|s| s.name == name)
        };
        let has_name = |name: &str| should.operating_strategies.iter().any(|s| s.name == name);
        let is_wanted = |pattern: &str| should.wanted_list.iter().any(|w| w.pattern == pattern);
        let mut reasons = Vec::new();
        let mut applies = |reason, applies: bool| {
            if applies {
                reasons.push((reason, true));
            }
        };
        let current = match &open.what {
            What::Save(_) => should.revision,
            What::AddWanted(_) | What::RemoveWanted(_) | What::Worked(_) => {
                should.wanted_list_revision
            }
            _ => should.strategies_revision,
        };
        let from = expected_revision(&open.request);
        applies(RevisionConflict, from.is_some_and(|from| from != current));
        match &open.what {
            What::Save(all) => {
                let names: BTreeSet<_> = all.iter().map(|n| name_of(&n.change)).collect();
                let twice = names.len() < all.len();
                applies(InvalidSettings, twice || all.iter().any(|n| !n.fits));
                if open.who == Who::Operator {
                    let in_use = |ran: &[bool; 4]| {
                        let uses = |n: &Named| (0..4).any(|i| used_by(&n.change)[i] && ran[i]);
                        all.iter().any(uses)
                    };
                    if in_use(&open.ran) {
                        reasons.push((InUse, in_use(&open.ran_always)));
                    }
                }
            }
            What::AddWanted(pattern) => {
                applies(InvalidSettings, NO_PATTERNS.contains(pattern));
                applies(EntryExists, is_wanted(pattern));
                let is_full = should.wanted_list.len() >= strategy_limits::WANTED_LIST_MAX;
                applies(CollectionFull, is_full);
            }
            What::RemoveWanted(pattern) => applies(EntryUnknown, !is_wanted(pattern)),
            What::Worked(pattern) => {
                applies(InvalidSettings, pattern.contains(['*', '?']));
                applies(EntryUnknown, !is_wanted(pattern));
            }
            What::Create(name, form) => {
                applies(InvalidSettings, *form >= FORMS);
                applies(EntryExists, has_name(name));
                let count = should.operating_strategies.len() - builtins();
                let is_full = count >= strategy_limits::OPERATING_STRATEGIES_MAX;
                applies(CollectionFull, is_full);
            }
            What::Change(name, form) => {
                applies(InvalidSettings, *form >= FORMS);
                applies(EntryUnknown, !own(name));
            }
            What::Rename(name, new) => {
                applies(EntryUnknown, !own(name));
                applies(EntryExists, name != new && has_name(new));
            }
            What::Delete(name) => applies(EntryUnknown, !own(name)),
        }
        reasons
    }

    /// Judges one answer; `outcome`: how the keeping of its change ended, if one did. One "taken"
    /// puts the change into the list.
    fn judge(
        &mut self,
        open: Open,
        answer: &SettingsAnswer,
        outcome: Option<KeepOutcome>,
    ) -> Holds {
        let reasons = self.reasons(&open);
        let must_be_refused = reasons.iter().any(|(_, must)| *must);
        let names: Vec<_> = reasons.iter().map(|(reason, _)| *reason).collect();
        let refusal_due = || rule_of_refusals(&names);
        match answer {
            SettingsAnswer::Refused(refused) => {
                let reason = refused.reason;
                self.says(format!("  -> refused with {reason:?}"));
                hold(names.contains(&reason), NO_REASON, || match names[..] {
                    [] => format!("{reason:?}, though nothing speaks against the change"),
                    _ => format!("{reason:?}, though what applies is {names:?}"),
                })?;
                let field = &refused.field;
                hold(
                    field.is_none() || reason == SettingsRefusal::InvalidSettings,
                    NO_REASON,
                    || format!("{reason:?} names the field {field:?}, though no value is wrong"),
                )?;
                self.saw(match reason {
                    SettingsRefusal::InvalidSettings => shown::INVALID,
                    SettingsRefusal::RevisionConflict => shown::CONFLICT,
                    SettingsRefusal::EntryExists => shown::EXISTS,
                    SettingsRefusal::EntryUnknown => shown::UNKNOWN,
                    SettingsRefusal::CollectionFull => shown::FULL,
                    _ => return self.judge_in_use(&open, refused.what_runs),
                });
                Ok(())
            }
            SettingsAnswer::Failed(failed) => {
                let reason = failed.reason;
                self.says(format!("  -> failed with {reason:?}"));
                hold(!must_be_refused, refusal_due(), || {
                    format!("it fails instead, though what applies is {names:?}")
                })?;
                let is_unsaved = outcome == Some(KeepOutcome::Failed);
                hold(is_unsaved, UNSAVED, || {
                    format!("{reason:?}, though the files could be written")
                })?;
                hold(
                    reason == SettingsFailure::StorageUnavailable,
                    UNSAVED,
                    || format!("it says {reason:?}"),
                )?;
                self.saw(shown::UNSAVED);
                self.failed_last = true;
                Ok(())
            }
            SettingsAnswer::Taken(_) => {
                self.says("  -> taken");
                hold(!must_be_refused, refusal_due(), || {
                    format!("it is taken, though {names:?} applies")
                })?;
                match outcome {
                    None => hold(false, SAVED, || {
                        "it comes before the keeping has ended".into()
                    }),
                    Some(KeepOutcome::Kept) => {
                        self.take(open);
                        Ok(())
                    }
                    Some(_) => hold(false, UNSAVED, || {
                        "it is answered with \"taken\", though the files could not be written"
                            .into()
                    }),
                }
            }
        }
    }

    fn judge_in_use(&mut self, open: &Open, what_runs: Option<WhatRuns>) -> Holds {
        let What::Save(all) = &open.what else {
            unreachable!("only a SaveShack is in use")
        };
        let named = RUNS.iter().position(|(runs, _)| Some(*runs) == what_runs);
        let uses = |i: usize| open.ran[i] && all.iter().any(|n| used_by(&n.change)[i]);
        let named = named.filter(|i| uses(*i));
        hold(named.is_some(), NO_REASON, || {
            format!("it says that {what_runs:?} runs, which does not run or not use it")
        })?;
        self.saw(shown::IN_USE[named.unwrap_or_default()]);
        Ok(())
    }

    /// Puts a change that was taken into the list.
    fn take(&mut self, open: Open) {
        self.saw_taken(&open);
        let counts = i64::from(open.is_counted());
        let now = *self.b.clock.borrow();
        let should = &mut self.should;
        let of_name = |strategies: &[OperatingStrategy], name: &str| {
            let at = strategies.iter().position(|s| s.name == name);
            at.expect("known, else it had to be refused")
        };
        let kind = match open.what {
            What::Save(all) => {
                let radio = should.radio.clone();
                for Named { change, .. } in all {
                    if !stands(should, &change) {
                        put(should, &change);
                        self.fresh.push(change);
                    }
                }
                let cleared = should.radio != radio && should.cat_place.take().is_some();
                should.revision += counts;
                self.settings_saved = true;
                if cleared {
                    self.saw(shown::PLACE_CLEARED);
                }
                return;
            }
            What::AddWanted(pattern) => {
                should.wanted_list.push(WantedEntry {
                    pattern: pattern.into(),
                    added_utc_ms: now,
                });
                COLLECTION_CHANGES[0]
            }
            What::RemoveWanted(pattern) => {
                should.wanted_list.retain(|w| w.pattern != pattern);
                COLLECTION_CHANGES[1]
            }
            What::Worked(pattern) => {
                should.wanted_list.retain(|w| w.pattern != pattern);
                COLLECTION_CHANGES[2]
            }
            What::Create(name, form) => {
                should.operating_strategies.push(strategy(name, form));
                COLLECTION_CHANGES[3]
            }
            What::Change(name, form) => {
                let at = of_name(&should.operating_strategies, name);
                should.operating_strategies[at] = strategy(name, form);
                COLLECTION_CHANGES[4]
            }
            What::Rename(name, new) => {
                let at = of_name(&should.operating_strategies, name);
                // As the request had it, which another change may have made old.
                let SettingsRequest::UpdateEntry(update) = open.request else {
                    unreachable!("a renaming is an UpdateEntry")
                };
                let renamed = update.operating_strategy.expect("the strategy");
                assert_eq!(renamed.name, new);
                should.operating_strategies[at] = renamed;
                COLLECTION_CHANGES[5]
            }
            What::Delete(name) => {
                let at = of_name(&should.operating_strategies, name);
                should.operating_strategies.remove(at);
                COLLECTION_CHANGES[6]
            }
        };
        match COLLECTION_CHANGES[..3].contains(&kind) {
            true => should.wanted_list_revision += counts,
            false => should.strategies_revision += counts,
        }
        self.fresh_in_collections.insert(kind);
    }

    fn saw_taken(&mut self, open: &Open) {
        self.saw(match open.who {
            Who::Operator => shown::TAKEN_BY[0],
            Who::Page(_) => shown::TAKEN_BY[1],
            Who::RadioController => shown::TAKEN_BY[2],
            Who::Ranking(_) => shown::TAKEN_BY[3],
        });
        let is_operators = open.who == Who::Operator && matches!(open.what, What::Save(_));
        if is_operators && open.is_counted() && open.behind_a_level {
            self.saw(shown::LEVEL_BETWEEN);
        }
        if open.ran.contains(&true) {
            self.saw(shown::TAKEN_WHILE_RUNNING);
        }
        if std::mem::take(&mut self.failed_last) {
            self.saw(shown::SAVED_AGAIN);
        }
        if self.starts > 1 {
            self.saw(shown::MIDDLE);
        }
    }

    /// Judges what an event gave: the answers, the settings and saving().
    fn event(&mut self, mut ended: Ended) -> Holds {
        let answers = std::mem::take(&mut self.b.port.borrow_mut().answers);
        let (mut any_taken, mut any_other) = (false, false);
        for (connection, answer) in answers {
            let Some(open) = self.open.pop_front() else {
                let what = || format!("an answer more than changes were given: {}", short(&answer));
                return hold(false, ONE_ANSWER, what);
            };
            let is_its_own = open.who.connection() == connection;
            hold(
                is_its_own && *request_of(&answer) == open.request,
                ONE_ANSWER,
                || {
                    let (who, what) = (open.who.text(), open.what.text());
                    format!(
                        "{who} {what} and waits, but there comes over {connection:?}: {}",
                        short(&answer)
                    )
                },
            )?;
            let is_refused = matches!(answer, SettingsAnswer::Refused(_));
            let outcome = match ended {
                Ended::None => None,
                Ended::One(_) if is_refused => None,
                Ended::One(outcome) => {
                    ended = Ended::None;
                    Some(outcome)
                }
                Ended::All => {
                    let file = open.what.file();
                    let is_held = self.held.iter().any(|(held, _)| *held == file);
                    Some(match is_held {
                        true => KeepOutcome::Failed,
                        false => KeepOutcome::Kept,
                    })
                }
            };
            match answer {
                SettingsAnswer::Taken(_) => any_taken = true,
                _ => any_other = true,
            }
            self.judge(open, &answer, outcome)?;
        }
        hold(!matches!(ended, Ended::One(_)), ONE_ANSWER, || {
            "the writing has ended, and the change gets no answer".into()
        })?;
        let rule = if any_other && !any_taken {
            NOTHING
        } else {
            LAST
        };
        self.judge_settings(rule)?;
        hold(
            self.b.settings.saving() || self.open.is_empty(),
            SAVING,
            || format!("{} given and not answered", self.open.len()),
        )
    }

    fn judge_settings(&self, rule: &str) -> Holds {
        let all = differences(self.b.settings.values(), &self.should);
        let only_revisions = all.iter().all(|(name, _)| REVISIONS.contains(name));
        let rule = if only_revisions { REVISION } else { rule };
        hold(all.is_empty(), rule, || {
            let all: Vec<String> = all.into_iter().map(|(_, text)| text).collect();
            all.join("; ")
        })
    }

    // What happens.

    fn step(&mut self, step: &Step) -> Holds {
        // While nothing is open: what is then given is stamped with this time, whenever its turn is.
        if self.open.is_empty() {
            *self.b.clock.borrow_mut() += 1000;
        }
        match step {
            Step::Gives { who, what, old } => self.gives(*who, what, *old),
            Step::KeepingEnds => match self.open.is_empty() {
                true => Ok(()),
                false if self.waits_for_reading() => Ok(()),
                false => self.keeping_ends(),
            },
            Step::Runs(which, on) => self.runs(*which, *on),
            Step::Files(writable) => self.files(*writable),
            Step::End { how, reading } => {
                match how {
                    End::InOrder => self.ends_in_order()?,
                    End::Applied => self.ends_abruptly(true)?,
                    End::Dropped => self.ends_abruptly(false)?,
                }
                let rule = match how {
                    End::InOrder => NEXT_START,
                    _ => ABRUPT,
                };
                self.next_start(rule, *reading)
            }
            Step::Reading { failed } => self.reading_comes(*failed),
        }
    }

    /// Nothing is being written, and the PC has not yet given its AudioEndpoints.
    fn waits_for_reading(&self) -> bool {
        self.reading.is_some() && self.b.pending_keepings() == 0
    }

    /// The reading comes; the keepings it lets begin stay open.
    fn reading_comes(&mut self, failed: bool) -> Holds {
        let Some(read) = self.reading.take() else {
            return Ok(());
        };
        self.says(match failed {
            true => "the PC cannot give its AudioEndpoints",
            false => "the PC gives its AudioEndpoints",
        });
        if !self.open.is_empty() {
            self.saw(match failed {
                true => shown::READING_FAILED,
                false => shown::READING_GIVEN,
            });
        }
        // None of them is one a course names: the settings then have no name of it to save.
        let endpoints = match failed {
            true => Vec::new(),
            false => vec![input("mic", "Microphone"), output("speaker", "Speaker")],
        };
        self.b
            .settings
            .audio_endpoints_reading(AudioEndpointsReading {
                read,
                endpoints,
                failed,
            });
        self.event(Ended::None)
    }

    fn gives(&mut self, who: Who, what: &What, old: bool) -> Holds {
        let newest = revisions(&self.should);
        let of = match what.file() {
            SHACK_SETTINGS => 0,
            OPERATING_STRATEGIES => 1,
            _ => 2,
        };
        let from = if old { self.read_at_start } else { newest };
        let request = self.request(who, what, from[of]);
        let has_revision = expected_revision(&request).is_some();
        let older = match has_revision && from[of] != newest[of] {
            true => ", from an older revision",
            false => "",
        };
        self.says(format!("{} {}{older}", who.text(), what.text()));
        if !self.open.is_empty() {
            self.saw(shown::WAITING);
        }
        if self.open.iter().any(|open| open.who == who) {
            self.saw(shown::SAME_SENDER);
        }
        if self.open.len() == 2 {
            self.saw(shown::THREE);
        }
        let last = self.open.back();
        self.open.push_back(Open {
            who,
            what: what.clone(),
            request: request.clone(),
            ran: self.runs,
            ran_always: self.runs,
            behind_a_level: last.is_some_and(Open::is_uncounted_saving),
        });
        self.b.send(who.connection(), request);
        if self.waits_for_reading() {
            self.saw(shown::READING);
        }
        self.event(Ended::None)
    }

    fn request(&self, who: Who, what: &What, revision: i64) -> SettingsRequest {
        let from = Some(revision);
        let delete = |collection, key: &str| {
            SettingsRequest::DeleteEntry(DeleteEntry {
                collection,
                expected_revision: from,
                key: key.into(),
            })
        };
        match what {
            What::Save(all) => {
                let changes: Vec<_> = all.iter().map(|n| n.change.clone()).collect();
                let has_none = who != Who::Operator || changes.iter().all(is_of_the_view);
                save(if has_none { None } else { from }, changes)
            }
            What::AddWanted(pattern) => create_wanted(from, pattern),
            What::RemoveWanted(pattern) => delete(SettingsCollection::WantedList, pattern),
            What::Worked(pattern) => SettingsRequest::WantedWorked(WantedWorked {
                pattern: s(pattern),
            }),
            What::Create(name, form) => create_strategy(from, strategy(name, *form)),
            What::Change(name, form) => update_strategy(from, name, strategy(name, *form)),
            What::Rename(name, new) => {
                let mut all = self.should.operating_strategies.iter();
                let is = all.find(|s| s.name == *name).cloned();
                let renamed = OperatingStrategy {
                    name: s(new),
                    ..is.unwrap_or_else(|| strategy(name, 0))
                };
                update_strategy(from, name, renamed)
            }
            What::Delete(name) => delete(SettingsCollection::OperatingStrategies, name),
        }
    }

    /// The open keeping ends, on real files every one.
    fn keeping_ends(&mut self) -> Holds {
        if self.directory.is_some() {
            self.says("every writing ends");
            self.b.finish_keepings();
            return self.event(Ended::All);
        }
        let outcome = match self.writable {
            true => KeepOutcome::Kept,
            false => KeepOutcome::Failed,
        };
        let next = {
            let mut files = self.b.storage.borrow_mut();
            let next = (!files.pending.is_empty()).then(|| files.pending.remove(0));
            if let (Some((_, step)), KeepOutcome::Kept) = (&next, outcome) {
                files.apply(step);
            }
            next
        };
        let Some((id, _)) = next else {
            return hold(false, ONE_ANSWER, || {
                "a change waits for its answer, and nothing is being written".into()
            });
        };
        self.says(match self.writable {
            true => "the writing ends well",
            false => "the writing fails",
        });
        self.b.settings.kept(id, outcome);
        self.event(Ended::One(outcome))
    }

    fn runs(&mut self, which: usize, on: bool) -> Holds {
        let (what, name) = RUNS[which];
        let verb = if on { "begins" } else { "ends" };
        self.says(format!("{name} {verb} at station A"));
        self.runs[which] = on;
        for open in &mut self.open {
            open.ran[which] |= on;
            open.ran_always[which] &= on;
        }
        let at = vec![on];
        match what {
            WhatRuns::Auto => self.b.shack(ShackAttribute::AutoOnAtStations, |s| {
                s.auto_on_at_stations = at
            }),
            WhatRuns::Qso => self.b.shack(ShackAttribute::QsoActiveAtStations, |s| {
                s.qso_active_at_stations = at
            }),
            WhatRuns::Transmission => self.b.shack(ShackAttribute::OnAirAtStations, |s| {
                s.on_air_at_stations = at
            }),
            _ => self.b.shack(ShackAttribute::TuneOnAtStations, |s| {
                s.tune_on_at_stations = at
            }),
        }
        self.event(Ended::None)
    }

    fn files(&mut self, writable: bool) -> Holds {
        if self.writable == writable {
            return Ok(());
        }
        let directory = self.directory.clone();
        // On real files the open change is being written already.
        if directory.is_some() && !self.open.is_empty() {
            self.keeping_ends()?;
        }
        self.writable = writable;
        self.says(match (writable, directory.is_some()) {
            (true, _) => "the files can be written again",
            (false, false) => "the files cannot be written from now on",
            (false, true) => "another program opens the files, which then cannot be written",
        });
        self.held.clear();
        if let (Some(directory), false) = (directory, writable) {
            let files = [SHACK_SETTINGS, OPERATING_STRATEGIES, WANTED_LIST];
            for file in files {
                let path = directory.join(file);
                if path.is_file() {
                    self.says(format!("  (it has {file} open)"));
                    self.held.push((file, hold_against_renaming(&path)));
                }
            }
        }
        Ok(())
    }

    fn ends_in_order(&mut self) -> Holds {
        self.says("the program is closed");
        if !self.open.is_empty() {
            self.saw(shown::IN_ORDER_OPEN);
            if self.waits_for_reading() {
                self.saw(shown::READING_IN_ORDER);
            }
        }
        // As the shack does: it waits while saving() says true, and only then stops. The PC gives its
        // AudioEndpoints in that time.
        while self.b.settings.saving() {
            hold(!self.open.is_empty(), SAVING, || {
                "it says true for ever, though every change is answered".into()
            })?;
            match self.waits_for_reading() {
                true => self.reading_comes(false)?,
                false => self.keeping_ends()?,
            }
        }
        Ok(())
    }

    fn ends_abruptly(&mut self, applied: bool) -> Holds {
        if self.waits_for_reading() && !self.open.is_empty() {
            self.saw(shown::READING_ABRUPT);
        }
        let pending = std::mem::take(&mut self.b.storage.borrow_mut().pending);
        let step = pending.into_iter().next();
        let open = self.open.pop_front();
        self.open.clear();
        match (step, open) {
            (Some((_, step)), Some(open)) if applied && self.writable => {
                self.says(
                    "the program ends abruptly, with the change that was being saved in the files",
                );
                self.saw(shown::APPLIED);
                self.b.storage.borrow_mut().apply(&step);
                let reasons = self.reasons(&open);
                let must_be_refused = reasons.iter().any(|(_, must)| *must);
                let names: Vec<_> = reasons.iter().map(|(reason, _)| *reason).collect();
                hold(!must_be_refused, rule_of_refusals(&names), || {
                    format!("it was being saved, though {names:?} applies")
                })?;
                self.take(open);
            }
            (Some(_), _) => {
                self.says(
                    "the program ends abruptly, with nothing of the open change in the files",
                );
                self.saw(shown::DROPPED);
            }
            (None, _) => self.says("the program ends abruptly"),
        }
        Ok(())
    }

    /// `reading`: the PC does not yet give its AudioEndpoints.
    fn next_start(&mut self, rule: &str, reading: bool) -> Holds {
        self.says(match reading {
            true => "the program starts again, and the PC has not yet given its AudioEndpoints",
            false => "the program starts again",
        });
        // A start takes up neither Auto, a QSO, a Tune nor a transmission.
        self.runs = [false; 4];
        self.b = match &self.directory {
            Some(directory) => {
                let time_ms = *self.b.clock.borrow();
                Bench::start_on_files(Setup { time_ms, ..setup() }, directory)
            }
            None => {
                *self.b.shack.borrow_mut() = setup().shack;
                self.b.restart_with((!reading).then(Vec::new))
            }
        };
        self.reading = reading.then(|| self.b.last_read());
        let should = &mut self.should;
        if should.qso_comment.is_some() {
            if should.retain_qso_comment {
                self.saw(shown::COMMENT_KEPT);
            } else {
                should.qso_comment = None;
                self.saw(shown::COMMENT_GONE);
            }
        }
        if !self.settings_saved {
            self.should.shack_id = self.b.settings.values().shack_id.clone();
        }
        self.judge_settings(rule)?;
        self.starts += 1;
        self.read_at_start = revisions(&self.should);
        for change in std::mem::take(&mut self.fresh) {
            // Only another value than the first start's shows that it was read.
            if stands(&self.should, &change) && !stands(&self.first, &change) {
                self.seen.lived.insert(name_of(&change));
            }
        }
        self.seen.lived.append(&mut self.fresh_in_collections);
        Ok(())
    }
}

/// The rule by which a change is refused for these reasons.
fn rule_of_refusals(reasons: &[SettingsRefusal]) -> &'static str {
    match reasons {
        [SettingsRefusal::RevisionConflict] => STALE,
        _ => REFUSED,
    }
}

fn expected_revision(request: &SettingsRequest) -> Option<i64> {
    match request {
        SettingsRequest::SaveShack(save) => save.expected_revision,
        SettingsRequest::CreateEntry(create) => create.expected_revision,
        SettingsRequest::UpdateEntry(update) => update.expected_revision,
        SettingsRequest::DeleteEntry(delete) => delete.expected_revision,
        _ => None,
    }
}

#[derive(Default)]
struct Played {
    broken: Option<Broken>,
    /// How often the program was started: the last start began the course that breaks the rule.
    starts: usize,
    seen: Seen,
    log: Vec<String>,
}

fn played(row: &Row, folder: &TestFolder) -> Played {
    let mut play = None;
    let holds = catch_unwind(AssertUnwindSafe(|| {
        let play = play.insert(Play::new(row, folder));
        row.steps.iter().try_for_each(|step| play.step(step))
    }));
    // A panic is one of the Bench, the settings or this test; its message has been printed with its
    // place. It counts as a broken rule, so that its course is seen too.
    let holds = holds.unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        let text = text.unwrap_or("a panic without a text");
        let (rule, what) = text.split_once('\n').unwrap_or((text, "a panic"));
        hold(false, rule, || what.into())
    });
    let broken = holds.err();
    match play {
        Some(Play {
            starts, seen, log, ..
        }) => Played {
            broken,
            starts,
            seen,
            log,
        },
        None => Played {
            broken,
            ..Played::default()
        },
    }
}

// ---------------------------------------------------------------------------------------------
// A course cut down.

/// The row without each thing of its step `i` that can be left out, and first without many steps,
/// which is faster.
fn with_less(row: &Row, i: usize) -> Vec<Row> {
    let mut all = Vec::new();
    let mut without = |leave_out: &dyn Fn(&mut Row)| {
        let mut less = row.clone();
        leave_out(&mut less);
        if less != *row {
            all.push(less);
        }
    };
    without(&|c| c.nearly_full = false);
    for count in [64, 16, 4, 2, 1] {
        without(&|c| drop(c.steps.drain(i..(i + count).min(c.steps.len()))));
    }
    without(&|c| {
        if let Step::End { reading, .. } = &mut c.steps[i] {
            *reading = false;
        }
    });
    if let Step::Gives { what, .. } = &row.steps[i] {
        without(&|c| {
            if let Step::Gives { old, .. } = &mut c.steps[i] {
                *old = false;
            }
        });
        if let What::Save(values) = what {
            for k in (0..values.len()).filter(|_| values.len() > 1) {
                without(&|c| {
                    if let Step::Gives {
                        what: What::Save(values),
                        ..
                    } = &mut c.steps[i]
                    {
                        values.remove(k);
                    }
                });
            }
        }
    }
    all
}

/// The row cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut row: Row, rule: &str, folder: &TestFolder) -> Row {
    let still_breaks = |less: &Row| played(less, folder).broken.is_some_and(|b| b.rule == rule);
    loop {
        let before = row.clone();
        let mut i = 0;
        while i < row.steps.len() {
            match with_less(&row, i).into_iter().find(still_breaks) {
                Some(less) => row = less,
                None => i += 1,
            }
        }
        if row == before {
            return row;
        }
    }
}

/// The broken rule, and the course of this number cut down, with those before it in its row, to what
/// breaks it.
fn report(rule: &str, number: u64, times: usize, folder: &TestFolder) -> String {
    let row = cut_down(invent((number - 1) / COURSES_IN_A_ROW), rule, folder);
    let Played { broken, log, .. } = played(&row, folder);
    let what = broken.map_or("not seen again".into(), |broken| broken.what);
    let files = match (row.on_files, row.nearly_full) {
        (true, _) => "on real files",
        (_, true) => "with room for one more strategy and one more wanted entry",
        _ => "from a first start",
    };
    format!(
        "BROKEN RULE: {rule}\n\
         by {times} courses; the first, course {number}, cut down, {files}:\n  \
         {}\n  => {what}\n",
        log.join("\n  ")
    )
}

/// What courses gave: what was seen, and for each broken rule the first course that breaks it and
/// how many do.
#[derive(Default)]
struct All {
    seen: Seen,
    broken: BTreeMap<String, (u64, usize)>,
}

fn play_all(rows: Range<u64>, folder: &TestFolder) -> All {
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(rows.start);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let row = next.fetch_add(1, Ordering::Relaxed);
                if row >= rows.end {
                    return;
                }
                let played = played(&invent(row), folder);
                let number = row * COURSES_IN_A_ROW + played.starts.max(1) as u64;
                let Played { broken, seen, .. } = played;
                let mut all = all.lock().expect("no thread stops within the lock");
                for (what, times) in seen.times {
                    *all.seen.times.entry(what).or_default() += times;
                }
                all.seen.lived.extend(seen.lived);
                if let Some(broken) = broken {
                    let (first, times) = all.broken.entry(broken.rule).or_insert((number, 0));
                    *first = number.min(*first);
                    *times += 1;
                }
            });
        }
    });
    all.into_inner().expect("no thread stops within the lock")
}

// The operator changes settings while the program saves others, the station works or a file is held.
// Whatever comes together, he must find what he entered last, also after the next start, and hear of
// each change that was not taken: else he works with a setting he had replaced.
// Proves: TC-022-025
#[test]
fn whatever_is_changed_meanwhile_the_settings_keep_what_was_entered_last() {
    let folder = TestFolder::new();
    let on_files = ROWS..ROWS + ROWS_ON_FILES;
    let runs: [(&str, _, Vec<&str>); 2] = [
        ("on the FakeStorage", 0..ROWS, shown::all()),
        ("on real files", on_files, shown::ON_FILES.to_vec()),
    ];
    for (place, rows, must_be_shown) in runs {
        let is_on_files = rows.start >= ROWS;
        let All { seen, broken } = play_all(rows, &folder);
        println!("{place}: {:#?}", seen.times);
        let reports = broken.iter();
        let reports = reports.map(|(rule, (first, times))| report(rule, *first, *times, &folder));
        let reports: Vec<String> = reports.collect();
        assert!(
            reports.is_empty(),
            "whatever happens, the settings must keep what was entered last ({place})\n\n{}",
            reports.join("\n")
        );
        let is_missing = |what: &&str| !seen.times.contains_key(what);
        let missing: Vec<&str> = must_be_shown.into_iter().filter(is_missing).collect();
        assert!(
            missing.is_empty(),
            "inconclusive: the courses {place} never show: {missing:#?}"
        );
        if is_on_files {
            let (in_use, others) = kinds_of_the_operator();
            let kinds = in_use.iter().chain(others);
            let kinds = kinds.map(|kind| name_of(&kind.fit[0]));
            let kinds = kinds.chain(["cat_place"]).chain(COLLECTION_CHANGES);
            let missing: Vec<&str> = kinds.filter(|k| !seen.lived.contains(k)).collect();
            assert!(
                missing.is_empty(),
                "inconclusive: never written to a real file and read at the next start: \
                 {missing:#?}"
            );
        }
    }
}

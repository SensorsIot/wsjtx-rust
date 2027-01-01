//! WsjtRustSettings: the definitions of the values of ShackSettings.

use crate::neighbours::Activity;

/// The letter of a station, A to F: the key of its StationRecord and the station a request
/// over its own connection comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLetter {
    A,
    B,
    C,
    D,
    E,
    F,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Continent {
    Af,
    An,
    As,
    Eu,
    Na,
    Oc,
    Sa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    Ft8,
    Ft4,
}

impl OperatingMode {
    /// Every OperatingMode.
    pub const ALL: [Self; 2] = [Self::Ft8, Self::Ft4];

    /// What belongs to it.
    pub const fn properties(self) -> &'static OperatingModeProperties {
        match self {
            Self::Ft8 => &ft8_properties::ENTRY,
            Self::Ft4 => &ft4_properties::ENTRY,
        }
    }

    /// The OperatingMode of a one-word name in capitals (OperatingModeProperties::name).
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.properties().name() == name)
    }
}

/// WsjtRustSettings::OperatingModeProperties: what belongs to an OperatingMode and can differ
/// between them. A part that takes it in place of the OperatingMode works in every one alike.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OperatingModeProperties {
    pub period_ms: i64,
    /// From the start of the period to the start of a signal with a dt of zero.
    pub nominal_start_ms: i64,
    /// The width a signal has on the air, as the waterfall shows it.
    pub bandwidth_hz: f64,
    /// The width kept free for a signal from its offset up when a Tx offset is judged or chosen.
    pub signal_width_hz: i64,
    pub lowest_slot_offset_hz: i64,
    pub highest_slot_offset_hz: i64,
    /// The ADIF field MODE of the record of a QSO.
    pub mode_field: &'static str,
    /// The ADIF field SUBMODE of the record of a QSO; None for a mode without one.
    pub submode_field: Option<&'static str>,
    /// Whether a station can be a Hound.
    pub has_hound: bool,
    /// Whether in the RTTY Roundup the thanks for a QSO go out together with the next message.
    pub thanks_with_next_message: bool,
}

impl OperatingModeProperties {
    /// Its name in one word, as an ADIF record is read ('CL-010-04') and other programs name it:
    /// the submode where there is one, else the mode.
    pub const fn name(&self) -> &'static str {
        match self.submode_field {
            Some(submode) => submode,
            None => self.mode_field,
        }
    }
}

/// WsjtRustSettings::FT8Properties.
mod ft8_properties {
    const PERIOD_MS: i64 = 15_000;
    const NOMINAL_START_MS: i64 = 500;
    const BANDWIDTH_HZ: f64 = 50.0;
    const SIGNAL_WIDTH_HZ: i64 = 50;
    const LOWEST_SLOT_OFFSET_HZ: i64 = 300;
    const HIGHEST_SLOT_OFFSET_HZ: i64 = 2650;
    const MODE_FIELD: &str = "FT8";
    const HAS_HOUND: bool = true;
    const THANKS_WITH_NEXT_MESSAGE: bool = false;

    pub const ENTRY: super::OperatingModeProperties = super::OperatingModeProperties {
        period_ms: PERIOD_MS,
        nominal_start_ms: NOMINAL_START_MS,
        bandwidth_hz: BANDWIDTH_HZ,
        signal_width_hz: SIGNAL_WIDTH_HZ,
        lowest_slot_offset_hz: LOWEST_SLOT_OFFSET_HZ,
        highest_slot_offset_hz: HIGHEST_SLOT_OFFSET_HZ,
        mode_field: MODE_FIELD,
        submode_field: None,
        has_hound: HAS_HOUND,
        thanks_with_next_message: THANKS_WITH_NEXT_MESSAGE,
    };
}

/// WsjtRustSettings::FT4Properties.
mod ft4_properties {
    const PERIOD_MS: i64 = 7500;
    const NOMINAL_START_MS: i64 = 500;
    const BANDWIDTH_HZ: f64 = 83.333333;
    const SIGNAL_WIDTH_HZ: i64 = 90;
    const LOWEST_SLOT_OFFSET_HZ: i64 = 300;
    const HIGHEST_SLOT_OFFSET_HZ: i64 = 2610;
    const MODE_FIELD: &str = "MFSK";
    const SUBMODE_FIELD: &str = "FT4";
    const HAS_HOUND: bool = false;
    const THANKS_WITH_NEXT_MESSAGE: bool = true;

    pub const ENTRY: super::OperatingModeProperties = super::OperatingModeProperties {
        period_ms: PERIOD_MS,
        nominal_start_ms: NOMINAL_START_MS,
        bandwidth_hz: BANDWIDTH_HZ,
        signal_width_hz: SIGNAL_WIDTH_HZ,
        lowest_slot_offset_hz: LOWEST_SLOT_OFFSET_HZ,
        highest_slot_offset_hz: HIGHEST_SLOT_OFFSET_HZ,
        mode_field: MODE_FIELD,
        submode_field: Some(SUBMODE_FIELD),
        has_hound: HAS_HOUND,
        thanks_with_next_message: THANKS_WITH_NEXT_MESSAGE,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecodeDepth {
    Fast,
    Normal,
    Deep,
}

/// When a waiting caller is answered with Auto off ('FR-063').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnswerCallers {
    /// "After a CQ".
    AfterCq,
    /// "Always".
    Always,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedEntry {
    pub pattern: String,
    pub added_utc_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplaySettings {
    pub theme: Theme,
    pub waterfall_rows: WaterfallRows,
    pub zero_db: i64,
    pub gain_db: i64,
    pub speed: f64,
    pub flatten: bool,
    pub spectrum_line: bool,
    pub signal_height_px: Option<i64>,
    pub distance_in_miles: bool,
    pub alert_sound: bool,
    pub alert_notification: bool,
    pub tx_messages_to_rx_frequency: bool,
    pub show_fox_codes: bool,
    pub waterfall_callsigns: bool,
}

/// The values of DisplaySettings at the first start.
impl DisplaySettings {
    pub const THEME: Theme = Theme::Dark;
    pub const WATERFALL_ROWS: WaterfallRows = WaterfallRows::Detailed;
    pub const ZERO_DB: i64 = 0;
    pub const GAIN_DB: i64 = 50;
    pub const SPEED: f64 = 1.0;
    pub const FLATTEN: bool = true;
    pub const SPECTRUM_LINE: bool = false;
    pub const DISTANCE_IN_MILES: bool = false;
    pub const ALERT_SOUND: bool = false;
    pub const ALERT_NOTIFICATION: bool = false;
    pub const TX_MESSAGES_TO_RX_FREQUENCY: bool = true;
    pub const SHOW_FOX_CODES: bool = false;
    pub const WATERFALL_CALLSIGNS: bool = true;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    Day,
    Dark,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterfallRows {
    Detailed,
    Thin,
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RadioChoice {
    pub model: String,
    pub kind: RadioKind,
    pub slices_offered: i64,
}

/// The serial rates a radio through CAT is asked at, from the highest down ('CL-044-15').
pub const SERIAL_RATES: [i64; 8] = [115_200, 57_600, 38_400, 19_200, 9600, 4800, 2400, 1200];

/// WsjtRustSettings::CatPlace: the serial port and the serial rate at which the radio through CAT
/// answered ('CL-044-15').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CatPlace {
    /// container, as RadioPlace defines it.
    pub container: Option<String>,
    /// usbParent, as RadioPlace defines it.
    pub usb_parent: Option<String>,
    /// serialPort: COMn, n from 1 to 256.
    pub serial_port: String,
    /// serialRate: one of SERIAL_RATES.
    pub serial_rate: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioKind {
    Cat,
    FlexRadio,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationRecord {
    pub station_letter: String,
    pub band: Option<String>,
    pub operating_mode: OperatingMode,
    /// selectedStrategyName: any text, also one no strategy of the settings has ('CL-063-03').
    pub selected_strategy_name: String,
    pub special_activity: Activity,
    pub qso_exchange: Option<String>,
    /// rxOffset, in whole Hz.
    pub rx_offset_hz: Option<i64>,
    /// txOffset, in whole Hz.
    pub tx_offset_hz: Option<i64>,
    pub tx_power: Option<String>,
    pub propagation_mode: Option<String>,
    /// Any texts, as the station gives them; ranking owns what an entry is.
    pub ignore_list: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationUIPlace {
    pub station_letter: String,
    pub detached: bool,
    pub window_place: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UDPTarget {
    pub address: String,
    pub port: i64,
    pub enabled: bool,
    pub messages: Vec<UDPMessage>,
    pub multicast_ttl: i64,
    pub multicast_interface: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoTWStationLocation {
    pub callsign: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UDPMessage {
    Heartbeat,
    Status,
    Decode,
    Clear,
    QsoLogged,
    LoggedAdif,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloHeader {
    pub location: Option<String>,
    pub contest_name: Option<String>,
    pub header_callsign: Option<String>,
    pub category_operator: Option<String>,
    pub category_transmitter: Option<String>,
    pub category_power: Option<String>,
    pub category_assisted: Option<String>,
    pub category_band: Option<String>,
    pub claimed_score: Option<String>,
    pub operators: Option<String>,
    pub club: Option<String>,
    pub operator_name: Option<String>,
    pub address1: Option<String>,
    pub address2: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorkingFrequency {
    pub operating_mode: OperatingMode,
    pub band: String,
    /// dialFrequency, in whole Hz.
    pub dial_frequency_hz: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SavedPart {
    ShackSettings,
    OperatingStrategies,
    WantedList,
    MostWantedList,
    ContestFile,
    CountryFile,
    SettingsDirectory,
}

/// WsjtRustSettings::RunDirectory ('CL-005-01').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RunDirectory {
    /// path; absent: the dataDirectory.
    pub path: Option<String>,
    pub missing: bool,
}

/// WsjtRustSettings::SettingsQuestion ('CL-005-24').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsQuestion {
    None,
    Open,
    OtherDirectoryNamed,
}

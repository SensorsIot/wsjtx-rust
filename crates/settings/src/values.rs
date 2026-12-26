//! WsjtRustSettings: the definitions of the values of ShackSettings.

use crate::neighbours::Activity;
use crate::strategy::OperatingStrategy;

/// The letter of a station, A to F: the key of its StationRecord and the station a request
/// over its own connection comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StationLetter {
    /// A.
    A,
    /// B.
    B,
    /// C.
    C,
    /// D.
    D,
    /// E.
    E,
    /// F.
    F,
}

/// WsjtRustSettings::Continent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Continent {
    /// AF.
    Af,
    /// AN.
    An,
    /// AS.
    As,
    /// EU.
    Eu,
    /// NA.
    Na,
    /// OC.
    Oc,
    /// SA.
    Sa,
}

/// WsjtRustSettings::OperatingMode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperatingMode {
    /// ft8.
    Ft8,
    /// ft4.
    Ft4,
}

/// WsjtRustSettings::DecodeDepth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecodeDepth {
    /// fast.
    Fast,
    /// normal.
    Normal,
    /// deep.
    Deep,
}

/// WsjtRustSettings::WantedEntry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WantedEntry {
    /// pattern.
    pub pattern: String,
    /// addedUTCMs.
    pub added_utc_ms: i64,
}

/// WsjtRustSettings::DisplaySettings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplaySettings {
    /// theme.
    pub theme: Theme,
    /// waterfallRows.
    pub waterfall_rows: WaterfallRows,
    /// zeroDb.
    pub zero_db: i64,
    /// gainDb.
    pub gain_db: i64,
    /// speed.
    pub speed: f64,
    /// flatten.
    pub flatten: bool,
    /// spectrumLine.
    pub spectrum_line: bool,
    /// signalHeightPx.
    pub signal_height_px: Option<i64>,
    /// distanceInMiles.
    pub distance_in_miles: bool,
    /// alertSound.
    pub alert_sound: bool,
    /// alertNotification.
    pub alert_notification: bool,
    /// txMessagesToRxFrequency.
    pub tx_messages_to_rx_frequency: bool,
    /// showFoxCodes.
    pub show_fox_codes: bool,
}

/// The values of DisplaySettings at the first start.
impl DisplaySettings {
    /// theme.
    pub const THEME: Theme = Theme::Dark;
    /// waterfallRows.
    pub const WATERFALL_ROWS: WaterfallRows = WaterfallRows::Detailed;
    /// zeroDb.
    pub const ZERO_DB: i64 = 0;
    /// gainDb.
    pub const GAIN_DB: i64 = 50;
    /// speed.
    pub const SPEED: f64 = 1.0;
    /// flatten.
    pub const FLATTEN: bool = true;
    /// spectrumLine.
    pub const SPECTRUM_LINE: bool = false;
    /// distanceInMiles.
    pub const DISTANCE_IN_MILES: bool = false;
    /// alertSound.
    pub const ALERT_SOUND: bool = false;
    /// alertNotification.
    pub const ALERT_NOTIFICATION: bool = false;
    /// txMessagesToRxFrequency.
    pub const TX_MESSAGES_TO_RX_FREQUENCY: bool = true;
    /// showFoxCodes.
    pub const SHOW_FOX_CODES: bool = false;
}

/// WsjtRustSettings::Theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    /// day.
    Day,
    /// dark.
    Dark,
    /// night.
    Night,
}

/// WsjtRustSettings::WaterfallRows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterfallRows {
    /// detailed.
    Detailed,
    /// thin.
    Thin,
    /// off.
    Off,
}

/// WsjtRustSettings::RadioChoice.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RadioChoice {
    /// model.
    pub model: String,
    /// kind.
    pub kind: RadioKind,
    /// slicesOffered.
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

/// WsjtRustSettings::RadioKind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RadioKind {
    /// cat.
    Cat,
    /// flexRadio.
    FlexRadio,
}

/// WsjtRustSettings::StationRecord.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationRecord {
    /// stationLetter.
    pub station_letter: String,
    /// band.
    pub band: Option<String>,
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// selectedStrategy.
    pub selected_strategy: OperatingStrategy,
    /// specialActivity.
    pub special_activity: Activity,
    /// qsoExchange.
    pub qso_exchange: Option<String>,
    /// rxOffset, in whole Hz.
    pub rx_offset_hz: Option<i64>,
    /// txOffset, in whole Hz.
    pub tx_offset_hz: Option<i64>,
    /// txPower.
    pub tx_power: Option<String>,
    /// propagationMode.
    pub propagation_mode: Option<String>,
}

/// WsjtRustSettings::StationUIPlace.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StationUIPlace {
    /// stationLetter.
    pub station_letter: String,
    /// detached.
    pub detached: bool,
    /// windowPlace.
    pub window_place: Option<String>,
}

/// WsjtRustSettings::UDPTarget.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UDPTarget {
    /// address.
    pub address: String,
    /// port.
    pub port: i64,
    /// enabled.
    pub enabled: bool,
    /// messages.
    pub messages: Vec<UDPMessage>,
    /// multicastTtl.
    pub multicast_ttl: i64,
    /// multicastInterface.
    pub multicast_interface: Option<String>,
}

/// WsjtRustSettings::LoTWStationLocation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoTWStationLocation {
    /// callsign.
    pub callsign: String,
    /// name.
    pub name: String,
}

/// WsjtRustSettings::UDPMessage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UDPMessage {
    /// heartbeat.
    Heartbeat,
    /// status.
    Status,
    /// decode.
    Decode,
    /// clear.
    Clear,
    /// qsoLogged.
    QsoLogged,
    /// loggedADIF.
    LoggedAdif,
    /// close.
    Close,
}

/// WsjtRustSettings::CabrilloHeader.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CabrilloHeader {
    /// location.
    pub location: Option<String>,
    /// contestName.
    pub contest_name: Option<String>,
    /// headerCallsign.
    pub header_callsign: Option<String>,
    /// categoryOperator.
    pub category_operator: Option<String>,
    /// categoryTransmitter.
    pub category_transmitter: Option<String>,
    /// categoryPower.
    pub category_power: Option<String>,
    /// categoryAssisted.
    pub category_assisted: Option<String>,
    /// categoryBand.
    pub category_band: Option<String>,
    /// claimedScore.
    pub claimed_score: Option<String>,
    /// operators.
    pub operators: Option<String>,
    /// club.
    pub club: Option<String>,
    /// operatorName.
    pub operator_name: Option<String>,
    /// address1.
    pub address1: Option<String>,
    /// address2.
    pub address2: Option<String>,
}

/// WsjtRustSettings::WorkingFrequency.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorkingFrequency {
    /// operatingMode.
    pub operating_mode: OperatingMode,
    /// band.
    pub band: String,
    /// dialFrequency, in whole Hz.
    pub dial_frequency_hz: i64,
}

/// WsjtRustSettings::SavedPart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SavedPart {
    /// shackSettings.
    ShackSettings,
    /// operatingStrategies.
    OperatingStrategies,
    /// wantedList.
    WantedList,
    /// mostWantedList.
    MostWantedList,
    /// contestFile.
    ContestFile,
    /// countryFile.
    CountryFile,
    /// settingsDirectory.
    SettingsDirectory,
}

/// WsjtRustSettings::RunDirectory ('CL-005-01').
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RunDirectory {
    /// path; absent: the dataDirectory.
    pub path: Option<String>,
    /// missing.
    pub missing: bool,
}

/// WsjtRustSettings::SettingsQuestion ('CL-005-24').
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsQuestion {
    /// none.
    None,
    /// open.
    Open,
    /// otherDirectoryNamed.
    OtherDirectoryNamed,
}

/// WsjtRustSettings::RenamedStrategy.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RenamedStrategy {
    /// savedName.
    pub saved_name: String,
    /// readName.
    pub read_name: String,
}

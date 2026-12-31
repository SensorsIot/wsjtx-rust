//! The values of ShackSettings at the first start that are lists or records, and radioList.

use crate::neighbours::HamlibRig;
use crate::values::{
    DisplaySettings, OperatingMode, RadioChoice, RadioKind, UDPMessage, UDPTarget, WorkingFrequency,
};

/// What WSJT-X's default_frequency_list says of one of its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultFrequencyKind {
    /// Marked preferred.
    Preferred,
    /// Named a DXpedition frequency, which the list does in its comments alone.
    DXpedition,
    Other,
}

/// Every FT8 and FT4 row of WSJT-X's default_frequency_list (models/FrequencyList.cpp), of every
/// region, in its order: the dial frequency in Hz, the OperatingMode, the band and the kind.
const DEFAULT_FREQUENCIES: &[(i64, OperatingMode, &str, DefaultFrequencyKind)] = {
    use DefaultFrequencyKind::{DXpedition, Other, Preferred};
    use OperatingMode::{Ft4, Ft8};
    &[
        (1_840_000, Ft8, "160m", Preferred),
        (3_567_000, Ft8, "80m", DXpedition),
        (3_573_000, Ft8, "80m", Preferred),
        (3_575_000, Ft4, "80m", Preferred),
        (3_568_000, Ft4, "80m", Other),
        (5_357_000, Ft8, "60m", Preferred),
        (5_357_000, Ft4, "60m", Preferred),
        (7_056_000, Ft8, "40m", DXpedition),
        (7_074_000, Ft8, "40m", Preferred),
        (7_047_500, Ft4, "40m", Preferred),
        (10_131_000, Ft8, "30m", DXpedition),
        (10_136_000, Ft8, "30m", Preferred),
        (10_140_000, Ft4, "30m", Preferred),
        (14_074_000, Ft8, "20m", Preferred),
        (14_090_000, Ft8, "20m", DXpedition),
        (14_080_000, Ft4, "20m", Preferred),
        (18_095_000, Ft8, "17m", DXpedition),
        (18_100_000, Ft8, "17m", Preferred),
        (18_104_000, Ft4, "17m", Preferred),
        (21_074_000, Ft8, "15m", Preferred),
        (21_091_000, Ft8, "15m", DXpedition),
        (21_140_000, Ft4, "15m", Preferred),
        (24_911_000, Ft8, "12m", DXpedition),
        (24_915_000, Ft8, "12m", Preferred),
        (24_919_000, Ft4, "12m", Preferred),
        (28_074_000, Ft8, "10m", Preferred),
        (28_091_000, Ft8, "10m", DXpedition),
        (28_180_000, Ft4, "10m", Preferred),
        (50_313_000, Ft8, "6m", Preferred),
        (50_318_000, Ft4, "6m", Preferred),
        (50_323_000, Ft8, "6m", Other),
        (70_154_000, Ft8, "4m", Preferred),
        (144_170_000, Ft4, "2m", Preferred),
        (144_174_000, Ft8, "2m", Preferred),
        (222_174_000, Ft8, "1.25m", Preferred),
        (432_174_000, Ft8, "70cm", Preferred),
        (1_296_174_000, Ft8, "23cm", Preferred),
    ]
};

/// WSJT-X's default working frequencies.
pub(crate) fn working_frequencies() -> Vec<WorkingFrequency> {
    DEFAULT_FREQUENCIES
        .iter()
        .map(|&(hz, mode, band, _)| WorkingFrequency {
            operating_mode: mode,
            band: band.to_owned(),
            dial_frequency_hz: hz,
        })
        .collect()
}

/// The kind of a working frequency in WSJT-X's default list, by its OperatingMode and its dial
/// frequency together; none for one the operator added or altered.
pub fn default_frequency_kind(frequency: &WorkingFrequency) -> Option<DefaultFrequencyKind> {
    DEFAULT_FREQUENCIES
        .iter()
        .find(|(hz, mode, ..)| {
            (*mode, *hz) == (frequency.operating_mode, frequency.dial_frequency_hz)
        })
        .map(|&(.., kind)| kind)
}

/// udpTargets at the first start: 127.0.0.1 at port 2237, enabled, every UDPMessage,
/// multicastTtl 1, no multicastInterface.
pub(crate) fn udp_targets() -> Vec<UDPTarget> {
    use UDPMessage::*;
    vec![UDPTarget {
        address: "127.0.0.1".to_owned(),
        port: 2237,
        enabled: true,
        messages: vec![
            Heartbeat, Status, Decode, Clear, QsoLogged, LoggedAdif, Close,
        ],
        multicast_ttl: 1,
        multicast_interface: None,
    }]
}

/// displaySettings at the first start.
pub(crate) fn display_settings() -> DisplaySettings {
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
        waterfall_callsigns: DisplaySettings::WATERFALL_CALLSIGNS,
    }
}

/// The FlexRadio models with the slices each offers.
const FLEX_MODELS: &[(&str, i64)] = &[
    ("FLEX-6300", 2),
    ("FLEX-6500", 4),
    ("FLEX-6700", 8),
    ("FLEX-6400", 2),
    ("FLEX-6400M", 2),
    ("FLEX-6600", 4),
    ("FLEX-6600M", 4),
    ("FLEX-8400", 2),
    ("FLEX-8400M", 2),
    ("FLEX-8600", 4),
    ("FLEX-8600M", 4),
    ("AU-510", 2),
    ("AU-510M", 2),
    ("AU-520", 4),
    ("AU-520M", 4),
];

/// radioList made from hamlibRigs and the FlexRadio models, sorted by model.
pub(crate) fn radio_list(rigs: &[HamlibRig]) -> Vec<RadioChoice> {
    let mut list: Vec<RadioChoice> = FLEX_MODELS
        .iter()
        .map(|&(model, slices)| RadioChoice {
            model: model.to_owned(),
            kind: RadioKind::FlexRadio,
            slices_offered: slices,
        })
        .collect();
    // WSJT-X registers network and USB rigs and a dummy entry as well as serial rigs
    // (HamlibTransceiver.cpp, register_callback). The shack can reach a CAT rig only on
    // a serial port, so offering the other entries would let the operator save an unusable rig.
    for rig in rigs.iter().filter(|r| r.on_serial_port) {
        let model = format!("{} {}", rig.manufacturer.trim(), rig.model_name.trim());
        if list.iter().all(|r| r.model != model) {
            list.push(RadioChoice {
                model,
                kind: RadioKind::Cat,
                slices_offered: 1,
            });
        }
    }
    list.sort_by(|a, b| a.model.cmp(&b.model));
    list
}

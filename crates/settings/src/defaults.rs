//! The values of ShackSettings at the first start that are lists or records, and radioList.

use crate::neighbours::HamlibRig;
use crate::values::{
    DisplaySettings, OperatingMode, RadioChoice, RadioKind, UDPMessage, UDPTarget, WorkingFrequency,
};

/// WSJT-X's default working frequencies: every FT8 and FT4 row of default_frequency_list, of
/// every region, in its order.
pub(crate) fn working_frequencies() -> Vec<WorkingFrequency> {
    use OperatingMode::{Ft4, Ft8};
    const ROWS: &[(i64, OperatingMode, &str)] = &[
        (1_840_000, Ft8, "160m"),
        (3_567_000, Ft8, "80m"),
        (3_573_000, Ft8, "80m"),
        (3_575_000, Ft4, "80m"),
        (3_568_000, Ft4, "80m"),
        (5_357_000, Ft8, "60m"),
        (5_357_000, Ft4, "60m"),
        (7_056_000, Ft8, "40m"),
        (7_074_000, Ft8, "40m"),
        (7_047_500, Ft4, "40m"),
        (10_131_000, Ft8, "30m"),
        (10_136_000, Ft8, "30m"),
        (10_140_000, Ft4, "30m"),
        (14_074_000, Ft8, "20m"),
        (14_090_000, Ft8, "20m"),
        (14_080_000, Ft4, "20m"),
        (18_095_000, Ft8, "17m"),
        (18_100_000, Ft8, "17m"),
        (18_104_000, Ft4, "17m"),
        (21_074_000, Ft8, "15m"),
        (21_091_000, Ft8, "15m"),
        (21_140_000, Ft4, "15m"),
        (24_911_000, Ft8, "12m"),
        (24_915_000, Ft8, "12m"),
        (24_919_000, Ft4, "12m"),
        (28_074_000, Ft8, "10m"),
        (28_091_000, Ft8, "10m"),
        (28_180_000, Ft4, "10m"),
        (50_313_000, Ft8, "6m"),
        (50_318_000, Ft4, "6m"),
        (50_323_000, Ft8, "6m"),
        (70_154_000, Ft8, "4m"),
        (144_170_000, Ft4, "2m"),
        (144_174_000, Ft8, "2m"),
        (222_174_000, Ft8, "1.25m"),
        (432_174_000, Ft8, "70cm"),
        (1_296_174_000, Ft8, "23cm"),
    ];
    ROWS.iter()
        .map(|&(hz, mode, band)| WorkingFrequency {
            operating_mode: mode,
            band: band.to_owned(),
            dial_frequency_hz: hz,
        })
        .collect()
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

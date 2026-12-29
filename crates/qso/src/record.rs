//! The record of a completed QSO ('CL-085-02').

use wsjt_rust_bandpicture::{QSOExchange, QSOExchangeKind};
use wsjt_rust_settings::{Activity, Contest, OperatingMode};
use wsjt_rust_shacklog::CompletedQSO;

use crate::messages::{exchanges_grids, report_text};
use crate::utc;

/// What the record of a QSO is made of.
#[derive(Debug, Clone)]
pub struct Completion {
    /// 128 random bits.
    pub random: [u64; 2],
    pub other_callsign: String,
    pub other_grid: Option<String>,
    pub operating_mode: OperatingMode,
    pub activity: Activity,
    pub contest: Option<Contest>,
    pub exchange_sent: Option<QSOExchange>,
    pub exchange_rcvd: Option<QSOExchange>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub dial_hz: Option<f64>,
    pub tx_offset_hz: f64,
    pub station_callsign: String,
    pub my_gridsquare: String,
    pub operator: Option<String>,
    pub comment: Option<String>,
    pub tx_power: Option<String>,
    pub propagation_mode: Option<String>,
}

/// The fields one QSO exchange gives.
#[derive(Debug, Default)]
struct ExchangeFields {
    rst: Option<String>,
    serial: Option<String>,
    string: Option<String>,
    class: Option<String>,
    section: Option<String>,
    state: Option<String>,
}

/// Whether the shack log's record allows a callsign ('CL-010-04').
pub fn allows_callsign(callsign: &str) -> bool {
    (3..=13).contains(&callsign.len())
        && callsign
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'/')
        && callsign.bytes().any(|c| c.is_ascii_digit())
}

/// The record.
pub fn completed_qso(completion: Completion) -> CompletedQSO {
    let activity = completion.activity;
    let sent = exchange_fields(activity, completion.exchange_sent.as_ref());
    let rcvd = exchange_fields(activity, completion.exchange_rcvd.as_ref());
    let end_ms = completion.end_ms.max(completion.start_ms);
    let (mode, submode) = match completion.operating_mode {
        OperatingMode::Ft8 => ("FT8", None),
        OperatingMode::Ft4 => ("MFSK", Some("FT4".to_string())),
    };
    // WSJT-X writes CONTEST_ID for Field Day. Ranking and the shack log also need
    // to identify every selected contest, including ones with only a local id.
    let contest_id = match completion.contest {
        Some(contest) => Some(contest.adif_contest_id.unwrap_or(contest.id)),
        None if activity == Activity::FieldDay => Some("ARRL-FIELD-DAY".to_string()),
        None => None,
    };
    CompletedQSO {
        app_wsjtrust_contact_id: uuid(completion.random),
        call: completion.other_callsign,
        gridsquare: completion.other_grid,
        mode: mode.to_string(),
        submode,
        rst_sent: sent.rst,
        rst_rcvd: rcvd.rst,
        qso_date: utc::date(completion.start_ms),
        time_on: utc::time(completion.start_ms),
        qso_date_off: utc::date(end_ms),
        time_off: utc::time(end_ms),
        band: completion.dial_hz.and_then(band),
        freq: completion
            .dial_hz
            .map(|dial_hz| format!("{:.6}", (dial_hz + completion.tx_offset_hz) / 1e6)),
        station_callsign: completion.station_callsign,
        my_gridsquare: Some(completion.my_gridsquare),
        tx_pwr: completion.tx_power,
        comment: completion.comment,
        operator: completion.operator,
        prop_mode: completion.propagation_mode,
        stx: sent.serial,
        stx_string: sent.string,
        srx: rcvd.serial,
        srx_string: rcvd.string,
        contest_id,
        class: rcvd.class,
        arrl_sect: rcvd.section,
        state: rcvd.state,
    }
}

fn exchange_fields(activity: Activity, exchange: Option<&QSOExchange>) -> ExchangeFields {
    let Some(exchange) = exchange else {
        return ExchangeFields::default();
    };
    let words = match (&exchange.text_value, exchange.numeric_value) {
        (Some(text), _) => text.clone(),
        (None, Some(number)) => report_text(number),
        (None, None) => return ExchangeFields::default(),
    };
    let mut fields = ExchangeFields::default();
    let (first, rest) = words.split_once(' ').unwrap_or((&words, ""));
    if exchange.exchange_kind == QSOExchangeKind::Report {
        fields.rst = (!exchanges_grids(activity)).then(|| words.clone());
    } else {
        match activity {
            Activity::FieldDay => {
                fields.class = Some(first.to_string());
                fields.section = Some(rest.to_string());
            }
            Activity::Rtty => {
                fields.rst = Some(first.to_string());
                match exchange.exchange_kind {
                    QSOExchangeKind::Serial => fields.serial = Some(rest.to_string()),
                    _ => fields.state = Some(rest.to_string()),
                }
            }
            Activity::EuVhf => {
                let (rs, serial) = first.split_at(first.len().min(2));
                fields.rst = Some(rs.to_string());
                fields.serial = Some(serial.to_string());
            }
            Activity::None
            | Activity::Hound
            | Activity::NaVhf
            | Activity::WwDigi
            | Activity::ArrlDigi => {}
        }
    }
    if !matches!(activity, Activity::None | Activity::Hound) {
        // WSJT-X AdifQso can omit the strings when a serial or state has its own field.
        // Keep both forms so external logs also get the full contest exchanges.
        fields.string = Some(words);
    }
    fields
}

/// A UUID of version 4 in lower case.
fn uuid([high, low]: [u64; 2]) -> String {
    let high = high & !0xF000 | 0x4000;
    let low = low & !(0b11 << 62) | 0b10 << 62;
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        high >> 32,
        high >> 16 & 0xFFFF,
        high & 0xFFFF,
        low >> 48,
        low & 0xFFFF_FFFF_FFFF
    )
}

/// The band of ADIF's enumeration Band that holds a dial frequency.
pub fn band(dial_hz: f64) -> Option<String> {
    BANDS
        .iter()
        .find(|(_, low_hz, high_hz)| (*low_hz..=*high_hz).contains(&dial_hz))
        .map(|(name, _, _)| (*name).to_string())
}

/// ADIF's enumeration Band, with the edges in Hz.
const BANDS: [(&str, f64, f64); 33] = [
    ("2190m", 135_700.0, 137_800.0),
    ("630m", 472_000.0, 479_000.0),
    ("560m", 501_000.0, 504_000.0),
    ("160m", 1_800_000.0, 2_000_000.0),
    ("80m", 3_500_000.0, 4_000_000.0),
    ("60m", 5_060_000.0, 5_450_000.0),
    ("40m", 7_000_000.0, 7_300_000.0),
    ("30m", 10_100_000.0, 10_150_000.0),
    ("20m", 14_000_000.0, 14_350_000.0),
    ("17m", 18_068_000.0, 18_168_000.0),
    ("15m", 21_000_000.0, 21_450_000.0),
    ("12m", 24_890_000.0, 24_990_000.0),
    ("10m", 28_000_000.0, 29_700_000.0),
    ("8m", 40_000_000.0, 45_000_000.0),
    ("6m", 50_000_000.0, 54_000_000.0),
    ("5m", 54_000_001.0, 69_900_000.0),
    ("4m", 70_000_000.0, 71_000_000.0),
    ("2m", 144_000_000.0, 148_000_000.0),
    ("1.25m", 222_000_000.0, 225_000_000.0),
    ("70cm", 420_000_000.0, 450_000_000.0),
    ("33cm", 902_000_000.0, 928_000_000.0),
    ("23cm", 1_240_000_000.0, 1_300_000_000.0),
    ("13cm", 2_300_000_000.0, 2_450_000_000.0),
    ("9cm", 3_300_000_000.0, 3_500_000_000.0),
    ("6cm", 5_650_000_000.0, 5_925_000_000.0),
    ("3cm", 10_000_000_000.0, 10_500_000_000.0),
    ("1.25cm", 24_000_000_000.0, 24_250_000_000.0),
    ("6mm", 47_000_000_000.0, 47_200_000_000.0),
    ("4mm", 75_500_000_000.0, 81_000_000_000.0),
    ("2.5mm", 119_980_000_000.0, 123_000_000_000.0),
    ("2mm", 134_000_000_000.0, 149_000_000_000.0),
    ("1mm", 241_000_000_000.0, 250_000_000_000.0),
    ("submm", 300_000_000_000.0, 7_500_000_000_000.0),
];

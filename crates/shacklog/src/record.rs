//! A ShackLogRecord as ADIF fields: the form the shack log writes and keeps ('CL-010-23'), its
//! ADIF mode and effective band ('CL-010-04'), and the frequencies of its bands.
//!
//! The text is UTF-8, though ADIF 3.1.8 allows only ASCII in an ADI file: a name or a comment
//! that a log import brings keeps its letters.

use wsjt_rust_ranking::shack_log::ShackLogRecord;

/// The ADIF version an export names.
pub(crate) const ADIF_VERSION: &str = "3.1.8";
/// The programid an export and Logged ADIF name, where WSJT-X names WSJT-X. By it a log import
/// knows the shack log's own export, whose lengths count characters.
pub(crate) const PROGRAM_ID: &str = "WSJTRUST";

/// The fields of ShackLogRecord. Up to freq_rx their order is that of AdifQso::to_adif of WSJT-X
/// (logbook/AdifQso.cpp), then its contest fields, then those WSJT-X does not write.
pub(crate) const FIELD_NAMES: [&str; 40] = [
    "call",
    "gridsquare",
    "mode",
    "submode",
    "rst_sent",
    "rst_rcvd",
    "qso_date",
    "time_on",
    "qso_date_off",
    "time_off",
    "band",
    "freq",
    "station_callsign",
    "my_gridsquare",
    "tx_pwr",
    "comment",
    "name",
    "operator",
    "prop_mode",
    "sat_name",
    "sat_mode",
    "freq_rx",
    "stx",
    "stx_string",
    "srx",
    "contest_id",
    "srx_string",
    "class",
    "arrl_sect",
    "state",
    "lotw_qsl_sent",
    "lotw_qslsdate",
    "lotw_qsl_rcvd",
    "lotw_qslrdate",
    "qsl_rcvd",
    "qslrdate",
    "qsl_rcvd_via",
    "eqsl_qsl_rcvd",
    "eqsl_qslrdate",
    "app_wsjtrust_contact_id",
];

/// The fields written also without a value, of length 0, as AdifQso::to_adif of WSJT-X does.
const ALWAYS_WRITTEN: [&str; 12] = [
    "call",
    "gridsquare",
    "mode",
    "rst_sent",
    "rst_rcvd",
    "qso_date",
    "time_on",
    "qso_date_off",
    "time_off",
    "band",
    "freq",
    "station_callsign",
];

/// The value of each field of `record`, in the order of FIELD_NAMES.
pub(crate) fn values(record: &ShackLogRecord) -> [Option<&str>; 40] {
    let r = record;
    fn o(v: &Option<String>) -> Option<&str> {
        v.as_deref()
    }
    [
        Some(r.call.as_str()),
        o(&r.gridsquare),
        Some(r.mode.as_str()),
        o(&r.submode),
        o(&r.rst_sent),
        o(&r.rst_rcvd),
        Some(r.qso_date.as_str()),
        Some(r.time_on.as_str()),
        o(&r.qso_date_off),
        o(&r.time_off),
        o(&r.band),
        o(&r.freq),
        o(&r.station_callsign),
        o(&r.my_gridsquare),
        o(&r.tx_pwr),
        o(&r.comment),
        o(&r.name),
        o(&r.operator),
        o(&r.prop_mode),
        o(&r.sat_name),
        o(&r.sat_mode),
        o(&r.freq_rx),
        o(&r.stx),
        o(&r.stx_string),
        o(&r.srx),
        o(&r.contest_id),
        o(&r.srx_string),
        o(&r.class),
        o(&r.arrl_sect),
        o(&r.state),
        Some(r.lotw_qsl_sent.as_str()),
        o(&r.lotw_qslsdate),
        o(&r.lotw_qsl_rcvd),
        o(&r.lotw_qslrdate),
        o(&r.qsl_rcvd),
        o(&r.qslrdate),
        o(&r.qsl_rcvd_via),
        o(&r.eqsl_qsl_rcvd),
        o(&r.eqsl_qslrdate),
        Some(r.app_wsjtrust_contact_id.as_str()),
    ]
}

/// The record whose fields `value` gives by name; absent where call, mode, 'qso_date',
/// 'time_on', 'lotw_qsl_sent' or 'app_wsjtrust_contact_id' has no value.
pub(crate) fn from_values(value: impl Fn(&str) -> Option<String>) -> Option<ShackLogRecord> {
    Some(ShackLogRecord {
        call: value("call")?,
        gridsquare: value("gridsquare"),
        mode: value("mode")?,
        submode: value("submode"),
        rst_sent: value("rst_sent"),
        rst_rcvd: value("rst_rcvd"),
        qso_date: value("qso_date")?,
        time_on: value("time_on")?,
        qso_date_off: value("qso_date_off"),
        time_off: value("time_off"),
        band: value("band"),
        freq: value("freq"),
        station_callsign: value("station_callsign"),
        my_gridsquare: value("my_gridsquare"),
        tx_pwr: value("tx_pwr"),
        comment: value("comment"),
        name: value("name"),
        operator: value("operator"),
        prop_mode: value("prop_mode"),
        sat_name: value("sat_name"),
        sat_mode: value("sat_mode"),
        freq_rx: value("freq_rx"),
        stx: value("stx"),
        stx_string: value("stx_string"),
        srx: value("srx"),
        contest_id: value("contest_id"),
        srx_string: value("srx_string"),
        class: value("class"),
        arrl_sect: value("arrl_sect"),
        state: value("state"),
        lotw_qsl_sent: value("lotw_qsl_sent")?,
        lotw_qslsdate: value("lotw_qslsdate"),
        lotw_qsl_rcvd: value("lotw_qsl_rcvd"),
        lotw_qslrdate: value("lotw_qslrdate"),
        qsl_rcvd: value("qsl_rcvd"),
        qslrdate: value("qslrdate"),
        qsl_rcvd_via: value("qsl_rcvd_via"),
        eqsl_qsl_rcvd: value("eqsl_qsl_rcvd"),
        eqsl_qslrdate: value("eqsl_qslrdate"),
        app_wsjtrust_contact_id: value("app_wsjtrust_contact_id")?,
    })
}

/// One ADIF field: "<", its name, ":", the length of its value in characters, ">" and the value.
pub(crate) fn field(name: &str, value: &str) -> String {
    format!("<{name}:{}>{value}", value.chars().count())
}

/// The fields of `record` as the shack log writes them, one blank between two, without those
/// named in `left_out`.
pub(crate) fn fields_text(record: &ShackLogRecord, left_out: &[&str]) -> String {
    FIELD_NAMES
        .iter()
        .zip(values(record))
        .filter(|(name, _)| !left_out.contains(name))
        .filter_map(|(name, value)| match value {
            Some(value) if !value.is_empty() => Some(field(name, value)),
            _ if ALWAYS_WRITTEN.contains(name) => Some(field(name, "")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The line of a record in the shack log's form: its fields, a blank, "<eor>" and a line feed.
pub(crate) fn record_line(record: &ShackLogRecord) -> String {
    format!("{} <eor>\n", fields_text(record, &[]))
}

/// The text of an ADIF file of `records` as an export writes it ('CL-010-23'), created at
/// `created` (YYYYMMDD HHMMSS) by the program of `version`.
pub(crate) fn export_text<'a>(
    records: impl IntoIterator<Item = &'a ShackLogRecord>,
    created: &str,
    version: &str,
) -> String {
    let mut text = export_header(created, version);
    for record in records {
        text.push_str(&record_line(record));
    }
    text
}

/// The header of an export, up to its "<eoh>".
fn export_header(created: &str, version: &str) -> String {
    let mut text = String::from("ADIF Export\n");
    for (name, value) in [
        ("adif_ver", ADIF_VERSION),
        ("created_timestamp", created),
        ("programid", PROGRAM_ID),
        ("programversion", version),
    ] {
        text.push_str(&field(name, value));
        text.push('\n');
    }
    text.push_str("<eoh>\n");
    text
}

/// The fields TQSL is given of a record (WsjtRustShackLog::LoTWUploadFile).
const UPLOAD_FIELDS: [&str; 12] = [
    "call",
    "mode",
    "submode",
    "qso_date",
    "time_on",
    "band",
    "freq",
    "station_callsign",
    "my_gridsquare",
    "prop_mode",
    "sat_name",
    "freq_rx",
];

/// The text of the ADIF file of `records` for TQSL (WsjtRustShackLog::LoTWUploadFile), created as an
/// export is.
pub(crate) fn upload_text<'a>(
    records: impl IntoIterator<Item = &'a ShackLogRecord>,
    created: &str,
    version: &str,
) -> String {
    let mut text = export_header(created, version);
    for record in records {
        for (name, value) in FIELD_NAMES.iter().zip(values(record)) {
            let value = value.unwrap_or_default();
            if !value.is_empty() && UPLOAD_FIELDS.contains(name) {
                // TQSL counts bytes, where the shack log's own files count characters.
                text.push_str(&format!("<{name}:{}>{value} ", value.len()));
            }
        }
        text.push_str("<eor>\n");
    }
    text
}

/// The ADIF mode of a record: its submode in capitals when its mode is MFSK and it has a
/// submode, else its mode in capitals ('CL-010-04').
pub(crate) fn adif_mode(mode: &str, submode: Option<&str>) -> String {
    match submode {
        Some(submode) if mode.eq_ignore_ascii_case("MFSK") && !submode.is_empty() => {
            submode.to_ascii_uppercase()
        }
        _ => mode.to_ascii_uppercase(),
    }
}

/// The effective band of a record: its band in lower case, else the band that holds freq, else
/// unknown ('CL-010-04').
pub(crate) fn effective_band(band: Option<&str>, freq: Option<&str>) -> Option<String> {
    match band {
        Some(band) if !band.is_empty() => Some(band.to_ascii_lowercase()),
        _ => band_of_hz(freq_hz(freq?)?).map(str::to_owned),
    }
}

/// The frequency in Hz of a value in MHz, the digits after the sixth decimal left out; absent
/// where it is not a decimal.
pub(crate) fn freq_hz(mhz: &str) -> Option<u64> {
    let (whole, fraction) = mhz.split_once('.').unwrap_or((mhz, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if (whole.is_empty() && fraction.is_empty()) || !all_digits(whole) || !all_digits(fraction) {
        return None;
    }
    let whole: u64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let micro: String = fraction.chars().chain("000000".chars()).take(6).collect();
    let micro: u64 = micro.parse().ok()?;
    whole.checked_mul(1_000_000)?.checked_add(micro)
}

/// Whether `text` is a positive decimal.
pub(crate) fn is_positive_decimal(text: &str) -> bool {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    !(whole.is_empty() && fraction.is_empty())
        && all_digits(whole)
        && all_digits(fraction)
        && text.bytes().any(|b| (b'1'..=b'9').contains(&b))
}

/// The bands of the ADIF enumeration Band, with their lowest and highest frequency in Hz.
const BANDS: [(&str, u64, u64); 33] = [
    ("2190m", 135_700, 137_800),
    ("630m", 472_000, 479_000),
    ("560m", 501_000, 504_000),
    ("160m", 1_800_000, 2_000_000),
    ("80m", 3_500_000, 4_000_000),
    ("60m", 5_060_000, 5_450_000),
    ("40m", 7_000_000, 7_300_000),
    ("30m", 10_100_000, 10_150_000),
    ("20m", 14_000_000, 14_350_000),
    ("17m", 18_068_000, 18_168_000),
    ("15m", 21_000_000, 21_450_000),
    ("12m", 24_890_000, 24_990_000),
    ("10m", 28_000_000, 29_700_000),
    ("8m", 40_000_000, 45_000_000),
    ("6m", 50_000_000, 54_000_000),
    ("5m", 54_000_001, 69_900_000),
    ("4m", 70_000_000, 71_000_000),
    ("2m", 144_000_000, 148_000_000),
    ("1.25m", 222_000_000, 225_000_000),
    ("70cm", 420_000_000, 450_000_000),
    ("33cm", 902_000_000, 928_000_000),
    ("23cm", 1_240_000_000, 1_300_000_000),
    ("13cm", 2_300_000_000, 2_450_000_000),
    ("9cm", 3_300_000_000, 3_500_000_000),
    ("6cm", 5_650_000_000, 5_925_000_000),
    ("3cm", 10_000_000_000, 10_500_000_000),
    ("1.25cm", 24_000_000_000, 24_250_000_000),
    ("6mm", 47_000_000_000, 47_200_000_000),
    ("4mm", 75_500_000_000, 81_000_000_000),
    ("2.5mm", 119_980_000_000, 123_000_000_000),
    ("2mm", 134_000_000_000, 149_000_000_000),
    ("1mm", 241_000_000_000, 250_000_000_000),
    ("submm", 300_000_000_000, 7_500_000_000_000),
];

/// The band of the ADIF enumeration that holds `hz`.
fn band_of_hz(hz: u64) -> Option<&'static str> {
    BANDS
        .iter()
        .find(|(_, low, high)| (*low..=*high).contains(&hz))
        .map(|(name, _, _)| *name)
}

/// Whether `band` is of the ADIF enumeration Band, in either case.
pub(crate) fn is_band(band: &str) -> bool {
    BANDS
        .iter()
        .any(|(name, _, _)| name.eq_ignore_ascii_case(band))
}

/// The Cabrillo name of each band from 6m up, as cabrillo_frequency_string of WSJT-X
/// (models/CabrilloLog.cpp) gives it. They are copied also where a name is not the band's own
/// frequency, as for 2.5mm and 2mm.
const CABRILLO_BANDS: [(&str, &str); 17] = [
    ("6m", "50"),
    ("4m", "70"),
    ("2m", "144"),
    ("1.25m", "222"),
    ("70cm", "432"),
    ("33cm", "902"),
    ("23cm", "1.2G"),
    ("13cm", "2.3G"),
    ("9cm", "3.4G"),
    ("6cm", "5.7G"),
    ("3cm", "10G"),
    ("1.25cm", "24G"),
    ("6mm", "47G"),
    ("4mm", "75G"),
    ("2.5mm", "134G"),
    ("2mm", "241G"),
    ("1mm", "LIGHT"),
];

/// The Cabrillo frequency of a record: its band's Cabrillo name from 6m up, else freq in whole
/// kHz, cut off, else empty.
pub(crate) fn cabrillo_frequency(record: &ShackLogRecord) -> String {
    let band = effective_band(record.band.as_deref(), record.freq.as_deref());
    if let Some((_, name)) = band
        .as_deref()
        .and_then(|band| CABRILLO_BANDS.iter().find(|(b, _)| *b == band))
    {
        return (*name).to_owned();
    }
    record
        .freq
        .as_deref()
        .and_then(freq_hz)
        .map(|hz| (hz / 1000).to_string())
        .unwrap_or_default()
}

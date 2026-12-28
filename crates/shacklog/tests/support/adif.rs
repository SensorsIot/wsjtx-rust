//! The fixtures of the records and of the texts made of them, each written here from its source, not
//! from the code of the shack log:
//! - a record line: ADIF 3.1.8, the ADI file format, with the fields in the order of WSJT-X
//!   (logbook/AdifQso.cpp, to_adif), but that a length counts characters, since the shack log keeps
//!   letters beyond ASCII ('CL-010-23');
//! - a file for TQSL: ADIF 3.1.8, with the fields LoTW takes of a QSO and each length in bytes, as
//!   TQSL reads it (WsjtRustShackLog::LoTWUploadFile);
//! - Logged ADIF: WSJT-X, Network/MessageClient.cpp, logged_ADIF;
//! - the Cabrillo file: Cabrillo 3.0 as WSJT-X writes it, widgets/ExportCabrillo.cpp and
//!   models/CabrilloLog.cpp.

use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::CompletedQSO;

/// The start of the first QSO of a test, in ms of UTC: noon of a December day.
pub const T0: i64 = 1_797_249_600_000;
pub const SHACK_CALL: &str = "HB9BLA";
pub const SHACK_GRID: &str = "JN47";
pub const MINUTE_MS: i64 = 60_000;
pub const DAY_MS: i64 = 86_400_000;

/// The other stations of the QSOs of the tests.
const CALLS: [&str; 10] = [
    "DL1ABC", "K1ABC", "JA3DEF", "VK2XYZ", "G4ABC", "F5XYZ", "OH2BH", "W1AW", "PY2AA", "ZS6AB",
];

/// A UUID in lower case, one for each `n`.
pub fn uuid(n: u32) -> String {
    format!("{n:08x}-0000-4000-8000-{n:012x}")
}

/// The civil day of a count of days from the Unix epoch (H. Hinnant, civil_from_days).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// YYYYMMDD and HHMMSS of a moment in ms of UTC.
pub fn adif_date_time(ms: i64) -> (String, String) {
    let (y, m, d) = civil_from_days(ms.div_euclid(DAY_MS));
    let in_day = ms.rem_euclid(DAY_MS) / 1000;
    let (h, mi, s) = (in_day / 3600, in_day / 60 % 60, in_day % 60);
    (
        format!("{y:04}{m:02}{d:02}"),
        format!("{h:02}{mi:02}{s:02}"),
    )
}

/// YYYY-MM-DDTHH:MM:SSZ, the form of the settings' contestSelectedAt.
pub fn selected_at(ms: i64) -> String {
    let (y, m, d) = civil_from_days(ms.div_euclid(DAY_MS));
    let in_day = ms.rem_euclid(DAY_MS) / 1000;
    let (h, mi, s) = (in_day / 3600, in_day / 60 % 60, in_day % 60);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

/// A complete CompletedQSO of a station's QSO, with the other station `CALLS[n % 10]`, its start
/// `n` minutes after T0 and its end 45 s later, on 20m in FT8.
pub fn qso(n: u32) -> CompletedQSO {
    let start = T0 + i64::from(n) * MINUTE_MS;
    let (date_on, time_on) = adif_date_time(start);
    let (date_off, time_off) = adif_date_time(start + 45_000);
    CompletedQSO {
        app_wsjtrust_contact_id: uuid(n),
        call: CALLS[n as usize % CALLS.len()].into(),
        gridsquare: Some("JO62".into()),
        mode: "FT8".into(),
        submode: None,
        rst_sent: Some("-10".into()),
        rst_rcvd: Some("-12".into()),
        qso_date: date_on,
        time_on,
        qso_date_off: date_off,
        time_off,
        band: Some("20m".into()),
        freq: Some("14.075500".into()),
        station_callsign: SHACK_CALL.into(),
        my_gridsquare: Some(SHACK_GRID.into()),
        tx_pwr: Some("50".into()),
        comment: Some("tnx".into()),
        operator: Some(SHACK_CALL.into()),
        prop_mode: None,
        stx: None,
        stx_string: None,
        srx: None,
        srx_string: None,
        contest_id: None,
        class: None,
        arrl_sect: None,
        state: None,
    }
}

/// The CompletedQSO as the QSO gives it in a contest: its QSO exchanges and its 'contest_id'.
pub fn contest_qso(n: u32, contest_id: &str, stx: &str, srx: &str) -> CompletedQSO {
    CompletedQSO {
        stx: Some(stx.into()),
        stx_string: Some(format!("{stx} JN47")),
        srx: Some(srx.into()),
        srx_string: Some(format!("{srx} JO62")),
        contest_id: Some(contest_id.into()),
        ..qso(n)
    }
}

/// The record the shack log keeps of a CompletedQSO: its fields, and 'lotw_qsl_sent' N
/// ('CL-010-04').
pub fn record_of(q: &CompletedQSO) -> ShackLogRecord {
    ShackLogRecord {
        call: q.call.clone(),
        gridsquare: q.gridsquare.clone(),
        mode: q.mode.clone(),
        submode: q.submode.clone(),
        rst_sent: q.rst_sent.clone(),
        rst_rcvd: q.rst_rcvd.clone(),
        qso_date: q.qso_date.clone(),
        time_on: q.time_on.clone(),
        qso_date_off: Some(q.qso_date_off.clone()),
        time_off: Some(q.time_off.clone()),
        band: q.band.clone(),
        freq: q.freq.clone(),
        station_callsign: Some(q.station_callsign.clone()),
        my_gridsquare: q.my_gridsquare.clone(),
        tx_pwr: q.tx_pwr.clone(),
        comment: q.comment.clone(),
        name: None,
        operator: q.operator.clone(),
        prop_mode: q.prop_mode.clone(),
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: q.stx.clone(),
        stx_string: q.stx_string.clone(),
        srx: q.srx.clone(),
        contest_id: q.contest_id.clone(),
        srx_string: q.srx_string.clone(),
        class: q.class.clone(),
        arrl_sect: q.arrl_sect.clone(),
        state: q.state.clone(),
        lotw_qsl_sent: "N".into(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: q.app_wsjtrust_contact_id.clone(),
    }
}

/// A record with only the fields a log import needs and the id given.
pub fn bare_record(call: &str, date: &str, time: &str, id: &str) -> ShackLogRecord {
    ShackLogRecord {
        call: call.into(),
        gridsquare: None,
        mode: "FT8".into(),
        submode: None,
        rst_sent: None,
        rst_rcvd: None,
        qso_date: date.into(),
        time_on: time.into(),
        qso_date_off: None,
        time_off: None,
        band: None,
        freq: None,
        station_callsign: None,
        my_gridsquare: None,
        tx_pwr: None,
        comment: None,
        name: None,
        operator: None,
        prop_mode: None,
        sat_name: None,
        sat_mode: None,
        freq_rx: None,
        stx: None,
        stx_string: None,
        srx: None,
        contest_id: None,
        srx_string: None,
        class: None,
        arrl_sect: None,
        state: None,
        lotw_qsl_sent: "N".into(),
        lotw_qslsdate: None,
        lotw_qsl_rcvd: None,
        lotw_qslrdate: None,
        qsl_rcvd: None,
        qslrdate: None,
        qsl_rcvd_via: None,
        eqsl_qsl_rcvd: None,
        eqsl_qslrdate: None,
        app_wsjtrust_contact_id: id.into(),
    }
}

/// Gives a record's field, by its name in ADIF, this value.
pub fn set_field(r: &mut ShackLogRecord, name: &str, value: &str) {
    let value = value.to_string();
    let optional = match name {
        "call" => return r.call = value,
        "mode" => return r.mode = value,
        "qso_date" => return r.qso_date = value,
        "time_on" => return r.time_on = value,
        "lotw_qsl_sent" => return r.lotw_qsl_sent = value,
        "app_wsjtrust_contact_id" => return r.app_wsjtrust_contact_id = value,
        "gridsquare" => &mut r.gridsquare,
        "submode" => &mut r.submode,
        "rst_sent" => &mut r.rst_sent,
        "rst_rcvd" => &mut r.rst_rcvd,
        "qso_date_off" => &mut r.qso_date_off,
        "time_off" => &mut r.time_off,
        "band" => &mut r.band,
        "freq" => &mut r.freq,
        "station_callsign" => &mut r.station_callsign,
        "my_gridsquare" => &mut r.my_gridsquare,
        "tx_pwr" => &mut r.tx_pwr,
        "comment" => &mut r.comment,
        "name" => &mut r.name,
        "operator" => &mut r.operator,
        "prop_mode" => &mut r.prop_mode,
        "sat_name" => &mut r.sat_name,
        "sat_mode" => &mut r.sat_mode,
        "freq_rx" => &mut r.freq_rx,
        "stx" => &mut r.stx,
        "stx_string" => &mut r.stx_string,
        "srx" => &mut r.srx,
        "contest_id" => &mut r.contest_id,
        "srx_string" => &mut r.srx_string,
        "class" => &mut r.class,
        "arrl_sect" => &mut r.arrl_sect,
        "state" => &mut r.state,
        "lotw_qslsdate" => &mut r.lotw_qslsdate,
        "lotw_qsl_rcvd" => &mut r.lotw_qsl_rcvd,
        "lotw_qslrdate" => &mut r.lotw_qslrdate,
        "qsl_rcvd" => &mut r.qsl_rcvd,
        "qslrdate" => &mut r.qslrdate,
        "qsl_rcvd_via" => &mut r.qsl_rcvd_via,
        "eqsl_qsl_rcvd" => &mut r.eqsl_qsl_rcvd,
        "eqsl_qslrdate" => &mut r.eqsl_qslrdate,
        other => panic!("ShackLogRecord has no field {other}"),
    };
    *optional = Some(value);
}

/// The fields written also without a value, as WSJT-X writes them (logbook/AdifQso.cpp, to_adif).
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

/// The fields of a record from call to 'eqsl_qslrdate' in the order of ShackLogRecord, then
/// 'app_wsjtrust_contact_id', each with its value or none.
pub fn fields_of(r: &ShackLogRecord) -> Vec<(&'static str, Option<String>)> {
    let some = |v: &String| Some(v.clone());
    vec![
        ("call", some(&r.call)),
        ("gridsquare", r.gridsquare.clone()),
        ("mode", some(&r.mode)),
        ("submode", r.submode.clone()),
        ("rst_sent", r.rst_sent.clone()),
        ("rst_rcvd", r.rst_rcvd.clone()),
        ("qso_date", some(&r.qso_date)),
        ("time_on", some(&r.time_on)),
        ("qso_date_off", r.qso_date_off.clone()),
        ("time_off", r.time_off.clone()),
        ("band", r.band.clone()),
        ("freq", r.freq.clone()),
        ("station_callsign", r.station_callsign.clone()),
        ("my_gridsquare", r.my_gridsquare.clone()),
        ("tx_pwr", r.tx_pwr.clone()),
        ("comment", r.comment.clone()),
        ("name", r.name.clone()),
        ("operator", r.operator.clone()),
        ("prop_mode", r.prop_mode.clone()),
        ("sat_name", r.sat_name.clone()),
        ("sat_mode", r.sat_mode.clone()),
        ("freq_rx", r.freq_rx.clone()),
        ("stx", r.stx.clone()),
        ("stx_string", r.stx_string.clone()),
        ("srx", r.srx.clone()),
        ("contest_id", r.contest_id.clone()),
        ("srx_string", r.srx_string.clone()),
        ("class", r.class.clone()),
        ("arrl_sect", r.arrl_sect.clone()),
        ("state", r.state.clone()),
        ("lotw_qsl_sent", some(&r.lotw_qsl_sent)),
        ("lotw_qslsdate", r.lotw_qslsdate.clone()),
        ("lotw_qsl_rcvd", r.lotw_qsl_rcvd.clone()),
        ("lotw_qslrdate", r.lotw_qslrdate.clone()),
        ("qsl_rcvd", r.qsl_rcvd.clone()),
        ("qslrdate", r.qslrdate.clone()),
        ("qsl_rcvd_via", r.qsl_rcvd_via.clone()),
        ("eqsl_qsl_rcvd", r.eqsl_qsl_rcvd.clone()),
        ("eqsl_qslrdate", r.eqsl_qslrdate.clone()),
        ("app_wsjtrust_contact_id", some(&r.app_wsjtrust_contact_id)),
    ]
}

/// One field: "<", its name in lower case, ":", its length in characters, ">" and the value.
pub fn field(name: &str, value: &str) -> String {
    format!("<{name}:{}>{value}", value.chars().count())
}

/// The written fields of a record, but those named in `left_out`.
fn written_fields(r: &ShackLogRecord, left_out: &[&str]) -> Vec<String> {
    let mut written = Vec::new();
    for (name, value) in fields_of(r) {
        if left_out.contains(&name) {
            continue;
        }
        match value {
            Some(v) if !v.is_empty() => written.push(field(name, &v)),
            _ if ALWAYS_WRITTEN.contains(&name) => written.push(field(name, "")),
            _ => {}
        }
    }
    written
}

/// A record as the shack log writes it: its fields with one blank between two, then a blank,
/// "<eor>" and a line feed.
pub fn record_line(r: &ShackLogRecord) -> String {
    format!("{} <eor>\n", written_fields(r, &[]).join(" "))
}

/// The fields LoTW takes of a QSO, which a file for TQSL has, in the order of a record line.
const FOR_TQSL: [&str; 12] = [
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

/// The fields of a QSO, each its name and its value, in their order.
pub type Fields = Vec<(String, String)>;

/// What a file for TQSL gives of a record: the fields of FOR_TQSL alone, each only with a value.
pub fn fields_for_tqsl(r: &ShackLogRecord) -> Fields {
    let fields = fields_of(r).into_iter();
    fields
        .filter(|(name, _)| FOR_TQSL.contains(name))
        .filter_map(|(name, value)| Some((name.to_string(), value.filter(|v| !v.is_empty())?)))
        .collect()
}

/// The QSOs of a file for TQSL, read as TQSL reads it: each length counts bytes.
pub fn qsos_for_tqsl(text: &str) -> Vec<Fields> {
    let (_, mut rest) = text.split_once("<eoh>").expect("the end of the header");
    let mut qsos = Vec::new();
    let mut fields = Fields::new();
    while let Some((_, after)) = rest.split_once('<') {
        let (tag, after) = after.split_once('>').expect("the end of the tag");
        rest = after;
        if tag == "eor" {
            qsos.push(std::mem::take(&mut fields));
            continue;
        }
        let (name, length) = tag.split_once(':').expect("a name and a length");
        let (value, after) = rest.split_at(length.parse().expect("a length"));
        fields.push((name.into(), value.into()));
        rest = after;
    }
    assert!(fields.is_empty(), "each QSO has its end: {text}");
    qsos
}

/// The text of Logged ADIF for a record, as WSJT-X builds it (Network/MessageClient.cpp,
/// logged_ADIF), with this program's name and without what only the upload to LoTW needs.
pub fn logged_adif_text(r: &ShackLogRecord) -> String {
    let fields = written_fields(r, &["lotw_qsl_sent", "lotw_qslsdate"]).join(" ");
    format!("\n<adif_ver:5>3.1.8\n<programid:8>WSJTRUST\n<EOH>\n{fields} <EOR>")
}

/// Every field of ShackLogRecord beside call, date, time and mode, with a value it can take.
pub const OTHER_FIELDS: [(&str, &str); 36] = [
    ("gridsquare", "JO62"),
    ("submode", "FT4"),
    ("rst_sent", "-10"),
    ("rst_rcvd", "-12"),
    ("qso_date_off", "20261215"),
    ("time_off", "121545"),
    ("band", "20m"),
    ("freq", "14.0755"),
    ("station_callsign", "HB9BLA"),
    ("my_gridsquare", "JN47PN"),
    ("tx_pwr", "50"),
    ("comment", "tnx"),
    ("name", "Bob"),
    ("operator", "HB9XYZ"),
    ("prop_mode", "ES"),
    ("sat_name", "AO-7"),
    ("sat_mode", "B"),
    ("freq_rx", "14.0765"),
    ("stx", "1"),
    ("stx_string", "1 JN47"),
    ("srx", "2"),
    ("contest_id", "ARRL-DIGI"),
    ("srx_string", "2 JO62"),
    ("class", "2A"),
    ("arrl_sect", "EMA"),
    ("state", "MA"),
    ("lotw_qsl_sent", "R"),
    ("lotw_qslsdate", "20261216"),
    ("lotw_qsl_rcvd", "Y"),
    ("lotw_qslrdate", "20261217"),
    ("qsl_rcvd", "V"),
    ("qslrdate", "20261218"),
    ("qsl_rcvd_via", "B"),
    ("eqsl_qsl_rcvd", "R"),
    ("eqsl_qslrdate", "20261219"),
    (
        "app_wsjtrust_contact_id",
        "abcdef01-2345-4678-89ab-cdef01234567",
    ),
];

/// The present form number of the shack log's files, the highest of tests/forms/.
pub const PRESENT_FORM: i64 = 4;

/// The text of a log file of the present form as the files of tests/forms/ have it, with these
/// records and no other value in its header.
pub fn kept_text(records: &[ShackLogRecord]) -> String {
    let form = field("app_wsjtrust_form_number", &PRESENT_FORM.to_string());
    let lines: String = records.iter().map(record_line).collect();
    format!("wsjt-rust shack log\n<adif_ver:5>3.1.8\n<programid:8>WSJTRUST\n{form}\n<eoh>\n{lines}")
}

/// The CompletedQSO `qso(n)`, worked under this callsign.
pub fn qso_as(callsign: &str, n: u32) -> CompletedQSO {
    CompletedQSO {
        station_callsign: callsign.into(),
        ..qso(n)
    }
}

/// Whether the text is a UUID in lower case.
pub fn is_lower_case_uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    let lengths: Vec<usize> = groups.iter().map(|g| g.len()).collect();
    lengths == [8, 4, 4, 4, 12]
        && groups.iter().all(|g| {
            g.chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        })
}

/// Cabrillo: a value left-aligned in `width` characters, written whole when it is longer.
fn left(value: &str, width: usize) -> String {
    format!("{value:<width$}")
}

/// One QSO line of a Cabrillo file, as WSJT-X writes it (models/CabrilloLog.cpp, export_qsos).
pub fn cabrillo_line(
    frequency: &str,
    date: &str,
    time: &str,
    own: &str,
    sent: &str,
    call: &str,
    received: &str,
) -> String {
    format!(
        "QSO: {frequency:>5} DG {} {} {} {} {} {}\n",
        format_args!("{}-{}-{}", &date[0..4], &date[4..6], &date[6..8]),
        &time[0..4],
        left(own, 12),
        left(sent, 13),
        left(call, 12),
        left(received, 13),
    )
}

/// The header lines of a Cabrillo file, in the order of WSJT-X (widgets/ExportCabrillo.cpp), each
/// value empty while absent.
fn cabrillo_header_lines(h: &wsjt_rust_settings::CabrilloHeader) -> String {
    let value = |v: &Option<String>| v.clone().unwrap_or_default();
    let lines = [
        ("LOCATION", value(&h.location)),
        ("CONTEST", value(&h.contest_name)),
        ("CALLSIGN", value(&h.header_callsign)),
        ("CATEGORY-OPERATOR", value(&h.category_operator)),
        ("CATEGORY-TRANSMITTER", value(&h.category_transmitter)),
        ("CATEGORY-POWER", value(&h.category_power)),
        ("CATEGORY-ASSISTED", value(&h.category_assisted)),
        ("CATEGORY-BAND", value(&h.category_band)),
        ("CLAIMED-SCORE", value(&h.claimed_score)),
        ("OPERATORS", value(&h.operators)),
        ("CLUB", value(&h.club)),
        ("NAME", value(&h.operator_name)),
        ("ADDRESS", value(&h.address1)),
        ("ADDRESS", value(&h.address2)),
    ];
    lines
        .iter()
        .map(|(tag, v)| format!("{tag}: {v}\n"))
        .collect()
}

/// A whole Cabrillo file.
pub fn cabrillo_text(header: &wsjt_rust_settings::CabrilloHeader, qso_lines: &[String]) -> String {
    let mut text = String::from("START-OF-LOG:3.0\n");
    text.push_str(&cabrillo_header_lines(header));
    for line in qso_lines {
        text.push_str(line);
    }
    text.push_str("END-OF-LOG:\n");
    text
}

/// A Cabrillo header with every value set.
pub fn full_header() -> wsjt_rust_settings::CabrilloHeader {
    let s = |v: &str| Some(v.to_string());
    wsjt_rust_settings::CabrilloHeader {
        location: s("DX"),
        contest_name: s("TEST-DIGI"),
        header_callsign: s("HB9BLA"),
        category_operator: s("SINGLE-OP"),
        category_transmitter: s("ONE"),
        category_power: s("LOW"),
        category_assisted: s("NON-ASSISTED"),
        category_band: s("ALL"),
        claimed_score: s("1234"),
        operators: s("HB9BLA"),
        club: s("Swiss Club"),
        operator_name: s("Andreas"),
        address1: s("Street 1"),
        address2: s("8000 Zurich"),
    }
}

//! The fixtures of the records and the texts the SysmlModel states for them, each written here
//! from the words of its requirement, not from the code:
//! - a record line and the ADIF export: 'CL-010-23';
//! - Logged ADIF: WsjtRustShackLog::LoggedFields;
//! - the Cabrillo file: 'CL-010-21'.

use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_shacklog::CompletedQSO;

/// The start of the first QSO of a test, in ms of UTC: noon of a December day.
pub const T0: i64 = 1_797_249_600_000;
pub const SHACK_CALL: &str = "HB9BLA";
pub const SHACK_GRID: &str = "JN47";
pub const PROGRAM_VERSION: &str = "0.1.0-test";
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
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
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

/// YYYY-MM-DDTHH:MM:SSZ, the form of ContestSelection::selectedAt and of contestSelectedAt.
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

/// The fields written also without a value ('CL-010-23').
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

/// The ADIF file an export gives of these records, dated `created` (YYYYMMDD HHMMSS).
pub fn export_text(created: &str, records: &[ShackLogRecord]) -> String {
    let mut text = String::from("ADIF Export\n");
    for (name, value) in [
        ("adif_ver", "3.1.8"),
        ("created_timestamp", created),
        ("programid", "WSJTRUST"),
        ("programversion", PROGRAM_VERSION),
    ] {
        text.push_str(&field(name, value));
        text.push('\n');
    }
    text.push_str("<eoh>\n");
    for r in records {
        text.push_str(&record_line(r));
    }
    text
}

/// The fields of a record in a file for TQSL (LoTWUploadFile), in the order of ShackLogRecord.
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

/// A field whose length counts the bytes of its value, as TQSL reads and writes it.
pub fn field_in_bytes(name: &str, value: &str) -> String {
    format!("<{name}:{}>{value}", value.len())
}

/// The line of a record in a file for TQSL: these fields alone, each only with a value.
pub fn upload_line(r: &ShackLogRecord) -> String {
    let fields = fields_of(r).into_iter();
    let written: Vec<String> = fields
        .filter(|(name, _)| FOR_TQSL.contains(name))
        .filter_map(|(name, value)| value.filter(|v| !v.is_empty()).map(|v| (name, v)))
        .map(|(name, value)| field_in_bytes(name, &value))
        .collect();
    format!("{} <eor>\n", written.join(" "))
}

/// The ADIF file for one run of TQSL with these records, dated `created`: the header of an export,
/// then their lines.
pub fn upload_text(created: &str, records: &[ShackLogRecord]) -> String {
    let lines: String = records.iter().map(upload_line).collect();
    export_text(created, &[]) + &lines
}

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

/// The text of Logged ADIF for a record (WsjtRustShackLog::LoggedFields).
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

/// The records of a file for TQSL, read as TQSL reads it: each length counts bytes.
pub fn records_for_tqsl(text: &str) -> Vec<ShackLogRecord> {
    let (_, mut rest) = text.split_once("<eoh>").expect("the end of the header");
    let mut records = Vec::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    while let Some((_, after)) = rest.split_once('<') {
        let (tag, after) = after.split_once('>').expect("the end of the tag");
        rest = after;
        if tag == "eor" {
            let mut record = bare_record("", "", "", "");
            for (name, value) in fields.drain(..) {
                set_field(&mut record, &name, &value);
            }
            records.push(record);
            continue;
        }
        let (name, length) = tag.split_once(':').expect("a name and a length");
        let (value, after) = rest.split_at(length.parse().expect("a length"));
        fields.push((name.into(), value.into()));
        rest = after;
    }
    assert!(fields.is_empty(), "each record has its end: {text}");
    records
}

/// A record of a signed file (WsjtRustCarriers::TQSL, signedFile): these fields, each on a line of
/// its own, then "<eor>".
pub fn signed_record(fields: &[(&str, &str)]) -> String {
    let lines = fields.iter().map(|(n, v)| field_in_bytes(n, v) + "\n");
    lines.collect::<String>() + "<eor>\n"
}

/// What stands before the QSOs of a signed file: a certificate, whose value holds line breaks, and
/// the station, whose CALL is the operator's own.
pub fn signed_head(callsign: &str) -> String {
    let certificate = [
        ("Rec_Type", "tCERT"),
        ("CERTIFICATE", "none\nof\nthe tests"),
    ];
    let station = [("Rec_Type", "tSTATION"), ("CALL", callsign)];
    signed_record(&certificate) + &signed_record(&station)
}

/// The tCONTACT record of a signed QSO on this band, its time HH:MM:SSZ, with the seconds 00 where
/// TQSL is set to leave them out.
pub fn signed_contact(r: &ShackLogRecord, band: &str, no_seconds: bool) -> String {
    let (d, t) = (&r.qso_date, &r.time_on);
    let seconds = t.get(4..6).filter(|_| !no_seconds).unwrap_or("00");
    signed_record(&[
        ("Rec_Type", "tCONTACT"),
        ("CALL", &r.call.to_uppercase()),
        ("BAND", &band.to_uppercase()),
        ("MODE", r.submode.as_deref().unwrap_or(&r.mode)),
        ("QSO_DATE", &format!("{}-{}-{}", &d[..4], &d[4..6], &d[6..])),
        ("QSO_TIME", &format!("{}:{}:{seconds}Z", &t[..2], &t[2..4])),
        ("SIGNATURE", "none\nof the tests"),
    ])
}

/// The present form number of the shack log's files (WsjtRustShackLog::LogFile).
pub const PRESENT_FORM: i64 = 4;

/// The text of a log file as the files of tests/forms/ have it: with this form number or none, what
/// else its header holds (`kept_selection`, `kept_serial`, `kept_failure`), and these records.
pub fn kept_text(form: Option<i64>, header: &str, records: &[ShackLogRecord]) -> String {
    let form = form.map(|n| field("app_wsjtrust_form_number", &n.to_string()) + "\n");
    let mut text = format!(
        "wsjt-rust shack log\n<adif_ver:5>3.1.8\n<programid:8>WSJTRUST\n{}{header}<eoh>\n",
        form.unwrap_or_default()
    );
    for r in records {
        text.push_str(&record_line(r));
    }
    text
}

/// A ContestSelection in the header of a log file.
pub fn kept_selection(contest_id: &str, logged_contest_id: &str, at: i64) -> String {
    [
        field("app_wsjtrust_selection_contest_id", contest_id),
        field(
            "app_wsjtrust_selection_logged_contest_id",
            logged_contest_id,
        ),
        field("app_wsjtrust_selection_selected_at", &selected_at(at)),
    ]
    .join(" ")
        + "\n"
}

/// The nextContestSerial in the header of a log file.
pub fn kept_serial(serial: i64) -> String {
    field("app_wsjtrust_next_contest_serial", &serial.to_string()) + "\n"
}

/// The start of the name of each field of lotwNotSignedIds in the header of a log file.
pub const NOT_SIGNED_FIELD: &str = "app_wsjtrust_lotw_not_signed";

/// The lotwNotSignedIds in the header of a log file: these records have the mark not signed.
pub fn kept_not_signed(ids: &[String]) -> String {
    let name = format!("{NOT_SIGNED_FIELD}_contact_id");
    ids.iter().map(|id| field(&name, id) + "\n").collect()
}

/// The lotwUploadFailure of an upload that TQSL ended with exit code 1, in the header of a log
/// file.
pub fn kept_failure(not_sent: usize) -> String {
    kept_failure_of("tqslFailed", Some(1), not_sent)
}

/// A lotwUploadFailure of this cause in the header of a log file.
pub fn kept_failure_of(cause: &str, exit_code: Option<i32>, not_sent: usize) -> String {
    let code = exit_code.map(|c| field("app_wsjtrust_lotw_failure_exit_code", &c.to_string()));
    let fields = [
        Some(field("app_wsjtrust_lotw_failure_cause", cause)),
        code,
        Some(field(
            "app_wsjtrust_lotw_failure_not_sent",
            &not_sent.to_string(),
        )),
    ];
    let fields: Vec<String> = fields.into_iter().flatten().collect();
    fields.join(" ") + "\n"
}

/// The CompletedQSO `qso(n)`, worked under this callsign.
pub fn qso_as(callsign: &str, n: u32) -> CompletedQSO {
    CompletedQSO {
        station_callsign: callsign.into(),
        ..qso(n)
    }
}

/// The bytes of another log program's ADIF file: a header, then each record as its fields with a
/// blank between two and "<eor>".
pub fn file_of(records: &[Vec<(&str, &str)>]) -> Vec<u8> {
    let mut text = String::from("Another log program\n<adif_ver:5>3.1.4\n<eoh>\n");
    for r in records {
        let fields: Vec<String> = r.iter().map(|(n, v)| field(n, v)).collect();
        text.push_str(&fields.join(" "));
        text.push_str(" <eor>\n");
    }
    text.into_bytes()
}

/// The fields of a record as a file of a log import gives them.
pub fn file_fields(r: &ShackLogRecord) -> Vec<(&'static str, String)> {
    let all = fields_of(r);
    all.into_iter()
        .filter_map(|(n, v)| v.filter(|v| !v.is_empty()).map(|v| (n, v)))
        .collect()
}

/// A file of a log import holding these records.
pub fn file_of_records(records: &[ShackLogRecord]) -> Vec<u8> {
    let owned: Vec<Vec<(&str, String)>> = records.iter().map(file_fields).collect();
    let borrowed: Vec<Vec<(&str, &str)>> = owned
        .iter()
        .map(|r| r.iter().map(|(n, v)| (*n, v.as_str())).collect())
        .collect();
    file_of(&borrowed)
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

/// The created_timestamp of a moment of the shack time.
pub fn created(ms: i64) -> String {
    let (date, time) = adif_date_time(ms);
    format!("{date} {time}")
}

/// Cabrillo: a value left-aligned in `width` characters, written whole when it is longer.
pub fn left(value: &str, width: usize) -> String {
    format!("{value:<width$}")
}

/// One QSO line of a Cabrillo file ('CL-010-21').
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

/// The header lines of a Cabrillo file, in the order of 'CL-010-21', each value empty while
/// absent.
pub fn cabrillo_header_lines(h: &wsjt_rust_settings::CabrilloHeader) -> String {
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

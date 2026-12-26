use super::*;

/// A record with the fields the shack log always holds, and freq.
pub(crate) fn record(call: &str, date: &str, time: &str, id: &str) -> ShackLogRecord {
    from_values(|name| {
        match name {
            "call" => Some(call),
            "mode" => Some("FT8"),
            "qso_date" => Some(date),
            "time_on" => Some(time),
            "freq" => Some("14.074"),
            "lotw_qsl_sent" => Some("N"),
            "app_wsjtrust_contact_id" => Some(id),
            _ => None,
        }
        .map(str::to_owned)
    })
    .unwrap()
}

#[test]
fn a_record_line_writes_the_always_written_fields_also_empty() {
    let line = record_line(&record("DL1ABC", "20240101", "1200", "id-1"));
    assert_eq!(
        line,
        "<call:6>DL1ABC <gridsquare:0> <mode:3>FT8 <rst_sent:0> <rst_rcvd:0> \
         <qso_date:8>20240101 <time_on:4>1200 <qso_date_off:0> <time_off:0> <band:0> \
         <freq:6>14.074 <station_callsign:0> <lotw_qsl_sent:1>N \
         <app_wsjtrust_contact_id:4>id-1 <eor>\n"
    );
}

#[test]
fn a_field_counts_characters_not_bytes() {
    assert_eq!(field("comment", "Grüße"), "<comment:5>Grüße");
}

#[test]
fn a_record_needs_its_six_held_fields() {
    let without_id = from_values(|name| (name != "app_wsjtrust_contact_id").then(|| "X".into()));
    assert_eq!(without_id, None);
}

#[test]
fn the_adif_mode_takes_the_submode_of_mfsk() {
    assert_eq!(adif_mode("MFSK", Some("ft4")), "FT4");
    assert_eq!(adif_mode("ft8", Some("x")), "FT8");
    assert_eq!(adif_mode("mfsk", None), "MFSK");
}

#[test]
fn the_effective_band_comes_from_band_else_from_freq() {
    assert_eq!(
        effective_band(Some("20M"), Some("7.074")),
        Some("20m".into())
    );
    assert_eq!(effective_band(None, Some("7.074")), Some("40m".into()));
    assert_eq!(effective_band(None, Some("6.0")), None);
    assert_eq!(effective_band(None, None), None);
}

#[test]
fn freq_cuts_after_the_sixth_decimal() {
    assert_eq!(freq_hz("14.0740009"), Some(14_074_000));
    assert_eq!(freq_hz(".5"), Some(500_000));
    assert_eq!(freq_hz("1e6"), None);
    assert_eq!(freq_hz("."), None);
}

#[test]
fn a_positive_decimal_has_a_digit_above_zero() {
    assert!(is_positive_decimal("0.1"));
    assert!(!is_positive_decimal("0.0"));
    assert!(!is_positive_decimal("-1"));
    assert!(!is_positive_decimal(""));
}

#[test]
fn the_cabrillo_frequency_names_the_band_from_6m_else_khz() {
    let mut r = record("DL1ABC", "20240101", "1200", "id-1");
    assert_eq!(cabrillo_frequency(&r), "14074");
    r.band = Some("2M".into());
    assert_eq!(cabrillo_frequency(&r), "144");
    r.band = None;
    r.freq = None;
    assert_eq!(cabrillo_frequency(&r), "");
}

#[test]
fn the_file_for_tqsl_has_only_its_fields_with_a_value_and_counts_bytes() {
    let mut r = record("DL1ABC", "20240101", "1200", "id-1");
    (r.name, r.comment) = (Some("Jürg".into()), Some("Grüße".into()));
    (r.submode, r.sat_name) = (Some(String::new()), Some("Ü1".into()));
    let text = upload_text(&[r], "20240102 030405", "1.2.3");
    let (header, records) = text.split_once("<eoh>\n").unwrap();
    assert!(header.starts_with("ADIF Export\n<adif_ver:5>3.1.8\n"));
    assert_eq!(
        records,
        "<call:6>DL1ABC <mode:3>FT8 <qso_date:8>20240101 <time_on:4>1200 <freq:6>14.074 \
         <sat_name:3>Ü1 <eor>\n"
    );
}

#[test]
fn an_export_has_its_header_then_its_records() {
    let text = export_text(
        &[record("DL1ABC", "20240101", "1200", "id-1")],
        "20240102 030405",
        "1.2.3",
    );
    assert!(text.starts_with(
        "ADIF Export\n<adif_ver:5>3.1.8\n<created_timestamp:15>20240102 030405\n\
         <programid:8>WSJTRUST\n<programversion:5>1.2.3\n<eoh>\n<call:6>DL1ABC "
    ));
}

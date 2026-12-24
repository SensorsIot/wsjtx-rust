use super::*;
use crate::import_read;
use crate::record::tests::record;

fn file(text: &str) -> Vec<ShackLogRecord> {
    import_read::read(text.as_bytes()).unwrap().records
}

/// What the import of `text` into a shack log of one record did, and the records after it.
fn merged(text: &str) -> (Merged, Vec<ShackLogRecord>) {
    let mut kept = vec![record(
        "DL1ABC",
        "20240101",
        "1200",
        "aaaaaaaa-0000-4000-8000-000000000001",
    )];
    let mut drawn = 0;
    let merged = merge(&mut kept, file(text), || {
        drawn += 1;
        format!("new-{drawn}")
    });
    (merged, kept)
}

fn counts(merged: Merged) -> (usize, usize, usize) {
    (merged.added, merged.present, merged.confirmed)
}

#[test]
fn a_record_of_the_same_qso_within_two_minutes_is_present_and_confirms() {
    let (m, records) = merged(
        "<call:6>dl1abc <qso_date:8>20240101 <time_on:6>120200 <mode:3>ft8 <band:3>20M \
         <qsl_rcvd:1>Y <qslrdate:8>20240201 <qsl_rcvd_via:1>B <eor>",
    );
    assert_eq!(counts(m), (0, 1, 1));
    assert_eq!(records[0].qsl_rcvd.as_deref(), Some("Y"));
    assert_eq!(records[0].qslrdate.as_deref(), Some("20240201"));
    assert_eq!(records[0].qsl_rcvd_via.as_deref(), Some("B"));
    assert!(m.changes_anything());
}

#[test]
fn a_record_beyond_two_minutes_or_on_another_band_is_added() {
    let (m, records) = merged(
        "<call:6>DL1ABC <qso_date:8>20240101 <time_on:6>120201 <mode:3>FT8 <eor>\
         <call:6>DL1ABC <qso_date:8>20240101 <time_on:4>1200 <mode:3>FT8 <band:3>40m <eor>",
    );
    assert_eq!(counts(m), (2, 0, 0));
    assert_eq!(records[1].app_wsjtrust_contact_id, "new-1");
    assert_eq!(records[2].app_wsjtrust_contact_id, "new-2");
}

#[test]
fn of_several_records_of_the_same_qso_the_first_is_present_also_one_of_the_file() {
    let (m, records) = merged(
        "<call:6>DL1ABC <qso_date:8>20240101 <time_on:6>115759 <mode:3>FT8 <band:3>20m <eor>\
         <call:6>DL1ABC <qso_date:8>20240101 <time_on:6>115800 <mode:3>FT8 <band:3>20m \
         <qsl_rcvd:1>Y <eor>\
         <call:6>DL1ABC <qso_date:8>20240101 <time_on:6>115559 <mode:3>FT8 <band:3>20m \
         <lotw_qsl_rcvd:1>Y <eor>",
    );
    assert_eq!(counts(m), (1, 2, 2));
    assert_eq!(records[0].qsl_rcvd.as_deref(), Some("Y"));
    assert_eq!(records[1].lotw_qsl_rcvd.as_deref(), Some("Y"));
}

#[test]
fn a_record_is_present_by_its_id_in_either_case() {
    let (m, _) = merged(
        "<call:6>OTHER1 <qso_date:8>20200101 <time_on:4>0000 <mode:2>CW \
         <app_wsjtrust_contact_id:36>AAAAAAAA-0000-4000-8000-000000000001 <eor>",
    );
    assert_eq!(counts(m), (0, 1, 0));
    assert!(!m.changes_anything());
}

#[test]
fn a_confirmation_held_already_is_not_counted() {
    let text = "<call:6>DL1ABC <qso_date:8>20240101 <time_on:4>1200 <mode:3>FT8 <band:3>20m \
                <lotw_qsl_rcvd:1>V <eor>";
    let (first, mut records) = merged(text);
    assert_eq!(counts(first), (0, 1, 1));
    let again = merge(&mut records, file(text), || unreachable!());
    assert_eq!(counts(again), (0, 1, 0));
}

#[test]
fn a_drawn_id_is_a_version_4_uuid() {
    let id = uuid_v4([0xffff_ffff, 0xffff_ffff, 0, 0]);
    assert_eq!(id, "ffffffff-ffff-4fff-8000-000000000000");
}

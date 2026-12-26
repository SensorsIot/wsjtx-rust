//! TC-000-010 'The shack log given out as a file' (FR-035): the real ShackLog with the real
//! ShackSettings and the real ShackTime (support/real.rs). The settings' udpTargets are empty.
//!
//! Base run: form adif: the operator asks for the ADIF file; it holds every record, dated by the
//! real shack time, and the export changes nothing.

mod support;

use support::adif::*;
use support::*;
use wsjt_rust_settings::{contest_table, SettingChange};
use wsjt_rust_shacklog::*;

fn bench() -> Bench {
    let mut b = Bench::with_real_neighbours(vec![
        SettingChange::Callsign(SHACK_CALL.into()),
        SettingChange::CabrilloHeader(Box::new(full_header())),
    ]);
    b.start();
    b
}

// Proves: TC-000-010-P
#[test]
fn adif_file_holds_every_record_dated_by_the_shack_time_and_changes_nothing() {
    let mut b = bench();
    for n in [1, 2] {
        b.complete("A", qso(n));
    }
    let records = b.records();
    let writes = b.store.writes();
    let at = b.clock.0.get();

    let text = b.export_text();
    assert_eq!(text, export_text(&created(at), &records));
    assert_eq!(b.records(), records);
    assert_eq!(b.store.writes(), writes, "the export changes nothing");
}

// Factor: form=cabrillo
// Proves: TC-000-010-P
#[test]
fn cabrillo_file_has_the_contest_and_the_header_of_the_settings_and_the_callsign_of_its_log() {
    let mut b = bench();
    let mut header = full_header();
    header.club = Some("Real Settings Club".into());
    b.real_settings().save(vec![
        // It counts from the next start.
        SettingChange::Callsign("HB9XYZ".into()),
        SettingChange::CabrilloHeader(Box::new(header.clone())),
    ]);
    let contest = contest_table()[0].clone();
    let logged_id = contest
        .adif_contest_id
        .clone()
        .unwrap_or(contest.id.clone());
    // The settings give the selection its moment by the real shack time, 120 minutes after T0.
    assert_eq!(b.clock.0.get(), T0 + 120 * MINUTE_MS);
    b.real_settings().select_contest(&contest.id);
    b.log().contest_selection_changed();
    let before = contest_qso(119, &logged_id, "1", "10");
    let q = contest_qso(121, &logged_id, "1", "11");
    for qso in [&before, &q] {
        b.complete("A", qso.clone());
    }
    let writes = b.store.writes();

    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: contest.id.clone(),
    });
    let line = cabrillo_line(
        "14075",
        &q.qso_date,
        &q.time_on,
        SHACK_CALL,
        "1 JN47",
        &q.call,
        "11 JO62",
    );
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => assert_eq!(file.text, cabrillo_text(&header, &[line])),
        other => panic!("one CabrilloFile: {other:?}"),
    }
    assert_eq!(b.store.writes(), writes, "the export changes nothing");
}

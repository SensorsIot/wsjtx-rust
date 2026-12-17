//! TC-000-010 'The shack log given out as a file' (FR-035): the real ShackLog with the real
//! ShackSettings and the real ShackTime (support/real.rs). The settings' udpTargets are empty.
//!
//! Base run: form adif: the operator asks for the ADIF file; it holds every record, dated by the
//! real shack time, and the export changes nothing.

mod support;

use support::adif::*;
use support::*;
use wstx_settings::SettingChange;
use wstx_shacklog::*;

fn bench() -> Bench {
    let mut b = Bench::with_real_neighbours(vec![
        SettingChange::Callsign(SHACK_CALL.into()),
        SettingChange::CabrilloHeader(Box::new(full_header())),
    ]);
    b.start();
    b
}

fn changes(b: &Bench) -> Vec<StoreCall> {
    b.store
        .calls()
        .into_iter()
        .filter(StoreCall::is_change)
        .collect()
}

// Proves: TC-000-010-P
#[test]
fn adif_file_holds_every_record_dated_by_the_shack_time_and_changes_nothing() {
    let mut b = bench();
    for n in [1, 2] {
        b.complete("A", qso(n));
    }
    b.until(|log| !log.saving());
    let records = b.records();
    let changed_before = changes(&b);
    let at = b.clock.0.get();

    let text = b.export_text();
    assert_eq!(text, export_text(&created(at), &records));
    assert_eq!(b.records(), records);
    assert_eq!(changes(&b), changed_before, "the export changes nothing");
}

// Factor: form=cabrillo
// Proves: TC-000-010-P
#[test]
fn cabrillo_file_has_the_header_and_the_callsign_the_settings_hold() {
    let mut b = bench();
    let mut header = full_header();
    header.club = Some("Real Settings Club".into());
    b.real_settings().save(vec![
        SettingChange::Callsign("HB9XYZ".into()),
        SettingChange::CabrilloHeader(Box::new(header.clone())),
    ]);
    let digi = contest("ARRLDIGI", Some("ARRL-DIGI"));
    b.select(vec![(digi.clone(), T0)]);
    let q = contest_qso(1, "ARRL-DIGI", "1", "11");
    b.complete("A", q.clone());
    b.until(|log| !log.saving());
    let changed_before = changes(&b);

    b.ui.take();
    b.log().export_cabrillo(ExportCabrillo {
        contest_id: digi.id.clone(),
    });
    b.until_answer();
    let line = cabrillo_line(
        "14075",
        &q.qso_date,
        &q.time_on,
        "HB9XYZ",
        "1 JN47",
        &q.call,
        "11 JO62",
    );
    match b.ui.take().as_slice() {
        [UiItem::Cabrillo(file)] => assert_eq!(file.text, cabrillo_text(&header, &[line])),
        other => panic!("one CabrilloFile: {other:?}"),
    }
    assert_eq!(changes(&b), changed_before, "the export changes nothing");
}

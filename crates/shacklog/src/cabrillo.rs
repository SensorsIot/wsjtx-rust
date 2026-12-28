//! The Cabrillo file of a contest's QSOs ('CL-010-21'). Its header is written as
//! widgets/ExportCabrillo.cpp of WSJT-X writes it, its QSO lines as export_qsos of
//! models/CabrilloLog.cpp.

use wsjt_rust_ranking::shack_log::ShackLogRecord;
use wsjt_rust_settings::CabrilloHeader;

use crate::dates;
use crate::kept::ContestSelection;
use crate::record;

/// The records of `records` in the window of `selection`, in the order of their start, those of
/// the same start in the order of the shack log. WSJT-X exports a contest log of its own, which
/// grows until the operator resets it. Here the one shack log holds every QSO, and the latest
/// selection of the contest takes the place of the reset.
pub(crate) fn window<'a>(
    records: &'a [ShackLogRecord],
    selection: &ContestSelection,
) -> Vec<&'a ShackLogRecord> {
    let Some(selected_at) = dates::parse_selected_at(&selection.selected_at) else {
        return Vec::new();
    };
    let mut qsos: Vec<(i64, &ShackLogRecord)> = records
        .iter()
        .filter(|r| r.contest_id.as_deref() == Some(selection.logged_contest_id.as_str()))
        .filter_map(|r| Some((dates::moment_ms(&r.qso_date, &r.time_on)?, r)))
        .filter(|(start, _)| *start >= selected_at)
        .collect();
    qsos.sort_by_key(|(start, _)| *start);
    qsos.into_iter().map(|(_, r)| r).collect()
}

/// The text of the Cabrillo file of `qsos`, with `header`, logged by `callsign`.
pub(crate) fn file_text(
    qsos: &[&ShackLogRecord],
    header: &CabrilloHeader,
    callsign: &str,
) -> String {
    let mut text = String::from("START-OF-LOG:3.0\n");
    for (tag, value) in [
        ("LOCATION", &header.location),
        ("CONTEST", &header.contest_name),
        ("CALLSIGN", &header.header_callsign),
        ("CATEGORY-OPERATOR", &header.category_operator),
        ("CATEGORY-TRANSMITTER", &header.category_transmitter),
        ("CATEGORY-POWER", &header.category_power),
        ("CATEGORY-ASSISTED", &header.category_assisted),
        ("CATEGORY-BAND", &header.category_band),
        ("CLAIMED-SCORE", &header.claimed_score),
        ("OPERATORS", &header.operators),
        ("CLUB", &header.club),
        ("NAME", &header.operator_name),
        ("ADDRESS", &header.address1),
        ("ADDRESS", &header.address2),
    ] {
        text.push_str(&format!("{tag}: {}\n", value.as_deref().unwrap_or("")));
    }
    for qso in qsos {
        text.push_str(&qso_line(qso, callsign));
    }
    text.push_str("END-OF-LOG:\n");
    text
}

/// The QSO line of a record.
fn qso_line(record: &ShackLogRecord, callsign: &str) -> String {
    let date = &record.qso_date;
    let date = match (date.get(0..4), date.get(4..6), date.get(6..8)) {
        (Some(y), Some(m), Some(d)) if date.len() == 8 => format!("{y}-{m}-{d}"),
        _ => date.clone(),
    };
    let time = record.time_on.get(0..4).unwrap_or(&record.time_on);
    format!(
        "QSO: {:>5} DG {} {} {:<12} {:<13} {:<12} {:<13}\n",
        record::cabrillo_frequency(record),
        date,
        time,
        callsign,
        record.stx_string.as_deref().unwrap_or(""),
        record.call,
        record.srx_string.as_deref().unwrap_or("")
    )
}

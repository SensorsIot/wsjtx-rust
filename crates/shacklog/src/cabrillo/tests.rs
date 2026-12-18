use super::*;
use crate::record::tests::record;

fn contest_record(time: &str, id: &str, contest: &str) -> ShackLogRecord {
    let mut r = record("K1XYZ", "20240622", time, id);
    r.contest_id = Some(contest.into());
    r.stx_string = Some("1A EMA".into());
    r.srx_string = Some("2B CT".into());
    r
}

fn selection() -> ContestSelection {
    ContestSelection {
        contest_id: "fd".into(),
        logged_contest_id: "ARRL-FD".into(),
        selected_at: "2024-06-22T18:00:00Z".into(),
    }
}

#[test]
fn the_window_holds_the_contests_records_from_its_selection_by_start() {
    let records = [
        contest_record("1805", "a", "ARRL-FD"),
        contest_record("1759", "b", "ARRL-FD"),
        contest_record("1801", "c", "ARRL-FD"),
        contest_record("1802", "d", "OTHER"),
        contest_record("1801", "e", "ARRL-FD"),
    ];
    let ids: Vec<&str> = window(&records, &selection())
        .iter()
        .map(|r| r.app_wstxrust_contact_id.as_str())
        .collect();
    assert_eq!(ids, ["c", "e", "a"]);
}

#[test]
fn the_file_has_its_header_lines_and_a_qso_line_each() {
    let r = contest_record("1801", "c", "ARRL-FD");
    let header = CabrilloHeader {
        location: None,
        contest_name: None,
        header_callsign: None,
        category_operator: None,
        category_transmitter: None,
        category_power: None,
        category_assisted: None,
        category_band: None,
        claimed_score: None,
        operators: None,
        club: None,
        operator_name: None,
        address1: None,
        address2: None,
    };
    let text = file_text(&[&r], &header, "W1AW");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "START-OF-LOG:3.0");
    assert_eq!(lines[1], "LOCATION: ");
    assert_eq!(lines.len(), 17);
    assert_eq!(
        lines[15],
        "QSO: 14074 DG 2024-06-22 1801 W1AW         1A EMA        K1XYZ        2B CT        "
    );
    assert_eq!(lines[16], "END-OF-LOG:");
}

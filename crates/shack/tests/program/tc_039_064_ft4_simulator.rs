//! TC-039-064: an OtherStation double-clicked while Auto is on is worked to the end though he
//! repeats his report, on the assembled program with the IC-7300 simulator over CAT and the FT-8
//! Band Simulator in FT4 (the frame in `simulators`).

use crate::common::adif::{adif_records, field};
use crate::common::program::{log_file, CALLSIGN};
use crate::simulators::{is_report, station_chosen_on_the_simulators, Told};

/// On the air a message is lost now and then. Else a QSO the operator chose himself ends there, or
/// stands in his log twice or not at all.
// Proves: TC-039-064
#[test]
#[ignore = "needs the IC-7300 simulator and the FT-8 Band Simulator in FT4; runs in the suite shack-simulator"]
fn an_ft4_station_chosen_with_auto_on_who_repeats_his_report_gets_it_again_and_is_logged_once() {
    let chosen = station_chosen_on_the_simulators();
    let (told, call) = (&chosen.told, chosen.run.call.as_str());
    let to_him = format!("{call} {CALLSIGN} ");
    let to_us = format!("{CALLSIGN} {call} ");

    let sent = |from: usize, is_it: &dyn Fn(&str) -> bool| -> Vec<(usize, String)> {
        let all = told.iter().enumerate().skip(from);
        let ours = all.filter_map(|(at, t)| match t {
            Told::Sent(_, m) => m.strip_prefix(&to_him).map(|end| (at, end.to_owned())),
            _ => None,
        });
        ours.filter(|(_, end)| is_it(end)).collect()
    };
    let heard = |from: usize, is_it: &dyn Fn(&str) -> bool| -> Option<usize> {
        let mut all = told.iter().enumerate().skip(from);
        all.find_map(|(at, t)| match t {
            Told::Heard(_, m) => m.strip_prefix(&to_us).filter(|end| is_it(end)).map(|_| at),
            _ => None,
        })
    };
    let is_r_report = |end: &str| end.strip_prefix('R').is_some_and(is_report);

    let first = &sent(0, &is_r_report)[0];
    let repeated = heard(first.0, &is_report).unwrap_or_else(|| {
        panic!("inconclusive: {call} did not repeat his report after a lost R+report: {told:?}")
    });
    let again = sent(repeated, &is_r_report);
    let again = again.first();
    assert_eq!(
        again.map(|(_, end)| end),
        Some(&first.1),
        "the same R+report goes again to {call}: {told:?}"
    );
    let rr73 = heard(repeated, &|end| end == "RR73").unwrap_or_else(|| {
        panic!("inconclusive: no RR73 of {call} was decoded: {told:?}");
    });
    assert!(
        !sent(rr73, &|end| end == "73").is_empty(),
        "73 goes to {call} at his RR73: {told:?}"
    );
    let logged = told.iter().filter(|t| **t == Told::Logged(call.into()));
    assert_eq!(logged.count(), 1, "{call} is logged once: {told:?}");

    let text = std::fs::read_to_string(log_file(&chosen.run.data_directory))
        .unwrap_or_else(|e| panic!("the shack log's file after {call}: {e}"));
    let records = adif_records(&text);
    let his = records
        .iter()
        .filter(|r| field(r, "call").is_some_and(|c| c.eq_ignore_ascii_case(call)));
    assert_eq!(his.count(), 1, "one record of {call}: {text}");
}

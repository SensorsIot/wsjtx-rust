//! TC-003-001: what the assembled program gives a page that opens after a change of the band or
//! OperatingMode ('CL-003-08', 'CL-057-03'): the program keeps a copy of what the StationUI shows,
//! and the copy has to change together with the band and the OperatingMode.

use std::sync::mpsc;

use wsjt_rust_settings::OperatingMode;
use wsjt_rust_settings::StationLetter::A;
use wsjt_rust_shack::UiChange;
use wsjt_rust_ui::{ActAnswer, StationItem, StationValue};

use crate::common::program::{taken, RadioSetup, Start, TestProgram, OTHER, PERIOD_MS};
use crate::common::TestFolder;

/// What a page that opens now is given of station A.
#[derive(Debug, Default)]
struct Opening {
    band: Option<String>,
    operating_mode: Option<OperatingMode>,
    /// The starts of the RankedLists.
    lists: Vec<i64>,
    /// The start and the content of each RankedMessage.
    messages: Vec<(i64, String)>,
    /// The decoded messages of Rx Frequency, whose RankedMessages stay at a change of the band.
    rows: usize,
}

fn opening(program: &TestProgram) -> Opening {
    let (changes, _coming) = mpsc::channel();
    let mut given = Opening::default();
    for change in program.uis.follow(changes) {
        match &*change {
            UiChange::StationValue(A, StationValue::Band(band)) => given.band = band.clone(),
            UiChange::StationValue(A, StationValue::OperatingMode(mode)) => {
                given.operating_mode = Some(*mode);
            }
            UiChange::StationItem(A, sourced) => match &sourced.item {
                StationItem::RankedList(list) => {
                    given.lists.push(list.period_decoded.period_start_ms);
                }
                StationItem::RankedMessage(ranked) => {
                    let message = &ranked.decoded_message;
                    given
                        .messages
                        .push((message.period_start_ms, message.content.clone()));
                }
                StationItem::DecodedMessage(_) => given.rows += 1,
                _ => {}
            },
            _ => {}
        }
    }
    given
}

/// A period with OTHER's CQ and an empty one after it have come on 20m in FT8; then the operator
/// makes the change. The first opening that has it is given no period of before.
///
/// The latest period is empty, so that ranking gives nothing again at the change: only the change
/// itself can renew the copy.
#[track_caller]
fn no_period_of_before(
    change: impl FnOnce(&TestProgram) -> ActAnswer,
    has_it: impl Fn(&Opening) -> bool,
) {
    let folder = TestFolder::new();
    let program = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    program.hears_cq(A);
    let heard = |given: &Opening| given.messages.first().map(|(start, _)| *start);
    program.run_until("the empty period after the CQ", |p| {
        let given = opening(p);
        heard(&given).is_some_and(|start| given.lists == [start, start + PERIOD_MS])
    });
    let before = opening(&program);
    let is_ready = before.messages.len() == 1
        && before.messages[0].1.contains(OTHER)
        && before.rows == 0
        && !has_it(&before);
    assert!(is_ready, "inconclusive: before the change {before:?}");

    let answer = change(&program);
    assert!(taken(&answer), "the change: {answer:?}");
    let mut after = Opening::default();
    program.run_until("an opening with the change", |p| {
        after = opening(p);
        has_it(&after)
    });
    assert!(
        after.lists.is_empty() && after.messages.is_empty(),
        "periods of before: {after:?}"
    );
}

// Factor: pushed=atOpening; from the requirement: a page opened after another band
// Proves: TC-003-001-E
#[test]
fn a_page_opened_after_another_band_is_given_no_period_of_the_old_one() {
    no_period_of_before(
        |program| program.choose_band(A, "40m"),
        |given| given.band.as_deref() == Some("40m"),
    );
}

/// The new source that begins with another OperatingMode renews the copy too.
// Factor: pushed=atOpening; from the requirement: a page opened after another mode
// Proves: TC-003-001-E
#[test]
fn a_page_opened_after_another_mode_is_given_no_period_of_the_old_one() {
    no_period_of_before(
        |program| program.set_mode(A, OperatingMode::Ft4),
        |given| given.operating_mode == Some(OperatingMode::Ft4),
    );
}

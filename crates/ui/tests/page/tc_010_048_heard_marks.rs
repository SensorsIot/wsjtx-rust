//! TC-010-048 'The marks come, name their reason and go with the spots' (CL-010-49), on the page.

use crate::prelude::fit::Window;
use crate::prelude::*;
use wsjt_rust_bandpicture::SpotReceiver;
use wsjt_rust_shacklog::DXCallGiven;
use wsjt_rust_ui::StationAct;

/// The messages of the period, in the order ranking gives them.
const JN37: &str = "CQ HB9AAA JN37";
const JN48: &str = "CQ DL1XYZ JN48";
const JN39: &str = "CQ DL5ABC JN39";
const JO30: &str = "CQ DL7AA JO30";
/// The first square east of the 180th meridian; RO91 is the last one west of it.
const AO01: &str = "CQ KL7AA AO01";
/// Without a square: its station sent none since the start.
const NO_SQUARE: &str = "HB9BLA K1ABC RR73";
/// Without a locator of its own: its station sent JN38 before.
const SENT_BEFORE: &str = "HB9BLA F5AAA 73";
const ROWS: [&str; 7] = [JN39, NO_SQUARE, JN37, AO01, JN48, SENT_BEFORE, JO30];

/// The shack time of the page, in seconds, when the tests begin.
const NOW: i64 = T0 / 1000 + 3;

const NEAR: Option<&str> = Some("surroundings");
const ITSELF: Option<&str> = Some("station");

/// A receiver that heard the station so many seconds ago.
fn heard(callsign: &str, square: Option<&str>, ago: i64, snr_db: Option<i32>) -> SpotReceiver {
    SpotReceiver {
        callsign: callsign.into(),
        grid_square: square.map(Into::into),
        spot_seconds: NOW - ago,
        snr_db,
    }
}

fn give_receivers(page: &mut Page, receivers: Vec<SpotReceiver>) {
    page.station(A, vec![StationValue::HeardByReceivers(receivers)]);
    page.settle();
}

/// The base page in this window with the period of ROWS.
fn with_rows(window: Window) -> Page {
    let mut page = window.open();
    let messages = (1..)
        .zip(ROWS)
        .map(|(number, content)| {
            let mut message = ranked(number, content, T0);
            message.rank = Some(number);
            if content == SENT_BEFORE {
                message.grid_square = Some("JN38".into());
            }
            message
        })
        .collect();
    for item in period(T0, messages) {
        page.item(A, item);
    }
    page
}

fn row(content: &str) -> String {
    let at = ROWS.iter().position(|row| *row == content);
    let number = at.expect("one of the rows") + 1;
    a(&format!(
        "{} {}[data-message=\"{number}\"]",
        part("band_activity"),
        rows_of("received")
    ))
}

/// The place of the mark in the row of this message.
fn mark(content: &str) -> String {
    format!("{} [data-column=\"heard_mark\"]", row(content))
}

/// These rows have these marks and every other row has none; all rows stand in the order of ranking.
#[track_caller]
fn assert_marks(page: &mut Page, expected: &[(&str, Option<&str>)], when: &str) {
    for content in ROWS {
        let wanted = expected
            .iter()
            .find(|(marked, _)| *marked == content)
            .and_then(|(_, kind)| *kind);
        assert!(page.exists(&mark(content)), "{content} has the column");
        assert_eq!(
            page.attr(&mark(content), "data-heard").as_deref(),
            wanted,
            "{when}: the mark of {content}; a wrong one sends the operator the wrong way"
        );
        assert_eq!(
            page.help(&mark(content))
                .is_some_and(|reason| !reason.is_empty()),
            wanted.is_some(),
            "{when}: {content} says why exactly while it has a mark"
        );
    }
    let messages = a(&format!(
        "{} {} [data-column=\"message\"]",
        part("band_activity"),
        rows_of("received")
    ));
    assert_eq!(
        page.texts(&messages),
        ROWS,
        "{when}: the marks change nothing in the order of the rows"
    );
}

/// The reason of a mark on the pointer.
#[track_caller]
fn reason(page: &mut Page, content: &str) -> String {
    page.help(&mark(content)).expect("the mark says why")
}

/// The operator looks for the direction in which the band is open for his own signal. The marks show him
/// the stations near a receiver that heard him, and go when that is no longer so.
// Proves: TC-010-048
#[test]
fn the_rows_near_a_receiver_are_marked_with_the_reason_until_its_spot_goes() {
    let mut page = with_rows(Window::Wide);
    assert_marks(&mut page, &[], "nobody has heard the station");

    let receivers = vec![heard("HB9ZZZ", Some("JN37"), 60, Some(-12))];
    give_receivers(&mut page, receivers);
    let near = [(JN37, NEAR), (JN48, NEAR), (SENT_BEFORE, NEAR)];
    assert_marks(&mut page, &near, "heard in JN37");

    let receivers = vec![heard("DL0AA", Some("JN39"), 60, Some(-12))];
    give_receivers(&mut page, receivers);
    let near = [
        (JN39, NEAR),
        (JN48, NEAR),
        (JO30, NEAR),
        (SENT_BEFORE, NEAR),
    ];
    assert_marks(&mut page, &near, "heard in JN39, below JO30");

    let receivers = vec![heard("UA0AA", Some("RO91"), 60, Some(-12))];
    give_receivers(&mut page, receivers);
    let near = [(AO01, NEAR)];
    assert_marks(&mut page, &near, "heard just beyond the 180th meridian");

    // Two of the rows' stations heard the station themselves, one of them without a square; the third
    // receiver has none and is no station of a row.
    let receivers = vec![
        heard("DL1XYZ", Some("JN48"), 20, Some(-9)),
        heard("K1ABC", None, 130, None),
        heard("G4XYZ", None, 60, Some(-1)),
    ];
    give_receivers(&mut page, receivers);
    let marks = [
        (JN37, NEAR),
        (JN48, ITSELF),
        (JN39, NEAR),
        (SENT_BEFORE, NEAR),
        (NO_SQUARE, ITSELF),
    ];
    assert_marks(&mut page, &marks, "heard by stations of the rows");
    let own = reason(&mut page, JN48);
    assert!(
        own.starts_with("Hears us") && own.contains("-9 dB") && own.contains("0 min ago"),
        "the SNR and the age of the station's own spot: {own}"
    );
    let own = reason(&mut page, NO_SQUARE);
    assert!(
        own.starts_with("Hears us") && !own.contains("dB") && own.contains("2 min ago"),
        "no SNR where the spot has none: {own}"
    );

    // Three around JN37; the newest spot is not the best one, and the one in JO62 is far away.
    let around = vec![
        heard("HB9ZZZ", Some("JN37"), 300, Some(-12)),
        heard("DL8AA", Some("JN48"), 200, Some(-15)),
        heard("F1AAA", Some("JN26"), 400, None),
        heard("DL9BB", Some("JO62"), 10, Some(3)),
    ];
    give_receivers(&mut page, around.clone());
    assert_eq!(
        reason(&mut page, JN37),
        "Around JN37: heard by 3, best -12 dB, 3 min ago",
        "the operator judges by the count, the best SNR and the age of the newest spot"
    );
    // The age goes on with the shack time, by whole minutes.
    page.tick((NOW + 39) * 1000);
    assert!(reason(&mut page, JN37).ends_with("3 min ago"));
    page.tick((NOW + 40) * 1000);
    assert!(
        reason(&mut page, JN37).ends_with("4 min ago"),
        "an age that stands still would make an old spot look fresh"
    );

    // The spots go one by one as they grow too old, on rows that stay as they are.
    give_receivers(&mut page, around[1..2].to_vec());
    let near = [
        (JN37, NEAR),
        (JN48, NEAR),
        (JN39, NEAR),
        (SENT_BEFORE, NEAR),
    ];
    assert_marks(&mut page, &near, "DL8AA alone still counts");
    assert_eq!(
        reason(&mut page, JN37),
        "Around JN37: heard by 1, best -15 dB, 4 min ago"
    );
    give_receivers(&mut page, Vec::new());
    assert_marks(&mut page, &[], "no spot counts any more");
}

/// The text beside a mark that was clicked or tapped; none while it does not show.
fn reason_shown(page: &mut Page) -> Option<String> {
    let place = a(&line("heard_reason"));
    if page.visible(&place) {
        page.text(&place)
    } else {
        None
    }
}

/// The one act of the page gives the DX call of the row: what a tap on the row does.
#[track_caller]
fn assert_dx_call(page: &mut Page, callsign: &str) {
    let expected = StationAct::DxCallGiven(DXCallGiven {
        station_letter: "A".into(),
        callsign: callsign.into(),
    });
    assert_eq!(
        page.one_post().station_act(),
        expected,
        "a tap on the mark still does what a tap on its row does"
    );
}

/// On a phone no pointer shows the reason, so a tap must; and the tap on the mark is one on the row, or
/// the operator misses the station he meant.
// Proves: TC-010-048
#[test]
fn a_tap_on_the_mark_shows_its_reason_until_the_next_press_and_gives_the_dx_call() {
    let mut page = with_rows(Window::Phone);
    give_receivers(
        &mut page,
        vec![heard("HB9ZZZ", Some("JN37"), 60, Some(-12))],
    );
    assert_eq!(reason_shown(&mut page), None, "nothing before the tap");
    page.eval(&format!(
        "__wsjtRust.one({}).scrollIntoView({{ block: 'center' }})",
        quoted(&row(JN37))
    ));
    page.settle();
    let tap = |page: &mut Page, place_of: &str| {
        let [left, top, right, bottom] = place(page, place_of);
        page.tap_at((left + right) / 2.0, (top + bottom) / 2.0);
    };
    tap(&mut page, &mark(JN37));
    assert_eq!(
        reason_shown(&mut page).as_deref(),
        Some("Around JN37: heard by 1, best -12 dB, 1 min ago"),
        "the tap says why the row is marked"
    );
    let [left, top, right, bottom] = place(&mut page, &a(&line("heard_reason")));
    let (width, height) = Window::Phone.size();
    assert!(
        left >= 0.0 && top >= 0.0 && right <= f64::from(width) && bottom <= f64::from(height),
        "the reason stands in the window: {left} {top} {right} {bottom}"
    );
    assert_dx_call(&mut page, "HB9AAA");

    // Beside the rows: a second tap on them could count as a double tap, by the time between the two.
    let header = a(&format!("{} {}", part("band_activity"), line("header")));
    tap(&mut page, &header);
    assert_eq!(reason_shown(&mut page), None, "gone at the next press");

    tap(&mut page, &mark(JN37));
    assert!(reason_shown(&mut page).is_some());
    give_receivers(&mut page, Vec::new());
    assert_eq!(
        reason_shown(&mut page),
        None,
        "no reason stays for a mark that is gone"
    );
}

//! TC-057-004 'The latest even and odd periods' (CL-057-03, CL-113-01), in Band Activity.

use crate::prelude::*;
use wsjt_rust_qso::{FoxCheckResult, FoxVerificationResult};
use wsjt_rust_radiocontroller::AudioCondition;
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_settings::Activity;
use wsjt_rust_ui::StationItem;

/// The rows of Band Activity, of any kind.
fn rows() -> String {
    a(&format!("{} [data-row]", part("band_activity")))
}

/// The texts of the messages of Band Activity, top first.
fn messages(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} [data-row] [data-column=\"message\"]",
        part("band_activity")
    )))
}

/// One CQ of a period, its callsign naming the period.
fn cq(number: u32, call: &str, start: i64) -> RankedMessage {
    ranked(number, &format!("CQ {call} FN42"), start)
}

/// The page given these periods one after the other.
fn periods(values: Vec<StationValue>, given: Vec<Vec<SourcedItem>>) -> Page {
    let mut page = open(values);
    for items in given {
        for item in items {
            page.item(A, item);
        }
    }
    page
}

/// The base run: an even period, then an odd one: the odd on top, the even below a divider with
/// its UTC. In a window of exactly minWidthPx by minHeightPx, the four parts stand side by side
/// and Band Activity, given more, shows at least 25 rows without scrolling.
// Proves: TC-057-004-P, TC-057-004-E
#[test]
fn the_latest_period_stands_on_top_and_the_other_parity_below_its_divider() {
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1EVN", T0)]),
            period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]),
        ],
    );
    assert_eq!(messages(&mut page), vec!["CQ K1ODD FN42", "CQ K1EVN FN42"]);
    let divider = a(&line("divider"));
    let text = page.shown_text(&divider);
    assert!(text.contains(&utc(T0)), "the divider with its UTC: {text}");
    let [_, top, _, bottom] = place(&mut page, &divider);
    let latest = place(&mut page, &message_row(2));
    let other = place(&mut page, &message_row(1));
    assert!(
        latest[3] <= top + 0.5,
        "the latest period above the divider"
    );
    assert!(other[1] + 0.5 >= bottom, "the other parity below it");
    let latest_parity = page.attr(&message_row(2), "data-period");
    let other_parity = page.attr(&message_row(1), "data-period");
    assert!(latest_parity.is_some() && other_parity.is_some());
    assert_ne!(latest_parity, other_parity, "two parities");
    let mut full = many_rows(layout::min_height_px());
    assert_eq!(full.attr("body", "data-layout").as_deref(), Some("wide"));
    assert_eq!(full.eval("__wsjtRust.scrollsDown()"), Json::Bool(false));
    let shown = rows_shown_whole(&mut full);
    assert!(
        shown >= LEAST_ROWS,
        "{shown} rows shown, at least {LEAST_ROWS}"
    );
}

/// The rows Band Activity shows at least, at the default text size ('CL-113-01').
const LEAST_ROWS: usize = 25;

/// Band Activity given 60 messages of one period, in a window of this height and the least wide.
fn many_rows(height: u32) -> Page {
    let many: Vec<RankedMessage> = (1..=60)
        .map(|n| {
            let mut m = cq(n, &format!("K{n}AA"), T0);
            m.rank = Some(n);
            m
        })
        .collect();
    Page::open(
        Opening::new(shack_base(), station_base(A))
            .items(period(T0, many))
            .sized(layout::min_width_px(), height),
    )
}

/// The received rows of Band Activity shown whole, with Band Activity at the top of its own
/// scrolling and the page scrolled, where it scrolls, until Band Activity's top is at the top of
/// the window: rows inside every box that clips them up to Band Activity, and inside the window.
fn rows_shown_whole(page: &mut Page) -> usize {
    let shown = page.eval(&format!(
        "(() => {{ const part = __wsjtRust.one({}); const first = part.querySelector('[data-row]'); \
         for (let e = first.parentElement; e && e !== part.parentElement; e = e.parentElement) \
           e.scrollTop = 0; \
         window.scrollTo(0, window.scrollY + part.getBoundingClientRect().top); \
         let top = 0, bottom = window.innerHeight; \
         for (let e = first.parentElement; e && e !== part.parentElement; e = e.parentElement) {{ \
           if (getComputedStyle(e).overflowY !== 'visible') {{ \
             const b = e.getBoundingClientRect(); \
             top = Math.max(top, b.top + e.clientTop); \
             bottom = Math.min(bottom, b.top + e.clientTop + e.clientHeight); }} }} \
         return [...part.querySelectorAll({})].filter((r) => {{ \
           const b = r.getBoundingClientRect(); \
           return b.height > 0 && b.top >= top - 0.5 && b.bottom <= bottom + 0.5; }}).length; }})()",
        quoted(&a(&part("band_activity"))),
        quoted(&rows_of("received"))
    ));
    match shown {
        Json::Number(n) => n.parse().expect("a count"),
        other => panic!("a count: {}", other.text()),
    }
}

// Proves: TC-057-004-E
// Factor: windowHeight=belowMinHeight
#[test]
fn a_window_one_pixel_lower_stacks_the_parts_and_band_activity_keeps_25_rows() {
    let mut page = many_rows(layout::min_height_px() - 1);
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("stacked"));
    let shown = rows_shown_whole(&mut page);
    assert!(
        shown >= LEAST_ROWS,
        "{shown} rows shown, at least {LEAST_ROWS}"
    );
}

/// The received row of Band Activity of this message number.
fn message_row(number: u32) -> String {
    format!(
        "{} {}[data-message=\"{number}\"]",
        a(&part("band_activity")),
        rows_of("received")
    )
}

// Proves: TC-057-004-P
// Factor: next=sameParity
#[test]
fn a_period_of_the_same_parity_takes_the_place_of_the_older() {
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1OLD", T0)]),
            period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]),
            period(T0 + 30_000, vec![cq(3, "K1NEW", T0 + 30_000)]),
        ],
    );
    assert_eq!(messages(&mut page), vec!["CQ K1NEW FN42", "CQ K1ODD FN42"]);
}

/// A period this station transmitted in.
fn transmitted(start: i64) -> Vec<SourcedItem> {
    let mut list = ranked_list(start, Vec::new());
    list.period_decoded.transmit_period = true;
    vec![sourced(StationItem::RankedList(Box::new(list)))]
}

// Proves: TC-057-004-P
// Factor: next=transmitted
#[test]
fn a_transmit_period_shows_its_tx_row_and_header_until_the_next_period() {
    let start = T0 + 15_000;
    let mut page = periods(
        station_base(A),
        vec![period(T0, vec![cq(1, "K1EVN", T0)]), transmitted(start)],
    );
    let tx_row = a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("tx_period")
    ));
    assert_eq!(
        page.shown_text(&tx_row),
        format!("Tx {} · this station transmitted · no decode", utc(start))
    );
    assert_eq!(
        page.shown_text(&a(&line("header"))),
        format!(
            "Tx · FT8 period {} UTC · this station transmitted, no decode",
            utc(start)
        )
    );
    assert!(
        messages(&mut page).contains(&"CQ K1EVN FN42".to_owned()),
        "the period below stays"
    );
    assert!(!page
        .shown_text(&a(&part("band_activity")))
        .contains("No stations decoded"));
    for item in period(T0 + 30_000, vec![cq(2, "K1NEW", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert!(!page.exists(&tx_row), "the Tx row goes at the next period");
}

// Proves: TC-057-004-P
// Factor: next=late
#[test]
fn a_period_decoded_late_shows_decoding_fell_behind_until_one_in_time() {
    let mut late = ranked_list(T0, vec![cq(1, "K1LTE", T0)]);
    late.period_decoded.decoded_late = true;
    let mut items = vec![sourced(StationItem::RankedMessage(Box::new(cq(
        1, "K1LTE", T0,
    ))))];
    items.push(sourced(StationItem::RankedList(Box::new(late))));
    let mut page = periods(station_base(A), vec![items]);
    assert_eq!(page.shown_text(&a(&line("late"))), "Decoding fell behind");
    for item in period(T0 + 15_000, vec![cq(2, "K1ONT", T0 + 15_000)]) {
        page.item(A, item);
    }
    assert!(
        page.text(&a(&line("late"))).unwrap_or_default().is_empty(),
        "gone at a period decoded in time"
    );
}

// Proves: TC-057-004-P
// Factor: erased=true
#[test]
fn after_erase_only_the_periods_that_come_after_show() {
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1EVN", T0)]),
            period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]),
        ],
    );
    page.double_click(&a(&control("erase")));
    assert_eq!(page.count(&rows()), 0);
    for item in period(T0 + 30_000, vec![cq(3, "K1NEW", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert_eq!(messages(&mut page), vec!["CQ K1NEW FN42"]);
}

// Proves: TC-057-004-P
// Factor: source=bandOrOperatingMode
#[test]
fn a_new_band_begins_an_empty_band_activity() {
    let mut page = periods(station_base(A), vec![period(T0, vec![cq(1, "K1EVN", T0)])]);
    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    page.settle();
    assert_eq!(page.count(&rows()), 0);
}

/// The station goes to another working frequency of its band: the periods shown stay, a row of them
/// acts as every row does, and they go as the next periods come.
// Proves: TC-057-004-E
#[test]
fn another_dial_on_the_same_band_leaves_the_periods_until_the_next_come() {
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1EVN", T0)]),
            period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]),
        ],
    );
    page.station(A, dial_on_the_same_band());
    page.settle();
    let dial = page.shown_text(&a(&value("actual_dial_frequency")));
    assert!(dial.contains("14.090000"), "the new dial shows: {dial}");
    assert_eq!(messages(&mut page), vec!["CQ K1ODD FN42", "CQ K1EVN FN42"]);
    page.click(&message_row(1));
    let post = page.one_post();
    assert_eq!(post.name, "dx_call_given");
    assert_eq!(body_text(&post, "callsign").as_deref(), Some("K1EVN"));
    for item in period(T0 + 30_000, vec![cq(3, "K1NEW", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert_eq!(messages(&mut page), vec!["CQ K1NEW FN42", "CQ K1ODD FN42"]);
}

/// The items of a period split: its RankedMessages, and its RankedList.
fn split(mut items: Vec<SourcedItem>) -> (Vec<SourcedItem>, SourcedItem) {
    let list = items.pop().expect("the RankedList of the period");
    (items, list)
}

/// Erase comes after the period's RankedMessages and before its RankedList: the period shows at
/// its RankedList, and nothing of the periods before Erase.
// Proves: TC-057-004-P
// Factor: next=listAfterErase, erased=true
#[test]
fn a_period_whose_ranked_list_comes_after_erase_shows() {
    let mut page = periods(station_base(A), vec![period(T0, vec![cq(1, "K1EVN", T0)])]);
    let (come, list) = split(period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]));
    for item in come {
        page.item(A, item);
    }
    page.double_click(&a(&control("erase")));
    page.settle();
    assert_eq!(page.count(&rows()), 0, "erased");
    page.item(A, list);
    assert_eq!(messages(&mut page), vec!["CQ K1ODD FN42"]);
}

/// The band changes after the period's RankedMessages and before its RankedList: the period does
/// not show; the next period does.
// Proves: TC-057-004-P
// Factor: next=listAfterSourceChange, source=bandOrOperatingMode
#[test]
fn a_period_whose_ranked_list_comes_after_a_new_band_does_not_show() {
    let mut page = periods(station_base(A), vec![period(T0, vec![cq(1, "K1EVN", T0)])]);
    let (come, list) = split(period(T0 + 15_000, vec![cq(2, "K1OLD", T0 + 15_000)]));
    for item in come {
        page.item(A, item);
    }
    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    page.settle();
    page.item(A, list);
    assert_eq!(page.count(&rows()), 0, "the period of the old band");
    for item in period(T0 + 30_000, vec![cq(3, "K1NEW", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert_eq!(
        messages(&mut page),
        vec!["CQ K1NEW FN42"],
        "the next period"
    );
}

// Proves: TC-057-004-P
// Factor: source=afterLoss
#[test]
fn a_loss_of_the_slice_audio_leaves_the_periods_shown() {
    let mut page = periods(station_base(A), vec![period(T0, vec![cq(1, "K1EVN", T0)])]);
    page.station(
        A,
        vec![
            StationValue::AudioCondition(AudioCondition::AudioMissing),
            StationValue::ReceiveReady(false),
        ],
    );
    page.settle();
    assert_eq!(messages(&mut page), vec!["CQ K1EVN FN42"]);
}

// Proves: TC-057-004-P
// Factor: scrolled=true
#[test]
fn band_activity_jumps_to_the_top_at_a_new_period_wherever_it_was_scrolled() {
    let many: Vec<RankedMessage> = (1..=60)
        .map(|n| {
            let mut m = cq(n, &format!("K{n}AA"), T0);
            m.rank = Some(n);
            m
        })
        .collect();
    let mut page = periods(station_base(A), vec![period(T0, many)]);
    let list = a(&part("band_activity"));
    // How far the best-ranked row stands above the top of Band Activity: 0 at the top.
    let first = |page: &mut Page, number: u32| {
        let row = place(page, &message_row(number));
        let box_ = place(page, &list);
        box_[1] - row[1]
    };
    page.wheel(&format!("{list} [data-row]"), 400.0, 0);
    let scrolled = first(&mut page, 1);
    assert!(scrolled > 0.0, "the operator scrolled it");
    page.advance(5_000);
    assert_eq!(
        first(&mut page, 1),
        scrolled,
        "between two periods it stays where he scrolled it"
    );
    for item in period(T0 + 15_000, vec![cq(61, "K1ODD", T0 + 15_000)]) {
        page.item(A, item);
    }
    assert!(first(&mut page, 61) <= 0.5, "at the top at the new period");
}

/// A RankedList of the period that starts then, without its RankedMessages before it.
fn list_again(start: i64, messages: Vec<RankedMessage>) -> SourcedItem {
    sourced(StationItem::RankedList(Box::new(ranked_list(
        start, messages,
    ))))
}

/// The list given again is that of the period on top or of the one below it: the rows take its
/// order, the other period stays, and the list stays where the operator scrolled it.
// Proves: TC-057-004-P
// Factor: next=listGivenAgain, scrolled=true
#[test]
fn a_list_given_again_in_another_order_orders_its_rows_and_moves_nothing_else() {
    let many = |start: i64, first: u32| -> Vec<RankedMessage> {
        (0..40)
            .map(|n| {
                let mut m = cq(first + n, &format!("K{}AA", first + n), start);
                m.rank = Some(n + 1);
                m
            })
            .collect()
    };
    let turned = |mut messages: Vec<RankedMessage>| {
        messages.reverse();
        for (n, m) in messages.iter_mut().enumerate() {
            m.rank = Some(n as u32 + 1);
        }
        messages
    };
    let texts = |messages: &[RankedMessage]| -> Vec<String> {
        let of = |m: &RankedMessage| m.decoded_message.content.clone();
        messages.iter().map(of).collect()
    };
    let (below, top) = (many(T0, 1), many(T0 + 15_000, 41));
    let mut page = periods(
        station_base(A),
        vec![period(T0, below.clone()), period(T0 + 15_000, top.clone())],
    );
    let both = [texts(&top), texts(&below)].concat();
    assert_eq!(messages(&mut page), both);
    let list = a(&part("band_activity"));
    page.wheel(&format!("{list} [data-row]"), 400.0, 0);
    let scrolled = |page: &mut Page| {
        let header = place(page, &a(&line("divider")));
        place(page, &list)[1] - header[1]
    };
    let before = scrolled(&mut page);
    let first = place(&mut page, &message_row(41))[1];
    assert!(first < place(&mut page, &list)[1], "he scrolled it");

    let (below_again, top_again) = (turned(below), turned(top.clone()));
    page.item(A, list_again(T0 + 15_000, top_again.clone()));
    assert_eq!(
        messages(&mut page),
        [texts(&top_again), both[40..].to_vec()].concat()
    );
    assert_eq!(scrolled(&mut page), before, "it stays where he scrolled it");

    page.item(A, list_again(T0, below_again.clone()));
    assert_eq!(
        messages(&mut page),
        [texts(&top_again), texts(&below_again)].concat()
    );
    assert_eq!(scrolled(&mut page), before, "it stays where he scrolled it");
}

/// The BrowserPage is the one the period came to: the rows stay, of the period on top and of the
/// one below.
// Proves: TC-057-004-P
// Factor: next=listGivenAgainEmpty
#[test]
fn a_list_given_again_without_a_message_leaves_the_rows_of_an_open_page() {
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1EVN", T0)]),
            period(T0 + 15_000, vec![cq(2, "K1ODD", T0 + 15_000)]),
        ],
    );
    let shown = vec!["CQ K1ODD FN42", "CQ K1EVN FN42"];
    assert_eq!(messages(&mut page), shown);
    for start in [T0 + 15_000, T0] {
        page.item(A, list_again(start, Vec::new()));
        assert_eq!(messages(&mut page), shown);
        let text = page.shown_text(&a(&part("band_activity")));
        assert!(!text.contains("No stations decoded"), "{text}");
    }
    // The first list of a period without a message is said so.
    page.item(A, list_again(T0 + 30_000, Vec::new()));
    let text = page.shown_text(&a(&part("band_activity")));
    assert!(text.contains("No stations decoded"), "{text}");
}

/// A page opened after the empty RankedList of each period begins with their rows, as the real
/// StationUI gives them; the list of the period on top came so after a NewSource. The same empty
/// list once more leaves them.
// Proves: TC-057-004-E
// Factor: next=listGivenAgainEmpty; the page opened later, from the requirement
#[test]
fn a_page_opened_after_an_empty_list_given_again_begins_with_the_rows() {
    let mut ui = quiet_station_ui(station_base(A));
    let odd = T0 + 15_000;
    for (start, call) in [(T0, "K1EVN"), (odd, "K1ODD")] {
        for item in period(start, vec![cq(1 + (start - T0) as u32, call, start)]) {
            ui.item(item.item);
        }
    }
    ui.item(list_again(T0, Vec::new()).item);
    ui.new_source();
    ui.item(list_again(odd, Vec::new()).item);
    let given = ui.shown().1.into_iter().cloned().collect();
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(given));
    let assert_rows = |page: &mut Page| {
        assert_eq!(messages(page), ["CQ K1ODD FN42", "CQ K1EVN FN42"]);
        let text = page.shown_text(&a(&part("band_activity")));
        assert!(!text.contains("No stations decoded"), "{text}");
    };
    assert_rows(&mut page);
    let of_the_new_source = SourcedItem {
        source: Some(2),
        ..list_again(odd, Vec::new())
    };
    page.item(A, of_the_new_source);
    assert_rows(&mut page);
}

/// The period of a later source waits for its RankedList while one of an earlier source with the same
/// start is shown. The empty RankedList is of the one that waits, which so comes.
// Factor: base; from the requirement: an empty list of a new source
// Proves: TC-057-004-E
#[test]
fn an_empty_list_of_a_source_whose_message_has_come_is_a_new_period() {
    let of_later_source = |item: SourcedItem| SourcedItem {
        source: Some(2),
        ..item
    };
    let mut page = periods(station_base(A), vec![period(T0, vec![cq(1, "K1OLD", T0)])]);
    let (come, _) = split(period(T0, vec![cq(1, "K1NEW", T0)]));
    for item in come {
        page.item(A, of_later_source(item));
    }
    assert_eq!(messages(&mut page), vec!["CQ K1OLD FN42"], "it waits");
    page.item(A, of_later_source(list_again(T0, Vec::new())));
    assert_eq!(messages(&mut page), Vec::<String>::new());
    let text = page.shown_text(&a(&part("band_activity")));
    assert!(text.contains("No stations decoded"), "{text}");
}

/// A period erased stays hidden, whether its list comes again with its messages or without one.
// Proves: TC-057-004-P
// Factor: next=listGivenAgainAfterErase, erased=true
#[test]
fn a_list_given_again_after_erase_leaves_band_activity_empty() {
    let top = vec![cq(2, "K1ODD", T0 + 15_000)];
    let mut page = periods(
        station_base(A),
        vec![
            period(T0, vec![cq(1, "K1EVN", T0)]),
            period(T0 + 15_000, top.clone()),
        ],
    );
    page.double_click(&a(&control("erase")));
    page.settle();
    assert_eq!(page.count(&rows()), 0, "erased");
    for messages in [top, Vec::new()] {
        page.item(A, list_again(T0 + 15_000, messages));
        assert_eq!(page.count(&rows()), 0);
        let text = page.shown_text(&a(&part("band_activity")));
        assert!(!text.contains("No stations decoded"), "{text}");
    }
    for item in period(T0 + 30_000, vec![cq(3, "K1NEW", T0 + 30_000)]) {
        page.item(A, item);
    }
    assert_eq!(
        messages(&mut page),
        vec!["CQ K1NEW FN42"],
        "the next period"
    );
}

/// A period hidden by a new band stays hidden, too.
// Proves: TC-057-004-N
// Factor: next=listGivenAgain, source=bandOrOperatingMode
#[test]
fn a_list_given_again_after_a_new_band_leaves_band_activity_empty() {
    let old = vec![cq(1, "K1EVN", T0)];
    let mut page = periods(station_base(A), vec![period(T0, old.clone())]);
    page.station(A, vec![StationValue::Band(Some("40m".into()))]);
    page.settle();
    assert_eq!(page.count(&rows()), 0, "hidden");
    page.item(A, list_again(T0, old));
    assert_eq!(page.count(&rows()), 0);
}

/// The BrowserPage is opened after the change of the band, so it saw neither the period nor the
/// change: only the mark hidden tells it. The RankedList comes again with its RankedMessages, then
/// without one, as after a loss of the slice audio, and as that of a transmit period.
// Proves: TC-057-004-P
// Factor: next=listGivenAgainToLaterPage, source=bandOrOperatingMode
#[test]
fn a_page_opened_after_a_new_band_does_not_show_the_hidden_period_given_again() {
    let old = vec![cq(1, "K1OLD", T0)];
    let mut page = open(base_with(StationValue::Band(Some("40m".into()))));
    let (messages_again, _) = split(period(T0, old.clone()));
    for item in messages_again {
        page.item(A, item);
    }
    let mut transmitted = ranked_list(T0, Vec::new());
    transmitted.period_decoded.transmit_period = true;
    for (what, list) in [
        ("with its RankedMessages", ranked_list(T0, old)),
        ("without a RankedMessage", ranked_list(T0, Vec::new())),
        ("of a transmit period", transmitted),
    ] {
        page.item(A, of_hidden_period(list));
        assert_eq!(page.count(&rows()), 0, "{what}");
        let empty = page.shown_text(&a(&format!("{} [data-empty]", part("band_activity"))));
        assert_eq!(empty, "Listening for FT8", "{what}");
        let text = page.shown_text(&a(&part("band_activity")));
        assert!(!text.contains("No stations decoded"), "{what}: {text}");
    }
    for item in period(T0 + 15_000, vec![cq(2, "K1NEW", T0 + 15_000)]) {
        page.item(A, item);
    }
    assert_eq!(
        messages(&mut page),
        vec!["CQ K1NEW FN42"],
        "the next period alone"
    );
}

/// Hound in force, with these results of the Fox verifier, and the period of the code's message.
fn hound(results: Vec<FoxVerificationResult>) -> Page {
    let values = with_station(
        base_with(StationValue::ActivityInForce(Activity::Hound)),
        StationValue::FoxVerificationResult(results),
    );
    let shack = with_shack(shack_base(), display_with(|d| d.show_fox_codes = true));
    let mut message = ranked(1, "KH7Z.920749", T0);
    message.decoded_message.frequency_hz = 750.0;
    let other = {
        let mut m = cq(2, "K1EVN", T0);
        m.rank = Some(2);
        m
    };
    Page::open(Opening::new(shack, values).items(period(T0, vec![message, other])))
}

fn result(result: FoxCheckResult, call: &str) -> FoxVerificationResult {
    FoxVerificationResult {
        result,
        fox_callsign: call.into(),
        period_start_ms: T0,
        offset_hz: 750,
    }
}

fn fox_rows(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} {} [data-column=\"message\"]",
        part("band_activity"),
        rows_of("fox_result")
    )))
}

// Proves: TC-057-004-P
// Factor: foxCode=verified
#[test]
fn a_verified_fox_shows_one_row_last_in_its_period() {
    let mut page = hound(vec![result(FoxCheckResult::Verified, "KH7Z")]);
    assert_eq!(fox_rows(&mut page), vec!["KH7Z verified"]);
    let all = messages(&mut page);
    assert_eq!(
        all.last().map(String::as_str),
        Some("KH7Z verified"),
        "last: {all:?}"
    );
    let row = a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("fox_result")
    ));
    assert_eq!(
        page.text(&format!("{row} [data-column=\"freq\"]"))
            .as_deref(),
        Some("750")
    );
    assert_eq!(page.attr(&row, "data-highlight"), None, "no colour");
    page.double_click(&row);
    page.assert_no_post();
}

// Proves: TC-057-004-P
// Factor: foxCode=invalid
#[test]
fn an_invalid_fox_shows_one_row_invalid() {
    let mut page = hound(vec![result(FoxCheckResult::Invalid, "KH7Z")]);
    assert_eq!(fox_rows(&mut page), vec!["KH7Z invalid"]);
}

// Proves: TC-057-004-P
// Factor: foxCode=twoResults
#[test]
fn two_results_of_one_period_stand_in_the_order_they_came() {
    let mut page = hound(vec![
        result(FoxCheckResult::Invalid, "KH7Z"),
        result(FoxCheckResult::Verified, "KH1"),
    ]);
    assert_eq!(fox_rows(&mut page), vec!["KH7Z invalid", "KH1 verified"]);
}

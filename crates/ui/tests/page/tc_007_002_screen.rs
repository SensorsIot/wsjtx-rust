//! TC-007-002 'The operating screen and its readinesses' (CL-010-16, CL-010-07), on the page.

use crate::prelude::*;
use wsjt_rust_qso::{StartRefusal, StartRefused};
use wsjt_rust_radiocontroller::{BandRefusal, ChooseBand, HaltCause};
use wsjt_rust_receive::ReceiveNotReady;
use wsjt_rust_settings::{OperatingMode, Theme};
use wsjt_rust_ui::{AnswerItem, StationAct, StationItem, StationValueName, TransmitCondition};

/// The four parts stand where CL-010-16 puts them: the waterfall across the top, Band Activity
/// below it with Rx Frequency to its right, the controls below the two lists.
fn assert_wide_places(page: &mut Page) {
    let ui = place(page, "[data-ui=\"station\"][data-station=\"A\"]");
    let waterfall = place(page, &a(&part("waterfall")));
    let band = place(page, &a(&part("band_activity")));
    let rx = place(page, &a(&part("rx_frequency")));
    let controls = place(page, &a(&part("controls")));
    assert!(
        waterfall[3] <= band[1] + 0.5,
        "the waterfall above Band Activity"
    );
    assert!(
        waterfall[3] <= rx[1] + 0.5,
        "the waterfall above Rx Frequency"
    );
    assert!(
        waterfall[2] - waterfall[0] >= 0.9 * (ui[2] - ui[0]),
        "the waterfall across the width"
    );
    assert!(
        band[2] <= rx[0] + 0.5,
        "Rx Frequency to the right of Band Activity"
    );
    assert!(
        controls[1] + 0.5 >= band[3].max(rx[3]),
        "the controls below the lists"
    );
}

/// The base run, in a window exactly of ScreenLayout's least wide size: the four parts in their
/// places without scrolling, the tab label of Tx on, the theme dark.
// Proves: TC-007-002-P, TC-007-002-E
#[test]
fn a_wide_window_shows_the_four_parts_in_their_places_without_scrolling() {
    let mut page = open_base();
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("wide"));
    assert_wide_places(&mut page);
    assert_eq!(page.eval("__wsjtRust.scrollsDown()"), Json::Bool(false));
    assert_eq!(page.eval("__wsjtRust.scrollsSideways()"), Json::Bool(false));
    let on = page.word("TX_LINE", "on");
    assert_eq!(
        page.shown_text(&format!("{}[data-station=\"A\"]", control("tab"))),
        format!("A · 20m · {on}")
    );
    assert_eq!(page.attr("body", "data-theme").as_deref(), Some("dark"));
    assert!(!page.visible(&a(&line("not_ready"))), "receive is ready");
}

// Proves: TC-007-002-P
// Factor: window=narrow
#[test]
fn a_window_of_a_phone_stacks_the_parts_and_never_scrolls_sideways() {
    let opening = Opening::new(shack_base(), station_base(A))
        .sized(layout::phone_width_px(), layout::min_height_px());
    let mut page = Page::open(opening);
    assert_stacked(&mut page);
}

/// The parts stack: Rx Frequency below Band Activity, and the page scrolls up and down, never
/// sideways.
#[track_caller]
fn assert_stacked(page: &mut Page) {
    assert_eq!(page.attr("body", "data-layout").as_deref(), Some("stacked"));
    let band = place(page, &a(&part("band_activity")));
    let rx = place(page, &a(&part("rx_frequency")));
    assert!(rx[1] + 0.5 >= band[3], "Rx Frequency below Band Activity");
    assert_eq!(
        page.eval("__wsjtRust.scrollsDown()"),
        Json::Bool(true),
        "the page scrolls up and down"
    );
    assert_eq!(page.eval("__wsjtRust.scrollsSideways()"), Json::Bool(false));
}

// Proves: TC-007-002-E
// Factor: window=narrow
#[test]
fn a_window_one_pixel_narrower_than_the_least_wide_stacks_the_parts() {
    let opening = Opening::new(shack_base(), station_base(A))
        .sized(layout::min_width_px() - 1, layout::min_height_px());
    let mut page = Page::open(opening);
    assert_stacked(&mut page);
}

// Proves: TC-007-002-E
// Factor: window=low
#[test]
fn a_window_one_pixel_lower_than_the_least_high_stacks_the_parts() {
    let opening = Opening::new(shack_base(), station_base(A))
        .sized(layout::min_width_px(), layout::min_height_px() - 1);
    let mut page = Page::open(opening);
    assert_stacked(&mut page);
}

// Proves: TC-007-002-P
// Factor: readiness=receiveNotReady
#[test]
fn receive_not_ready_shows_with_its_reason_and_no_other_readiness_follows() {
    let values = with_station(
        base_with(StationValue::ReceiveReady(false)),
        StationValue::NotReadyReason(Some(ReceiveNotReady::NoSliceAudio)),
    );
    let mut page = open(values);
    let shown = page.shown_text(&a(&line("not_ready")));
    let reason = shown
        .strip_prefix("Receive not ready · ")
        .unwrap_or_else(|| panic!("the readiness of receive: {shown}"));
    assert!(!reason.trim().is_empty(), "with its reason in words");
    assert!(!reason.contains("noSliceAudio"), "in words: {reason}");
    for other in ["slice_not_live", "audio_not_ready", "tx_refused"] {
        assert!(
            !page.exists(&a(&entry(other))),
            "no {other} follows from it"
        );
    }
}

// Proves: TC-007-002-N
// Factor: readiness=notGivenYet
#[test]
fn a_readiness_not_given_yet_shows_as_not_known_and_never_as_ready() {
    let values = without_station(
        without_station(station_base(A), StationValueName::ReceiveReady),
        StationValueName::NotReadyReason,
    );
    let mut page = open(values);
    let shown = page.shown_text(&a(&value("receive_ready")));
    assert!(shown.contains("not known"), "not known: {shown}");
    assert!(
        !page.visible(&a(&line("not_ready"))) || {
            let text = page.shown_text(&a(&line("not_ready")));
            !text.starts_with("Receive not ready")
        }
    );
}

/// The band selector of station A.
fn band_selector() -> String {
    a(&act("choose_band"))
}

/// The one request the page gave: a ChooseBand of station A, as the operator link reads it.
#[track_caller]
fn assert_one_choose_band(page: &mut Page, band: &str, dial_frequency_hz: Option<i64>) {
    let post = page.one_post();
    assert_eq!(post.station.as_deref(), Some("A"));
    let expected = ChooseBand {
        band: band.into(),
        dial_frequency_hz,
    };
    assert_eq!(post.station_act(), StationAct::ChooseBand(expected));
}

// Proves: TC-007-002-P
// Factor: selection=bandTaken
#[test]
fn a_band_chosen_asks_the_slice_twin_and_shows_the_band_only_once_given() {
    let mut page = open_base();
    assert_eq!(
        option_texts(&mut page, &band_selector()),
        ["40m", "20m", "15m"]
    );
    pick(&mut page, &band_selector(), "40m");
    assert_one_choose_band(&mut page, "40m", None);
    assert_eq!(chosen_text(&mut page, &band_selector()), "20m");
    let offers = vec![
        desired(offer("40m", 7_074_000)),
        offer("20m", 14_074_000),
        offer("15m", 21_074_000),
    ];
    page.station(
        A,
        vec![
            StationValue::Band(Some("40m".into())),
            StationValue::BandOffers(offers),
        ],
    );
    page.settle();
    assert_eq!(chosen_text(&mut page, &band_selector()), "40m");
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "nothing more in the result line"
    );
}

/// The station on 20 m with two offers of 20 m and of 40 m and one of 15 m, in an order that is
/// neither that of the frequencies nor that of the bands; the offer of this dial is desired.
fn several_offers(desired_hz: i64) -> StationValue {
    let offers = [
        ("40m", 7_074_000),
        ("40m", 7_056_000),
        ("15m", 21_074_000),
        ("20m", 14_074_000),
        ("20m", 14_090_000),
    ];
    let own = |(band, dial_hz): (&str, i64)| match offer(band, dial_hz) {
        own if dial_hz == desired_hz => desired(own),
        own => own,
    };
    StationValue::BandOffers(offers.map(own).to_vec())
}

const SEVERAL_ENTRIES: [&str; 5] = [
    "40m · 7.074000 MHz",
    "40m · 7.056000 MHz",
    "15m",
    "20m · 14.074000 MHz",
    "20m · 14.090000 MHz",
];

/// The entries stand in the order of the offers, each of a band with several with its frequency in
/// the form of the dial frequency beside the selector.
// Proves: TC-007-002-P
// Factor: selection=frequencyTaken
#[test]
fn a_frequency_chosen_asks_the_slice_twin_and_shows_as_selected_only_once_given() {
    let mut page = open(base_with(several_offers(14_074_000)));
    assert_eq!(option_texts(&mut page, &band_selector()), SEVERAL_ENTRIES);
    let before = chosen_text(&mut page, &band_selector());
    assert_eq!(before, "20m · 14.074000 MHz");
    let dial = page.shown_text(&a(&value("actual_dial_frequency")));
    assert!(dial.contains("14.074000 MHz"), "the same form: {dial}");
    pick(&mut page, &band_selector(), "20m · 14.090000 MHz");
    assert_one_choose_band(&mut page, "20m", Some(14_090_000));
    assert_eq!(chosen_text(&mut page, &band_selector()), before);
    // The offer desired decides, not the dial the slice still has.
    page.station(A, vec![several_offers(14_090_000)]);
    page.settle();
    assert_eq!(
        chosen_text(&mut page, &band_selector()),
        "20m · 14.090000 MHz"
    );
    assert_eq!(option_texts(&mut page, &band_selector()), SEVERAL_ENTRIES);
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "nothing more in the result line"
    );
}

/// The band shows alone and is none of the entries, each of which can be chosen: with several
/// offers of the band, and with one, whose entry reads as the band alone does.
// Proves: TC-007-002-E
// Factor: selection=frequencyTaken
#[test]
fn with_no_offer_desired_the_band_shows_alone_and_every_entry_can_be_chosen() {
    let one = StationValue::BandOffers(vec![offer("40m", 7_074_000), offer("20m", 14_074_000)]);
    let rows: [(StationValue, &[&str], &str, Option<i64>); 2] = [
        (
            several_offers(0),
            &SEVERAL_ENTRIES,
            "20m · 14.074000 MHz",
            Some(14_074_000),
        ),
        (one, &["40m", "20m"], "20m", None),
    ];
    for (offers, entries, chosen, dial_hz) in rows {
        let mut page = open(base_with(offers));
        assert_eq!(chosen_text(&mut page, &band_selector()), "20m");
        assert_eq!(
            control_value(&mut page, &band_selector()).as_deref(),
            Some(""),
            "none of the entries is selected"
        );
        let shown = option_texts(&mut page, &band_selector());
        assert_eq!(shown[0], "20m", "the band alone");
        assert_eq!(shown[1..], *entries);
        let at = |n: usize| format!("{} option:nth-child({n})", band_selector());
        assert_eq!(page.disabled(&at(1)), Some(true), "it is no entry");
        for n in 2..=entries.len() + 1 {
            assert_eq!(page.disabled(&at(n)), Some(false), "entry {n}");
        }
        page.choose(&band_selector(), chosen);
        assert_one_choose_band(&mut page, "20m", dial_hz);
        assert_eq!(chosen_text(&mut page, &band_selector()), "20m");
    }
}

// Proves: TC-007-002-N
// Factor: selection=bandRefused
#[test]
fn a_frequency_refused_leaves_the_entry_before_and_shows_why_in_words() {
    for (refusal, literal) in [
        (BandRefusal::OutsideRadio, "outside_radio"),
        (BandRefusal::NoWorkingFrequency, "no_working_frequency"),
    ] {
        let mut page = open(base_with(several_offers(14_074_000)));
        pick(&mut page, &band_selector(), "20m · 14.090000 MHz");
        assert_one_choose_band(&mut page, "20m", Some(14_090_000));
        page.station(A, vec![StationValue::BandRefusal(Some(refusal))]);
        page.settle();
        let words = in_words(&mut page, "band_refusal", literal);
        assert_ne!(words, literal);
        assert_eq!(page.shown_text(&result_a()), words);
        assert_eq!(
            chosen_text(&mut page, &band_selector()),
            "20m · 14.074000 MHz"
        );
    }
}

// Proves: TC-007-002-P
// Factor: selection=modeTaken
#[test]
fn an_operating_mode_chosen_asks_the_station_and_shows_only_once_given() {
    let mut page = open_base();
    page.choose(&a(&act("set_operating_mode")), "ft4");
    let post = page.one_post();
    assert_eq!(post.name, "set_operating_mode");
    assert_eq!(body_text(&post, "operating_mode").as_deref(), Some("ft4"));
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft8")
    );
    page.station(A, vec![StationValue::OperatingMode(OperatingMode::Ft4)]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft4")
    );
}

// Proves: TC-007-002-N
// Factor: selection=bandRefused
#[test]
fn a_band_refused_shows_in_words_in_the_result_line_until_the_next_request() {
    let mut page = open_base();
    page.choose(&a(&act("choose_band")), "40m");
    page.station(
        A,
        vec![StationValue::BandRefusal(Some(BandRefusal::QsoActive))],
    );
    page.settle();
    let refusal = page.shown_text(&result_a());
    assert!(
        !refusal.is_empty() && !refusal.contains("qsoActive"),
        "in words: {refusal}"
    );
    assert_eq!(
        control_value(&mut page, &a(&act("choose_band"))).as_deref(),
        Some("20m")
    );
    page.choose(&a(&act("set_operating_mode")), "ft4");
    page.wait("__wsjtRust.records.posts.length == 2", "the next request");
    assert!(
        page.text(&result_a()).unwrap_or_default().is_empty(),
        "gone at the next request"
    );
}

/// The operator chooses this band in the StationUI of the station.
fn choose_band(page: &mut Page, station: StationLetter, band: &str) {
    page.choose(&at(station, &act("choose_band")), band);
}

/// The result line of a station's StationUI, empty where it shows nothing.
fn result_of(page: &mut Page, station: StationLetter) -> String {
    page.text(&at(station, &line("result"))).unwrap_or_default()
}

/// The slice twin of the station gives its refusal, or none.
fn give_refusal(page: &mut Page, station: StationLetter, refusal: Option<BandRefusal>) {
    page.station(station, vec![StationValue::BandRefusal(refusal)]);
    page.settle();
}

fn refusal_words(page: &mut Page, literal: &str) -> String {
    in_words(page, "band_refusal", literal)
}

/// The slice twin gives nothing at the second refusal, since its value has not changed.
// Proves: TC-007-002-N
// Factor: selection=bandRefusedAgain
#[test]
fn a_band_refused_again_for_the_same_reason_shows_it_again() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    choose_band(&mut page, A, "40m");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), words);
    page.eval("__wsjtRust.answer('choose_band', { hold: true })");
    choose_band(&mut page, A, "15m");
    assert_eq!(result_of(&mut page, A), "", "the next request empties it");
    release(&mut page);
    assert_eq!(result_of(&mut page, A), words, "shown again");
    assert_eq!(page.posts().len(), 2);
}

// Proves: TC-007-002-P
// Factor: selection=bandTakenAfterRefusal
#[test]
fn a_band_taken_after_a_refusal_leaves_the_result_line_empty() {
    let mut page = open_base();
    choose_band(&mut page, A, "40m");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_ne!(result_of(&mut page, A), "");
    choose_band(&mut page, A, "15m");
    let taken = vec![
        StationValue::BandRefusal(None),
        StationValue::Band(Some("15m".into())),
    ];
    page.station(A, taken);
    page.settle();
    assert_eq!(result_of(&mut page, A), "");
}

/// Also a refusal that follows an absent one, until the next request; a change after that request
/// shows nothing.
// Proves: TC-007-002-P
// Factor: selection=bandRefused; the changes of the refusal, from the requirement
#[test]
fn the_result_line_follows_the_band_refusal_until_the_next_request() {
    let mut page = open_base();
    choose_band(&mut page, A, "40m");
    let changes = [
        (Some(BandRefusal::QsoActive), "qso_active"),
        (Some(BandRefusal::OutsideRadio), "outside_radio"),
        (None, ""),
        (
            Some(BandRefusal::NoWorkingFrequency),
            "no_working_frequency",
        ),
    ];
    for (refusal, literal) in changes {
        give_refusal(&mut page, A, refusal);
        let expected = match refusal {
            Some(_) => refusal_words(&mut page, literal),
            None => String::new(),
        };
        assert_eq!(result_of(&mut page, A), expected, "{literal}");
    }
    page.click(&a(&act("start_cq")));
    assert_eq!(result_of(&mut page, A), "", "gone at the next request");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), "", "no answer to a ChooseBand");
}

/// Another page chose the band.
// Proves: TC-007-002-N
// Factor: selection=bandRefused; no request in this StationUI, from the requirement
#[test]
fn a_band_refusal_without_a_band_chosen_here_shows_nothing() {
    let mut page = open_base();
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), "");
}

// Proves: TC-007-002-N
// Factor: selection=bandRefused; the link does not take the request, from the requirement
#[test]
fn a_choose_band_the_link_refuses_shows_the_links_message_and_no_band_refusal() {
    let refusal = StationValue::BandRefusal(Some(BandRefusal::QsoActive));
    let mut page = open(base_with(refusal));
    page.refuse("choose_band", 404, "notFound", "Look and choose again");
    choose_band(&mut page, A, "40m");
    assert_eq!(result_of(&mut page, A), "Look and choose again");
    give_refusal(&mut page, A, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), "Look and choose again");
}

/// The page loses its socket, opens a new one and is given this opening on it.
fn on_a_new_socket(page: &mut Page, opening: &Opening) {
    page.eval("__wsjtRust.lose()");
    page.advance(60_000);
    let opened = "__wsjtRust.records.sockets.length >= 2";
    page.wait(opened, "the page opens a new socket");
    page.eval("__wsjtRust.open()");
    page.give_opening(opening);
}

// Proves: TC-007-002-N
// Factor: selection=bandRefused; the page's new socket, from the requirement
#[test]
fn at_a_new_socket_the_line_is_empty_until_the_next_band_chosen_there() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    let stands = StationValue::BandRefusal(Some(BandRefusal::QsoActive));
    choose_band(&mut page, A, "40m");
    page.station(A, vec![stands.clone()]);
    page.settle();
    assert_eq!(result_of(&mut page, A), words);
    let opening = Opening::new(shack_base(), base_with(stands));
    on_a_new_socket(&mut page, &opening);
    assert_eq!(result_of(&mut page, A), "", "though the refusal stands");
    give_refusal(&mut page, A, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), "");
    choose_band(&mut page, A, "15m");
    let words = refusal_words(&mut page, "outside_radio");
    assert_eq!(result_of(&mut page, A), words);
}

/// The opening of the new socket comes slowly. Until it is whole nothing of it shows, neither that
/// the page is connected nor the refusal it brings, which is another one.
// Proves: TC-007-002-N
// Factor: selection=bandRefused; the slow opening of the page's new socket, from the requirement
#[test]
fn the_band_refusal_stands_over_a_loss_until_the_whole_opening_has_come() {
    let mut page = open_base();
    let words = refusal_words(&mut page, "qso_active");
    choose_band(&mut page, A, "40m");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    assert_eq!(result_of(&mut page, A), words);

    page.eval("__wsjtRust.lose()");
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "the socket is lost");
    page.new_socket();
    page.eval("__wsjtRust.open()");
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "a new socket");
    page.push(&status_message(crate::server::PAGE_BUILD));
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "after station.status");
    let other = StationValue::BandRefusal(Some(BandRefusal::OutsideRadio));
    page.shack(shack_base());
    page.station(A, base_with(other));
    page.settle();
    assert_eq!(result_of(&mut page, A), words, "after the first values");
    page.push(&bare_message("values.whole"));
    page.settle();
    assert_eq!(result_of(&mut page, A), "", "the whole opening has come");
}

/// Each line is of its own StationUI alone: its refusal, and the request that empties it.
// Proves: TC-007-002-P
// Factor: selection=bandRefused; two StationUIs on the page, from the requirement
#[test]
fn two_station_uis_on_a_page_have_each_its_own_result_line() {
    const B: StationLetter = StationLetter::B;
    let letters = ShackValue::AttachedLetters(vec!["A".into(), "B".into()]);
    let mut opening = Opening::new(with_shack(shack_base(), letters), station_base(A));
    opening.stations.push((B, station_base(B), Vec::new()));
    let mut page = Page::open(opening);
    let of_a = refusal_words(&mut page, "qso_active");
    let of_b = refusal_words(&mut page, "outside_radio");
    choose_band(&mut page, A, "40m");
    give_refusal(&mut page, A, Some(BandRefusal::QsoActive));
    give_refusal(&mut page, B, Some(BandRefusal::OutsideRadio));
    assert_eq!(result_of(&mut page, A), of_a);
    assert_eq!(result_of(&mut page, B), "", "nothing was asked in B");
    choose_band(&mut page, B, "40m");
    assert_eq!(result_of(&mut page, B), of_b);
    assert_eq!(result_of(&mut page, A), of_a, "a request in B is none of A");
    choose_band(&mut page, B, "15m");
    give_refusal(&mut page, B, None);
    assert_eq!(result_of(&mut page, B), "");
    assert_eq!(result_of(&mut page, A), of_a);
}

fn start_refused(reason: StartRefusal) -> AnswerItem {
    AnswerItem::StartRefused(StartRefused { reason })
}

/// The first received row of Band Activity.
fn first_row() -> String {
    let rows = rows_of("received");
    a(&format!(
        "{} {rows}[data-message=\"1\"]",
        part("band_activity")
    ))
}

/// The page with a period of CQs; asks for a start by CQ, or by a double-click in Band Activity.
fn start_page() -> Page {
    let cqs = three_cqs(T0, 1);
    Page::open(Opening::new(shack_base(), station_base(A)).items(period(T0, cqs)))
}

fn press_cq(page: &mut Page) {
    page.click(&a(&act("start_cq")));
}

fn double_click_row(page: &mut Page) {
    page.double_click(&first_row());
}

/// The name of an act, and the operator's way to give it.
type Start = (&'static str, fn(&mut Page));

const STARTS: [Start; 2] = [("start_cq", press_cq), ("station_chosen", double_click_row)];

// Proves: TC-007-002-N
// Factor: startAsked=refused
#[test]
fn a_start_refused_shows_its_reason_in_words_in_the_result_line() {
    for (name, start) in STARTS {
        let mut page = start_page();
        let refused = start_refused(StartRefusal::NoQsoExchange);
        answer_with(&mut page, name, &refused);
        start(&mut page);
        let shown = result_of(&mut page, A);
        assert_eq!(Some(shown.as_str()), refused.message(), "{name}");
        assert!(shown.contains(' ') && !shown.contains("noQSOExchange"));
        choose_band(&mut page, A, "40m");
        assert_eq!(result_of(&mut page, A), "", "until the next request");
    }
}

// Proves: TC-007-002-N
// Factor: startAsked=refusedAgain
#[test]
fn a_start_refused_again_for_the_same_reason_shows_it_again() {
    for (name, start) in STARTS {
        let mut page = start_page();
        let refused = start_refused(StartRefusal::SliceNotLive);
        answer_with(&mut page, name, &refused);
        start(&mut page);
        let message = refused.message().expect("its words");
        assert_eq!(result_of(&mut page, A), message, "{name}");
        hold_with(&mut page, name, &refused);
        start(&mut page);
        assert_eq!(result_of(&mut page, A), "", "{name}: at the request");
        release(&mut page);
        assert_eq!(result_of(&mut page, A), message, "{name}: shown again");
    }
}

// Proves: TC-007-002-N
// Factor: selection=modeRefused
#[test]
fn an_operating_mode_refused_shows_its_refusal_in_the_result_line() {
    let mut page = open_base();
    page.refuse(
        "set_operating_mode",
        409,
        "operatingModeRefused",
        "A QSO runs: the mode stays",
    );
    page.choose(&a(&act("set_operating_mode")), "ft4");
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the refusal shows",
    );
    assert_eq!(page.shown_text(&result_a()), "A QSO runs: the mode stays");
    assert_eq!(
        control_value(&mut page, &a(&act("set_operating_mode"))).as_deref(),
        Some("ft8")
    );
}

/// The text a control disabled by Auto carries ('CL-010-16').
const AUTO_TITLE: &str = "Auto is on: only the halts act";

// Proves: TC-007-002-P
// Factor: autoOn=true
#[test]
fn with_auto_on_the_refused_controls_are_disabled_and_the_halts_and_auto_off_stay() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    for refused in [
        "start_cq",
        "choose_band",
        "set_operating_mode",
        "set_tx_offset",
        "move_to_free_slot",
    ] {
        let selector = a(&act(refused));
        assert_eq!(page.disabled(&selector), Some(true), "{refused} disabled");
        assert_eq!(
            page.help(&selector).as_deref(),
            Some(AUTO_TITLE),
            "{refused} titled"
        );
    }
    for stays in ["halt_qso", "set_auto", "emergency_halt_request"] {
        assert_eq!(page.disabled(&a(&act(stays))), Some(false), "{stays} stays");
    }
    page.click(&a(&act("start_cq")));
    page.assert_no_post();
}

/// Station A with one row in Rx Frequency and one period in Band Activity.
fn with_rows() -> Page {
    let cqs = three_cqs(T0, 1);
    let mut page = Page::open(Opening::new(shack_base(), station_base(A)).items(period(T0, cqs)));
    let heard = wsjt_rust_bandpicture::DecodedMessage {
        content: "HB9BLA K1ABC FN42".into(),
        frequency_hz: 1500.0,
        period_start_ms: T0,
        snr_db: -3,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: None,
        message_number: 4,
        for_rx_frequency: true,
    };
    page.item(A, sourced(StationItem::DecodedMessage(Box::new(heard))));
    assert!(page.exists(&a(&format!(
        "{} {}",
        part("rx_frequency"),
        rows_of("received")
    ))));
    page
}

// Proves: TC-007-002-P
// Factor: erase=click
#[test]
fn erase_empties_rx_frequency_alone() {
    let mut page = with_rows();
    let before = page.count(&a(&format!(
        "{} {}",
        part("band_activity"),
        rows_of("received")
    )));
    page.click(&a(&control("erase")));
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("rx_frequency")))),
        0
    );
    assert_eq!(
        page.count(&a(&format!(
            "{} {}",
            part("band_activity"),
            rows_of("received")
        ))),
        before
    );
    page.assert_no_post();
}

// Proves: TC-007-002-P
// Factor: erase=doubleClick
#[test]
fn a_double_click_on_erase_empties_band_activity_too() {
    let mut page = with_rows();
    page.double_click(&a(&control("erase")));
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("rx_frequency")))),
        0
    );
    assert_eq!(
        page.count(&a(&format!("{} [data-row]", part("band_activity")))),
        0
    );
    page.assert_no_post();
}

/// The tab of station A, and what it must show: '<letter> · <band> · <text of TX_LINE>'.
fn tab_label(
    condition: TransmitCondition,
    cause: Option<HaltCause>,
    name: &str,
) -> (String, String) {
    let mut values = base_with(StationValue::TransmitCondition(condition));
    values = with_station(values, StationValue::EmergencyHaltCause(cause));
    let mut page = open(values);
    let shown = page.shown_text(&format!("{}[data-station=\"A\"]", control("tab")));
    (shown, format!("A · 20m · {}", page.word("TX_LINE", name)))
}

// Proves: TC-007-002-P
// Factor: tabLabel=onAuto
#[test]
fn the_tab_label_shows_tx_on_auto() {
    let (shown, expected) = tab_label(TransmitCondition::OnAuto, None, "on_auto");
    assert_eq!(shown, expected);
}

// Proves: TC-007-002-P
// Factor: tabLabel=off
#[test]
fn the_tab_label_shows_tx_off() {
    let (shown, expected) = tab_label(TransmitCondition::Off, None, "off");
    assert_eq!(shown, expected);
}

// Proves: TC-007-002-P
// Factor: tabLabel=halted
#[test]
fn the_tab_label_shows_halted_with_its_cause_in_words() {
    let (shown, template) = tab_label(
        TransmitCondition::Halted,
        Some(HaltCause::OperatorAsked),
        "halted",
    );
    let head = template.trim_end_matches("<cause>");
    let cause = shown
        .strip_prefix(head)
        .unwrap_or_else(|| panic!("{shown} begins {head}"));
    assert!(!cause.is_empty() && !cause.contains('<') && !cause.contains("operatorAsked"));
}

// Proves: TC-007-002-P
// Factor: tabLabel=sliceNotLive
#[test]
fn the_tab_label_shows_slice_not_live() {
    let (shown, expected) = tab_label(TransmitCondition::SliceNotLive, None, "slice_not_live");
    assert_eq!(shown, expected);
}

fn theme_shown(theme: Theme) -> Option<String> {
    let mut page = open_shack(with_shack(shack_base(), crate::give::theme(theme)));
    page.attr("body", "data-theme")
}

// Proves: TC-007-002-P
// Factor: theme=day
#[test]
fn the_theme_day_is_the_setting_day() {
    assert_eq!(theme_shown(Theme::Day).as_deref(), Some("day"));
}

// Proves: TC-007-002-P
// Factor: theme=night
#[test]
fn the_theme_night_is_the_setting_night() {
    assert_eq!(theme_shown(Theme::Night).as_deref(), Some("night"));
}

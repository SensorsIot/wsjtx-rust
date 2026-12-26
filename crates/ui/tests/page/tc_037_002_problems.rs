//! TC-037-002 'The problems listed below the controls' (CL-037-02). The texts of the entries are
//! the page's own ERROR_ENTRIES, and a value in words is the page's `words`: the test fills the
//! templates in as the requirement says and compares.

use crate::prelude::fit::{scroll_bars, Bars, NO_BARS};
use crate::prelude::*;
use wsjt_rust_radiocontroller::{AudioCondition, HaltCause};
use wsjt_rust_shacklog::{UDPCondition, UDPTargetCondition};
use wsjt_rust_transmit::TransmissionRefusal;

/// An entry of station A's controls.
fn station_entry(name: &str) -> String {
    a(&format!("{} {}", part("controls"), entry(name)))
}

/// Every entry of station A's controls.
fn station_entries() -> String {
    a(&format!("{} [data-entry]", part("controls")))
}

/// The entry of this name shows with its severity and this text.
#[track_caller]
fn assert_entry(page: &mut Page, name: &str, text: &str) {
    let (severity, _) = error_entry(page, name);
    let selector = station_entry(name);
    assert_eq!(page.shown_text(&selector), text);
    assert_eq!(page.attr(&selector, "data-severity"), Some(severity));
}

/// The base run: with no problem the block shows 'No problems'.
// Proves: TC-037-002-P
#[test]
fn with_no_problem_the_block_shows_no_problems() {
    let mut page = open_base();
    assert_eq!(page.count(&station_entries()), 0);
    let controls = page.shown_text(&a(&part("controls")));
    assert!(controls.contains("No problems"), "{controls}");
}

/// Its text fits, so the block shows no scroll bar.
// Proves: TC-037-002-P
// Factor: shown=linkLost
#[test]
fn a_lost_link_names_the_server_and_stands_alone() {
    let mut page = slice_not_live();
    page.eval("__wsjtRust.lose()");
    page.settle();
    assert_entry(
        &mut page,
        "link_lost",
        "No link to the server · reconnecting",
    );
    assert_eq!(page.count(&station_entries()), 1, "alone in its list");
    let severity = page.attr(&station_entry("link_lost"), "data-severity");
    assert_eq!(severity.as_deref(), Some("error"));
    assert_eq!(scroll_bars(&mut page, &station_entry("link_lost")), NO_BARS);
}

/// The two texts are shown one after the other: one far too long for the width of the block, and in
/// it a word that is longer than the block is wide. Each goes on in the next line, whole.
// Proves: TC-037-002-E
// Factor: shown=externalLogFailed; a text too long for the block, from the requirement
#[test]
fn a_text_too_long_for_the_block_goes_on_in_the_next_line() {
    let mut page = open_base();
    let short = "192.168.1.10";
    let mut heights = Vec::new();
    for address in [
        short.to_owned(),
        "a host of a long name ".repeat(20).trim().to_owned(),
        "a-host-of-a-long-name-".repeat(20),
    ] {
        let mut one = targets(1);
        one[0].address = address.clone();
        page.station(A, vec![StationValue::UdpConditions(one)]);
        page.settle();
        let entry = station_entry("external_log_failed");
        assert!(page.shown_text(&entry).contains(&address), "{address}");
        let is_down = address != short && scroll_bars(&mut page, &entry).down;
        let no_bar_sideways = Bars {
            down: is_down,
            sideways: false,
        };
        assert_eq!(
            scroll_bars(&mut page, &entry),
            no_bar_sideways,
            "{address}: a bar"
        );
        assert_eq!(
            text_beyond_block(&mut page, &entry),
            Json::Bool(false),
            "{address}: a letter lies beside the block"
        );
        let [_, top, _, bottom] = place(&mut page, &entry);
        heights.push(bottom - top);
    }
    assert!(
        heights[1] > 1.5 * heights[0] && heights[2] > 1.5 * heights[0],
        "the long ones take more lines: {heights:?}"
    );
}

/// Whether a line of the entry's text goes beyond the block's sides.
fn text_beyond_block(page: &mut Page, entry: &str) -> Json {
    page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({}); const block = e.parentElement.getBoundingClientRect(); \
         const range = document.createRange(); range.selectNodeContents(e); \
         return [...range.getClientRects()].some((b) => b.left < block.left || b.right > block.right + 0.5); }})()",
        quoted(entry)
    ))
}

/// The page waits to load itself again while a QSO runs.
// Proves: TC-037-002-P
// Factor: shown=none; another build of the server, from the requirement
#[test]
fn another_build_of_the_server_shows_server_updated() {
    let qso = StationValue::MessageToSend(Some("K1ABC HB9BLA -12".into()));
    let mut opening = Opening::new(shack_base(), base_with(qso));
    opening.build = "f".repeat(16);
    let mut page = Page::open(opening);
    // The page looks for it again as the time goes on.
    page.advance(1_000);
    let shown = page.text(&entry("shack_updated"));
    assert_eq!(shown.as_deref(), Some("Server updated · reload"));
    let severity = page.attr(&entry("shack_updated"), "data-severity");
    assert_eq!(severity.as_deref(), Some("warn"));
}

/// The page after an emergency halt of this cause.
fn halted(cause: HaltCause) -> (Page, String) {
    let mut page = open(base_with(StationValue::EmergencyHaltCause(Some(cause))));
    let text = page.shown_text(&station_entry("emergency_halt"));
    let (severity, _) = error_entry(&mut page, "emergency_halt");
    assert_eq!(
        page.attr(&station_entry("emergency_halt"), "data-severity"),
        Some(severity)
    );
    (page, text)
}

/// The entry begins with its cause in words.
#[track_caller]
fn assert_cause(page: &mut Page, text: &str, literal: &str) {
    let cause = in_words(page, "emergency_halt_cause", literal);
    assert!(
        text.starts_with(&format!("Emergency halt · {cause}")),
        "{text}"
    );
}

// Proves: TC-037-002-P
// Factor: shown=haltOperatorAsked
#[test]
fn a_halt_the_operator_asked_for_says_nothing_clears_it() {
    let (mut page, text) = halted(HaltCause::OperatorAsked);
    assert_cause(&mut page, &text, "operator_asked");
    assert!(!text.contains("Tune"), "nothing clears it: {text}");
}

// Proves: TC-037-002-P
// Factor: shown=haltRadioDiffers
#[test]
fn a_halt_for_a_radio_that_differs_says_a_tune_clears_it() {
    let (mut page, text) = halted(HaltCause::RadioDiffers);
    assert_cause(&mut page, &text, "radio_differs");
    assert!(text.contains("Tune"), "{text}");
}

// Proves: TC-037-002-P
// Factor: shown=haltRadioError
#[test]
fn a_halt_for_a_radio_error_says_a_tune_clears_it() {
    let (mut page, text) = halted(HaltCause::RadioError);
    assert_cause(&mut page, &text, "radio_error");
    assert!(text.contains("Tune"), "{text}");
}

// Proves: TC-037-002-P
// Factor: shown=haltSwrFault
#[test]
fn a_halt_for_an_swr_fault_says_a_clean_tune_tone_clears_it() {
    let (mut page, text) = halted(HaltCause::SwrFault);
    assert_cause(&mut page, &text, "swr_fault");
    assert!(text.contains("Tune") && text.contains("clean"), "{text}");
}

/// The page of a station whose slice is not live.
fn slice_not_live() -> Page {
    open(base_with(StationValue::SliceLive(false)))
}

// Proves: TC-037-002-P
// Factor: shown=sliceNotLive
#[test]
fn a_slice_not_live_shows_its_entry() {
    let mut page = slice_not_live();
    let (_, text) = error_entry(&mut page, "slice_not_live");
    assert_entry(&mut page, "slice_not_live", &text);
    assert_eq!(page.count(&station_entries()), 1);
}

// Proves: TC-037-002-P
// Factor: shown=sliceNotLive, course=clears
#[test]
fn an_entry_goes_by_itself_when_its_owner_stops_giving_it() {
    let mut page = slice_not_live();
    page.station(A, vec![StationValue::SliceLive(true)]);
    page.settle();
    assert_eq!(page.count(&station_entries()), 0);
    assert!(page
        .shown_text(&a(&part("controls")))
        .contains("No problems"));
}

// Proves: TC-037-002-N
// Factor: shown=sliceNotLive, course=clicked
#[test]
fn an_entry_takes_no_input() {
    let mut page = slice_not_live();
    page.click(&station_entry("slice_not_live"));
    page.double_click(&station_entry("slice_not_live"));
    page.assert_no_post();
    assert_eq!(page.count(&station_entries()), 1, "no acknowledgement");
}

// Proves: TC-037-002-P
// Factor: shown=txRefused
#[test]
fn a_tx_refusal_shows_in_words() {
    for (refusal, literal) in [
        (
            TransmissionRefusal::ShackTimeNotSynchronized,
            "shack_time_not_synchronized",
        ),
        (TransmissionRefusal::PackRefused, "pack_refused"),
        (
            TransmissionRefusal::FrequencyOutOfRange,
            "frequency_out_of_range",
        ),
    ] {
        let mut page = open(base_with(StationValue::Refusal(Some(refusal))));
        let (_, template) = error_entry(&mut page, "tx_refused");
        let refusal_words = in_words(&mut page, "refusal", literal);
        assert_entry(
            &mut page,
            "tx_refused",
            &filled(&template, &[&refusal_words]),
        );
    }
}

// Proves: TC-037-002-N
// Factor: shown=txRefused
#[test]
fn a_refusal_of_another_kind_lists_no_entry() {
    let mut page = open(base_with(StationValue::Refusal(Some(
        TransmissionRefusal::QsoActive,
    ))));
    assert!(!page.exists(&station_entry("tx_refused")));
}

// Proves: TC-037-002-P
// Factor: shown=audioNotReady
#[test]
fn audio_not_running_shows_its_condition_in_words() {
    let mut page = open(base_with(StationValue::AudioCondition(
        AudioCondition::AudioMissing,
    )));
    let (_, template) = error_entry(&mut page, "audio_not_ready");
    let condition = in_words(&mut page, "audio_condition", "audio_missing");
    assert_entry(
        &mut page,
        "audio_not_ready",
        &filled(&template, &[&condition]),
    );
}

/// UDP targets that were not reached.
fn targets(count: usize) -> Vec<UDPTargetCondition> {
    (0..count)
        .map(|n| UDPTargetCondition {
            address: format!("192.168.1.{}", 10 + n),
            port: 2237,
            condition: UDPCondition::SendFailed,
        })
        .collect()
}

// Proves: TC-037-002-P
// Factor: shown=externalLogFailed
#[test]
fn an_external_log_not_reached_shows_one_entry_for_each_target() {
    let mut page = open(base_with(StationValue::UdpConditions(targets(2))));
    let (severity, template) = error_entry(&mut page, "external_log_failed");
    let condition = in_words(&mut page, "udp_conditions", "send_failed");
    let texts = page.texts(&station_entry("external_log_failed"));
    assert_eq!(
        texts,
        vec![
            filled(&template, &["192.168.1.10", &condition]),
            filled(&template, &["192.168.1.11", &condition]),
        ]
    );
    assert_eq!(
        page.attr(&station_entry("external_log_failed"), "data-severity"),
        Some(severity)
    );
}

// Proves: TC-037-002-E
// Factor: shown=externalLogFailed, course=many
#[test]
fn more_entries_than_the_block_holds_scroll_inside_and_never_move_the_controls() {
    let mut page = open_base();
    let cq = a(&act("start_cq"));
    let before = place(&mut page, &cq);
    page.station(A, vec![StationValue::UdpConditions(targets(30))]);
    page.settle();
    assert_eq!(page.count(&station_entry("external_log_failed")), 30);
    assert_eq!(place(&mut page, &cq), before, "the controls stay");
    let scrolls = page.eval(&format!(
        "(() => {{ const part = __wsjtRust.one({}); let e = __wsjtRust.one({}).parentElement; \
         while (e && e !== part) {{ const s = getComputedStyle(e).overflowY; \
         if ((s === 'auto' || s === 'scroll') && e.scrollHeight > e.clientHeight) return true; \
         e = e.parentElement; }} return false; }})()",
        quoted(&a(&part("controls"))),
        quoted(&station_entry("external_log_failed"))
    ));
    assert_eq!(scrolls, Json::Bool(true), "the block scrolls inside");
}

use crate::prelude::fit::Window;
use crate::prelude::*;
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_ui::{RankedMessageRef, StationAct, StationChosen, TransmitCondition};

// The operator needs to know when the OwnStation is actually on the air, even during Tune.
// Proves: TC-111-026
#[test]
fn the_transmission_starts_and_ends_independently_of_permission_and_tune() {
    use StationValue::{OnAir, TransmitCondition as Condition, TuneOn};
    const PERCENT_GONE: i64 = 37;
    for window in [Window::Wide, Window::Phone, Window::Detached] {
        let mut page = window.open();
        page.own_station(A, vec![StationValue::PeriodGonePct(PERCENT_GONE)]);
        assert_transmits(&mut page, window, "Tx on", false);
        let halted = Condition(TransmitCondition::Halted);
        let cause = StationValue::EmergencyHaltCause(Some(HaltCause::OperatorAsked));
        let no_receiver = Condition(TransmitCondition::SliceNotLive);
        for (values, may_transmit, is_on_air) in [
            (vec![OnAir(true)], "Tx on", true),
            (vec![OnAir(false)], "Tx on", false),
            (vec![TuneOn(true)], "Tx on", false),
            (vec![OnAir(true)], "Tx on", true),
            (vec![OnAir(false), TuneOn(false)], "Tx on", false),
            (vec![halted, cause], "Tx off · halted", false),
            (vec![OnAir(true)], "Tx off · halted", true),
            (vec![OnAir(false)], "Tx off · halted", false),
            (vec![no_receiver], "Tx off · receiver not ready", false),
            (
                vec![Condition(TransmitCondition::OnAuto), OnAir(true)],
                "Tx on · Auto",
                true,
            ),
        ] {
            page.own_station(A, values);
            assert_transmits(&mut page, window, may_transmit, is_on_air);
        }
        // The period comes from the OwnStation alone, and the bar does not run on by itself.
        page.advance(500);
        let gone = window.run(&mut page, &format!("return {PERIOD_BAR}.value;"));
        assert_eq!(number(&gone), PERCENT_GONE as f64, "{window:?}");
        page.assert_no_post();
    }
}

/// The period bar of OwnStation A in the document of its window.
const PERIOD_BAR: &str = "doc.querySelector('[data-ui=\"station\"][data-station=\"A\"] [data-value=\"period_gone_pct\"]')";

/// Whether the OwnStation may transmit stands once in the window, in its tab or, detached, beside
/// "Back to the tabs"; and the period bar is red exactly while the OwnStation is on the air.
#[track_caller]
fn assert_transmits(page: &mut Page, window: Window, may_transmit: &str, is_on_air: bool) {
    page.settle();
    let shown = if window == Window::Detached {
        window.run(
            page,
            "const condition = doc.querySelector('[data-value=\"transmit_condition\"]'); \
             const back = box(doc.querySelector('[data-control=\"back_to_tabs\"]')); const b = box(condition); \
             const isBeside = b.top < back.bottom && b.bottom > back.top; \
             return shows(condition) && isBeside && !cuts(condition, b, true) ? condition.innerText.trim() : null;",
        )
    } else {
        window.run(
            page,
            "const tab = doc.querySelector('[data-control=\"tab\"][data-station=\"A\"]'); \
             return shows(tab) && !cuts(tab, box(tab), true) ? tab.innerText.trim().replace('A · 20m · ', '') : null;",
        )
    };
    assert_eq!(
        shown,
        string(may_transmit),
        "{window:?}: whether the OwnStation may transmit"
    );
    let times = window.run(
        page,
        &format!(
            "return doc.body.innerText.split({}).length - 1;",
            quoted(may_transmit)
        ),
    );
    assert_eq!(number(&times), 1.0, "{window:?}: '{may_transmit}' once");
    let state = window.run(
        page,
        &format!("return shows({PERIOD_BAR}) && {PERIOD_BAR}.dataset.state === 'red';"),
    );
    assert_eq!(
        state,
        Json::Bool(is_on_air),
        "{window:?}, {may_transmit}: the period bar is red while the OwnStation is on the air"
    );
}

// A reused message number must never redirect a call from an older Rx Frequency row to another
// OtherStation.
// Proves: TC-050-011
#[test]
fn the_received_row_keeps_its_source_when_message_numbers_restart() {
    let mut page = open_base();
    for (source, call, start) in [(1, "K1ABC", T0), (2, "DL1XYZ", T0 + 15_000)] {
        let content = format!("HB9BLA {call} FN42");
        let message = wsjt_rust_bandpicture::DecodedMessage {
            content: content.clone(),
            frequency_hz: 1200.0,
            period_start_ms: start,
            snr_db: -7,
            dt_s: 0.2,
            a_priori: None,
            low_confidence: false,
            family: None,
            fields: None,
            message_number: 1,
            for_rx_frequency: true,
        };
        let mut received = sourced(StationItem::DecodedMessage(Box::new(message)));
        received.source = Some(source);
        page.item(A, received);
        let row = a(&format!(
            "{} {}[data-source=\"{source}\"]",
            part("rx_frequency"),
            rows_of("received")
        ));
        assert!(page.shown_text(&row).contains(call));
        page.double_click(&row);
        page.assert_no_post();
        let mut facts = ranked(1, &content, start);
        facts.decoded_message.for_rx_frequency = true;
        let mut update = sourced(StationItem::RankedMessage(Box::new(facts)));
        update.source = Some(source);
        page.item(A, update);
    }
    let first = a(&format!(
        "{} {}[data-source=\"1\"]",
        part("rx_frequency"),
        rows_of("received")
    ));
    assert!(page.shown_text(&first).contains("K1ABC"));
    let reason = "There is nothing under this name now; look at what is shown and choose again.";
    page.refuse("station_chosen", 404, "notFound", reason);
    page.double_click(&first);
    let post = page.one_post();
    assert_eq!(page.shown_text(&result_a()), reason);
    assert_eq!(post.own_station.as_deref(), Some("A"));
    assert_eq!(
        post.station_act(),
        StationAct::StationChosen(StationChosen {
            ranked_message: RankedMessageRef {
                source: 1,
                message_number: 1,
                dxpedition_addressee: None
            },
        })
    );
}

// The operator must get the slot under the release, know when the QSO cannot find a free frequency, and
// get off a disturbed one with Tx=Rx, Free and a Shift-click also while Auto is on, when every other
// offset control would disturb Auto.
// Proves: TC-050-012
#[test]
fn the_slot_at_release_sets_tx_free_reports_a_refusal_and_auto_leaves_tx_equals_rx_free_and_shift_click(
) {
    const SHIFT: u32 = 8;
    /// The frequencies over the width of the waterfall.
    const SHOWN_HZ: f64 = 3000.0;
    /// In no free slot.
    const SHIFT_CLICK_HZ: f64 = 2000.0;
    use wsjt_rust_qso::{MoveToFreeSlot, MoveToRxOffset, NoFreeSlot, SetTxOffset};
    use wsjt_rust_receive::{FreeSlot, FreeSlotStatus};
    use wsjt_rust_ui::AnswerItem;

    let slots = |lo_hz| {
        StationValue::FreeSlotStatus(Some(FreeSlotStatus {
            slots: vec![FreeSlot { lo_hz, hi_hz: 1200 }],
            grid_offsets: vec![],
        }))
    };
    let mut page = open(base_with(slots(1000)));
    let [left, top, right, bottom] = place(&mut page, &a("[data-slot]"));
    let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    page.press_at(x, y, "left", 0);
    page.own_station(A, vec![slots(1050)]);
    page.settle();
    page.assert_no_post();
    page.release_at(x, y, "left", 0);
    assert_eq!(
        page.one_post().station_act(),
        StationAct::SetTxOffset(SetTxOffset {
            frequency_hz: 1050.0
        })
    );

    page.own_station(A, vec![StationValue::TxOffset(1050.0)]);
    answer_with(
        &mut page,
        "move_to_free_slot",
        &AnswerItem::NoFreeSlot(NoFreeSlot {
            move_to_free_slot: MoveToFreeSlot,
        }),
    );
    page.click(&a(&act("move_to_free_slot")));
    let posts = page.posts();
    assert_eq!(posts.len(), 2);
    assert_eq!(
        posts[1].station_act(),
        StationAct::MoveToFreeSlot(MoveToFreeSlot)
    );
    assert_eq!(
        page.shown_text(&result_a()),
        "No free slot to move to: Tx stays. Press Free again later or set Tx by hand."
    );

    let tx_equals_rx = a(&act("move_to_rx_offset"));
    assert_eq!(page.count(&tx_equals_rx), 1, "Tx=Rx stands once");
    let to_rx_offset = StationAct::MoveToRxOffset(MoveToRxOffset);
    page.click(&tx_equals_rx);
    page.settle();
    let posts = page.posts();
    assert_eq!(posts.len(), 3, "Tx=Rx by hand gives one request: {posts:?}");
    assert_eq!(posts[2].station_act(), to_rx_offset);

    page.own_station(A, vec![StationValue::AutoOn(true)]);
    page.settle();
    let canvas = a("[data-canvas=\"waterfall\"]");
    let [left, top, right, bottom] = place(&mut page, &canvas);
    let in_waterfall = (
        left + SHIFT_CLICK_HZ / SHOWN_HZ * (right - left),
        (top + bottom) / 2.0,
    );
    for (what, (x, y)) in [("the slot", (x, y)), ("the waterfall", in_waterfall)] {
        page.click_at(x, y, "left", 0);
        page.settle();
        let posts = page.posts();
        assert_eq!(
            posts.len(),
            3,
            "a plain click on {what} would disturb Auto: {posts:?}"
        );
    }
    let others = [
        control("rx_minus"),
        control("rx_offset"),
        control("rx_plus"),
        control("tx_minus"),
        control("tx_offset"),
        control("tx_plus"),
    ];
    for other in others {
        let disabled = page.disabled(&a(&other));
        assert_eq!(disabled, Some(true), "{other} would disturb Auto");
    }
    let disabled = page.disabled(&tx_equals_rx);
    assert_eq!(disabled, Some(false), "Tx=Rx works with Auto on");
    page.click(&tx_equals_rx);
    page.settle();
    let posts = page.posts();
    assert_eq!(
        posts.len(),
        4,
        "Tx=Rx with Auto gives one request: {posts:?}"
    );
    assert_eq!(posts[3].station_act(), to_rx_offset);

    let free = a(&act("move_to_free_slot"));
    assert_eq!(page.disabled(&free), Some(false), "Free works with Auto on");
    page.click(&free);
    page.settle();
    let posts = page.posts();
    assert_eq!(
        posts.len(),
        5,
        "Free with Auto gives one request: {posts:?}"
    );
    assert_eq!(
        posts[4].station_act(),
        StationAct::MoveToFreeSlot(MoveToFreeSlot)
    );

    page.click_at(in_waterfall.0, in_waterfall.1, "left", SHIFT);
    page.settle();
    let posts = page.posts();
    assert_eq!(
        posts.len(),
        6,
        "a Shift-click with Auto gives one request: {posts:?}"
    );
    let StationAct::SetTxOffset(set) = posts[5].station_act() else {
        panic!("a Shift-click sets Tx: {posts:?}");
    };
    let pixel_hz = SHOWN_HZ / (right - left);
    assert!(
        (set.frequency_hz - SHIFT_CLICK_HZ).abs() <= pixel_hz + 1.0,
        "Tx goes where the operator clicked, at {SHIFT_CLICK_HZ} Hz: {set:?}"
    );
}

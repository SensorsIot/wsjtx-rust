//! TC-010-008: the offsets from the pointer and the strip ('CL-050-01'). Each act is read back as
//! the operator link reads it; the offsets the owners give come over the socket.

use crate::prelude::*;
use crate::spectrum::*;
use wsjt_rust_qso::{MoveToFreeSlot, NoFreeSlot, SetTxOffset};
use wsjt_rust_receive::free_slot_limits::{FT4_SIGNAL_HZ, FT8_SIGNAL_HZ};
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_ui::{AnswerItem, StationAct};

/// 8 Shift, 2 Ctrl, 1 Alt, as the DevTools protocol counts them.
const SHIFT: u32 = 8;
const CTRL: u32 = 2;
const ALT: u32 = 1;

fn rx(frequency_hz: f64) -> StationAct {
    StationAct::SetRxOffset(SetRxOffset { frequency_hz })
}

fn tx(frequency_hz: f64) -> StationAct {
    StationAct::SetTxOffset(SetTxOffset { frequency_hz })
}

/// The acts the page gave, as the operator link reads them.
fn acts(page: &mut Page) -> Vec<StationAct> {
    page.settle();
    page.posts().iter().map(Post::station_act).collect()
}

/// A place in the middle of the waterfall's height at a share of its width, a little off a whole
/// pixel, and the offset a click there gives: the frequency under it, rounded to whole Hz.
fn spot(page: &mut Page, share: f64) -> (f64, f64, f64) {
    let [left, top, right, bottom] = place(page, &canvas());
    let x = left + (right - left) * share + 0.3;
    let y = (top + bottom) / 2.0;
    let hz = hz_at(page, x).round();
    (x, y, hz)
}

/// The field gets the focus, its text as it is.
fn focus(page: &mut Page, selector: &str) {
    page.eval(&format!("__wsjtRust.one({}).focus()", quoted(selector)));
    page.settle();
}

/// The width in pixels of a span of Hz on the waterfall.
fn px_of_hz(page: &mut Page, hz: f64) -> f64 {
    let [left, _, right, _] = place(page, &canvas());
    (right - left) * hz / SCALE_HZ
}

/// The base: a click gives receive one SetRxOffset of the frequency under the pointer; the field
/// shows the offset only as receive gives it; the Rx and Tx lines stand at their offsets without
/// text, each with its bracket over the width an FT8 signal takes; the strip is one line.
// Proves: TC-010-008-P
#[test]
fn a_click_gives_one_set_rx_offset_of_the_frequency_under_the_pointer() {
    let mut page = open(with_station(
        base_with(StationValue::RxOffset(1500)),
        StationValue::TxOffset(1200.0),
    ));
    let (x, y, hz) = spot(&mut page, 0.4);
    page.click_at(x, y, "left", 0);
    assert_eq!(acts(&mut page), vec![rx(hz)]);
    assert_eq!(
        control_value(&mut page, &a(&control("rx_offset"))).as_deref(),
        Some("1500"),
        "the field waits for receive"
    );
    page.station(A, vec![StationValue::RxOffset(hz as i64)]);
    page.settle();
    assert_eq!(
        control_value(&mut page, &a(&control("rx_offset"))),
        Some(format!("{hz}"))
    );

    let bracket = px_of_hz(&mut page, FT8_SIGNAL_HZ as f64);
    for (name, at) in [("rx", hz), ("tx", 1200.0)] {
        let [left, _, right, _] = place(&mut page, &offset_line(name));
        let x = x_of(&mut page, at);
        assert!((left - x).abs() <= 2.0, "the {name} line at {at} Hz");
        assert!(
            (right - left - bracket).abs() <= 2.0,
            "the {name} bracket over {FT8_SIGNAL_HZ} Hz"
        );
        assert_eq!(page.shown_text(&offset_line(name)), "", "no text");
    }

    let mut rows = Vec::new();
    let free = act("move_to_free_slot");
    let strip = [
        control("rx_offset"),
        control("tx_offset"),
        control("tx_plus"),
        free.clone(),
        control("tx_equals_rx"),
        control("rx_equals_tx"),
    ];
    for name in strip {
        let [left, top, right, bottom] = place(&mut page, &a(&name));
        rows.push((name, left, top, right, bottom));
    }
    let (_, _, first_top, _, first_bottom) = rows[0];
    for (name, _, top, _, bottom) in &rows {
        assert!(
            *top < first_bottom && *bottom > first_top,
            "{name} in the strip's one line"
        );
    }
    assert!(
        rows.windows(2).all(|w| w[0].3 <= w[1].1),
        "in their order, Free beside Tx: {rows:?}"
    );
    assert_eq!(page.count(&a(&free)), 1, "Free in the strip alone");
    assert_eq!(page.shown_text(&a(&free)), "Free");
}

/// One MoveToFreeSlot, with no feature, and no SetTxOffset; the Tx offset shows only as transmit
/// gives it, and the result line says nothing.
// Proves: TC-010-008-P
// Factor: input=freePressed
#[test]
fn a_press_of_free_gives_one_move_to_free_slot() {
    let mut page = open_base();
    page.click(&a(&act("move_to_free_slot")));
    let given = StationAct::MoveToFreeSlot(MoveToFreeSlot);
    assert_eq!(acts(&mut page), vec![given]);
    let field = a(&control("tx_offset"));
    assert_eq!(control_value(&mut page, &field).as_deref(), Some("1500"));
    page.station(A, vec![StationValue::TxOffset(2000.0)]);
    page.settle();
    assert_eq!(control_value(&mut page, &field).as_deref(), Some("2000"));
    assert_eq!(page.text(&result_a()).unwrap_or_default(), "");
    assert_eq!(page.posts().len(), 1);
}

// Proves: TC-010-008-N
// Factor: input=freePressed, autoOn=true
#[test]
fn with_auto_on_a_press_of_free_gives_nothing() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    page.click(&a(&act("move_to_free_slot")));
    page.assert_no_post();
}

// Proves: TC-010-008-N
// Factor: input=freeWithNoneFree
#[test]
fn a_press_of_free_with_no_free_slot_says_so_and_the_tx_offset_stays() {
    let mut page = open_base();
    let refused = AnswerItem::NoFreeSlot(NoFreeSlot {
        move_to_free_slot: MoveToFreeSlot,
    });
    answer_with(&mut page, "move_to_free_slot", &refused);
    page.click(&a(&act("move_to_free_slot")));
    page.one_post();
    page.wait(
        &format!("__wsjtRust.text({}) !== ''", quoted(&result_a())),
        "the refusal shows",
    );
    assert_eq!(
        page.shown_text(&result_a()),
        "No free slot to move to: Tx stays. Press Free again later or set Tx by hand."
    );
    let field = a(&control("tx_offset"));
    assert_eq!(control_value(&mut page, &field).as_deref(), Some("1500"));
    assert_eq!(page.posts().len(), 1, "no other request");
}

// Proves: TC-010-008-P
// Factor: input=shiftClick
#[test]
fn a_shift_click_gives_one_set_tx_offset_of_the_frequency_under_the_pointer() {
    let mut page = open_base();
    let (x, y, hz) = spot(&mut page, 0.7);
    page.click_at(x, y, "left", SHIFT);
    assert_eq!(acts(&mut page), vec![tx(hz)]);
}

/// One way for each: the other button, the middle button, Ctrl and Alt held with a click.
// Proves: TC-010-008-N
// Factor: input=otherButtonOrKey
#[test]
fn the_other_button_or_another_key_with_a_click_gives_nothing() {
    let mut page = open_base();
    let (x, y, _) = spot(&mut page, 0.4);
    for (button, modifiers) in [("right", 0), ("middle", 0), ("left", CTRL), ("left", ALT)] {
        page.click_at(x, y, button, modifiers);
        page.assert_no_post();
    }
}

/// While Auto is on the waterfall and the strip give nothing: a click, a Shift-click and a
/// double-click on the waterfall, a button of the strip and Tx=Rx give no request at all.
// Proves: TC-010-008-N
// Factor: autoOn=true
#[test]
fn with_auto_on_the_waterfall_and_the_strip_give_nothing() {
    let mut page = open(base_with(StationValue::AutoOn(true)));
    let (x, y, _) = spot(&mut page, 0.4);
    page.click_at(x, y, "left", 0);
    page.assert_no_post();
    let (x, y, _) = spot(&mut page, 0.7);
    page.click_at(x, y, "left", SHIFT);
    page.assert_no_post();
    page.double_click(&canvas());
    page.assert_no_post();
    for name in ["rx_plus", "tx_minus", "tx_equals_rx", "rx_equals_tx"] {
        page.click(&a(&control(name)));
        page.assert_no_post();
    }
}

// Proves: TC-010-008-P
// Factor: input=typed
#[test]
fn an_offset_typed_in_whole_hz_gives_one_request() {
    let mut page = open_base();
    page.fill(&a(&control("rx_offset")), "1234");
    page.key(Key::Enter, 0);
    page.fill(&a(&control("tx_offset")), "987");
    page.key(Key::Enter, 0);
    assert_eq!(acts(&mut page), vec![rx(1234.0), tx(987.0)]);
}

/// The buttons, the arrow keys and the wheel, each once.
// Proves: TC-010-008-P
// Factor: input=stepped
#[test]
fn the_buttons_the_arrow_keys_and_the_wheel_step_by_step_hz() {
    let step = page_constant("RX_TX_STRIP", "STEP_HZ");
    let mut page = open_base();
    page.click(&a(&control("rx_plus")));
    page.click(&a(&control("tx_minus")));
    focus(&mut page, &a(&control("rx_offset")));
    page.key(Key::ArrowUp, 0);
    focus(&mut page, &a(&control("tx_offset")));
    page.key(Key::ArrowDown, 0);
    page.wheel(&a(&control("rx_offset")), -100.0, 0);
    assert_eq!(
        acts(&mut page),
        vec![
            rx(1500.0 + step),
            tx(1500.0 - step),
            rx(1500.0 + step),
            tx(1500.0 - step),
            rx(1500.0 + step),
        ]
    );
}

// Proves: TC-010-008-P
// Factor: input=steppedShift
#[test]
fn with_shift_they_step_by_shift_step_hz() {
    let step = page_constant("RX_TX_STRIP", "SHIFT_STEP_HZ");
    let mut page = open_base();
    page.shift_click(&a(&control("rx_plus")));
    page.shift_click(&a(&control("tx_minus")));
    focus(&mut page, &a(&control("tx_offset")));
    page.key(Key::ArrowUp, SHIFT);
    page.wheel(&a(&control("rx_offset")), 100.0, SHIFT);
    assert_eq!(
        acts(&mut page),
        vec![
            rx(1500.0 + step),
            tx(1500.0 - step),
            tx(1500.0 + step),
            rx(1500.0 - step),
        ]
    );
}

// Proves: TC-010-008-P
// Factor: input=txEqualsRx
#[test]
fn tx_equals_rx_gives_a_set_tx_offset_of_the_rx_offset() {
    let mut page = open(with_station(
        base_with(StationValue::RxOffset(1200)),
        StationValue::TxOffset(1500.0),
    ));
    page.click(&a(&control("tx_equals_rx")));
    assert_eq!(acts(&mut page), vec![tx(1200.0)]);
}

// Proves: TC-010-008-P
// Factor: input=rxEqualsTx
#[test]
fn rx_equals_tx_gives_a_set_rx_offset_of_the_tx_offset() {
    let mut page = open(with_station(
        base_with(StationValue::RxOffset(1200)),
        StationValue::TxOffset(1500.0),
    ));
    page.click(&a(&control("rx_equals_tx")));
    assert_eq!(acts(&mut page), vec![rx(1500.0)]);
}

// Proves: TC-010-008-N
// Factor: input=notWhole
#[test]
fn an_offset_not_in_whole_hz_is_not_given_and_the_result_line_says_why() {
    let mut page = open_base();
    page.fill(&a(&control("rx_offset")), "1234.5");
    page.key(Key::Enter, 0);
    page.assert_no_post();
    assert_eq!(
        page.shown_text(&result_a()),
        "Frequency must be a whole number of Hz"
    );
}

// Proves: TC-010-008-P
// Factor: input=beyondScale
#[test]
fn an_offset_beyond_the_scale_shows_in_the_strip_only() {
    let mut page = open(base_with(StationValue::RxOffset(3500)));
    assert_eq!(
        control_value(&mut page, &a(&control("rx_offset"))).as_deref(),
        Some("3500")
    );
    assert!(!page.visible(&offset_line("rx")), "its line is not drawn");
    assert!(page.visible(&offset_line("tx")), "the other line stays");
}

// Proves: TC-010-008-P
// Factor: stationOperatingMode=ft4
#[test]
fn under_ft4_the_brackets_span_the_width_of_an_ft4_signal() {
    let mut page = open(base_with(StationValue::OperatingMode(OperatingMode::Ft4)));
    let bracket = px_of_hz(&mut page, FT4_SIGNAL_HZ as f64);
    for name in ["rx", "tx"] {
        let [left, _, right, _] = place(&mut page, &offset_line(name));
        assert!(
            (right - left - bracket).abs() <= 2.0,
            "the {name} bracket over {FT4_SIGNAL_HZ} Hz"
        );
    }
    let (x, y, hz) = spot(&mut page, 0.4);
    page.click_at(x, y, "left", 0);
    assert_eq!(acts(&mut page), vec![rx(hz)]);
}

//! TC-010-008: the offsets from the pointer and the strip ('CL-050-01'). Each act is read back as
//! the operator link reads it; the offsets the owners give come over the socket.

use crate::prelude::fit::{fraction, Window};
use crate::prelude::*;
use crate::spectrum::*;
use crate::tc_073_001_request::hold;
use wsjt_rust_qso::{MoveToFreeSlot, NoFreeSlot, SetTxOffset};
use wsjt_rust_receive::free_slot_limits::{FT4_SIGNAL_HZ, FT8_SIGNAL_HZ};
use wsjt_rust_receive::SetRxOffset;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_ui::{AnswerItem, StationAct};

/// 8 Shift, 4 the Windows key, 2 Ctrl, 1 Alt, as the DevTools protocol counts them.
const SHIFT: u32 = 8;
const META: u32 = 4;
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

/// The offset 900 typed in this field is given and waits for its answer, and 950 typed after it
/// waits. Before the answers are released, this act is done.
#[track_caller]
fn act_while_typed_waits(name: &str, act: impl FnOnce(&mut Page)) -> Page {
    let mut page = open(with_station(
        with_station(
            base_with(StationValue::RxOffset(1200)),
            StationValue::TxOffset(1500.0),
        ),
        free_slots(&[(800, 1000)]),
    ));
    let field = a(&control(&format!("{name}_offset")));
    hold(&mut page, &format!("set_{name}_offset"));
    for typed in ["900", "950"] {
        page.fill(&field, typed);
        page.key(Key::Enter, 0);
    }
    let set = if name == "tx" { tx } else { rx };
    assert_eq!(acts(&mut page), vec![set(900.0)], "950 waits");
    act(&mut page);
    page
}

/// The act was given at once, before the answer to the typed offset; the offset that waited is never
/// given, neither at the answer nor at the owner's value nor later.
#[track_caller]
fn assert_waiting_offset_dropped(page: &mut Page, all: &[StationAct]) {
    assert_eq!(acts(page), all, "given at once");
    release(page);
    page.station(
        A,
        vec![StationValue::RxOffset(900), StationValue::TxOffset(900.0)],
    );
    page.advance_with_heartbeats(60_000);
    assert_eq!(acts(page), all, "950 is never given");
}

/// By a button, an arrow key and the wheel.
// Proves: TC-010-008-P
// Factor: input=steppedWhileTypedWaits
#[test]
fn a_step_while_a_typed_offset_waits_is_given_at_once_and_drops_it() {
    let step = page_constant("RX_TX_STRIP", "STEP_HZ");
    let field = a(&control("tx_offset"));
    type Step<'a> = Box<dyn Fn(&mut Page) + 'a>;
    let steps: [Step; 3] = [
        Box::new(|page| page.click(&a(&control("tx_plus")))),
        Box::new(|page| page.key(Key::ArrowUp, 0)),
        Box::new(|page| page.wheel(&field, -100.0, 0)),
    ];
    for by in steps {
        let mut page = act_while_typed_waits("tx", by);
        assert_waiting_offset_dropped(&mut page, &[tx(900.0), tx(1500.0 + step)]);
    }
}

/// Its SetTxOffset is that of the slot's low end.
// Proves: TC-010-008-P
// Factor: input=slotClicked; while a typed Tx offset waits, from the requirement
#[test]
fn a_click_on_a_bar_while_a_typed_offset_waits_is_given_at_once_and_drops_it() {
    let mut page = act_while_typed_waits("tx", |page| {
        let bar = middle(page, (800, 1000));
        click(page, bar);
    });
    assert_waiting_offset_dropped(&mut page, &[tx(900.0), tx(800.0)]);
}

/// Free, Tx=Rx and a Shift-click set the Tx offset, Rx=Tx and a click the Rx offset.
// Proves: TC-010-008-P
// Factor: input=freePressed; while a typed Tx offset waits, from the requirement
// Factor: input=txEqualsRx; while a typed Tx offset waits, from the requirement
// Factor: input=shiftClick; while a typed Tx offset waits, from the requirement
// Factor: input=rxEqualsTx; while a typed Rx offset waits, from the requirement
// Factor: input=click; while a typed Rx offset waits, from the requirement
#[test]
fn every_act_that_sets_the_offset_drops_the_typed_one_that_waits() {
    type Act = fn(&mut Page) -> StationAct;
    let acts: [(&str, Act); 5] = [
        ("tx", |page| {
            page.click(&a(&act("move_to_free_slot")));
            StationAct::MoveToFreeSlot(MoveToFreeSlot)
        }),
        ("tx", |page| {
            page.click(&a(&control("tx_equals_rx")));
            tx(1200.0)
        }),
        ("tx", |page| {
            let (x, y, hz) = spot(page, 0.7);
            page.click_at(x, y, "left", SHIFT);
            tx(hz)
        }),
        ("rx", |page| {
            page.click(&a(&control("rx_equals_tx")));
            rx(1500.0)
        }),
        ("rx", |page| {
            let (x, y, hz) = spot(page, 0.7);
            page.click_at(x, y, "left", 0);
            rx(hz)
        }),
    ];
    for (name, done) in acts {
        let mut wanted = None;
        let mut page = act_while_typed_waits(name, |page| wanted = Some(done(page)));
        let typed = if name == "tx" { tx(900.0) } else { rx(900.0) };
        let all = [typed, wanted.expect("the act is done")];
        assert_waiting_offset_dropped(&mut page, &all);
    }
}

/// A step of the Rx offset sets another value: the typed Tx offset still waits and is given.
// Proves: TC-010-008-E
// Factor: input=stepped; the other offset while a typed one waits, from the requirement
#[test]
fn a_step_of_the_other_offset_leaves_the_typed_one_that_waits() {
    let step = page_constant("RX_TX_STRIP", "STEP_HZ");
    let mut page = act_while_typed_waits("tx", |page| page.click(&a(&control("rx_plus"))));
    assert_eq!(acts(&mut page), vec![tx(900.0), rx(1200.0 + step)]);
    release(&mut page);
    assert_eq!(
        acts(&mut page),
        vec![tx(900.0), rx(1200.0 + step), tx(950.0)]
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

/// A place of the window.
type Spot = (f64, f64);

/// The left and the right end of a bar, just inside it: the one near its top, the other near its
/// bottom.
fn ends(page: &mut Page, (lo, hi): (i64, i64)) -> [Spot; 2] {
    let [left, top, right, bottom] = place(page, &slot(lo, hi));
    [(left + 1.5, top + 1.5), (right - 1.5, bottom - 1.5)]
}

/// The middle of a bar.
fn middle(page: &mut Page, (lo, hi): (i64, i64)) -> Spot {
    let [left, top, right, bottom] = place(page, &slot(lo, hi));
    ((left + right) / 2.0, (top + bottom) / 2.0)
}

/// The first pixel drawn as the gap between the bars of two touching slots: a mouse stands on whole
/// pixels, and the browser draws each edge of a bar at the whole pixel nearest to it.
fn gap(page: &mut Page, first: (i64, i64), second: (i64, i64)) -> Spot {
    let [_, top, first_right, bottom] = place(page, &slot(first.0, first.1));
    let [second_left, _, _, _] = place(page, &slot(second.0, second.1));
    let x = first_right.round();
    assert!(
        x < second_left.round(),
        "a pixel drawn between the bars: {first_right} to {second_left}"
    );
    (x, (top + bottom) / 2.0)
}

/// A click of the first button, without a key.
fn click(page: &mut Page, (x, y): Spot) {
    page.click_at(x, y, "left", 0);
}

/// The base station with these free slots on a touch device.
fn on_touch_device(slots: &[(i64, i64)]) -> Page {
    Page::open(Opening::new(shack_base(), base_with(free_slots(slots))).touch())
}

/// The first button goes down at one place and up at another, without a key.
fn press_and_release(page: &mut Page, from: Spot, to: Spot) {
    page.press_at(from.0, from.1, "left", 0);
    page.move_held_to(to.0, to.1);
    page.release_at(to.0, to.1, "left", 0);
}

/// Gives the page events of a pointer that the test makes itself, one after the other, each at the
/// element that lies at the place then. A `click` is a plain MouseEvent, which names no pointer.
fn dispatch(page: &mut Page, pointer: &str, events: &[&str], (x, y): Spot) {
    let events = Json::Array(events.iter().map(|kind| string(kind)).collect());
    page.eval(&format!(
        "(() => {{ for (const kind of {}) {{ \
         const at = {{ bubbles: true, cancelable: true, composed: true, view: window, \
           clientX: {x}, clientY: {y}, button: 0, buttons: kind === 'pointerdown' ? 1 : 0 }}; \
         const event = kind === 'click' ? new MouseEvent(kind, at) \
           : new PointerEvent(kind, {{ ...at, pointerId: 7, pointerType: {}, isPrimary: true }}); \
         document.elementFromPoint({x}, {y}).dispatchEvent(event); }} }})()",
        events.text(),
        quoted(pointer)
    ));
}

/// The next press redraws the bars: once the page has had it, the page itself gives the new
/// freeSlotStatus. `was_redrawn_at_release` tells whether this bar was there when the pointer went
/// up.
fn redraw_at_press(page: &mut Page, slots: &[(i64, i64)], shown: (i64, i64)) {
    let status = free_slots(slots);
    let message = values_message(Some(A), vec![(status.name().as_str(), status.json())]);
    page.eval(&format!(
        "(() => {{ window.wsjtRustTestRedrawn = null; \
         window.addEventListener('pointerdown', () => __wsjtRust.push({}), {{ once: true }}); \
         window.addEventListener('pointerup', () => {{ \
           window.wsjtRustTestRedrawn = Boolean(__wsjtRust.one({})); }}, \
           {{ capture: true, once: true }}); }})()",
        message.text(),
        quoted(&slot(shown.0, shown.1))
    ));
}

fn was_redrawn_at_release(page: &mut Page) -> bool {
    page.eval("window.wsjtRustTestRedrawn") == Json::Bool(true)
}

/// A new freeSlotStatus has redrawn the bars: this bar is there. For a mouse, whose button may stay
/// down as long as it likes; for a finger see `redraw_at_press`.
fn redraw(page: &mut Page, slots: &[(i64, i64)], shown: (i64, i64)) {
    page.station(A, vec![free_slots(slots)]);
    page.wait(
        &format!("__wsjtRust.one({})", quoted(&slot(shown.0, shown.1))),
        "the bars of the new status",
    );
}

/// At the left and at the right end of a bar, a click gives one SetTxOffset of the slot's lo_hz,
/// not of the frequency under the pointer, and nothing else; the Tx offset shows only as transmit
/// gives it.
// Proves: TC-010-008-P
// Factor: input=slotClicked
#[test]
fn a_click_at_either_end_of_a_bar_gives_one_set_tx_offset_of_its_low_end() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let [left, right] = ends(&mut page, (800, 1000));
    click(&mut page, left);
    assert_eq!(acts(&mut page), vec![tx(800.0)], "at the left end");
    click(&mut page, right);
    assert_eq!(
        acts(&mut page),
        vec![tx(800.0), tx(800.0)],
        "at the right end"
    );
    let field = a(&control("tx_offset"));
    assert_eq!(control_value(&mut page, &field).as_deref(), Some("1500"));
}

/// Everything is smaller than at full size. A click and a Shift-click near either end of the waterfall
/// and in its middle give the frequency under the pointer; a click near each end of a bar the slot of
/// the bar.
// Proves: TC-010-008-P, TC-010-008-E
// Factor: window=smallest
// Factor: window=smallest, input=shiftClick; from the requirement
// Factor: window=smallest, input=slotClicked; from the requirement
#[test]
fn in_the_smallest_window_the_pointer_gives_what_lies_under_it() {
    let mut page = Window::Smallest.open();
    page.station(A, vec![free_slots(&[(800, 1000)])]);
    page.settle();
    assert!(fraction(&mut page) < 0.99, "smaller than at full size");
    let mut wanted = Vec::new();
    for share in [0.03, 0.5, 0.97] {
        let (x, y, hz) = spot(&mut page, share);
        page.click_at(x, y, "left", 0);
        page.click_at(x, y, "left", SHIFT);
        wanted.extend([rx(hz), tx(hz)]);
        assert_eq!(acts(&mut page), wanted, "at {share} of the width");
    }
    let [left, _, right, _] = place(&mut page, &slot(800, 1000));
    let (middle_x, y) = middle(&mut page, (800, 1000));
    for x in [left + 1.5, middle_x, right - 1.5] {
        click(&mut page, (x, y));
        wanted.push(tx(800.0));
        assert_eq!(acts(&mut page), wanted, "on the bar at {x}");
    }
}

/// With Auto off again the same click gives its request: it was Auto that kept it back.
// Proves: TC-010-008-N
// Factor: input=slotClicked, autoOn=true
#[test]
fn with_auto_on_a_click_on_a_bar_gives_nothing_until_auto_is_off() {
    let mut page = open(with_station(
        base_with(free_slots(&[(800, 1000)])),
        StationValue::AutoOn(true),
    ));
    let [left, right] = ends(&mut page, (800, 1000));
    for end in [left, right] {
        click(&mut page, end);
        page.assert_no_post();
    }
    page.station(A, vec![StationValue::AutoOn(false)]);
    page.settle();
    click(&mut page, left);
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// Auto goes on between the press and the release: the click would give its request while Auto is
/// on.
// Proves: TC-010-008-E
// Factor: input=slotClicked, autoOn=true
#[test]
fn auto_going_on_between_press_and_release_on_a_bar_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let (x, y) = middle(&mut page, (800, 1000));
    page.press_at(x, y, "left", 0);
    page.station(A, vec![StationValue::AutoOn(true)]);
    page.settle();
    page.release_at(x, y, "left", 0);
    page.assert_no_post();
    page.station(A, vec![StationValue::AutoOn(false)]);
    page.settle();
    click(&mut page, (x, y));
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// The two bars are clicked where they meet, on either side of the gap.
// Proves: TC-010-008-P
// Factor: input=touchingSlotsClicked
#[test]
fn each_of_two_touching_bars_gives_the_low_end_of_its_own_slot() {
    let mut page = open(base_with(free_slots(&[(800, 900), (900, 1000)])));
    let [_, first] = ends(&mut page, (800, 900));
    let [second, _] = ends(&mut page, (900, 1000));
    click(&mut page, first);
    click(&mut page, second);
    assert_eq!(acts(&mut page), vec![tx(800.0), tx(900.0)]);
}

// Proves: TC-010-008-N
// Factor: input=touchingSlotsClicked
#[test]
fn a_click_in_the_gap_between_two_touching_bars_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 900), (900, 1000)])));
    let between = gap(&mut page, (800, 900), (900, 1000));
    click(&mut page, between);
    page.assert_no_post();
    let on = middle(&mut page, (900, 1000));
    click(&mut page, on);
    assert_eq!(acts(&mut page), vec![tx(900.0)]);
}

/// Left of the bar, right of it and above it; a click on the bar then gives its request.
// Proves: TC-010-008-N
// Factor: input=besideSlotClicked
#[test]
fn a_click_in_the_ruler_beside_a_bar_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let [left, top, right, _] = place(&mut page, &slot(800, 1000));
    let (x, y) = middle(&mut page, (800, 1000));
    for (side, at) in [
        ("left", (left - 2.0, y)),
        ("right", (right + 2.0, y)),
        ("above", (x, top - 2.0)),
    ] {
        click(&mut page, at);
        let given = page.posts();
        assert!(given.is_empty(), "{side} of the bar: {given:?}");
    }
    click(&mut page, (x, y));
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// The new status puts the bar of another slot under the pointer while the button is down.
// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_redraw_between_press_and_release_gives_the_slot_under_the_release() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let (x, y) = middle(&mut page, (800, 1000));
    page.press_at(x, y, "left", 0);
    redraw(&mut page, &[(700, 1100)], (700, 1100));
    page.release_at(x, y, "left", 0);
    assert_eq!(acts(&mut page), vec![tx(700.0)]);
}

/// The new status takes the bar away from under the pointer, or puts one there only after the
/// press: a click on a bar begins and ends on a bar.
// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_redraw_that_leaves_only_the_press_or_the_release_on_a_bar_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let (x, y) = middle(&mut page, (800, 1000));
    page.press_at(x, y, "left", 0);
    redraw(&mut page, &[(2000, 2200)], (2000, 2200));
    page.release_at(x, y, "left", 0);
    page.assert_no_post();

    page.press_at(x, y, "left", 0);
    redraw(&mut page, &[(800, 1000)], (800, 1000));
    page.release_at(x, y, "left", 0);
    page.assert_no_post();

    click(&mut page, (x, y));
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// Presses on the bar and releases beside it, then presses there and releases on the bar: neither
/// gives anything, nor does a press the page had not forgotten show.
#[track_caller]
fn assert_one_end_on_a_bar_gives_nothing(page: &mut Page, bar: Spot, name: &str, beside: Spot) {
    press_and_release(page, bar, beside);
    let given = page.posts();
    assert!(given.is_empty(), "from the bar to {name}: {given:?}");
    press_and_release(page, beside, bar);
    let given = page.posts();
    assert!(given.is_empty(), "from {name} to the bar: {given:?}");
}

/// In the ruler and in the waterfall, both ways; a click on the bar then gives its request.
// Proves: TC-010-008-N
// Factor: input=slotClicked
#[test]
fn a_press_and_a_release_of_which_one_alone_is_on_a_bar_give_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let bar = middle(&mut page, (800, 1000));
    let [left, _, _, _] = place(&mut page, &slot(800, 1000));
    let ruler = (left - 10.0, bar.1);
    let (x, y, _) = spot(&mut page, 0.4);
    assert_one_end_on_a_bar_gives_nothing(&mut page, bar, "the ruler", ruler);
    assert_one_end_on_a_bar_gives_nothing(&mut page, bar, "the waterfall", (x, y));
    click(&mut page, bar);
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

// Proves: TC-010-008-N
// Factor: input=touchingSlotsClicked
#[test]
fn a_press_or_a_release_in_the_gap_with_the_other_on_a_bar_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 900), (900, 1000)])));
    let bar = middle(&mut page, (800, 900));
    let between = gap(&mut page, (800, 900), (900, 1000));
    assert_one_end_on_a_bar_gives_nothing(&mut page, bar, "the gap", between);
    click(&mut page, bar);
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_press_on_one_bar_released_on_another_gives_the_slot_of_the_release() {
    let mut page = open(base_with(free_slots(&[(800, 1000), (2000, 2200)])));
    let from = middle(&mut page, (800, 1000));
    let to = middle(&mut page, (2000, 2200));
    press_and_release(&mut page, from, to);
    assert_eq!(acts(&mut page), vec![tx(2000.0)]);
}

/// One way for each: Shift, Ctrl, Alt and the Windows key held, the other button and the middle
/// one. A click without them then gives its request.
// Proves: TC-010-008-N
// Factor: input=slotClicked
#[test]
fn a_key_held_or_the_other_button_on_a_bar_gives_nothing() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let (x, y) = middle(&mut page, (800, 1000));
    for (button, modifiers) in [
        ("left", SHIFT),
        ("left", CTRL),
        ("left", ALT),
        ("left", META),
        ("right", 0),
        ("middle", 0),
    ] {
        page.click_at(x, y, button, modifiers);
        let given = page.posts();
        assert!(given.is_empty(), "{button} with {modifiers}: {given:?}");
    }
    click(&mut page, (x, y));
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

// Proves: TC-010-008-P
// Factor: input=slotClicked
#[test]
fn a_tap_on_a_bar_gives_one_set_tx_offset_of_its_low_end() {
    let mut page = on_touch_device(&[(800, 1000)]);
    let (x, y) = middle(&mut page, (800, 1000));
    page.touch_start(x, y);
    page.touch_end();
    assert_eq!(page.one_post().station_act(), tx(800.0));
}

/// Some browsers name no pointer at the click of a tap: its press and its release alone say that it
/// is a finger's.
// Proves: TC-010-008-P
// Factor: input=slotClicked
#[test]
fn a_tap_on_a_bar_whose_click_names_no_pointer_gives_one_set_tx_offset_of_its_low_end() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let bar = middle(&mut page, (800, 1000));
    dispatch(
        &mut page,
        "touch",
        &["pointerdown", "pointerup", "click"],
        bar,
    );
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

// Proves: TC-010-008-P
// Factor: input=click
#[test]
fn a_tap_in_the_waterfall_whose_click_names_no_pointer_gives_one_set_rx_offset() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let (x, y, hz) = spot(&mut page, 0.4);
    dispatch(
        &mut page,
        "touch",
        &["pointerdown", "pointerup", "click"],
        (x, y),
    );
    assert_eq!(acts(&mut page), vec![rx(hz)]);
}

/// The browser takes a touch away, as when it scrolls the page by it: that is no tap, and the next
/// click of the mouse goes by its own place, on the bar and in the waterfall.
// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_click_of_the_mouse_after_a_cancelled_touch_gives_its_own_one_request() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let bar = middle(&mut page, (800, 1000));
    let (x, y, hz) = spot(&mut page, 0.7);
    dispatch(
        &mut page,
        "touch",
        &["pointerdown", "pointercancel"],
        (x, y),
    );
    page.assert_no_post();
    click(&mut page, bar);
    assert_eq!(acts(&mut page), vec![tx(800.0)], "on the bar");
    dispatch(&mut page, "touch", &["pointerdown", "pointercancel"], bar);
    click(&mut page, (x, y));
    assert_eq!(acts(&mut page), vec![tx(800.0), rx(hz)], "in the waterfall");
}

/// The release of a press may never reach the page. The next click on a bar is one click.
// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_click_on_a_bar_after_a_press_without_a_release_gives_one_request() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let bar = middle(&mut page, (800, 1000));
    dispatch(&mut page, "mouse", &["pointerdown"], bar);
    page.assert_no_post();
    dispatch(
        &mut page,
        "mouse",
        &["pointerdown", "pointerup", "click"],
        bar,
    );
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// The new status puts the bar of another slot under the finger while it is down.
// Proves: TC-010-008-E
// Factor: input=slotClicked
#[test]
fn a_redraw_during_a_tap_gives_the_slot_under_its_end() {
    let mut page = on_touch_device(&[(800, 1000)]);
    let (x, y) = middle(&mut page, (800, 1000));
    redraw_at_press(&mut page, &[(700, 1100)], (700, 1100));
    page.touch_start(x, y);
    page.touch_end();
    assert_eq!(page.one_post().station_act(), tx(700.0));
    assert!(
        was_redrawn_at_release(&mut page),
        "the new bar is there before the finger goes up"
    );
}

/// Close under the lower edge of a bar, and close under the ruler beside it: the browser may give a
/// tap to a place nearby, but the waterfall is what lies under the finger. Every place is tapped
/// before any is judged, so that a failure names them all.
// Proves: TC-010-008-E
// Factor: input=click
#[test]
fn a_tap_in_the_waterfall_close_under_a_bar_or_the_ruler_gives_the_frequency_under_it() {
    let mut wrong = Vec::new();
    for (under, beside_px) in [("the bar", 0.0), ("the ruler beside the bar", 100.0)] {
        for below_px in [1.0, 2.0, 4.0, 8.0] {
            let mut page = on_touch_device(&[(800, 1000)]);
            let [left, _, right, bottom] = place(&mut page, &slot(800, 1000));
            let x = ((left + right) / 2.0).round() + beside_px;
            let hz = hz_at(&mut page, x).round();
            page.tap_at(x, bottom + below_px);
            let given = acts(&mut page);
            if given != [rx(hz)] {
                wrong.push(format!("{below_px} px under {under}, {hz} Hz: {given:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "taps in the waterfall: {wrong:#?}");
}

/// Close to the bar on either side, and well away from it; a tap on the bar then gives its request.
// Proves: TC-010-008-N
// Factor: input=besideSlotClicked
#[test]
fn a_tap_in_the_ruler_beside_a_bar_gives_nothing() {
    let mut page = on_touch_device(&[(800, 1000)]);
    let [left, _, right, _] = place(&mut page, &slot(800, 1000));
    let (x, y) = middle(&mut page, (800, 1000));
    for beside_px in [2.0, 8.0, 200.0] {
        for (side, at) in [("left", left - beside_px), ("right", right + beside_px)] {
            page.tap_at(at, y);
            let given = page.posts();
            assert!(given.is_empty(), "{beside_px} px {side}: {given:?}");
        }
    }
    page.tap_at(x, y);
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// 1 px above the bar, still in the ruler; a tap on the bar then gives its request.
// Proves: TC-010-008-N
// Factor: input=besideSlotClicked
#[test]
fn a_tap_in_the_ruler_close_above_a_bar_gives_nothing() {
    let mut page = on_touch_device(&[(800, 1000)]);
    let [_, top, _, _] = place(&mut page, &slot(800, 1000));
    let (x, y) = middle(&mut page, (800, 1000));
    let above = top - 1.0;
    let [left, ruler_top, right, ruler_bottom] = place(&mut page, &a(".ruler"));
    assert!(
        left <= x && x < right && ruler_top <= above && above < ruler_bottom,
        "the place tapped is in the ruler: {above} in {ruler_top} to {ruler_bottom}"
    );
    page.tap_at(x, above);
    page.assert_no_post();
    page.tap_at(x, y);
    assert_eq!(acts(&mut page), vec![tx(800.0)]);
}

/// The pointer over a bar with Auto on, off and on again.
// Proves: TC-010-008-P
// Factor: input=slotClicked, autoOn=true
#[test]
fn the_pointer_over_a_bar_is_the_hand_only_while_auto_is_off() {
    let mut page = open(with_station(
        base_with(free_slots(&[(800, 1000)])),
        StationValue::AutoOn(true),
    ));
    let (x, y) = middle(&mut page, (800, 1000));
    for auto_on in [true, false, true] {
        page.station(A, vec![StationValue::AutoOn(auto_on)]);
        page.settle();
        let shape = pointer_shape(&mut page, x, y);
        assert_eq!(shape == "pointer", !auto_on, "Auto {auto_on}: {shape}");
    }
}

/// By keyboard the Tx offset is typed in the strip: the bar is no Tab stop, and it shows no help,
/// neither its own nor one of what it lies in.
// Proves: TC-010-008-N
// Factor: input=slotClicked
#[test]
fn a_bar_has_no_tab_stop_and_no_help() {
    let mut page = open(base_with(free_slots(&[(800, 1000)])));
    let bar = quoted(&slot(800, 1000));
    let stops = page.eval(&format!(
        "(() => {{ const e = __wsjtRust.one({bar}); \
         return [e, ...e.querySelectorAll('*')].filter(one => one.tabIndex >= 0).length; }})()"
    ));
    assert_eq!(number(&stops), 0.0, "Tab stops of the bar");
    let help = page.eval(&format!(
        "__wsjtRust.one({bar}).closest('[title]')?.title ?? null"
    ));
    assert_eq!(help, Json::Null, "the help of the bar");
}

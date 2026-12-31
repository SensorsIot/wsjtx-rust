use crate::prelude::*;
use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_transmit::TransmitterRefusal;
use wsjt_rust_ui::{RankedMessageRef, StationAct, StationChosen, TransmitCondition};

// The operator needs to know when the station is actually on the air, even during Tune.
// Proves: TC-111-026
#[test]
fn the_transmission_starts_and_ends_independently_of_permission_and_tune() {
    let mut page = open_base();
    let status = a(&line("tx_line"));
    let bar = a(&value("period_gone_pct"));
    let check = |page: &mut Page, text: &str, state: &str| {
        page.settle();
        assert!(page.visible(&status), "the transmit line is visible");
        assert_eq!(page.shown_text(&status), text);
        assert_eq!(page.attr(&bar, "data-state").as_deref(), Some(state));
    };

    check(&mut page, "Tx on", "green");
    page.station(
        A,
        vec![StationValue::OnAir(true), StationValue::PeriodGonePct(37)],
    );
    check(&mut page, "Tx on · on the air", "red");
    page.advance(500);
    assert_eq!(page.attr(&bar, "value").as_deref(), Some("37"));
    page.station(A, vec![StationValue::OnAir(false)]);
    check(&mut page, "Tx on", "green");
    page.station(A, vec![StationValue::TuneOn(true)]);
    check(&mut page, "Tx on · Tune", "green");
    page.station(A, vec![StationValue::OnAir(true)]);
    check(&mut page, "Tx on · Tune · on the air", "red");
    page.station(
        A,
        vec![
            StationValue::OnAir(false),
            StationValue::TuneOn(false),
            StationValue::TransmitCondition(TransmitCondition::Halted),
            StationValue::EmergencyHaltCause(Some(HaltCause::SwrFault)),
            StationValue::TransmitterRefusal(Some(TransmitterRefusal::SwrFaultLasts)),
        ],
    );
    check(&mut page, "Tx off · halted · SWR fault · not sent: the SWR fault lasts; give a Tune once the antenna is right", "green");
    page.assert_no_post();
    drop(page);

    let mut phone = fit::Window::Phone.open();
    phone.station(A, vec![StationValue::OnAir(true)]);
    check(&mut phone, "Tx on · on the air", "red");
    phone.station(A, vec![StationValue::OnAir(false)]);
    check(&mut phone, "Tx on", "green");
    phone.assert_no_post();
}

// A reused message number must never redirect a call from an older Rx Frequency row to another station.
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
    assert_eq!(post.station.as_deref(), Some("A"));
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
// have Tx=Rx also while Auto is on, when every other offset control would disturb Auto.
// Proves: TC-050-012
#[test]
fn the_slot_at_release_sets_tx_free_reports_a_refusal_and_auto_leaves_only_tx_equals_rx() {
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
    page.station(A, vec![slots(1050)]);
    page.settle();
    page.assert_no_post();
    page.release_at(x, y, "left", 0);
    assert_eq!(
        page.one_post().station_act(),
        StationAct::SetTxOffset(SetTxOffset {
            frequency_hz: 1050.0
        })
    );

    page.station(A, vec![StationValue::TxOffset(1050.0)]);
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

    page.station(A, vec![StationValue::AutoOn(true)]);
    page.settle();
    page.click_at(x, y, "left", 0);
    page.settle();
    assert_eq!(page.posts().len(), 3, "Auto holds manual Tx changes");
    let others = [
        control("rx_minus"),
        control("rx_offset"),
        control("rx_plus"),
        control("tx_minus"),
        control("tx_offset"),
        control("tx_plus"),
        act("move_to_free_slot"),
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
}

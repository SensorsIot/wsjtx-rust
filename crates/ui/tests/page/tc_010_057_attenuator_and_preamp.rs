//! TC-010-057: the button of the attenuator and the sign of the preamp of the radio ('CL-010-16').

use crate::prelude::*;
use wsjt_rust_radiocontroller::{AttenuatorRefusal, SetAttenuator};
use wsjt_rust_ui::StationAct;

/// The button of the attenuator of OwnStation A.
fn button() -> String {
    a(&act("set_attenuator"))
}

/// The radio reports these, and the page has shown them.
fn report(page: &mut Page, values: Vec<StationValue>) {
    page.own_station(A, values);
    page.settle();
}

/// The text of the button and whether it is shown as pressed; none while it is not there.
fn button_shown(page: &mut Page) -> Option<(String, bool)> {
    let button = button();
    page.visible(&button).then(|| {
        let pressed = page.attr(&button, "aria-pressed");
        (page.shown_text(&button), pressed.as_deref() == Some("true"))
    })
}

/// The sign of the preamp; none while it is not there.
fn preamp_shown(page: &mut Page) -> Option<String> {
    let sign = a(&value("actual_preamp"));
    page.visible(&sign).then(|| page.shown_text(&sign))
}

/// The colour that fills the button.
fn filling(page: &mut Page) -> Json {
    page.eval(&format!(
        "getComputedStyle(__wsjtRust.one({})).backgroundColor",
        quoted(&button())
    ))
}

// The operator must see whether the attenuator or a preamp is on, since it alters which
// OtherStations are heard, and must find no button where the radio does not tell its attenuator.
// Proves: TC-010-057
#[test]
fn the_button_and_the_sign_show_what_the_radio_has_and_nothing_it_does_not_tell() {
    let mut page = open_base();
    let on = Some(("ATT 20 dB".to_owned(), true));
    let off = Some(("ATT".to_owned(), false));
    let preamp_on = |text: &str| Some(text.to_owned());
    let cases = [
        (Some(20), Some(0), on.clone(), None),
        (Some(0), Some(0), off.clone(), None),
        (Some(0), Some(1), off, preamp_on("P.AMP 1")),
        (Some(20), Some(2), on, preamp_on("P.AMP 2")),
        (None, None, None, None),
    ];
    for (attenuator_db, preamp, button, sign) in cases {
        let given = vec![
            StationValue::ActualAttenuatorDb(attenuator_db),
            StationValue::ActualPreamp(preamp),
        ];
        report(&mut page, given);
        let when = format!("attenuator {attenuator_db:?}, preamp {preamp:?}");
        assert_eq!(button_shown(&mut page), button, "{when}");
        assert_eq!(preamp_shown(&mut page), sign, "{when}");
        if attenuator_db.is_none() {
            let text = page.shown_text(&a(&part("controls")));
            assert!(
                !text.contains("ATT") && !text.contains("P.AMP"),
                "no mark of what is not told: {text}"
            );
        }
    }
}

// One press must ask for the other end, also while Auto works; the button must show what the radio
// has and never what was only asked for, or the operator trusts a switch that never happened.
// Proves: TC-010-057
#[test]
fn a_press_asks_for_the_other_end_and_the_button_changes_only_with_the_radio() {
    let mut page = open_base();
    let radio_has = |db| StationValue::ActualAttenuatorDb(Some(db));
    report(&mut page, vec![radio_has(0), StationValue::AutoOn(true)]);
    let off = Some(("ATT".to_owned(), false));
    let on = Some(("ATT 20 dB".to_owned(), true));
    let empty = filling(&mut page);

    page.click(&button());
    let asked = StationAct::SetAttenuator(SetAttenuator { on: true });
    assert_eq!(page.one_post().station_act(), asked);
    assert_eq!(button_shown(&mut page), off, "not yet reported on");
    assert_eq!(filling(&mut page), empty, "not yet reported on");
    report(&mut page, vec![radio_has(20)]);
    assert_eq!(button_shown(&mut page), on);
    assert_ne!(filling(&mut page), empty, "filled while it is on");

    page.click(&button());
    let posts = page.posts();
    assert_eq!(posts.len(), 2, "one act for each press: {posts:?}");
    let asked = StationAct::SetAttenuator(SetAttenuator { on: false });
    assert_eq!(posts[1].station_act(), asked);
    assert_eq!(button_shown(&mut page), on, "not yet reported off");
    report(&mut page, vec![radio_has(0)]);
    assert_eq!(button_shown(&mut page), off);
    assert_eq!(filling(&mut page), empty, "filled only while it is on");
}

// The operator must learn each time why his press switched nothing, or he takes the button for
// broken; and an old reason must not stand beside a new request.
// Proves: TC-010-057
#[test]
fn a_press_not_carried_out_shows_its_reason_in_words_until_the_next_request() {
    let mut page = open_base();
    report(&mut page, vec![StationValue::ActualAttenuatorDb(Some(0))]);
    let refusals = [
        (AttenuatorRefusal::NotTaken, "not_taken"),
        (AttenuatorRefusal::NoLink, "no_link"),
    ];
    for (refusal, literal) in refusals {
        let words = in_words(&mut page, "attenuator_refusal", literal);
        page.click(&button());
        let refused = StationValue::AttenuatorRefusal(Some(refusal));
        report(&mut page, vec![refused]);
        assert_eq!(page.shown_text(&result_a()), words, "{literal}");

        page.eval("__wsjtRust.answer('set_attenuator', { hold: true })");
        page.click(&button());
        let result = page.text(&result_a()).unwrap_or_default();
        assert_eq!(result, "", "{literal}: the next request empties it");
        release(&mut page);
        assert_eq!(page.shown_text(&result_a()), words, "{literal}: again");
    }
}

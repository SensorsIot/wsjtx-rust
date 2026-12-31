//! TC-010-057: the attenuator and the preamp of the radio shown while they are on ('CL-010-16').

use crate::prelude::*;

/// The signs of the attenuator and the preamp the operator sees; none while it is not there.
fn signs(page: &mut Page) -> [Option<String>; 2] {
    page.settle();
    ["actual_attenuator_db", "actual_preamp"].map(|name| {
        let sign = a(&value(name));
        page.visible(&sign).then(|| page.shown_text(&sign))
    })
}

// The operator must see that the attenuator or a preamp is on, since it alters which stations are
// heard, and must not be bothered by a mark while both are off or the radio does not tell them.
// Proves: TC-010-057
#[test]
fn a_sign_shows_while_the_attenuator_or_a_preamp_is_on_and_nothing_otherwise() {
    let mut page = open_base();
    let on = |text: &str| Some(text.to_owned());
    let cases = [
        (Some(20), Some(0), [on("ATT 20 dB"), None]),
        (Some(0), Some(0), [None, None]),
        (Some(0), Some(1), [None, on("P.AMP 1")]),
        (Some(20), Some(2), [on("ATT 20 dB"), on("P.AMP 2")]),
        (None, None, [None, None]),
    ];
    for (attenuator_db, preamp, expected) in cases {
        let given = vec![
            StationValue::ActualAttenuatorDb(attenuator_db),
            StationValue::ActualPreamp(preamp),
        ];
        page.station(A, given);
        let shown = signs(&mut page);
        assert_eq!(
            shown, expected,
            "attenuator {attenuator_db:?}, preamp {preamp:?}"
        );
        if expected == [None, None] {
            let text = page.shown_text(&a(&part("controls")));
            assert!(
                !text.contains("ATT ") && !text.contains("P.AMP"),
                "no mark of what is off or not told: {text}"
            );
        }
    }
}

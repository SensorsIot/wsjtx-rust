//! DetailTests of the FlexRadio's seam without a FlexRadio.

use wsjt_rust_radiocontroller::{FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, SessionEnd};

use super::NoFlexRadio;

fn nowhere() -> FlexPlace {
    FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    }
}

#[test]
fn every_search_and_every_attempt_ends_without_a_radio() {
    let mut radio = NoFlexRadio::default();
    radio.begin_search(nowhere());
    let not_found = vec![FlexReport::Ended(SessionEnd::RadioNotFound)];
    assert_eq!(radio.reports(), not_found);
    assert_eq!(radio.reports(), vec![]);
    radio.begin_attempt(FlexSetup {
        place: nowhere(),
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    assert_eq!(radio.reports(), not_found);
}

#[test]
fn a_close_drops_what_was_not_taken() {
    let mut radio = NoFlexRadio::default();
    radio.begin_search(nowhere());
    radio.close();
    assert_eq!(radio.reports(), vec![FlexReport::Closed]);
}

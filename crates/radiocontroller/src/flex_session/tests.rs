use super::*;
use crate::flex_radio::OperatingSystemFlexRadio;

fn session() -> FlexSession {
    FlexSession::new(Box::new(OperatingSystemFlexRadio))
}

fn place() -> FlexPlace {
    FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    }
}

#[test]
fn a_search_and_an_attempt_find_no_flexradio_once() {
    let not_found = [FlexReport::Ended(SessionEnd::RadioNotFound)];
    let mut session = session();
    assert!(session.reports().is_empty());
    session.begin_search(place());
    assert_eq!(session.reports(), not_found);
    assert!(session.reports().is_empty());
    session.begin_attempt(FlexSetup {
        place: place(),
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    assert_eq!(session.reports(), not_found);
}

#[test]
fn a_close_drops_what_was_reported_before() {
    let mut session = session();
    session.begin_search(place());
    session.close();
    assert_eq!(session.reports(), [FlexReport::Closed]);
}

use super::*;
use crate::callsign_table::CallsignTable;
use crate::pack::pack;
use crate::unpack::{unpack, KnownCallsigns};

/// The fields of a text as they are received, with the callsigns learned before.
fn fields_of(text: &str, learned: &[&str]) -> Option<PayloadFields> {
    let mut table = CallsignTable::default();
    for callsign in learned {
        table.learn(callsign, "");
    }
    let packed = pack(text, &table).expect("a text of WSJT-X");
    let known = KnownCallsigns { own: "", other: "" };
    unpack(packed.payload, &table, known)
        .expect("a message")
        .fields
}

#[test]
fn the_from_names_the_station_heard() {
    for (text, decoded, heard) in [
        ("CQ W9XYZ EN37", true, Some("W9XYZ")),
        ("K1ABC W9XYZ/R R EN37", true, Some("W9XYZ/R")),
        ("W9XYZ K1ABC -10", false, None),
        ("CQ PJ4/K1ABC", true, Some("PJ4/K1ABC")),
        ("W9XYZ <PJ4/K1ABC> RR73", true, None),
        ("TNX BOB 73", true, None),
    ] {
        let fields = fields_of(text, &["PJ4/K1ABC"]);
        let told = told_by(fields.as_ref(), "K1ABC");
        assert_eq!((told.decoded, told.heard), (decoded, heard), "{text}");
    }
}

#[test]
fn a_hashed_from_is_the_shacks_by_what_it_shows() {
    let fields = fields_of("W9XYZ <PJ4/K1ABC> RR73", &["PJ4/K1ABC"]);
    assert!(!told_by(fields.as_ref(), "PJ4/K1ABC").decoded);
    let fields = fields_of("W9XYZ <PJ4/K1ABC> RR73", &[]);
    assert!(told_by(fields.as_ref(), "PJ4/K1ABC").decoded);
}

#[test]
fn rx_frequency_shows_what_is_near_and_what_is_for_the_shack() {
    let routing = Routing {
        own_callsign: "K1ABC/P",
        other_callsign: "W9XYZ",
        rx_offset_hz: 1500,
        activity: Activity::None,
    };
    let hound = Routing {
        activity: Activity::Hound,
        ..routing
    };
    for (text, frequency_hz, shown, shown_to_hound) in [
        ("CQ G4AAA IO91", 1510.4, true, false),
        ("CQ G4AAA IO91", 1510.5, false, false),
        ("0123456789ABCDEF01", 1500.0, false, false),
        ("K1ABC/P G4AAA -10", 2000.0, true, true),
        ("<K1ABC/P> G4AAA", 2000.0, true, true),
        ("K1ABC G4AAA -10", 2000.0, false, false),
        ("K1ABC <W9XYZ> -10", 2000.0, true, true),
        ("G4AAA K1ABC/P 73", 2000.0, false, false),
    ] {
        assert_eq!(
            (
                is_for_rx_frequency(text, frequency_hz, &routing),
                is_for_rx_frequency(text, frequency_hz, &hound)
            ),
            (shown, shown_to_hound),
            "{text}"
        );
    }
}

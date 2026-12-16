use super::*;

const PERIOD_MS: i64 = operating_mode_figures::FT8_PERIOD_MS;

fn kept(texts: &[&str]) -> Vec<String> {
    let mut periods = PreviousPeriods::default();
    periods.begin_run(0, FT8DecoderRun::First);
    for (place, text) in texts.iter().enumerate() {
        periods.keep(text, 0.0, 1000.0 + 100.0 * place as f64);
    }
    periods.begin_run(2 * PERIOD_MS, FT8DecoderRun::First);
    (0..periods.earlier_count())
        .filter_map(|number| periods.earlier(number))
        .map(|earlier| earlier.words)
        .collect()
}

#[test]
fn a_message_is_kept_by_its_callsigns_and_grid() {
    let texts = [
        "CQ K1ABC FN42",
        "CQ DX K1ABC FN42",
        "K1ABC W9XYZ EN37",
        "K1ABC W9XYZ -05",
        "K1ABC W9XYZ RR73",
        "K1ABC/P W9XYZ EN37",
        "<PJ4/K1ABC> W9XYZ",
        "HELLO",
    ];
    assert_eq!(
        kept(&texts),
        [
            "CQ K1ABC FN42",
            "K1ABC W9XYZ EN37",
            "K1ABC W9XYZ",
            "K1ABC W9XYZ RR73",
            "HELLO"
        ]
    );
}

#[test]
fn the_messages_of_the_other_parity_stay() {
    let mut periods = PreviousPeriods::default();
    periods.begin_run(0, FT8DecoderRun::First);
    periods.keep("CQ K1ABC FN42", 0.0, 1000.0);
    periods.begin_run(PERIOD_MS, FT8DecoderRun::First);
    assert_eq!(periods.earlier_count(), 0);
    periods.keep("CQ W9XYZ EN37", 0.0, 1000.0);
    periods.begin_run(2 * PERIOD_MS, FT8DecoderRun::First);
    periods.begin_run(2 * PERIOD_MS, FT8DecoderRun::Final);
    let words = periods.earlier(0).map(|earlier| earlier.words);
    assert_eq!(words.as_deref(), Some("CQ K1ABC FN42"));
}

#[test]
fn a_station_decoded_again_is_not_tried() {
    let mut periods = PreviousPeriods::default();
    periods.begin_run(0, FT8DecoderRun::First);
    periods.keep("CQ K1ABC FN42", 0.0, 1000.0);
    periods.keep("CQ W9XYZ EN37", 0.0, 1500.0);
    periods.begin_run(2 * PERIOD_MS, FT8DecoderRun::First);
    periods.keep("G4ABC K1ABC -05", 0.0, 1003.0);
    periods.keep("G4ABC W9XYZ -05", 0.0, 1503.5);
    let tried: Vec<bool> = (0..2).map(|n| periods.earlier(n).is_some()).collect();
    assert_eq!(tried, [false, true]);
}

#[test]
fn callsigns_are_told_from_other_words() {
    for word in ["K1ABC", "PJ4/K1ABC", "K1ABC/P", "QU1RK", "9A1A"] {
        assert!(is_callsign(word), "{word}");
    }
    for word in [
        "FN42",
        "Q1ABC",
        "K1ABCD",
        "KABC",
        "1234567",
        "K1ABC.",
        "VERYLONG/K1ABC",
    ] {
        assert!(!is_callsign(word), "{word}");
    }
}

//! TC-009-004 'DecodedMessages across a loss of the slice audio and a band change' (CL-008-03).

mod common;

use common::*;
use wsjt_rust_bandpicture::kept_messages::{MAXIMUM_KEPT, MINIMUM_KEPT};
use wsjt_rust_bandpicture::*;

fn marked(message: DecodedMessage) -> DecodedMessage {
    DecodedMessage {
        for_rx_frequency: true,
        ..message
    }
}

/// What each reader got, in the order it got it.
struct ByReader {
    qso: Vec<Given>,
    ranking: Vec<Given>,
    rx_frequency: Vec<Given>,
    shack_log: Vec<Given>,
}

fn by_reader(given: Vec<Given>) -> ByReader {
    let mut by = ByReader {
        qso: Vec::new(),
        ranking: Vec::new(),
        rx_frequency: Vec::new(),
        shack_log: Vec::new(),
    };
    for g in given {
        match g {
            Given::Qso(_) | Given::QsoPeriodDecoded(_) => by.qso.push(g),
            Given::RxFrequency(_) | Given::RxFrequencyNewSource => by.rx_frequency.push(g),
            Given::Ranking(_) | Given::RankingPeriodDecoded(_) | Given::RankingNewSource => {
                by.ranking.push(g)
            }
            Given::ShackLogDecode(_) | Given::ShackLogCleared(_) => by.shack_log.push(g),
        }
    }
    by
}

fn log_decode(message: &DecodedMessage, letter: &str, mode: OperatingMode) -> Given {
    Given::ShackLogDecode(StationDecode {
        station_letter: letter.into(),
        operating_mode: mode,
        decoded_message: message.clone(),
    })
}

fn cleared(letter: &str) -> Given {
    Given::ShackLogCleared(DecodesCleared {
        station_letter: letter.into(),
    })
}

fn numbers(bench: &Bench) -> Vec<u32> {
    let kept = bench.bp.decoded_messages().iter();
    kept.map(|m| m.message_number).collect()
}

// Proves: TC-009-004-P
#[test]
fn messages_are_kept_by_number_and_given_to_each_reader_in_order() {
    let mut b = Bench::default();
    b.at_decoder_run(13_000);
    b.make_run();
    let first = b.decode(cq(OTHER, Some("FN42")));
    let second = b.decode(marked(with_report(SHACK, OTHER)));
    let period = b.end_run().expect("a PeriodDecoded");
    b.at_decoder_run(28_000);
    b.make_run();
    let third = b.decode(with_grid("HB9XYZ", "DL1AA", "JO31"));
    let next_period = b.end_run().expect("a PeriodDecoded");

    assert_eq!(
        b.bp.decoded_messages(),
        [first.clone(), second.clone(), third.clone()]
    );
    assert_eq!(numbers(&b), [0, 1, 2]);
    assert!(b.bp.receive_ready());
    let by = by_reader(b.take_given());
    assert_eq!(
        by.qso,
        [
            Given::Qso(first.clone()),
            Given::Qso(second.clone()),
            Given::QsoPeriodDecoded(period),
            Given::Qso(third.clone()),
            Given::QsoPeriodDecoded(next_period),
        ]
    );
    assert_eq!(
        by.ranking,
        [
            Given::RankingNewSource,
            Given::Ranking(first.clone()),
            Given::Ranking(second.clone()),
            Given::RankingPeriodDecoded(period),
            Given::Ranking(third.clone()),
            Given::RankingPeriodDecoded(next_period),
        ]
    );
    assert_eq!(
        by.rx_frequency,
        [
            Given::RxFrequencyNewSource,
            Given::RxFrequency(second.clone())
        ]
    );
    let log = [first, second, third].map(|m| log_decode(&m, "A", OperatingMode::Ft8));
    assert_eq!(by.shack_log, log);
}

// Factor: sourceEvent=noEvent; the QSO before ranking, from the requirement
// Proves: TC-009-004-P
#[test]
fn the_qso_has_each_message_and_each_period_decoded_before_ranking() {
    let mut b = Bench::default();
    b.at_decoder_run(13_000);
    b.make_run();
    let first = b.decode(cq(OTHER, Some("FN42")));
    let second = b.decode(with_report(SHACK, OTHER));
    let period = b.end_run().expect("a PeriodDecoded");
    let given = b.take_given();
    let at = |item: &Given| {
        let found = given.iter().position(|g| g == item);
        found.unwrap_or_else(|| panic!("{item:?} given in {given:?}"))
    };
    for (to_qso, to_ranking) in [
        (Given::Qso(first.clone()), Given::Ranking(first)),
        (Given::Qso(second.clone()), Given::Ranking(second)),
        (
            Given::QsoPeriodDecoded(period),
            Given::RankingPeriodDecoded(period),
        ),
    ] {
        assert!(at(&to_qso) < at(&to_ranking), "{to_qso:?} first: {given:?}");
    }
}

// Factor: operatingMode=ft4
// Proves: TC-009-004-P
#[test]
fn station_decode_carries_its_letter_and_ft4() {
    let mut setup = Setup::default();
    setup.station.operating_mode = OperatingMode::Ft4;
    setup.station.station_letter = "C".into();
    let mut b = Bench::new(setup);
    let heard = b.hear(vec![cq(OTHER, None)]);
    let by = by_reader(b.take_given());
    assert_eq!(
        by.shack_log,
        [log_decode(&heard[0], "C", OperatingMode::Ft4)]
    );
}

// Factor: sourceEvent=newSourceGiven
// Proves: TC-009-004-P
#[test]
fn new_source_drops_the_kept_messages_and_numbers_start_from_0() {
    let mut b = Bench::default();
    b.hear(vec![cq(OTHER, None), cq("DL1AA", None)]);
    b.take_given();
    b.slice_audio_starts_anew();
    assert_eq!(b.bp.decoded_messages(), []);
    let heard = b.hear(vec![marked(cq("F5XX", None))]);
    assert_eq!(b.bp.decoded_messages(), heard);
    assert_eq!(numbers(&b), [0]);
    let by = by_reader(b.take_given());
    assert_eq!(
        by.ranking,
        [Given::RankingNewSource, Given::Ranking(heard[0].clone())]
    );
    assert_eq!(
        by.rx_frequency,
        [
            Given::RxFrequencyNewSource,
            Given::RxFrequency(heard[0].clone())
        ]
    );
}

// Factor: sourceEvent=receiveHalted
// Proves: TC-009-004-P
#[test]
fn receive_halted_drops_the_kept_messages_and_the_next_source_starts_anew() {
    let mut b = Bench::default();
    b.at_decoder_run(13_000);
    // The run in work is withdrawn by the halt: its period is never done.
    b.make_run();
    b.decode(cq(OTHER, None));
    b.take_given();
    b.receive_halts();
    assert!(!b.bp.receive_ready());
    assert_eq!(b.bp.decoded_messages(), []);
    b.end_run();
    assert_eq!(b.take_given(), [], "a halt gives the readers no item");

    b.at(20_000);
    b.receive_starts();
    assert!(b.bp.receive_ready());
    let heard = b.hear(vec![cq("DL1AA", None)]);
    assert_eq!(b.bp.decoded_messages(), heard);
    assert_eq!(numbers(&b), [0]);
    assert_eq!(
        by_reader(b.take_given()).ranking,
        [Given::RankingNewSource, Given::Ranking(heard[0].clone())]
    );
}

// Factor: bandEvent=bandChanged
// Proves: TC-009-004-P
#[test]
fn band_change_clears_the_log_once_and_keeps_the_messages() {
    let mut b = Bench::default();
    let before = b.hear(vec![cq(OTHER, None)]);
    b.take_given();
    b.band(Some("40m"));
    assert_eq!(b.take_given(), [cleared("A")]);
    assert_eq!(b.bp.decoded_messages(), before);
    let after = b.hear(vec![cq("DL1AA", None)]);
    assert_eq!(
        b.bp.decoded_messages(),
        [before[0].clone(), after[0].clone()]
    );
}

// Factor: bandEvent=dialOnSameBand
// Proves: TC-009-004-N
#[test]
fn another_dial_on_the_same_band_clears_nothing_and_keeps_the_messages() {
    let mut b = Bench::default();
    let before = b.hear(vec![cq(OTHER, None)]);
    b.take_given();
    assert_eq!(b.bp.station_status().dial_frequency_hz, Some(DIAL));
    b.dial(Some(DIAL_2));
    let dial = b.bp.station_status().dial_frequency_hz;
    assert_eq!(dial, Some(DIAL_2), "the band picture has the new dial");
    b.advance(1_000);
    assert_eq!(b.take_given(), [], "no DecodesCleared");
    assert_eq!(b.bp.decoded_messages(), before);
}

// The band taken up at the shack's start is no change; a band that goes and one that comes are.
// Proves: TC-009-004-E
#[test]
fn band_absent_or_present_is_a_change_and_the_band_at_the_start_is_none() {
    for at_start in [None, Some("20m")] {
        let mut setup = Setup::default();
        setup.station.band = at_start.map(String::from);
        let mut b = Bench::new(setup);
        b.advance(1_000);
        let by = by_reader(b.take_given());
        assert_eq!(by.shack_log, [], "{at_start:?} at the start");
        let next = match at_start {
            None => Some("20m"),
            Some(_) => None,
        };
        b.band(next);
        assert_eq!(b.take_given(), [cleared("A")], "{at_start:?} to {next:?}");
    }
}

// Proves: TC-009-004-E
#[test]
fn band_change_of_a_station_not_active_clears_the_log() {
    let mut b = Bench::new(Setup {
        active: false,
        ..Setup::default()
    });
    b.band(Some("40m"));
    assert_eq!(b.take_given(), [cleared("A")]);
}

// Proves: TC-009-004-E
#[test]
fn at_most_maximum_and_at_least_the_latest_minimum_messages_are_kept() {
    let mut b = Bench::default();
    b.at_decoder_run(0);
    b.make_run();
    for n in 0..(2 * MAXIMUM_KEPT + 3) as u32 {
        b.decode(cq(OTHER, None));
        let kept = numbers(&b);
        let taken = n as usize + 1;
        assert!(kept.len() <= MAXIMUM_KEPT, "{} of {taken}", kept.len());
        assert!(
            kept.len() >= taken.min(MINIMUM_KEPT),
            "{} of {taken}",
            kept.len()
        );
        let first = n + 1 - kept.len() as u32;
        assert!(
            kept.iter().copied().eq(first..=n),
            "the latest, without a gap"
        );
    }
}

// Factor: operatingMode=ft4
// Proves: TC-009-004-P
#[test]
fn station_status_gives_each_value_of_the_station_and_the_settings_in_its_own_place() {
    let mut setup = Setup::default();
    setup.settings.grid_locator = "JN47AA".into();
    setup.station.station_letter = "C".into();
    setup.station.operating_mode = OperatingMode::Ft4;
    setup.station.other_grid = Some("FN42".into());
    setup.station.report_sent = Some(exchange(QSOExchangeKind::Report, None, Some(-7)));
    setup.station.rx_offset_hz = 1234.0;
    setup.station.tx_offset_hz = 2345.0;
    setup.station.activity_in_force = Activity::Hound;
    setup.station.message_to_send = Some("K1ABC HB9BLA R-07".into());
    setup.active = false;
    let mut b = Bench::new(setup);
    let mut expected = StationStatus {
        station_letter: "C".into(),
        dial_frequency_hz: None,
        operating_mode: OperatingMode::Ft4,
        other_callsign: Some(OTHER.into()),
        other_grid: Some("FN42".into()),
        report_sent: Some(exchange(QSOExchangeKind::Report, None, Some(-7))),
        auto_on: false,
        on_air: false,
        decoding: false,
        rx_offset_hz: 1234.0,
        tx_offset_hz: 2345.0,
        callsign: SHACK.into(),
        grid_locator: "JN47AA".into(),
        activity_in_force: Activity::Hound,
        message_to_send: Some("K1ABC HB9BLA R-07".into()),
    };
    assert_eq!(b.bp.station_status(), expected, "not active");
    b.activate();
    expected.dial_frequency_hz = Some(DIAL);
    assert_eq!(b.bp.station_status(), expected, "active");
    // Each of the three that are true or false, true alone.
    b.station.borrow_mut().auto_on = true;
    expected.auto_on = true;
    assert_eq!(b.bp.station_status(), expected, "Auto is on");
    b.station.borrow_mut().auto_on = false;
    b.station.borrow_mut().on_air = true;
    (expected.auto_on, expected.on_air) = (false, true);
    assert_eq!(b.bp.station_status(), expected, "on the air");
    b.station.borrow_mut().on_air = false;
    b.at_decoder_run(0);
    b.make_run();
    (expected.on_air, expected.decoding) = (false, true);
    assert_eq!(b.bp.station_status(), expected, "receive decodes");
}

// Receive fails its decoder run: it is withdrawn for lack of progress. The messages written
// before stay written, and the PeriodDecoded says that they were cut short.
// Proves: TC-009-004-N
#[test]
fn messages_of_a_withdrawn_run_stay_kept_and_its_period_goes_on_as_receive_gives_it() {
    let mut b = Bench::default();
    b.at_decoder_run(13_000);
    b.make_run();
    let heard = b.decode(cq(OTHER, None));
    b.take_given();
    let cut_short = b.stall_run().expect("a PeriodDecoded");
    assert!(!cut_short.complete && cut_short.decoded_late);
    assert_eq!(
        b.take_given(),
        [
            Given::QsoPeriodDecoded(cut_short),
            Given::RankingPeriodDecoded(cut_short)
        ]
    );
    assert_eq!(b.bp.decoded_messages(), [heard]);
}

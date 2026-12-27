//! The own tests of what the tests with a radio measure and judge with.

mod common;

use std::cell::RefCell;
use std::process::Command;

use common::heard::tone_of;
use common::keying::{
    keying, on_a_free_frequency, received, setup, until_it_opens, Codec, AUDIO_DRIVE_DB, DIALS,
    FIRST_DIAL_HZ, PO_LIMIT, TONE_HZ, TONE_MS,
};
use common::real::Radio;
use common::shack::radio::{range, X};
use common::shack::sound::{same, scale, Opens, FLOAT_STEREO};
use common::shack::{Event, World, A};
use common::windows_ports::expected;
use common::{civ, heard, real, steps};
use wsjt_rust_radiocontroller::{AudioInputEvent, AudioOutputState, HamlibExchange, Meter};

#[test]
fn the_frames_of_the_tests_own_ci_v_are_right() {
    civ::frames_are_read_and_written();
}

#[test]
fn the_higher_rf_power_is_for_the_tests_of_windows_output_alone() {
    civ::the_higher_power_is_for_its_own_tests_alone();
}

#[test]
fn the_audio_endpoints_of_the_radio_are_found_by_the_name_of_its_codec() {
    heard::the_codec_is_found_by_its_name();
}

#[test]
fn a_free_frequency_is_told_from_a_used_one() {
    heard::a_free_frequency_is_told_from_a_used_one();
}

#[test]
fn a_crackle_leaves_a_frequency_free_and_a_signal_that_comes_and_goes_does_not() {
    heard::a_crackle_is_told_from_a_signal();
}

#[test]
fn what_was_heard_at_a_frequency_is_told_in_a_line() {
    heard::what_was_heard_is_told_in_a_line();
}

/// What a wait that ran out proves, by the test's own look at the simulator.
#[test]
fn a_step_the_simulator_did_not_do_judges_nothing_and_one_it_did_fails_the_product() {
    let (asked, other) = (14_076_500.0, 14_074_000.0);
    for (what, message, judges_nothing) in [
        (
            "not turned",
            steps::dial_not_read(asked, other, false),
            true,
        ),
        ("turned", steps::dial_not_read(asked, asked, false), false),
        ("set back", steps::dial_not_read(asked, other, true), false),
        ("set", steps::dial_not_read(asked, asked, true), false),
        ("not silenced", steps::link_not_missing(true).into(), true),
        ("silent", steps::link_not_missing(false).into(), false),
        ("still silent", steps::link_not_back(false).into(), true),
        ("answers again", steps::link_not_back(true).into(), false),
    ] {
        assert_eq!(
            message.starts_with("inconclusive: "),
            judges_nothing,
            "{what}: {message}"
        );
        assert_eq!(
            message.contains("inconclusive"),
            judges_nothing,
            "{what}: {message}"
        );
    }
}

/// The edges of the bands a test may key the real radio on.
#[test]
fn a_key_is_allowed_on_10_15_20_and_40_m_alone() {
    for (low, high) in real::BANDS_HZ {
        assert!(real::keying_allowed_at(low) && real::keying_allowed_at(high));
        assert!(!real::keying_allowed_at(low - 1.0) && !real::keying_allowed_at(high + 1.0));
    }
    assert!(real::keying_allowed_at(14_074_000.0));
    assert!(!real::keying_allowed_at(3_573_000.0) && !real::keying_allowed_at(50_313_000.0));
}

/// The names `ic7300_simulator.py` and `ic7300_radio.py` of project-settings/tools/ give the ports in.
const SIMULATOR: &str = "WSJT_RUST_TEST_SIMULATOR_PORT";
const RADIO: &str = "WSJT_RUST_TEST_RADIO_PORT";

/// The variable set decides which radio it is, never the name of the port.
#[test]
fn the_one_variable_that_is_set_names_the_radio_and_its_port() {
    for port in ["COM3", "COM7"] {
        for unset in [None, Some("")] {
            let simulator = Ok(Radio::Simulator(port.into()));
            assert_eq!(real::chosen(Some(port), unset), simulator);
            let radio = Ok(Radio::Real(port.into()));
            assert_eq!(real::chosen(unset, Some(port)), radio);
        }
    }
}

#[test]
fn with_both_variables_or_neither_a_test_with_a_radio_stops_as_inconclusive() {
    let cases = [
        (Some("COM7"), Some("COM3")),
        (Some("COM7"), Some("COM7")),
        (None, None),
        (Some(""), None),
        (None, Some("")),
        (Some(""), Some("")),
    ];
    for (simulator, radio) in cases {
        let why = real::chosen(simulator, radio).expect_err("no radio is chosen");
        assert!(why.starts_with("inconclusive:"), "{why}");
        assert!(why.contains(SIMULATOR) && why.contains(RADIO), "{why}");
    }
}

/// Set in a child of this test program alone.
const CHILD: &str = "WSJT_RUST_TEST_RADIO_OF_THE_ENVIRONMENT";

/// Not a test of its own: the child of the test below. It opens no port.
#[test]
fn the_radio_of_the_environment() {
    if std::env::var_os(CHILD).is_some() {
        let safety_checks = real::on_the_real_radio();
        println!("the port {}, safety checks {safety_checks}", real::port());
    }
}

/// Each variable is read as what it is: the real radio's taken for the simulator's would turn every
/// safety check off.
#[test]
fn the_safety_checks_apply_where_the_environment_names_the_real_radio() {
    let child = |simulator: Option<&str>, radio: Option<&str>| {
        let me = std::env::current_exe().expect("this test program");
        let mut run = Command::new(me);
        run.args(["--exact", "the_radio_of_the_environment", "--nocapture"]);
        run.env(CHILD, "1").env_remove(SIMULATOR).env_remove(RADIO);
        run.envs(simulator.map(|port| (SIMULATOR, port)));
        run.envs(radio.map(|port| (RADIO, port)));
        let run = run.output().expect("the child");
        let said = [run.stdout, run.stderr].concat();
        let said = String::from_utf8_lossy(&said).into_owned();
        (run.status.success(), said)
    };
    let (passed, said) = child(Some("COM7"), None);
    assert!(
        passed && said.contains("the port COM7, safety checks false"),
        "{said}"
    );
    let (passed, said) = child(None, Some("COM7"));
    assert!(
        passed && said.contains("the port COM7, safety checks true"),
        "{said}"
    );
    for (simulator, radio) in [(Some("COM7"), Some("COM3")), (None, None)] {
        let (passed, said) = child(simulator, radio);
        assert!(!passed && said.contains("inconclusive:"), "{said}");
        assert!(!said.contains("safety checks"), "{said}");
    }
}

// ---------------------------------------------------------------------------------------------
// The keying of the test of the product's Windows sound (common::keying), at a TestFake.

/// The shack of the test with TestFakes, its radio on the first dial, its input and its output
/// opened, and no receive audio.
fn without_a_radio() -> World {
    let codec = Codec {
        input: "the codec's input".into(),
        output: "the codec's output".into(),
    };
    let mut w = World::new(setup(&codec));
    w.input.opens(&codec.input, Opens::Waits);
    w.output.opens(&codec.output, Opens::Waits);
    w.radio.set(|r| {
        r.dial_hz = FIRST_DIAL_HZ;
        let bands = common::real::BANDS_HZ;
        r.capabilities.tx_range_lists[0] = bands
            .map(|(low, high)| range(low as i64, high as i64))
            .to_vec();
    });
    w.in_service();
    until_it_opens(&mut w);
    assert_eq!(w.output.held(), [codec.output.as_str()], "it opens");
    w.input.gives(AudioInputEvent::Opened(FLOAT_STEREO));
    w.output
        .last(|s| s.state = AudioOutputState::Open(FLOAT_STEREO));
    w.until_ready();
    w.run_ms(1000);
    w
}

/// The shack leaves the dial where the test has set it at the radio, and takes the level.
#[test]
fn the_shack_transmits_at_the_dial_and_the_level_of_the_test() {
    let w = without_a_radio();
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(FIRST_DIAL_HZ));
    assert_eq!(w.twin().common_audio_drive, AUDIO_DRIVE_DB);
    assert_eq!(w.count(0, X::SetFrequency), 0);
}

/// The dials set at the radio since the start.
fn dials_set(w: &World) -> Vec<f64> {
    let set = w.exchanges(0).into_iter();
    set.filter_map(|x| match x {
        HamlibExchange::SetFrequency(hz) => Some(hz),
        _ => None,
    })
    .collect()
}

/// Where no dial is free, the test has tried each one once in their order, keys nothing and is
/// inconclusive with the reason for each.
#[test]
fn with_no_free_frequency_nothing_is_keyed_and_the_test_is_inconclusive() {
    let mut w = without_a_radio();
    let search = std::panic::AssertUnwindSafe(|| on_a_free_frequency(&mut w, received));
    let why = std::panic::catch_unwind(search).expect_err("no receive audio");
    let why = why.downcast::<String>().expect("a message");
    assert!(why.starts_with("inconclusive: no free frequency"), "{why}");
    for (_, hz) in DIALS {
        assert!(why.contains(&format!("{hz} Hz: no receive audio")), "{why}");
    }
    assert_eq!(
        dials_set(&w),
        DIALS[1..].iter().map(|d| d.1).collect::<Vec<_>>()
    );
    assert_eq!(w.count(0, X::Key), 0);
}

/// Where 20 m is in use, the test goes on to 15 m and keys there with its own level.
#[test]
fn with_no_free_frequency_on_20_m_the_test_keys_at_the_first_free_one_on_15_m() {
    let mut w = without_a_radio();
    let (free, used) = (heard::noise(), heard::noise_and_weak_carrier(TONE_HZ));
    let listened = RefCell::new(Vec::new());
    on_a_free_frequency(&mut w, |w| {
        let hz = w.radio.state.borrow().dial_hz;
        listened.borrow_mut().push(hz);
        if hz < 15_000_000.0 { &used } else { &free }.clone()
    });
    let tried: Vec<f64> = DIALS[..6].iter().map(|d| d.1).collect();
    assert_eq!(listened.into_inner(), tried);
    assert_eq!(dials_set(&w), tried[1..]);
    assert_eq!(w.slice(A).actual_dial_frequency_hz, Some(21_163_000.0));

    let (po, _) = keyed_without_a_radio(&mut w, PO_LIMIT);
    assert_eq!(po, Ok(PO_LIMIT));
    assert_eq!(dials_set(&w), tried[1..], "it keys there");
    let mut played = tone_of(TONE_HZ, TONE_MS);
    played.retain(|s| *s != 0.0);
    same(&w.output.sound(0, 0), &played, scale(AUDIO_DRIVE_DB));
}

/// One keying of the test at a TestFake that reads `po`, and how long the radio was keyed after the
/// audio had started, in ms.
fn keyed_without_a_radio(w: &mut World, po: f64) -> (Result<f64, String>, i64) {
    w.radio.set(|r| r.po = Some(po));
    let mark = w.mark();
    let result = keying(w, &tone_of(TONE_HZ, TONE_MS), |w| {
        let read = w.exchanges(mark).into_iter();
        read.filter(|x| *x == HamlibExchange::ReadMeter(Meter::Po))
            .map(|_| po)
            .collect()
    });
    assert_eq!(w.twin().transmitting, Some(false), "the key is released");
    let started = w.when(mark, &Event::AudioStarted(A))[0];
    let released = w.times_of(mark, X::Release)[0];
    (result, released - started)
}

/// The keying of the test gives the output power read, once, and the end of the sound on time.
#[test]
fn a_keying_within_the_limit_plays_its_sound_and_gives_the_output_power() {
    let (po, keyed_ms) = keyed_without_a_radio(&mut without_a_radio(), PO_LIMIT);
    assert_eq!(po, Ok(PO_LIMIT));
    assert!(keyed_ms >= TONE_MS as i64, "{keyed_ms} ms");
}

/// An output power above the limit ends the keying at once and fails it.
#[test]
fn an_output_power_above_the_limit_releases_the_key_at_once() {
    let (po, keyed_ms) = keyed_without_a_radio(&mut without_a_radio(), PO_LIMIT + 0.004);
    assert!(po.is_err_and(|why| why.starts_with("SAFETY")));
    assert!(keyed_ms < TONE_MS as i64, "{keyed_ms} ms");
}

/// The dials are where a test may key, each 10 kHz or more from the working frequencies of FT8 and
/// FT4 that the settings give at the first start (crates/settings/src/defaults.rs), from WSPR and
/// from the beacons, and the tone at one of them is not at another.
#[test]
fn the_dials_of_the_test_are_away_from_the_working_frequencies() {
    let working = [
        7_047_500.0,
        7_056_000.0,
        7_074_000.0,
        14_074_000.0,
        14_080_000.0,
        14_090_000.0,
        21_074_000.0,
        21_091_000.0,
        21_140_000.0,
        28_074_000.0,
        28_091_000.0,
        28_180_000.0,
    ]
    .map(|hz| (hz, hz));
    let wspr = [7_038_600.0, 14_095_600.0, 21_094_600.0, 28_124_600.0].map(|hz| (hz, hz));
    let beacons = [
        (14_100_000.0, 14_100_000.0),
        (21_150_000.0, 21_150_000.0),
        (28_190_000.0, 28_300_000.0),
    ];
    let in_use = [&working[..], &wspr, &beacons].concat();
    for (n, (band, hz)) in DIALS.iter().enumerate() {
        assert!(common::real::keying_allowed_at(*hz), "{hz}");
        let of_band = ["40m", "20m", "15m", "10m"].iter().position(|b| b == band);
        let (low, high) = common::real::BANDS_HZ[of_band.expect("a band of BANDS_HZ")];
        assert!((low..=high).contains(hz), "{hz} on {band}");
        for (low, high) in &in_use {
            let beside = *hz <= low - 10_000.0 || *hz >= high + 10_000.0;
            assert!(beside, "{hz} beside {low} to {high}");
        }
        let apart = |other: &(&str, f64)| (hz - other.1).abs() >= 3000.0;
        assert!(DIALS[..n].iter().all(apart), "{hz} beside another");
    }
}

// ---------------------------------------------------------------------------------------------
// The ExpectedValues of the reading of the serial ports (common::windows_ports).

/// The own test of the ExpectedValues: Windows gives them, each with its name.
#[test]
fn windows_gives_the_expected_ports() {
    let ports = expected();
    eprintln!("{ports:#?}");
    assert!(ports.iter().all(|p| !p.name.is_empty()));
}

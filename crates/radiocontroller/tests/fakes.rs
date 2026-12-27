//! The TestFakes of `common`, tested by themselves: a test that trusts one sees in its answers what
//! the radio controller did.

mod common;

use std::f64::consts::TAU;

use common::flex::{FakeFlex, FlexDoes};
use common::radio::{
    rig, set_radio_mode, set_second_vfo_radio_mode, Does, FakeRadio, COM4, LSB, OWN_WIDTH_HZ,
    USB_DATA, X,
};
<<<<<<< HEAD
use common::sound::{same, scale, FakeOutput, Opens};
use common::{waveform_of, Clock, Events, Setup, World, OUT};
=======
use common::sound::{only_silence_written, peak_of, same, scale, FakeOutput, Opens};
use common::{waveform_of, Clock, Events, OUT};
>>>>>>> 15941d53b
use wsjt_rust_radiocontroller::{
    output_limits, AudioOutputSeam, AudioOutputState, ExchangeFailure, ExchangeTimes, FlexCommand,
    FlexCommandFailure, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, HamlibAnswer,
    HamlibExchange, HamlibSeam, RigModel,
};

const TIMES: ExchangeTimes = ExchangeTimes {
    answer_max_ms: 1000,
    exchange_max_ms: 5000,
};

#[test]
fn the_settings_forget_the_cat_place_only_when_another_radio_is_named() {
    let place = wsjt_rust_settings::CatPlace {
        container: None,
        usb_parent: None,
        serial_port: COM4.into(),
        serial_rate: 9600,
    };
    let mut settings = common::cat_settings();
    settings.cat_place = Some(place.clone());
    common::name_in(&mut settings, Some(common::cat_choice("IC-7300")));
    assert_eq!(settings.cat_place, Some(place), "the same radio");
    common::name_in(&mut settings, Some(common::cat_choice("IC-705")));
    assert_eq!(settings.cat_place, None, "another radio");
    assert_eq!(settings.radio, Some(common::cat_choice("IC-705")));
}

fn radio() -> (FakeRadio, Clock) {
    let clock = Clock::new();
    let events = Events::new(clock.clone());
    let rigs = vec![rig(3073, "IC-7300", 1000)];
    (FakeRadio::new(clock.clone(), events, rigs), clock)
}

/// The end of the exchange, and how long it took.
fn end(
    radio: &mut FakeRadio,
    clock: &Clock,
    exchange: HamlibExchange,
) -> (Result<HamlibAnswer, ExchangeFailure>, i64) {
    radio.begin(exchange, TIMES);
    for ms in 0..=TIMES.exchange_max_ms {
        if let Some(end) = radio.ended() {
            return (end, ms);
        }
        clock.goes_on(1);
    }
    panic!("no end");
}

fn open_at(serial_rate: i64) -> HamlibExchange {
    HamlibExchange::Open {
        model: RigModel(3073),
        serial_port: COM4.into(),
        serial_rate,
    }
}

#[test]
fn the_radio_answers_only_at_its_port_and_rate() {
    let (mut radio, clock) = radio();
    assert!(end(&mut radio, &clock, open_at(57_600)).0.is_ok());
    let silent = end(&mut radio, &clock, HamlibExchange::ReadFrequency);
    let timeout = Err(ExchangeFailure::Timeout);
    assert_eq!(silent, (timeout, TIMES.answer_max_ms));
    assert!(radio.ready(), "the call has returned");
    assert!(end(&mut radio, &clock, HamlibExchange::Close).0.is_ok());
    assert!(end(&mut radio, &clock, open_at(115_200)).0.is_ok());
    let (dial, _) = end(&mut radio, &clock, HamlibExchange::ReadFrequency);
    assert_eq!(dial, Ok(HamlibAnswer::Frequency(common::DIAL_20M_FT8)));
}

#[test]
fn a_command_changes_the_radio_unless_its_script_says_otherwise() {
    let (mut radio, clock) = radio();
    end(&mut radio, &clock, open_at(115_200)).0.unwrap();
    let key = HamlibExchange::Key { data_input: true };
    radio.once(X::Key, Does::Fails(ExchangeFailure::Rejected));
    let (refused, _) = end(&mut radio, &clock, key.clone());
    assert_eq!(refused, Err(ExchangeFailure::Rejected));
    assert!(!radio.transmitting());
    radio.once(X::Key, Does::ShowsAfter(50));
    assert!(end(&mut radio, &clock, key).0.is_ok());
    let read = HamlibExchange::ReadTransmitting;
    let (now, _) = end(&mut radio, &clock, read.clone());
    assert_eq!(now, Ok(HamlibAnswer::Switch(false)));
    clock.goes_on(50);
    let (later, _) = end(&mut radio, &clock, read);
    assert_eq!(later, Ok(HamlibAnswer::Switch(true)));
}

#[test]
fn a_script_with_a_width_applies_only_to_a_radio_mode_set_with_one() {
    let (mut radio, clock) = radio();
    end(&mut radio, &clock, open_at(115_200)).0.unwrap();
    let rejected = Err(ExchangeFailure::Rejected);
    radio.always(
        X::SetRadioModeWithWidth,
        Does::Fails(ExchangeFailure::Rejected),
    );
    let with = set_radio_mode(LSB, Some(3000));
    assert_eq!(end(&mut radio, &clock, with).0, rejected);
    assert_eq!(radio.state.borrow().radio_mode, USB_DATA);
    let without = set_radio_mode(LSB, None);
    assert!(end(&mut radio, &clock, without).0.is_ok());
    let r = radio.state.borrow();
    assert_eq!((r.radio_mode, r.width_hz), (LSB, OWN_WIDTH_HZ));
    drop(r);
    radio.cure();
    end(&mut radio, &clock, set_radio_mode(USB_DATA, Some(3000)))
        .0
        .unwrap();
    assert_eq!(radio.state.borrow().width_hz, 3000);
    radio.once(
        X::SetSecondVfoRadioMode,
        Does::Fails(ExchangeFailure::Rejected),
    );
    let second = set_second_vfo_radio_mode(USB_DATA, None);
    assert_eq!(end(&mut radio, &clock, second.clone()).0, rejected);
    radio.once(
        X::SetSecondVfoRadioModeWithWidth,
        Does::Fails(ExchangeFailure::Rejected),
    );
    assert!(end(&mut radio, &clock, second).0.is_ok());
    assert_eq!(radio.state.borrow().second_width_hz, None);
    let with = set_second_vfo_radio_mode(USB_DATA, Some(3000));
    assert_eq!(end(&mut radio, &clock, with.clone()).0, rejected);
    assert!(end(&mut radio, &clock, with).0.is_ok());
    let r = radio.state.borrow();
    assert_eq!(
        (r.second_radio_mode, r.second_width_hz),
        (Some(USB_DATA), Some(3000))
    );
}

#[test]
fn a_call_that_hangs_holds_the_next_exchange_up() {
    let (mut radio, clock) = radio();
    end(&mut radio, &clock, open_at(115_200)).0.unwrap();
    radio.once(X::ReadVox, Does::CallHangs);
    let hung = end(&mut radio, &clock, HamlibExchange::ReadVox);
    let timeout = Err(ExchangeFailure::Timeout);
    assert_eq!(hung, (timeout, TIMES.exchange_max_ms));
    assert!(!radio.ready());
    radio.call_returns();
    assert!(radio.ready());
}

/// `port_fails` ends the link by one failed reading; `ends_of` and `logged` give only what came
/// since their mark, and of one kind of exchange.
#[test]
fn a_port_that_fails_ends_the_link_and_the_log_takes_its_line() {
    let mut w = World::linked(Setup::cat());
    assert!(!w.link_missing());
    let mark = w.mark();
    w.port_fails();
    assert!(w.link_missing());
    let failed = |ends: Vec<(i64, Result<HamlibAnswer, ExchangeFailure>)>| {
        let failures = ends.into_iter().filter_map(|(_, end)| end.err());
        failures.collect::<Vec<_>>()
    };
    let port = ExchangeFailure::PortFailed;
    assert_eq!(failed(w.ends_of(mark, X::ReadFrequency)), [port]);
    assert_eq!(failed(w.ends_of(mark, X::ReadRadioMode)), []);
    let lines = w.logged(mark);
    let of_the_port = lines.iter().filter(|l| l.ended == port);
    let asked: Vec<_> = of_the_port.map(|l| l.asked.clone()).collect();
    assert_eq!(asked, [HamlibExchange::ReadFrequency]);
    let mark = w.mark();
    assert_eq!(w.logged(mark), []);
    assert_eq!(w.ends_of(mark, X::ReadFrequency), []);
}

#[test]
fn the_flex_session_reports_before_a_command_ends() {
    let clock = Clock::new();
    let mut flex = FakeFlex::new(clock.clone(), Events::new(clock.clone()));
    let place = FlexPlace {
        flex_radio_address: None,
        flex_discovery_address: None,
    };
    flex.begin_attempt(FlexSetup {
        place,
        flex_register_port: None,
        gui_client: None,
        slices_before: Vec::new(),
    });
    clock.goes_on(20);
    assert!(matches!(
        flex.reports()[..],
        [FlexReport::SessionOpened { .. }]
    ));
    flex.begin_command(FlexCommand::OpenSlice);
    clock.goes_on(5);
    let ok = FlexReport::CommandEnded(Ok(()));
    assert_eq!(flex.reports(), [FlexReport::SliceOpened('A'), ok.clone()]);
    let refused = FlexDoes::Fails(FlexCommandFailure::Rejected);
    flex.once(|c| *c == FlexCommand::Key, refused);
    flex.begin_command(FlexCommand::Key);
    clock.goes_on(5);
    let failed = FlexReport::CommandEnded(Err(FlexCommandFailure::Rejected));
    assert_eq!(flex.reports(), [failed]);
    assert!(!flex.transmitting());
    flex.close();
    clock.goes_on(5);
    assert_eq!(flex.reports(), [FlexReport::Closed]);
}

#[test]
fn the_output_plays_at_its_rate_and_drops_only_what_it_has_not_played() {
    let clock = Clock::new();
    let mut output = FakeOutput::new(Events::new(clock));
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    assert!(matches!(stream.state(), AudioOutputState::Open(_)));
    let samples = waveform_of(30);
    let frames = samples.iter().flat_map(|s| [*s, *s]);
    let data: Vec<u8> = frames.flat_map(f32::to_le_bytes).collect();
    stream.write(&data);
    output.plays(10);
    assert_eq!(stream.frames_played(), 480);
    stream.drop_unplayed();
    output.plays(10);
    assert_eq!(stream.frames_played(), 480);
    assert_eq!(output.last(|s| s.heard(1)), samples[..480]);
    assert_eq!(output.last(|s| s.starved), 480);
    drop(stream);
    assert!(output.held().is_empty());
}

/// `same` takes the sound at its scale, and neither one with a sample lost nor one altered.
#[test]
fn the_sound_an_output_played_is_compared_sample_by_sample() {
    let mut output = FakeOutput::new(Events::new(Clock::new()));
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    let samples = waveform_of(10);
    let frames = samples.iter().flat_map(|s| [s * scale(-6), s * scale(-6)]);
    stream.write(&[0; 80]);
    stream.write(&frames.flat_map(f32::to_le_bytes).collect::<Vec<u8>>());
    output.plays(20);
    let heard = output.sound(0, 0);
    assert_eq!(heard.len(), samples.len(), "without the silence before");
    same(&heard, &samples, scale(-6));
    assert!((scale(-6) - 0.2506).abs() < 1e-4 && scale(0) == 0.5);
    let lost = [&heard[..200], &heard[201..]].concat();
    let mut altered = heard.clone();
    altered[200] += 1e-4;
    for wrong in [lost, altered] {
        let judged = std::panic::catch_unwind(|| same(&wrong, &samples, scale(-6)));
        assert!(judged.is_err());
    }
}

#[test]
fn an_output_refuses_its_opening_when_told() {
    let clock = Clock::new();
    let mut output = FakeOutput::new(Events::new(clock));
    output.opens(OUT, Opens::Refused);
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    assert_eq!(stream.state(), AudioOutputState::Refused);
}

#[test]
fn the_measure_finds_the_peak_of_a_tone() {
    let tone = |n: usize| 0.3 * (n as f64 * 700.0 / 12_000.0 * TAU + 1.0).sin();
    let samples: Vec<f64> = (0..9600).map(tone).collect();
    assert!((peak_of(&samples, 700.0) - 0.3).abs() < 1e-9);
    assert!(peak_of(&samples, 900.0) < 1e-3);
}

#[test]
fn every_sample_of_the_test_waveform_sounds() {
    assert!(waveform_of(100).iter().all(|s| *s > 0.0));
}

#[test]
fn only_silence_written_sees_a_sample_not_yet_played() {
    let mut output = FakeOutput::new(Events::new(Clock::new()));
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    stream.write(&[0; 8 * 10]);
    output.plays(1);
    assert!(only_silence_written(&output));
    let mut frame = 0.5_f32.to_le_bytes().to_vec();
    frame.extend(0.0_f32.to_le_bytes());
    stream.write(&frame);
    assert!(!only_silence_written(&output), "a sample not yet played");
}

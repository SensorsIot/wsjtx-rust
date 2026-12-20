//! The TestFakes of `common`, tested by themselves: a test that trusts one sees in its answers what
//! the radio controller did.

mod common;

use common::flex::{FakeFlex, FlexDoes};
use common::radio::{rig, Does, FakeRadio, COM4, X};
use common::sound::{FakeOutput, Opens};
use common::{waveform_of, Clock, Events, OUT};
use wstx_radiocontroller::{
    output_limits, AudioOutputSeam, AudioOutputState, ExchangeFailure, ExchangeTimes, FlexCommand,
    FlexCommandFailure, FlexPlace, FlexReport, FlexSessionSeam, FlexSetup, HamlibAnswer,
    HamlibExchange, HamlibSeam, RigModel,
};

const TIMES: ExchangeTimes = ExchangeTimes {
    answer_max_ms: 1000,
    exchange_max_ms: 5000,
};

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

#[test]
fn an_output_refuses_its_opening_when_told() {
    let clock = Clock::new();
    let mut output = FakeOutput::new(Events::new(clock));
    output.opens(OUT, Opens::Refused);
    let mut stream = output.open(OUT, output_limits::SAMPLE_RATE_HZ);
    assert_eq!(stream.state(), AudioOutputState::Refused);
}

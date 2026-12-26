use super::*;
use crate::decoder_run::RunKind;

#[derive(Default)]
struct Given {
    messages: Vec<RunMessage>,
}

impl RunHost for Given {
    fn give(&mut self, message: RunMessage) {
        self.messages.push(message);
    }
    fn halts(&mut self) -> bool {
        false
    }
}

fn knowledge(depth: DecodeDepth) -> Knowledge {
    Knowledge {
        own_callsign: "K1ABC".to_string(),
        other_callsign: "W9XYZ".to_string(),
        other_grid: "EN37".to_string(),
        step: 0,
        rx_offset_hz: 1500.0,
        tx_offset_hz: 1500.0,
        enable_ap: true,
        depth,
        activity: Activity::None,
        cq_only: false,
    }
}

/// The samples of a wav file of 16 bits.
fn samples_of(wav: &[u8]) -> Vec<i16> {
    const HEADER: usize = 44;
    let pairs = wav[HEADER..].as_chunks::<2>().0.iter();
    pairs.map(|p| i16::from_le_bytes([p[0], p[1]])).collect()
}

fn decoded(samples: Vec<i16>, depth: DecodeDepth) -> Vec<RunMessage> {
    let run = DecoderRun {
        period_start_ms: 0,
        source: 1,
        kind: RunKind::Ft4,
        samples,
        knowledge: knowledge(depth),
    };
    let mut given = Given::default();
    Ft4Decoder::new().run(&run, &SharedCallsigns::default(), &mut given);
    given.messages
}

const SIMULATED: &[u8] =
    include_bytes!("../../../../fixtures/transmit/ft4/ft4sim-cq-k1abc-fn42-1500.wav");

#[test]
fn the_steps_give_the_values_of_the_worked_example() {
    let mut audio: Vec<f32> = samples_of(SIMULATED).into_iter().map(f32::from).collect();
    audio.resize(DECODED_SAMPLES, 0.0);
    let candidates = Search::new().candidates(&audio, 1500.0);
    // The search range enters the noise floor, and so the top of a peak a little.
    let frequency_hz = candidates[0].frequency_hz;
    assert!((frequency_hz - 1500.52).abs() < 0.15, "{frequency_hz}");
    let mut channels = Channels::new();
    channels.load(&audio);
    let channel = channels.channel(candidates[0].frequency_hz);
    let fit = channels.fit(&channel, 108..=560);
    assert_eq!((fit.start, fit.shift_hz), (333, -1));
    let channel = channels.channel(candidates[0].frequency_hz - 1.0);
    let likelihoods = channels
        .likelihoods(&channel, fit.start)
        .expect("the sync patterns");
    let found = decode(
        &likelihoods.one,
        &[false; CODE_BITS],
        CodeEffort::Propagation,
    )
    .expect("a codeword");
    assert_eq!(found.hard_errors, 0);
}

#[test]
fn a_message_comes_once_with_its_values() {
    for depth in [DecodeDepth::Fast, DecodeDepth::Normal, DecodeDepth::Deep] {
        let messages = decoded(samples_of(SIMULATED), depth);
        assert_eq!(messages.len(), 1, "{depth:?}");
        assert_eq!(messages[0].text, "CQ K1ABC FN42");
        assert!(messages[0].dt_s.abs() < 0.01);
        assert!((messages[0].frequency_hz - 1500.0).abs() < 1.0);
    }
}

use super::*;
use crate::callsign_table::CallsignTable;
use crate::code::encode;
use crate::decoder_run::RunKind;
use crate::pack::pack;

/// Takes what a decoder run gives, and ends it at the halt point of a number.
#[derive(Default)]
struct Given {
    messages: Vec<RunMessage>,
    halt_points: usize,
    ends_at: Option<usize>,
}

impl RunHost for Given {
    fn give(&mut self, message: RunMessage) {
        self.messages.push(message);
    }
    fn halts(&mut self) -> bool {
        self.halt_points += 1;
        self.ends_at == Some(self.halt_points)
    }
}

impl Given {
    fn texts(&self) -> Vec<&str> {
        self.messages.iter().map(|m| m.text.as_str()).collect()
    }
}

fn knowledge() -> Knowledge {
    Knowledge {
        own_callsign: "K1ABC".to_string(),
        other_callsign: String::new(),
        other_grid: String::new(),
        step: 0,
        rx_offset_hz: 1500.0,
        tx_offset_hz: 1500.0,
        enable_ap: true,
        depth: DecodeDepth::Deep,
        activity: Activity::None,
        cq_only: false,
    }
}

/// A signal: its text, frequency, DT and signal-to-noise ratio.
type Sent<'a> = (&'a str, f64, f64, f64);

/// A period with signals in white noise.
fn period(signals: &[Sent<'_>], seed: u64) -> Vec<i16> {
    const NOISE: f64 = 100.0;
    let mut state = seed;
    let mut uniform = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut audio: Vec<f64> = (0..PERIOD_SAMPLES)
        .map(|_| NOISE * ((0..12).map(|_| uniform()).sum::<f64>() - 6.0))
        .collect();
    let keying = Keying::ft8(SYMBOL_SAMPLES);
    for &(text, frequency_hz, dt_s, snr_db) in signals {
        let packed = pack(text, &CallsignTable::default()).expect("a text");
        let tones = ft8_tones(&encode(packed.payload));
        // The noise is 6000 Hz wide, the ratio counts 2500 Hz of it.
        let in_band = NOISE * NOISE * 2500.0 / 6000.0;
        let amplitude = (2.0 * in_band * crate::math::power_ratio(snr_db)).sqrt();
        let start = ((0.5 + dt_s) * SAMPLE_RATE as f64) as usize;
        for (place, value) in keying
            .waveform(&tones, frequency_hz / SAMPLE_RATE as f64)
            .into_iter()
            .enumerate()
        {
            audio[start + place] += amplitude * f64::from(value.re);
        }
    }
    audio.into_iter().map(|s| s.round() as i16).collect()
}

fn run_of(
    samples: &[i16],
    which: FT8DecoderRun,
    start_ms: i64,
    knowledge: Knowledge,
) -> DecoderRun {
    let length = match which {
        FT8DecoderRun::First => decoder_run_schedule::FT8_FIRST_SAMPLES,
        FT8DecoderRun::Second => decoder_run_schedule::FT8_SECOND_SAMPLES,
        FT8DecoderRun::Final => decoder_run_schedule::FT8_FINAL_SAMPLES,
    };
    DecoderRun {
        period_start_ms: start_ms,
        source: 1,
        kind: RunKind::Ft8(which),
        samples: samples[..length as usize].to_vec(),
        knowledge,
    }
}

/// The messages of the three decoder runs of a period.
fn decode_period(
    decoder: &mut Ft8Decoder,
    samples: &[i16],
    start_ms: i64,
    knowledge: &Knowledge,
) -> [Given; 3] {
    let callsigns = SharedCallsigns::default();
    decoder.drop_period();
    [
        FT8DecoderRun::First,
        FT8DecoderRun::Second,
        FT8DecoderRun::Final,
    ]
    .map(|which| {
        let mut given = Given::default();
        let run = run_of(samples, which, start_ms, knowledge.clone());
        decoder.run(&run, which, &callsigns, &mut given);
        given
    })
}

/// The samples of a wav file of 16 bits.
fn samples_of(wav: &[u8]) -> Vec<i16> {
    const HEADER: usize = 44;
    let pairs = wav[HEADER..].chunks_exact(2);
    let mut samples: Vec<i16> = pairs.map(|p| i16::from_le_bytes([p[0], p[1]])).collect();
    samples.resize(PERIOD_SAMPLES, 0);
    samples
}

#[test]
fn the_steps_give_the_values_of_the_worked_example() {
    let wav = include_bytes!("../../../../fixtures/transmit/ft8sim-cq-k1abc-fn42-1500.wav");
    let audio: Vec<f32> = samples_of(wav).into_iter().map(f32::from).collect();
    let (candidates, _) = Search::new().candidates(&audio, 200.0..=3500.0, 1.3, 1500.0);
    assert_eq!(candidates[0].frequency_hz, 1500.0);
    assert!((candidates[0].dt_s - 0.02).abs() < 1e-6);
    let mut channels = Channels::new();
    channels.load(&audio);
    let dt_s = f64::from(candidates[0].dt_s);
    let place = channels.place(candidates[0].frequency_hz, dt_s);
    assert_eq!(place.frequency_hz, 1500.0);
    assert!((place.dt_s() + 0.005).abs() < 1e-9);
    assert_eq!(place.hard_sync(), 21);
    let found = decode(
        &place.likelihoods(false).one,
        &[false; CODE_BITS],
        CodeEffort::Propagation,
    )
    .expect("a codeword");
    assert_eq!(found.hard_errors, 0);
}

#[test]
fn a_signal_is_taken_out_where_single_precision_puts_its_start() {
    // The start in steps of 5 ms, 60 samples each.
    let first_sample = |step: i16| {
        let heard = Heard {
            text: String::new(),
            tones: [0; FT8_SYMBOLS],
            frequency_hz: 1500.0,
            start_s: f32::from(step) * 0.005,
            subtracted: false,
        };
        heard.first_sample(0)
    };
    assert_eq!(first_sample(100), 6000);
    // 105 * 0.005 * 12000 + 1 is 6300.9995 in single precision.
    assert_eq!(first_sample(105), 6299);
}

#[test]
fn a_message_comes_once_in_a_period() {
    let sent = [
        ("CQ K1ABC FN42", 700.0, 0.1, -5.0),
        ("K1ABC W9XYZ EN37", 1500.0, -0.3, -12.0),
        ("G4ABC DL1XYZ -07", 2204.0, 1.0, -8.0),
    ];
    let samples = period(&sent, 1);
    let mut decoder = Ft8Decoder::new();
    let given = decode_period(&mut decoder, &samples, 0, &knowledge());
    let mut texts: Vec<&str> = given.iter().flat_map(Given::texts).collect();
    texts.sort_unstable();
    assert_eq!(
        texts,
        ["CQ K1ABC FN42", "G4ABC DL1XYZ -07", "K1ABC W9XYZ EN37"]
    );
    assert_eq!(given[1].texts(), [""; 0]);
    for message in given.iter().flat_map(|given| &given.messages) {
        let &(_, frequency_hz, dt_s, snr_db) =
            sent.iter().find(|s| s.0 == message.text).expect("sent");
        assert!((message.frequency_hz - frequency_hz).abs() <= 1.0);
        assert!((message.dt_s - dt_s).abs() <= 0.02);
        assert!((f64::from(message.snr_db) - snr_db).abs() <= 2.0);
    }
}

#[test]
fn a_station_of_the_period_before_is_decoded_deeper() {
    let mut decoder = Ft8Decoder::new();
    let loud = period(&[("CQ DL1XYZ JO31", 1000.0, 0.0, -5.0)], 2);
    let faint = period(&[("G4ABC DL1XYZ -07", 1000.0, 0.0, -25.0)], 3);
    let given = decode_period(&mut decoder, &loud, 0, &knowledge());
    assert_eq!(given[0].texts(), ["CQ DL1XYZ JO31"]);
    // Only a reply by the same pair of callsigns is a likely text.
    let given = decode_period(&mut decoder, &faint, 30_000, &knowledge());
    assert_eq!(given[2].texts(), [""; 0]);

    let mut decoder = Ft8Decoder::new();
    let loud = period(&[("G4ABC DL1XYZ JO31", 1000.0, 0.0, -5.0)], 2);
    decode_period(&mut decoder, &loud, 0, &knowledge());
    let faint = period(&[("G4ABC DL1XYZ -07", 1000.0, 0.0, -24.0)], 3);
    let given = decode_period(&mut decoder, &faint, 30_000, &knowledge());
    assert_eq!(given[2].texts(), ["G4ABC DL1XYZ -07"]);
    assert_eq!(given[2].messages[0].a_priori, Some(7));
}

#[test]
fn the_other_station_is_decoded_deeper_at_the_rx_offset() {
    let mut knowledge = knowledge();
    knowledge.other_callsign = "W9XYZ".to_string();
    knowledge.other_grid = "EN37".to_string();
    let faint = period(&[("K1ABC W9XYZ R-11", 1500.0, 0.2, -24.0)], 4);
    let given = decode_period(&mut Ft8Decoder::new(), &faint, 0, &knowledge);
    assert_eq!(given[2].texts(), ["K1ABC W9XYZ R-11"]);
    assert_eq!(given[2].messages[0].a_priori, Some(8));
    let message = &given[2].messages[0];
    assert!((message.dt_s - 0.2).abs() < 0.03 && (message.frequency_hz - 1500.0).abs() < 1.0);
}

#[test]
fn a_decoder_run_ends_at_its_halt_point() {
    let sent = [
        ("CQ K1ABC FN42", 700.0, 0.1, 0.0),
        ("CQ W9XYZ EN37", 1500.0, 0.0, 0.0),
    ];
    let samples = period(&sent, 5);
    let run = run_of(&samples, FT8DecoderRun::First, 0, knowledge());
    let mut given = Given {
        ends_at: Some(1),
        ..Given::default()
    };
    let mut decoder = Ft8Decoder::new();
    decoder.run(
        &run,
        FT8DecoderRun::First,
        &SharedCallsigns::default(),
        &mut given,
    );
    assert_eq!(given.halt_points, 1);
    assert!(given.messages.len() <= 1);
}

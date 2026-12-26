//! The own tests of what the tests of the part Receive share: the signal maker, the reference of
//! the spectrum rows and the free slots, the readers of the reference outputs, of a child's report
//! and of the model, the finder of the recordings, the TestFake of the decoder's pace, the exporter
//! of the audio of the reference outputs, and the wiring of the shack with the real neighbours.

mod common;
mod shack;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::corpus::{all_with_signals, noise_periods};
use common::export::{root, stream, Export};
use common::families::{self, FAMILIES};
use common::reference::{of_period, parse_codec, parse_jt9, recording_from, Expected};
use common::signal::*;
use common::spectrum::{self, Rows};
use common::{apriori, child, hold, model, received, Event, Pace, World, SHACK, T0};
use shack::{ranked, reported, Clock, Given, Parts, BAND, GRID};
use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::{DecoderPaceSeam, DecoderPoint, DecoderStep, FT8DecoderRun};

// ---------------------------------------------------------------------------------------------
// The signal maker.

#[test]
fn packer_gives_the_bits_of_ft8code() {
    let mut packed = 0;
    for v in vectors("ft8code-vectors.json") {
        let own_type = ["1.", "2.", "4.", "0.0"].contains(&v["type"].as_str());
        let as_sent = v["message"] == v["decoded"];
        if !own_type || !as_sent {
            continue;
        }
        let bits = pack(&v["message"]).unwrap_or_else(|| panic!("{}", v["message"]));
        assert_eq!(bits.to_vec(), digits(&v["bits77"]), "{}", v["message"]);
        packed += 1;
    }
    assert!(packed > 50, "{packed} vectors packed");
}

#[test]
fn checksum_parity_and_tones_are_those_of_ft8code() {
    let mut compared = 0;
    for v in vectors("ft8code-vectors.json") {
        // A text ft8code does not pack.
        if v["type"] == "*." {
            continue;
        }
        let bits: [u8; 77] = digits(&v["bits77"]).try_into().unwrap();
        let word = codeword(&bits, false);
        let message = &v["message"];
        assert_eq!(word[77..91], digits(&v["crc14"]), "{message}");
        assert_eq!(word[91..], digits(&v["parity83"]), "{message}");
        assert_eq!(tones(Ft8, &bits, false), digits(&v["tones79"]), "{message}");
        compared += 1;
    }
    assert!(compared > 80, "{compared} vectors compared");
}

#[test]
fn scrambled_tones_are_those_of_ft4sim() {
    let mut compared = 0;
    for v in vectors("ft4/ft4sim-vectors.json") {
        let Some(expected) = v.get("tones103").filter(|t| t.len() == 103) else {
            continue;
        };
        let bits: [u8; 77] = digits(&v["bits77"]).try_into().unwrap();
        assert_eq!(
            tones(Ft4, &bits, false),
            digits(expected),
            "{}",
            v["message"]
        );
        compared += 1;
    }
    assert!(compared > 80, "{compared} vectors compared");
}

/// The greatest difference, in steps, between the maker's samples and those of a file the
/// baseline's program made without noise.
fn difference(file: &str, mode: wsjt_rust_receive::OperatingMode) -> i32 {
    let expected = read_wav(&repository_file("fixtures/transmit").join(file));
    let signal = signal("CQ K1ABC FN42", 1500.0).amplitude(1.0);
    let mut mix = Mix::silence(expected.len());
    mix.add(mode, 0, &signal);
    let peak = mix.0.iter().fold(0f64, |m, x| m.max(x.abs()));
    let differences = mix
        .0
        .iter()
        .zip(&expected)
        .map(|(x, e)| ((x * 32_766.9 / peak).round() as i32 - i32::from(*e)).abs());
    differences.max().unwrap()
}

#[test]
fn ft8_samples_are_those_of_ft8sim() {
    let steps = difference("ft8sim-cq-k1abc-fn42-1500.wav", Ft8);
    assert!(steps <= 4, "{steps} steps apart");
}

#[test]
fn ft4_samples_are_those_of_ft4sim() {
    let steps = difference("ft4/ft4sim-cq-k1abc-fn42-1500.wav", Ft4);
    assert!(steps <= 1, "{steps} steps apart");
}

#[test]
fn every_text_of_the_families_has_its_bits() {
    for (name, _, texts) in common::families::FAMILIES {
        for text in texts {
            assert_eq!(bits77(text).len(), 77, "{name}: {text}");
        }
    }
    let raw = "1".repeat(74) + "110";
    assert_eq!(bits77(&raw).to_vec(), digits(&raw));
}

#[test]
fn badly_synchronized_signal_has_9_of_21_sync_tones() {
    let right = tones(Ft8, &bits77("CQ PJ4/K1ABC"), false);
    let mut mix = Mix::silence(period_samples(Ft8));
    let bad = Signal {
        bad_sync: true,
        ..signal("CQ PJ4/K1ABC", 1500.0).amplitude(0.1)
    };
    mix.add(Ft8, 0, &bad);
    let costas = [0, 36, 72].iter().flat_map(|a| (0..7).map(move |n| a + n));
    // The tone of each sync symbol, from its strongest frequency.
    let symbol = symbol_samples(Ft8);
    let start = RATE / 2;
    let kept = costas
        .filter(|k| {
            let at = start + k * symbol;
            let samples = &mix.0[at..at + symbol];
            let power = |tone: usize| {
                let hz = 1500.0 + tone as f64 * tone_spacing_hz(Ft8);
                let (mut c, mut s) = (0.0, 0.0);
                for (n, x) in samples.iter().enumerate() {
                    let phase = 2.0 * std::f64::consts::PI * hz * n as f64 / RATE as f64;
                    c += x * phase.cos();
                    s += x * phase.sin();
                }
                c * c + s * s
            };
            let strongest = (0..8).max_by(|a, b| power(*a).total_cmp(&power(*b)));
            strongest == Some(usize::from(right[*k]))
        })
        .count();
    assert_eq!(kept, 9);
}

#[test]
fn median_of_an_even_count_is_the_floor_of_the_mean_of_the_middle_two() {
    use common::band::median;
    assert_eq!(median(vec![5, -1, 3]), 3);
    assert_eq!(median(vec![-2, -3]), -3);
    assert_eq!(median(vec![400, 100, 201, 300]), 250);
}

#[test]
fn noise_reference_names_its_periods_by_their_time() {
    use common::corpus::label;
    assert_eq!(label(0), "000000");
    assert_eq!(label(999), "040945");
}

#[test]
fn wrong_crc_stands_under_a_valid_code() {
    let bits = bits77("CQ K1ABC FN42");
    let (right, wrong) = (codeword(&bits, false), codeword(&bits, true));
    assert_eq!(right[..77], wrong[..77]);
    assert_ne!(right[77..91], wrong[77..91]);
    assert_ne!(right[91..], wrong[91..]);
}

#[test]
fn signal_has_its_level_over_the_noise() {
    let mean = |x: &[f64]| x.iter().map(|x| x * x).sum::<f64>() / x.len() as f64;
    let noise = mean(&Mix::noise(period_samples(Ft8), NOISE, 1).0);
    let mut mix = Mix::silence(period_samples(Ft8));
    mix.add(Ft8, 0, &signal("CQ K1ABC FN42", 1500.0).snr(-10.0));
    // Within the transmission's even part.
    let power = mean(&mix.0[10_000..150_000]);
    let snr = 10.0 * (power / (noise * 2500.0 / 6000.0)).log10();
    assert!((snr + 10.0).abs() < 0.1, "{snr} dB");
}

#[test]
fn wav_file_gives_the_samples_back() {
    let audio = noise(1000, 3);
    let path = std::env::temp_dir().join(format!("wsjt-rust-receive-{}.wav", std::process::id()));
    write_wav(&path, &audio);
    let read = wav_audio(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(read, audio);
}

// ---------------------------------------------------------------------------------------------
// The reference of the spectrum rows and the free slots.

#[test]
fn sine_of_full_scale_on_a_bin_reads_120() {
    let bin = 512;
    let hz = bin as f64 * RATE as f64 / spectrum::TRANSFORM as f64;
    let mut mix = Mix::silence(spectrum::TRANSFORM);
    mix.add_sine(hz, 0.999);
    let levels = Rows::new().levels(&mix.audio(), 0);
    assert_eq!(levels[bin], 120);
    assert_eq!(levels[bin + 10], 0);
}

#[test]
fn noise_alone_is_judged_free() {
    for mode in [Ft8, Ft4] {
        let samples = period_samples(mode);
        let rows = Rows::new();
        let periods: Vec<Vec<Vec<u8>>> = (0..4)
            .map(|seed| {
                let audio = noise(samples, 100 + seed);
                (0..=samples - spectrum::TRANSFORM)
                    .step_by(spectrum::ROW)
                    .map(|first| rows.levels(&audio, first))
                    .collect()
            })
            .collect();
        let judged = spectrum::judge(mode, &periods, &[]);
        let highest = judged.offsets.iter().filter_map(|o| o.level_db).max();
        assert!(highest <= Some(2), "{highest:?}");
        let free = judged.offsets.iter().filter(|o| o.level_db <= Some(1));
        assert!(free.count() * 100 >= judged.offsets.len() * 95);
        let with_station = spectrum::judge(mode, &periods, &[1000.0]);
        let decoded = with_station.offsets.iter().filter(|o| o.decoded).count();
        let width = spectrum::grid(mode).1;
        // The offsets whose signal overlaps [1000, 1000 + width).
        assert_eq!(decoded as i64, 2 * width / 10 - 1);
    }
}

// ---------------------------------------------------------------------------------------------
// The readers.

#[test]
fn reader_of_jt9_gives_text_values_and_marks() {
    let output = "\
133430  15  0.3 2571 ~  W1FC F5BZB -08                          \n\
000002 -10 -0.2  296 +  N1TRK N4FKH 569 VA                      \n\
000000 -18  0.1 1591 ~  CQ F4GWY JN25                       ? a1\n\
<DecodeFinished>   0  21        0\n";
    let message = |text: &str, snr_db, dt_s, hz| Expected {
        text: text.into(),
        snr_db,
        dt_s,
        hz,
        a_priori: None,
        low_confidence: false,
    };
    assert_eq!(
        parse_jt9(output),
        [
            message("W1FC F5BZB -08", 15, 0.3, 2571.0),
            message("N1TRK N4FKH 569 VA", -10, -0.2, 296.0),
            Expected {
                a_priori: Some(1),
                low_confidence: true,
                ..message("CQ F4GWY JN25", -18, 0.1, 1591.0)
            },
        ]
    );
}

#[test]
fn reader_of_wsjt_codec_gives_its_decodes() {
    let output = "\
{\"v\":1,\"t\":\"ready\",\"modes\":[\"FT8\"],\"protocol\":1}\n\
{\"v\":1,\"t\":\"decode\",\"mode\":\"FT8\",\"time\":\"000000\",\"snr\":-5,\"dt\":0.55,\
\"freq\":691,\"message\":\"YO6OGJ F4IAG R-09\"}\n\
{\"v\":1,\"t\":\"decode_finished\",\"period_end\":\"000000\"}\n";
    assert_eq!(
        parse_codec(output),
        [Expected {
            text: "YO6OGJ F4IAG R-09".into(),
            snr_db: -5,
            dt_s: 0.55,
            hz: 691.0,
            a_priori: None,
            low_confidence: false,
        }]
    );
}

#[test]
fn reader_of_wsjt_codec_gives_the_mark_and_tells_the_periods_apart() {
    let decode = |time: &str, message: &str| {
        format!(
            "{{\"v\":1,\"t\":\"decode\",\"mode\":\"FT8\",\"time\":\"{time}\",\"snr\":-22,\
             \"dt\":0.01,\"freq\":750,\"message\":\"{message}\"}}\n\
             {{\"v\":1,\"t\":\"decode_finished\",\"period_end\":\"{time}\"}}\n"
        )
    };
    let marked = format!("{:<36}?", "CQ F5XYZ JN18");
    let output = decode("120000", "CQ DL1ABC JO62") + &decode("120030", &marked);
    let texts = |time: &str| -> Vec<(String, bool)> {
        let messages = parse_codec(&of_period(&output, time)).into_iter();
        messages.map(|e| (e.text, e.low_confidence)).collect()
    };
    assert_eq!(texts("120000"), [("CQ DL1ABC JO62".into(), false)]);
    assert_eq!(texts("120030"), [("CQ F5XYZ JN18".into(), true)]);
}

#[test]
#[ignore = "the child of every_line_of_a_childs_report_arrives"]
fn reporting_child() {
    child::report("first");
    child::report(&child::value().unwrap());
}

#[test]
fn every_line_of_a_childs_report_arrives() {
    for one_processor in [false, true] {
        let report = child::run("reporting_child", "second", one_processor);
        assert_eq!(report, ["first", "second"]);
    }
}

#[test]
fn reader_of_the_model_gives_its_values() {
    assert!(model::quality("strongDecodedPct") > 0.0);
    assert_eq!(model::numbers("DecodeQuality", "levelDTS").len(), 3);
    assert!(model::text("DecodeQuality", "ft8Recording").ends_with(".wav"));
    assert!(model::figure("ft8BandwidthHz") > 0.0);
}

// ---------------------------------------------------------------------------------------------
// The finder of the recordings.

/// A made-up folder tree, removed with its test: the main checkout `home/main` with `wsjtx` beside
/// it, and its linked worktree `elsewhere/side`.
struct Checkouts(PathBuf);

impl Checkouts {
    fn new(test: &str) -> Checkouts {
        let name = format!("wsjt-rust-receive-{}-{test}", std::process::id());
        let tree = Checkouts(std::env::temp_dir().join(name));
        let git_folder = tree.0.join("home/main/.git/worktrees/side");
        std::fs::create_dir_all(&git_folder).unwrap();
        tree.link(git_folder.to_str().unwrap());
        tree
    }

    fn worktree(&self) -> PathBuf {
        self.0.join("elsewhere/side")
    }

    /// Writes the worktree's `.git` file as git does.
    fn link(&self, git_folder: &str) {
        let text = format!("gitdir: {}\n", git_folder.replace('\\', "/"));
        self.file("elsewhere/side/.git", &text);
    }

    fn file(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// What the file holds that the worktree finds for this recording.
    fn found(&self, name: &str) -> String {
        read_text(&recording_from(&self.worktree(), name))
    }
}

impl Drop for Checkouts {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn linked_worktree_elsewhere_finds_the_recordings_of_the_main_checkout() {
    let tree = Checkouts::new("linked");
    let kept = [
        ("made-up-1", "home/main/migration-data/recordings"),
        ("made-up-2", "home/main/.git/migration-data/recordings"),
        ("made-up-3", "home/wsjtx/samples/FT8"),
        ("made-up-4", "home/wsjtx/samples/FT4"),
    ];
    for (name, folder) in kept {
        tree.file(&format!("{folder}/{name}.wav"), folder);
    }
    for (name, folder) in kept {
        assert_eq!(tree.found(name), folder);
    }
    // As git writes it with worktree.useRelativePaths.
    tree.link("../../home/main/.git/worktrees/side");
    for (name, folder) in kept {
        assert_eq!(tree.found(name), folder, "by a relative link");
    }
}

#[test]
fn recording_above_the_worktree_goes_before_that_of_the_main_checkout() {
    let tree = Checkouts::new("order");
    let folder = "migration-data/recordings/made-up.wav";
    tree.file(&format!("home/main/{folder}"), "main");
    tree.file(&format!("elsewhere/{folder}"), "above");
    assert_eq!(tree.found("made-up"), "above");
}

#[test]
fn missing_recording_fails_and_names_the_places_looked_in() {
    let tree = Checkouts::new("missing");
    let failure = std::panic::catch_unwind(|| recording_from(&tree.worktree(), "made-up"))
        .expect_err("a recording that is nowhere fails the test");
    let said = failure.downcast_ref::<String>().unwrap().replace('\\', "/");
    assert!(said.contains("made-up.wav"), "{said}");
    for place in [
        "elsewhere/side/migration-data/recordings",
        "elsewhere/migration-data/recordings",
        "home/main/migration-data/recordings",
        "home/main/.git/migration-data/recordings",
        "home/wsjtx/samples/FT8",
        "home/wsjtx/samples/FT4",
    ] {
        assert!(said.lines().any(|l| l.ends_with(place)), "{place}: {said}");
    }
}

// ---------------------------------------------------------------------------------------------
// The pace.

#[test]
fn pace_holds_the_decoder_at_the_step_named_until_released() {
    let pace = Arc::new(Pace::default());
    pace.hold(hold(FT8DecoderRun::Final, DecoderPoint::HaltPoint).after(1));
    let step = |run, point| DecoderStep {
        period_start_ms: T0,
        ft8_decoder_run: Some(run),
        point,
    };
    let decoder = thread::spawn({
        let pace = pace.clone();
        move || {
            pace.reached(step(FT8DecoderRun::First, DecoderPoint::HaltPoint));
            pace.reached(step(FT8DecoderRun::Final, DecoderPoint::Begun));
            pace.reached(step(FT8DecoderRun::Final, DecoderPoint::HaltPoint));
            pace.reached(step(FT8DecoderRun::Final, DecoderPoint::HaltPoint));
            pace.reached(step(FT8DecoderRun::Final, DecoderPoint::BeforeEnd));
        }
    });
    while !pace.is_held() {
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(pace.steps().len(), 4);
    assert!(!decoder.is_finished());
    pace.release();
    decoder.join().unwrap();
    assert_eq!(pace.steps().len(), 5);
    assert_eq!(pace.runs(), [(T0, Some(FT8DecoderRun::Final))]);
}

// ---------------------------------------------------------------------------------------------
// The exporter of the audio of the reference outputs.

#[test]
#[ignore = "started by hand: makes the audio of the reference outputs"]
fn export() {
    let mut export = Export {
        root: root(),
        calls: Vec::new(),
    };
    for (name, _, texts) in FAMILIES {
        export.wav(
            &format!("families/{name}/261214_120000.wav"),
            &families::audio(texts),
        );
        export.call(&format!("families/{name}.txt"), &families::call(name));
    }
    export.apriori();
    export.rejected();
    // FT4 needs no reference for the periods with signals: no other message is allowed in them.
    export.corpus("signals", Ft8, &all_with_signals(Ft8));
    for mode in [Ft8, Ft4] {
        export.corpus("noise", mode, &noise_periods());
    }

    let calls = export.file("calls.txt");
    std::fs::write(&calls, export.calls.join("\n") + "\n").unwrap();
    println!("{} lines in {}", export.calls.len(), calls.display());
}

#[test]
fn stream_tells_the_whole_knowledge_with_each_period() {
    use wsjt_rust_receive::decoder_run_schedule::FT8_FINAL_SAMPLES;
    let same = "\"ap_width_hz\":50,\"mycall\":\"HB9BLA\"";
    let common = "\"rxfreq\":1500,\"tx_audio_offset_hz\":2400";
    let fixed = "\"contest_type\":\"none\",\"superfox_mode\":false,\"nfa\":200,\"nfb\":3500";
    let both = "\"his_call\":\"K1ABC\",\"his_grid\":\"FN42\"";
    let cq_only = "\"ft8_ap_on\":true,\"ap_cq_only\":true";
    let two = &["12:00:00", "12:00:30"][..];
    for (name, mode, ap, his, step, utcs) in [
        (
            "ft8-ap-off",
            Ft8,
            "\"ft8_ap_on\":false,\"ap_cq_only\":false",
            "\"his_call\":\"\",\"his_grid\":\"\"",
            0,
            two,
        ),
        ("ft8-step3-cq-only", Ft8, cq_only, both, 3, two),
        ("ft4-step2-cq-only", Ft4, cq_only, both, 2, &two[..1]),
    ] {
        let reference = apriori::reference(name);
        let periods = reference.stream_periods();
        assert_eq!(periods.len(), utcs.len());
        let shown = if mode == Ft8 { "FT8" } else { "FT4" };
        for ((config, audio), utc) in periods.iter().zip(utcs) {
            let expected = format!(
                "{{\"t\":\"configure\",\"mode\":\"{shown}\",\"depth\":3,{ap},{same},{his},\
                 {common},\"qso_progress_state\":{step},{fixed},\"utc\":\"{utc}\"}}"
            );
            assert_eq!(*config, expected);
            assert_eq!(audio.len(), period_samples(mode));
            if mode == Ft4 {
                assert!(*audio == reference.audio(), "the FT4 samples as they are");
                continue;
            }
            let (heard, after) = audio.split_at(FT8_FINAL_SAMPLES as usize);
            assert!(heard.iter().any(|x| *x != 0.0));
            assert!(after.iter().all(|x| *x == 0.0));
        }
    }
}

#[test]
fn stream_holds_each_period_after_its_configuration() {
    let bytes = stream(&[("{1}".into(), vec![0.5]), ("{2}".into(), vec![0.0, -0.5])]);
    let expected = [
        &b"WSJT\x00\x01\x0c\x00"[..],
        b"\x02\x03\x00\x00\x00{1}",
        b"\x01\x02\x00\x00\x00\x00\x40",
        b"\x02\x03\x00\x00\x00{2}",
        b"\x01\x04\x00\x00\x00\x00\x00\x00\xc0",
    ];
    assert_eq!(bytes, expected.concat());
}

// ---------------------------------------------------------------------------------------------
// The wiring of the shack (shack/mod.rs), with messages the test gives in place of Receive and with
// a clock in place of ShackTime.

/// A standard message from this callsign with this grid locator, as receive gives it.
fn message(number: u32, to: &str, from: &str, grid: &str) -> Event {
    use wsjt_rust_receive::*;
    let field = |text: &str, callsign_kind| CallsignField {
        callsign_kind,
        text: Some(text.into()),
        hash_bits: None,
        hash_value: None,
    };
    let to_kind = match to {
        "CQ" => CallsignFieldKind::IsToken,
        _ => CallsignFieldKind::IsCallsign,
    };
    Event::Message(DecodedMessage {
        content: format!("{to} {from} {grid}"),
        frequency_hz: 1000.0 + 100.0 * f64::from(number),
        period_start_ms: T0 + 15_000,
        snr_db: -5,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: Some(MessageFamily::Standard),
        fields: Some(PayloadFields::Standard(StandardFields {
            to_callsign: field(to, to_kind),
            from_callsign: field(from, CallsignFieldKind::IsCallsign),
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Grid,
                text_value: Some(grid.into()),
                numeric_value: None,
            },
        })),
        message_number: number,
        for_rx_frequency: false,
    })
}

#[test]
fn what_is_given_to_the_band_picture_reaches_the_lists_the_shack_log_and_the_collector() {
    let world = Rc::new(RefCell::new(World::default()));
    let of_clock = world.clone();
    let clock: Clock = Rc::new(move || of_clock.borrow().pc_ms as i64);
    let parts = Parts::start(&world, clock, true);
    let pass = |ms: i64| {
        for _ in 0..ms / 100 {
            world.borrow_mut().pc_ms += 100.0;
            world.borrow_mut().passed_ms += 100.0;
            parts.hand_on();
        }
    };
    let run = |messages: Vec<Event>| {
        parts.give(Event::InWork(true));
        messages.into_iter().for_each(|m| parts.give(m));
        parts.give(Event::InWork(false));
        parts.hand_on();
    };
    parts.give(Event::ReadyChanged(true));
    parts.give(Event::NewSource);
    parts.hand_on();
    pass(14_000);
    run(Vec::new());
    pass(15_000);
    let calling = message(1, SHACK, "F5XYZ", "JN18");
    run(vec![message(0, "CQ", "DL1ABC", "JO62"), calling]);
    parts.give(Event::PeriodDecoded(received(T0 + 15_000, 0, 2)));
    parts.hand_on();

    let lists = parts.ranked_lists();
    assert_eq!(lists.len(), 1);
    let order = [format!("{SHACK} F5XYZ JN18"), "CQ DL1ABC JO62".into()];
    assert_eq!(ranked(&lists[0]), order);
    assert_eq!(parts.decoded_messages().len(), 2);
    let decodes = parts.given().into_iter();
    let decodes = decodes.filter(|g| matches!(g, Given::ShackLogDecode(_)));
    assert_eq!(decodes.count(), 2);

    let status = parts.band_picture.borrow().station_status();
    assert_eq!(status.callsign, SHACK);
    assert_eq!(status.grid_locator, GRID);
    assert!(!status.decoding);
    assert_eq!(BAND, "20m");

    pass(SEND_SECONDS * 1000);
    let report = parts.reports(1).remove(0);
    assert_eq!(report.receiver.callsign, SHACK);
    assert_eq!(report.receiver.grid, GRID);
    let expected = [("DL1ABC", "JO62"), ("F5XYZ", "JN18")];
    let expected = expected.map(|(callsign, grid)| (callsign.to_string(), grid.to_string()));
    assert_eq!(reported(&report), expected);

    parts.give(Event::ReadyChanged(false));
    parts.hand_on();
    assert!(!parts.band_picture.borrow().receive_ready());
    assert!(parts.decoded_messages().is_empty());
}

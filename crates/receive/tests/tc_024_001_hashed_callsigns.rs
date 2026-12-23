//! TC-024-001: what the table of hashed callsigns learns, and how a hashed callsign is shown
//! (CL-024-01).
//!
//! A `Factor:` line names the run by the VerificationCase's inputs; "from the requirement" marks
//! one it does not list.

mod common;

use common::reference;
use common::signal::*;
use common::*;
use wsjt_rust_receive::decoder_run_schedule as schedule;
use wsjt_rust_receive::DecoderPoint::{Begun, MessageGiven};
use wsjt_rust_receive::FT8DecoderRun::{First, Second};
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::{Activity, DecodeDepth, PackedText, PayloadFields};

const P: i64 = 15_000;
const ALL: [u32; 3] = [10, 12, 22];
const PJ4: &str = "PJ4/K1ABC";
const PJ4_CQ: &str = "CQ PJ4/K1ABC";

/// A message that names a callsign by its hash of this width: what is transmitted, and what it
/// shows for this word in its place.
fn hashed_message(callsign: &str, bits: u32, shown: &str) -> (String, String) {
    match bits {
        22 => (
            format!("DL1ABC <{callsign}> -11"),
            format!("DL1ABC {shown} -11"),
        ),
        12 => (
            format!("<{callsign}> YW18FIFA"),
            format!("{shown} YW18FIFA"),
        ),
        _ => {
            let mut payload = bits77("K1ABC RR73; W9XYZ <KH1/KH7Z> -08");
            for (n, bit) in payload[56..66].iter_mut().enumerate() {
                *bit = (hash(callsign, 10) >> (9 - n) & 1) as u8;
            }
            let payload = payload.map(|bit| char::from(b'0' + bit));
            let text = format!("K1ABC RR73; W9XYZ {shown} -08");
            (payload.iter().collect(), text)
        }
    }
}

/// Receives a period in which these texts are transmitted, and gives the texts decoded.
#[track_caller]
fn hear(b: &mut Bench, texts: &[&str]) -> Vec<String> {
    let mode = b.world.borrow().mode;
    let signals = texts.iter().enumerate();
    let signals: Vec<Signal> = signals
        .map(|(n, text)| signal(text, 600.0 + 400.0 * n as f64))
        .collect();
    b.take();
    b.feed(&period(mode, &signals, 970));
    b.texts()
}

/// A message with this callsign's hash shows this word.
#[track_caller]
fn assert_shown(b: &mut Bench, callsign: &str, bits: u32, shown: &str) {
    let (sent, text) = hashed_message(callsign, bits, shown);
    assert_eq!(hear(b, &[&sent]), [text], "{bits} bits");
}

#[track_caller]
fn assert_known(b: &mut Bench, callsign: &str, bits: u32) {
    assert_shown(b, callsign, bits, &format!("<{callsign}>"));
}

fn pack(b: &mut Bench, text: &str) {
    b.receive.packed_text(PackedText { text: text.into() });
}

/// Another callsign with the same hash of this width.
fn same_hash(callsign: &str, bits: u32) -> String {
    let letters = || b'A'..=b'Z';
    let suffixes =
        letters().flat_map(move |a| letters().flat_map(move |b| letters().map(move |c| [a, b, c])));
    suffixes
        .flat_map(|s| {
            (0..10).map(move |n| format!("F{n}{}", s.map(char::from).iter().collect::<String>()))
        })
        .find(|c| c != callsign && hash(c, bits) == hash(callsign, bits))
        .expect("a callsign with this hash")
}

// Proves: TC-024-001-P
#[test]
fn callsign_of_a_decoded_message_is_shown_for_its_hash() {
    let mut b = Bench::at_t0(|_| ());
    assert_eq!(hear(&mut b, &[PJ4_CQ]), [PJ4_CQ]);
    assert_eq!(b.learned(PJ4), ALL);
    assert_known(&mut b, PJ4, 22);
}

// Factor: hashWidth=h12
// Factor: hashWidth=h10
// Proves: TC-024-001-P
#[test]
fn callsign_is_shown_for_its_shorter_hashes() {
    for bits in [12, 10] {
        let mut b = Bench::at_t0(|_| ());
        hear(&mut b, &[PJ4_CQ]);
        assert_known(&mut b, PJ4, bits);
    }
}

// Factor: learnedFrom=fromPackedText
// Factor: learnedFrom=fromPackedText, each family and the callsigns it teaches; from the
// requirement
// Proves: TC-024-001-P
#[test]
fn packed_text_teaches_the_callsigns_packer_and_unpacker_add() {
    for (text, learned) in [
        (PJ4_CQ, &[PJ4][..]),
        ("CQ K1ABC FN42", &["K1ABC"]),
        ("W9XYZ K1ABC -11", &["K1ABC", "W9XYZ"]),
        ("W9XYZ <PJ4/K1ABC> -11", &[PJ4, "W9XYZ"]),
        // The field holds the callsign without the suffix, the text with it.
        ("PA9XYZ G4ABC/P RR73", &["G4ABC", "G4ABC/P", "PA9XYZ"]),
        ("<W9XYZ> YW18FIFA", &["W9XYZ", "YW18FIFA"]),
        // Its full callsign is the station called.
        ("YW18FIFA <W9XYZ> RRR", &["W9XYZ"]),
        (
            "K1ABC RR73; W9XYZ <KH1/KH7Z> -08",
            &["K1ABC", "KH1/KH7Z", "W9XYZ"],
        ),
        ("W9XYZ K1ABC 16D NB", &["K1ABC", "W9XYZ"]),
        ("K1ABC W9XYZ R 589 MA", &["K1ABC", "W9XYZ"]),
        ("<PA9XYZ> <G4ABC/P> 570123 IO91NP", &["G4ABC/P", "PA9XYZ"]),
        ("K1ABC FN42 37", &["K1ABC"]),
        ("TNX BOB 73 GL", &[]),
        ("123456789ABCDEF012", &[]),
    ] {
        let mut b = Bench::new();
        pack(&mut b, text);
        let table = b.receive.hashed_callsign_table().hashed_callsigns;
        let mut given: Vec<(String, u32, u32)> = table
            .into_iter()
            .map(|h| (h.callsign, h.hash_bits, h.hash_value))
            .collect();
        given.sort();
        let expected: Vec<(String, u32, u32)> = learned
            .iter()
            .flat_map(|c| ALL.map(|bits| (c.to_string(), bits, hash(c, bits))))
            .collect();
        assert_eq!(given, expected, "{text}");
    }
    let mut b = Bench::at_t0(|_| ());
    pack(&mut b, PJ4_CQ);
    assert_known(&mut b, PJ4, 22);
}

// Factor: learnedFrom=fromShackCallsign
// Factor: learnedFrom=fromShackCallsign, with a nonstandard callsign in FT4, and after it has
// changed; from the requirement
// Proves: TC-024-001-P
#[test]
fn shack_callsign_is_learned_by_a_decoder_run_at_22_bits_only() {
    for (mode, own) in [(Ft8, SHACK), (Ft8, PJ4), (Ft4, PJ4)] {
        let mut b = Bench::at_t0(|w| {
            w.mode = mode;
            w.callsign = own.into();
        });
        hear(&mut b, &[]);
        assert_eq!(b.learned(own), [22], "{own} in {mode:?}");
        assert_known(&mut b, own, 22);
        b.set(|w| w.callsign = "YW18FIFA".into());
        hear(&mut b, &[]);
        assert_eq!(b.learned("YW18FIFA"), [22], "changed, in {mode:?}");
    }
}

// Factor: learnedFrom=fromPackedText, the shack's callsign, and after the settings have changed
// it; from the requirement
// Proves: TC-024-001-E
#[test]
fn packed_text_teaches_the_shack_callsign_of_the_settings_at_22_bits_only() {
    let mut b = Bench::new();
    pack(&mut b, "W9XYZ HB9BLA JN47");
    assert_eq!(b.learned(SHACK), [22]);
    assert_eq!(b.learned("W9XYZ"), ALL);
    b.set(|w| w.callsign = "HB9XYZ".into());
    pack(&mut b, "W9XYZ HB9BLA JN47");
    assert_eq!(b.learned(SHACK), ALL);
}

// Factor: learnedFrom=fromOtherStation
// Factor: learnedFrom=fromOtherStation, in FT4; from the requirement
// Proves: TC-024-001-P
#[test]
fn other_station_is_learned_by_a_decoder_run_with_enable_ap_off() {
    for (mode, decode_depth, other) in [
        (Ft8, DecodeDepth::Normal, PJ4),
        (Ft8, DecodeDepth::Deep, PJ4),
        (Ft4, DecodeDepth::Deep, "W9XYZ"),
    ] {
        let mut b = Bench::at_t0(|w| {
            w.mode = mode;
            w.enable_ap = false;
            w.decode_depth = decode_depth;
            w.context = qso_with(other, None, 1);
        });
        hear(&mut b, &[]);
        b.context(no_qso());
        assert_known(&mut b, other, 22);
    }
}

// Factor: learnedFrom=fromOtherStation, a nonstandard callsign in FT4; from the requirement
// Proves: TC-024-001-E
#[test]
fn nonstandard_other_station_is_not_learned_by_an_ft4_run() {
    let mut b = Bench::at_t0(|w| {
        w.mode = Ft4;
        w.context = qso_with(PJ4, None, 1);
    });
    hear(&mut b, &[]);
    assert_eq!(b.learned(PJ4), Vec::<u32>::new());
    assert_eq!(b.learned(SHACK), [22]);
}

// Factor: learnedFrom=fromA7
// Factor: learnedFrom=fromA7, with Enable AP off no a7 runs; from the requirement
// Proves: TC-024-001-P
#[test]
fn a7_teaches_the_callsigns_of_the_messages_it_tries() {
    for enable_ap in [true, false] {
        let mut b = Bench::at_t0(|w| w.enable_ap = enable_ap);
        assert_eq!(hear(&mut b, &["W9XYZ K1ABC -11"]), ["W9XYZ K1ABC -11"]);
        hear(&mut b, &[]);
        assert_eq!(b.learned("W9XYZ"), Vec::<u32>::new());
        hear(&mut b, &[]);
        if enable_ap {
            assert_known(&mut b, "W9XYZ", 22);
        } else {
            assert_shown(&mut b, "W9XYZ", 22, "<...>");
        }
    }
}

// Factor: learnedFrom=fromA7, the entry of a CQ; from the requirement
// Proves: TC-024-001-N
#[test]
fn dummy_callsign_of_a7_is_never_learned() {
    let mut b = Bench::at_t0(|_| ());
    hear(&mut b, &["CQ K1ABC FN42"]);
    hear(&mut b, &[]);
    hear(&mut b, &[]);
    assert_eq!(b.learned("K1ABC"), ALL);
    assert_eq!(b.learned("QU1RK"), Vec::<u32>::new());
}

// Factor: learnedFrom=fromRejectedMessage
// Proves: TC-024-001-P
#[test]
fn contest_message_that_is_not_given_teaches_its_callsign() {
    let mut b = Bench::at_t0(|_| ());
    let given = hear(&mut b, &["K1ABC/R W9XYZ EN37"]);
    assert_eq!(given, Vec::<String>::new());
    assert_known(&mut b, "W9XYZ", 22);
}

// Factor: learnedFrom=fromRejectedMessage, weak and badly synchronized; from the requirement
// Proves: TC-024-001-E
#[test]
fn weak_and_badly_synchronized_message_that_is_not_given_teaches_its_callsign() {
    for (name, burst) in [("bad-sync", false), ("weak-and-bad-sync", true)] {
        let written = |time: &str| -> Vec<String> {
            let written = reference::jt9_at(&format!("rejected/{name}.txt"), time);
            written.into_iter().map(|e| e.text).collect()
        };
        let (first, second) = (written("120000"), written("120015"));
        let shown: &[&str] = if burst { &[] } else { &[PJ4_CQ] };
        assert_eq!(first, shown, "what the audio {name} is for");
        assert_eq!(second, ["W9XYZ <PJ4/K1ABC> -11"], "jt9 has learned it");
        let mut b = Bench::at_t0(|_| ());
        b.feed(&weak_and_badly_synchronized(burst));
        assert_eq!(b.texts(), first, "{name}");
        assert_eq!(b.learned(PJ4), ALL, "{name}");
        b.take();
        b.feed(&after_weak_and_badly_synchronized());
        assert_eq!(b.texts(), second, "{name}");
    }
}

// Factor: base run, the message is unpacked and has not come yet, and then it comes or is dropped;
// from the requirement
// Proves: TC-024-001-E
#[test]
fn message_teaches_before_it_comes_and_also_when_it_is_dropped() {
    let audio = period(Ft8, &[signal(PJ4_CQ, 900.0)], 971);
    let until = place(First).div_ceil(BLOCK) * BLOCK;
    for dropped in [false, true] {
        let mut b = Bench::at_t0(|_| ());
        b.feed(&audio[..until - BLOCK]);
        b.pace.hold(hold(First, MessageGiven));
        b.give(&audio[until - BLOCK..until]);
        b.pace.wait_until_held();
        assert_eq!(b.learned(PJ4), ALL);
        assert_eq!(b.texts(), Vec::<String>::new());
        if dropped {
            b.lose_audio();
        }
        b.release();
        assert_eq!(b.texts().len(), usize::from(!dropped));
        assert_eq!(b.learned(PJ4), ALL);
    }
}

// Factor: learnedFrom=notLearned
// Factor: learnedFrom=notLearned, hashWidth=h12, and with hashWidth=h10; from the requirement
// Proves: TC-024-001-N
#[test]
fn hash_nobody_taught_is_shown_as_unknown_and_its_message_stays_so() {
    for bits in ALL {
        let mut b = Bench::at_t0(|_| ());
        assert_shown(&mut b, PJ4, bits, "<...>");
        let before = b.messages();
        let field = match before[0].fields.clone() {
            Some(PayloadFields::Standard(f)) => f.from_callsign,
            Some(PayloadFields::Nonstandard(f)) => f.hashed_callsign,
            Some(PayloadFields::Dxpedition(f)) => f.hashed_callsign,
            other => panic!("{other:?}"),
        };
        assert_eq!(field.text, None);
        assert_eq!(field.hash_bits, Some(bits));
        assert_eq!(field.hash_value, Some(hash(PJ4, bits)));
    }
}

// Factor: learnedFrom=notLearned, named by a message that teaches nothing of it; from the
// requirement
// Proves: TC-024-001-N
#[test]
fn message_teaches_only_the_callsigns_the_unpacker_adds() {
    for (text, shown, learned, others) in [
        (
            "W9XYZ K1ABC -11",
            "W9XYZ K1ABC -11",
            &["K1ABC"][..],
            &["W9XYZ"][..],
        ),
        (
            "PA9XYZ G4ABC/P RR73",
            "PA9XYZ G4ABC/P RR73",
            &["G4ABC/P"],
            &["PA9XYZ", "G4ABC"],
        ),
        (
            "W9XYZ <PJ4/K1ABC> -11",
            "W9XYZ <...> -11",
            &[],
            &[PJ4, "W9XYZ"],
        ),
        (
            "<W9XYZ> YW18FIFA",
            "<...> YW18FIFA",
            &["YW18FIFA"],
            &["W9XYZ"],
        ),
        (
            "YW18FIFA <W9XYZ> RRR",
            "YW18FIFA <...> RRR",
            &[],
            &["YW18FIFA", "W9XYZ"],
        ),
        (
            "W9XYZ K1ABC 16D NB",
            "W9XYZ K1ABC 16D NB",
            &[],
            &["W9XYZ", "K1ABC"],
        ),
        (
            "K1ABC W9XYZ R 589 MA",
            "K1ABC W9XYZ R 589 MA",
            &[],
            &["W9XYZ", "K1ABC"],
        ),
        ("K1ABC FN42 37", "K1ABC FN42 37", &["K1ABC"], &[]),
        ("PJ4/K1ABC 37", "PJ4/K1ABC 37", &[PJ4], &["K1ABC"]),
        ("K1ABC", "K1ABC", &[], &["K1ABC"]),
    ] {
        let mut b = Bench::at_t0(|_| ());
        assert_eq!(hear(&mut b, &[text]), [shown]);
        for callsign in learned {
            assert_eq!(b.learned(callsign), ALL, "{callsign} of {text}");
        }
        for callsign in others {
            assert_eq!(
                b.learned(callsign),
                Vec::<u32>::new(),
                "{callsign} of {text}"
            );
        }
    }
}

// Factor: learnedFrom=notLearned, from audio that allows no decode, and at Decode depth fast; from
// the requirement
// Proves: TC-024-001-N
#[test]
fn run_that_decodes_nothing_teaches_not_even_the_shack_callsign() {
    for mode in [Ft8, Ft4] {
        let mut b = Bench::at_t0(|w| {
            w.mode = mode;
            w.context = qso_with("W9XYZ", None, 1);
        });
        b.feed_silence(period_samples(mode));
        assert!(!b.pace.runs().is_empty());
        let table = b.receive.hashed_callsign_table().hashed_callsigns;
        assert_eq!(table, [], "{mode:?}");
        hear(&mut b, &[]);
        assert_eq!(b.learned(SHACK), [22], "{mode:?}");
        assert_eq!(b.learned("W9XYZ"), ALL, "{mode:?}");
    }
    let mut b = Bench::at_t0(|w| {
        w.decode_depth = DecodeDepth::Fast;
        w.context = qso_with("W9XYZ", None, 1);
    });
    let audio = period(Ft8, &[signal(PJ4_CQ, 900.0)], 972);
    let until = place(Second).div_ceil(BLOCK) * BLOCK;
    b.feed(&audio[..until]);
    assert_eq!(b.pace.runs(), [(T0, Some(First)), (T0, Some(Second))]);
    let table = b.receive.hashed_callsign_table().hashed_callsigns;
    assert_eq!(table, [], "before the final decoder run");
    b.feed(&audio[until..]);
    assert_eq!(b.learned(PJ4), ALL);
    assert_eq!(b.learned(SHACK), [22]);
}

// Factor: hashedStation=qsoOtherStation, hashWidth=h10
// Proves: TC-024-001-E
#[test]
fn hash_of_the_other_station_is_shown_as_his_callsign() {
    let taught = same_hash(PJ4, 10);
    let mut b = Bench::at_t0(|w| w.context = qso_with(PJ4, None, 1));
    let cq = format!("CQ {taught} JN18");
    let (sent, text) = hashed_message(PJ4, 10, "<PJ4/K1ABC>");
    // The decoder tries first what is at the Rx offset.
    let at_rx = b.receive.rx_offset_hz() as f64;
    let signals = [signal(&cq, at_rx), signal(&sent, 600.0)];
    b.feed(&period(Ft8, &signals, 973));
    assert_eq!(b.texts(), [cq, text]);
    let steps = b.pace.steps().into_iter();
    let in_first = steps.filter(|s| (s.ft8_decoder_run, s.point) == (Some(First), MessageGiven));
    assert_eq!(in_first.count(), 2, "both of the same decoder run");
}

// Factor: hashWidth=h12, the hash is that of the shack's callsign; from the requirement
// Proves: TC-024-001-E
#[test]
fn hash_of_the_shack_callsign_is_shown_as_it_after_the_lookup() {
    let taught = same_hash(SHACK, 12);
    // Nothing known, another callsign taught, and the same from the other station.
    for (teach, other, shown) in [
        (false, None, SHACK),
        (true, None, &taught),
        (true, Some("YW18FIFA"), SHACK),
    ] {
        let mut b = Bench::at_t0(|w| {
            if let Some(other) = other {
                w.context = qso_with(other, None, 1);
            }
        });
        if teach {
            hear(&mut b, &[&format!("CQ {taught} JN18")]);
        }
        assert_shown(&mut b, SHACK, 12, &format!("<{shown}>"));
    }
    let mut b = Bench::at_t0(|_| ());
    let given = hear(&mut b, &["<HB9BLA> <K1ABC> R 590003 FN42AX"]);
    assert_eq!(given, ["<HB9BLA> <...> R 590003 FN42AX"]);
}

// Factor: base run, two callsigns with the same hash; from the requirement
// Proves: TC-024-001-E
#[test]
fn callsign_learned_last_stands_for_a_hash() {
    let first = "DL1ABC";
    let second = same_hash(first, 12);
    // Without a7, which learns the first one again.
    let mut b = Bench::at_t0(|w| w.enable_ap = false);
    for callsign in [first, &second, first] {
        hear(&mut b, &[&format!("CQ {callsign} JN18")]);
        for bits in [10, 12] {
            let found = b.hashed(bits, hash(first, bits));
            assert_eq!(found.as_deref(), Some(callsign), "{bits} bits");
        }
        assert_known(&mut b, callsign, 12);
    }
    for callsign in [first, &second] {
        let found = b.hashed(22, hash(callsign, 22));
        assert_eq!(found.as_deref(), Some(callsign));
    }
}

// Factor: learnedFrom=fromPackedText, more callsigns than the table keeps at 22 bits; from the
// requirement
// Proves: TC-024-001-E
#[test]
fn table_keeps_the_newest_1000_callsigns_at_22_bits() {
    const KEPT: usize = 1000;
    let mut hashes = std::collections::HashSet::new();
    let callsigns = (0..).map(|n: usize| {
        let letter = |n: usize| char::from(b'A' + (n % 26) as u8);
        format!(
            "F{}{}{}{}",
            n % 10,
            letter(n / 10),
            letter(n / 260),
            letter(n / 6760)
        )
    });
    let callsigns: Vec<String> = callsigns
        .filter(|c| hashes.insert(hash(c, 22)))
        .take(KEPT + 1)
        .collect();
    let mut b = Bench::new();
    let kept = |b: &Bench| {
        let table = b.receive.hashed_callsign_table().hashed_callsigns;
        table.iter().filter(|h| h.hash_bits == 22).count()
    };
    let at_22 = |b: &Bench, callsign: &str| b.hashed(22, hash(callsign, 22)).is_some();
    for callsign in &callsigns[..KEPT] {
        pack(&mut b, &format!("CQ {callsign} JN18"));
    }
    assert_eq!(kept(&b), KEPT);
    assert!(at_22(&b, &callsigns[0]));
    // Learned again it keeps its place, and the next one drops it.
    pack(&mut b, &format!("CQ {} JN18", callsigns[0]));
    pack(&mut b, &format!("CQ {} JN18", callsigns[KEPT]));
    assert_eq!(kept(&b), KEPT);
    assert!(!at_22(&b, &callsigns[0]));
    assert!(at_22(&b, &callsigns[1]));
    assert!(at_22(&b, &callsigns[KEPT]));
}

// Factor: between=withdrawal
// Factor: between=decoderRestart
// Proves: TC-024-001-E
#[test]
fn table_stays_over_a_withdrawal_and_a_restart_of_the_decoder() {
    for restart in [false, true] {
        let mut b = Bench::at_t0(|_| ());
        hear(&mut b, &[PJ4_CQ]);
        b.pace.hold(hold(First, Begun));
        b.feed(&noise(samples_of_ms(12_000), 974));
        b.assert_held();
        if restart {
            b.wait(schedule::FT8_STALL_MS);
            assert!(!b.receive.decoder_run_in_work());
            b.pace.release();
        } else {
            b.lose_audio();
            b.release();
        }
        b.start_audio_at(T0 + 4 * P);
        assert_known(&mut b, PJ4, 22);
    }
}

// Factor: between=otherOperatingMode
// Proves: TC-024-001-E
#[test]
fn table_stays_over_a_change_of_the_operating_mode() {
    let mut b = Bench::at_t0(|_| ());
    hear(&mut b, &[PJ4_CQ]);
    b.mode(Ft4);
    hear(&mut b, &[]);
    assert_known(&mut b, PJ4, 22);
}

// Factor: learnedFrom=fromDecodedMessage, the contest activity shows the message; from the
// requirement
// Proves: TC-024-001-P
#[test]
fn rover_is_learned_with_his_suffix() {
    let mut b = Bench::at_t0(|w| w.activity = Activity::NaVhf);
    let text = "W9XYZ K1ABC/R R FN42";
    assert_eq!(hear(&mut b, &[text]), [text]);
    assert_eq!(b.learned("K1ABC/R"), ALL);
    assert_eq!(b.learned("K1ABC"), Vec::<u32>::new());
}

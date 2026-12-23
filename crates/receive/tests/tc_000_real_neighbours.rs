//! The share of Receive in VerificationCases of the shack: TC-000-001 (a QSO carried on),
//! TC-000-004 (a problem shown until it is gone), TC-000-007 (Auto works stations one after
//! another), TC-000-011 (each station given to an external log) and TC-000-014 (the decoded
//! stations reported). Receive runs with the real BandPicture, Ranking, ShackTime and Settings
//! (shack/mod.rs), from the slice audio to what the parts that are not built are given. Those
//! parts and their steps are missing, so no test here proves its case as a whole.
//!
//! A `Factor:` line names the run by the VerificationCase's inputs and the part of it a test
//! shows; "from the requirement" marks what the case does not list.

mod common;
mod shack;

use std::cell::RefCell;
use std::rc::Rc;

use common::band::{each_cut, going_on, off, wrong_crc};
use common::signal::*;
use common::*;
use shack::{Clock, Given, Parts, Shack, BAND, GRID};
use wsjt_rust_bandpicture::reception_report_limits::SEND_SECONDS;
use wsjt_rust_ranking::RankedList;
use wsjt_rust_receive::coarse_rule::{FOUND_WITHIN_MS, UNDECODED_PERIODS};
use wsjt_rust_receive::DecoderPoint::Begun;
use wsjt_rust_receive::FT8DecoderRun::Final;
use wsjt_rust_receive::OperatingMode::Ft8;
use wsjt_rust_receive::TimingEvidence::{NoEvidence, RhythmOff, StationDecoded};
use wsjt_rust_shacktime::ShackTimeCondition::{Synchronized, Unsynchronized};

fn contents(list: &RankedList) -> Vec<String> {
    let messages = list.ranked_messages.iter();
    messages
        .map(|m| m.decoded_message.content.clone())
        .collect()
}

/// The contents of the messages of the ranked stations, by their rank.
fn ranked(list: &RankedList) -> Vec<String> {
    let mut ranked: Vec<_> = list
        .ranked_messages
        .iter()
        .filter_map(|m| Some((m.rank?, m.decoded_message.content.clone())))
        .collect();
    ranked.sort();
    let ranks: Vec<u32> = ranked.iter().map(|(rank, _)| *rank).collect();
    assert_eq!(ranks, (0..ranked.len() as u32).collect::<Vec<_>>());
    ranked.into_iter().map(|(_, content)| content).collect()
}

// ---------------------------------------------------------------------------------------------
// TC-000-001.

// Factor: base run, from the audio to the messages the QSO counts and the list the operator
// chooses from
// Proves: TC-000-001-P
#[test]
fn stations_heard_in_two_periods_reach_the_qso_and_the_ranked_list_of_their_period() {
    let (first, second) = (cqs(3), vec![cq(3), cq(4)]);
    let mut s = Shack::start(false);
    s.b.feed(&period(Ft8, &first, 1));
    s.b.feed(&period(Ft8, &second, 2));

    let mut given = s.parts.given_to_ranking().into_iter();
    assert_eq!(given.next(), Some(Given::RankingNewSource));
    let (mut numbers, mut ends) = (Vec::new(), Vec::new());
    for item in given {
        match item {
            Given::RankingMessage(m) => numbers.push(m.message_number),
            Given::RankingPeriodDecoded(p) => {
                ends.push((p.period_start_ms, p.first_number, p.next_number));
                assert_eq!(p.next_number, numbers.len() as u32, "after its messages");
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(numbers, [0, 1, 2, 3, 4]);
    assert_eq!(ends, [(T0, 0, 3), (T0 + 15_000, 3, 5)]);

    let decoded = s.parts.decoded_messages();
    let to_qso: Vec<_> = s
        .parts
        .given()
        .into_iter()
        .filter_map(|g| match g {
            Given::Qso(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(to_qso, decoded);

    let lists = s.parts.ranked_lists();
    let listed: Vec<Vec<String>> = lists.iter().map(|l| sorted(contents(l))).collect();
    assert_eq!(listed, [said(&first), said(&second)]);
}

// ---------------------------------------------------------------------------------------------
// TC-000-004.

// Factor: problem=shackTimeNotSynchronized, from the audio to the condition the ShackUI shows
// Proves: TC-000-004-P
#[test]
fn shack_time_off_is_shown_until_a_station_is_decoded_again() {
    const OFF_MS: i64 = 7000;
    let mut s = Shack::start(false);
    let audio = each_cut(Ft8, &vec![off(OFF_MS); UNDECODED_PERIODS]);
    let (before, last) = audio.split_at((UNDECODED_PERIODS - 1) * period_samples(Ft8));
    for (n, period) in before.chunks(period_samples(Ft8)).enumerate() {
        s.b.feed(period);
        assert_eq!(s.time_condition(), (Synchronized, 0), "after period {n}");
    }
    s.b.feed(last);
    let (condition, correction) = s.time_condition();
    assert_eq!(condition, Unsynchronized);
    let left = (correction + OFF_MS).rem_euclid(15_000);
    assert!(
        left <= FOUND_WITHIN_MS || left >= 15_000 - FOUND_WITHIN_MS,
        "{correction}"
    );

    // The rhythm now fits, and nobody is decoded.
    s.b.take();
    s.b.feed(&going_on(Ft8, 2, OFF_MS, &wrong_crc(off(0))));
    let told = s.b.timings();
    assert!(told.contains(&NoEvidence), "{told:?}");
    assert!(!told.contains(&RhythmOff), "{told:?}");
    assert_eq!(s.time_condition(), (Unsynchronized, correction));

    s.b.take();
    s.b.feed(&going_on(Ft8, 2, OFF_MS, &off(0)));
    assert!(s.b.timings().contains(&StationDecoded));
    assert_eq!(s.time_condition().0, Synchronized);
}

// Factor: problem=decodedLate, from the decoder to the list of the period
// Proves: TC-000-004-P
#[test]
fn period_decoded_too_late_is_told_with_its_list_and_the_next_in_time() {
    let mut s = Shack::start(false);
    s.b.pace.hold(hold(Final, Begun));
    s.b.feed(&period(Ft8, &cqs(2), 1));
    s.b.assert_held();
    s.b.wait_until(T0 + 2 * 15_000);
    s.b.release();
    s.b.feed(&period(Ft8, &[cq(2)], 2));
    // Its audio was taken late; the period after it is in time.
    s.b.feed(&period(Ft8, &[cq(3)], 3));
    let lists = s.parts.ranked_lists();
    assert_eq!(lists.len(), 3);
    assert!(lists[0].period_decoded.decoded_late);
    assert!(!lists[2].period_decoded.decoded_late);
    assert_eq!(contents(&lists[2]), said(&[cq(3)]));
}

// Factor: problem=receiveNotReady, from the slice audio to what the band picture gives
// Proves: TC-000-004-P
#[test]
fn receive_not_ready_is_told_until_the_slice_gives_audio_again() {
    let mut s = Shack::start(false);
    s.b.feed(&period(Ft8, &cqs(2), 1));
    let ready = |s: &Shack| s.parts.band_picture.borrow().receive_ready();
    assert!(ready(&s));
    s.b.lose_audio();
    assert!(!ready(&s));
    assert_eq!(s.parts.decoded_messages(), []);
    s.b.start_audio_at(T0 + 2 * 15_000);
    assert!(ready(&s));
    s.b.feed(&period(Ft8, &[cq(2)], 2));
    let list = s.parts.ranked_lists().pop().expect("a list");
    assert_eq!(list.period_decoded.period_start_ms, T0 + 2 * 15_000);
    assert_eq!(contents(&list), said(&[cq(2)]));
}

// ---------------------------------------------------------------------------------------------
// TC-000-007.

// Factor: base run, from the audio to the list Auto chooses from
// Proves: TC-000-007-P
#[test]
fn auto_gets_the_station_that_calls_first_and_then_the_farther_ones() {
    // Under Default (cq, distance, snr) from the shack's JN37: I2XYZ in JN45 about 270 km away,
    // F5XYZ in JN18 about 320 km, EA4XYZ in IN80 about 1100 km; the nearer the stronger.
    let calling = signal(&format!("{SHACK} OE3ABC JN88"), 2000.0).snr(-12.0);
    let signals = [
        cq(3).snr(8.0),
        cq(1).snr(0.0),
        cq(7).snr(-8.0),
        calling.clone(),
    ];
    let mut s = Shack::start(false);
    s.b.feed(&period(Ft8, &signals, 1));
    let lists = s.parts.ranked_lists();
    assert_eq!(lists.len(), 1);
    let order = [calling.text, cq(7).text, cq(1).text, cq(3).text];
    assert_eq!(ranked(&lists[0]), order);

    // The band picture is told of each decoder run once, and of its messages meanwhile.
    let (mut runs, mut in_work) = (0, false);
    for event in s.b.events() {
        match event {
            Event::InWork(now) => {
                assert_ne!(now, in_work);
                in_work = now;
                runs += usize::from(now);
            }
            Event::Message(m) => assert!(in_work, "{m:?}"),
            _ => {}
        }
    }
    assert_eq!(runs, s.b.pace.runs().len());
    assert!(!s.parts.band_picture.borrow().station_status().decoding);
}

// ---------------------------------------------------------------------------------------------
// TC-000-011.

// Factor: given=decodedMessage, from the audio to the shack log
// Factor: given=bandChanged, from the station's band to the shack log
// Proves: TC-000-011-P
#[test]
fn shack_log_gets_each_decoded_message_once_and_the_clearing_at_the_change_of_the_band() {
    let (before, after) = (cqs(3), vec![cq(3), cq(4)]);
    let mut s = Shack::start(false);
    s.b.feed(&period(Ft8, &before, 1));
    s.change_band("40m", 7_074_000.0);
    s.b.feed(&period(Ft8, &after, 2));

    let mut of_the_bands = vec![Vec::new()];
    for given in s.parts.given() {
        match given {
            Given::ShackLogDecode(d) => {
                assert_eq!(d.station_letter, "A");
                assert_eq!(d.operating_mode, wsjt_rust_bandpicture::OperatingMode::Ft8);
                let last = of_the_bands.last_mut().unwrap();
                last.push(d.decoded_message.content);
            }
            Given::ShackLogCleared(c) => {
                assert_eq!(c.station_letter, "A");
                of_the_bands.push(Vec::new());
            }
            _ => {}
        }
    }
    let of_the_bands: Vec<_> = of_the_bands.into_iter().map(sorted).collect();
    assert_eq!(of_the_bands, [said(&before), said(&after)]);
}

// ---------------------------------------------------------------------------------------------
// TC-000-014.

/// Feeds a period of noise, in which the band picture takes the dial frequency.
fn settle_dial(s: &mut Shack) {
    s.b.feed(&period(Ft8, &[], 1));
}

/// The slice gives no audio from now on, and the next send moment passes.
fn pass_a_send_moment(s: &mut Shack) {
    s.b.lose_audio();
    s.b.wait(SEND_SECONDS * 1000);
}

/// The callsigns and grid locators reported, sorted.
fn reported(report: &shack::ipfix::Report) -> Vec<(String, String)> {
    let mut stations: Vec<_> = report
        .senders
        .iter()
        .map(|r| (r.callsign.clone(), r.grid.clone()))
        .collect();
    stations.sort();
    stations
}

/// The stations that call CQ here, with their grid locators, sorted.
fn stations(signals: &[Signal]) -> Vec<(String, String)> {
    let mut stations: Vec<_> = signals
        .iter()
        .map(|s| {
            let words: Vec<&str> = s.text.split(' ').collect();
            (words[1].to_string(), words[2].to_string())
        })
        .collect();
    stations.sort();
    stations
}

// Factor: base run, from the audio to the collector's end of the receptionReports connection
// Proves: TC-000-014-P
#[test]
fn stations_decoded_from_the_audio_are_reported_while_the_operator_allows_it() {
    let signals = cqs(3);
    let mut s = Shack::start(true);
    settle_dial(&mut s);
    s.b.feed(&period(Ft8, &signals, 2));
    let decoded = s.parts.decoded_messages();
    pass_a_send_moment(&mut s);
    let report = s.parts.reports(1).remove(0);
    assert_eq!(report.receiver.callsign, SHACK);
    assert_eq!(report.receiver.grid, GRID);
    assert_eq!(reported(&report), stations(&signals));
    for (sender, message) in report.senders.iter().zip(&decoded) {
        let hz = (DIAL + message.frequency_hz).round();
        assert_eq!(sender.frequency_hz as f64, hz);
        assert_eq!(i32::from(sender.snr_db), message.snr_db);
        assert_eq!(sender.mode, "FT8");
        let begun = (message.period_start_ms / 1000) as u32;
        assert_eq!(sender.flow_start_seconds, begun);
    }
}

// Factor: allowed=notAllowed, from the audio to the collector's end
// Proves: TC-000-014-N
#[test]
fn stations_decoded_are_not_reported_while_the_operator_does_not_allow_it() {
    let mut s = Shack::start(false);
    settle_dial(&mut s);
    s.b.feed(&period(Ft8, &cqs(3), 2));
    assert_eq!(s.parts.decoded_messages().len(), 3);
    pass_a_send_moment(&mut s);
    s.parts.reports(0);
}

// Factor: allowed=switchedOn, from the audio to the collector's end
// Proves: TC-000-014-P
#[test]
fn stations_decoded_after_the_operator_switched_the_reports_on_are_reported() {
    let mut s = Shack::start(false);
    settle_dial(&mut s);
    s.b.feed(&period(Ft8, &cqs(2), 2));
    s.parts.send_reports(true);
    s.b.feed(&period(Ft8, &[cq(3)], 3));
    pass_a_send_moment(&mut s);
    let report = s.parts.reports(1).remove(0);
    assert_eq!(reported(&report), stations(&[cq(3)]));
}

// Factor: allowed=switchedOff, from the audio to the collector's end
// Proves: TC-000-014-P
#[test]
fn stations_decoded_after_the_operator_switched_the_reports_off_are_not_reported() {
    let mut s = Shack::start(true);
    settle_dial(&mut s);
    s.b.feed(&period(Ft8, &cqs(2), 2));
    s.parts.send_reports(false);
    s.b.feed(&period(Ft8, &[cq(3)], 3));
    pass_a_send_moment(&mut s);
    // The stations that waited at the switch went out with it.
    let report = s.parts.reports(1).remove(0);
    assert_eq!(reported(&report), stations(&cqs(2)));
}

// ---------------------------------------------------------------------------------------------
// The wiring itself, with messages the test gives in place of Receive and with a clock in place
// of ShackTime.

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

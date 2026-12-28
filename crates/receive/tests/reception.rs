//! Reception through the station's ports, using generated audio and a controlled clock.
mod common;

use common::signal::*;
use common::*;
use wsjt_rust_receive::OperatingMode::{Ft4, Ft8};
use wsjt_rust_receive::{
    DecoderPoint, PeriodDecoded, SetRxOffset, StationAttribute, TimingEvidence,
};

// Noise, the wrong mode or a damaged checksum must never create a caller for the QSO.
// Proves: TC-007-023
#[test]
fn no_caller_without_a_valid_signal() {
    for (mode, other) in [(Ft8, Ft4), (Ft4, Ft8)] {
        let mut b = Bench::at_t0(|w| w.mode = mode);
        let length = period_samples(mode);
        let mut wrong_mode = period(other, &[cq(0)], 72);
        wrong_mode.resize(length, 0.0);
        b.feed(&bad_crc(mode, &cq(0)));
        assert!(b.messages().is_empty(), "{mode:?} {:?}", b.texts());
        b.feed_silence(length);
        assert!(b.messages().is_empty());
        b.feed(&Mix::noise(length, 0.05, 73).audio());
        assert!(b.messages().is_empty());
        b.feed(&wrong_mode);
        assert!(b.messages().is_empty());
        assert_eq!(b.periods().len(), 4);
        assert!(!b
            .events()
            .contains(&Event::Timing(TimingEvidence::StationDecoded)));
        b.feed(&period(mode, &[cq(0)], 74));
        assert_eq!(b.texts(), [cq(0).text]);
        assert_eq!(b.messages()[0].message_number, 0);
    }
}

// A late result from the previous dial must not offer the operator a contact on the new band.
// Proves: TC-007-024
#[test]
fn retuning_during_a_decode_discards_stale_messages_and_marks_the_period_incomplete() {
    let mut b = Bench::at_t0(|w| w.mode = Ft4);
    b.pace.hold(hold_any(DecoderPoint::Begun));
    b.feed(&period(Ft4, &cqs(3), 75));
    b.assert_held();
    b.dial(Some(DIAL + 1_000_000.0));
    b.release();
    assert!(b.messages().is_empty());
    assert_eq!(
        b.periods(),
        [PeriodDecoded {
            complete: false,
            ..received(T0, 0, 0)
        }]
    );
    assert!(!b
        .events()
        .contains(&Event::Timing(TimingEvidence::StationDecoded)));
    b.feed(&period(Ft4, &[cq(4)], 76));
    assert_eq!(b.texts(), [cq(4).text]);
    assert_eq!(b.periods()[1], received(T0 + 7500, 0, 1));
}

// A station must not hear its own transmission as a caller or mistake it for a high input level.
// Proves: TC-061-010
#[test]
fn transmitting_suppresses_decoding_until_the_next_receive_period() {
    let mut b = Bench::at_t0(|_| ());
    b.set(|w| w.on_air = true);
    b.receive.station_changed(StationAttribute::OnAir);
    let audio = period(Ft8, &[cq(0)], 77);
    b.feed(&audio[..RATE * 2]);
    assert!(b.receive.receive_level_db().is_none());
    b.set(|w| w.on_air = false);
    b.receive.station_changed(StationAttribute::OnAir);
    b.feed(&audio[RATE * 2..]);
    assert!(b.receive.receive_level_db().is_none());
    assert!(b.messages().is_empty());
    assert_eq!(
        b.periods(),
        [PeriodDecoded {
            complete: false,
            transmit_period: true,
            ..received(T0, 0, 0)
        }]
    );
    assert!(b
        .events()
        .iter()
        .any(|e| matches!(e,Event::DetailedRow(r) if r.transmit_period)));
    b.feed(&period(Ft8, &[cq(1)], 78));
    assert!(b.receive.receive_level_db().is_some());
    assert_eq!(b.texts(), [cq(1).text]);
    assert_eq!(b.periods()[1], received(T0 + 15000, 0, 1));
}

// A stray waterfall click during Auto must not move the receiver away from the QSO.
// Proves: TC-006-008
#[test]
fn auto_preserves_the_qso_offset_even_before_audio_is_ready() {
    let mut b = Bench::stored(Some(6000), |_| ());
    assert_eq!(b.receive.rx_offset_hz(), 5000);
    let at = |frequency_hz| SetRxOffset { frequency_hz };
    b.receive.set_rx_offset_by_waterfall(at(199.5));
    assert_eq!(b.receive.rx_offset_hz(), 200);
    b.set(|w| w.auto_on = true);
    b.receive.set_rx_offset_by_waterfall(at(1100.0));
    assert_eq!(b.receive.rx_offset_hz(), 200);
    b.receive.set_rx_offset_by_qso(at(1500.5));
    assert_eq!(b.receive.rx_offset_hz(), 1501);
    b.receive.set_rx_offset_by_qso(at(5000.5));
    assert_eq!(b.receive.rx_offset_hz(), 1501);
}

// Treating RR73 as a locator would give the QSO the wrong exchange and a false position.
// Proves: TC-007-025
#[test]
fn rr73_in_the_grid_field_is_a_signoff() {
    use wsjt_rust_receive::{PayloadFields, QSOExchangeKind};
    let mut b = Bench::at_t0(|_| ());
    let call = signal("CQ K1ABC RR73", 1500.0);
    b.feed(&period(Ft8, &[call], 79));
    assert_eq!(b.texts(), ["CQ K1ABC RR73"]);
    let m = &b.messages()[0];
    assert!(m.for_rx_frequency);
    let Some(PayloadFields::Standard(fields)) = &m.fields else {
        panic!("{m:?}")
    };
    assert_eq!(fields.exchange.exchange_kind, QSOExchangeKind::RogerOr73);
    assert_eq!(fields.exchange.text_value.as_deref(), Some("RR73"));
}

// Auto must not transmit over a decoded station or rely on a vacant frequency from the old dial.
// Proves: TC-065-005
#[test]
fn free_slots_exclude_decoded_signals_and_expire_on_retuning() {
    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, &[cq(0)], 80));
    assert_eq!(b.texts(), [cq(0).text]);
    let status = b.receive.free_slot_status().unwrap();
    let occupied = status
        .grid_offsets
        .iter()
        .find(|o| o.tx_offset_hz == 500)
        .unwrap();
    assert!(occupied.decoded);
    assert!(occupied.level_db.is_some());
    assert!(!status.slots.is_empty());
    assert!(status
        .slots
        .iter()
        .all(|s| s.hi_hz <= 500 || s.lo_hz >= 550));
    b.dial(Some(DIAL + 1_000_000.0));
    let empty = b.receive.free_slot_status().unwrap();
    assert!(empty.slots.is_empty());
    assert!(empty
        .grid_offsets
        .iter()
        .all(|o| !o.decoded && o.level_db.is_none()));
    b.lose_audio();
    assert!(b.receive.free_slot_status().is_none());
}

// The shack must not retime a transmission on the word of a single station.
// Proves: TC-043-007
#[test]
fn an_isolated_caller_cannot_move_the_clock_but_agreeing_callers_can() {
    let mut b = Bench::at_t0(|_| ());
    for n in [1, 5] {
        let mut mix = Mix::noise(period_samples(Ft8), NOISE, 82);
        for call in cqs(n) {
            mix.add(Ft8, samples_of_ms(300) as i64, &call);
        }
        b.feed(&mix.audio());
        let events = b.take();
        assert_eq!(sorted(texts(&events)), said(&cqs(n)));
        let requests: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                Event::Request(ms) => Some(*ms),
                _ => None,
            })
            .collect();
        if n == 1 {
            assert!(requests.is_empty());
        } else {
            assert_eq!(requests.len(), 1);
            assert!((requests[0] + 300).abs() <= 20, "{requests:?}");
        }
    }
}

// A strong call must reach the right period with usable timing and frequency for a reply.
// Proves: TC-003-010
#[test]
fn strong_calls_keep_their_period_time_and_frequency() {
    for (mode, snr, tolerance_s, tolerance_hz) in
        [(Ft8, -15.0, 0.020, 1.0), (Ft4, -10.0, 0.012, 3.0)]
    {
        let mut b = Bench::at_t0(|w| w.mode = mode);
        let signal = signal("CQ K1ABC FN42", 1000.3).snr(snr);
        let mut mix = Mix::noise(period_samples(mode), NOISE, 83);
        mix.add(mode, 0, &signal);
        b.feed(&mix.audio());
        assert_eq!(b.texts(), [signal.text]);
        let m = &b.messages()[0];
        assert_eq!(m.period_start_ms, T0);
        assert!(m.dt_s.abs() <= tolerance_s, "{m:?}");
        assert!((m.frequency_hz - signal.hz).abs() <= tolerance_hz, "{m:?}");
        assert!((f64::from(m.snr_db) - snr).abs() <= 3.0, "{m:?}");
    }
}

// A receiver can still decode loud calls while losing weak stations and overlapping replies.
// Proves: TC-007-026
#[test]
fn sensitivity_and_separation_of_callers_in_noise() {
    const CQ: &str = "CQ K1ABC FN42";
    const REPLY: &str = "W1AW K1ABC RR73";
    let levels: Vec<_> = (0..40).collect();
    for (mode, strong, weak) in [(Ft8, -15.0, -18.0), (Ft4, -10.0, -13.0)] {
        for (snr, required) in [(strong, 90), (weak, 50)] {
            let hits = corpus::on_all_processors(&levels, |&i| {
                let hz = [250.0, 1000.3, 3400.0][i % 3];
                let dt_ms = [-400, 0, 500][i % 3];
                let mut mix = Mix::noise(period_samples(mode), NOISE, 100 + i as u64);
                mix.add(mode, dt_ms * 12, &signal(CQ, hz).snr(snr));
                let decoded = corpus::decode(mode, &mix.audio(), |_| ());
                assert!(
                    decoded.iter().all(|m| m.content == CQ),
                    "{mode:?} {i} {decoded:?}"
                );
                decoded
                    .iter()
                    .any(|m| snr == weak || (f64::from(m.snr_db) - snr).abs() <= 3.0)
            });
            let count = hits.iter().filter(|&&hit| hit).count();
            assert!(
                100 * count >= required * hits.len(),
                "{mode:?} at {snr} dB: {count} of {}",
                hits.len()
            );
        }

        for (spacing, other_snr, required) in [(2.0, -10.0, 90), (1.0, -16.0, 50)] {
            let pairs = corpus::on_all_processors(&levels[..20], |&i| {
                let hz = [700.3, 950.3, 1200.3][i % 3];
                let calls = [
                    signal(CQ, hz).snr(-10.0),
                    signal(REPLY, hz + spacing * tone_spacing_hz(mode)).snr(other_snr),
                ];
                let audio = period(mode, &calls, 200 + i as u64);
                let decoded = corpus::decode(mode, &audio, |_| ());
                assert!(
                    decoded
                        .iter()
                        .all(|m| m.content == CQ || m.content == REPLY),
                    "{mode:?} {i} {decoded:?}"
                );
                decoded.into_iter().map(|m| m.content).collect::<Vec<_>>()
            });
            for (text, share) in [(CQ, 90), (REPLY, required)] {
                let count = pairs.iter().filter(|p| p.iter().any(|t| t == text)).count();
                assert!(
                    100 * count >= share * pairs.len(),
                    "{mode:?} {spacing} spacings, {text}: {count} of {}",
                    pairs.len()
                );
            }
        }
    }
}

// A small timing or frequency error on a clean signal can move a reply outside the caller's window.
// Proves: TC-007-027
#[test]
fn clean_calls_keep_their_delay_and_frequency_across_the_passband() {
    let examples: Vec<_> = (0..20).collect();
    for (mode, seconds, hz) in [(Ft8, 0.020, 1.0), (Ft4, 0.012, 3.0)] {
        corpus::on_all_processors(&examples, |&i| {
            let dt = [-400, 0, 500][(i / 3) % 3];
            let call = signal("CQ K1ABC FN42", [250.0, 250.5, 1000.3][i % 3]);
            let audio = clean_signal(mode, &call, dt, false);
            let messages = corpus::decode(mode, &audio, |_| ());
            assert_eq!(messages.len(), 1, "{mode:?} {i}");
            let m = &messages[0];
            assert_eq!(m.content, call.text);
            assert!(
                (m.dt_s - dt as f64 / 1000.0).abs() <= seconds,
                "{mode:?} {dt} {m:?}"
            );
            assert!((m.frequency_hz - call.hz).abs() <= hz, "{mode:?} {m:?}");
        });
    }
}

// A false caller on a quiet band could make Auto transmit when nobody called.
// Proves: TC-007-028
#[test]
fn noise_alone_does_not_create_a_caller() {
    let periods: Vec<_> = (0..250).collect();
    let mut hits = Vec::new();
    for mode in [Ft8, Ft4] {
        let decoded = corpus::on_all_processors(&periods, |&i| {
            let level = [0.001, 0.01, 0.05, 0.1][i % 4];
            let audio = Mix::noise(period_samples(mode), level, 300 + i as u64).audio();
            corpus::decode(mode, &audio, |_| ())
        });
        for (i, messages) in decoded.into_iter().enumerate() {
            for m in messages {
                hits.push((mode, 300 + i, m.content));
            }
        }
    }
    // jt9 of WSJT-X 3.3.0-beta4 prints the same one for the same audio.
    let jt9 = [(Ft4, 310, "IX7ULQ/P CF6ML R KF07")];
    let hits: Vec<_> = hits
        .iter()
        .map(|(m, seed, text)| (*m, *seed, text.as_str()))
        .collect();
    assert_eq!(hits, jt9, "(mode, seed, text)");
}

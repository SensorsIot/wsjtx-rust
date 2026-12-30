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

/// The stations of a busy band on 40 m, each with a CQ of its own at its lowest tone in Hz.
fn busy_band(stations_hz: &[f64]) -> Vec<signal::Signal> {
    let letters = ('A'..='Z').flat_map(|a| ('A'..='Z').map(move |b| (a, b)));
    let calls = letters.map(|(a, b)| format!("CQ K1{a}{b} FN42"));
    let stations = calls.zip(stations_hz);
    stations.map(|(call, &hz)| signal(&call, hz)).collect()
}

// The operator must see all the room on a busy band, but no place on a station that is there, also
// when one of its periods was missed, and none from the old dial. A strong signal nobody can decode
// closes nothing, so its level must show it.
// Proves: TC-065-005
#[test]
fn free_slots_exclude_decoded_signals_and_expire_on_retuning() {
    // The recorded band of issue #1385: 40 m on 2026-12-30 at 23:03.
    let before = [
        229.0, 310.0, 352.0, 488.0, 709.0, 796.0, 875.0, 891.0, 951.0, 1129.0, 1154.0, 1299.0,
        1321.0, 1410.0, 1500.0, 1544.0, 1625.0, 1710.0, 1717.0, 1790.0, 1802.0, 1912.0, 2002.0,
        2032.0, 2355.0, 2456.0, 2587.0, 2624.0, 2665.0, 2747.0, 2860.0, 2868.0, 2913.0, 2934.0,
        3021.0,
    ];
    // The station at 550 Hz stands on the limit of the slot from 600 Hz: a decode a fraction of a
    // Hz too high would close 600 Hz.
    let latest = [
        229.0, 412.0, 488.0, 549.5, 709.0, 875.0, 891.0, 951.0, 1129.0, 1155.0, 1299.0, 1321.0,
        1333.0, 1369.0, 1454.0, 1500.0, 1514.0, 1545.0, 1710.0, 1716.0, 1790.0, 1802.0, 1956.0,
        2002.0, 2031.0, 2082.0, 2556.0, 2587.0, 2664.0, 2857.0, 2913.0, 3023.0,
    ];
    let undecodable_hz = 2230;
    let gone = signal("CQ DL1ABC JO62", 650.0);
    let nobody = |seed| period(Ft8, &[], seed);

    let mut b = Bench::at_t0(|_| ());
    b.feed(&period(Ft8, std::slice::from_ref(&gone), 80));
    assert_eq!(b.texts(), [gone.text]);
    b.feed(&nobody(81));
    b.feed(&period(Ft8, &busy_band(&before), 82));
    b.feed(&nobody(83));
    let mut mix = Mix::noise(period_samples(Ft8), NOISE, 84);
    for station in busy_band(&latest) {
        mix.add(Ft8, 0, &station);
    }
    let undecodable = bad_crc(Ft8, &signal("CQ F5XYZ JN18", undecodable_hz as f64));
    for (sample, x) in mix.0.iter_mut().zip(undecodable) {
        *sample += f64::from(x);
    }
    b.feed(&mix.audio());
    // The busy periods are judged in the next period of their parity.
    b.feed(&nobody(85));

    let status = b.receive.free_slot_status().unwrap();
    let slots: Vec<_> = status.slots.iter().map(|s| (s.lo_hz, s.hi_hz)).collect();
    let heard: Vec<_> = b.messages().iter().map(|m| m.frequency_hz).collect();
    assert_eq!(
        slots,
        [
            (600, 700),
            (1010, 1120),
            (1210, 1290),
            (1860, 1910),
            (2140, 2350)
        ],
        "every place between the stations of the last two periods is free, and no other; decoded \
         at {heard:?} Hz"
    );
    let levels = |offsets_hz: std::ops::RangeInclusive<i64>| -> Vec<i32> {
        let offsets = status.grid_offsets.iter();
        offsets
            .filter(|o| offsets_hz.contains(&o.tx_offset_hz))
            .map(|o| o.level_db.expect("a level measured"))
            .collect()
    };
    let covered = levels(undecodable_hz - 20..=undecodable_hz + 20);
    let quiet = [levels(600..=650), levels(1010..=1070), levels(1210..=1240)].concat();
    assert!(
        *covered.iter().min().unwrap() >= quiet.iter().max().unwrap() + 10,
        "the strong signal nobody can decode is far louder than the quiet places, or Free goes \
         onto it: {covered:?} dB against {quiet:?} dB"
    );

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

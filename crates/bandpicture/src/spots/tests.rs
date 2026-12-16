use super::*;

const NOW: i64 = 1_800_000_000;

fn spot(receiver: &str, band: &str, sent_seconds: i64, snr_db: i32) -> PSKSpot {
    PSKSpot {
        heard_callsign: "HB9ABC".into(),
        receiver: receiver.into(),
        operating_mode: Some(OperatingMode::Ft8),
        band: Some(band.into()),
        sent_seconds,
        snr_db: Some(snr_db),
    }
}

fn place(band: &str) -> Place {
    (Some(band.into()), Some(OperatingMode::Ft8))
}

#[test]
fn each_band_of_a_receiver_holds_its_own_newest_spot() {
    let mut spots = KeptSpots::default();
    for s in [
        spot("K1ABC", "20m", NOW - 50, -1),
        spot("K1ABC", "40m", NOW - 10, -2),
        spot("K1ABC", "20m", NOW - 60, -3),
        spot("K1ABC", "20m", NOW - 50, -4),
    ] {
        spots.take(s, "HB9ABC", None, NOW);
    }
    let heard = |band| spots.heard_at("K1ABC", &place(band), NOW);
    // Of two spots with the same time the later come is the newest.
    assert_eq!(
        heard("20m").map(|h| (h.seconds, h.snr_db)),
        Some((NOW - 50, Some(-4)))
    );
    assert_eq!(
        heard("40m").map(|h| (h.seconds, h.snr_db)),
        Some((NOW - 10, Some(-2)))
    );
    assert_eq!(heard("15m"), None);
}

#[test]
fn room_is_made_by_the_newest_spot_of_each_receiver() {
    let mut spots = KeptSpots::default();
    // The receiver 0 has the oldest spot of all, and a new one on another band.
    for n in 0..HEARD_MAX as i64 {
        let s = spot(&format!("R{n}"), "20m", NOW - 500 + n, 0);
        spots.take(s, "HB9ABC", None, NOW);
    }
    spots.take(spot("R0", "40m", NOW, 0), "HB9ABC", None, NOW);
    spots.take(spot("ONEMORE", "20m", NOW - 599, 0), "HB9ABC", None, NOW);
    assert_eq!(spots.of_shack.len(), HEARD_MAX);
    for (receiver, kept) in [("R0", true), ("R1", false), ("R2", true), ("ONEMORE", true)] {
        assert_eq!(spots.of_shack.contains_key(receiver), kept, "{receiver}");
    }
}

#[test]
fn an_extreme_sent_time_does_not_overflow() {
    let mut spots = KeptSpots::default();
    for sent in [i64::MIN, i64::MAX] {
        spots.take(spot("K1ABC", "20m", sent, 0), "HB9ABC", None, NOW);
    }
    let heard = spots.heard_at("K1ABC", &place("20m"), NOW);
    assert_eq!(heard.map(|h| h.seconds), Some(NOW));
}

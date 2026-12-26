//! TC-039-020 'Who hears the station, from PSK Reporter' (CL-039-20), with the TestFake of the
//! pskSpots connection; the form of a payload is read at PSKSpot::from_payload.

mod common;

use common::*;
use wsjt_rust_bandpicture::psk_spot_limits::{HEARD_MAX, HEARD_WINDOW_SECONDS, MAX_FIELD_LENGTH};
use wsjt_rust_bandpicture::HearingCondition::{Heard, No, NotReporting, Unknown};
use wsjt_rust_bandpicture::*;

/// A station that is not the shack, the QSO's other station or the receiver under test.
const ANOTHER: &str = "W9XYZ";
const ELSEWHERE: &str = "DL1AA";

/// The spot of the base run: the QSO's other station hears another station.
fn other_hears_another() -> PSKSpot {
    spot(ANOTHER, OTHER, 30)
}

/// heardBy, sendingPSKSpots and the HearingCondition.
#[track_caller]
fn assert_picture(b: &Bench, heard_by: &[&str], sending: &[&str], hearing: HearingCondition) {
    assert_eq!(b.heard_by(), names(heard_by), "heardBy");
    assert_eq!(b.sending(), names(sending), "sendingPSKSpots");
    assert_eq!(b.hearing(), hearing, "otherStationHearing");
}

/// What every value is while the spots are not used: unknown, never no.
#[track_caller]
fn assert_unused(b: &Bench) {
    assert!(!b.bp.psk_spots_in_use());
    assert_eq!(b.heard_by(), names(&[]));
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
    assert_eq!(b.sending(), names(&[]));
    assert_eq!(b.bp.other_station_hearing(), None);
}

/// The time and the SNR of the newest spot, the QSO's other station hearing the station.
#[track_caller]
fn newest(b: &Bench) -> (Option<i64>, Option<i32>) {
    assert_eq!(b.hearing(), Heard);
    let hearing = b.bp.other_station_hearing().expect("an other station");
    (hearing.spot_seconds, hearing.snr_db)
}

// Proves: TC-039-020-P
#[test]
fn other_station_that_hears_another_sends_spots_and_does_not_hear_the_station() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another()]);
    assert!(b.bp.psk_spots_in_use());
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert_picture(&b, &[], &[OTHER], No);
    assert_eq!(b.bp.heard_by_count(), Some(0), "known, also at 0");
}

// Factor: source=ownCallsignAtOtherStation
// Proves: TC-039-020-P
#[test]
fn other_station_hears_the_station_with_the_time_and_snr_of_the_spot() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, OTHER, 30)]);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
    assert_eq!(newest(&b), (Some(T0 / 1000 - 30), Some(-12)));
}

// Factor: source=ownCallsignElsewhere
// Proves: TC-039-020-P
#[test]
fn station_heard_elsewhere_is_not_heard_by_the_other_station() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, ELSEWHERE, 30), other_hears_another()]);
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE, OTHER], No);
}

// Factor: source=unrelated
// Proves: TC-039-020-N
#[test]
fn unrelated_spot_is_dropped() {
    let mut b = Bench::default();
    b.spots(vec![spot(ANOTHER, ELSEWHERE, 30), other_hears_another()]);
    assert_picture(&b, &[], &[OTHER], No);
}

/// A spot that does not count leaves the other station as one that sends no spot.
#[track_caller]
fn assert_does_not_count(spot: PSKSpot) {
    let mut b = Bench::default();
    b.spots(vec![spot]);
    assert_picture(&b, &[], &[], NotReporting);
}

// Factor: spotMatch=otherBand
// Proves: TC-039-020-P
#[test]
fn spot_of_another_band_does_not_count() {
    assert_does_not_count(PSKSpot {
        band: Some("40m".into()),
        ..other_hears_another()
    });
}

// The band stays, and a spot counts by its band alone.
// Proves: TC-039-020-E
#[test]
fn spot_from_before_another_dial_on_the_same_band_still_counts() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, OTHER, 30), other_hears_another()]);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
    b.dial(Some(DIAL_2));
    let dial = b.bp.station_status().dial_frequency_hz;
    assert_eq!(dial, Some(DIAL_2), "the band picture has the new dial");
    b.advance(1_000);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
}

// Factor: spotMatch=otherOperatingMode
// Proves: TC-039-020-P
#[test]
fn spot_of_the_other_operating_mode_does_not_count() {
    assert_does_not_count(PSKSpot {
        operating_mode: Some(OperatingMode::Ft4),
        ..other_hears_another()
    });
}

// Factor: spotMatch=noOperatingMode
// Proves: TC-039-020-P
#[test]
fn spot_without_an_operating_mode_does_not_count() {
    assert_does_not_count(PSKSpot {
        operating_mode: None,
        ..other_hears_another()
    });
}

// Factor: spotMatch=ft4
// Proves: TC-039-020-P
#[test]
fn spot_in_ft4_counts_for_a_station_in_ft4() {
    let mut setup = Setup::default();
    setup.station.operating_mode = OperatingMode::Ft4;
    let mut b = Bench::new(setup);
    b.spots(vec![PSKSpot {
        operating_mode: Some(OperatingMode::Ft4),
        ..other_hears_another()
    }]);
    assert_picture(&b, &[], &[OTHER], No);
}

// Factor: source=ownCallsignAtOtherStation, spotTime=ahead
// The time of arrival is the shack time in whole seconds, rounded down.
// Proves: TC-039-020-P
#[test]
fn spot_sent_ahead_of_the_shack_time_has_the_time_of_its_arrival() {
    let mut b = Bench::new(Setup {
        start_ms: T0 + 900,
        ..Setup::default()
    });
    b.spots(vec![spot(SHACK, OTHER, -3600)]);
    assert_eq!(newest(&b), (Some(T0 / 1000), Some(-12)));
    b.at(HEARD_WINDOW_SECONDS * 1000 - 1_000);
    assert_eq!(b.hearing(), Heard);
    b.at(HEARD_WINDOW_SECONDS * 1000);
    assert_eq!(b.hearing(), NotReporting);
}

fn spots_of_two_snrs(first_age_s: i64, second_age_s: i64) -> (Option<i64>, Option<i32>) {
    let mut b = Bench::default();
    b.spots(vec![PSKSpot {
        snr_db: Some(5),
        ..spot(SHACK, OTHER, first_age_s)
    }]);
    b.spots(vec![PSKSpot {
        snr_db: Some(-20),
        ..spot(SHACK, OTHER, second_age_s)
    }]);
    assert_eq!(b.heard_by(), names(&[OTHER]), "each callsign once");
    newest(&b)
}

// Factor: source=ownCallsignAtOtherStation, spotTime=notNewer
// Proves: TC-039-020-P
#[test]
fn older_spot_after_a_newer_one_leaves_the_newer_one_shown() {
    let shown = spots_of_two_snrs(30, 90);
    assert_eq!(shown, (Some(T0 / 1000 - 30), Some(5)));
}

// Proves: TC-039-020-E
#[test]
fn of_two_spots_of_one_time_the_later_come_is_the_newest() {
    let shown = spots_of_two_snrs(30, 30);
    assert_eq!(shown, (Some(T0 / 1000 - 30), Some(-20)));
}

// Factor: source=ownCallsignAtOtherStation, snrGiven=withoutSNR
// Proves: TC-039-020-P
#[test]
fn spot_without_an_snr_tells_that_he_hears_without_one() {
    let mut b = Bench::default();
    b.spots(vec![PSKSpot {
        snr_db: None,
        ..spot(SHACK, OTHER, 30)
    }]);
    assert_eq!(newest(&b), (Some(T0 / 1000 - 30), None));
}

// Factor: readWhen=afterWindow
// Proves: TC-039-020-P
#[test]
fn spot_older_than_the_window_counts_no_more() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another()]);
    b.at(HEARD_WINDOW_SECONDS * 1000);
    assert_picture(&b, &[], &[], NotReporting);
}

// The age is taken in whole seconds of the shack time, rounded down.
// Proves: TC-039-020-E
#[test]
fn spot_is_recent_until_it_is_the_window_old() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, OTHER, 0)]);
    b.at(HEARD_WINDOW_SECONDS * 1000 - 1);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
    b.at(HEARD_WINDOW_SECONDS * 1000);
    assert_picture(&b, &[], &[], NotReporting);
}

// Factor: switchChange=usedOffAndOn
// Proves: TC-039-020-P
#[test]
fn spots_not_used_say_unknown_and_are_kept_for_when_they_are_used_again() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another()]);
    b.spots_used(false);
    assert_unused(&b);
    b.run();
    let asked = b.spots_wanted();
    assert_eq!(
        (asked.heard.as_deref(), asked.received_by),
        (Some(SHACK), None)
    );
    // The shack's callsign is still asked for; what comes is kept.
    b.spots(vec![spot(SHACK, ELSEWHERE, 10)]);
    assert_unused(&b);
    b.spots_used(true);
    assert!(b.bp.psk_spots_in_use());
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE, OTHER], No);
}

// Factor: switchChange=readOffAndOn
// Proves: TC-039-020-P
#[test]
fn reading_switched_off_forgets_every_spot() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another(), spot(SHACK, ELSEWHERE, 10)]);
    b.spots_read(false);
    assert_unused(&b);
    b.run();
    let asked = b.spots_wanted();
    assert_eq!((asked.heard, asked.received_by), (None, None));
    b.spots_read(true);
    b.run();
    assert!(b.bp.psk_spots_in_use());
    assert_picture(&b, &[], &[], NotReporting);
}

// Factor: contextChange=otherStationChanged
// The spots of the shack's callsign stay.
// Proves: TC-039-020-P
#[test]
fn change_of_the_other_station_forgets_what_he_received_of_others() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another(), spot(SHACK, ELSEWHERE, 10)]);
    b.other_station(Some(ELSEWHERE));
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE], Heard);
    b.other_station(Some(OTHER));
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE], NotReporting);
}

// Factor: contextChange=otherStationGone
// Proves: TC-039-020-P
#[test]
fn other_station_gone_leaves_no_hearing_and_forgets_what_he_received_of_others() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another(), spot(SHACK, OTHER, 10)]);
    b.other_station(None);
    assert_eq!(b.bp.other_station_hearing(), None);
    assert!(b.bp.psk_spots_in_use());
    assert_eq!(b.heard_by(), names(&[OTHER]));
    assert_eq!(b.sending(), names(&[OTHER]));
    b.run();
    assert_eq!(b.spots_wanted().received_by, None);
}

// Factor: contextChange=callsignChanged
// Proves: TC-039-020-P
#[test]
fn change_of_the_shacks_callsign_forgets_every_spot() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another(), spot(SHACK, ELSEWHERE, 10)]);
    b.callsign("HB9XYZ");
    assert_picture(&b, &[], &[], NotReporting);
    b.run();
    assert_eq!(b.spots_wanted().heard.as_deref(), Some("HB9XYZ"));
    b.callsign(SHACK);
    assert_picture(&b, &[], &[], NotReporting);
}

// Factor: feedChange=feedEnds
// Proves: TC-039-020-P
#[test]
fn end_of_the_feed_forgets_no_spot_and_says_unknown_never_no() {
    let mut b = Bench::default();
    b.spots(vec![other_hears_another()]);
    assert_eq!(
        b.bp.heard_by_count(),
        Some(0),
        "while the feed is connected"
    );
    b.feed_ends();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    assert_picture(&b, &[], &[OTHER], Unknown);
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
}

// Factor: feedChange=feedEndsWhileHeard, source=ownCallsignElsewhere
// Proves: TC-039-020-P
#[test]
fn count_of_who_hears_the_station_stays_after_the_end_of_the_feed() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, ELSEWHERE, 30), other_hears_another()]);
    b.feed_ends();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Error);
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE, OTHER], Unknown);
    assert_eq!(b.bp.heard_by_count(), Some(1));
}

// Factor: feedChange=feedEndsWhileHeard, source=ownCallsignAtOtherStation, until the spot is old
// Proves: TC-039-020-E
#[test]
fn spot_that_counts_says_heard_also_after_the_end_of_the_feed() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, OTHER, 0)]);
    b.feed_ends();
    b.at(HEARD_WINDOW_SECONDS * 1000 - 1);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
    assert_eq!(b.bp.heard_by_count(), Some(1));
    b.at(HEARD_WINDOW_SECONDS * 1000);
    assert_picture(&b, &[], &[], Unknown);
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
}

// Factor: feedChange=feedEndsWhileHeard, source=ownCallsignAtOtherStation, the station no longer
// active in place of the end of the feed
// Proves: TC-039-020-E
#[test]
fn spots_of_a_station_not_active_stay_and_age() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, OTHER, 0)]);
    b.deactivate();
    b.run();
    assert_eq!(b.bp.feed_condition(), FeedCondition::Off);
    assert_picture(&b, &[OTHER], &[OTHER], Heard);
    assert_eq!(b.bp.heard_by_count(), Some(1));
    b.at(HEARD_WINDOW_SECONDS * 1000);
    assert_picture(&b, &[], &[], Unknown);
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
}

// Factor: context=noBand
// Proves: TC-039-020-P
#[test]
fn without_a_band_no_spot_counts_and_hearing_is_unknown() {
    let mut setup = Setup::default();
    setup.station.band = None;
    let mut b = Bench::new(setup);
    b.spots(vec![other_hears_another()]);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert_picture(&b, &[], &[], Unknown);
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
    b.band(Some("20m"));
    assert_eq!(b.bp.heard_by_count(), Some(0), "with a band it is known");
}

// Factor: context=ownCallsignNotAsked
// Proves: TC-039-020-P
#[test]
fn without_a_callsign_to_ask_for_the_count_is_unknown() {
    let mut setup = Setup::default();
    setup.settings.callsign = String::new();
    let mut b = Bench::new(setup);
    b.spots(vec![other_hears_another()]);
    assert_eq!(b.bp.feed_condition(), FeedCondition::Connected);
    assert_eq!(b.spots_wanted().heard, None);
    assert_picture(&b, &[], &[OTHER], No);
    assert_eq!(b.bp.heard_by_count(), None, "unknown, not 0");
}

// Factor: source=ownCallsignElsewhere, otherSends=sendsNone, context=otherStationNotAsked
// Proves: TC-039-020-P
#[test]
fn other_station_that_may_not_be_asked_for_is_unknown() {
    let mut setup = Setup::default();
    setup.station.other_callsign = Some("<...>".into());
    let mut b = Bench::new(setup);
    b.spots(vec![spot(SHACK, ELSEWHERE, 30)]);
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE], Unknown);
    assert_eq!(b.spots_wanted().received_by, None);
}

// Factor: source=ownCallsignElsewhere, otherSends=sendsNone
// Proves: TC-039-020-P
#[test]
fn other_station_that_sends_no_spot_is_not_reporting() {
    let mut b = Bench::default();
    b.spots(vec![spot(SHACK, ELSEWHERE, 30)]);
    assert_picture(&b, &[ELSEWHERE], &[ELSEWHERE], NotReporting);
}

// ---------------------------------------------------------------------------------------------
// heardMax.

fn receiver(n: usize) -> String {
    format!("R{n:03}X")
}

/// heardMax other stations that heard the station, receiver(n) `age(n)` seconds before T0.
fn full(age: impl Fn(usize) -> i64) -> Vec<PSKSpot> {
    (0..HEARD_MAX)
        .map(|n| spot(SHACK, &receiver(n), age(n)))
        .collect()
}

// Factor: source=ownCallsignElsewhere, stationsKept=fullOneOld
// Proves: TC-039-020-P
#[test]
fn at_the_maximum_a_station_without_a_recent_spot_gives_way() {
    let mut b = Bench::default();
    let old = HEARD_WINDOW_SECONDS + 5;
    b.spots(full(|n| if n == 7 { old } else { 100 }));
    assert_eq!(b.heard_by().len(), HEARD_MAX - 1);
    b.spots(vec![spot(SHACK, ELSEWHERE, 30), other_hears_another()]);
    let heard_by = b.heard_by();
    assert_eq!(heard_by.len(), HEARD_MAX);
    assert!(heard_by.contains(&ELSEWHERE.to_string()));
    assert_eq!(b.hearing(), No);
}

// Factor: source=ownCallsignElsewhere, stationsKept=fullAllRecent
// Proves: TC-039-020-P
#[test]
fn at_the_maximum_the_station_with_the_oldest_spot_gives_way() {
    let mut b = Bench::default();
    b.spots(full(|n| if n == 7 { 400 } else { 100 }));
    assert_eq!(b.heard_by().len(), HEARD_MAX);
    b.spots(vec![spot(SHACK, ELSEWHERE, 30), other_hears_another()]);
    let heard_by = b.heard_by();
    assert_eq!(heard_by.len(), HEARD_MAX);
    assert!(heard_by.contains(&ELSEWHERE.to_string()));
    assert!(!heard_by.contains(&receiver(7)));
}

// Proves: TC-039-020-E
#[test]
fn at_the_maximum_the_new_station_is_kept_also_with_the_oldest_spot() {
    let mut b = Bench::default();
    b.spots(full(|n| if n == 7 { 400 } else { 100 }));
    b.spots(vec![spot(SHACK, ELSEWHERE, 500)]);
    let heard_by = b.heard_by();
    assert_eq!(heard_by.len(), HEARD_MAX);
    assert!(heard_by.contains(&ELSEWHERE.to_string()));
    assert!(!heard_by.contains(&receiver(7)));
}

// Proves: TC-039-020-E
#[test]
fn at_the_maximum_the_time_of_a_station_is_that_of_its_newest_spot() {
    let mut b = Bench::default();
    let mut spots = vec![spot(SHACK, &receiver(3), 500)];
    spots.extend(full(|n| if n == 7 { 400 } else { 100 }));
    b.spots(spots);
    b.spots(vec![spot(SHACK, ELSEWHERE, 30)]);
    let heard_by = b.heard_by();
    assert!(heard_by.contains(&receiver(3)), "its newest is 100 s old");
    assert!(!heard_by.contains(&receiver(7)));
}

// Proves: TC-039-020-E
#[test]
fn at_the_maximum_a_spot_of_a_station_kept_gives_up_none() {
    let mut b = Bench::default();
    b.spots(full(|_| 100));
    b.spots(vec![spot(SHACK, &receiver(0), 30)]);
    assert_eq!(b.heard_by().len(), HEARD_MAX);
}

// Proves: TC-039-020-E
#[test]
fn the_maximum_counts_the_stations_of_every_band_and_operating_mode() {
    let mut b = Bench::default();
    b.spots(
        full(|n| if n == 7 { 400 } else { 100 })
            .into_iter()
            .enumerate()
            .map(|(n, s)| match n % 2 {
                0 => s,
                _ => PSKSpot {
                    band: Some("40m".into()),
                    operating_mode: Some(OperatingMode::Ft4),
                    ..s
                },
            })
            .collect(),
    );
    assert_eq!(b.heard_by().len(), HEARD_MAX / 2);
    b.spots(vec![spot(SHACK, ELSEWHERE, 30)]);
    assert_eq!(b.heard_by().len(), HEARD_MAX / 2 + 1);
    b.band(Some("40m"));
    b.operating_mode(OperatingMode::Ft4);
    let heard_by = b.heard_by();
    assert_eq!(heard_by.len(), HEARD_MAX / 2 - 1);
    assert!(!heard_by.contains(&receiver(7)));
}

// ---------------------------------------------------------------------------------------------
// The callsigns asked for.

// Proves: TC-039-020-E
#[test]
fn callsign_is_asked_for_only_in_its_form() {
    let longest = "A".repeat(MAX_FIELD_LENGTH);
    let longer = "A".repeat(MAX_FIELD_LENGTH + 1);
    for (callsign, asked) in [
        ("K1ABC/P", true),
        (longest.as_str(), true),
        (longer.as_str(), false),
        ("k1abc", false),
        ("K1+BC", false),
        ("K1#", false),
        ("K1 ABC", false),
        ("K1ÄBC", false),
    ] {
        let wanted = asked.then(|| callsign.to_string());
        let mut b = Bench::default();
        b.other_station(Some(callsign));
        b.run();
        let received_by = b.spots_wanted().received_by;
        assert_eq!(received_by, wanted, "the other station {callsign}");
    }
    // The settings give the shack's callsign only empty or in a form that may be asked for.
    for (callsign, asked) in [("K1ABC/P", true), ("VP2EDL1ABCDE", true), ("", false)] {
        let wanted = asked.then(|| callsign.to_string());
        let mut b = Bench::default();
        b.callsign(callsign);
        b.run();
        assert_eq!(b.spots_wanted().heard, wanted, "the shack {callsign:?}");
    }
}

// Proves: TC-039-020-E
#[test]
fn callsigns_with_a_slash_match_their_spots() {
    let mut setup = Setup::default();
    setup.settings.callsign = "HB9BLA/P".into();
    setup.station.other_callsign = Some("F/K1ABC".into());
    let mut b = Bench::new(setup);
    b.spots(vec![
        spot("HB9BLA/P", "F/K1ABC", 30),
        spot(SHACK, ELSEWHERE, 30),
    ]);
    assert_picture(&b, &["F/K1ABC"], &["F/K1ABC"], Heard);
}

// ---------------------------------------------------------------------------------------------
// The form of a payload.

/// The example of a payload on PSK Reporter's own page about its MQTT feed.
const PAYLOAD: &str = r#"{"sq":75156832672,"f":14075528,"md":"FT8","rp":4,"t":1795388475,"t_tx":1795388470,"sc":"PP2CS","sl":"GH53nw76","rc":"N9EAT","rl":"EN41WT","sa":108,"ra":291,"b":"20m"}"#;

fn read(payload: &str) -> Option<PSKSpot> {
    PSKSpot::from_payload(payload.as_bytes())
}

/// The payload with one member replaced; `with` is empty where the member is left out.
fn changed(member: &str, with: &str) -> String {
    assert!(PAYLOAD.contains(member), "{member}");
    let payload = PAYLOAD.replace(member, with);
    match with {
        "" => payload.replace(",,", ",").replace("{,", "{"),
        _ => payload,
    }
}

// Proves: TC-039-020-P
#[test]
fn payload_gives_each_feature_from_its_key() {
    assert_eq!(
        read(PAYLOAD),
        Some(PSKSpot {
            heard_callsign: "PP2CS".into(),
            receiver: "N9EAT".into(),
            operating_mode: Some(OperatingMode::Ft8),
            band: Some("20m".into()),
            sent_seconds: 1_795_388_470,
            snr_db: Some(4),
        })
    );
}

// Proves: TC-039-020-E
#[test]
fn payload_features_hold_at_their_edges() {
    let longest = "A".repeat(MAX_FIELD_LENGTH);
    let base = read(PAYLOAD).expect("a spot");
    let sc = |text: &str| changed(r#""sc":"PP2CS""#, &format!(r#""sc":"{text}""#));
    let rc = |text: &str| changed(r#""rc":"N9EAT""#, &format!(r#""rc":"{text}""#));
    let md = |value: &str| changed(r#""md":"FT8""#, &format!(r#""md":{value}"#));
    let band = |value: &str| changed(r#""b":"20m""#, &format!(r#""b":{value}"#));
    let rp = |value: &str| changed(r#""rp":4"#, &format!(r#""rp":{value}"#));
    let with = |f: &dyn Fn(&mut PSKSpot)| {
        let mut spot = base.clone();
        f(&mut spot);
        Some(spot)
    };
    // The escape of "/" is built here, so that it stands in the payload as an escape.
    let escaped = format!("K1ABC{}u002fP", '\\');
    assert!(sc(&escaped).contains('\\'));
    let rows: Vec<(String, Option<PSKSpot>)> = vec![
        (
            sc("pp2cs/p"),
            with(&|s| s.heard_callsign = "PP2CS/P".into()),
        ),
        (sc("A"), with(&|s| s.heard_callsign = "A".into())),
        (sc(&longest), with(&|s| s.heard_callsign = longest.clone())),
        (sc(&escaped), with(&|s| s.heard_callsign = "K1ABC/P".into())),
        (rc("n9eat"), with(&|s| s.receiver = "N9EAT".into())),
        (rc(&longest), with(&|s| s.receiver = longest.clone())),
        (
            md(r#""ft4""#),
            with(&|s| s.operating_mode = Some(OperatingMode::Ft4)),
        ),
        (md(r#""JS8""#), with(&|s| s.operating_mode = None)),
        (md("8"), with(&|s| s.operating_mode = None)),
        (
            changed(r#""md":"FT8""#, ""),
            with(&|s| s.operating_mode = None),
        ),
        (band(r#""70CM""#), with(&|s| s.band = Some("70cm".into()))),
        (band("20"), with(&|s| s.band = None)),
        (rp("-99"), with(&|s| s.snr_db = Some(-99))),
        (rp("99"), with(&|s| s.snr_db = Some(99))),
        (rp("-100"), with(&|s| s.snr_db = None)),
        (rp("100"), with(&|s| s.snr_db = None)),
        (rp("4.5"), with(&|s| s.snr_db = None)),
        // A whole number is one however JSON writes it: with a point, with an exponent.
        (
            rp("12.0").replace("1795388470", "1795388460.0"),
            with(&|s| (s.snr_db, s.sent_seconds) = (Some(12), 1_795_388_460)),
        ),
        (rp("1.2e1"), with(&|s| s.snr_db = Some(12))),
        (rp(r#""4""#), with(&|s| s.snr_db = None)),
        (changed(r#""rp":4"#, ""), with(&|s| s.snr_db = None)),
        (
            changed(r#""t_tx":1795388470"#, ""),
            with(&|s| s.sent_seconds = 1_795_388_475),
        ),
        // An unknown key is not read, whatever its value holds.
        (
            changed(r#""sa":108"#, r#""x":{"sc":"Q0","b":[1,{"rc":"Q1"}]}"#),
            with(&|_| ()),
        ),
    ];
    for (payload, expected) in rows {
        assert_eq!(read(&payload), expected, "{payload}");
    }
}

// Proves: TC-039-020-N
#[test]
fn payload_without_callsign_receiver_or_time_is_no_spot() {
    let longer = "A".repeat(MAX_FIELD_LENGTH + 1);
    let mut rows: Vec<String> = [("sc", "PP2CS"), ("rc", "N9EAT")]
        .iter()
        .flat_map(|(key, value)| {
            let member = format!(r#""{key}":"{value}""#);
            [
                changed(&member, ""),
                changed(&member, &format!(r#""{key}":"""#)),
                changed(&member, &format!(r#""{key}":7"#)),
                changed(&member, &format!(r#""{key}":"{longer}""#)),
            ]
        })
        .collect();
    let t_tx = r#""t_tx":1795388470"#;
    rows.push(changed(t_tx, r#""t_tx":1795388470.5"#));
    rows.push(changed(t_tx, r#""t_tx":"1795388470""#));
    rows.push(changed(r#""t":1795388475,"t_tx":1795388470"#, ""));
    rows.push(changed(
        r#""t":1795388475,"t_tx":1795388470"#,
        r#""t":"1795388475""#,
    ));
    rows.push(String::new());
    rows.push("no JSON".into());
    rows.push(format!("[{PAYLOAD}]"));
    rows.push(format!("{PAYLOAD}}}"));
    rows.push(PAYLOAD[..PAYLOAD.len() - 1].into());
    for payload in rows {
        assert_eq!(read(&payload), None, "{payload}");
    }
    let mut no_text = PAYLOAD.as_bytes().to_vec();
    let at = PAYLOAD.find("PP2CS").expect("the callsign");
    no_text[at] = 0xFF;
    assert_eq!(PSKSpot::from_payload(&no_text), None, "no UTF-8");
}

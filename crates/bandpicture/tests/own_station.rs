//! An OwnStation receives messages and spots with no network or radio.
mod common;

use std::cell::RefCell;
use std::io;
use std::net::SocketAddr;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::{names, Bench, Setup, HANGS, OTHER};
use reception_report_limits::{SEND_SECONDS, TEMPLATE_SEND_MOMENTS};
use wsjt_rust_bandpicture::*;

fn cq(call: &str, number: u32) -> DecodedMessage {
    DecodedMessage {
        content: format!("CQ {call} JN37"),
        frequency_hz: 1000.0,
        period_start_ms: Setup::default().start_ms,
        snr_db: -12,
        dt_s: 0.1,
        a_priori: None,
        low_confidence: false,
        family: Some(MessageFamily::Standard),
        fields: Some(PayloadFields::Standard(StandardFields {
            to_callsign: CallsignField {
                callsign_kind: CallsignFieldKind::IsToken,
                text: Some("CQ".into()),
                hash_bits: None,
                hash_value: None,
            },
            from_callsign: CallsignField {
                callsign_kind: CallsignFieldKind::IsCallsign,
                text: Some(call.into()),
                hash_bits: None,
                hash_value: None,
            },
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Grid,
                text_value: Some("JN37".into()),
                numeric_value: None,
            },
        })),
        message_number: number,
        for_rx_frequency: false,
    }
}

// Each outgoing batch asks once for the collector. Return no address so no socket can open.
#[derive(Default)]
struct Offline(Mutex<Vec<(String, u16)>>);

impl NameResolutionSeam for Offline {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        self.0.lock().unwrap().push((host.into(), port));
        Ok(vec![])
    }
}

fn own_station() -> (Bench, Arc<Offline>) {
    let offline = Arc::new(Offline::default());
    let b = Bench::filled(Setup::default(), |seams, _| {
        seams.name_resolution = offline.clone()
    });
    (b, offline)
}

// An outstanding lookup owns one extra reference. Wait for it even when the expected
// result is silence, so a late request cannot go unnoticed.
fn batches(offline: &Arc<Offline>, owners: usize) -> usize {
    let start = Instant::now();
    while Arc::strong_count(offline) > owners {
        assert!(start.elapsed() < HANGS, "collector lookup still pending");
        std::thread::yield_now();
    }
    let requests = offline.0.lock().unwrap();
    for (host, port) in requests.iter() {
        assert_eq!(host, reception_report_link::COLLECTOR_HOST);
        assert_eq!(*port, reception_report_link::COLLECTOR_PORT);
    }
    requests.len()
}

const INTERVAL: i64 = SEND_SECONDS * 1000;

// False spots would tell other operators that an OtherStation was heard on a band where it was not.
// Proves: TC-039-066
#[test]
fn only_a_reliable_other_station_on_the_decoder_dial_is_reported() {
    let (mut b, offline) = own_station();
    let owners = Arc::strong_count(&offline);
    b.send_reports(true);
    // After the initial templates there is no periodic lookup without a sender.
    b.advance(INTERVAL * TEMPLATE_SEND_MOMENTS as i64);
    let templates = TEMPLATE_SEND_MOMENTS as usize;
    assert_eq!(batches(&offline, owners), templates);
    b.decoding(true);
    let mut doubtful = cq("W1AAA", 0);
    doubtful.low_confidence = true;
    b.bp.decoded_message(doubtful);
    b.bp.decoded_message(cq("HB9BLA", 1));
    let mut free = cq("W2BBB", 2);
    free.family = Some(MessageFamily::FreeText);
    free.fields = Some(PayloadFields::FreeText(FreeTextFields {
        value: free.content.clone(),
    }));
    b.bp.decoded_message(free);
    b.decoding(false);
    b.advance(INTERVAL);
    assert_eq!(batches(&offline, owners), templates, "unreportable decode");

    b.decoding(true);
    let old = Setup::default().dial_hz;
    b.tune(Some(old + 2000.0));
    b.advance(15_000);
    b.bp.decoded_message(cq("W3CCC", 3));
    b.tune(Some(old));
    b.advance(15_000);
    b.bp.decoded_message(cq("W4DDD", 4));
    b.decoding(false);
    b.advance(INTERVAL - 30_000);
    assert_eq!(
        batches(&offline, owners),
        templates,
        "dial changed during decoding"
    );

    b.decoding(true);
    b.bp.decoded_message(cq(OTHER, 5));
    b.decoding(false);
    b.advance(INTERVAL);
    assert_eq!(batches(&offline, owners), templates + 1);
}

// A failed upload must be visible, and switching off an inactive OwnStation must not release queued
// spots.
// Proves: TC-039-067
#[test]
fn loss_is_visible_and_an_inactive_switch_off_sends_nothing() {
    let (mut b, offline) = own_station();
    let owners = Arc::strong_count(&offline);
    b.advance(INTERVAL);
    assert_eq!(batches(&offline, owners), 0, "reporting starts disabled");
    b.send_reports(true);
    b.decoding(true);
    b.bp.decoded_message(cq(OTHER, 0));
    b.decoding(false);
    b.advance(INTERVAL);
    let start = Instant::now();
    while !b.bp.reception_report_lost() {
        assert!(start.elapsed() < HANGS, "missing report loss indication");
        b.bp.run();
        std::thread::yield_now();
    }
    b.decoding(true);
    b.bp.decoded_message(cq("W1AAA", 1));
    b.decoding(false);
    b.deactivate();
    b.advance(INTERVAL);
    assert_eq!(batches(&offline, owners), 1, "no sender while inactive");
    b.send_reports(false);
    assert!(!b.bp.reception_report_lost());
    b.advance(INTERVAL);
    assert_eq!(batches(&offline, owners), 1);
}

struct Feed(Rc<RefCell<(FeedCondition, Vec<PSKSpot>)>>);
impl PskSpotsSeam for Feed {
    fn feed_condition(&self) -> FeedCondition {
        self.0.borrow().0
    }
    fn run(&mut self, inputs: &FeedInputs, _: MonotonicMs) -> Vec<PSKSpot> {
        if !inputs.psk_spots_read {
            assert!(
                inputs.spots_wanted.heard.is_none() && inputs.spots_wanted.received_by.is_none()
            );
        }
        std::mem::take(&mut self.0.borrow_mut().1)
    }
}

// Silence after losing PSK Reporter must not make the operator give up on an OtherStation that
// heard the call.
// Proves: TC-039-068
#[test]
fn hearing_distinguishes_a_report_from_silence_and_missing_evidence() {
    let feed = Rc::new(RefCell::new((FeedCondition::Connected, Vec::new())));
    let mut b = Bench::filled(Setup::default(), |seams, _| {
        seams.psk_spots = Box::new(Feed(feed.clone()))
    });
    let spot = PSKSpot {
        heard_callsign: "HB9BLA".into(),
        receiver: OTHER.into(),
        receiver_grid_square: Some("FN42".into()),
        operating_mode: Some(OperatingMode::Ft8),
        band: Some("20m".into()),
        sent_seconds: Setup::default().start_ms / 1000,
        snr_db: Some(-12),
    };
    let state = |b: &Bench| b.bp.other_station_hearing().unwrap().condition;
    assert_eq!(state(&b), HearingCondition::NotReporting);
    assert_eq!(b.bp.heard_by_count(), Some(0));
    feed.borrow_mut().1.push(PSKSpot {
        heard_callsign: "W1AAA".into(),
        ..spot.clone()
    });
    b.bp.run();
    assert_eq!(state(&b), HearingCondition::No);
    assert_eq!(b.bp.sending_psk_spots(), [OTHER]);
    feed.borrow_mut().1.push(PSKSpot {
        operating_mode: Some(OperatingMode::Ft4),
        ..spot.clone()
    });
    b.bp.run();
    assert_eq!(state(&b), HearingCondition::No);
    feed.borrow_mut().1.push(spot.clone());
    b.bp.run();
    assert_eq!(state(&b), HearingCondition::Heard);
    assert_eq!(b.bp.other_station_hearing().unwrap().snr_db, Some(-12));
    feed.borrow_mut().0 = FeedCondition::Error;
    b.advance(psk_spot_limits::HEARD_WINDOW_SECONDS * 1000 - 1);
    assert_eq!(b.bp.heard_by(), [OTHER]);
    assert_eq!(b.bp.heard_by_count(), Some(1));
    b.advance(1);
    assert_eq!(state(&b), HearingCondition::Unknown);
    assert_eq!(b.bp.heard_by_count(), None);
    *feed.borrow_mut() = (
        FeedCondition::Connected,
        vec![PSKSpot {
            sent_seconds: spot.sent_seconds + psk_spot_limits::HEARD_WINDOW_SECONDS,
            ..spot
        }],
    );
    b.bp.run();
    assert_eq!(state(&b), HearingCondition::Heard);
    b.read_spots(false);
    assert!(b.bp.other_station_hearing().is_none());
    assert!(b.bp.sending_psk_spots().is_empty());
    assert_eq!(b.bp.heard_by_count(), None);
    b.read_spots(true);
    assert_eq!(b.bp.heard_by_count(), Some(0));
}

/// A spot of the shack's callsign as PSK Reporter sends it, with this text for the receiver's locator.
fn payload(receiver: &str, locator: &str, band: &str, seconds: i64, snr_db: i32) -> PSKSpot {
    let text = format!(
        r#"{{"sc":"HB9BLA","sl":"JN37VL","rc":"{receiver}",{locator}"md":"FT8","b":"{band}","t":{seconds},"rp":{snr_db}}}"#
    );
    PSKSpot::from_payload(text.as_bytes()).expect("a valid spot")
}

/// The receivers in the order of their callsigns.
fn receivers(b: &Bench) -> Vec<SpotReceiver> {
    let mut receivers = b.bp.heard_by_receivers();
    receivers.sort_by(|one, other| one.callsign.cmp(&other.callsign));
    receivers
}

/// The operator turns his attention to the surroundings of a receiver that heard him. A receiver without
/// a usable locator must still count as one that heard him, and none may stay once its spot has stopped
/// counting, or he calls in a direction from which nothing shows that he is heard.
// Proves: TC-039-068
#[test]
fn receivers_come_with_their_square_and_go_with_their_spots() {
    let feed = Rc::new(RefCell::new((FeedCondition::Connected, Vec::new())));
    let mut b = Bench::filled(Setup::default(), |seams, _| {
        seams.psk_spots = Box::new(Feed(feed.clone()))
    });
    let give = |b: &mut Bench, spots: Vec<PSKSpot>| {
        feed.borrow_mut().1.extend(spots);
        b.bp.run();
    };
    let start = Setup::default().start_ms / 1000;
    let receiver = |callsign: &str, square: Option<&str>, spot_seconds, snr_db| SpotReceiver {
        callsign: callsign.into(),
        grid_square: square.map(Into::into),
        spot_seconds,
        snr_db: Some(snr_db),
    };
    assert_eq!(receivers(&b), [], "nobody has heard the OwnStation yet");

    give(
        &mut b,
        vec![
            payload("DL1AAA", r#""rl":"JN48AB","#, "20m", start, -12),
            payload("DL2BBB", "", "20m", start, -13),
            payload("DL3CCC", r#""rl":"ZZ99","#, "20m", start, -14),
            payload("DL4DDD", r#""rl":48,"#, "20m", start, -15),
            payload("DL5EEE", r#""rl":"JN","#, "20m", start, -16),
            payload("DL6FFF", r#""rl":"JN49","#, "40m", start, -17),
        ],
    );
    let all = ["DL1AAA", "DL2BBB", "DL3CCC", "DL4DDD", "DL5EEE"];
    assert_eq!(
        b.heard_by(),
        names(&all),
        "'Heard by' keeps every receiver on the band, with or without a usable locator"
    );
    assert_eq!(
        receivers(&b),
        [
            receiver("DL1AAA", Some("JN48"), start, -12),
            receiver("DL2BBB", None, start, -13),
            receiver("DL3CCC", None, start, -14),
            receiver("DL4DDD", None, start, -15),
            receiver("DL5EEE", None, start, -16),
        ],
        "a missing or faulty locator gives no square, and the receiver stays"
    );

    // One hears the OwnStation again, now elsewhere, and its older spot comes late.
    b.advance(60_000);
    give(
        &mut b,
        vec![
            payload("DL1AAA", r#""rl":"JO62","#, "20m", start + 60, -5),
            payload("DL1AAA", r#""rl":"JN48","#, "20m", start + 30, -20),
        ],
    );
    let newest = receiver("DL1AAA", Some("JO62"), start + 60, -5);
    assert_eq!(receivers(&b).len(), all.len(), "each receiver once");
    assert_eq!(receivers(&b)[0], newest, "its newest spot counts");

    let window_ms = psk_spot_limits::HEARD_WINDOW_SECONDS * 1000;
    b.advance(window_ms - 60_000 - 1);
    assert_eq!(receivers(&b).len(), all.len(), "the spots still count");
    b.advance(1);
    assert_eq!(b.heard_by(), names(&["DL1AAA"]));
    assert_eq!(
        receivers(&b),
        [newest],
        "a receiver goes when its spot is too old for 'Heard by'"
    );

    b.set_band(Some("40m"));
    assert_eq!(
        receivers(&b),
        [],
        "the receivers of 20 m go with the change to another band"
    );
    let now = start + psk_spot_limits::HEARD_WINDOW_SECONDS;
    give(
        &mut b,
        vec![payload("DL7GGG", r#""rl":"JO31","#, "40m", now, -8)],
    );
    assert_eq!(
        receivers(&b),
        [receiver("DL7GGG", Some("JO31"), now, -8)],
        "a spot on the new band counts"
    );
    b.read_spots(false);
    assert_eq!(
        receivers(&b),
        [],
        "no receiver stays once the PSK Reporter spots are switched off"
    );
}

#[derive(Clone, Default)]
struct Readers(Rc<RefCell<Vec<&'static str>>>);
impl QsoSeam for Readers {
    fn decoded_message(&mut self, _: DecodedMessage) {
        self.0.borrow_mut().push("QSO")
    }
    fn period_decoded(&mut self, _: PeriodDecoded) {
        self.0.borrow_mut().push("QSO end")
    }
}
impl RankingSeam for Readers {
    fn decoded_message(&mut self, _: DecodedMessage) {
        self.0.borrow_mut().push("rank")
    }
    fn period_decoded(&mut self, _: PeriodDecoded) {
        self.0.borrow_mut().push("rank end")
    }
    fn new_source(&mut self, _: NewSource) {}
}
impl ShackLogSeam for Readers {
    fn station_decode(&mut self, d: StationDecode) {
        assert_eq!(d.station_letter, "A");
        assert_eq!(d.operating_mode, OperatingMode::Ft8);
        assert_eq!(d.decoded_message.content, "CQ K1ABC JN37");
        self.0.borrow_mut().push("decode");
    }
    fn decodes_cleared(&mut self, clear: DecodesCleared) {
        assert_eq!(clear.station_letter, "A");
        self.0.borrow_mut().push("clear");
    }
}

// Ranking needs the current QSO decision and the external log must clear old decodes when the band changes.
// Proves: TC-008-009
#[test]
fn qso_precedes_ranking_and_the_log_follows_the_band() {
    let readers = Readers::default();
    let mut b = Bench::filled(Setup::default(), |seams, _| {
        seams.qso = Box::new(readers.clone());
        seams.ranking = Box::new(readers.clone());
        seams.shack_log = Box::new(readers.clone());
    });
    let msg = cq(OTHER, 0);
    b.bp.decoded_message(msg.clone());
    b.bp.period_decoded(PeriodDecoded {
        period_start_ms: msg.period_start_ms,
        first_number: 0,
        next_number: 1,
        complete: true,
        transmit_period: false,
        decoded_late: false,
    });
    assert_eq!(
        *readers.0.borrow(),
        ["QSO", "rank", "decode", "QSO end", "rank end"]
    );
    readers.0.borrow_mut().clear();
    b.tune(Some(14_075_000.0));
    b.set_band(Some("20m"));
    assert!(readers.0.borrow().is_empty());
    b.set_band(None);
    assert_eq!(b.bp.decoded_messages(), std::slice::from_ref(&msg));
    assert_eq!(*readers.0.borrow(), ["clear"]);
    b.bp.new_source(NewSource);
    assert!(b.bp.decoded_messages().is_empty());
    b.bp.decoded_message(msg);
    b.deactivate();
    assert!(b.bp.decoded_messages().is_empty());
    b.set_band(Some("40m"));
    assert_eq!(
        *readers.0.borrow(),
        ["clear", "QSO", "rank", "decode", "clear"]
    );
}

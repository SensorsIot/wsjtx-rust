use std::cell::RefCell;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::*;
use crate::limits::reception_report_limits::SEND_SECONDS;
use crate::message::{CallsignField, CallsignFieldKind, PayloadFields, StandardFields};
use crate::neighbours::{Activity, QSOExchange, QSOExchangeKind};
use crate::port::PSKSpot;
use crate::seams::{CurrentTimeMs, MonotonicMs};

/// Everything outside the band picture, in one place.
struct Outside {
    seconds: i64,
    callsign: &'static str,
    read: bool,
    used: bool,
    reports_sent: bool,
    live: bool,
    band: Option<&'static str>,
    other: Option<&'static str>,
    dial_hz: Option<f64>,
    decoding: bool,
    /// The PSKSpots the next run of the feed gives.
    spots: Vec<PSKSpot>,
    feed_runs: Vec<FeedInputs>,
    /// The items given out, in their order.
    given: Vec<String>,
}

#[derive(Clone)]
struct Seam(Rc<RefCell<Outside>>);

impl ReceiveSeam for Seam {
    fn receive_ready(&self) -> bool {
        true
    }
}

impl SettingsSeam for Seam {
    fn callsign(&self) -> String {
        self.0.borrow().callsign.into()
    }
    fn grid_locator(&self) -> String {
        "JN47".into()
    }
    fn radio_model(&self) -> Option<String> {
        None
    }
    fn psk_spots_read(&self) -> bool {
        self.0.borrow().read
    }
    fn psk_spots_used(&self) -> bool {
        self.0.borrow().used
    }
    fn shack_id(&self) -> String {
        "0123abc".into()
    }
    fn psk_spots_broker(&self) -> Option<String> {
        None
    }
    fn reception_reports_sent(&self) -> bool {
        self.0.borrow().reports_sent
    }
}

impl StationSeam for Seam {
    fn slice_live(&self) -> bool {
        self.0.borrow().live
    }
    fn band(&self) -> Option<String> {
        self.0.borrow().band.map(str::to_owned)
    }
    fn operating_mode(&self) -> OperatingMode {
        OperatingMode::Ft8
    }
    fn station_letter(&self) -> String {
        "A".into()
    }
    fn other_callsign(&self) -> Option<String> {
        self.0.borrow().other.map(str::to_owned)
    }
    fn dial_frequency_hz(&self) -> Option<f64> {
        self.0.borrow().dial_hz
    }
    fn other_grid(&self) -> Option<String> {
        None
    }
    fn report_sent(&self) -> Option<QSOExchange> {
        None
    }
    fn auto_on(&self) -> bool {
        false
    }
    fn on_air(&self) -> bool {
        false
    }
    fn decoding(&self) -> bool {
        self.0.borrow().decoding
    }
    fn rx_offset_hz(&self) -> f64 {
        0.0
    }
    fn tx_offset_hz(&self) -> f64 {
        0.0
    }
    fn activity_in_force(&self) -> Activity {
        Activity::None
    }
    fn message_to_send(&self) -> Option<String> {
        None
    }
}

impl ShackTimeSeam for Seam {
    fn read(&self) -> ShackTimeReading {
        let ms = self.0.borrow().seconds * 1000;
        ShackTimeReading {
            current_time: CurrentTimeMs(ms),
            monotonic: MonotonicMs(ms),
        }
    }
}

impl Seam {
    fn give(&self, what: String) {
        self.0.borrow_mut().given.push(what);
    }
}

impl QsoSeam for Seam {
    fn decoded_message(&mut self, m: DecodedMessage) {
        self.give(format!("qso {}", m.message_number));
    }
}

impl RankingSeam for Seam {
    fn decoded_message(&mut self, m: DecodedMessage) {
        self.give(format!("ranking {}", m.message_number));
    }
    fn period_decoded(&mut self, _: PeriodDecoded) {
        self.give("ranking period".into());
    }
    fn new_source(&mut self, _: NewSource) {
        self.give("ranking source".into());
    }
}

impl RxFrequencySeam for Seam {
    fn decoded_message(&mut self, m: DecodedMessage) {
        self.give(format!("rx {}", m.message_number));
    }
    fn new_source(&mut self, _: NewSource) {
        self.give("rx source".into());
    }
}

impl ShackLogSeam for Seam {
    fn station_decode(&mut self, d: StationDecode) {
        self.give(format!("log {}", d.decoded_message.message_number));
    }
    fn decodes_cleared(&mut self, _: DecodesCleared) {
        self.give("log cleared".into());
    }
}

impl PskSpotsSeam for Seam {
    fn run(&mut self, inputs: &FeedInputs, _: MonotonicMs) -> Vec<PSKSpot> {
        let mut outside = self.0.borrow_mut();
        outside.feed_runs.push(inputs.clone());
        std::mem::take(&mut outside.spots)
    }
    fn feed_condition(&self) -> FeedCondition {
        FeedCondition::Connected
    }
}

impl RandomSeam for Seam {
    fn random_u32(&mut self) -> u32 {
        7
    }
}

struct Collector(SocketAddr);

impl NameResolutionSeam for Collector {
    fn resolve(&self, _: &str, _: u16) -> io::Result<Vec<SocketAddr>> {
        Ok(vec![self.0])
    }
}

fn band_picture(reports_sent: bool, collector: SocketAddr) -> (Seam, BandPicture) {
    let seam = Seam(Rc::new(RefCell::new(Outside {
        seconds: 1_800_000_000,
        callsign: "HB9ABC",
        read: true,
        used: true,
        reports_sent,
        live: true,
        band: Some("20m"),
        other: Some("K1ABC"),
        dial_hz: Some(14_074_000.0),
        decoding: false,
        spots: Vec::new(),
        feed_runs: Vec::new(),
        given: Vec::new(),
    })));
    let part = BandPicture::new(BandPictureSeams {
        receive: Box::new(seam.clone()),
        settings: Box::new(seam.clone()),
        station: Box::new(seam.clone()),
        shack_time: Box::new(seam.clone()),
        qso: Box::new(seam.clone()),
        ranking: Box::new(seam.clone()),
        rx_frequency: Box::new(seam.clone()),
        shack_log: Box::new(seam.clone()),
        psk_spots: Box::new(seam.clone()),
        name_resolution: Arc::new(Collector(collector)),
        random: Box::new(seam.clone()),
        program_version: "1.2".into(),
    });
    (seam, part)
}

const NOWHERE: ([u8; 4], u16) = ([127, 0, 0, 1], 9);

fn message(message_number: u32) -> DecodedMessage {
    let field = |callsign_kind, text: &str| CallsignField {
        callsign_kind,
        text: Some(text.into()),
        hash_bits: None,
        hash_value: None,
    };
    DecodedMessage {
        content: "CQ DX W9XYZ EN37".into(),
        frequency_hz: 1500.5,
        period_start_ms: 1_799_999_985_500,
        snr_db: -7,
        dt_s: 0.0,
        a_priori: None,
        low_confidence: false,
        family: None,
        fields: Some(PayloadFields::Standard(StandardFields {
            to_callsign: field(CallsignFieldKind::IsToken, "CQ DX"),
            from_callsign: field(CallsignFieldKind::IsCallsign, "W9XYZ"),
            ack: false,
            exchange: QSOExchange {
                exchange_kind: QSOExchangeKind::Grid,
                text_value: Some("EN37".into()),
                numeric_value: None,
            },
        })),
        message_number,
        for_rx_frequency: message_number == 1,
    }
}

fn spot(heard_callsign: &str) -> PSKSpot {
    PSKSpot {
        heard_callsign: heard_callsign.into(),
        receiver: "K1ABC".into(),
        operating_mode: Some(OperatingMode::Ft8),
        band: Some("20m".into()),
        sent_seconds: 1_799_999_999,
        snr_db: Some(-9),
    }
}

#[test]
fn the_feed_runs_from_the_first_run_on_and_once_for_each_change_of_its_inputs() {
    let (seam, mut part) = band_picture(false, NOWHERE.into());
    let runs = |seam: &Seam| seam.0.borrow().feed_runs.len();
    seam.0.borrow_mut().other = Some("W9XYZ");
    part.station_changed(StationAttribute::OtherCallsign);
    assert_eq!(runs(&seam), 0, "before the first run");
    part.run();
    assert_eq!(runs(&seam), 1);
    seam.0.borrow_mut().band = Some("40m");
    part.station_changed(StationAttribute::Band);
    assert_eq!(runs(&seam), 1, "the band is no input");
    seam.0.borrow_mut().used = false;
    part.settings_changed(SettingsAttribute::PskSpotsUsed);
    assert_eq!(runs(&seam), 2);
    let outside = seam.0.borrow();
    let wanted = |run: usize| outside.feed_runs[run].spots_wanted.clone();
    assert_eq!(wanted(0).received_by.as_deref(), Some("W9XYZ"));
    assert_eq!(wanted(1).received_by, None);
    assert_eq!(wanted(1).heard.as_deref(), Some("HB9ABC"));
}

#[test]
fn spots_the_feed_gives_with_a_change_meet_the_new_values() {
    let (seam, mut part) = band_picture(false, NOWHERE.into());
    seam.0.borrow_mut().spots = vec![spot("HB9ABC"), spot("DL1ABC")];
    part.run();
    assert_eq!(part.heard_by(), ["K1ABC"]);
    let hearing = part.other_station_hearing().unwrap();
    assert_eq!(hearing.condition, HearingCondition::Heard);

    // The spot was read from the feed before the callsign changed.
    seam.0.borrow_mut().callsign = "HB9XYZ";
    seam.0.borrow_mut().spots = vec![spot("HB9ABC")];
    part.settings_changed(SettingsAttribute::Callsign);
    assert_eq!(part.heard_by_count(), Some(0));
    let hearing = part.other_station_hearing().unwrap();
    assert_eq!(hearing.condition, HearingCondition::No);

    seam.0.borrow_mut().read = false;
    seam.0.borrow_mut().spots = vec![spot("HB9XYZ")];
    part.settings_changed(SettingsAttribute::PskSpotsRead);
    seam.0.borrow_mut().read = true;
    part.settings_changed(SettingsAttribute::PskSpotsRead);
    assert_eq!(part.heard_by_count(), Some(0));
}

#[test]
fn the_kept_messages_stay_between_their_limits_and_hold_the_latest() {
    let (_, mut part) = band_picture(false, NOWHERE.into());
    for number in 0..3 * MAXIMUM_KEPT as u32 {
        part.decoded_message(message(number));
        let kept = part.decoded_messages();
        let least = MINIMUM_KEPT.min(number as usize + 1);
        assert!((least..=MAXIMUM_KEPT).contains(&kept.len()), "{number}");
        assert_eq!(kept.last().unwrap().message_number, number);
    }
    let kept = part.decoded_messages();
    assert!(kept
        .windows(2)
        .all(|pair| pair[1].message_number == pair[0].message_number + 1));
}

#[test]
fn a_decoded_message_reaches_its_readers_and_the_collector() {
    let collector = UdpSocket::bind("127.0.0.1:0").unwrap();
    collector
        .set_read_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    let (seam, mut part) = band_picture(true, collector.local_addr().unwrap());
    let step = |part: &mut BandPicture, seconds: i64| {
        seam.0.borrow_mut().seconds += seconds;
        part.run();
    };
    step(&mut part, 20);
    seam.0.borrow_mut().decoding = true;
    part.station_changed(StationAttribute::Decoding);
    part.decoded_message(message(1));
    assert_eq!(
        seam.0.borrow().given,
        ["qso 1", "ranking 1", "rx 1", "log 1"]
    );

    step(&mut part, SEND_SECONDS - 20);
    let end = Instant::now() + Duration::from_secs(10);
    let mut datagram = [0; 1500];
    let length = loop {
        assert!(Instant::now() < end, "no reception report");
        part.run();
        if let Ok((length, _)) = collector.recv_from(&mut datagram) {
            break length;
        }
    };
    let holds = |part: &[u8]| datagram[..length].windows(part.len()).any(|w| w == part);
    assert_eq!(datagram[8..16], [0, 0, 0, 0, 0, 0, 0, 7]);
    assert!(holds(
        b"\x06HB9ABC\x04JN47\x0dwsjt-rust 1.2\x00\x0eNo CAT control"
    ));
    // 14 075 500.5 Hz goes up to 14 075 501 Hz, 0xd6c66d; the period starts at 1 799 999 985 s.
    let mut record = b"\x05W9XYZ\x00\x00\xd6\xc6\x6d\xf9\x03FT8\x04EN37\x01".to_vec();
    record.extend(1_799_999_985_u32.to_be_bytes());
    assert!(holds(&record), "{:02x?}", &datagram[..length]);
    assert!(!part.reception_report_lost());
}

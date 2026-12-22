//! TC-039-060 'The other stations decoded, in reception reports to PSK Reporter' (CL-039-28): the
//! band picture sends its ReceptionReports over UDP to a socket on 127.0.0.1 in place of the
//! collector, which reads them strictly in the IPFIX form (common/ipfix.rs). No test reaches
//! PSK Reporter. The PSK Reporter simulator the project names has no collector.
//!
//! Every time is the monotonic time since the shack's start, at which the shack time is T0; the
//! export time of a ReceptionReport tells the send moment it belongs to.

mod common;

use common::ipfix::{self, Receiver, Report, Sender};
use common::*;
use std::net::{SocketAddr, UdpSocket};
use wsjt_rust_bandpicture::reception_report::*;
use wsjt_rust_bandpicture::reception_report_limits::*;
use wsjt_rust_bandpicture::reception_report_link::*;
use wsjt_rust_bandpicture::*;

const SEND_MS: i64 = SEND_SECONDS * 1000;
const T0_S: i64 = T0 / 1000;
/// The messages of a decoder run made from here on are reported: the dial frequency of the start
/// has been taken over, and the wait after it is over.
const SETTLED_MS: i64 = (DIAL_SETTLE_FT8_SECONDS + 1) * 1000;
/// The other station whose decoded message a run is about.
const STATION: &str = "DL1AA";
/// Another one, heard beside it: the few SenderRecords that wait.
const BESIDE: &str = "F5XX";

// ---------------------------------------------------------------------------------------------
// The bench with the collector.

struct Reports {
    b: Bench,
    collector: Collector,
}

fn sending() -> Setup {
    let mut setup = Setup::default();
    setup.settings.reception_reports_sent = true;
    setup
}

impl Reports {
    fn new(setup: Setup) -> Self {
        let collector = Collector::start();
        let b = Bench::new(setup);
        b.names
            .set(COLLECTOR_HOST, Resolved::To(vec![collector.address]));
        Reports { b, collector }
    }

    /// Every ReceptionReport since the shack's start, in the order sent, once there are `n`.
    #[track_caller]
    fn sent(&mut self, n: usize) -> Vec<Report> {
        let collector = &self.collector;
        self.b.until(&format!("{n} reception reports"), |_| {
            collector.datagrams().len() >= n
        });
        self.b.quiet();
        let datagrams = self.collector.datagrams();
        let reports: Vec<Report> = datagrams
            .iter()
            .map(|d| ipfix::read(d).unwrap_or_else(|e| panic!("{e}: {d:02X?}")))
            .collect();
        assert_eq!(reports.len(), n, "{reports:#?}");
        let asked = self.b.names.asked();
        assert!(asked
            .iter()
            .all(|a| *a == (COLLECTOR_HOST.to_string(), COLLECTOR_PORT)));
        reports
    }

    /// The one ReceptionReport since the shack's start.
    #[track_caller]
    fn one(&mut self) -> Report {
        self.sent(1).remove(0)
    }

    /// Goes through the send moments of sendSeconds from this number to that one; each of them
    /// that sends has its reports out before the next comes.
    fn moments(&mut self, from: i64, to: i64) {
        self.moments_sending(from, to, |n| {
            templates_at(n) || n % FLUSH_SEND_MOMENTS as i64 == 0
        });
    }

    /// As `moments`, where `sends` says which of them send.
    fn moments_sending(&mut self, from: i64, to: i64, sends: impl Fn(i64) -> bool) {
        for n in from..=to {
            self.b.at(n * SEND_MS - 100);
            let before = self.b.names.asked().len();
            self.b.at(n * SEND_MS);
            self.b.run();
            // A moment that sends asks for the collector's name, on a thread of its own.
            if sends(n) {
                self.b.until("the collector's name asked for", |b| {
                    b.names.asked().len() > before
                });
                self.b.quiet();
            }
        }
    }

    /// `beside` and then the message, in the first decoder run at a settled moment.
    fn hear_beside(&mut self, message: DecodedMessage) {
        self.b.at(SETTLED_MS);
        self.b.hear(vec![cq(BESIDE, None), message]);
    }
}

/// Whether the send moment of this number, all of them of sendSeconds, carries the templates.
fn templates_at(number: i64) -> bool {
    let first = TEMPLATE_SEND_MOMENTS as i64;
    let at = number * SEND_SECONDS;
    let hour = at / TEMPLATE_SECONDS;
    // The number of the first send moment after the templateSeconds that passed last.
    let first_after = (hour * TEMPLATE_SECONDS).div_euclid(SEND_SECONDS) + 1;
    number <= first || (hour > 0 && number < first_after + first)
}

/// The record of a decoded message of the period that begins at T0.
fn record(callsign: &str, grid: &str, dial: f64) -> Sender {
    Sender {
        callsign: callsign.into(),
        frequency_hz: dial as u64 + 1500,
        snr_db: -10,
        mode: "FT8".into(),
        grid: grid.into(),
        flow_start_seconds: T0_S as u32,
    }
}

fn export(since_start_ms: i64) -> u32 {
    ((T0 + since_start_ms) / 1000) as u32
}

/// The callsigns of the first send moment after this message came beside another one.
#[track_caller]
fn reported_beside(setup: Setup, message: DecodedMessage) -> Vec<String> {
    let mut r = Reports::new(setup);
    r.hear_beside(message);
    r.b.at(SEND_MS);
    let report = r.one();
    report.callsigns().iter().map(|c| c.to_string()).collect()
}

/// Another message came beside it and is reported; it is not.
#[track_caller]
fn assert_not_reported(setup: Setup, message: DecodedMessage) {
    let text = message.content.clone();
    assert_eq!(reported_beside(setup, message), [BESIDE], "{text}");
}

#[track_caller]
fn assert_reported(setup: Setup, message: DecodedMessage) {
    let text = message.content.clone();
    assert_eq!(reported_beside(setup, message), [BESIDE, STATION], "{text}");
}

// ---------------------------------------------------------------------------------------------
// The base run and what is kept.

// Proves: TC-039-060-P
#[test]
fn stations_decoded_go_to_the_collector_at_the_first_send_moment() {
    let mut r = Reports::new(sending());
    r.hear_beside(with_grid("HB9XYZ", STATION, "JO31"));
    r.b.at(SEND_MS - 100);
    r.b.quiet();
    assert_eq!(r.collector.datagrams().len(), 0, "before the send moment");
    assert_eq!(r.b.names.asked(), [], "before the send moment");
    r.b.at(SEND_MS);
    let report = r.one();
    assert_eq!(report.export_time, export(SEND_MS));
    assert_eq!(report.sequence_number, 0);
    assert_eq!(report.observation_domain, OBSERVATION_DOMAIN);
    assert!(report.templates);
    assert_eq!(
        report.receiver,
        Receiver {
            callsign: SHACK.into(),
            grid: "JN37VL".into(),
            software: format!("{DECODING_SOFTWARE_NAME} {PROGRAM_VERSION}"),
            antenna: ANTENNA_INFORMATION.into(),
            rig: "IC-7300".into(),
        }
    );
    assert_eq!(
        report.senders,
        [record(BESIDE, "", DIAL), record(STATION, "JO31", DIAL)]
    );
    assert!(!r.b.bp.reception_report_lost());
}

// The R before a grid locator stands in StandardFields::ack; the grid locator is reported alone.
// Proves: TC-039-060-E
#[test]
fn grid_locator_after_an_r_is_reported_as_the_grid_locator_alone() {
    let mut message = with_grid("HB9XYZ", STATION, "FN42");
    message.content = format!("HB9XYZ {STATION} R FN42");
    let Some(PayloadFields::Standard(fields)) = &mut message.fields else {
        panic!("standard fields");
    };
    fields.ack = true;
    assert_eq!(fields.exchange.text_value.as_deref(), Some("FN42"));
    let mut r = Reports::new(sending());
    r.hear_beside(message);
    r.b.at(SEND_MS);
    assert_eq!(
        r.one().senders,
        [record(BESIDE, "", DIAL), record(STATION, "FN42", DIAL)]
    );
}

// Factor: decoded=cqWithoutGrid
// Proves: TC-039-060-P
#[test]
fn cq_without_a_grid_locator_is_reported() {
    assert_reported(sending(), cq(STATION, None));
}

// Factor: decoded=noGridNoCQ
// Proves: TC-039-060-N
#[test]
fn message_with_neither_a_grid_locator_nor_a_cq_is_not_reported() {
    assert_not_reported(sending(), with_report("HB9XYZ", STATION));
}

// Factor: decoded=notStandard
// Proves: TC-039-060-N
#[test]
fn message_without_standard_fields_of_a_callsign_is_not_reported() {
    let kind = CallsignFieldKind::IsCallsign;
    let with_cq = message(
        "CQ DL1AA",
        MessageFamily::Nonstandard,
        PayloadFields::Nonstandard(NonstandardFields {
            full_callsign: callsign_field(STATION),
            hashed_callsign: field(CallsignFieldKind::IsHash, None),
            hash_second: false,
            cq: true,
            roger_word: String::new(),
        }),
    );
    let with_locator = message(
        "HB9XYZ DL1AA 570123 JO31AA",
        MessageFamily::EuVhf,
        PayloadFields::EuVhf(EuVHFFields {
            to_callsign: callsign_field("HB9XYZ"),
            from_callsign: callsign_field(STATION),
            ack: false,
            rs: 57,
            contest_serial: 123,
            locator: "JO31AA".into(),
        }),
    );
    let free_text = message(
        "CQ DL1AA JO31",
        MessageFamily::FreeText,
        PayloadFields::FreeText(FreeTextFields {
            value: "CQ DL1AA JO31".into(),
        }),
    );
    let without_fields = DecodedMessage {
        family: None,
        fields: None,
        ..cq(STATION, Some("JO31"))
    };
    let grid = || exchange(QSOExchangeKind::Grid, Some("JO31"), None);
    let hashed = standard(
        field(kind, Some("HB9XYZ")),
        field(CallsignFieldKind::IsHash, Some(STATION)),
        grid(),
    );
    let token = standard(
        field(kind, Some("HB9XYZ")),
        field(CallsignFieldKind::IsToken, Some("QRZ")),
        grid(),
    );
    for message in [
        with_cq,
        with_locator,
        free_text,
        without_fields,
        hashed,
        token,
    ] {
        assert_not_reported(sending(), message);
    }
}

// Factor: decoded=lowConfidence
// Proves: TC-039-060-N
#[test]
fn message_of_low_confidence_is_not_reported() {
    assert_not_reported(
        sending(),
        DecodedMessage {
            low_confidence: true,
            ..cq(STATION, Some("JO31"))
        },
    );
}

// Factor: decoded=ownStation
// Proves: TC-039-060-N
#[test]
fn text_with_the_shacks_callsign_and_grid_is_not_reported() {
    assert_not_reported(sending(), with_grid(SHACK, STATION, "JN37"));
}

// Proves: TC-039-060-E
#[test]
fn text_with_only_the_shacks_callsign_or_only_its_grid_is_reported() {
    assert_reported(sending(), with_grid(SHACK, STATION, "JO31"));
    assert_reported(sending(), cq(STATION, Some("JN37")));
}

// Factor: decoded=ownBaseCallsign
// Proves: TC-039-060-N
#[test]
fn text_with_the_base_of_the_shacks_callsign_and_its_grid_is_not_reported() {
    let mut setup = sending();
    setup.settings.callsign = "HB9BLA/P".into();
    assert_not_reported(setup, with_grid(SHACK, STATION, "JN37"));
}

// The endings of step 3 of CL-055-03 are taken off one after the other; where a "/" is left,
// the side after the first one counts when it is not shorter.
// Proves: TC-039-060-E
#[test]
fn base_of_the_shacks_callsign_follows_its_endings_and_sides() {
    let endings = [
        "7", "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
    ];
    // Short enough for the longest ending within the 12 characters of a shack's callsign.
    const BASE: &str = "HB9B";
    // The shack's callsign, the callsign in the text, whether the text holds the base.
    let mut rows: Vec<(String, &str, bool)> = endings
        .iter()
        .map(|ending| (format!("DL/{BASE}/{ending}"), BASE, true))
        .collect();
    rows.push((format!("G/{BASE}/QRP/P"), BASE, true));
    rows.push((format!("DL/{BASE}/X"), BASE, false));
    rows.push((format!("{BASE}/DL"), BASE, true));
    rows.push(("AB1C/XY2Z".into(), "XY2Z", true));
    rows.push(("AB1C/XY2Z".into(), "AB1C", false));
    for (callsign, in_text, holds) in rows {
        let mut setup = sending();
        setup.settings.callsign = callsign.clone();
        let got = reported_beside(setup, with_grid(in_text, STATION, "JN37"));
        assert_eq!(got.len(), if holds { 1 } else { 2 }, "{callsign}: {got:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// A callsign again.

/// When the station is heard again in the tests below, before the first send moment.
const AGAIN_MS: i64 = 105_000;

/// The station heard at a settled moment and again in the same band, its message at AGAIN_MS of
/// the decoder run made last before; how often it is reported at the send moment.
fn heard_twice(setup: Setup) -> usize {
    let mut r = Reports::new(setup);
    r.hear_beside(cq(STATION, Some("JO31")));
    r.b.at_decoder_run_before(AGAIN_MS);
    r.b.make_run();
    r.b.at(AGAIN_MS);
    r.b.decode(cq(STATION, Some("JO31")));
    r.b.end_run();
    r.b.at(SEND_MS);
    let report = r.one();
    report.callsigns().iter().filter(|c| **c == STATION).count()
}

// Factor: repeat=withinRepeat
// Proves: TC-039-060-N
#[test]
fn callsign_again_within_the_repeat_time_is_not_reported() {
    assert_eq!(heard_twice(sending()), 1);
}

// Factor: repeat=afterRepeat, sendMoment=later
// Proves: TC-039-060-P
#[test]
fn callsign_again_after_the_repeat_time_is_reported() {
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, Some("JO31")));
    r.moments(1, 3);
    r.b.at(SETTLED_MS + (REPEAT_SECONDS + 100) * 1000);
    r.b.hear(vec![cq(STATION, Some("JO31"))]);
    r.b.at(4 * SEND_MS);
    let reports = r.sent(4);
    assert_eq!(reports[0].callsigns(), [BESIDE, STATION]);
    assert_eq!(reports[3].callsigns(), [STATION]);
    assert!(!reports[3].templates);
}

// More than repeatSeconds must have passed since it was last kept; a message refused leaves that
// time as it is.
// Proves: TC-039-060-E
#[test]
fn callsign_is_kept_again_just_after_the_repeat_time_and_not_at_it() {
    let with_snr = |snr_db| DecodedMessage {
        snr_db,
        ..cq(STATION, Some("JO31"))
    };
    let mut r = Reports::new(sending());
    r.hear_beside(with_snr(0));
    let first_ms = r.b.since_start();
    r.b.at(100_000);
    r.b.hear(vec![with_snr(1)]);
    r.moments(1, 2);
    // One decoder run decodes the station at the repeat time and a second after it.
    r.b.at_decoder_run_before(first_ms + REPEAT_SECONDS * 1000);
    r.b.make_run();
    r.b.at(first_ms + REPEAT_SECONDS * 1000);
    r.b.decode(with_snr(2));
    r.b.at(first_ms + (REPEAT_SECONDS + 1) * 1000);
    r.b.decode(with_snr(3));
    r.b.end_run();
    r.b.at(3 * SEND_MS);
    let kept: Vec<i8> = r.sent(3)[2].senders.iter().map(|s| s.snr_db).collect();
    assert_eq!(kept, [3]);
}

// Proves: TC-039-060-E
#[test]
fn callsign_again_on_another_band_is_not_reported() {
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(50_000);
    r.b.band(Some("40m"));
    r.b.dial(Some(7_074_000.0));
    assert_eq!(r.one().callsigns(), [BESIDE, STATION]);
    r.b.at(80_000);
    r.b.hear(vec![cq(STATION, None), cq("ON4XX", None)]);
    r.b.at(SEND_MS);
    assert_eq!(r.sent(2)[1].callsigns(), ["ON4XX"]);
}

// Factor: repeat=aboveLimit
// Proves: TC-039-060-P
#[test]
fn callsign_again_above_the_limit_is_reported_each_time() {
    let mut setup = sending();
    setup.station.band = Some("6m".into());
    setup.dial = Some(50_313_000.0);
    assert_eq!(heard_twice(setup), 2);
}

// The limit is judged on the frequency of the SenderRecord.
// Proves: TC-039-060-E
#[test]
fn limit_is_passed_one_hz_above_it_and_not_at_it() {
    for (above, times) in [(0, 1), (1, 2)] {
        let mut setup = sending();
        setup.dial = Some((LIMIT_ABOVE_HZ + above - 1500) as f64);
        assert_eq!(heard_twice(setup), times, "{above} Hz above");
    }
}

/// One moment of ECLIPSE_MOMENTS, the one named below, in ms of UTC.
fn eclipse_ms() -> i64 {
    // 20454 days from 1970 to 2026, and 223 days of 2026 before the 12th of August.
    let days = 20_454 + 31 + 28 + 31 + 30 + 31 + 30 + 31 + 11;
    let ms = (days * 86_400 + 17 * 3600 + 47 * 60 + 5) * 1000;
    assert!(ECLIPSE_MOMENTS.contains(&"2026-08-12T17:47:05Z"));
    ms
}

/// The setup with which the second message of `heard_twice` comes at this moment.
fn second_at(moment_ms: i64) -> Setup {
    Setup {
        start_ms: moment_ms - AGAIN_MS,
        ..sending()
    }
}

// Factor: repeat=withinEclipse
// Proves: TC-039-060-P
#[test]
fn callsign_again_near_an_eclipse_is_reported_each_time() {
    assert_eq!(heard_twice(second_at(eclipse_ms())), 2);
}

// Proves: TC-039-060-E
#[test]
fn hours_around_an_eclipse_hold_both_ends_and_nothing_beyond() {
    let hours = ECLIPSE_HOURS * 3_600_000;
    for (offset, times) in [
        (-hours - 1000, 1),
        (-hours, 2),
        (hours, 2),
        (hours + 1000, 1),
    ] {
        let setup = second_at(eclipse_ms() + offset);
        assert_eq!(heard_twice(setup), times, "{offset} ms from it");
    }
}

// ---------------------------------------------------------------------------------------------
// The switch.

// Factor: reportSwitch=alwaysOff
// Proves: TC-039-060-N
#[test]
fn nothing_is_sent_while_the_setting_is_off() {
    let mut r = Reports::new(Setup::default());
    r.hear_beside(cq(STATION, None));
    r.b.at(2 * SEND_MS);
    r.b.band(Some("40m"));
    r.b.quiet();
    assert_eq!(r.b.names.asked(), []);
    assert_eq!(r.collector.datagrams().len(), 0);
}

// Factor: reportSwitch=turnedOn
// Proves: TC-039-060-P
#[test]
fn sending_starts_with_the_switch_on() {
    const ON_MS: i64 = 20_000;
    let mut r = Reports::new(Setup::default());
    r.b.at(SETTLED_MS);
    r.b.hear(vec![cq("ON4XX", None)]);
    r.b.at(ON_MS);
    r.b.reports_sent(true);
    r.b.at(30_000);
    r.b.hear(vec![cq(BESIDE, None), cq(STATION, None)]);
    r.b.at(ON_MS + SEND_MS);
    let report = r.one();
    assert_eq!(report.export_time, export(ON_MS + SEND_MS));
    assert!(report.templates);
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
}

// Factor: reportSwitch=turnedOff
// Nothing follows; the switch on again starts the sending anew, with templates.
// Proves: TC-039-060-P
#[test]
fn switch_off_sends_what_waits_at_once_and_ends_the_sending() {
    const OFF_MS: i64 = 60_000;
    const ON_MS: i64 = 700_000;
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(OFF_MS);
    r.b.reports_sent(false);
    let report = r.one();
    assert_eq!(report.export_time, export(OFF_MS));
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
    r.b.at(OFF_MS + 10_000);
    r.b.hear(vec![cq("ON4XX", None)]);
    r.b.at(ON_MS);
    r.b.reports_sent(true);
    r.b.at(ON_MS + SEND_MS);
    let reports = r.sent(2);
    assert_eq!(reports[1].export_time, export(ON_MS + SEND_MS));
    assert!(reports[1].templates);
    assert!(reports[1].senders.is_empty());
}

// Factor: reportSwitch=turnedOff, waiting=none
// Proves: TC-039-060-P
#[test]
fn switch_off_while_none_waits_sends_the_receiver_alone() {
    let mut r = Reports::new(sending());
    r.moments(1, 4);
    r.b.at(4 * SEND_MS + 10_000);
    r.b.reports_sent(false);
    let reports = r.sent(4);
    assert_eq!(reports[3].export_time, export(4 * SEND_MS + 10_000));
    assert!(reports[3].senders.is_empty());
    assert!(!reports[3].templates);
}

// Proves: TC-039-060-E
#[test]
fn switch_off_without_a_callsign_or_not_active_sends_nothing_and_drops_what_waits() {
    let without: [fn(&mut Bench); 2] = [|b| b.callsign(""), |b| b.deactivate()];
    let with: [fn(&mut Bench); 2] = [|b| b.callsign(SHACK), |b| b.activate()];
    for (take, give) in without.into_iter().zip(with) {
        let mut r = Reports::new(sending());
        r.hear_beside(cq(STATION, None));
        r.b.at(40_000);
        take(&mut r.b);
        r.b.at(50_000);
        r.b.reports_sent(false);
        r.b.quiet();
        assert_eq!(r.b.names.asked(), []);
        give(&mut r.b);
        r.b.at(60_000);
        r.b.reports_sent(true);
        r.b.at(60_000 + SEND_MS);
        let report = r.one();
        assert_eq!(report.export_time, export(60_000 + SEND_MS));
        assert!(report.senders.is_empty());
    }
}

// ---------------------------------------------------------------------------------------------
// The shack and the station.

// Factor: context=noCallsign
// Proves: TC-039-060-N
#[test]
fn without_a_callsign_nothing_is_kept_and_nothing_is_sent() {
    let mut setup = sending();
    setup.settings.callsign = String::new();
    let mut r = Reports::new(setup);
    r.hear_beside(cq(STATION, None));
    r.b.at(SEND_MS);
    r.b.band(Some("40m"));
    r.b.quiet();
    assert_eq!(r.b.names.asked(), []);
    // The first send moment there is comes at its time and is the first for the templates.
    r.b.at(SEND_MS + 10_000);
    r.b.callsign(SHACK);
    r.b.at(2 * SEND_MS);
    let report = r.one();
    assert_eq!(report.export_time, export(2 * SEND_MS));
    assert!(report.templates);
    assert!(report.senders.is_empty());
}

// Proves: TC-039-060-E
#[test]
fn callsign_gone_at_the_send_moment_keeps_what_waits_for_the_next() {
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(SEND_MS - 10_000);
    r.b.callsign("");
    r.b.at(SEND_MS + 10_000);
    r.b.callsign(SHACK);
    r.b.at(2 * SEND_MS);
    let report = r.one();
    assert_eq!(report.export_time, export(2 * SEND_MS));
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
}

// Factor: context=callsignChanged
// Such a change is no send moment; the grid locator and the radio are those of then too.
// Proves: TC-039-060-P
#[test]
fn receiver_is_the_shack_as_the_settings_give_it_at_the_send_moment() {
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(50_000);
    r.b.callsign("HB9XYZ");
    {
        let mut settings = r.b.settings.borrow_mut();
        settings.grid_locator = "JN47AA".into();
        settings.radio_model = None;
    }
    r.b.at(SEND_MS);
    let report = r.one();
    assert_eq!(report.receiver.callsign, "HB9XYZ");
    assert_eq!(report.receiver.grid, "JN47AA");
    assert_eq!(report.receiver.rig, NO_RIG_INFORMATION);
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
}

// Factor: context=noGrid
// Proves: TC-039-060-N
#[test]
fn without_a_grid_locator_every_text_with_the_base_callsign_is_not_reported() {
    let mut setup = sending();
    setup.settings.grid_locator = String::new();
    let mut r = Reports::new(setup);
    r.hear_beside(with_grid(SHACK, STATION, "JO31"));
    r.b.at(SEND_MS);
    let report = r.one();
    assert_eq!(report.callsigns(), [BESIDE]);
    assert_eq!(report.receiver.grid, "");
}

// Factor: context=noDial
// Proves: TC-039-060-N
#[test]
fn message_without_a_dial_frequency_is_not_reported() {
    let mut r = Reports::new(sending());
    r.b.at(SETTLED_MS);
    r.b.hear(vec![cq(BESIDE, None)]);
    r.b.at_decoder_run(28_000);
    r.b.make_run();
    r.b.dial(None);
    r.b.decode(cq(STATION, None));
    r.b.end_run();
    r.b.at(SEND_MS);
    assert_eq!(r.one().senders, [record(BESIDE, "", DIAL)]);
}

// Factor: context=stationNotActive
// The first send moment after it is active again takes what waits.
// Proves: TC-039-060-P
#[test]
fn station_not_active_at_a_send_moment_sends_when_it_is_active_again() {
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(SEND_MS - 10_000);
    r.b.deactivate();
    r.b.at(SEND_MS + 10_000);
    r.b.band(Some("40m"));
    r.b.quiet();
    assert_eq!(r.b.names.asked(), [], "nor at a change of the band");
    r.b.activate();
    r.b.at(2 * SEND_MS);
    let report = r.one();
    assert_eq!(report.export_time, export(2 * SEND_MS));
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
}

// Factor: context=ft4
// The period begins at a half second: the start is rounded down.
// Proves: TC-039-060-P
#[test]
fn station_in_ft4_reports_ft4() {
    let mut setup = sending();
    setup.station.operating_mode = OperatingMode::Ft4;
    let mut r = Reports::new(setup);
    r.hear_beside(cq(STATION, None));
    r.b.at(SEND_MS);
    let report = r.one();
    assert_eq!(report.callsigns(), [BESIDE, STATION]);
    for sender in report.senders {
        assert_eq!(sender.mode, "FT4");
        assert_eq!(sender.flow_start_seconds as i64, T0_S + 7);
    }
}

// ---------------------------------------------------------------------------------------------
// The dial frequency.

// Receive makes a decoder run only at its places in a period, so each test below sets its change of
// the dial frequency so long before the place of one. The times of a test are in ms after that
// change.

/// The place, in ms since the shack's start, of the last decoder run of the period 37.5 s (FT4) or
/// 30 s (FT8) after it.
fn run_place(mode: OperatingMode) -> i64 {
    let schedule = receive::schedule();
    let start = schedule.period_start(mode, T0 + 40_000) - T0;
    let (_, place) = *schedule.runs(mode).last().expect("a decoder run");
    start + place
}

/// A station that has heard BESIDE on DIAL, at the moment of the change, `run` ms before the place
/// of a decoder run of this OperatingMode; and that moment.
fn before_run_of(setup: Setup, mode: OperatingMode, run: i64) -> (Reports, i64) {
    let change = run_place(mode) - run;
    let mut r = Reports::new(setup);
    r.b.at(SETTLED_MS);
    r.b.hear(vec![cq(BESIDE, None)]);
    r.b.at(change);
    (r, change)
}

fn before_run(run: i64) -> (Reports, i64) {
    before_run_of(sending(), OperatingMode::Ft8, run)
}

/// A station in the first decoder run since the shack's start, in which it has heard BESIDE on
/// DIAL; with it the moment it is at. Receive gives this run firstStallMs, so that a message of it
/// comes also after the wait for a new dial frequency. The slice audio was lost and came back just
/// before the last decoder run of a period, so that there was none before.
fn in_the_first_run() -> (Reports, i64) {
    let place = run_place(OperatingMode::Ft8);
    let mut r = Reports::new(sending());
    r.b.at(5_000);
    r.b.receive_halts();
    r.b.at(place - 500);
    r.b.receive_starts();
    r.b.at(place);
    r.b.make_run();
    r.b.decode(cq(BESIDE, None));
    (r, place)
}

/// The message comes now; whether it is reported at the first send moment, with which dial
/// frequency.
#[track_caller]
fn reported_with(mut r: Reports) -> Option<f64> {
    r.b.decode(cq(STATION, None));
    r.b.end_run();
    r.b.at(SEND_MS);
    let report = r.one();
    assert_eq!(report.senders[0].callsign, BESIDE);
    assert_eq!(report.senders[0].frequency_hz, DIAL as u64 + 1500);
    assert!(report.senders.len() <= 2);
    let sender = report.senders.get(1)?;
    assert_eq!(sender.callsign, STATION);
    Some((sender.frequency_hz - 1500) as f64)
}

/// The dial frequency changes; the decoder run is made and its message comes so many ms after it.
fn change_run_message(run: i64, message: i64) -> Reports {
    let (mut r, change) = before_run(run);
    r.b.dial(Some(DIAL_2));
    r.b.at(change + run);
    r.b.make_run();
    r.b.at(change + message);
    r
}

/// A message this long after a change of the dial frequency in FT8 comes after the wait.
const AFTER_WAIT_MS: i64 = (DIAL_SETTLE_FT8_SECONDS + 1) * 1000;

// Factor: context=dialTaken
// Proves: TC-039-060-P
#[test]
fn message_on_a_new_dial_frequency_taken_over_is_reported_with_it() {
    let r = change_run_message(10_400, AFTER_WAIT_MS);
    assert_eq!(reported_with(r), Some(DIAL_2));
}

// Factor: context=dialJustChanged
// Proves: TC-039-060-N
#[test]
fn message_just_after_a_change_of_the_dial_frequency_is_not_reported() {
    assert_eq!(reported_with(change_run_message(10_400, 11_500)), None);
}

// Both moments are taken in whole seconds, rounded down.
// Proves: TC-039-060-E
#[test]
fn wait_after_a_change_of_the_dial_frequency_counts_whole_seconds() {
    let settle = DIAL_SETTLE_FT8_SECONDS * 1000;
    // A decoder run 10.4 s after the change: the change lies at a whole second. One 9.5 s after it:
    // the change lies at 900 ms of its second, and 12.1 s after it 13 seconds have begun.
    for (run, ms_of_second, message, reported) in [
        (10_400, 0, settle, None),
        (10_400, 0, settle + 900, None),
        (10_400, 0, settle + 1000, Some(DIAL_2)),
        (9_500, 900, settle + 99, None),
        (9_500, 900, settle + 100, Some(DIAL_2)),
    ] {
        let change = run_place(OperatingMode::Ft8) - run;
        assert_eq!(change % 1000, ms_of_second);
        let got = reported_with(change_run_message(run, message));
        assert_eq!(got, reported, "a run at {run} ms, the message at {message}");
    }
}

// Factor: context=dialChangedInRun
// Proves: TC-039-060-N
#[test]
fn message_of_a_run_made_before_the_change_is_not_reported() {
    let (mut r, run) = in_the_first_run();
    r.b.at(run + 1_000);
    r.b.dial(Some(DIAL_2));
    r.b.at(run + 1_000 + AFTER_WAIT_MS);
    assert_eq!(reported_with(r), None);
}

// Factor: context=dialChangedBeforeRun
// Proves: TC-039-060-N
#[test]
fn message_of_a_run_made_before_the_new_dial_frequency_is_taken_is_not_reported() {
    let r = change_run_message(5_400, AFTER_WAIT_MS);
    assert_eq!(reported_with(r), None);
}

// Proves: TC-039-060-E
#[test]
fn new_dial_frequency_is_taken_after_its_time_and_not_before() {
    let before = change_run_message(DIAL_TAKEN_FT8_MS - 100, AFTER_WAIT_MS);
    assert_eq!(reported_with(before), None);
    let after = change_run_message(DIAL_TAKEN_FT8_MS + 100, AFTER_WAIT_MS);
    assert_eq!(reported_with(after), Some(DIAL_2));
}

// An absence by itself is no change: no new wait starts.
// Proves: TC-039-060-E
#[test]
fn dial_frequency_absent_at_the_take_over_and_back_is_the_one_taken() {
    let (mut r, change) = before_run(12_000);
    r.b.dial(Some(DIAL_2));
    r.b.at(change + 5_000);
    r.b.dial(None);
    r.b.at(change + 12_000);
    r.b.dial(Some(DIAL_2));
    r.b.make_run();
    r.b.at(change + AFTER_WAIT_MS);
    assert_eq!(reported_with(r), Some(DIAL_2));
}

// Proves: TC-039-060-E
#[test]
fn dial_frequency_back_with_another_value_has_its_own_take_over_and_wait() {
    // The decoder run 8 s and 10 s after the change to the third value.
    for (run, reported) in [(20_000, None), (22_000, Some(DIAL_3))] {
        let (mut r, change) = before_run(run);
        r.b.dial(Some(DIAL_2));
        r.b.at(change + 5_000);
        r.b.dial(None);
        r.b.at(change + 12_000);
        r.b.dial(Some(DIAL_3));
        r.b.at(change + run);
        r.b.make_run();
        r.b.at(change + 12_000 + AFTER_WAIT_MS);
        assert_eq!(reported_with(r), reported, "a run at {run} ms");
    }
}

/// A station whose slice goes live without a dial frequency; it gets its first one `run` ms before
/// the place of a decoder run, at the moment given with it.
fn first_dial(setup: Setup, run: i64) -> (Reports, i64) {
    let change = run_place(setup.station.operating_mode) - run;
    let mut r = Reports::new(Setup {
        dial: None,
        ..setup
    });
    r.b.at(change);
    r.b.dial(Some(DIAL));
    (r, change)
}

fn sending_in_ft4() -> Setup {
    let mut setup = sending();
    setup.station.operating_mode = OperatingMode::Ft4;
    setup
}

/// The stations reported at the first send moment.
#[track_caller]
fn stations(mut r: Reports) -> Vec<String> {
    r.b.at(SEND_MS);
    let report = r.one();
    report.callsigns().iter().map(|c| c.to_string()).collect()
}

// Proves: TC-039-060-E
#[test]
fn first_dial_frequency_since_the_start_is_a_change_with_its_wait() {
    let (mut r, change) = first_dial(sending(), 10_400);
    r.b.at(change + 10_400);
    r.b.make_run();
    r.b.at(change + AFTER_WAIT_MS - 1000);
    r.b.decode(cq(BESIDE, None));
    r.b.at(change + AFTER_WAIT_MS);
    r.b.decode(cq(STATION, None));
    r.b.end_run();
    assert_eq!(stations(r), [STATION]);
}

// The period's dial frequency is still absent when the first decoder run since the first dial
// frequency is made, before the take-over moment: it takes the last one the station had. In FT4,
// which has one decoder run in a period.
// Proves: TC-039-060-E
#[test]
fn first_decoder_run_takes_the_first_dial_frequency_also_while_it_is_absent() {
    let (mut r, change) = first_dial(sending_in_ft4(), 4_000);
    const { assert!(DIAL_TAKEN_FT4_MS > 4_000) };
    r.b.at(change + 3_000);
    r.b.dial(None);
    r.b.at(change + 4_000);
    r.b.make_run();
    r.b.at(change + 4_200);
    r.b.dial(Some(DIAL));
    r.b.at(change + (DIAL_SETTLE_FT4_SECONDS + 1) * 1000);
    r.b.decode(cq(STATION, None));
    r.b.end_run();
    assert_eq!(stations(r), [STATION]);
}

// The take-over moment of the first change takes the last dial frequency, the second one.
// Proves: TC-039-060-E
#[test]
fn second_change_before_the_take_over_of_the_first_is_taken_with_it() {
    // The decoder run lies before the take-over moment of the second change.
    const RUN: i64 = 16_000;
    const { assert!(RUN > DIAL_TAKEN_FT8_MS && RUN < 8_000 + DIAL_TAKEN_FT8_MS) };
    let (mut r, change) = before_run(RUN);
    r.b.dial(Some(DIAL_2));
    r.b.at(change + 8_000);
    r.b.dial(Some(DIAL_3));
    r.b.at(change + RUN);
    r.b.make_run();
    r.b.at(change + 8_000 + AFTER_WAIT_MS);
    assert_eq!(reported_with(r), Some(DIAL_3));
}

// The OperatingMode at the change decides the take-over.
// Proves: TC-039-060-E
#[test]
fn take_over_follows_the_operating_mode_at_the_change() {
    // Both decoder runs come after the take-over moment of FT4; the messages come after its wait.
    for (run, message, reported) in [(5_000, 9_000, None), (9_100, 10_000, Some(DIAL_2))] {
        assert!(run > DIAL_TAKEN_FT4_MS && message > (DIAL_SETTLE_FT4_SECONDS + 1) * 1000);
        let (mut r, change) = before_run_of(sending(), OperatingMode::Ft4, run);
        r.b.dial(Some(DIAL_2));
        r.b.at(change + 1_000);
        r.b.operating_mode(OperatingMode::Ft4);
        r.b.at(change + run);
        r.b.make_run();
        r.b.at(change + message);
        assert_eq!(reported_with(r), reported, "a run at {run} ms");
    }
}

// The OperatingMode when the message comes decides the wait.
// Proves: TC-039-060-E
#[test]
fn wait_follows_the_operating_mode_when_the_message_comes() {
    for (mode, reported) in [
        (OperatingMode::Ft4, Some(DIAL_2)),
        (OperatingMode::Ft8, None),
    ] {
        let (mut r, change) = before_run_of(sending(), mode, 9_500);
        r.b.dial(Some(DIAL_2));
        r.b.at(change + 9_200);
        r.b.operating_mode(mode);
        r.b.at(change + 9_500);
        r.b.make_run();
        r.b.at(change + 10_500);
        assert_eq!(reported_with(r), reported, "{mode:?}");
    }
}

// Proves: TC-039-060-E
#[test]
fn limits_of_ft4_hold_for_a_station_in_ft4() {
    let settle = DIAL_SETTLE_FT4_SECONDS * 1000;
    for (run, message, reported) in [
        // The change lies at a whole second with this decoder run, at 100 ms of one with the last.
        (DIAL_TAKEN_FT4_MS + 48, settle + 1000, Some(DIAL_2)),
        (DIAL_TAKEN_FT4_MS + 48, settle + 900, None),
        (DIAL_TAKEN_FT4_MS - 52, settle + 1000, None),
    ] {
        let (mut r, change) = before_run_of(sending_in_ft4(), OperatingMode::Ft4, run);
        assert!(change % 1000 <= 100, "{change}");
        r.b.dial(Some(DIAL_2));
        r.b.at(change + run);
        r.b.make_run();
        r.b.at(change + message);
        assert_eq!(reported_with(r), reported, "{run} ms, {message} ms");
    }
}

// Proves: TC-039-060-E
#[test]
fn run_that_had_a_message_on_another_dial_frequency_reports_none_after_it() {
    for (message_between, reported) in [(false, Some(DIAL)), (true, None)] {
        let (mut r, run) = in_the_first_run();
        r.b.at(run + 1_000);
        r.b.dial(Some(DIAL_2));
        r.b.at(run + 2_000);
        if message_between {
            r.b.decode(cq("ON4XX", None));
        }
        r.b.at(run + 3_000);
        r.b.dial(Some(DIAL));
        r.b.at(run + 3_000 + AFTER_WAIT_MS);
        let got = reported_with(r);
        assert_eq!(got, reported, "a message between: {message_between}");
    }
}

// Proves: TC-039-060-E
#[test]
fn frequency_is_rounded_to_whole_hz_a_half_up() {
    let mut r = Reports::new(sending());
    r.b.at(SETTLED_MS);
    let at = |callsign: &str, frequency_hz: f64| DecodedMessage {
        frequency_hz,
        ..cq(callsign, None)
    };
    r.b.hear(vec![
        at("A1A", 1500.25),
        at("B1B", 1500.5),
        at("C1C", 1501.5),
        at("D1D", 1500.75),
    ]);
    r.b.at(SEND_MS);
    let got: Vec<u64> = r.one().senders.iter().map(|s| s.frequency_hz).collect();
    let dial = DIAL as u64;
    assert_eq!(got, [dial + 1500, dial + 1501, dial + 1502, dial + 1501]);
}

// ---------------------------------------------------------------------------------------------
// The send moments.

// Factor: sendMoment=later
// Proves: TC-039-060-P
#[test]
fn later_send_moment_sends_what_waits_without_templates() {
    let mut r = Reports::new(sending());
    r.moments(1, 3);
    r.b.at(400_000);
    r.b.hear(vec![cq(BESIDE, None), cq(STATION, None)]);
    r.b.at(4 * SEND_MS);
    let reports = r.sent(4);
    assert!(reports[..3].iter().all(|report| report.templates));
    assert!(!reports[3].templates);
    assert_eq!(reports[3].export_time, export(4 * SEND_MS));
    assert_eq!(reports[3].callsigns(), [BESIDE, STATION]);
}

// Factor: sendMoment=afterHour
// Proves: TC-039-060-P
#[test]
fn first_send_moments_after_the_template_time_carry_templates_again() {
    let first = TEMPLATE_SECONDS / SEND_SECONDS + 1;
    let mut r = Reports::new(sending());
    r.moments(1, first - 1);
    r.b.hear(vec![cq(BESIDE, None), cq(STATION, None)]);
    r.moments(first, first + 3);
    let reports = r.sent(6);
    let times: Vec<u32> = reports[3..].iter().map(|r| r.export_time).collect();
    assert_eq!(times, [0, 1, 2].map(|n| export((first + n) * SEND_MS)));
    assert!(reports.iter().all(|report| report.templates));
    assert_eq!(reports[3].callsigns(), [BESIDE, STATION]);
}

/// Every ReceptionReport of a band picture that hears nobody, from the shack's start to the send
/// moment of sendSeconds of this number.
fn reports_while_none_waits(r: &mut Reports, to: i64) -> Vec<(u32, bool)> {
    r.moments(r.b.since_start() / SEND_MS + 1, to);
    r.b.quiet();
    let n = r.collector.datagrams().len();
    let reports = r.sent(n);
    assert!(reports.iter().all(|report| report.senders.is_empty()));
    let of = |report: &Report| (report.export_time, report.templates);
    reports.iter().map(of).collect()
}

/// The send moments of sendSeconds up to this number that carry the templates.
fn with_templates(to: i64) -> Vec<(u32, bool)> {
    let numbers = (1..=to).filter(|n| templates_at(*n));
    numbers.map(|n| (export(n * SEND_MS), true)).collect()
}

// Factor: sendMoment=flushMoment, waiting=none
// Beside the send moments with templates, none but the one of flushSendMoments sends.
// Proves: TC-039-060-P
#[test]
fn flush_moment_sends_the_receiver_alone() {
    let flush = FLUSH_SEND_MOMENTS as i64;
    let mut r = Reports::new(sending());
    let got = reports_while_none_waits(&mut r, flush + 1);
    let mut expected = with_templates(flush + 1);
    expected.push((export(flush * SEND_MS), false));
    assert_eq!(got, expected);
}

// The change of the band is a send moment with a number of its own.
// Proves: TC-039-060-E
#[test]
fn flush_moment_counts_the_change_of_the_band() {
    let flush = FLUSH_SEND_MOMENTS as i64;
    let changed = 4 * SEND_MS + 10_000;
    let mut r = Reports::new(sending());
    r.moments(1, 4);
    r.b.at(changed);
    r.b.band(Some("40m"));
    r.sent(4);
    r.moments(5, flush - 2);
    let before = r.b.names.asked().len();
    r.b.at((flush - 1) * SEND_MS);
    r.b.until("the flush", |b| b.names.asked().len() > before);
    r.b.at(flush * SEND_MS);
    r.b.quiet();
    let n = r.collector.datagrams().len();
    let last = r.sent(n).pop().expect("a report");
    assert_eq!(last.export_time, export((flush - 1) * SEND_MS));
    assert!(!last.templates);
}

// The PC sleeps over the send moments 5 to 32 of sendSeconds, the first ones after templateSeconds
// among them, and wakes between 32 and 33. One comes, the last, as the fifth send moment since the
// shack's start: it sends what waits, and the first templates after templateSeconds. The others
// count neither for the templates nor for the flush.
// Proves: TC-039-060-E
#[test]
fn of_the_send_moments_that_pass_while_the_pc_sleeps_only_the_last_comes() {
    const LAST_PASSED: i64 = 32;
    const SKIPPED: i64 = LAST_PASSED - 5;
    let woken = LAST_PASSED * SEND_MS + SEND_MS / 2;
    let flush = FLUSH_SEND_MOMENTS as i64 + SKIPPED;
    let templates = |n: i64| templates_at(n) || n == LAST_PASSED + 1 || n == LAST_PASSED + 2;
    let mut r = Reports::new(sending());
    r.moments(1, 4);
    r.b.hear(vec![cq(BESIDE, None), cq(STATION, None)]);
    assert!(r.b.since_start() < 5 * SEND_MS && woken > TEMPLATE_SECONDS * 1000);
    r.b.sleep(woken - r.b.since_start());
    let reports = r.sent(4);
    assert_eq!(reports[3].export_time, export(woken));
    assert_eq!(reports[3].callsigns(), [BESIDE, STATION]);
    assert!(reports[3].templates);

    r.moments_sending(LAST_PASSED + 1, flush + 1, |n| templates(n) || n == flush);
    let numbers = (1..=3).chain((LAST_PASSED + 1..=flush + 1).filter(|n| templates(*n)));
    let mut expected: Vec<(u32, bool)> = numbers.map(|n| (export(n * SEND_MS), true)).collect();
    expected.insert(3, (export(woken), true));
    expected.push((export(flush * SEND_MS), false));
    let got: Vec<(u32, bool)> = r
        .sent(expected.len())
        .iter()
        .map(|report| (report.export_time, report.templates))
        .collect();
    assert_eq!(got, expected);
}

// The PC sleeps over the end of templateSeconds, and the one send moment it sleeps over lies before
// that end: it comes at the waking without the templates, so it sends only what waits. The next
// three carry them.
// Proves: TC-039-060-E
#[test]
fn send_moment_slept_over_before_the_template_time_carries_no_templates_after_it() {
    const ASLEEP_MS: i64 = 3_400_000;
    const WOKEN_MS: i64 = 3_605_000;
    const PASSED: i64 = WOKEN_MS / SEND_MS;
    const {
        assert!((PASSED - 1) * SEND_MS < ASLEEP_MS && ASLEEP_MS < PASSED * SEND_MS);
        assert!(PASSED * SEND_MS < TEMPLATE_SECONDS * 1000 && TEMPLATE_SECONDS * 1000 < WOKEN_MS);
        assert!(PASSED % FLUSH_SEND_MOMENTS as i64 != 0);
    }
    for waits in [true, false] {
        let mut r = Reports::new(sending());
        r.moments(1, PASSED - 1);
        if waits {
            r.b.hear(vec![cq(STATION, None)]);
        }
        r.b.at(ASLEEP_MS);
        r.b.sleep(WOKEN_MS - ASLEEP_MS);
        // When each is sent, whether with templates, and how many stations it reports.
        let mut expected: Vec<(u32, bool, usize)> =
            (1..=3).map(|n| (export(n * SEND_MS), true, 0)).collect();
        if waits {
            expected.push((export(WOKEN_MS), false, 1));
        }
        r.sent(expected.len());
        r.moments(PASSED + 1, PASSED + 4);
        expected.extend((1..=3).map(|n| (export((PASSED + n) * SEND_MS), true, 0)));
        let got: Vec<(u32, bool, usize)> = r
            .sent(expected.len())
            .iter()
            .map(|report| (report.export_time, report.templates, report.senders.len()))
            .collect();
        assert_eq!(got, expected, "a SenderRecord waits: {waits}");
    }
}

// Factor: sendMoment=bandChanged
// The send moments of sendSeconds stay at their times.
// Proves: TC-039-060-P
#[test]
fn change_of_the_band_sends_what_waits_at_once() {
    const CHANGED_MS: i64 = 50_000;
    let mut r = Reports::new(sending());
    r.hear_beside(cq(STATION, None));
    r.b.at(CHANGED_MS);
    r.b.band(Some("40m"));
    let report = r.one();
    assert_eq!(report.export_time, export(CHANGED_MS));
    assert!(report.templates);
    assert_eq!(
        report.senders,
        [record(BESIDE, "", DIAL), record(STATION, "", DIAL)]
    );
    r.b.at(SEND_MS);
    let reports = r.sent(2);
    assert_eq!(reports[1].export_time, export(SEND_MS));
    assert!(reports[1].senders.is_empty());
}

// Factor: sendMoment=bandChanged, waiting=none
// Proves: TC-039-060-P
#[test]
fn change_of_the_band_while_none_waits_sends_the_receiver_alone() {
    let mut r = Reports::new(sending());
    r.moments(1, 4);
    r.b.at(4 * SEND_MS + 10_000);
    r.b.band(None);
    let reports = r.sent(4);
    assert_eq!(reports[3].export_time, export(4 * SEND_MS + 10_000));
    assert!(!reports[3].templates);
    assert!(reports[3].senders.is_empty());
}

// Factor: waiting=none
// The decoded message comes after the send moment.
// Proves: TC-039-060-P
#[test]
fn first_send_moment_while_none_waits_sends_the_receiver_alone() {
    let mut r = Reports::new(sending());
    r.b.at(SEND_MS);
    let report = r.one();
    assert!(report.templates);
    assert!(report.senders.is_empty());
    assert_eq!(report.receiver.callsign, SHACK);
    r.b.hear(vec![cq(STATION, None)]);
    r.b.at(2 * SEND_MS);
    assert_eq!(r.sent(2)[1].callsigns(), [STATION]);
}

// Factor: sendMoment=later, waiting=none
// Proves: TC-039-060-N
#[test]
fn later_send_moment_while_none_waits_sends_nothing() {
    let mut r = Reports::new(sending());
    r.moments(1, 4);
    r.b.hear(vec![cq(STATION, None)]);
    r.b.at(5 * SEND_MS);
    let reports = r.sent(4);
    let times: Vec<u32> = reports.iter().map(|r| r.export_time).collect();
    assert_eq!(times, [1, 2, 3, 5].map(|n| export(n * SEND_MS)));
    assert_eq!(reports[3].callsigns(), [STATION]);
}

// ---------------------------------------------------------------------------------------------
// More than one report.

/// The n-th of 6760 callsigns of three characters.
fn short_callsign(n: usize) -> String {
    let letter = |i: usize| char::from(b'A' + (i % 26) as u8);
    format!("{}{}{}", letter(n / 260), n / 26 % 10, letter(n))
}

/// The ReceptionReports of the first send moment after `count` stations were heard.
fn reports_of(count: usize) -> Vec<Report> {
    let mut r = Reports::new(sending());
    r.b.at(SETTLED_MS);
    r.b.hear((0..count).map(|n| cq(&short_callsign(n), None)).collect());
    r.b.at(SEND_MS);
    let kept = count.min(WAITING_MAX);
    let collector = &r.collector;
    r.b.until("every record", |_| {
        let datagrams = collector.datagrams();
        let reports = datagrams.iter().map(|d| ipfix::read(d).expect("a report"));
        reports.map(|r| r.senders.len()).sum::<usize>() >= kept
    });
    r.sent(r.collector.datagrams().len())
}

#[track_caller]
fn assert_split(reports: &[Report], first: usize, count: usize) {
    let got: Vec<&str> = reports.iter().flat_map(Report::callsigns).collect();
    let expected: Vec<String> = (first..count).map(short_callsign).collect();
    assert_eq!(got, expected, "in the order kept");
    ipfix::assert_each_filled(reports);
    let mut before = 0;
    for (n, report) in reports.iter().enumerate() {
        assert_eq!(report.templates, n == 0, "templates in the first only");
        assert_eq!(report.sequence_number, before);
        assert_eq!(report.export_time, export(SEND_MS));
        assert_eq!(report.receiver, reports[0].receiver);
        before += report.senders.len() as u32;
    }
}

// Factor: waiting=overOneReport
// Proves: TC-039-060-P
#[test]
fn records_over_one_report_fill_each_before_the_next() {
    let reports = reports_of(100);
    assert!(reports.len() > 1);
    assert_split(&reports, 0, 100);
}

// Factor: waiting=full
// Proves: TC-039-060-P
#[test]
fn one_record_more_than_the_most_drops_the_oldest() {
    assert_split(&reports_of(WAITING_MAX + 1), 1, WAITING_MAX + 1);
}

// Proves: TC-039-060-E
#[test]
fn the_most_records_that_wait_all_go() {
    assert_split(&reports_of(WAITING_MAX), 0, WAITING_MAX);
}

// ---------------------------------------------------------------------------------------------
// The form.

// As WSJT-X limits them: the software to 80 bytes, the rig to 128, each at a whole character.
// Proves: TC-039-060-E
#[test]
fn long_texts_are_cut_at_their_limit_and_a_whole_character() {
    let mut setup = sending();
    setup.program_version = "9".repeat(200);
    setup.settings.radio_model = Some(format!("a{}", "ø".repeat(100)));
    let mut r = Reports::new(setup);
    r.b.at(SEND_MS);
    let receiver = r.one().receiver;
    assert_eq!(receiver.software.len(), 80);
    assert!(receiver
        .software
        .starts_with(&format!("{DECODING_SOFTWARE_NAME} 9")));
    assert_eq!(receiver.rig, format!("a{}", "ø".repeat(63)));
}

// Proves: TC-039-060-E
#[test]
fn export_time_is_the_shack_time_rounded_down() {
    let mut r = Reports::new(Setup {
        start_ms: T0 + 900,
        ..sending()
    });
    r.b.at(SEND_MS);
    assert_eq!(r.one().export_time as i64, T0_S + SEND_SECONDS);
}

// Proves: TC-039-060-E
#[test]
fn sequence_number_counts_the_records_of_this_band_picture_and_the_domain_stays() {
    let hear_thrice = |r: &mut Reports| {
        for n in 0..3 {
            r.b.at(n * SEND_MS + SETTLED_MS);
            let callsigns = [0, 1].map(|i| short_callsign(n as usize * 2 + i));
            r.b.hear(callsigns.iter().map(|c| cq(c, None)).collect());
            r.b.at((n + 1) * SEND_MS);
            r.sent(n as usize + 1);
        }
    };
    let mut first = Reports::new(sending());
    let mut second = Reports::new(sending());
    for r in [&mut first, &mut second] {
        hear_thrice(r);
        let reports = r.sent(3);
        let numbers: Vec<u32> = reports.iter().map(|r| r.sequence_number).collect();
        assert_eq!(numbers, [0, 2, 4]);
        assert!(reports
            .iter()
            .all(|r| r.observation_domain == OBSERVATION_DOMAIN));
        assert_eq!(r.b.draws.get(), 1, "drawn once");
    }
}

// ---------------------------------------------------------------------------------------------
// A reception report lost.

/// The collector is answered so at the first send moment, then reached: the first report is lost
/// with its record; the sequence number of the next one.
fn sequence_after_loss(answer: Resolved) -> u32 {
    let mut r = Reports::new(sending());
    r.b.names.set(COLLECTOR_HOST, answer);
    r.b.at(SETTLED_MS);
    r.b.hear(vec![cq(BESIDE, None)]);
    assert!(!r.b.bp.reception_report_lost());
    r.b.at(SEND_MS);
    r.b.until("the loss", |b| b.bp.reception_report_lost());
    let address = r.collector.address;
    r.b.names.set(COLLECTOR_HOST, Resolved::To(vec![address]));
    r.b.at(SEND_MS + SETTLED_MS);
    r.b.hear(vec![cq(STATION, None)]);
    r.b.at(2 * SEND_MS - 100);
    r.b.quiet();
    assert!(r.b.bp.reception_report_lost(), "until one is sent again");
    r.b.at(2 * SEND_MS);
    r.b.until("one sent again", |b| !b.bp.reception_report_lost());
    let report = r.one();
    assert_eq!(report.export_time, export(2 * SEND_MS), "at its time");
    assert_eq!(report.callsigns(), [STATION], "the lost one is gone");
    report.sequence_number
}

// The first address is one the PC refuses. The sending ends and starts again in between.
// Proves: TC-039-060-E
#[test]
fn report_goes_to_the_first_address_the_pc_takes_and_always_from_one_port() {
    let mut r = Reports::new(sending());
    let after_it = Collector::start();
    let addresses = vec![refused(), r.collector.address, after_it.address];
    r.b.names.set(COLLECTOR_HOST, Resolved::To(addresses));
    r.hear_beside(cq(STATION, None));
    r.moments(1, 2);
    r.b.reports_sent(false);
    r.sent(3);
    r.b.reports_sent(true);
    r.b.at(3 * SEND_MS);
    let reports = r.sent(4);
    assert!(!r.b.bp.reception_report_lost());
    assert_eq!(reports[0].callsigns(), [BESIDE, STATION]);
    let numbers: Vec<u32> = reports.iter().map(|r| r.sequence_number).collect();
    assert_eq!(numbers, [0, 2, 2, 2], "each report counts once");
    let origins = r.collector.origins();
    assert!(origins.iter().all(|o| *o == origins[0]), "{origins:?}");
    assert_eq!(after_it.datagrams().len(), 0, "an address after it");
}

/// An address the PC refuses to send a datagram to: the broadcast address, which Windows and Linux
/// both refuse to a socket without SO_BROADCAST; the datagram does not leave the PC.
fn refused() -> SocketAddr {
    let address: SocketAddr = "255.255.255.255:9".parse().expect("an address");
    let socket = UdpSocket::bind("0.0.0.0:0").expect("a free port");
    assert!(
        socket.send_to(&[0], address).is_err(),
        "the PC takes a datagram to {address}: no refusal to test with"
    );
    address
}

// Proves: TC-039-060-N
#[test]
fn report_is_lost_and_not_counted_when_the_collectors_name_does_not_resolve() {
    assert_eq!(sequence_after_loss(Resolved::Failure), 0);
    assert_eq!(sequence_after_loss(Resolved::Nothing), 0);
}

// Proves: TC-039-060-N
#[test]
fn report_is_lost_and_counted_when_the_pc_does_not_take_the_datagram() {
    assert_eq!(sequence_after_loss(Resolved::To(vec![refused()])), 1);
}

// Proves: TC-039-060-E
#[test]
fn end_of_the_sending_ends_the_loss_shown() {
    let mut r = Reports::new(sending());
    r.b.names.set(COLLECTOR_HOST, Resolved::Failure);
    r.b.at(SEND_MS);
    r.b.until("the loss", |b| b.bp.reception_report_lost());
    r.b.reports_sent(false);
    r.b.quiet();
    assert!(!r.b.bp.reception_report_lost());
}

// ---------------------------------------------------------------------------------------------
// The clocks.

const HOUR_MS: i64 = 3_600_000;

// sendSeconds and templateSeconds run on the monotonic time; the export time is the shack time.
// Proves: TC-039-060-E
#[test]
fn leap_of_the_shack_time_moves_no_send_moment_and_no_templates() {
    let to = TEMPLATE_SECONDS / SEND_SECONDS + 4;
    for leap_ms in [HOUR_MS, -HOUR_MS] {
        let mut r = Reports::new(sending());
        r.b.at(50_000);
        r.b.leap_shack_time(leap_ms);
        let got = reports_while_none_waits(&mut r, to);
        let shifted =
            |(time, templates): (u32, bool)| ((i64::from(time) + leap_ms / 1000) as u32, templates);
        let expected: Vec<(u32, bool)> = with_templates(to).into_iter().map(shifted).collect();
        assert_eq!(got, expected, "{leap_ms} ms");
    }
}

// Proves: TC-039-060-E
#[test]
fn leap_of_the_shack_time_does_not_move_the_take_over_of_the_dial_frequency() {
    for (run, reported) in [
        (DIAL_TAKEN_FT8_MS - 100, None),
        (DIAL_TAKEN_FT8_MS + 100, Some(DIAL_2)),
    ] {
        let (mut r, change) = before_run(run);
        r.b.dial(Some(DIAL_2));
        r.b.at(change + 1_000);
        // An hour is a whole number of periods: the decoder runs keep their places.
        r.b.leap_shack_time(HOUR_MS);
        r.b.at(change + run);
        r.b.make_run();
        r.b.at(change + AFTER_WAIT_MS);
        assert_eq!(reported_with(r), reported, "a run at {run} ms");
    }
}

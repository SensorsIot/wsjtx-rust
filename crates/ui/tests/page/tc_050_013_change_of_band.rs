//! TC-050-013 'After a change of band the message lists show the new band alone' (CL-057-04), for Rx
//! Frequency, on a real StationUI and the page. That of Band Activity is TC-010-044.

use crate::links::{opened_now, ForThePage};
use crate::prelude::*;
use wsjt_rust_qso::Message;
use wsjt_rust_settings::OperatingMode;
use wsjt_rust_shacktime::CurrentTimeMs;
use wsjt_rust_ui::StationUI;

const PERIOD_MS: i64 = 15_000;

/// When the period of this number after T0 begins.
fn start_of(period: u32) -> i64 {
    T0 + PERIOD_MS * i64::from(period)
}

/// The OwnStation, and the page that is open all the time.
struct Course {
    own_station: StationUI,
    given: ForThePage,
    page: Page,
}

impl Course {
    /// The OwnStation begins on this band, so many ms after T0.
    fn begin(band: &str, after_ms: i64) -> Self {
        let values = base_with(StationValue::Band(Some(band.into())));
        let given = ForThePage::default();
        let mut own_station = given.own_station(values.clone());
        own_station.rx_frequency_band(Some(band), CurrentTimeMs(T0 + after_ms));
        Course {
            own_station,
            given,
            page: Page::open(Opening::new(shack_base(), values)),
        }
    }

    /// The band of the OwnStation changes within the period of this number; `with_it` comes in the
    /// same moment, before the value of the band, as in the program.
    fn band(&mut self, band: Option<&str>, period: u32, with_it: impl FnOnce(&mut Self)) {
        let now = CurrentTimeMs(start_of(period) + PERIOD_MS / 3);
        self.own_station.rx_frequency_band(band, now);
        with_it(self);
        self.own_station
            .value(StationValue::Band(band.map(Into::into)));
    }

    /// The message of the period of this number is decoded: receive gives it for Rx Frequency, then
    /// ranking its facts.
    fn hears(&mut self, period: u32, content: &str) {
        let start = start_of(period);
        let message = wsjt_rust_bandpicture::DecodedMessage {
            content: content.into(),
            frequency_hz: 1200.0,
            period_start_ms: start,
            snr_db: -7,
            dt_s: 0.2,
            a_priori: None,
            low_confidence: false,
            family: None,
            fields: None,
            message_number: period,
            for_rx_frequency: true,
        };
        self.own_station
            .item(StationItem::DecodedMessage(Box::new(message)));
        let mut facts = ranked(period, content, start);
        facts.decoded_message.for_rx_frequency = true;
        self.own_station
            .item(StationItem::RankedMessage(Box::new(facts)));
    }

    /// The OwnStation sends this in the period of this number.
    fn sends(&mut self, period: u32, content: &str) {
        self.own_station.item(StationItem::SentMessage(Message {
            content: content.into(),
            frequency_hz: 1500.0,
            period_start_ms: start_of(period),
            snr_db: None,
        }));
    }

    /// The open page shows these messages in Rx Frequency, oldest first, and no other.
    #[track_caller]
    fn assert_shown(&mut self, messages: &[&str], why: &str) {
        self.given.hand_on(&mut self.page);
        assert_eq!(rx_frequency(&mut self.page), messages, "{why}");
    }

    /// So does a page opened now.
    #[track_caller]
    fn assert_shown_by_a_new_page(&self, messages: &[&str], why: &str) {
        let mut new = opened_now(shack_base(), &self.own_station);
        assert_eq!(rx_frequency(&mut new), messages, "a page opened now: {why}");
    }
}

/// The messages in Rx Frequency from the top down.
fn rx_frequency(page: &mut Page) -> Vec<String> {
    page.texts(&a(&format!(
        "{} [data-row] [data-column=\"message\"]",
        part("rx_frequency")
    )))
}

// A row of the former band looks like an OtherStation heard on this one, and the operator calls
// into nothing; a row lost without a change of band takes away the exchange he is reading.
// Proves: TC-050-013
#[test]
fn rx_frequency_shows_the_messages_of_the_new_band_alone_and_keeps_them_while_the_band_stays() {
    let stays = "without another band the operator keeps the exchange he is reading";
    let empty = "nothing of the former band looks like an OtherStation heard on the new one";
    let new_band = "what is sent and received on the new band stands there, and nothing else";

    // The first band after the start comes within period 0 and is no change.
    let mut course = Course::begin("40m", PERIOD_MS / 3);
    course.hears(0, "CQ K1ABC FN42");
    course.sends(1, "K1ABC HB9BLA JN47");
    course.hears(2, "HB9BLA K1ABC -07");
    let mut on_40m = vec!["CQ K1ABC FN42", "K1ABC HB9BLA JN47", "HB9BLA K1ABC -07"];
    course.assert_shown(&on_40m, "the messages on 40 m, from the first band on");

    course.band(None, 3, |_| {});
    course.assert_shown(&on_40m, stays);
    course.band(Some("40m"), 4, |_| {});
    course.assert_shown(&on_40m, stays);
    course.hears(3, "HB9BLA K1ABC RR73");
    on_40m.push("HB9BLA K1ABC RR73");
    course.assert_shown(
        &on_40m,
        "a message decoded across the absence of the band is one of this band",
    );
    course
        .own_station
        .value(StationValue::OperatingMode(OperatingMode::Ft4));
    course.assert_shown(&on_40m, stays);

    // Erase takes away the rows so far, on the page alone, and none that comes later.
    course.page.click(&a(&control("erase")));
    course.assert_shown(&[], "Erase empties Rx Frequency");
    course.hears(5, "CQ DL1XYZ JO62");
    course.assert_shown(&["CQ DL1XYZ JO62"], "a message after Erase");

    course.band(Some("20m"), 6, |_| {});
    course.assert_shown(&[], empty);
    course.assert_shown_by_a_new_page(&[], empty);
    course.hears(6, "CQ G4XYZ IO91");
    course.assert_shown(
        &[],
        "a message of the period that began on 40 m looks like an OtherStation heard on 20 m",
    );
    course.sends(6, "CQ HB9BLA JN47");
    course.hears(7, "HB9BLA JA1AAA PM95");
    let on_20m = ["CQ HB9BLA JN47", "HB9BLA JA1AAA PM95"];
    course.assert_shown(&on_20m, new_band);
    course.assert_shown_by_a_new_page(&on_20m, new_band);

    course.band(None, 8, |_| {});
    course.assert_shown(&on_20m, stays);
    course.band(Some("40m"), 9, |course| course.sends(9, "CQ HB9BLA JN47"));
    course.assert_shown(
        &["CQ HB9BLA JN47"],
        "after a time without a band too the new one stands alone, with what is sent at once",
    );
    course.hears(8, "CQ F5AAA JN18");
    course.hears(10, "HB9BLA W9XYZ EN50");
    let on_40m = ["CQ HB9BLA JN47", "HB9BLA W9XYZ EN50"];
    course.assert_shown(&on_40m, new_band);
    course.assert_shown_by_a_new_page(&on_40m, new_band);
}

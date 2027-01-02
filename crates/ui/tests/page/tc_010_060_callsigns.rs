//! TC-010-060 'The callsigns stand on their signals in the waterfall and go with the switch'
//! (CL-006-08, CL-050-01), on the page.

use crate::prelude::*;
use wsjt_rust_ranking::RankedMessage;
use wsjt_rust_receive::DetailedSpectrumRow;
use wsjt_rust_settings::{DisplaySettingChange, OperatingMode, SettingChange};
use wsjt_rust_ui::StationAct;

/// A detailed row for each 200 ms of the SliceAudio of 12000 samples a second.
const ROW_MS: i64 = 200;
const SAMPLES_PER_MS: i64 = 12;

/// The height of a period at Speed 1 in every mode, and what a place may be off by, in CSS pixels at
/// full size: the rows end up to half a row beside a period, and the page rounds to whole pixels.
const PERIOD_HEIGHT_PX: f64 = 60.0;
const NEAR_PX: f64 = 2.0;
/// How far the callsigns of a pair may stand aside of their signals: less than the height of a line.
const PAIR_ASIDE_PX: f64 = 12.0;

/// High enough for three FT8 periods with their callsigns.
const HEIGHT_PX: i64 = 240;

/// The highlight a message gets later, another than that of the fixtures.
const OTHER_HIGHLIGHT: &str = "#66ff66";

/// A signal: the number of its message, its sender, its lower edge in Hz and its strength.
#[derive(Debug, Clone)]
struct Signal {
    number: u32,
    call: String,
    hz: f64,
    snr_db: i32,
    highlight: Option<&'static str>,
    is_grey: bool,
}

fn signal(number: u32, call: &str, hz: f64, snr_db: i32) -> Signal {
    Signal {
        number,
        call: call.into(),
        hz,
        snr_db,
        highlight: Some(BLACK_ON),
        is_grey: false,
    }
}

fn message(signal: &Signal, start: i64) -> RankedMessage {
    let mut message = ranked(signal.number, &format!("CQ {} FN42", signal.call), start);
    message.decoded_message.frequency_hz = signal.hz;
    message.decoded_message.snr_db = signal.snr_db;
    message.highlight = signal.highlight.map(Into::into);
    message.highlight_class = message
        .highlight_class
        .filter(|_| signal.highlight.is_some());
    message.grey = signal.is_grey;
    message
}

fn messages(signals: &[Signal], start: i64) -> Vec<RankedMessage> {
    signals.iter().map(|one| message(one, start)).collect()
}

/// A callsign the waterfall shows, its box and the middles of its first and its last character, in CSS
/// pixels of the window.
#[derive(Debug, Clone)]
struct Shown {
    call: String,
    number: String,
    colour: String,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    first: [f64; 2],
    last: [f64; 2],
}

impl Shown {
    fn middle(&self) -> [f64; 2] {
        [
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        ]
    }

    fn covers(&self, other: &Shown) -> bool {
        let across = self.right.min(other.right) - self.left.max(other.left);
        let down = self.bottom.min(other.bottom) - self.top.max(other.top);
        across > 0.6 && down > 0.6
    }
}

/// The page with the sound that has reached it, up to `now`.
struct Listening {
    page: Page,
    mode: OperatingMode,
    /// The time of the first sample.
    began: i64,
    now: i64,
}

impl Listening {
    /// The page of an OwnStation in this mode, with the switch so. The sound begins one second
    /// before the first period.
    fn open(mode: OperatingMode, is_on: bool) -> Self {
        let display = display_with(|d| {
            d.signal_height_px = Some(HEIGHT_PX);
            d.waterfall_callsigns = is_on;
        });
        let shack = with_shack(shack_base(), display);
        let own_station = base_with(StationValue::OperatingMode(mode));
        let began = T0 - 1000;
        Listening {
            page: Page::open(Opening::new(shack, own_station)),
            mode,
            began,
            now: began,
        }
    }

    fn period_ms(&self) -> i64 {
        self.mode.properties().period_ms
    }

    /// The rows of the sound up to this time, each with the shack time at its end; a row belongs to
    /// the period its middle lies in.
    fn hear_until(&mut self, time: i64) {
        let length = self.period_ms();
        let mut messages = Vec::new();
        while self.now < time {
            let middle = self.now + ROW_MS / 2;
            let row = DetailedSpectrumRow {
                first_sample: ((self.now - self.began) * SAMPLES_PER_MS) as u64,
                levels: [30; 1024],
                transmit_period: false,
                period_start_ms: middle - middle.rem_euclid(length),
            };
            self.now += ROW_MS;
            messages.push(tick_message(self.now));
            let row = sourced(StationItem::DetailedSpectrumRow(Box::new(row)));
            messages.push(item_message(A, &row));
        }
        self.page.push_all(messages);
    }

    /// The period that starts then is heard and decoded.
    fn hear_period(&mut self, start: i64, signals: &[Signal]) {
        self.hear_until(start + self.period_ms());
        self.page.items(A, period(start, messages(signals, start)));
    }

    /// Ranking gives these messages of the period that starts then, whose list is still to come.
    fn give(&mut self, signals: &[Signal], start: i64) {
        let given = messages(signals, start).into_iter();
        let given = given.map(|one| sourced(StationItem::RankedMessage(Box::new(one))));
        self.page.items(A, given);
    }

    fn change_band(&mut self, band: &str) {
        self.page
            .own_station(A, vec![StationValue::Band(Some(band.into()))]);
        self.page.settle();
    }

    /// The shack has the switch so now.
    fn switched(&mut self, is_on: bool) {
        self.page.shack(vec![display_with(|d| {
            d.signal_height_px = Some(HEIGHT_PX);
            d.waterfall_callsigns = is_on;
        })]);
        self.page.settle();
    }

    /// Every callsign that can be seen in the waterfall.
    fn shown(&mut self) -> Vec<Shown> {
        let found = self.page.eval(&format!(
            "__wsjtRust.all({}).filter((e) => {{ const b = e.getBoundingClientRect(); \
               return b.width > 0 && b.height > 0 && getComputedStyle(e).visibility !== 'hidden'; }}) \
             .map((e) => {{ const b = e.getBoundingClientRect(); const text = e.firstChild; \
               const at = (n) => {{ const r = document.createRange(); r.setStart(text, n); r.setEnd(text, n + 1); \
                 const c = r.getBoundingClientRect(); return [(c.left + c.right) / 2, (c.top + c.bottom) / 2]; }}; \
               return [e.textContent, e.dataset.message, getComputedStyle(e).color, b.left, b.top, b.right, b.bottom, \
                 ...at(0), ...at(text.data.length - 1), e.dataset.callsign]; }})",
            quoted(&a(&format!("{} [data-callsign]", part("waterfall"))))
        ));
        let Json::Array(all) = found else {
            panic!("the callsigns: {}", found.text());
        };
        let all = all.iter().map(|one| {
            let Json::Array(of) = one else {
                panic!("a callsign: {}", one.text());
            };
            let text = |at: usize| match &of[at] {
                Json::String(text) => text.clone(),
                other => panic!("a text of a callsign: {}", other.text()),
            };
            let n = |at: usize| number(&of[at]);
            assert_eq!(text(0), text(11), "the text is the callsign");
            Shown {
                call: text(0),
                number: text(1),
                colour: text(2),
                left: n(3),
                top: n(4),
                right: n(5),
                bottom: n(6),
                first: [n(7), n(8)],
                last: [n(9), n(10)],
            }
        });
        all.collect()
    }

    #[track_caller]
    fn callsign(&mut self, signal: &Signal) -> Shown {
        let shown = self.shown();
        let number = signal.number.to_string();
        let mut of = shown.iter().filter(|one| one.number == number);
        let found = of
            .next()
            .unwrap_or_else(|| panic!("no callsign of {signal:?}: {shown:#?}"));
        assert!(
            of.next().is_none(),
            "one callsign of {signal:?}: {shown:#?}"
        );
        assert_eq!(found.call, signal.call, "the sender of the signal");
        found.clone()
    }

    /// Each of these has its callsign in the middle of its signal and of the period that starts then,
    /// whole, and in the direction of the mode. `aside_px`: how far it may stand from there.
    #[track_caller]
    fn assert_on_signals(&mut self, start: i64, signals: &[Signal], aside_px: f64, when: &str) {
        let share = fit::fraction(&mut self.page);
        let canvas = a("[data-canvas=\"waterfall\"]");
        let [left, top, right, bottom] = place(&mut self.page, &canvas);
        let length = self.period_ms();
        let periods_ago = (self.now - (start + length / 2)) as f64 / length as f64;
        let y = top + periods_ago * PERIOD_HEIGHT_PX * share;
        let near = (NEAR_PX + aside_px) * share;
        let bandwidth_hz = self.mode.properties().bandwidth_hz;
        for signal in signals {
            let shown = self.callsign(signal);
            let x = left + (signal.hz + bandwidth_hz / 2.0) / 3000.0 * (right - left);
            let [is_x, is_y] = shown.middle();
            assert!(
                (is_x - x).abs() <= near && (is_y - y).abs() <= near,
                "{when}: a callsign beside its signal makes the operator call or avoid the wrong \
                 OtherStation: {signal:?} is at {x}, {y}, not {shown:?}"
            );
            assert!(
                shown.left >= left - 0.6
                    && shown.right <= right + 0.6
                    && shown.top >= top - 0.6
                    && shown.bottom <= bottom + 0.6,
                "{when}: whole inside the waterfall: {shown:?}"
            );
            let ([first_x, first_y], [last_x, last_y]) = (shown.first, shown.last);
            let is_right = match self.mode {
                OperatingMode::Ft8 => first_y > last_y + 5.0 && (first_x - last_x).abs() < 1.0,
                OperatingMode::Ft4 => last_x > first_x + 5.0 && (first_y - last_y).abs() < 1.0,
            };
            assert!(
                is_right,
                "{when}: FT8 reads from the bottom to the top, FT4 from left to right: {shown:?}"
            );
        }
    }

    /// The callsigns shown are those of these messages and no other, and none covers another.
    #[track_caller]
    fn assert_these_alone(&mut self, signals: &[&[Signal]], when: &str) {
        let shown = self.shown();
        let mut calls: Vec<&str> = shown.iter().map(|one| one.call.as_str()).collect();
        let expected = signals.iter().copied().flatten();
        let mut expected: Vec<&str> = expected.map(|one| one.call.as_str()).collect();
        calls.sort_unstable();
        expected.sort_unstable();
        assert_eq!(calls, expected, "{when}: the callsigns in the waterfall");
        for (at, one) in shown.iter().enumerate() {
            let covered = shown[at + 1..].iter().find(|other| one.covers(other));
            assert!(
                covered.is_none(),
                "{when}: each can be read: {one:?} and {covered:?}"
            );
        }
    }

    /// The colour that fills the row of the message in Band Activity.
    fn row_colour(&mut self, signal: &Signal) -> String {
        let row = a(&format!(
            "{} {}[data-message=\"{}\"]",
            part("band_activity"),
            rows_of("received"),
            signal.number
        ));
        let colour = self.page.eval(&format!(
            "getComputedStyle(__wsjtRust.one({})).backgroundColor",
            quoted(&row)
        ));
        match colour {
            Json::String(colour) => colour,
            other => panic!("the colour of a row: {}", other.text()),
        }
    }

    /// A click at a place and a Shift-click there: what they ask for, and the frequency they name.
    #[track_caller]
    fn offsets_asked_at(&mut self, [x, y]: [f64; 2]) -> (Vec<StationAct>, Vec<f64>) {
        const SHIFT: u32 = 8;
        let before = self.page.posts().len();
        self.page.click_at(x, y, "left", 0);
        self.page.click_at(x, y, "left", SHIFT);
        let posts = self.page.posts().split_off(before);
        let names: Vec<&str> = posts.iter().map(|post| post.name.as_str()).collect();
        assert_eq!(
            names,
            ["set_rx_offset", "set_tx_offset"],
            "a click sets Rx and a Shift-click Tx"
        );
        let hz = posts
            .iter()
            .map(|post| number(post.get("frequency").expect("its frequency")));
        let hz = hz.collect();
        (posts.iter().map(Post::station_act).collect(), hz)
    }

    fn is_checked(&mut self) -> bool {
        let switch = quoted(&a(&control("callsigns")));
        self.page.eval(&format!("__wsjtRust.one({switch}).checked")) == Json::Bool(true)
    }

    /// The operator presses the switch: the page asks for the change without a revision, and shows it
    /// once the shack has it.
    #[track_caller]
    fn press_the_switch(&mut self, is_on: bool) {
        let before = self.page.posts().len();
        self.page.click(&a(&control("callsigns")));
        let posts = self.page.posts().split_off(before);
        assert_eq!(posts.len(), 1, "one request for a press: {posts:?}");
        let StationAct::SaveShack(saved) = posts[0].station_act() else {
            panic!("the switch gives a SaveShack: {posts:?}");
        };
        assert_eq!(saved.expected_revision, None, "a view change");
        let change = DisplaySettingChange::WaterfallCallsigns(is_on);
        assert_eq!(saved.changes, [SettingChange::DisplaySetting(change)]);
        assert_eq!(self.is_checked(), !is_on, "the shack does not have it yet");
        self.switched(is_on);
        assert_eq!(
            self.is_checked(),
            is_on,
            "the switch shows what the shack has"
        );
    }
}

/// Twenty OtherStations over the width of the waterfall, the first three with a highlight, grey,
/// and with neither.
fn twenty_stations() -> Vec<Signal> {
    let other_stations = (0..20u8).map(|n| {
        let call = format!("DL{}A{}", n % 10, char::from(b'A' + n));
        let hz = 200.0 + 130.0 * f64::from(n);
        signal(u32::from(n) + 1, &call, hz, -5 - i32::from(n))
    });
    let mut other_stations: Vec<Signal> = other_stations.collect();
    (other_stations[1].highlight, other_stations[1].is_grey) = (None, true);
    other_stations[2].highlight = None;
    other_stations
}

/// Two OtherStations 1 Hz apart, and three there, of which the weakest is the one in the middle of
/// the decoding.
fn close_stations(first: u32) -> ([Signal; 2], [Signal; 2], Signal) {
    (
        [
            signal(first, "K1ABC", 1000.0, -10),
            signal(first + 1, "W9XYZ", 1001.0, -4),
        ],
        [
            signal(first + 2, "JA1AAA", 1800.0, -12),
            signal(first + 4, "VK2BBB", 1802.0, -3),
        ],
        signal(first + 3, "G4CCC", 1801.0, -20),
    )
}

// The operator reads from the waterfall whom to call: a callsign on another signal, in another colour,
// or of the band he left makes him call or avoid the wrong OtherStation, and one that takes his
// click sets an offset he did not choose.
// Proves: TC-010-060
#[test]
fn in_ft8_each_callsign_stands_turned_on_its_signal_until_the_band_changes_or_the_switch_is_off() {
    let mut band = Listening::open(OperatingMode::Ft8, true);
    let mut other_stations = twenty_stations();
    band.hear_period(T0, &other_stations);
    band.hear_until(T0 + 25_000);
    band.assert_on_signals(T0, &other_stations, 0.0, "after the period");
    band.assert_these_alone(&[&other_stations], "after the period");

    // Each has the colour of its row.
    let highlighted = band.callsign(&other_stations[0]).colour;
    assert_eq!(highlighted, "rgb(255, 102, 102)", "its highlight");
    assert_eq!(
        highlighted,
        band.row_colour(&other_stations[0]),
        "as its row"
    );
    let grey = band.callsign(&other_stations[1]).colour;
    let plain = band.callsign(&other_stations[2]).colour;
    assert_ne!(grey, plain, "a grey message is told from the others");
    assert_ne!(plain, highlighted, "a message without a highlight");
    other_stations[2].highlight = Some(OTHER_HIGHLIGHT);
    band.give(&other_stations[2..3], T0);
    let highlighted = band.callsign(&other_stations[2]).colour;
    assert_eq!(
        highlighted, "rgb(102, 255, 102)",
        "the operator misses an OtherStation that has become worth a call"
    );
    assert_eq!(
        highlighted,
        band.row_colour(&other_stations[2]),
        "as its row"
    );

    // The next period comes with OtherStations that lie on each other.
    let second = T0 + 15_000;
    let (pair, strongest, weakest) = close_stations(101);
    let [low, high] = strongest.clone();
    let decoded = [pair.to_vec(), vec![low, weakest, high]].concat();
    band.hear_period(second, &decoded);
    band.hear_until(second + 25_000);
    band.assert_on_signals(T0, &other_stations, 0.0, "one period later");
    for two in [&pair, &strongest] {
        band.assert_on_signals(second, two, PAIR_ASIDE_PX, "two at one place");
        let [low, high] = [&two[0], &two[1]].map(|one| band.callsign(one));
        assert!(
            low.right <= high.left + 0.6,
            "side by side in the order of their frequencies: {low:?}, {high:?}"
        );
    }
    band.assert_these_alone(
        &[&other_stations, &pair, &strongest],
        "the two strongest alone",
    );

    // A click on a callsign is one on the waterfall below.
    let clicked = other_stations[5].clone();
    let at = band.callsign(&clicked).middle();
    let (asked, hz) = band.offsets_asked_at(at);
    for hz in hz {
        assert!(
            (hz - (clicked.hz + 25.0)).abs() < 15.0,
            "the offset under the pointer: {hz}, clicked {clicked:?}"
        );
    }

    band.press_the_switch(false);
    band.assert_these_alone(&[], "with the switch off");
    let (without, _) = band.offsets_asked_at(at);
    assert_eq!(
        asked, without,
        "a click on a callsign asks for the same offsets as without callsigns"
    );
    band.press_the_switch(true);
    band.assert_on_signals(T0, &other_stations, 0.0, "switched on again");
    band.assert_these_alone(&[&other_stations, &pair, &strongest], "switched on again");

    // The band changes within a period of which some messages are decoded already.
    let third = T0 + 30_000;
    let early = [
        signal(201, "F5AAA", 700.0, -8),
        signal(202, "I2BBB", 1300.0, -9),
    ];
    band.hear_until(third + 14_000);
    band.give(&early, third);
    band.assert_on_signals(third, &early, 0.0, "decoded before the change of band");
    band.change_band("40m");
    band.assert_these_alone(&[], "at the change of band");
    // Rows of the same period come, and ranking gives the messages it still holds again.
    band.hear_until(third + 15_000);
    band.page.items(A, period(third, messages(&early, third)));
    band.hear_until(third + 24_000);
    band.assert_these_alone(&[], "an OtherStation of the band left is not on this one");
    let fourth = third + 15_000;
    let new = [signal(301, "EA3CCC", 700.0, -8)];
    band.hear_period(fourth, &new);
    band.hear_until(fourth + 25_000);
    band.assert_on_signals(fourth, &new, 0.0, "on the new band");
    band.assert_these_alone(&[&new], "on the new band");

    // So early in a period that its other rows have room for a callsign, which a message decoded from
    // the new band shows: one of the band left would be seen there. No decoder is that early.
    let fifth = fourth + 30_000;
    let left = [signal(401, "OK1DDD", 700.0, -8)];
    let heard_since = [signal(402, "SM5EEE", 1300.0, -9)];
    band.hear_until(fifth + 1_000);
    band.give(&left, fifth);
    band.change_band("15m");
    band.assert_these_alone(&[], "at the second change of band");
    band.hear_until(fifth + 15_000);
    let again_and_new = [left, heard_since.clone()].concat();
    band.page
        .items(A, period(fifth, messages(&again_and_new, fifth)));
    band.hear_until(fifth + 25_000);
    band.assert_on_signals(fifth, &heard_since, 0.0, "after the second change");
    band.assert_these_alone(
        &[&heard_since],
        "a message of the band left that ranking gives again has no signal on this one",
    );
}

// In FT4 a period must be as high as in FT8, or the operator cannot tell its signals apart. The callsigns
// stand level there, on their signals, and must still be read apart. The choice to have none must hold on
// a page loaded again.
// Proves: TC-010-060
#[test]
fn in_ft4_the_callsigns_stand_level_on_their_signals_and_stay_away_on_a_new_page_while_switched_off(
) {
    let (pair, strongest, weakest) = close_stations(11);
    let apart = [
        signal(1, "DL1AAA", 300.0, -5),
        signal(2, "SP2BBB", 600.0, -15),
        signal(3, "OH3CCC", 1400.0, -1),
        signal(4, "ZL4DDD", 2300.0, -18),
        signal(5, "PY5EEE", 2700.0, -9),
    ];
    let [low, high] = strongest.clone();
    let decoded = [apart.to_vec(), pair.to_vec(), vec![low, weakest, high]].concat();
    let heard = |is_on: bool| {
        let mut band = Listening::open(OperatingMode::Ft4, is_on);
        band.hear_period(T0, &decoded);
        band.hear_until(T0 + 22_600);
        band
    };
    let check = |band: &mut Listening, when: &str| {
        band.assert_on_signals(T0, &apart, 0.0, when);
        for two in [&pair, &strongest] {
            band.assert_on_signals(T0, two, PAIR_ASIDE_PX, when);
            let [one, other] = [&two[0], &two[1]].map(|one| band.callsign(one));
            assert!(
                one.bottom <= other.top + 0.6 || other.bottom <= one.top + 0.6,
                "{when}: one above the other: {one:?}, {other:?}"
            );
        }
        band.assert_these_alone(&[&apart, &pair, &strongest], when);
    };

    let mut band = heard(true);
    check(&mut band, "after an FT4 period");
    band.press_the_switch(false);
    band.assert_these_alone(&[], "with the switch off");
    drop(band);

    let mut again = heard(false);
    assert!(!again.is_checked(), "the switch of a page loaded again");
    again.assert_these_alone(&[], "a page loaded again");
    again.press_the_switch(true);
    check(&mut again, "switched on again");
}

//! The audio and the references of the a-priori decoding (CL-007-10), and what the reference
//! programs are called with.
//!
//! Each audio has weak signals of every kind the a-priori types know, a few dB around the level at
//! which a decoder without the knowledge loses them.

#![allow(dead_code)]

use wstx_receive::OperatingMode::{self, Ft4, Ft8};
use wstx_receive::{Activity, DecodedMessage};

use super::reference::{jt9_at, references, Expected};
use super::signal::{period, signal, Signal};
use super::SHACK;

pub const OTHER: &str = "K1ABC";
pub const GRID: &str = "FN42";
pub const TX_HZ: f64 = 2400.0;
/// WSJT-X's napwid of receive.
const WINDOW_HZ: f64 = 50.0;

/// Where the other station's messages are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// More than 50 Hz and at most 75 Hz from the Rx offset.
    Away,
    AtRx,
    AtTx,
}

/// One run of the reference program, with its audio.
#[derive(Debug, Clone)]
pub struct Reference {
    pub name: &'static str,
    pub mode: OperatingMode,
    /// nQSOProgress.
    pub step: u8,
    pub own: &'static str,
    /// The other station's callsign and his grid locator.
    pub other: Option<(&'static str, Option<&'static str>)>,
    pub activity: Activity,
    pub place: Place,
    /// The earlier period of the same parity is decoded first.
    pub earlier: bool,
    /// Made with wsjt-codec --stream and Enable AP off.
    pub ap_off: bool,
    /// Of each of these groups of types the reference shows at least one message, or its audio
    /// proves nothing.
    pub shows: &'static [&'static [u8]],
}

const FT8: Reference = Reference {
    name: "",
    mode: Ft8,
    step: 0,
    own: SHACK,
    other: None,
    activity: Activity::None,
    place: Place::Away,
    earlier: true,
    ap_off: false,
    shows: &[&[1], &[2], &[7]],
};

const BOTH: Option<(&str, Option<&str>)> = Some((OTHER, Some(GRID)));

/// Every reference the tests of the a-priori decoding need.
pub fn all() -> Vec<Reference> {
    let contest = |name, activity| Reference {
        name,
        activity,
        shows: &[&[1]],
        ..FT8
    };
    vec![
        Reference { name: "ft8", ..FT8 },
        Reference {
            name: "ft4",
            mode: Ft4,
            earlier: false,
            shows: &[&[1], &[2]],
            ..FT8
        },
        Reference {
            name: "ft8-step2",
            step: 2,
            other: BOTH,
            place: Place::AtRx,
            shows: &[&[2], &[3], &[7]],
            ..FT8
        },
        Reference {
            name: "ft8-step3",
            step: 3,
            other: BOTH,
            place: Place::AtRx,
            shows: &[&[3, 4, 5, 6]],
            ..FT8
        },
        Reference {
            name: "ft8-step5",
            step: 5,
            other: BOTH,
            place: Place::AtRx,
            shows: &[&[1], &[2], &[3]],
            ..FT8
        },
        Reference {
            name: "ft8-step3-away",
            step: 3,
            other: BOTH,
            shows: &[&[3, 4, 5, 6]],
            ..FT8
        },
        Reference {
            name: "ft8-no-grid",
            other: Some((OTHER, None)),
            place: Place::AtRx,
            ..FT8
        },
        Reference {
            name: "ft8-compound",
            own: "PJ4/K1ABC",
            ..FT8
        },
        Reference {
            name: "ft8-no-callsigns",
            own: "",
            shows: &[&[1], &[7]],
            ..FT8
        },
        Reference {
            name: "ft8-ap-off",
            earlier: false,
            ap_off: true,
            shows: &[],
            ..FT8
        },
        contest("ft8-na-vhf", Activity::NaVhf),
        contest("ft8-eu-vhf", Activity::EuVhf),
        contest("ft8-field-day", Activity::FieldDay),
        contest("ft8-rtty", Activity::Rtty),
        Reference {
            name: "ft8-hound",
            step: 3,
            other: BOTH,
            activity: Activity::Hound,
            place: Place::AtRx,
            shows: &[&[3, 6]],
            ..FT8
        },
        Reference {
            name: "ft8-a8",
            other: BOTH,
            place: Place::AtRx,
            shows: &[&[8]],
            ..FT8
        },
        Reference {
            name: "ft8-tx",
            step: 3,
            other: BOTH,
            place: Place::AtTx,
            shows: &[&[3, 4, 5, 6]],
            ..FT8
        },
        Reference {
            name: "ft4-tx",
            mode: Ft4,
            step: 3,
            other: BOTH,
            place: Place::AtTx,
            earlier: false,
            shows: &[],
            ..FT8
        },
        Reference {
            name: "ft8-no-earlier",
            earlier: false,
            shows: &[&[1], &[2]],
            ..FT8
        },
    ]
}

#[track_caller]
pub fn reference(name: &str) -> Reference {
    let found = all().into_iter().find(|r| r.name == name);
    found.unwrap_or_else(|| panic!("the reference {name}"))
}

/// The number WSJT-X has for the activity.
pub fn ncontest(activity: Activity) -> u8 {
    match activity {
        Activity::None => 0,
        Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi => 1,
        Activity::EuVhf => 2,
        Activity::FieldDay => 3,
        Activity::Rtty => 4,
        Activity::Hound => 7,
    }
}

impl Reference {
    pub fn hound(&self) -> bool {
        self.activity == Activity::Hound
    }

    /// The hound has no a-priori decoding above 950 Hz.
    pub fn rx_hz(&self) -> f64 {
        if self.hound() {
            600.0
        } else {
            1500.0
        }
    }

    /// The frequency the program takes as the Rx offset: it has no Tx offset of its own.
    pub fn f_hz(&self) -> f64 {
        match (self.mode, self.place) {
            (Ft8, Place::AtTx) => TX_HZ,
            _ => self.rx_hz(),
        }
    }

    pub fn high_hz(&self) -> i64 {
        use wstx_receive::audio_range::{HIGH_HZ, HOUND_HIGH_HZ};
        if self.hound() {
            HOUND_HIGH_HZ
        } else {
            HIGH_HZ
        }
    }

    /// The period the a7 table is filled from: three loud stations.
    pub fn earlier_audio(&self) -> Vec<f32> {
        let mut heard = vec![
            signal("W9XYZ DL2ABC R-10", 300.0),
            signal("CQ EA4XYZ IN80", 1250.0),
            signal("W9XYZ SM5ABC JO89", 2700.0),
        ];
        heard.retain(|s| s.hz < self.high_hz() as f64);
        period(self.mode, &heard, 900)
    }

    /// The signals of the period compared.
    pub fn signals(&self) -> Vec<Signal> {
        // FT4 needs 4 dB more for the same.
        let (lift, spacing) = match self.mode {
            Ft8 => (0.0, 48.0),
            Ft4 => (4.0, 45.0),
        };
        let cq = match self.activity {
            Activity::None | Activity::Hound => "CQ",
            Activity::NaVhf | Activity::WwDigi | Activity::ArrlDigi | Activity::EuVhf => "CQ TEST",
            Activity::FieldDay => "CQ FD",
            Activity::Rtty => "CQ RU",
        };
        let own = match self.own {
            "" => SHACK.to_string(),
            own if own.contains('/') => format!("<{own}>"),
            own => own.to_string(),
        };
        let weak = |text: String, hz: f64, snr: f64| signal(&text, hz).snr(snr + lift);
        let mut signals = vec![
            weak(format!("{cq} DL1ABC JO62"), 450.0, -19.5),
            weak(format!("{cq} F5XYZ JN18"), 750.0, -21.0),
            weak(format!("{cq} G3ABC IO91"), 900.0, -22.0),
            weak(format!("{own} I2XYZ JN45"), 1900.0, -20.5),
            weak(format!("{own} OE3ABC JN88"), 2050.0, -21.5),
            weak(format!("{own} PA3XYZ JO22"), 2200.0, -22.5),
        ];
        // FT4 has no a7.
        if self.mode == Ft8 {
            signals.extend([
                weak("W9XYZ DL2ABC RR73".into(), 300.0, -22.0),
                weak("W9XYZ SM5ABC R-12".into(), 2700.0, -23.0),
            ]);
        }
        let to_own = |text: &str, hz: f64, snr| weak(format!("{own} {OTHER} {text}"), hz, snr);
        let (low, at, high) = match self.place {
            Place::Away => (self.rx_hz() - 62.0, None, self.rx_hz() + 62.0),
            Place::AtRx => {
                let hz = self.rx_hz();
                (hz - spacing, Some(hz), hz + spacing)
            }
            Place::AtTx => (TX_HZ - spacing, Some(TX_HZ), TX_HZ + spacing),
        };
        signals.push(to_own("R-11", low, -21.0));
        signals.push(to_own("73", high, -22.5));
        // An FT4 signal is too wide for three of them within the window.
        if let (Some(hz), Ft8) = (at, self.mode) {
            signals.push(to_own("RR73", hz, -23.0));
        }
        signals.retain(|s| s.hz < self.high_hz() as f64);
        signals
    }

    pub fn audio(&self) -> Vec<f32> {
        period(self.mode, &self.signals(), 901)
    }

    /// What the program gave for the period compared.
    fn given(&self) -> Vec<Expected> {
        let folder = format!("apriori/{}", self.name);
        if self.ap_off {
            super::reference::codec(&format!("{folder}.jsonl"))
        } else {
            jt9_at(&format!("{folder}.txt"), self.time())
        }
    }

    /// The time in the name of the file compared.
    pub fn time(&self) -> &'static str {
        if self.earlier {
            "120030"
        } else {
            "120000"
        }
    }

    /// The messages the decoder gives, and those receive's rules take out of the reference: the
    /// program has no Tx offset, no setting for CQ only and, in FT8, a wider window.
    #[track_caller]
    pub fn expected(&self, cq_only: bool) -> (Vec<Expected>, Vec<Expected>) {
        let given = self.given();
        for group in self.shows {
            assert!(
                given
                    .iter()
                    .any(|e| e.a_priori.is_some_and(|n| group.contains(&n))),
                "the audio of {} shows no message of the types {group:?}: {given:?}",
                self.name
            );
        }
        let excluded = |e: &Expected| {
            let Some(type_number) = e.a_priori else {
                return false;
            };
            let near = |hz: f64| (e.hz - hz).abs() <= WINDOW_HZ;
            let types_3_to_6 = (3..=6).contains(&type_number);
            let outside = types_3_to_6 && !near(self.rx_hz()) && !near(TX_HZ);
            let a8_at_tx = type_number == 8 && self.place == Place::AtTx;
            let ft8 = self.mode == Ft8 && !self.hound();
            (ft8 && (outside || a8_at_tx)) || (cq_only && (2..=6).contains(&type_number))
        };
        given.into_iter().partition(|e| !excluded(e))
    }

    /// The decoder gave the reference's messages with their types and marks, and no other.
    #[track_caller]
    pub fn assert_decoded(&self, cq_only: bool, messages: &[DecodedMessage]) {
        let (expected, excluded) = self.expected(cq_only);
        type Key = (String, Option<u8>, bool);
        let mut missing: Vec<Key> = expected
            .into_iter()
            .map(|e| (e.text, e.a_priori, e.low_confidence))
            .collect();
        let mut more: Vec<Key> = Vec::new();
        for m in messages {
            let key = (m.content.clone(), m.a_priori, m.low_confidence);
            if let Some(n) = missing.iter().position(|e| *e == key) {
                missing.remove(n);
                continue;
            }
            // Decoded without the knowledge; with CQ only the a8 decoding may give it.
            let allowed = m.a_priori.is_none() || (cq_only && m.a_priori == Some(8));
            if !(allowed && excluded.iter().any(|e| e.text == m.content)) {
                more.push(key);
            }
        }
        assert!(
            missing.is_empty() && more.is_empty(),
            "{}: not decoded {missing:?}, not in the reference {more:?}",
            self.name
        );
    }

    /// The call of the reference program in an empty folder, its WAV files two folders above.
    pub fn call(&self) -> String {
        let folder = format!("../../apriori/{}", self.name);
        if self.ap_off {
            return format!("wsjt-codec.exe --stream -a . -t . < {folder}/in.bin");
        }
        let or_b = |text: &str| if text.is_empty() { "b" } else { text }.to_string();
        let other = self.other.map_or("", |(callsign, _)| callsign);
        let grid = self.other.and_then(|(_, grid)| grid).unwrap_or("");
        let mode = match self.mode {
            Ft8 => "-8",
            Ft4 => "-5",
        };
        let mut files = format!("{folder}/261214_{}.wav", self.time());
        if self.earlier {
            files = format!("{folder}/261214_120000.wav {files}");
        }
        format!(
            "jt9.exe {mode} -d 3 -a . -t . -L 200 -H {} -f {} -c {} -x {} -g {} -Q {} -X {} {files}",
            self.high_hz(),
            self.f_hz(),
            or_b(self.own),
            or_b(other),
            or_b(grid),
            self.step,
            ncontest(self.activity),
        )
    }

    pub fn output(&self) -> std::path::PathBuf {
        let ending = if self.ap_off { "jsonl" } else { "txt" };
        references().join(format!("apriori/{}.{ending}", self.name))
    }
}

//! The audio and the references of the a-priori decoding (CL-007-10), and what the reference
//! programs are called with.
//!
//! Each audio has weak signals of every kind the a-priori types know, a few dB around the level at
//! which a decoder without the knowledge loses them. The reference is jt9's output; where jt9
//! cannot be told the case, it is that of wsjt-codec --stream, which shows no a-priori type.

#![allow(dead_code)]

use wsjt_rust_receive::audio_range::{HIGH_HZ, HOUND_HIGH_HZ, LOW_HZ};
use wsjt_rust_receive::decoder_run_schedule::FT8_FINAL_SAMPLES;
use wsjt_rust_receive::OperatingMode::{self, Ft4, Ft8};
use wsjt_rust_receive::{Activity, DecodedMessage};

use super::reference::{codec_at, jt9_at, Expected};
use super::signal::{period, signal, Signal};
use super::SHACK;

pub const OTHER: &str = "K1ABC";
pub const GRID: &str = "FN42";
pub const TX_HZ: f64 = 2400.0;
/// WSJT-X's napwid of receive.
const WINDOW_HZ: f64 = 50.0;

/// The program that made a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Jt9,
    /// wsjt-codec --stream.
    Stream,
}

/// Where the other station's messages are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// More than 50 Hz and at most 75 Hz from the Rx offset.
    Away,
    AtRx,
    AtTx,
    /// At the Tx offset his CQ alone.
    CqAtTx,
}

/// The levels of the weak signals in dB of SNR, in FT8; FT4 needs 4 dB more for the same.
#[derive(Debug, Clone, Copy)]
pub struct Levels {
    /// Three stations calling CQ.
    pub cqs: [f64; 3],
    /// Three stations calling the shack.
    pub calls: [f64; 3],
    /// The other station's messages: below, above and at the place.
    pub other: [f64; 3],
}

const LEVELS: Levels = Levels {
    cqs: [-19.5, -21.0, -22.0],
    calls: [-20.5, -21.5, -22.5],
    other: [-21.0, -22.5, -23.0],
};

/// An output of jt9 that shows what the audio of a reference can tell.
#[derive(Debug, Clone, Copy)]
pub struct Control {
    /// The output's name; its audio is that of the reference.
    pub name: &'static str,
    /// The Rx offset of a call made as control alone; none: another reference's output.
    pub call_hz: Option<f64>,
    /// It has messages of each of these groups of types.
    pub types: &'static [&'static [u8]],
    /// The reference has one of each group too; false: one of each is missing there.
    pub given: bool,
    /// It lacks these texts.
    pub lacks: &'static [&'static str],
}

/// One run of a reference program, with its audio.
#[derive(Debug, Clone)]
pub struct Reference {
    pub name: &'static str,
    pub program: Program,
    pub mode: OperatingMode,
    /// nQSOProgress.
    pub step: u8,
    pub own: &'static str,
    /// The other station's callsign and his grid locator.
    pub other: Option<(&'static str, Option<&'static str>)>,
    pub activity: Activity,
    pub place: Place,
    pub levels: Levels,
    /// What the other station's message above the place ends with.
    pub above: &'static str,
    /// The earlier period of the same parity is decoded first.
    pub earlier: bool,
    pub ap_off: bool,
    pub cq_only: bool,
    /// Of each of these groups of types jt9 shows at least one message, or the audio proves
    /// nothing.
    pub shows: &'static [&'static [u8]],
    /// The reference has these texts, or its audio proves nothing.
    pub texts: &'static [&'static str],
    pub control: Option<Control>,
}

const FT8: Reference = Reference {
    name: "",
    program: Program::Jt9,
    mode: Ft8,
    step: 0,
    own: SHACK,
    other: None,
    activity: Activity::None,
    place: Place::Away,
    levels: LEVELS,
    above: "73",
    earlier: true,
    ap_off: false,
    cq_only: false,
    shows: &[&[1], &[2], &[7]],
    texts: &[],
    control: None,
};

const STREAM: Reference = Reference {
    program: Program::Stream,
    shows: &[],
    ..FT8
};

const BOTH: Option<(&str, Option<&str>)> = Some((OTHER, Some(GRID)));
const HIS: &[u8] = &[3, 4, 5, 6];
/// A CQ only type 1 finds, and a message of a7.
const CQ_AND_A7: &[&str] = &["CQ F5XYZ JN18", "W9XYZ DL2ABC RR73"];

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
            name: "ft8-cq-only",
            cq_only: true,
            texts: CQ_AND_A7,
            control: Some(Control {
                name: "ft8",
                call_hz: None,
                types: &[&[2]],
                given: false,
                lacks: &[],
            }),
            ..STREAM
        },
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
            shows: &[&[3], &[5], &[6]],
            ..FT8
        },
        Reference {
            name: "ft8-step3-rrr",
            step: 3,
            other: BOTH,
            place: Place::AtRx,
            above: "RRR",
            shows: &[&[4]],
            ..FT8
        },
        Reference {
            name: "ft8-step3-cq-only",
            step: 3,
            other: BOTH,
            place: Place::AtRx,
            cq_only: true,
            texts: CQ_AND_A7,
            control: Some(Control {
                name: "ft8-step3",
                call_hz: None,
                types: &[HIS],
                given: false,
                lacks: &[],
            }),
            ..STREAM
        },
        Reference {
            name: "ft4-step2-cq-only",
            mode: Ft4,
            step: 2,
            other: BOTH,
            place: Place::AtRx,
            levels: Levels {
                other: [-23.0; 3],
                ..LEVELS
            },
            earlier: false,
            cq_only: true,
            texts: &["CQ F5XYZ JN18"],
            control: Some(Control {
                name: "ft4-step2-cq-only",
                call_hz: Some(1500.0),
                types: &[&[2], &[3]],
                given: false,
                lacks: &["CQ F5XYZ JN18"],
            }),
            ..STREAM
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
            control: Some(Control {
                name: "ft8-step3-away",
                call_hz: Some(1500.0),
                types: &[HIS],
                given: false,
                lacks: &[],
            }),
            ..STREAM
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
            levels: Levels {
                calls: [-21.5, -21.75, -21.25],
                ..LEVELS
            },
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
            ap_off: true,
            control: Some(Control {
                name: "ft8",
                call_hz: None,
                types: &[&[7]],
                given: false,
                lacks: &[],
            }),
            ..STREAM
        },
        contest("ft8-na-vhf", Activity::NaVhf),
        contest("ft8-eu-vhf", Activity::EuVhf),
        contest("ft8-field-day", Activity::FieldDay),
        Reference {
            levels: Levels {
                cqs: [-20.5, -21.5, -20.75],
                ..LEVELS
            },
            ..contest("ft8-rtty", Activity::Rtty)
        },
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
            name: "ft8-a8-at-tx",
            step: 3,
            other: BOTH,
            place: Place::CqAtTx,
            control: Some(Control {
                name: "ft8-a8-at-tx",
                call_hz: Some(TX_HZ),
                types: &[&[8]],
                given: false,
                lacks: &[],
            }),
            ..STREAM
        },
        Reference {
            name: "ft8-tx",
            step: 3,
            other: BOTH,
            place: Place::AtTx,
            control: Some(Control {
                name: "ft8-tx",
                call_hz: Some(TX_HZ),
                types: &[HIS],
                given: true,
                lacks: &[],
            }),
            ..STREAM
        },
        Reference {
            name: "ft4-tx",
            mode: Ft4,
            step: 3,
            other: BOTH,
            place: Place::AtTx,
            levels: Levels {
                other: [-20.5, -22.0, -22.5],
                ..LEVELS
            },
            earlier: false,
            shows: &[],
            control: Some(Control {
                name: "ft4-tx-at-rx",
                call_hz: Some(TX_HZ),
                types: &[HIS],
                given: false,
                lacks: &[],
            }),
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

    pub fn high_hz(&self) -> i64 {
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
        let Levels { cqs, calls, other } = self.levels;
        let mut signals = vec![
            weak(format!("{cq} DL1ABC JO62"), 450.0, cqs[0]),
            weak(format!("{cq} F5XYZ JN18"), 750.0, cqs[1]),
            weak(format!("{cq} G3ABC IO91"), 900.0, cqs[2]),
            weak(format!("{own} I2XYZ JN45"), 1900.0, calls[0]),
            weak(format!("{own} OE3ABC JN88"), 2050.0, calls[1]),
            weak(format!("{own} PA3XYZ JO22"), 2200.0, calls[2]),
        ];
        // FT4 has no a7.
        if self.mode == Ft8 {
            signals.extend([
                weak("W9XYZ DL2ABC RR73".into(), 300.0, -22.0),
                weak("W9XYZ SM5ABC R-12".into(), 2700.0, -23.0),
            ]);
        }
        let to_own = |text: &str, hz: f64, snr| weak(format!("{own} {OTHER} {text}"), hz, snr);
        let around = |hz: f64| (hz - spacing, Some(hz), hz + spacing);
        let (low, at, high) = match self.place {
            Place::Away => (self.rx_hz() - 62.0, None, self.rx_hz() + 62.0),
            Place::AtRx => around(self.rx_hz()),
            Place::AtTx => around(TX_HZ),
            Place::CqAtTx => {
                signals.push(weak(format!("CQ {OTHER} {GRID}"), TX_HZ, other[2]));
                return signals;
            }
        };
        signals.push(to_own("R-11", low, other[0]));
        signals.push(to_own(self.above, high, other[1]));
        // An FT4 signal is too wide for three of them within the window.
        if let (Some(hz), Ft8) = (at, self.mode) {
            signals.push(to_own("RR73", hz, other[2]));
        }
        signals.retain(|s| s.hz < self.high_hz() as f64);
        signals
    }

    pub fn audio(&self) -> Vec<f32> {
        period(self.mode, &self.signals(), 901)
    }

    /// The time in the name of the file compared.
    pub fn time(&self) -> &'static str {
        if self.earlier {
            "120030"
        } else {
            "120000"
        }
    }

    /// The messages the program gave for the period compared. The audio shows what it is made
    /// for, or the test fails.
    #[track_caller]
    pub fn expected(&self) -> Vec<Expected> {
        let given = match self.program {
            Program::Jt9 => jt9_at(&self.output(), self.time()),
            Program::Stream => codec_at(&self.output(), self.time()),
        };
        let name = self.name;
        for group in self.shows {
            let mut types = given.iter().filter_map(|e| e.a_priori);
            assert!(
                types.any(|n| group.contains(&n)),
                "the audio of {name} shows no message of the types {group:?}: {given:?}"
            );
        }
        let has = |text: &str| given.iter().any(|e| e.text == text);
        for text in self.texts {
            assert!(
                has(text),
                "the audio of {name} does not show {text}: {given:?}"
            );
        }
        if let Some(control) = self.control {
            let output = format!("apriori/{}.txt", control.name);
            let shown = jt9_at(&output, self.time());
            for group in control.types {
                let mut marked = shown
                    .iter()
                    .filter(|e| e.a_priori.is_some_and(|n| group.contains(&n)));
                assert!(
                    marked.any(|e| has(&e.text) == control.given),
                    "the audio of {name} proves nothing of the types {group:?}: {output} has \
                     {shown:?}, the reference {given:?}"
                );
            }
            for text in control.lacks {
                assert!(
                    shown.iter().all(|e| e.text != *text),
                    "the audio of {name} proves nothing: {output} has {text}"
                );
            }
        }
        given
    }

    /// The types WSJT-X tries for a signal here, with this knowledge, in the cases a stream is the
    /// reference of: FT8 without the hound, and FT4 with CQ only.
    fn tried(&self, hz: f64) -> Vec<u8> {
        if self.mode == Ft4 {
            assert!(self.cq_only, "jt9 is the reference of {}", self.name);
            // FT4 has no a7 and no a8.
            return vec![1];
        }
        if self.ap_off {
            return Vec::new();
        }
        let near = |offset: f64| (hz - offset).abs() <= WINDOW_HZ;
        let mut types = match (self.cq_only, self.step) {
            (true, _) => vec![1],
            (false, 0) => vec![1, 2],
            (false, 1 | 2) => vec![2, 3],
            (false, 3 | 4) => vec![3, 4, 5, 6],
            (false, _) => vec![3, 1, 2],
        };
        types.retain(|n| !HIS.contains(n) || near(self.rx_hz()) || near(TX_HZ));
        if self.earlier {
            types.push(7);
        }
        if matches!(self.other, Some((_, Some(_)))) && near(self.rx_hz()) {
            types.push(8);
        }
        types
    }

    /// The decoder gave the reference's messages with their marks, and no other. Their types are
    /// jt9's; those of a stream's messages are none or one WSJT-X tries there.
    #[track_caller]
    pub fn assert_decoded(&self, messages: &[DecodedMessage]) {
        type Key = (String, bool, Option<u8>);
        let jt9 = self.program == Program::Jt9;
        let shown = |a_priori: Option<u8>| a_priori.filter(|_| jt9);
        let mut expected: Vec<Key> = self
            .expected()
            .into_iter()
            .map(|e| (e.text, e.low_confidence, e.a_priori))
            .collect();
        let mut given: Vec<Key> = messages
            .iter()
            .map(|m| (m.content.clone(), m.low_confidence, shown(m.a_priori)))
            .collect();
        expected.sort();
        given.sort();
        assert_eq!(
            given, expected,
            "{}: given, and in the reference",
            self.name
        );
        if !jt9 {
            for m in messages {
                let tried = self.tried(m.frequency_hz);
                assert!(
                    m.a_priori.map_or(true, |n| tried.contains(&n)),
                    "{}: {tried:?} are tried for {m:?}",
                    self.name
                );
            }
        }
    }

    /// The reference file, in the folder of the references.
    pub fn output(&self) -> String {
        let ending = match self.program {
            Program::Jt9 => "txt",
            Program::Stream => "jsonl",
        };
        format!("apriori/{}.{ending}", self.name)
    }

    /// The calls of the programs, each with the file it gives, in an empty folder two folders
    /// below the audio.
    pub fn calls(&self) -> Vec<(String, String)> {
        let mut calls = vec![match self.program {
            Program::Jt9 => (self.output(), self.jt9_call(self.rx_hz())),
            Program::Stream => {
                let input = format!("../../apriori/{}/in.bin", self.name);
                let call = format!("wsjt-codec.exe --stream -a . -t . < {input}");
                (self.output(), call)
            }
        }];
        if let Some(control) = self.control {
            if let Some(hz) = control.call_hz {
                calls.push((format!("apriori/{}.txt", control.name), self.jt9_call(hz)));
            }
        }
        calls
    }

    fn jt9_call(&self, f_hz: f64) -> String {
        // jt9 reads the value as a Fortran list, in which `/` ends it outside apostrophes.
        let value = |text: &str| match text {
            "" => "b".to_string(),
            text if text.contains('/') => format!("\"'{text}'\""),
            text => text.to_string(),
        };
        let mode = match self.mode {
            Ft8 => "-8",
            Ft4 => "-5",
        };
        let files: Vec<String> = self
            .periods()
            .iter()
            .map(|(time, _)| format!("../../{}", self.wav(time)))
            .collect();
        format!(
            "jt9.exe {mode} -d 3 -a . -t . -L {LOW_HZ} -H {} -f {f_hz} -c {} -x {} -g {} -Q {} -X {} {}",
            self.high_hz(),
            value(self.own),
            value(self.other.map_or("", |(callsign, _)| callsign)),
            value(self.other.and_then(|(_, grid)| grid).unwrap_or("")),
            self.step,
            ncontest(self.activity),
            files.join(" ")
        )
    }

    /// The WAV file of the period at this time.
    pub fn wav(&self, time: &str) -> String {
        format!("apriori/{}/261214_{time}.wav", self.name)
    }

    /// The periods the program is given, each with the time in its file's name.
    pub fn periods(&self) -> Vec<(&'static str, Vec<f32>)> {
        let mut periods = vec![(self.time(), self.audio())];
        if self.earlier {
            periods.insert(0, ("120000", self.earlier_audio()));
        }
        periods
    }

    /// What wsjt-codec --stream is given: for each period its configuration and its samples, in
    /// FT8 those from the final decoder run's place on 0 as jt9 sets them.
    pub fn stream_periods(&self) -> Vec<(String, Vec<f32>)> {
        assert_eq!(self.activity, Activity::None);
        let mode = match self.mode {
            Ft8 => "FT8",
            Ft4 => "FT4",
        };
        let (other, grid) = self.other.unwrap_or(("", None));
        let periods = self.periods().into_iter().map(|(time, mut audio)| {
            if self.mode == Ft8 {
                audio[FT8_FINAL_SAMPLES as usize..].fill(0.0);
            }
            let utc = format!("{}:{}:{}", &time[..2], &time[2..4], &time[4..]);
            let config = format!(
                "{{\"t\":\"configure\",\"mode\":\"{mode}\",\"depth\":3,\"ft8_ap_on\":{},\
                 \"ap_cq_only\":{},\"ap_width_hz\":{WINDOW_HZ},\"mycall\":\"{}\",\
                 \"his_call\":\"{other}\",\"his_grid\":\"{}\",\"rxfreq\":{},\
                 \"tx_audio_offset_hz\":{TX_HZ},\"qso_progress_state\":{},\
                 \"contest_type\":\"none\",\"superfox_mode\":false,\"nfa\":{LOW_HZ},\
                 \"nfb\":{HIGH_HZ},\"utc\":\"{utc}\"}}",
                !self.ap_off,
                self.cq_only,
                self.own,
                grid.unwrap_or(""),
                self.rx_hz(),
                self.step,
            );
            (config, audio)
        });
        periods.collect()
    }
}

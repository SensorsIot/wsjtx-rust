//! One FT8 period for each message family, with messages of that family only (CL-007-09). Every
//! text stands in fixtures/transmit/ft8code-vectors.json.

#![allow(dead_code)]

use wsjt_rust_receive::MessageFamily::{self, *};
use wsjt_rust_receive::OperatingMode::Ft8;

use super::signal::{period, signal, Signal};

/// The name of the family's audio and reference, the family, and its texts.
pub const FAMILIES: [(&str, MessageFamily, &[&str]); 10] = [
    (
        "standard",
        Standard,
        &[
            "CQ DX K1ABC FN42",
            "K1ABC W9XYZ R-09",
            "W9XYZ K1ABC R FN42",
            "K1ABC W9XYZ",
            "W9XYZ K1ABC RRR",
            "W9XYZ <PJ4/K1ABC> -11",
        ],
    ),
    (
        "portable",
        Portable,
        &[
            "CQ G4ABC/P IO91",
            "G4ABC/P PA9XYZ JO22",
            "PA9XYZ G4ABC/P RR73",
        ],
    ),
    ("free-text", FreeText, &["TNX BOB 73 GL", "QRP 5W DIPOLE"]),
    (
        "dxpedition",
        Dxpedition,
        &["K1ABC RR73; W9XYZ <KH1/KH7Z> -08"],
    ),
    (
        "field-day",
        FieldDay,
        &[
            "W9XYZ K1ABC 16D NB",
            "K1ABC W9XYZ R 17B EMA",
            "PJ4/K1ABC W9XYZ 6A WI",
        ],
    ),
    (
        "telemetry",
        Telemetry,
        &["123456789ABCDEF012", "7FFFFFFFFFFFFFFFFF"],
    ),
    ("wspr", Wspr, &["K1ABC FN42 37", "PJ4/K1ABC 37"]),
    (
        "rtty-roundup",
        RttyRoundup,
        &["K1ABC W9XYZ R 589 MA", "W9XYZ G8ABC 529 7999"],
    ),
    (
        "nonstandard",
        Nonstandard,
        &[
            "CQ KH1/KH7Z",
            "<W9XYZ> PJ4/K1ABC RRR",
            "YW18FIFA <W9XYZ> RRR",
            "<KA1ABC> YW18FIFA RR73",
            "<W9XYZ> YW18FIFA",
        ],
    ),
    (
        "eu-vhf",
        EuVhf,
        &[
            "<PA9XYZ> <G4ABC/P> 570123 IO91NP",
            "<HB9BLA> <K1ABC> R 590003 FN42AX",
        ],
    ),
];

/// Where the signal of text n of a family stands.
pub fn hz(n: usize) -> f64 {
    400.0 + 300.0 * n as f64
}

/// The audio of the period of these texts.
pub fn audio(texts: &[&str]) -> Vec<f32> {
    let signals = texts.iter().enumerate();
    let signals: Vec<Signal> = signals.map(|(n, text)| signal(text, hz(n))).collect();
    period(Ft8, &signals, 950)
}

/// The call of jt9 in an empty folder, the WAV file two folders above.
pub fn call(name: &str) -> String {
    format!("jt9.exe -8 -a . -t . ../../families/{name}/261214_120000.wav")
}

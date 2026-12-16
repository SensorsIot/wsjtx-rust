//! The texts that one station is likely to send another (Protocol.md 3.5.10 and 3.5.11;
//! lib/ft8/ft8_a7.f90 and lib/qra/q65/q65_set_list.f90).

/// The number of the texts of [`likely_text`].
pub const LIKELY_TEXTS: usize = 206;

/// The number of the likely text that is a CQ.
pub const CQ_TEXT: usize = 5;

/// The number of the first likely text with a report.
const FIRST_REPORT: usize = 7;

/// WSJT-X's test for a standard callsign among the likely texts; it lets more through than the
/// packer.
pub fn is_plain_callsign(callsign: &str) -> bool {
    let bytes = callsign.as_bytes();
    let Some(digit) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let count = |bytes: &[u8], is: fn(&u8) -> bool| bytes.iter().filter(|c| is(c)).count();
    let before = &bytes[..digit];
    (1..=2).contains(&digit)
        && count(before, u8::is_ascii_uppercase) > 0
        && count(before, u8::is_ascii_digit) < digit
        && count(&bytes[digit + 1..], u8::is_ascii_uppercase) <= 3
}

/// The same without a suffix /R or /P, which a standard message carries too.
pub fn is_plain_or_portable(callsign: &str) -> bool {
    is_plain_callsign(without_portable(callsign).unwrap_or(callsign))
}

/// The callsign before its suffix /R or /P.
pub fn without_portable(callsign: &str) -> Option<&str> {
    let before = callsign
        .strip_suffix("/R")
        .or_else(|| callsign.strip_suffix("/P"));
    before.filter(|before| before.len() > 1)
}

/// A station that sends and the one it sends to.
#[derive(Debug, Clone, Copy)]
pub struct Pair<'a> {
    /// The callsign it sends to, or CQ.
    pub to: &'a str,
    /// Whether that is sent without angle brackets.
    pub to_plain: bool,
    /// Its own callsign.
    pub from: &'a str,
    /// Whether that is sent without angle brackets.
    pub from_plain: bool,
    /// Its grid locator; empty without one.
    pub grid: &'a str,
}

/// The likely text of a number from 1 to [`LIKELY_TEXTS`].
pub fn likely_text(number: usize, pair: &Pair<'_>) -> String {
    let &Pair { to, from, grid, .. } = pair;
    // Nobody's callsign: a CQ has none of the other texts.
    let plain_to = if to == "CQ" { "QU1RK" } else { to };
    let plain = format!("{plain_to} {from}");
    let first_hashed = format!("<{to}> {from}");
    let second_hashed = format!("{to} <{from}>");
    let names = if !pair.to_plain {
        match number {
            2..=4 => second_hashed,
            CQ_TEXT => plain,
            _ => first_hashed,
        }
    } else if !pair.from_plain {
        match number {
            1..=4 | 6 => first_hashed,
            CQ_TEXT => plain,
            _ => second_hashed,
        }
    } else {
        plain
    };
    match number {
        1 => names,
        2 => format!("{names} RRR"),
        3 => format!("{names} RR73"),
        4 => format!("{names} 73"),
        CQ_TEXT if pair.from_plain => format!("CQ {from} {grid}"),
        CQ_TEXT => format!("CQ {from}"),
        6 if pair.from_plain => format!("{names} {grid}"),
        6 => names,
        _ => {
            let roger = if (number - FIRST_REPORT) % 2 == 1 {
                "R"
            } else {
                ""
            };
            format!("{names} {roger}{:+03}", report_of(number).unwrap_or(0))
        }
    }
}

/// The report of a likely text, where it has one.
pub fn report_of(number: usize) -> Option<i32> {
    const LOWEST_REPORT: i32 = -50;
    let place = number.checked_sub(FIRST_REPORT)?;
    Some(LOWEST_REPORT + (place / 2) as i32)
}

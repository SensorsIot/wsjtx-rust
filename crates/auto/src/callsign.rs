//! The callsign with which Auto works.

/// A standard callsign: the standard call of Protocol.md 1.3.1, with or without /R or /P, as the
/// QSO's messages take it ('CL-039-05').
pub(crate) fn is_standard_callsign(text: &str) -> bool {
    let text = text
        .strip_suffix("/R")
        .or_else(|| text.strip_suffix("/P"))
        .unwrap_or(text);
    let bytes = text.as_bytes();
    if !(3..=6).contains(&bytes.len()) || bytes[0] == b'Q' {
        return false;
    }
    let Some(area) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let (before, after) = (&bytes[..area], &bytes[area + 1..]);
    (1..=2).contains(&area)
        && before
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before.iter().any(u8::is_ascii_uppercase)
        && (1..=3).contains(&after.len())
        && after.iter().all(u8::is_ascii_uppercase)
}

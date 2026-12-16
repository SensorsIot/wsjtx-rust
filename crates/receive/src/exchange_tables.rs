//! The tables of the contest exchanges (Protocol.md 1.2). An entry's number counts from 1.

/// The ARRL and RAC sections of the Field Day messages.
pub const SECTIONS: [&str; 86] = [
    "AB", "AK", "AL", "AR", "AZ", "BC", "CO", "CT", "DE", "EB", "EMA", "ENY", "EPA", "EWA", "GA",
    "GH", "IA", "ID", "IL", "IN", "KS", "KY", "LA", "LAX", "NS", "MB", "MDC", "ME", "MI", "MN",
    "MO", "MS", "MT", "NC", "ND", "NE", "NFL", "NH", "NL", "NLI", "NM", "NNJ", "NNY", "TER", "NTX",
    "NV", "OH", "OK", "ONE", "ONN", "ONS", "OR", "ORG", "PAC", "PR", "QC", "RI", "SB", "SC", "SCV",
    "SD", "SDG", "SF", "SFL", "SJV", "SK", "SNJ", "STX", "SV", "TN", "UT", "VA", "VI", "VT", "WCF",
    "WI", "WMA", "WNY", "WPA", "WTX", "WV", "WWA", "WY", "DX", "PE", "NB",
];

/// The states, provinces and other names of the RTTY Roundup; X01 to X99 follow them.
const NAMED_MULTIPLIERS: [&str; 72] = [
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS",
    "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY",
    "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV",
    "WI", "WY", "NB", "NS", "QC", "ON", "MB", "SK", "AB", "BC", "NWT", "NF", "LB", "NU", "YT",
    "PEI", "DC", "DR", "FR", "GD", "GR", "OV", "ZH", "ZL",
];

const NUMBERED_MULTIPLIERS: usize = 99;

/// The section of a number.
pub fn section(number: u32) -> Option<&'static str> {
    let index = (number as usize).checked_sub(1)?;
    SECTIONS.get(index).copied()
}

/// The number of a section.
pub fn section_number(name: &str) -> Option<u32> {
    let index = SECTIONS.iter().position(|&section| section == name)?;
    Some(index as u32 + 1)
}

/// The multiplier of a number.
pub fn multiplier(number: u32) -> Option<String> {
    let index = (number as usize).checked_sub(1)?;
    if let Some(&name) = NAMED_MULTIPLIERS.get(index) {
        return Some(name.to_string());
    }
    let numbered = index + 1 - NAMED_MULTIPLIERS.len();
    (numbered <= NUMBERED_MULTIPLIERS).then(|| format!("X{numbered:02}"))
}

/// The number of a multiplier.
pub fn multiplier_number(name: &str) -> Option<u32> {
    let all = (NAMED_MULTIPLIERS.len() + NUMBERED_MULTIPLIERS) as u32;
    (1..=all).find(|&number| multiplier(number).as_deref() == Some(name))
}

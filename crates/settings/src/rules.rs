//! The rules of the values of ShackSettings, each giving the path of the first value outside
//! its rule (SettingsRefused::field).

use std::collections::HashSet;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::OnceLock;

use crate::audio::audio_endpoint_naming;
use crate::contest::{Contest, ContestKeys, KeptContestKeys};
use crate::neighbours::{audio_drive, log_limits, protocol_values, BandLevel, BandPower};
use crate::strategy::{
    builtin_operating_strategies, strategy_limits, AutoKeys, CQDirectiveList, DXCCEntityEntry,
    DXCCEntityEntryKind, DXCCEntityList, HighlightClass, HighlightEntry, LeaveMode,
    OperatingStrategy, OperatingStrategyBands, RankingKeys, RegionKind, USStateFilter, WindowKind,
    WorkedSince,
};
use crate::values::{
    CabrilloHeader, CatPlace, DisplaySettings, LoTWStationLocation, RadioChoice, RadioKind,
    StationRecord, StationUIPlace, UDPTarget, WantedEntry, WorkingFrequency, SERIAL_RATES,
};

/// The most characters of LoTWStationLocation::callsign.
const LOTW_CALLSIGN_MAX: usize = 32;

/// The path of the first value outside its rule.
pub(crate) type Check = Result<(), String>;

/// `Err(path)` unless `ok`.
pub(crate) fn rule(ok: bool, path: impl FnOnce() -> String) -> Check {
    if ok {
        Ok(())
    } else {
        Err(path())
    }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}.{name}")
    }
}

fn member(prefix: &str, name: &str, index: usize) -> String {
    format!("{}[{}]", join(prefix, name), index + 1)
}

/// The bands of ADIF 3.1.8 with their limits in Hz.
const ADIF_BANDS: &[(&str, i64, i64)] = &[
    ("2190m", 135_700, 137_800),
    ("630m", 472_000, 479_000),
    ("560m", 501_000, 504_000),
    ("160m", 1_800_000, 2_000_000),
    ("80m", 3_500_000, 4_000_000),
    ("60m", 5_060_000, 5_450_000),
    ("40m", 7_000_000, 7_300_000),
    ("30m", 10_100_000, 10_150_000),
    ("20m", 14_000_000, 14_350_000),
    ("17m", 18_068_000, 18_168_000),
    ("15m", 21_000_000, 21_450_000),
    ("12m", 24_890_000, 24_990_000),
    ("10m", 28_000_000, 29_700_000),
    ("8m", 40_000_000, 45_000_000),
    ("6m", 50_000_000, 54_000_000),
    ("5m", 54_000_001, 69_900_000),
    ("4m", 70_000_000, 71_000_000),
    ("2m", 144_000_000, 148_000_000),
    ("1.25m", 222_000_000, 225_000_000),
    ("70cm", 420_000_000, 450_000_000),
    ("33cm", 902_000_000, 928_000_000),
    ("23cm", 1_240_000_000, 1_300_000_000),
    ("13cm", 2_300_000_000, 2_450_000_000),
    ("9cm", 3_300_000_000, 3_500_000_000),
    ("6cm", 5_650_000_000, 5_925_000_000),
    ("3cm", 10_000_000_000, 10_500_000_000),
    ("1.25cm", 24_000_000_000, 24_250_000_000),
    ("6mm", 47_000_000_000, 47_200_000_000),
    ("4mm", 75_500_000_000, 81_000_000_000),
    ("2.5mm", 119_980_000_000, 123_000_000_000),
    ("2mm", 134_000_000_000, 149_000_000_000),
    ("1mm", 241_000_000_000, 250_000_000_000),
    ("submm", 300_000_000_000, 7_500_000_000_000),
];

/// A band name of ADIF 3.1.8 in lower case.
pub(crate) fn is_adif_band(band: &str) -> bool {
    ADIF_BANDS.iter().any(|(name, _, _)| *name == band)
}

fn band_limits(band: &str) -> Option<(i64, i64)> {
    ADIF_BANDS
        .iter()
        .find(|(name, _, _)| *name == band)
        .map(|&(_, low, high)| (low, high))
}

const US_STATES: &[&str] = &[
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS",
    "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY",
    "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV",
    "WI", "WY", "DC",
];

fn all_of(text: &str, allowed: impl Fn(char) -> bool) -> bool {
    text.chars().all(allowed)
}

fn callsign_char(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == '/'
}

/// callsign: empty, or 3 to 12 characters of A to Z, 0 to 9 and "/" with a letter and a digit.
pub(crate) fn callsign_ok(text: &str) -> bool {
    text.is_empty()
        || ((3..=12).contains(&text.len())
            && all_of(text, callsign_char)
            && text.chars().any(|c| c.is_ascii_uppercase())
            && text.chars().any(|c| c.is_ascii_digit()))
}

/// gridLocator: empty, or a Maidenhead locator of 4, 6 or 8 characters in capitals.
pub(crate) fn grid_ok(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let b = text.as_bytes();
    if ![4, 6, 8].contains(&b.len()) {
        return false;
    }
    b.iter().enumerate().all(|(i, &c)| match i {
        0 | 1 => (b'A'..=b'R').contains(&c),
        4 | 5 => (b'A'..=b'X').contains(&c),
        _ => c.is_ascii_digit(),
    })
}

/// operatorCallsign: 3 to 13 characters of A to Z, 0 to 9 and "/" with a digit.
pub(crate) fn operator_callsign_ok(text: &str) -> bool {
    (3..=13).contains(&text.len())
        && all_of(text, callsign_char)
        && text.chars().any(|c| c.is_ascii_digit())
}

fn printable(c: char) -> bool {
    (' '..='~').contains(&c)
}

/// qsoComment: one line of 1 to fieldCharactersMax printable ASCII characters without < and >.
pub(crate) fn qso_comment_ok(text: &str) -> bool {
    (1..=log_limits::FIELD_CHARACTERS_MAX).contains(&text.len())
        && all_of(text, |c| printable(c) && c != '<' && c != '>')
}

/// A name of OperatingStrategy: 1 to nameMax printable ASCII characters, no space at its ends.
pub(crate) fn strategy_name_ok(name: &str) -> bool {
    (1..=strategy_limits::NAME_MAX).contains(&name.len())
        && all_of(name, printable)
        && !name.starts_with(' ')
        && !name.ends_with(' ')
}

/// A word of CQDirectiveList: 1 to 8 characters of A to Z and 0 to 9.
pub(crate) fn cq_word_ok(word: &str) -> bool {
    (1..=8).contains(&word.len()) && all_of(word, |c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// A pattern of WantedEntry: 1 to 13 characters of A to Z, 0 to 9, "/", "*", "?", a letter
/// among them.
pub(crate) fn wanted_pattern_ok(pattern: &str) -> bool {
    (1..=13).contains(&pattern.len())
        && all_of(pattern, |c| callsign_char(c) || c == '*' || c == '?')
        && pattern.chars().any(|c| c.is_ascii_uppercase())
}

/// An IPv4 address in dotted decimal form.
pub(crate) fn ipv4_ok(text: &str) -> bool {
    text.parse::<Ipv4Addr>().is_ok()
}

/// A CatPlace within its rule: its port COMn with n from 1 to 256 ('CL-044-22'), its rate one of
/// SERIAL_RATES ('CL-044-15').
pub(crate) fn cat_place(place: &CatPlace, prefix: &str) -> Check {
    let number = place
        .serial_port
        .strip_prefix("COM")
        .filter(|digits| !digits.starts_with('0') && all_of(digits, |c| c.is_ascii_digit()))
        .and_then(|digits| digits.parse::<i64>().ok());
    rule(number.is_some_and(|n| (1..=256).contains(&n)), || {
        join(prefix, "serialPort")
    })?;
    rule(SERIAL_RATES.contains(&place.serial_rate), || {
        join(prefix, "serialRate")
    })
}

fn host_name_ok(text: &str) -> bool {
    (1..=253).contains(&text.len())
        && all_of(text, |c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
}

/// A host as pskSpotsBroker's: a host name, an IPv4 address or an IPv6 address in brackets.
fn host_ok(text: &str) -> bool {
    if let Some(inner) = text.strip_prefix('[') {
        return inner
            .strip_suffix(']')
            .is_some_and(|a| a.parse::<Ipv6Addr>().is_ok());
    }
    ipv4_ok(text) || host_name_ok(text)
}

fn port_ok(text: &str) -> bool {
    !text.is_empty()
        && all_of(text, |c| c.is_ascii_digit())
        && text.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p))
}

/// A host, optionally followed by ":" and a port from 1 to 65535.
pub(crate) fn host_port_ok(text: &str) -> bool {
    let (host, port) = split_port(text);
    host_ok(host) && port.is_none_or(port_ok)
}

fn split_port(text: &str) -> (&str, Option<&str>) {
    if text.starts_with('[') {
        match text.find(']') {
            Some(end) => match text[end + 1..].strip_prefix(':') {
                Some(port) => (&text[..=end], Some(port)),
                None if end + 1 == text.len() => (text, None),
                None => (text, Some("")),
            },
            None => (text, None),
        }
    } else {
        match text.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (text, None),
        }
    }
}

/// webBind: an IPv4 address or an IPv6 address in brackets, ":" and a port.
pub(crate) fn web_bind_ok(text: &str) -> bool {
    let (host, port) = split_port(text);
    let host_ok = ipv4_ok(host)
        || host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .is_some_and(|a| a.parse::<Ipv6Addr>().is_ok());
    host_ok && port.is_some_and(port_ok)
}

/// webOrigin: "http://" or "https://", a host, optionally ":" and a port, and nothing after.
pub(crate) fn web_origin_ok(text: &str) -> bool {
    let rest = text
        .strip_prefix("http://")
        .or_else(|| text.strip_prefix("https://"));
    rest.is_some_and(host_port_ok)
}

/// foxVerificationURL: an absolute URL beginning with "http://" or "https://" and a host.
pub(crate) fn url_ok(text: &str) -> bool {
    let rest = text
        .strip_prefix("http://")
        .or_else(|| text.strip_prefix("https://"));
    let Some(rest) = rest else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    let (host, port) = split_port(authority);
    !host.is_empty() && host_ok(host) && port.is_none_or(port_ok)
}

/// A day from 1930 to 2099, written YYYY-MM-DD.
pub(crate) fn date_ok(text: &str) -> bool {
    date_like(text) && (1930..=2099).contains(&digits(&text[0..4]).unwrap_or(0))
}

/// A day written YYYY-MM-DD.
pub(crate) fn date_like(text: &str) -> bool {
    let b = text.as_bytes();
    if !text.is_ascii() || b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (
        digits(&text[0..4]),
        digits(&text[5..7]),
        digits(&text[8..10]),
    ) else {
        return false;
    };
    (1..=12).contains(&month) && day >= 1 && day <= month_days(year, month)
}

fn month_days(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A moment written YYYY-MM-DDTHH:MM:SSZ.
pub(crate) fn moment_ok(text: &str) -> bool {
    let b = text.as_bytes();
    if !text.is_ascii()
        || b.len() != 20
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return false;
    }
    let two = |at: usize| digits(&text[at..at + 2]);
    let date_ok = match (digits(&text[..4]), two(5), two(8)) {
        (Some(year), Some(month), Some(day)) => {
            b[4] == b'-'
                && b[7] == b'-'
                && (1..=12).contains(&month)
                && day >= 1
                && day <= month_days(year, month)
        }
        _ => false,
    };
    date_ok
        && two(11).is_some_and(|h| h < 24)
        && two(14).is_some_and(|m| m < 60)
        && two(17).is_some_and(|s| s < 60)
}

fn digits(text: &str) -> Option<u32> {
    if text.bytes().all(|c| c.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// settingsDirectory: an absolute path of a directory as the PC's operating system takes it.
pub(crate) fn settings_directory_ok(path: &str) -> bool {
    !path.is_empty() && std::path::Path::new(path).is_absolute()
}

/// A station letter, A to F.
pub(crate) fn letter_ok(text: &str) -> bool {
    matches!(text, "A" | "B" | "C" | "D" | "E" | "F")
}

pub(crate) fn display_settings(d: &DisplaySettings, prefix: &str) -> Check {
    rule(zero_db_ok(d.zero_db), || join(prefix, "zeroDb"))?;
    rule(gain_db_ok(d.gain_db), || join(prefix, "gainDb"))?;
    rule(speed_ok(d.speed), || join(prefix, "speed"))?;
    rule(signal_height_ok(d.signal_height_px), || {
        join(prefix, "signalHeightPx")
    })
}

pub(crate) fn zero_db_ok(db: i64) -> bool {
    (-30..=30).contains(&db)
}

pub(crate) fn gain_db_ok(db: i64) -> bool {
    (10..=80).contains(&db)
}

pub(crate) fn signal_height_ok(px: Option<i64>) -> bool {
    px.is_none_or(|h| h >= 1)
}

pub(crate) fn repetition_limit_ok(limit: i64) -> bool {
    (1..=99).contains(&limit)
}

pub(crate) fn super_fox_tolerance_ok(tolerance: i64) -> bool {
    (1..=100).contains(&tolerance)
}

pub(crate) fn flex_register_port_ok(port: Option<i64>) -> bool {
    port.is_none_or(|p| (1..=65535).contains(&p))
}

/// speed: from 0.5 to 8.0, a multiple of speedStep.
pub(crate) fn speed_ok(speed: f64) -> bool {
    let steps = speed / crate::neighbours::display_levels::SPEED_STEP;
    (0.5..=8.0).contains(&speed) && (steps - steps.round()).abs() < 1e-9
}

/// RadioChoice's form: a model, and at least one slice, one over CAT.
pub(crate) fn radio_choice(radio: &RadioChoice, prefix: &str) -> Check {
    rule(!radio.model.is_empty(), || join(prefix, "model"))?;
    let slices_ok = match radio.kind {
        RadioKind::Cat => radio.slices_offered == 1,
        RadioKind::FlexRadio => radio.slices_offered >= 1,
    };
    rule(slices_ok, || join(prefix, "slicesOffered"))
}

/// stationUIPlaces: each letter A to F, at most one for a letter, the first member outside
/// named at its stationLetter; so at most six.
pub(crate) fn station_ui_places(places: &[StationUIPlace], name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, place) in places.iter().enumerate() {
        let ok = letter_ok(&place.station_letter) && seen.insert(place.station_letter.as_str());
        rule(ok, || format!("{}.stationLetter", member("", name, i)))?;
    }
    Ok(())
}

/// CQ words, ShackSettings' or a contest's: each a word of CQDirectiveList, each once, at
/// most cqDirectivesMax.
pub(crate) fn cq_words(words: &[String], path: &str) -> Check {
    rule(words.len() <= strategy_limits::CQ_DIRECTIVES_MAX, || {
        path.to_owned()
    })?;
    let mut seen = HashSet::new();
    for (i, word) in words.iter().enumerate() {
        rule(cq_word_ok(word) && seen.insert(word.as_str()), || {
            member("", path, i)
        })?;
    }
    Ok(())
}

pub(crate) fn cabrillo_header(header: &CabrilloHeader, prefix: &str) -> Check {
    let values: [(&str, &Option<String>); 14] = [
        ("location", &header.location),
        ("contestName", &header.contest_name),
        ("headerCallsign", &header.header_callsign),
        ("categoryOperator", &header.category_operator),
        ("categoryTransmitter", &header.category_transmitter),
        ("categoryPower", &header.category_power),
        ("categoryAssisted", &header.category_assisted),
        ("categoryBand", &header.category_band),
        ("claimedScore", &header.claimed_score),
        ("operators", &header.operators),
        ("club", &header.club),
        ("operatorName", &header.operator_name),
        ("address1", &header.address1),
        ("address2", &header.address2),
    ];
    for (name, value) in values {
        let ok = value
            .as_deref()
            .is_none_or(|v| !v.is_empty() && !v.contains(['\n', '\r']));
        rule(ok, || join(prefix, name))?;
    }
    Ok(())
}

pub(crate) fn band_levels(levels: &[BandLevel], name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, level) in levels.iter().enumerate() {
        let ok = is_adif_band(&level.band) && seen.insert(level.band.as_str());
        rule(ok, || format!("{}.band", member("", name, i)))?;
        rule(level_ok(level.drive_db), || {
            format!("{}.driveDb", member("", name, i))
        })?;
    }
    Ok(())
}

pub(crate) fn level_ok(db: i64) -> bool {
    (audio_drive::LEVEL_MIN_DB..=audio_drive::LEVEL_MAX_DB).contains(&db)
}

pub(crate) fn band_powers(powers: &[BandPower], name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, power) in powers.iter().enumerate() {
        let ok = is_adif_band(&power.band) && seen.insert(power.band.as_str());
        rule(ok, || format!("{}.band", member("", name, i)))?;
        rule((1..=100).contains(&power.power_pct), || {
            format!("{}.powerPct", member("", name, i))
        })?;
    }
    Ok(())
}

/// An id of an AudioEndpoint the settings name: 1 to maxTextBytes bytes.
pub(crate) fn endpoint_id_ok(id: &str) -> bool {
    (1..=audio_endpoint_naming::MAX_TEXT_BYTES).contains(&id.len())
}

pub(crate) fn udp_targets(targets: &[UDPTarget], name: &str) -> Check {
    rule(targets.len() <= protocol_values::UDP_TARGETS_MAX, || {
        name.to_owned()
    })?;
    for (i, target) in targets.iter().enumerate() {
        let at = member("", name, i);
        let address = &target.address;
        let address_ok =
            ipv4_ok(address) || address.parse::<Ipv6Addr>().is_ok() || host_name_ok(address);
        rule(address_ok, || format!("{at}.address"))?;
        rule((0..=65534).contains(&target.port), || format!("{at}.port"))?;
        each_once(&target.messages, &at, "messages")?;
        rule((0..=255).contains(&target.multicast_ttl), || {
            format!("{at}.multicastTtl")
        })?;
        let interface_ok = target.multicast_interface.as_deref().is_none_or(|i| {
            ipv4_ok(i)
                || (all_of(i, |c| c.is_ascii_digit()) && i.parse::<u64>().is_ok_and(|n| n >= 1))
        });
        rule(interface_ok, || format!("{at}.multicastInterface"))?;
    }
    Ok(())
}

pub(crate) fn lotw_station_locations(locations: &[LoTWStationLocation], name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, location) in locations.iter().enumerate() {
        let at = member("", name, i);
        let callsign = &location.callsign;
        let callsign_ok = (1..=LOTW_CALLSIGN_MAX).contains(&callsign.len())
            && all_of(callsign, callsign_char)
            && seen.insert(callsign);
        rule(callsign_ok, || format!("{at}.callsign"))?;
        rule(!location.name.is_empty(), || format!("{at}.name"))?;
    }
    Ok(())
}

pub(crate) fn working_frequency(row: &WorkingFrequency, prefix: &str) -> Check {
    let limits = band_limits(&row.band);
    rule(limits.is_some(), || join(prefix, "band"))?;
    let (low, high) = limits.unwrap_or((0, 0));
    rule((low..=high).contains(&row.dial_frequency_hz), || {
        join(prefix, "dialFrequency")
    })
}

/// The key of a working frequency: FT8 20m 14074000.
pub(crate) fn frequency_key(row: &WorkingFrequency) -> String {
    let mode = match row.operating_mode {
        crate::values::OperatingMode::Ft8 => "FT8",
        crate::values::OperatingMode::Ft4 => "FT4",
    };
    format!("{mode} {} {}", row.band, row.dial_frequency_hz)
}

pub(crate) fn wanted_entry(entry: &WantedEntry, prefix: &str) -> Check {
    rule(wanted_pattern_ok(&entry.pattern), || {
        join(prefix, "pattern")
    })
}

fn bands(bands: &OperatingStrategyBands, prefix: &str) -> Check {
    let name = join(prefix, "bands");
    rule(
        !bands.bands.is_empty() && bands.bands.len() <= strategy_limits::BANDS_MAX,
        || name.clone(),
    )?;
    let mut seen = HashSet::new();
    for (i, band) in bands.bands.iter().enumerate() {
        rule(is_adif_band(band) && seen.insert(band.as_str()), || {
            member(prefix, "bands", i)
        })?;
    }
    Ok(())
}

fn dxcc_entries(entries: &[DXCCEntityEntry], prefix: &str, name: &str) -> Check {
    rule(entries.len() <= strategy_limits::DXCC_ENTITIES_MAX, || {
        join(prefix, name)
    })?;
    for (i, entry) in entries.iter().enumerate() {
        let at = member(prefix, name, i);
        let value_ok = match entry.kind {
            DXCCEntityEntryKind::Prefix => {
                (1..=13).contains(&entry.value.len()) && all_of(&entry.value, callsign_char)
            }
            DXCCEntityEntryKind::DxccEntity => (1..=64).contains(&entry.value.chars().count()),
        };
        rule(value_ok, || format!("{at}.value"))?;
        if let Some(b) = &entry.bands {
            bands(b, &format!("{at}.bands"))?;
        }
    }
    Ok(())
}

fn dxcc_list(list: &DXCCEntityList, prefix: &str) -> Check {
    dxcc_entries(&list.included, prefix, "included")?;
    dxcc_entries(&list.excluded, prefix, "excluded")
}

fn states(filter: &USStateFilter, prefix: &str) -> Check {
    for (name, list) in [
        ("included", &filter.included),
        ("excluded", &filter.excluded),
    ] {
        let mut seen = HashSet::new();
        for (i, state) in list.iter().enumerate() {
            let ok = US_STATES.contains(&state.as_str()) && seen.insert(state.as_str());
            rule(ok, || member(prefix, name, i))?;
        }
    }
    Ok(())
}

fn cq_directives(list: &CQDirectiveList, prefix: &str) -> Check {
    for (name, words) in [("included", &list.included), ("excluded", &list.excluded)] {
        rule(words.len() <= strategy_limits::CQ_DIRECTIVES_MAX, || {
            join(prefix, name)
        })?;
        let mut seen = HashSet::new();
        for (i, word) in words.iter().enumerate() {
            rule(cq_word_ok(word) && seen.insert(word.as_str()), || {
                member(prefix, name, i)
            })?;
        }
    }
    Ok(())
}

fn each_once<T: Eq + std::hash::Hash>(items: &[T], prefix: &str, name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, item) in items.iter().enumerate() {
        rule(seen.insert(item), || member(prefix, name, i))?;
    }
    Ok(())
}

/// RankingKeys under an operating strategy (`of_contest` false) or a contest.
pub(crate) fn ranking_keys(keys: &RankingKeys, prefix: &str, of_contest: bool) -> Check {
    if let Some(b) = &keys.bands {
        bands(b, &join(prefix, "bands"))?;
    }
    if of_contest {
        rule(keys.skip_worked.is_none(), || join(prefix, "skipWorked"))?;
        rule(keys.worked_before_thing.is_empty(), || {
            join(prefix, "workedBeforeThing")
        })?;
        rule(keys.worked_before_scope.is_none(), || {
            join(prefix, "workedBeforeScope")
        })?;
        rule(keys.worked_before_basis.is_none(), || {
            join(prefix, "workedBeforeBasis")
        })?;
        rule(keys.region.is_none(), || join(prefix, "region"))?;
        rule(keys.region_continents.is_empty(), || {
            join(prefix, "regionContinents")
        })?;
        rule(keys.minimum_snr_db.is_none(), || {
            join(prefix, "minimumSnrDb")
        })?;
        rule(keys.worked_since.is_none(), || join(prefix, "workedSince"))?;
        rule(keys.treat73_as_cq.is_none(), || join(prefix, "treat73AsCQ"))?;
    } else {
        rule(keys.skip_worked.is_some(), || join(prefix, "skipWorked"))?;
        each_once(&keys.worked_before_thing, prefix, "workedBeforeThing")?;
        rule(keys.worked_before_scope.is_some(), || {
            join(prefix, "workedBeforeScope")
        })?;
        rule(keys.worked_before_basis.is_some(), || {
            join(prefix, "workedBeforeBasis")
        })?;
        rule(keys.region.is_some(), || join(prefix, "region"))?;
        let selected = keys.region == Some(RegionKind::Selected);
        rule(keys.region_continents.is_empty() != selected, || {
            join(prefix, "regionContinents")
        })?;
        each_once(&keys.region_continents, prefix, "regionContinents")?;
        let snr_ok = keys.minimum_snr_db.is_some_and(|s| (-50..=49).contains(&s));
        rule(snr_ok, || join(prefix, "minimumSnrDb"))?;
        let since = keys.worked_since.as_ref();
        rule(since.is_some(), || join(prefix, "workedSince"))?;
        if let Some(since) = since {
            worked_since(since, &join(prefix, "workedSince"))?;
        }
        rule(keys.treat73_as_cq.is_some(), || join(prefix, "treat73AsCQ"))?;
    }
    dxcc_list(&keys.dxcc_entities, &join(prefix, "dxccEntities"))?;
    states(&keys.states, &join(prefix, "states"))?;
    cq_directives(&keys.cq_directives, &join(prefix, "cqDirectives"))?;
    if of_contest {
        rule(keys.order.is_empty(), || join(prefix, "order"))?;
    } else {
        rule(keys.order.len() <= strategy_limits::ORDER_MAX, || {
            join(prefix, "order")
        })?;
        each_once(&keys.order, prefix, "order")?;
    }
    Ok(())
}

/// WorkedSince: firstDate and lastDate present exactly with fromTo, then days from 1930 to 2099,
/// lastDate not before firstDate.
fn worked_since(since: &WorkedSince, at: &str) -> Check {
    if since.kind != WindowKind::FromTo {
        rule(since.first_date.is_none(), || format!("{at}.firstDate"))?;
        return rule(since.last_date.is_none(), || format!("{at}.lastDate"));
    }
    let first = since.first_date.as_deref().filter(|d| date_ok(d));
    rule(first.is_some(), || format!("{at}.firstDate"))?;
    let last_ok = since
        .last_date
        .as_deref()
        .is_some_and(|d| date_ok(d) && Some(d) >= first);
    rule(last_ok, || format!("{at}.lastDate"))
}

pub(crate) fn auto_keys(keys: &AutoKeys, prefix: &str) -> Check {
    let present = |value: Option<i64>, wanted: bool, low: i64, high: i64| match value {
        Some(v) => wanted && (low..=high).contains(&v),
        None => !wanted,
    };
    let calls = keys.leave_mode == LeaveMode::Calls;
    rule(present(keys.leave_calls, calls, 1, 20), || {
        join(prefix, "leaveCalls")
    })?;
    let heard_low = keys.leave_calls.unwrap_or(1);
    rule(
        present(keys.leave_calls_heard, calls, heard_low, 40),
        || join(prefix, "leaveCallsHeard"),
    )?;
    let until = keys.leave_mode == LeaveMode::UntilLogged;
    rule(present(keys.gone_minutes, until, 1, 60), || {
        join(prefix, "goneMinutes")
    })?;
    let contest = keys.leave_mode == LeaveMode::Contest;
    rule(present(keys.tx_changes, contest, 1, 20), || {
        join(prefix, "txChanges")
    })?;
    rule((0..=20).contains(&keys.move_every_heard), || {
        join(prefix, "moveEveryHeard")
    })?;
    rule((0..=20).contains(&keys.move_every_not_heard), || {
        join(prefix, "moveEveryNotHeard")
    })?;
    rule((0..=20).contains(&keys.move_every_no_reports), || {
        join(prefix, "moveEveryNoReports")
    })?;
    rule((1..=20).contains(&keys.cq_wait_periods), || {
        join(prefix, "cqWaitPeriods")
    })?;
    rule((1..=120).contains(&keys.retry_minutes), || {
        join(prefix, "retryMinutes")
    })?;
    rule((0..=40).contains(&keys.cq_quiet_periods), || {
        join(prefix, "cqQuietPeriods")
    })?;
    rule((1..=99).contains(&keys.cq_calls), || {
        join(prefix, "cqCalls")
    })
}

/// The highlights of an operating strategy (`of_contest` false) or a contest: each HighlightClass
/// of its kind exactly once.
fn highlights(entries: &[HighlightEntry], prefix: &str, of_contest: bool) -> Check {
    let classes = builtin_operating_strategies::HIGHLIGHTS.len() + usize::from(of_contest);
    rule(entries.len() >= classes, || join(prefix, "highlights"))?;
    let mut seen = HashSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let class = entry.highlight_class;
        let class_ok = of_contest || class != HighlightClass::NewMultiplier;
        rule(class_ok && seen.insert(class), || {
            format!("{}.highlightClass", member(prefix, "highlights", i))
        })?;
        rule(highlight_ok(&entry.background), || {
            format!("{}.background", member(prefix, "highlights", i))
        })?;
    }
    Ok(())
}

/// HighlightEntry::background: "#" and six characters of 0 to 9 and a to f.
fn highlight_ok(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        digits.len() == 6 && all_of(digits, |c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    })
}

/// An OperatingStrategy held to its rules, its name by `name_ok`.
pub(crate) fn operating_strategy(
    strategy: &OperatingStrategy,
    prefix: &str,
    name_ok: impl FnOnce(&str) -> bool,
) -> Check {
    rule(name_ok(&strategy.name), || join(prefix, "name"))?;
    ranking_keys(&strategy.ranking_keys, &join(prefix, "rankingKeys"), false)?;
    auto_keys(&strategy.auto_keys, &join(prefix, "autoKeys"))?;
    highlights(&strategy.highlights, prefix, false)
}

pub(crate) fn builtin_name_of(name: &str) -> Option<&'static str> {
    builtin_names()
        .iter()
        .map(String::as_str)
        .find(|b| b.eq_ignore_ascii_case(name))
}

/// The names of the built-ins, in their order.
pub(crate) fn builtin_names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let builtins = builtin_operating_strategies();
        builtins.into_iter().map(|b| b.name).collect()
    })
}

fn contest_id_ok(id: &str) -> bool {
    (1..=strategy_limits::NAME_MAX).contains(&id.len())
        && all_of(id, |c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
        })
}

/// ADIF 3.1.6's enumeration Contest ID without its import-only values, one value a line, as
/// adif.org.uk/316/ADIF_316.htm gives it.
const ADIF_CONTEST_IDS: &str = include_str!("../data/adif-3.1.6-contest-ids.txt");

/// A value of ADIF's Contest ID enumeration, letter case aside, as ADIF compares enumeration
/// values.
pub(crate) fn is_adif_contest_id(id: &str) -> bool {
    ADIF_CONTEST_IDS
        .lines()
        .any(|value| value.eq_ignore_ascii_case(id))
}

/// A Contest held to its rules, `name_free` whether no contest before it in its file has its
/// name.
pub(crate) fn contest(
    contest: &Contest,
    prefix: &str,
    name_free: impl FnOnce(&str) -> bool,
) -> Check {
    rule(contest_id_ok(&contest.id), || join(prefix, "id"))?;
    let adif_ok = contest
        .adif_contest_id
        .as_deref()
        .is_none_or(is_adif_contest_id);
    rule(adif_ok, || join(prefix, "adifContestId"))?;
    let name_ok = strategy_name_ok(&contest.name)
        && builtin_name_of(&contest.name).is_none()
        && name_free(&contest.name);
    rule(name_ok, || join(prefix, "name"))?;
    cq_words(&contest.cq_words, &join(prefix, "cqWords"))?;
    let bands_ok = !contest.bands.is_empty() && contest.bands.len() <= strategy_limits::BANDS_MAX;
    rule(bands_ok, || join(prefix, "bands"))?;
    let mut seen = HashSet::new();
    for (i, band) in contest.bands.iter().enumerate() {
        rule(is_adif_band(band) && seen.insert(band.as_str()), || {
            member(prefix, "bands", i)
        })?;
    }
    ranking_keys(&contest.ranking_keys, &join(prefix, "rankingKeys"), true)?;
    auto_keys(&contest.auto_keys, &join(prefix, "autoKeys"))?;
    highlights(&contest.highlights, prefix, true)
}

/// The contests of a ContestFile, in its order, each alone and against those before it.
pub(crate) fn contest_file(contests: &[Contest], name: &str) -> Check {
    rule(!contests.is_empty(), || name.to_owned())?;
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    for (i, c) in contests.iter().enumerate() {
        let at = member("", name, i);
        rule(contest_id_ok(&c.id), || format!("{at}.id"))?;
        rule(ids.insert(c.id.clone()), || format!("{at}.id"))?;
        contest(c, &at, |name| names.insert(name.to_ascii_lowercase()))?;
    }
    Ok(())
}

pub(crate) fn contest_keys(keys: &ContestKeys, prefix: &str) -> Check {
    ranking_keys(&keys.ranking_keys, &join(prefix, "rankingKeys"), true)?;
    auto_keys(&keys.auto_keys, &join(prefix, "autoKeys"))?;
    highlights(&keys.highlights, prefix, true)
}

pub(crate) fn kept_contest_keys(kept: &[KeptContestKeys], name: &str) -> Check {
    let mut seen = HashSet::new();
    for (i, k) in kept.iter().enumerate() {
        let at = member("", name, i);
        rule(
            contest_id_ok(&k.contest_id) && seen.insert(k.contest_id.as_str()),
            || format!("{at}.contestId"),
        )?;
        contest_keys(&k.keys, &format!("{at}.keys"))?;
    }
    Ok(())
}

/// A StationRecord held to its rules, its letter `key` where one is given.
pub(crate) fn station_record(record: &StationRecord, prefix: &str, key: Option<&str>) -> Check {
    let letter_matches = key.is_none_or(|k| record.station_letter == k);
    rule(letter_ok(&record.station_letter) && letter_matches, || {
        join(prefix, "stationLetter")
    })?;
    let band_ok = record.band.as_deref().is_none_or(is_adif_band);
    rule(band_ok, || join(prefix, "band"))?;
    operating_strategy(
        &record.selected_strategy,
        &join(prefix, "selectedStrategy"),
        strategy_name_ok,
    )?;
    rule(record.rx_offset_hz.is_none_or(|o| o >= 0), || {
        join(prefix, "rxOffset")
    })?;
    rule(record.tx_offset_hz.is_none_or(|o| o >= 0), || {
        join(prefix, "txOffset")
    })
}

pub(crate) fn station_records(records: &[StationRecord], name: &str) -> Check {
    rule(records.len() <= 6, || name.to_owned())?;
    let mut seen = HashSet::new();
    for (i, record) in records.iter().enumerate() {
        let at = member("", name, i);
        station_record(record, &at, None)?;
        rule(seen.insert(record.station_letter.as_str()), || {
            format!("{at}.stationLetter")
        })?;
    }
    Ok(())
}

/// shackId: seven lower-case hexadecimal digits.
pub(crate) fn shack_id_ok(id: &str) -> bool {
    id.len() == 7 && all_of(id, |c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

#[cfg(test)]
mod tests;

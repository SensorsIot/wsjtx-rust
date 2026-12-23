//! WsjtRustSettings: the CountryFile, the DXCCEntity of a callsign, and the items of
//! countryFilePort.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::json::{self, Json};
use crate::values::Continent;

/// WsjtRustSettings::CountryFile.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryFile {
    /// dxccEntities.
    pub dxcc_entities: Vec<DXCCEntity>,
    /// entries.
    pub entries: Vec<CountryFileEntry>,
}

impl CountryFile {
    /// bundledVersion.
    pub const BUNDLED_VERSION: &str = "VER20250115";
}

/// WsjtRustSettings::CountryFileEntry.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryFileEntry {
    /// key.
    pub key: String,
    /// exact.
    pub exact: bool,
    /// dxccEntity.
    pub dxcc_entity: DXCCEntity,
    /// cqZone.
    pub cq_zone: Option<i64>,
    /// ituZone.
    pub itu_zone: Option<i64>,
    /// continent.
    pub continent: Option<Continent>,
    /// latitude.
    pub latitude_deg: Option<f64>,
    /// longitude.
    pub longitude_deg: Option<f64>,
}

/// WsjtRustSettings::DXCCEntity.
#[derive(Debug, Clone, PartialEq)]
pub struct DXCCEntity {
    /// name.
    pub name: String,
    /// shownName.
    pub shown_name: String,
    /// primaryPrefix.
    pub primary_prefix: String,
    /// continent.
    pub continent: Continent,
    /// cqZone.
    pub cq_zone: i64,
    /// ituZone.
    pub itu_zone: i64,
    /// latitude.
    pub latitude_deg: f64,
    /// longitude.
    pub longitude_deg: f64,
    /// dxccNumber.
    pub dxcc_number: Option<i64>,
}

/// WsjtRustSettings::CountryFileSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountryFileSource {
    /// bundled.
    Bundled,
    /// fetched.
    Fetched,
}

/// WsjtRustSettings::CountryFileStatus.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CountryFileStatus {
    /// source.
    pub source: CountryFileSource,
    /// version.
    pub version: Option<String>,
    /// dxccEntityCount.
    pub dxcc_entity_count: i64,
    /// dxccEntityNames.
    pub dxcc_entity_names: Vec<String>,
}

/// WsjtRustSettings::DXCCEntityOf.
pub fn dxcc_entity_of(of_callsign: &str, country_file: &CountryFile) -> Option<DXCCEntity> {
    let callsign = of_callsign.trim().to_ascii_uppercase();
    if callsign.is_empty()
        || !callsign.is_ascii()
        || callsign.ends_with("/MM")
        || callsign.ends_with("/AM")
    {
        return None;
    }
    let prefix = effective_prefix(&callsign);
    let find = |key: &str| country_file.entries.iter().find(|e| e.key == key);
    let mut deciding = None;
    if prefix != callsign {
        deciding = find(&callsign).filter(|e| e.exact);
    }
    if deciding.is_none() {
        deciding = (1..=prefix.len()).rev().find_map(|len| {
            let text = &prefix[..len];
            find(text).filter(|e| !e.exact || text == callsign)
        });
    }
    let entry = deciding?;
    let mut entity = entry.dxcc_entity.clone();
    if callsign.starts_with("KG4") && callsign.len() != 3 && callsign.len() != 5 {
        if let Some(k) = country_file
            .dxcc_entities
            .iter()
            .find(|e| e.primary_prefix == "K")
        {
            entity = k.clone();
        }
    }
    if let Some(cq) = entry.cq_zone {
        entity.cq_zone = cq;
    }
    if let Some(itu) = entry.itu_zone {
        entity.itu_zone = itu;
    }
    if let Some(continent) = entry.continent {
        entity.continent = continent;
    }
    if let Some(latitude) = entry.latitude_deg {
        entity.latitude_deg = latitude;
    }
    if let Some(longitude) = entry.longitude_deg {
        entity.longitude_deg = longitude;
    }
    Some(entity)
}

/// The effective prefix of a callsign taken in capitals ('CL-055-03', step 3).
fn effective_prefix(callsign: &str) -> &str {
    const SUFFIXES: &[&str] = &[
        "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
    ];
    let mut rest = callsign;
    while let Some((left, suffix)) = rest.rsplit_once('/') {
        let digit = suffix.len() == 1 && suffix.as_bytes()[0].is_ascii_digit();
        if digit || SUFFIXES.contains(&suffix) {
            rest = left;
        } else {
            break;
        }
    }
    match rest.split_once('/') {
        Some((left, right)) if left.len() <= right.len() => left,
        Some((_, right)) => right,
        None => rest,
    }
}

/// WsjtRustSettings::NearestDXCCEntity, the point in degrees, positive north and east.
pub fn nearest_dxcc_entity(
    latitude_deg: f64,
    longitude_deg: f64,
    country_file: &CountryFile,
) -> DXCCEntity {
    let mut best: Option<(f64, &DXCCEntity)> = None;
    for entity in &country_file.dxcc_entities {
        let d = central_angle(
            latitude_deg,
            longitude_deg,
            entity.latitude_deg,
            entity.longitude_deg,
        );
        if best.map_or(true, |(nearest, _)| d < nearest) {
            best = Some((d, entity));
        }
    }
    best.map(|(_, e)| e.clone())
        .unwrap_or_else(|| country_file.dxcc_entities[0].clone())
}

/// The great-circle angle between two points in degrees, in radians.
fn central_angle(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * a.sqrt().min(1.0).asin()
}

/// The shown name of a DXCCEntity ('CL-055-03').
pub(crate) fn shown_name(name: &str, wae_only: bool) -> String {
    const SHORT: &[(&str, &str)] = &[
        ("Islands", "Is."),
        ("Island", "Is."),
        ("North ", "N. "),
        ("Northern ", "N. "),
        ("South ", "S. "),
        ("East ", "E. "),
        ("Eastern ", "E. "),
        ("West ", "W. "),
        ("Western ", "W. "),
        ("Central ", "C. "),
        (" and ", " & "),
        ("Republic", "Rep."),
        ("United States of America", "U.S.A."),
        ("United States", "U.S.A."),
        ("Fed. Rep. of ", ""),
        ("French ", "Fr."),
        ("Asiatic", "AS"),
        ("European", "EU"),
        ("African", "AF"),
    ];
    const WAE: &[(&str, &str)] = &[
        ("Bear Is.", "Svalbard"),
        ("Shetland Is.", "Scotland"),
        ("AF Italy", "Italy"),
        ("Sicily", "Italy"),
        ("Vienna Intl Ctr", "Austria"),
        ("AF Turkey", "Turkey"),
        ("EU Turkey", "Turkey"),
    ];
    let mut shown = name.to_owned();
    for (from, to) in SHORT {
        shown = shown.replace(from, to);
    }
    if wae_only {
        for (from, to) in WAE {
            shown = shown.replace(from, to);
        }
    }
    shown
}

/// The ADIF number of each DXCCEntity name (DXCCEntityNumbers).
pub(crate) fn dxcc_entity_numbers() -> &'static [(String, i64)] {
    static TABLE: OnceLock<Vec<(String, i64)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let text = include_str!("../../../docs/sysml/settings/dxcc-entity-numbers.json");
        let Some(Json::Array(items)) = json::parse(text) else {
            return Vec::new();
        };
        items
            .into_iter()
            .filter_map(|item| {
                let Json::Object(members) = item else {
                    return None;
                };
                let name = members.iter().find_map(|(k, v)| match (k.as_str(), v) {
                    ("name", Json::String(s)) => Some(s.clone()),
                    _ => None,
                })?;
                let number = members.iter().find_map(|(k, v)| match (k.as_str(), v) {
                    ("dxccNumber", Json::Number(n)) => n.parse().ok(),
                    _ => None,
                })?;
                Some((name, number))
            })
            .collect()
    })
}

fn dxcc_number_of(name: &str) -> Option<i64> {
    dxcc_entity_numbers()
        .iter()
        .find(|(n, _)| n == name)
        .map(|&(_, number)| number)
}

/// The text of the CountryFile the shack ships.
pub(crate) const BUNDLED_TEXT: &str = include_str!("../data/cty.dat");

/// The CountryFile the shack ships, read.
pub(crate) fn bundled_country_file() -> &'static CountryFile {
    static FILE: OnceLock<CountryFile> = OnceLock::new();
    FILE.get_or_init(|| {
        read_country_file(BUNDLED_TEXT)
            .unwrap_or_else(|line| panic!("the bundled CountryFile does not read: line {line}"))
    })
}

/// The version of a CountryFile: its exact entry of VER and eight digits.
pub(crate) fn version_of(file: &CountryFile) -> Option<String> {
    file.entries
        .iter()
        .find(|e| {
            e.exact
                && e.key.len() == 11
                && e.key.starts_with("VER")
                && e.key[3..].bytes().all(|b| b.is_ascii_digit())
        })
        .map(|e| e.key.clone())
}

/// countryFileStatus of a CountryFile in use.
pub(crate) fn status_of(file: &CountryFile, source: CountryFileSource) -> CountryFileStatus {
    CountryFileStatus {
        source,
        version: version_of(file),
        dxcc_entity_count: file.dxcc_entities.len() as i64,
        dxcc_entity_names: file.dxcc_entities.iter().map(|e| e.name.clone()).collect(),
    }
}

/// A text read as a CountryFile ('CL-055-03'); else the line of the first faulty
/// DXCCEntity, counted from 1.
pub(crate) fn read_country_file(text: &str) -> Result<CountryFile, usize> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut file = CountryFile {
        dxcc_entities: Vec::new(),
        entries: Vec::new(),
    };
    let mut keys = HashSet::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].matches(':').count() < 7 {
            at += 1;
            continue;
        }
        let entity_line = at + 1;
        let mut joined = String::new();
        let mut closed = false;
        let mut next = at + 1;
        while next < lines.len() {
            let line = lines[next].trim_end();
            joined.push_str(line);
            next += 1;
            if line.ends_with(';') {
                closed = true;
                break;
            }
        }
        if !closed {
            return Err(entity_line);
        }
        let entity = read_entity(lines[at]).ok_or(entity_line)?;
        let body = joined.strip_suffix(';').unwrap_or(&joined);
        for item in body.split(',') {
            let Some(entry) = read_entry(item, &entity).ok_or(entity_line)? else {
                continue;
            };
            if keys.insert(entry.key.clone()) {
                file.entries.push(entry);
            }
        }
        file.dxcc_entities.push(entity);
        at = next;
    }
    if file.dxcc_entities.is_empty() {
        return Err(1);
    }
    Ok(file)
}

fn whole_in(text: &str, high: i64) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n| (0..=high).contains(n))
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let digits = text.bytes().any(|b| b.is_ascii_digit());
    let allowed = text
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'+' | b'-'));
    if !digits || !allowed {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn continent(text: &str) -> Option<Continent> {
    Some(match text.trim() {
        "AF" => Continent::Af,
        "AN" => Continent::An,
        "AS" => Continent::As,
        "EU" => Continent::Eu,
        "NA" => Continent::Na,
        "OC" => Continent::Oc,
        "SA" => Continent::Sa,
        _ => return None,
    })
}

fn read_entity(line: &str) -> Option<DXCCEntity> {
    let fields: Vec<&str> = line.split(':').map(str::trim).take(8).collect();
    let name = fields[0];
    let cq_zone = whole_in(fields[1], 40)?;
    let itu_zone = whole_in(fields[2], 90)?;
    let continent = continent(fields[3])?;
    let latitude_deg = number(fields[4])?;
    let longitude_deg = -number(fields[5])?;
    number(fields[6])?;
    let (prefix, wae_only) = match fields[7].strip_prefix('*') {
        Some(p) => (p, true),
        None => (fields[7], false),
    };
    if prefix.is_empty() {
        return None;
    }
    let shown_name = shown_name(name, wae_only);
    if !(1..=40).contains(&shown_name.len())
        || !shown_name.bytes().all(|b| (0x20..0x7f).contains(&b))
    {
        return None;
    }
    Some(DXCCEntity {
        name: name.to_owned(),
        shown_name,
        primary_prefix: prefix.to_owned(),
        continent,
        cq_zone,
        itu_zone,
        latitude_deg,
        longitude_deg,
        dxcc_number: dxcc_number_of(name),
    })
}

/// One entry; `Some(None)` for an entry with an empty key, `None` for a faulty one.
fn read_entry(item: &str, entity: &DXCCEntity) -> Option<Option<CountryFileEntry>> {
    let item = item.trim();
    let (exact, item) = match item.strip_prefix('=') {
        Some(rest) => (true, rest),
        None => (false, item),
    };
    let key_end = item.find(['(', '[', '<', '{', '~']).unwrap_or(item.len());
    let key = item[..key_end].trim();
    if key.is_empty() {
        return Some(None);
    }
    let inside = |open: char, close: char| -> Option<&str> {
        let start = item.find(open)? + open.len_utf8();
        let rest = &item[start..];
        Some(rest.find(close).map_or(rest, |end| &rest[..end]))
    };
    let cq_zone = match inside('(', ')') {
        Some(text) => Some(whole_in(text, 40)?),
        None => None,
    };
    let itu_zone = match inside('[', ']') {
        Some(text) => Some(whole_in(text, 90)?),
        None => None,
    };
    let (latitude_deg, longitude_deg) = match inside('<', '>') {
        Some(text) => {
            let (lat, lon) = text.split_once('/')?;
            (Some(number(lat)?), Some(-number(lon)?))
        }
        None => (None, None),
    };
    let continent = match inside('{', '}') {
        Some(text) => Some(continent(text)?),
        None => None,
    };
    if let Some(text) = inside('~', '~') {
        number(text)?;
    }
    Some(Some(CountryFileEntry {
        key: key.to_ascii_uppercase(),
        exact,
        dxcc_entity: entity.clone(),
        cq_zone,
        itu_zone,
        continent,
        latitude_deg,
        longitude_deg,
    }))
}

/// The identity of one CountryFileQuery, by which its CountryFileDownload names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CountryFileQueryId(pub u64);

/// WsjtRustSettings::CountryFileQuery.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CountryFileQuery {
    /// The query's identity.
    pub query: CountryFileQueryId,
    /// sourceUrl.
    pub source_url: String,
    /// answerMaxSeconds.
    pub answer_max_seconds: i64,
}

impl CountryFileQuery {
    /// sourceUrl.
    pub const SOURCE_URL: &str = "http://www.country-files.com/bigcty/cty.dat";
    /// answerMaxSeconds.
    pub const ANSWER_MAX_SECONDS: i64 = 20;
}

/// WsjtRustSettings::CountryFileDownload.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CountryFileDownload {
    /// query.
    pub query: CountryFileQueryId,
    /// status.
    pub status: Option<i64>,
    /// body.
    pub body: Option<AnswerBody>,
}

#[cfg(test)]
mod tests;

/// WsjtRustSettings::AnswerBody: its bytes in their order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnswerBody {
    /// bytes.
    pub bytes: Vec<u8>,
}

//! DXCCEntityOf and NearestDXCCEntity over the CountryFile in use ('CL-055-03').

use std::collections::HashMap;

use crate::geo::{distance_km, Point};
use crate::settings::{CountryFile, CountryFileEntry, DXCCEntity};

/// The endings step 3 of 'CL-055-03' takes off the effective prefix.
const DROPPED_ENDINGS: [&str; 13] = [
    "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
];

/// The CountryFile with its entries looked up by key.
pub(crate) struct CountryIndex<'a> {
    file: &'a CountryFile,
    by_key: HashMap<String, &'a CountryFileEntry>,
}

impl<'a> CountryIndex<'a> {
    pub(crate) fn new(file: &'a CountryFile) -> Self {
        let mut by_key = HashMap::new();
        for entry in &file.entries {
            by_key
                .entry(entry.key.to_ascii_uppercase())
                .or_insert(entry);
        }
        Self { file, by_key }
    }

    /// DXCCEntityOf: the DXCCEntity of a callsign, with what its deciding entry says in its
    /// place for the zones, the continent and the position.
    pub(crate) fn entity_of(&self, callsign: &str) -> Option<DXCCEntity> {
        let call = callsign.trim().to_ascii_uppercase();
        if call.is_empty() || !call.is_ascii() || call.ends_with("/MM") || call.ends_with("/AM") {
            return None;
        }
        let prefix = effective_prefix(&call);
        let mut deciding = None;
        if prefix != call {
            if let Some(entry) = self.by_key.get(&call).filter(|e| e.exact) {
                deciding = Some(*entry);
            }
        }
        if deciding.is_none() {
            let mut end = prefix.len();
            while end > 0 {
                if let Some(entry) = prefix
                    .get(..end)
                    .and_then(|text| self.by_key.get(text).filter(|e| !e.exact || text == call))
                {
                    deciding = Some(*entry);
                    break;
                }
                end -= 1;
            }
        }
        let entry = deciding?;
        let base = if call.starts_with("KG4") && call.len() != 3 && call.len() != 5 {
            self.file
                .dxcc_entities
                .iter()
                .find(|e| e.primary_prefix == "K")
                .unwrap_or(&entry.dxcc_entity)
        } else {
            &entry.dxcc_entity
        };
        let mut entity = base.clone();
        if let Some(z) = entry.cq_zone {
            entity.cq_zone = z;
        }
        if let Some(z) = entry.itu_zone {
            entity.itu_zone = z;
        }
        if let Some(c) = entry.continent {
            entity.continent = c;
        }
        if let Some(lat) = entry.latitude_deg {
            entity.latitude_deg = lat;
        }
        if let Some(lon) = entry.longitude_deg {
            entity.longitude_deg = lon;
        }
        Some(entity)
    }

    /// NearestDXCCEntity: of two equally near, the first in the file.
    pub(crate) fn nearest(&self, point: Point) -> Option<&'a DXCCEntity> {
        let mut best: Option<(&DXCCEntity, f64)> = None;
        for entity in &self.file.dxcc_entities {
            let d = distance_km(point, position(entity));
            if best.map_or(true, |(_, b)| d < b) {
                best = Some((entity, d));
            }
        }
        best.map(|(e, _)| e)
    }
}

/// The position of a DXCCEntity.
pub(crate) fn position(entity: &DXCCEntity) -> Point {
    Point {
        lat_deg: entity.latitude_deg,
        lon_deg: entity.longitude_deg,
    }
}

/// Step 3 of 'CL-055-03'.
fn effective_prefix(call: &str) -> String {
    let mut rest = call;
    while let Some(slash) = rest.rfind('/') {
        let after = &rest[slash + 1..];
        let is_digit = after.len() == 1 && after.as_bytes()[0].is_ascii_digit();
        if is_digit || DROPPED_ENDINGS.contains(&after) {
            rest = &rest[..slash];
        } else {
            break;
        }
    }
    match rest.split_once('/') {
        Some((left, right)) if left.len() <= right.len() => left.to_string(),
        Some((_, right)) => right.to_string(),
        None => rest.to_string(),
    }
}

#[cfg(test)]
mod tests;

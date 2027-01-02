//! DXCCEntityOf and NearestDXCCEntity over the CountryFile in use ('CL-055-03').

use std::collections::HashMap;
use std::sync::Arc;

use crate::geo::{distance_km, Point};
use crate::settings::{CountryFile, CountryFileEntry, DXCCEntity};

/// The endings step 3 of 'CL-055-03' takes off the effective prefix.
const DROPPED_ENDINGS: [&str; 13] = [
    "A", "M", "P", "Q", "R", "QRP", "FD", "FF", "AM", "MM", "LH", "LT", "LGT",
];

/// The DXCCEntities whose OtherStations have a US state, as the CountryFile names them.
pub(crate) const US_STATE_ENTITIES: [&str; 3] = ["United States", "Alaska", "Hawaii"];

/// The US states and the District of Columbia, as a CQ names them.
const US_STATES: [&str; 51] = [
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS",
    "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY",
    "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV",
    "WI", "WY", "DC",
];

/// The CountryFile with its entries looked up by key.
pub(crate) struct CountryIndex {
    file: Arc<CountryFile>,
    /// The place of each key's first entry in the file.
    by_key: HashMap<String, usize>,
    /// The place of the first DXCCEntity with the primary prefix K.
    of_k: Option<usize>,
}

impl CountryIndex {
    pub(crate) fn new(file: &Arc<CountryFile>) -> Self {
        let mut by_key = HashMap::new();
        for (place, entry) in file.entries.iter().enumerate() {
            by_key
                .entry(entry.key.to_ascii_uppercase())
                .or_insert(place);
        }
        Self {
            file: Arc::clone(file),
            by_key,
            of_k: file
                .dxcc_entities
                .iter()
                .position(|e| e.primary_prefix == "K"),
        }
    }

    /// Whether the index is of this CountryFile.
    pub(crate) fn is_of(&self, file: &Arc<CountryFile>) -> bool {
        Arc::ptr_eq(&self.file, file)
    }

    fn entry(&self, key: &str) -> Option<&CountryFileEntry> {
        self.by_key.get(key).map(|place| &self.file.entries[*place])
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
            if let Some(entry) = self.entry(&call).filter(|e| e.exact) {
                deciding = Some(entry);
            }
        }
        if deciding.is_none() {
            let mut end = prefix.len();
            while end > 0 {
                if let Some(entry) = prefix
                    .get(..end)
                    .and_then(|text| self.entry(text).filter(|e| !e.exact || text == call))
                {
                    deciding = Some(entry);
                    break;
                }
                end -= 1;
            }
        }
        let entry = deciding?;
        let base = if call.starts_with("KG4") && call.len() != 3 && call.len() != 5 {
            self.of_k
                .map_or(&entry.dxcc_entity, |place| &self.file.dxcc_entities[place])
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

    /// Whether the word of a CQ names a country, and then whether it is that of `own`; none for a word
    /// that names none ('CL-039-39'). Some words are both a US state and a prefix, such as PA and CO:
    /// either reading may be the own country, since a CQ passed over in error is a QSO lost.
    pub(crate) fn names_own_country(&self, word: &str, own: Option<&DXCCEntity>) -> Option<bool> {
        // The file has no prefix USA. The whole word counts: by its beginning POTA were Indonesia.
        let prefix = if word == "USA" { "K" } else { word };
        let of_prefix = self.entry(prefix).filter(|e| !e.exact);
        let is_state = US_STATES.contains(&word);
        if of_prefix.is_none() && !is_state {
            return None;
        }
        Some(own.is_some_and(|own| {
            of_prefix.is_some_and(|e| e.dxcc_entity.name == own.name)
                || (is_state && US_STATE_ENTITIES.contains(&own.name.as_str()))
        }))
    }

    /// The DXCCEntities of the file that are one with this one on the ignoreList ('CL-042-02').
    fn same_on_ignore_list<'a>(
        &'a self,
        entity: &'a DXCCEntity,
    ) -> impl Iterator<Item = &'a DXCCEntity> {
        let entities = self.file.dxcc_entities.iter();
        entities.filter(move |other| match entity.dxcc_number {
            Some(_) => other.dxcc_number == entity.dxcc_number,
            None => other.name == entity.name,
        })
    }

    /// DisplayedDXCCEntity::ignoreEntry: the shortest of the shown names, so that Turkey stands on the
    /// list and not AS Turkey.
    pub(crate) fn ignore_entry<'a>(&'a self, entity: &'a DXCCEntity) -> &'a str {
        self.same_on_ignore_list(entity)
            .map(|same| same.shown_name.as_str())
            .min_by_key(|name| name.len())
            .unwrap_or(&entity.shown_name)
    }

    /// The DXCCEntity an entry of the ignoreList names by one of its shown names, in small letters or
    /// capitals; none for a callsign or a pattern.
    pub(crate) fn named_by_entry(&self, entry: &str) -> Option<&DXCCEntity> {
        let mut entities = self.file.dxcc_entities.iter();
        entities.find(|entity| entity.shown_name.eq_ignore_ascii_case(entry))
    }

    /// Whether an entry of the ignoreList names this DXCCEntity.
    pub(crate) fn is_named_by(&self, entity: &DXCCEntity, entry: &str) -> bool {
        self.same_on_ignore_list(entity)
            .any(|same| same.shown_name.eq_ignore_ascii_case(entry))
    }

    /// NearestDXCCEntity: of two equally near, the first in the file.
    pub(crate) fn nearest(&self, point: Point) -> Option<&DXCCEntity> {
        let mut best: Option<(&DXCCEntity, f64)> = None;
        for entity in &self.file.dxcc_entities {
            let d = distance_km(point, position(entity));
            if best.is_none_or(|(_, b)| d < b) {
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

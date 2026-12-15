//! WstxSettings: the CountryFile, the DXCCEntity of a callsign, and the items of
//! countryFilePort.

use crate::values::Continent;

/// WstxSettings::CountryFile.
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

/// WstxSettings::CountryFileEntry.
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

/// WstxSettings::DXCCEntity.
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

/// WstxSettings::CountryFileSource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CountryFileSource {
    /// bundled.
    Bundled,
    /// fetched.
    Fetched,
}

/// WstxSettings::CountryFileStatus.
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

/// WstxSettings::DXCCEntityOf.
pub fn dxcc_entity_of(of_callsign: &str, country_file: &CountryFile) -> Option<DXCCEntity> {
    let _ = (of_callsign, country_file);
    todo!()
}

/// WstxSettings::NearestDXCCEntity, the point in degrees, positive north and east.
pub fn nearest_dxcc_entity(
    latitude_deg: f64,
    longitude_deg: f64,
    country_file: &CountryFile,
) -> DXCCEntity {
    let _ = (latitude_deg, longitude_deg, country_file);
    todo!()
}

/// The identity of one CountryFileQuery, by which its CountryFileDownload names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CountryFileQueryId(pub u64);

/// WstxSettings::CountryFileQuery.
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

/// WstxSettings::CountryFileDownload.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CountryFileDownload {
    /// query.
    pub query: CountryFileQueryId,
    /// status.
    pub status: Option<i64>,
    /// body.
    pub body: Option<AnswerBody>,
}

/// WstxSettings::AnswerBody: its bytes in their order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnswerBody {
    /// bytes.
    pub bytes: Vec<u8>,
}

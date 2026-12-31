//! The bands of a station by the shack's working frequencies and the radio's ranges ('CL-008-11').

use wsjt_rust_settings::{
    default_frequency_kind, DefaultFrequencyKind, OperatingMode, WorkingFrequency,
};

use crate::values::{BandOffer, FrequencyRange};

/// The band a station takes up without a StationRecord that keeps one.
pub(crate) const FIRST_BAND: &str = "20m";

/// The working frequencies of an OperatingMode on a band, in their order.
fn rows_of<'a>(
    frequencies: &'a [WorkingFrequency],
    band: &'a str,
    operating_mode: OperatingMode,
) -> impl Iterator<Item = &'a WorkingFrequency> + Clone {
    frequencies
        .iter()
        .filter(move |f| f.operating_mode == operating_mode && f.band == band)
}

/// The bands of the working frequencies of an OperatingMode, each once, in their order.
fn bands_of(frequencies: &[WorkingFrequency], operating_mode: OperatingMode) -> Vec<&str> {
    let mut bands = Vec::new();
    for row in frequencies {
        if row.operating_mode == operating_mode && !bands.contains(&row.band.as_str()) {
            bands.push(row.band.as_str());
        }
    }
    bands
}

/// Whether a dial frequency in Hz is a working frequency of an OperatingMode on a band.
pub(crate) fn is_working(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
    dial_hz: f64,
) -> bool {
    rows_of(frequencies, band, operating_mode).any(|f| f.dial_frequency_hz as f64 == dial_hz)
}

/// The usual frequency of a band for an OperatingMode, as its dial frequency in Hz: the working
/// frequency WSJT-X's default list marks preferred, else the first one the operator added or altered.
pub(crate) fn usual_frequency(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
) -> Option<i64> {
    let mut rows = rows_of(frequencies, band, operating_mode);
    let own = rows.clone().find(|f| default_frequency_kind(f).is_none());
    rows.find(|f| default_frequency_kind(f) == Some(DefaultFrequencyKind::Preferred))
        .or(own)
        .map(|f| f.dial_frequency_hz)
}

/// Whether a dial frequency lies outside what the radio can be set to or transmit on.
pub(crate) fn outside_radio(
    dial_hz: i64,
    dial_range: Option<FrequencyRange>,
    tx_ranges: &[FrequencyRange],
) -> bool {
    let within = |r: &FrequencyRange| (r.low_hz..=r.high_hz).contains(&dial_hz);
    dial_range.is_some_and(|r| !within(&r))
        || (!tx_ranges.is_empty() && !tx_ranges.iter().any(within))
}

/// The dial frequencies in Hz at which a band is offered: its usual frequency first, then the
/// operator's others and, for a Hound, those of the DXpeditions, in their order.
fn dials_offered(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
    is_hound: bool,
) -> Vec<i64> {
    let usual = usual_frequency(frequencies, band, operating_mode);
    let beside = rows_of(frequencies, band, operating_mode)
        .filter(|f| match default_frequency_kind(f) {
            None => true,
            Some(DefaultFrequencyKind::DXpedition) => is_hound,
            Some(DefaultFrequencyKind::Preferred | DefaultFrequencyKind::Other) => false,
        })
        .map(|f| f.dial_frequency_hz)
        .filter(|dial| Some(*dial) != usual);
    usual.into_iter().chain(beside).collect()
}

/// bandOffers for an OperatingMode, of a station with this band and desired dial frequency.
pub(crate) fn offers(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    is_hound: bool,
    station_band: Option<&str>,
    desired_dial_hz: Option<f64>,
    dial_range: Option<FrequencyRange>,
    tx_ranges: &[FrequencyRange],
) -> Vec<BandOffer> {
    let mut offers = Vec::new();
    for band in bands_of(frequencies, operating_mode) {
        let dials = dials_offered(frequencies, band, operating_mode, is_hound).into_iter();
        offers.extend(
            dials
                .filter(|dial| !outside_radio(*dial, dial_range, tx_ranges))
                .map(|dial| BandOffer {
                    band: band.to_owned(),
                    dial_frequency_hz: dial,
                    desired: station_band == Some(band) && desired_dial_hz == Some(dial as f64),
                }),
        );
    }
    offers
}

/// The band taken up with its usual frequency: the band kept, else 20m; where that has none, the
/// first band that has one.
pub(crate) fn taken_up(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    kept: Option<&str>,
) -> Option<(String, i64)> {
    std::iter::once(kept.unwrap_or(FIRST_BAND))
        .chain(bands_of(frequencies, operating_mode))
        .find_map(|band| {
            let dial = usual_frequency(frequencies, band, operating_mode)?;
            Some((band.to_owned(), dial))
        })
}

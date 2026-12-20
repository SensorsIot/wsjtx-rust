//! The bands of a station by the shack's working frequencies and the radio's ranges ('CL-008-11').

use wstx_settings::{OperatingMode, WorkingFrequency};

use crate::values::{BandOffer, FrequencyRange};

/// The band a station takes up without a StationRecord that keeps one.
pub(crate) const FIRST_BAND: &str = "20m";

/// The dial frequency of a band for an OperatingMode, in Hz.
pub(crate) fn dial_of(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
) -> Option<i64> {
    frequencies
        .iter()
        .find(|f| f.operating_mode == operating_mode && f.band == band)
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

/// bandOffers for an OperatingMode.
pub(crate) fn offers(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    dial_range: Option<FrequencyRange>,
    tx_ranges: &[FrequencyRange],
) -> Vec<BandOffer> {
    let mut offers: Vec<BandOffer> = Vec::new();
    for f in frequencies
        .iter()
        .filter(|f| f.operating_mode == operating_mode)
    {
        if offers.iter().all(|o| o.band != f.band) {
            offers.push(BandOffer {
                band: f.band.clone(),
                outside_radio: outside_radio(f.dial_frequency_hz, dial_range, tx_ranges),
            });
        }
    }
    offers
}

/// The band taken up with the dial frequency it gives: the band kept, else 20m; one without a dial
/// frequency for the OperatingMode gives the first band offered.
pub(crate) fn taken_up(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    kept: Option<&str>,
) -> Option<(String, i64)> {
    let band = kept.unwrap_or(FIRST_BAND);
    dial_of(frequencies, band, operating_mode)
        .map(|dial| (band.to_owned(), dial))
        .or_else(|| {
            frequencies
                .iter()
                .find(|f| f.operating_mode == operating_mode)
                .map(|f| (f.band.clone(), f.dial_frequency_hz))
        })
}

#[cfg(test)]
mod tests;

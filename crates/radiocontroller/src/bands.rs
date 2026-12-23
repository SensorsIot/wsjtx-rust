//! The bands of a station by the shack's working frequencies and the radio's ranges ('CL-008-11').

use wsjt_rust_settings::{OperatingMode, WorkingFrequency};

use crate::values::{BandOffer, FrequencyRange};

/// The band a station takes up without a StationRecord that keeps one.
pub(crate) const FIRST_BAND: &str = "20m";

/// The FT8 and FT4 rows of WSJT-X's default_frequency_list (models/FrequencyList.cpp) marked
/// preferred, by OperatingMode and dial frequency in Hz.
const PREFERRED: &[(OperatingMode, i64)] = {
    use OperatingMode::{Ft4, Ft8};
    &[
        (Ft8, 1_840_000),
        (Ft8, 3_573_000),
        (Ft4, 3_575_000),
        (Ft8, 5_357_000),
        (Ft4, 5_357_000),
        (Ft8, 7_074_000),
        (Ft4, 7_047_500),
        (Ft8, 10_136_000),
        (Ft4, 10_140_000),
        (Ft8, 14_074_000),
        (Ft4, 14_080_000),
        (Ft8, 18_100_000),
        (Ft4, 18_104_000),
        (Ft8, 21_074_000),
        (Ft4, 21_140_000),
        (Ft8, 24_915_000),
        (Ft4, 24_919_000),
        (Ft8, 28_074_000),
        (Ft4, 28_180_000),
        (Ft8, 50_313_000),
        (Ft4, 50_318_000),
        (Ft8, 70_154_000),
        (Ft4, 144_170_000),
        (Ft8, 144_174_000),
        (Ft8, 222_174_000),
        (Ft8, 432_174_000),
        (Ft8, 1_296_174_000),
    ]
};

/// Whether WSJT-X's default working frequencies mark this working frequency preferred.
fn preferred(f: &WorkingFrequency) -> bool {
    PREFERRED.contains(&(f.operating_mode, f.dial_frequency_hz))
}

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

/// Whether a dial frequency in Hz is a working frequency of an OperatingMode on a band.
pub(crate) fn is_working(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
    dial_hz: f64,
) -> bool {
    rows_of(frequencies, band, operating_mode).any(|f| f.dial_frequency_hz as f64 == dial_hz)
}

/// The dial frequency of a band for an OperatingMode, in Hz: of the working frequencies of that
/// OperatingMode on that band, the one marked preferred, else the first.
pub(crate) fn dial_of(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
) -> Option<i64> {
    let mut rows = rows_of(frequencies, band, operating_mode);
    let first = rows.clone().next()?;
    Some(
        rows.find(|f| preferred(f))
            .unwrap_or(first)
            .dial_frequency_hz,
    )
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

/// bandOffers for an OperatingMode, of a station with this band and desired dial frequency.
pub(crate) fn offers(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    station_band: Option<&str>,
    desired_dial_hz: Option<f64>,
    dial_range: Option<FrequencyRange>,
    tx_ranges: &[FrequencyRange],
) -> Vec<BandOffer> {
    let mut offers: Vec<BandOffer> = Vec::new();
    for first in frequencies
        .iter()
        .filter(|f| f.operating_mode == operating_mode)
    {
        let band = first.band.as_str();
        if offers.iter().any(|o| o.band == band) {
            continue;
        }
        let own = dial_of(frequencies, band, operating_mode);
        let others = rows_of(frequencies, band, operating_mode)
            .map(|f| f.dial_frequency_hz)
            .filter(|dial| Some(*dial) != own);
        offers.extend(own.into_iter().chain(others).map(|dial| BandOffer {
            band: band.to_owned(),
            dial_frequency_hz: dial,
            outside_radio: outside_radio(dial, dial_range, tx_ranges),
            desired: station_band == Some(band) && desired_dial_hz == Some(dial as f64),
        }));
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
            let first = frequencies
                .iter()
                .find(|f| f.operating_mode == operating_mode)?;
            let dial = dial_of(frequencies, &first.band, operating_mode)?;
            Some((first.band.clone(), dial))
        })
}

#[cfg(test)]
mod tests;

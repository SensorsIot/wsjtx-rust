//! The bands of an OwnStation by the shack's working frequencies and the radio's ranges
//! ('CL-008-11').

use wsjt_rust_settings::{
    amateur_band_at, default_frequency_kind, DefaultFrequencyKind, OperatingMode, WorkingFrequency,
};
use wsjt_rust_transmit::tx_offset_range;

use crate::port::ChooseBand;
use crate::values::{BandOffer, BandRefusal, FrequencyRange};

/// The band an OwnStation takes up without a StationRecord that keeps one.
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

/// Whether a DialFrequency in Hz is a working frequency of an OperatingMode on a band.
pub(crate) fn is_working(
    frequencies: &[WorkingFrequency],
    band: &str,
    operating_mode: OperatingMode,
    dial_hz: f64,
) -> bool {
    rows_of(frequencies, band, operating_mode).any(|f| f.dial_frequency_hz as f64 == dial_hz)
}

/// The UsualFrequency of a band for an OperatingMode, as its DialFrequency in Hz: the working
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

/// How far above its DialFrequency the OwnStation can send, in Hz: at the highest Tx offset, in the
/// OperatingMode with the widest signal.
fn highest_sent_hz() -> f64 {
    let widths = OperatingMode::ALL.map(|mode| mode.properties().bandwidth_hz);
    tx_offset_range::MAXIMUM_HZ as f64 + widths.into_iter().fold(0.0, f64::max)
}

/// The amateur band of a DialFrequency in Hz that can be chosen: a working frequency of the
/// OperatingMode, or one from which all the OwnStation can send stays inside the band.
fn band_of_dial(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    dial_hz: i64,
) -> Option<&'static str> {
    let (band, upper_hz) = amateur_band_at(dial_hz)?;
    let is_inside = dial_hz as f64 + highest_sent_hz() <= upper_hz as f64;
    (is_inside || is_working(frequencies, band, operating_mode, dial_hz as f64)).then_some(band)
}

/// The band and the DialFrequency in Hz that a ChooseBand selects for an OperatingMode.
pub(crate) fn chosen(
    frequencies: &[WorkingFrequency],
    operating_mode: OperatingMode,
    choose_band: ChooseBand,
) -> Result<(String, i64), BandRefusal> {
    let ChooseBand {
        band: named,
        dial_frequency_hz,
    } = choose_band;
    if let Some(dial) = dial_frequency_hz {
        return band_of_dial(frequencies, operating_mode, dial)
            .filter(|band| named.is_none_or(|named| named == *band))
            .map(|band| (band.to_owned(), dial))
            .ok_or(BandRefusal::OutsideBand);
    }
    named
        .and_then(|band| {
            let dial = usual_frequency(frequencies, &band, operating_mode)?;
            Some((band, dial))
        })
        .ok_or(BandRefusal::NoWorkingFrequency)
}

/// Whether a DialFrequency lies outside what the radio can be set to or transmit on.
pub(crate) fn outside_radio(
    dial_hz: i64,
    dial_range: Option<FrequencyRange>,
    tx_ranges: &[FrequencyRange],
) -> bool {
    let within = |r: &FrequencyRange| (r.low_hz..=r.high_hz).contains(&dial_hz);
    dial_range.is_some_and(|r| !within(&r))
        || (!tx_ranges.is_empty() && !tx_ranges.iter().any(within))
}

/// The DialFrequencies in Hz at which a band is offered: its UsualFrequency first, then the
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

/// bandOffers for an OperatingMode, of an OwnStation with this band and desired DialFrequency.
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

/// The band taken up with its UsualFrequency: the band kept, else 20m; where that has none, the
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

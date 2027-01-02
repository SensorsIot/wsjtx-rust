//! WSJT-X azdist uses the Clarke 1866 ellipsoid and grid2deg fills a missing subsquare
//! with "mm". Here the spherical distance to the centre of the reported four-character
//! square gives OtherStations in that square the same target for ranking and contest points.
//! Ranking can use the shack's subsquare as origin, while contest points use its square.

use crate::types::QSOValueOrder;

/// The kilometres of one mile, as in WSJT-X azdist before rounding.
const KM_PER_MILE: f64 = 1.609_344;

/// A position in degrees, latitude positive north, longitude positive east.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Point {
    pub lat_deg: f64,
    pub lon_deg: f64,
}

/// The first four characters of a grid locator in capitals, when they form a square.
pub(crate) fn grid4(text: &str) -> Option<String> {
    let upper = text.trim().to_ascii_uppercase();
    let bytes = upper.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    let field = |b: u8| (b'A'..=b'R').contains(&b);
    if field(bytes[0]) && field(bytes[1]) && bytes[2].is_ascii_digit() && bytes[3].is_ascii_digit()
    {
        Some(upper[..4].to_string())
    } else {
        None
    }
}

/// The centre of the first four characters of a grid locator.
pub(crate) fn square_centre(text: &str) -> Option<Point> {
    let g = grid4(text)?;
    let b = g.as_bytes();
    let lon = f64::from(b[0] - b'A') * 20.0 - 180.0 + f64::from(b[2] - b'0') * 2.0 + 1.0;
    let lat = f64::from(b[1] - b'A') * 10.0 - 90.0 + f64::from(b[3] - b'0') + 0.5;
    Some(Point {
        lat_deg: lat,
        lon_deg: lon,
    })
}

/// The centre of a whole grid locator: of its subsquare when it has six valid characters,
/// else of its square.
pub(crate) fn locator_centre(text: &str) -> Option<Point> {
    let square = square_centre(text)?;
    let upper = text.trim().to_ascii_uppercase();
    let b = upper.as_bytes();
    if b.len() >= 6 && (b'A'..=b'X').contains(&b[4]) && (b'A'..=b'X').contains(&b[5]) {
        let lon = square.lon_deg - 1.0 + f64::from(b[4] - b'A') * (2.0 / 24.0) + 1.0 / 24.0;
        let lat = square.lat_deg - 0.5 + f64::from(b[5] - b'A') * (1.0 / 24.0) + 0.5 / 24.0;
        return Some(Point {
            lat_deg: lat,
            lon_deg: lon,
        });
    }
    Some(square)
}

/// The central angle between two points, in degrees.
pub(crate) fn angle_deg(a: Point, b: Point) -> f64 {
    let (p1, p2) = (a.lat_deg.to_radians(), b.lat_deg.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon_deg - a.lon_deg).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    (2.0 * h.sqrt().min(1.0).asin()).to_degrees()
}

/// The great-circle distance between two points, in kilometres, not rounded.
pub(crate) fn distance_km(a: Point, b: Point) -> f64 {
    angle_deg(a, b).to_radians() * f64::from(QSOValueOrder::EARTH_RADIUS_KM)
}

/// The whole steps of `step_km` within a distance in kilometres before rounding.
pub(crate) fn whole_steps(km: f64, step_km: f64) -> u32 {
    // The values are parts of a great circle's length: from 0 to well below u32::MAX.
    (km / step_km).floor().clamp(0.0, f64::from(u32::MAX)) as u32
}

/// The initial bearing from a to b, clockwise from true north, in whole degrees 0 to 359.
pub(crate) fn azimuth_deg(a: Point, b: Point) -> u32 {
    let (p1, p2) = (a.lat_deg.to_radians(), b.lat_deg.to_radians());
    let dl = (b.lon_deg - a.lon_deg).to_radians();
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    let deg = y.atan2(x).to_degrees().rem_euclid(360.0);
    round_half_up(deg) % 360
}

/// A distance in kilometres rounded to the nearest, a half up.
pub(crate) fn whole_km(km: f64) -> u32 {
    round_half_up(km)
}

/// A distance in kilometres, before rounding, as whole miles rounded to the nearest.
pub(crate) fn whole_miles(km: f64) -> u32 {
    round_half_up(km / KM_PER_MILE)
}

/// A non-negative value below a great circle's length rounded to the nearest, a half up.
fn round_half_up(x: f64) -> u32 {
    // The values are distances and angles of the earth: from 0 to well below u32::MAX.
    (x + 0.5).floor().clamp(0.0, f64::from(u32::MAX)) as u32
}

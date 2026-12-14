use super::*;

#[test]
fn grid4_takes_the_square_in_capitals() {
    assert_eq!(grid4("jn47pk").as_deref(), Some("JN47"));
    assert_eq!(grid4("FN42").as_deref(), Some("FN42"));
    assert_eq!(grid4("SN42"), None);
    assert_eq!(grid4("FN4"), None);
    assert_eq!(grid4("RR73").as_deref(), Some("RR73"));
}

#[test]
fn square_centre_is_the_middle_of_the_square() {
    let p = square_centre("JN47").unwrap();
    assert!((p.lon_deg - 9.0).abs() < 1e-9);
    assert!((p.lat_deg - 47.5).abs() < 1e-9);
}

#[test]
fn locator_centre_uses_the_subsquare() {
    let p = locator_centre("JN47AA").unwrap();
    assert!((p.lon_deg - (8.0 + 1.0 / 24.0)).abs() < 1e-9);
    assert!((p.lat_deg - (47.0 + 0.5 / 24.0)).abs() < 1e-9);
    assert_eq!(locator_centre("JN47"), square_centre("JN47"));
}

#[test]
fn a_degree_of_the_equator_is_the_radius_times_its_angle() {
    let a = Point {
        lat_deg: 0.0,
        lon_deg: 0.0,
    };
    let b = Point {
        lat_deg: 0.0,
        lon_deg: 1.0,
    };
    let expected = f64::from(QSOValueOrder::EARTH_RADIUS_KM) * 1f64.to_radians();
    assert!((distance_km(a, b) - expected).abs() < 1e-6);
    assert!((angle_deg(a, b) - 1.0).abs() < 1e-9);
}

#[test]
fn azimuth_is_clockwise_from_north() {
    let o = Point {
        lat_deg: 0.0,
        lon_deg: 0.0,
    };
    let north = Point {
        lat_deg: 10.0,
        lon_deg: 0.0,
    };
    let east = Point {
        lat_deg: 0.0,
        lon_deg: 10.0,
    };
    let west = Point {
        lat_deg: 0.0,
        lon_deg: -10.0,
    };
    assert_eq!(azimuth_deg(o, north), 0);
    assert_eq!(azimuth_deg(o, east), 90);
    assert_eq!(azimuth_deg(o, west), 270);
}

#[test]
fn rounding_takes_a_half_up() {
    assert_eq!(whole_km(10.5), 11);
    assert_eq!(whole_km(10.49), 10);
    assert_eq!(whole_miles(1.609_344 * 2.5), 3);
}

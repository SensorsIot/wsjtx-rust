use std::io::Read;

use flate2::read::GzDecoder;

use super::{gzip, selects_gzip, weight};

fn selects(values: &[&str]) -> bool {
    selects_gzip(values.iter().map(|value| value.as_bytes()))
}

#[test]
fn gzip_is_selected_by_its_weight_against_identity() {
    for values in [
        &["gzip, deflate, br"][..],
        &["GZIP"],
        &["x-gzip"],
        &["*"],
        &["br", "gzip;q=1.000"],
        &["gzip;q=0.5, identity;q=0.5"],
        &["gzip;q=0.5, *;q=0.1"],
        &["*;q=0.3, identity;q=0"],
        &["gzip ; q=1"],
    ] {
        assert!(selects(values), "{values:?}");
    }
    for values in [
        &[][..],
        &[""],
        &["br"],
        &["identity"],
        &["gzip;q=0"],
        &["gzip;q=0, *"],
        &["gzip;q=0.5"],
        &["*;q=0"],
        &["gzip;q=0.4, identity;q=0.5"],
        &["gzip;level=9"],
        &["gzip;q=2"],
    ] {
        assert!(!selects(values), "{values:?}");
    }
}

#[test]
fn a_weight_has_at_most_three_decimals() {
    assert_eq!(weight(None), Some(1000));
    assert_eq!(weight(Some("q=0.05")), Some(50));
    assert_eq!(weight(Some("Q=1.")), Some(1000));
    for wrong in ["q", "q=", "q=.5", "q=0.1234", "q=1.001", "q=-1", "q=0.x"] {
        assert_eq!(weight(Some(wrong)), None, "{wrong}");
    }
}

#[test]
fn what_is_coded_comes_back() {
    let bytes = b"abc".repeat(1000);
    let coded = gzip(&bytes).unwrap();
    assert!(coded.len() < bytes.len() / 10);
    let mut back = Vec::new();
    GzDecoder::new(&coded[..]).read_to_end(&mut back).unwrap();
    assert_eq!(back, bytes);
}

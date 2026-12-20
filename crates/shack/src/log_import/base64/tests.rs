use super::{decode, encode};

/// RFC 4648 section 10.
const VECTORS: [(&str, &str); 7] = [
    ("", ""),
    ("f", "Zg=="),
    ("fo", "Zm8="),
    ("foo", "Zm9v"),
    ("foob", "Zm9vYg=="),
    ("fooba", "Zm9vYmE="),
    ("foobar", "Zm9vYmFy"),
];

#[test]
fn the_vectors_of_the_rfc_go_both_ways() {
    for (bytes, text) in VECTORS {
        assert_eq!(encode(bytes.as_bytes()), text);
        assert_eq!(decode(text).as_deref(), Some(bytes.as_bytes()));
    }
}

#[test]
fn every_byte_at_every_place_comes_back() {
    for length in 0..=5 {
        for byte in 0..=u8::MAX {
            let each = (0..length).map(|at: u8| byte.wrapping_add(at.wrapping_mul(85)));
            let bytes: Vec<u8> = each.collect();
            assert_eq!(decode(&encode(&bytes)), Some(bytes));
        }
    }
}

#[test]
fn a_text_encode_never_writes_is_refused() {
    for text in [
        "Z", "Zg", "Zg=", "Zg==Zg==", "Z===", "====", "=Zg=", "Zh==", "Zm9=", "Zm 9", "Zm-_",
        "Zm9v\n", "Zé=",
    ] {
        assert_eq!(decode(text), None, "{text}");
    }
}

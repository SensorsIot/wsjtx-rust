//! A reader of gzip (RFC 1952) with its deflate (RFC 1951), written for the tests, so that the
//! product's coding is judged by another.

/// CRC-32 of RFC 1952 section 8.
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            let low = crc & 1;
            (crc >> 1) ^ (0xEDB8_8320 * low)
        })
    })
}

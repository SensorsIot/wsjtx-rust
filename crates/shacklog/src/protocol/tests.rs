use super::*;

#[test]
fn a_header_holds_magic_schema_type_and_id() {
    let bytes = Datagram::new(2, MessageType::Clear, "ab").into_bytes();
    assert_eq!(
        bytes,
        [0xad, 0xbc, 0xcb, 0xda, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 2, b'a', b'b']
    );
    assert_eq!(readable_schema(&bytes), Some(2));
}

#[test]
fn a_date_time_is_julian_day_ms_and_utc() {
    let mut datagram = Datagram::new(3, MessageType::QsoLogged, "");
    // 1.5 s after midnight UTC at the start of the year 2000.
    datagram.date_time(946_684_801_500);
    let bytes = datagram.into_bytes();
    let tail = &bytes[bytes.len() - 13..];
    assert_eq!(&tail[..8], &2_451_545i64.to_be_bytes());
    assert_eq!(&tail[8..12], &1_500u32.to_be_bytes());
    assert_eq!(tail[12], 1);
}

#[test]
fn a_datagram_that_cannot_be_read_gives_no_schema() {
    let good = Datagram::new(3, MessageType::Heartbeat, "x").into_bytes();
    assert_eq!(readable_schema(&good), Some(3));
    let mut wrong_magic = good.clone();
    wrong_magic[0] = 0;
    assert_eq!(readable_schema(&wrong_magic), None);
    assert_eq!(readable_schema(&good[..good.len() - 1]), None);
    assert_eq!(
        readable_schema(&Datagram::new(4, MessageType::Heartbeat, "x").into_bytes()),
        None
    );
    assert_eq!(
        readable_schema(&Datagram::new(0, MessageType::Heartbeat, "x").into_bytes()),
        None
    );
}

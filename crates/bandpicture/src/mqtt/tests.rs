use super::*;

fn publish(first: u8, topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    push_text(&mut body, topic);
    body.extend(payload);
    packet(first, &body)
}

#[test]
fn packets_to_the_broker_have_the_bytes_of_the_standard() {
    // By hand from MQTT 3.1.1: 3.1 CONNECT, 3.8 SUBSCRIBE, 3.10 UNSUBSCRIBE.
    assert_eq!(
        connect("ab", 60),
        [0x10, 14, 0, 4, b'M', b'Q', b'T', b'T', 4, 2, 0, 60, 0, 2, b'a', b'b']
    );
    assert_eq!(
        subscribe(0x0102, "a/#"),
        [0x82, 8, 1, 2, 0, 3, b'a', b'/', b'#', 0]
    );
    assert_eq!(
        unsubscribe(0x0102, "a/#"),
        [0xa2, 7, 1, 2, 0, 3, b'a', b'/', b'#']
    );
}

#[test]
fn packets_from_the_broker_are_told_apart() {
    let cases: [(&[u8], Result<FromBroker, NotTaken>); 18] = [
        (&[0x20, 2, 0, 0], Ok(FromBroker::ConnAck { accepted: true })),
        (
            &[0x20, 2, 0, 5],
            Ok(FromBroker::ConnAck { accepted: false }),
        ),
        (&[0x20, 2, 1, 0], Err(NotTaken)),
        (&[0x20, 1, 0], Err(NotTaken)),
        (&[0x21, 2, 0, 0], Err(NotTaken)),
        (
            &[0x90, 3, 1, 2, 0],
            Ok(FromBroker::SubAck {
                packet_id: 258,
                granted: true,
            }),
        ),
        (
            &[0x90, 3, 1, 2, 0x80],
            Ok(FromBroker::SubAck {
                packet_id: 258,
                granted: false,
            }),
        ),
        (&[0x90, 3, 1, 2, 1], Err(NotTaken)),
        (
            &[0xb0, 2, 1, 2],
            Ok(FromBroker::UnsubAck { packet_id: 258 }),
        ),
        (&[0xd0, 0], Ok(FromBroker::PingResp)),
        (&[0xd0, 1, 0], Err(NotTaken)),
        (
            &[0x30, 4, 0, 1, b'a', 7],
            Ok(FromBroker::Publish { payload: vec![7] }),
        ),
        (
            &[0x31, 3, 0, 1, b'a'],
            Ok(FromBroker::Publish { payload: vec![] }),
        ),
        (&[0x32, 5, 0, 1, b'a', 0, 1], Err(NotTaken)),
        (&[0x30, 3, 0, 2, b'a'], Err(NotTaken)),
        (&[0x30, 3, 0, 1, b'#'], Err(NotTaken)),
        (&[0x30, 2, 0, 0], Err(NotTaken)),
        (&[0x10, 0], Err(NotTaken)),
    ];
    for (bytes, expected) in cases {
        let expected = expected.map(|packet| Some((packet, bytes.len())));
        assert_eq!(first_packet(bytes), expected, "{bytes:02x?}");
    }
}

#[test]
fn a_packet_is_taken_once_it_has_come_in_full() {
    let whole = publish(0x30, "topic", &[9; 300]);
    for length in 0..whole.len() {
        assert_eq!(first_packet(&whole[..length]), Ok(None), "{length}");
    }
    let mut more = whole.clone();
    more.push(0xd0);
    let (packet, length) = first_packet(&more).unwrap().unwrap();
    assert_eq!(length, whole.len());
    assert_eq!(
        packet,
        FromBroker::Publish {
            payload: vec![9; 300]
        }
    );
}

#[test]
fn the_longest_packet_is_taken_and_a_longer_one_refused_at_its_length() {
    let of_length = |length: usize| publish(0x30, "t", &vec![0; length - 3]);
    assert!(matches!(
        first_packet(&of_length(MAX_PACKET_BYTES)),
        Ok(Some(_))
    ));
    let longer = of_length(MAX_PACKET_BYTES + 1);
    assert_eq!(first_packet(&longer[..3]), Err(NotTaken));
    // A Remaining Length has at most four bytes.
    assert_eq!(first_packet(&[0x30, 0x80, 0x80, 0x80]), Ok(None));
    assert_eq!(first_packet(&[0x30, 0x80, 0x80, 0x80, 0x80]), Err(NotTaken));
}

#[test]
fn no_bytes_make_the_parser_panic() {
    let mut state = 0x2545_f491_u32;
    let mut byte = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 24) as u8
    };
    for _ in 0..200_000 {
        let length = usize::from(byte() % 12);
        let mut bytes: Vec<u8> = (0..length).map(|_| byte()).collect();
        if let Some(remaining) = bytes.get_mut(1) {
            *remaining %= 12;
        }
        let _ = first_packet(&bytes);
    }
}

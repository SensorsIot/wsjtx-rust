use super::{accept, accept_key, close_frame, text_frame, FrameReader, FromPage};
use crate::limits::link_limits::CONTROL_BYTES;
use crate::operator_link::http::Head;

/// A frame as a BrowserPage sends it, masked.
fn from_page(first: u8, payload: &[u8]) -> Vec<u8> {
    const MASK: [u8; 4] = [0x37, 0xfa, 0x21, 0x3d];
    let mut frame = vec![first];
    match payload.len() {
        length @ 0..=125 => frame.push(0x80 | length as u8),
        length => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(length as u16).to_be_bytes());
        }
    }
    frame.extend_from_slice(&MASK);
    frame.extend(payload.iter().zip(MASK.iter().cycle()).map(|(b, m)| b ^ m));
    frame
}

fn read(frames: &[Vec<u8>]) -> Result<Option<FromPage>, u16> {
    FrameReader::default().next(&mut frames.concat())
}

fn opening(change: impl Fn(&str) -> String) -> Option<String> {
    let lines = "GET /ws HTTP/1.1\r\nHost: x\r\nUpgrade: WebSocket\r\n\
                 Connection: keep-alive, Upgrade\r\nSec-WebSocket-Version: 13\r\n\
                 Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
                 Sec-WebSocket-Protocol: other, wsjt-rust.v1";
    accept(&Head::parse(change(lines).as_bytes()).unwrap())
}

#[test]
fn the_key_of_the_rfc_has_its_answer() {
    // RFC 6455 section 1.3.
    let answer = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=";
    assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), answer);
    assert_eq!(opening(str::to_owned).as_deref(), Some(answer));
}

#[test]
fn a_request_that_opens_no_socket_of_the_subprotocol_has_no_answer() {
    for (from, to) in [
        ("WebSocket\r\n", "h2c\r\n"),
        ("keep-alive, Upgrade", "keep-alive"),
        ("Version: 13", "Version: 8"),
        ("dGhlIHNhbXBsZSBub25jZQ==", "dGhl"),
        ("wsjt-rust.v1", "WSJT-RUST.v1"),
        ("wsjt-rust.v1", "wsjt-rust.v10"),
    ] {
        assert_eq!(opening(|lines| lines.replace(from, to)), None, "{to}");
    }
}

#[test]
fn the_masked_text_of_the_rfc_is_read() {
    // RFC 6455 section 5.7: a masked "Hello", and the same in two frames with a ping between.
    let mut whole = vec![
        0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58,
    ];
    let hello = FromPage::Text("Hello".to_owned());
    let mut frames = FrameReader::default();
    assert_eq!(frames.next(&mut whole), Ok(Some(hello.clone())));
    assert!(whole.is_empty());

    let mut parts = [
        from_page(0x01, b"Hel"),
        from_page(0x89, b"x"),
        from_page(0x80, b"lo"),
    ]
    .concat();
    assert_eq!(
        frames.next(&mut parts),
        Ok(Some(FromPage::Ping(b"x".to_vec())))
    );
    assert_eq!(frames.next(&mut parts), Ok(Some(hello)));
    assert_eq!(frames.next(&mut parts), Ok(None));
}

#[test]
fn a_frame_that_comes_byte_by_byte_is_waited_for() {
    let frame = from_page(0x81, &[b'a'; 200]);
    let mut reader = FrameReader::default();
    let mut came = Vec::new();
    for (at, byte) in frame.iter().enumerate() {
        came.push(*byte);
        let read = reader.next(&mut came).unwrap();
        assert_eq!(read.is_some(), at == frame.len() - 1);
    }
}

#[test]
fn each_frame_no_page_sends_closes_with_its_code() {
    let mut unmasked = from_page(0x81, b"a");
    unmasked[1] &= 0x7f;
    let long = vec![b'a'; CONTROL_BYTES + 1];
    for (frames, code) in [
        (vec![unmasked], 1002),
        (vec![from_page(0xc1, b"a")], 1002),
        (vec![from_page(0x83, b"a")], 1002),
        (vec![from_page(0x82, b"a")], 1003),
        (vec![from_page(0x80, b"a")], 1002),
        (vec![from_page(0x01, b"a"), from_page(0x81, b"a")], 1002),
        (vec![from_page(0x09, b"")], 1002),
        (vec![from_page(0x89, &[0; 126])], 1002),
        (vec![from_page(0x88, b"a")], 1002),
        (vec![from_page(0x88, &1005u16.to_be_bytes())], 1002),
        (vec![from_page(0x88, &[0x03, 0xe8, 0xff])], 1007),
        (vec![from_page(0x81, &[0xff])], 1007),
        (vec![from_page(0x81, &long)], 1009),
        (
            vec![
                from_page(0x01, &long[..CONTROL_BYTES]),
                from_page(0x80, b"a"),
            ],
            1009,
        ),
    ] {
        assert_eq!(read(&frames), Err(code), "{frames:02x?}");
    }
}

#[test]
fn a_message_of_the_most_bytes_is_read() {
    let most = vec![b'a'; CONTROL_BYTES];
    let text = String::from_utf8(most.clone()).unwrap();
    assert_eq!(
        read(&[from_page(0x81, &most)]),
        Ok(Some(FromPage::Text(text)))
    );
}

#[test]
fn a_close_gives_its_code() {
    let code = 1001u16.to_be_bytes();
    assert_eq!(
        read(&[from_page(0x88, &code)]),
        Ok(Some(FromPage::Close(Some(1001))))
    );
    assert_eq!(
        read(&[from_page(0x88, b"")]),
        Ok(Some(FromPage::Close(None)))
    );
    assert_eq!(close_frame(Some(1003)), [0x88, 2, 0x03, 0xeb]);
    assert_eq!(close_frame(None), [0x88, 0]);
}

#[test]
fn each_length_of_a_message_has_its_form() {
    for (length, head) in [
        (5, vec![0x81, 5]),
        (125, vec![0x81, 125]),
        (126, vec![0x81, 126, 0, 126]),
        (65_535, vec![0x81, 126, 0xff, 0xff]),
        (65_536, vec![0x81, 127, 0, 0, 0, 0, 0, 1, 0, 0]),
    ] {
        let frame = text_frame(&"a".repeat(length));
        assert_eq!(frame[..head.len()], head[..]);
        assert_eq!(frame.len(), head.len() + length);
    }
}

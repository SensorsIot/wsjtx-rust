use super::*;

#[test]
fn a_whole_answer_gives_its_status_and_its_body() {
    assert_eq!(
        answer_of(Some(0), b"200", b"abc".to_vec()),
        Answer {
            status: Some(200),
            body: Some(AnswerBody {
                bytes: b"abc".to_vec()
            }),
        }
    );
    assert_eq!(
        answer_of(Some(0), b"404", Vec::new()),
        Answer {
            status: Some(404),
            body: Some(AnswerBody { bytes: Vec::new() }),
        }
    );
}

#[test]
fn an_answer_without_a_status_line_gives_its_bytes() {
    assert_eq!(
        answer_of(Some(0), b"000", b"raw".to_vec()),
        Answer {
            status: None,
            body: Some(AnswerBody {
                bytes: b"raw".to_vec()
            }),
        }
    );
}

#[test]
fn an_answer_without_a_status_line_is_taken_up_to_its_most_bytes() {
    let bytes_given = |length| {
        let answer = answer_of(Some(0), b"000", vec![b'x'; length]);
        assert_eq!(answer.status, None);
        answer.body.map(|body| body.bytes.len())
    };
    let most = BARE_BODY_MAX_BYTES;
    assert_eq!(bytes_given(most), Some(most));
    assert_eq!(bytes_given(most + 1), None);
}

#[test]
fn an_answer_with_a_status_is_taken_up_to_its_most_bytes() {
    let most = BODY_MAX_BYTES as usize;
    for (length, taken) in [(most, true), (most + 1, false)] {
        let answer = answer_of(Some(0), b"200", vec![b'x'; length]);
        assert_eq!(answer.status, Some(200));
        assert_eq!(answer.body.is_some(), taken, "{length}");
    }
}

#[test]
fn a_broken_answer_gives_its_status_alone_and_no_connection_neither() {
    assert_eq!(
        answer_of(Some(18), b"200", b"par".to_vec()),
        Answer {
            status: Some(200),
            body: None,
        }
    );
    for (code, text) in [(Some(7), &b"000"[..]), (Some(28), b""), (None, b"200x")] {
        assert_eq!(
            answer_of(code, text, b"x".to_vec()),
            Answer {
                status: None,
                body: None,
            },
            "{code:?} {text:?}"
        );
    }
}

#[test]
fn the_arguments_pass_over_the_pcs_curlrc_name_the_address_last_and_outlast_the_query() {
    let args = curl_arguments("https://clublog.org/mostwanted.php?api=1", 20);
    assert_eq!(args[0], "--disable", "curl takes it as the first one only");
    assert_eq!(
        args.last().map(String::as_str),
        Some("https://clublog.org/mostwanted.php?api=1")
    );
    let at = args.iter().position(|a| a == "--max-time").unwrap();
    assert!(args[at + 1].parse::<i64>().unwrap() > 20);
}

#[test]
fn an_address_that_is_no_http_is_not_fetched() {
    assert_eq!(
        fetch("file:///C:/Windows/win.ini", 5),
        Answer {
            status: None,
            body: None,
        }
    );
}

/// A server on this PC that answers one connection with `reply` and closes it.
#[cfg(windows)]
fn serve_once(reply: &'static [u8]) -> String {
    use std::io::Write;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut request = [0u8; 4096];
            let _ = stream.read(&mut request);
            let _ = stream.write_all(reply);
        }
    });
    format!("http://{address}/file")
}

#[cfg(windows)]
#[test]
fn the_carrier_gives_each_form_of_an_answer() {
    let whole =
        serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");
    assert_eq!(
        fetch(&whole, 10),
        Answer {
            status: Some(200),
            body: Some(AnswerBody {
                bytes: b"hello".to_vec()
            }),
        }
    );
    let missing =
        serve_once(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    assert_eq!(fetch(&missing, 10).status, Some(404));
    let broken =
        serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nhel");
    assert_eq!(
        fetch(&broken, 10),
        Answer {
            status: Some(200),
            body: None,
        }
    );
    let bare = serve_once(b"no status line here");
    assert_eq!(
        fetch(&bare, 10),
        Answer {
            status: None,
            body: Some(AnswerBody {
                bytes: b"no status line here".to_vec()
            }),
        }
    );
    let closed = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        format!("http://{address}/file")
    };
    assert_eq!(
        fetch(&closed, 10),
        Answer {
            status: None,
            body: None,
        }
    );
}

#[cfg(windows)]
#[test]
fn a_filler_sends_the_download_named_by_its_query() {
    use crate::most_wanted::MostWantedQueryId;
    let address =
        serve_once(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
    let (sender, receiver) = std::sync::mpsc::channel();
    let mut filler = HttpMostWantedList::new(sender);
    filler.most_wanted_query(MostWantedQuery {
        query: MostWantedQueryId(7),
        source_url: address,
        answer_max_seconds: 10,
    });
    let download = receiver
        .recv_timeout(std::time::Duration::from_secs(15))
        .unwrap();
    assert_eq!(download.query, MostWantedQueryId(7));
    assert_eq!(download.status, Some(200));
    assert_eq!(download.body.map(|b| b.bytes), Some(b"{}".to_vec()));
}

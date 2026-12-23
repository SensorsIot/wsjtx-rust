use wsjt_rust_settings::{Json, StationLetter};

use super::{ClientMessage, ServerMessage, SpectrumDetail};

fn refused(text: &str) -> (Option<u64>, &'static str) {
    match ClientMessage::read(text) {
        Err(ServerMessage::Refusal { id, code, .. }) => (id, code),
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn each_detail_is_read() {
    for (name, spectrum) in [
        ("off", SpectrumDetail::Off),
        ("thin", SpectrumDetail::Thin),
        ("detail", SpectrumDetail::Detail),
    ] {
        let text =
            format!(r#"{{"station":"F","id":9007199254740991,"type":"spectrum.{name}","v":1}}"#);
        let read = ClientMessage {
            spectrum,
            id: 9_007_199_254_740_991,
            station: StationLetter::F,
        };
        assert_eq!(ClientMessage::read(&text), Ok(read));
    }
}

#[test]
fn the_first_check_that_fails_refuses() {
    for (text, refusal) in [
        ("{", (None, "invalidJSON")),
        ("[]", (None, "invalidRequest")),
        (r#"{"v":2,"type":"x","id":4}"#, (Some(4), "invalidRequest")),
        (
            r#"{"v":1,"type":"spectrum.off","id":4,"station":"A","a":1}"#,
            (Some(4), "invalidRequest"),
        ),
        (
            r#"{"v":1,"type":"spectrum.off","id":4,"id":4,"station":"A"}"#,
            (None, "invalidRequest"),
        ),
        (
            r#"{"v":1,"type":"spectrum.off","id":9007199254740992,"station":"A"}"#,
            (None, "invalidRequest"),
        ),
        (
            r#"{"v":1,"type":"spectrum.off","id":1.0,"station":"A"}"#,
            (None, "invalidRequest"),
        ),
        (
            r#"{"v":1,"type":"spectrum.off","id":4,"station":1}"#,
            (Some(4), "invalidRequest"),
        ),
        (
            r#"{"v":2,"type":"x","id":0,"station":"Z"}"#,
            (Some(0), "unsupportedVersion"),
        ),
        (
            r#"{"v":1,"type":"spectrum.","id":4,"station":"Z"}"#,
            (Some(4), "unknownCommand"),
        ),
        (
            r#"{"v":1,"type":"spectrum.off","id":4,"station":"a"}"#,
            (Some(4), "notFound"),
        ),
    ] {
        assert_eq!(refused(text), refusal, "{text}");
    }
}

#[test]
fn each_message_has_its_form() {
    let a = StationLetter::A;
    for (message, text) in [
        (
            ServerMessage::StationStatus {
                version: "1.2".to_owned(),
                build: "ab".to_owned(),
            },
            r#"{"v":1,"type":"station.status","version":"1.2","build":"ab"}"#,
        ),
        (
            ServerMessage::Values {
                station: Some(a),
                values: vec![
                    ("band", Json::String("20m".to_owned())),
                    ("left", Json::Null),
                ],
            },
            r#"{"v":1,"type":"values","station":"A","values":{"band":"20m","left":null}}"#,
        ),
        (
            ServerMessage::Values {
                station: None,
                values: vec![],
            },
            r#"{"v":1,"type":"values","values":{}}"#,
        ),
        (
            ServerMessage::Item {
                station: a,
                name: "decoded_message",
                item: vec![("source".to_owned(), Json::Number("3".to_owned()))],
            },
            r#"{"v":1,"type":"item","station":"A","name":"decoded_message","item":{"source":3}}"#,
        ),
        (ServerMessage::Whole, r#"{"v":1,"type":"values.whole"}"#),
        (
            ServerMessage::SpectrumSubscription {
                id: 4,
                station: a,
                spectrum: SpectrumDetail::Thin,
            },
            r#"{"v":1,"type":"spectrum.subscription","id":4,"station":"A","spectrum":"thin"}"#,
        ),
        (
            ServerMessage::StationTick {
                current_time_ms: 5,
                period_gone_pct: vec![(a, 50)],
            },
            r#"{"v":1,"type":"station.tick","current_time_ms":5,"period_gone_pct":{"A":50}}"#,
        ),
        (ServerMessage::Heartbeat, r#"{"v":1,"type":"heartbeat"}"#),
        (
            ServerMessage::Refusal {
                id: None,
                code: "notFound",
                message: "m",
            },
            r#"{"v":1,"type":"refusal","code":"notFound","message":"m"}"#,
        ),
    ] {
        assert_eq!(message.text(), text);
    }
}

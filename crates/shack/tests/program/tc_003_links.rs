use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::mpsc;
use std::time::Duration;

use wsjt_rust_radiocontroller::HaltCause;
use wsjt_rust_settings::StationLetter::A;

use crate::common::adif::{adif_records, field};
use crate::common::program::{log_file_of, wait_answer, RadioSetup, Start, TestProgram, CALLSIGN};
use crate::common::TestFolder;

// Run the test clock while the real listener waits for the OwnStation or the log to answer.
#[track_caller]
fn post(p: &TestProgram, path: &str, headers: &str, body: &str, status: u16) -> String {
    let origin = p.program().origin().unwrap();
    let address: SocketAddr = origin.strip_prefix("http://").unwrap().parse().unwrap();
    assert!(address.ip().is_loopback());
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
         Content-Type: application/json\r\n{headers}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let (send, receive) = mpsc::channel();
    let response = std::thread::scope(|scope| {
        scope.spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            send.send(response).unwrap();
        });
        wait_answer(p, &receive)
    });
    assert!(
        response.starts_with(&format!("HTTP/1.1 {status} ")),
        "{response}"
    );
    response.split_once("\r\n\r\n").unwrap().1.to_owned()
}

// Another page must not switch on Auto through either link, and the operator must still be able to halt an agent's work.
// Proves: TC-003-011
#[test]
fn both_links_check_the_origin_before_the_station_acts() {
    let folder = TestFolder::new();
    let mut p = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    let own = format!("Origin: {}\r\n", p.program().origin().unwrap());
    let other = "Origin: http://127.0.0.1:1\r\n";
    let path = "/stations/A/set_auto";
    let on = r#"{"v":1,"on":true}"#;
    post(&p, path, "", on, 403);
    post(&p, path, other, on, 403);
    post(&p, path, &own.repeat(2), on, 403);
    assert!(!p.auto_on(A));

    let version = "MCP-Protocol-Version: 2025-11-25\r\n";
    let call = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"wsjt_rust_station","arguments":{"station":"A","request":"set_auto","body":{"v":1,"on":true}}}}"#;
    post(&p, "/mcp", &format!("{version}{other}"), call, 403);
    post(&p, "/mcp", &format!("{version}{own}{own}"), call, 403);
    assert!(!p.auto_on(A));
    let result = post(&p, "/mcp", version, call, 200);
    assert!(result.contains(r#""isError":false"#), "{result}");
    p.run_until("the agent switched Auto on", |p| p.auto_on(A));
    post(&p, "/shack/emergency_halt_request", &own, r#"{"v":1}"#, 200);
    p.run_until("the operator halted Auto", |p| {
        !p.auto_on(A) && p.halt_cause(A) == Some(HaltCause::OperatorAsked)
    });
    p.close();
}

// A lost upload answer must let the operator recover the import result without adding the QSO again.
// Proves: TC-003-012
#[test]
fn a_reservation_recovers_the_offset_and_then_the_result() {
    let folder = TestFolder::new();
    let mut p = TestProgram::start_active(&Start::in_folder(&folder, RadioSetup::Cat));
    let own = format!("Origin: {}\r\n", p.program().origin().unwrap());
    let send = |extra: &str, status| {
        let body = format!(
            r#"{{"v":1,"id":"f49b2531-d227-4bf0-95af-233fb8313dd5","total_bytes":103{extra}}}"#
        );
        post(&p, "/shack/log_import", &own, &body, status)
    };
    // One ADIF record for K1ABC working W9XYZ on 20 m, split after the band.
    let first = r#","start":0,"bytes":"PHN0YXRpb25fY2FsbHNpZ246NT5LMUFCQzxjYWxsOjU+VzlYWVo8YmFuZDozPjIwbQ==""#;
    let last = r#","start":49,"bytes":"PG1vZGU6Mz5GVDg8cXNvX2RhdGU6OD4yMDI2MTIwMTx0aW1lX29uOjY+MTIwMDAwPGVvcj4K""#;
    assert!(send("", 201).contains(r#""taken":0"#));
    send(last, 409);
    send(first, 202);
    send(first, 409);
    assert!(send("", 200).contains(r#""taken":49"#));
    let result = send(last, 201);
    assert!(result.contains(r#""added":1"#), "{result}");
    assert_eq!(send("", 201), result);
    send(last, 409);
    p.close();
    let text = std::fs::read_to_string(log_file_of(&p.data_directory, CALLSIGN)).unwrap();
    let records = adif_records(&text);
    assert_eq!(records.len(), 1);
    assert_eq!(field(&records[0], "call"), Some("W9XYZ"));
}

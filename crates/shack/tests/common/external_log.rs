//! A reader of what an external log is given of a QSO, from WSJT-X's own description of its
//! UDP protocol (Network/NetworkMessage.hpp at the behaviour baseline): big endian; a header of the
//! magic number, the schema, the message type and the Id; utf8 a quint32 length and the bytes; a
//! QDateTime in UTC a qint64, a quint32 and a quint8.

use wsjt_rust_settings::{KeptShackSettings, UDPMessage, UDPTarget};

use super::program::{first_settings, TestProgram};

/// The port of the external log of `settings_with_one` and `settings_with_one_given`.
pub const PORT: u16 = 2237;

/// The settings a test begins with, and one external log that is given each logged QSO.
pub fn settings_with_one() -> KeptShackSettings {
    settings_with_one_given(vec![UDPMessage::QsoLogged, UDPMessage::LoggedAdif])
}

/// The same with an external log that is given these messages.
pub fn settings_with_one_given(messages: Vec<UDPMessage>) -> KeptShackSettings {
    let mut settings = first_settings("127.0.0.1:8080".into());
    settings.udp_targets = vec![UDPTarget {
        address: "127.0.0.1".into(),
        port: PORT.into(),
        enabled: true,
        messages,
        multicast_ttl: 1,
        multicast_interface: None,
    }];
    settings
}

/// The external log was given one QSO, once, with this OtherStation.
#[track_caller]
pub fn has_once(program: &TestProgram, callsign: &str) {
    let given = program.udp.sent_to(PORT);
    let given: Vec<Given> = given.iter().map(|d| read(d)).collect();
    let [Given::QsoLogged { dx_call, .. }, Given::LoggedAdif { .. }] = &given[..] else {
        panic!("QSO Logged and then Logged ADIF, once each: {given:?}");
    };
    assert_eq!(dx_call, callsign);
}

const MAGIC: u32 = 0xadbc_cbda;
const STATUS: u32 = 1;
const QSO_LOGGED: u32 = 5;
const LOGGED_ADIF: u32 = 12;

/// One datagram, under the Id of its OwnStation.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    /// `dx_call` is empty where the OwnStation works nobody.
    Status {
        id: String,
        dx_call: String,
    },
    QsoLogged {
        id: String,
        dx_call: String,
    },
    LoggedAdif {
        id: String,
        text: String,
    },
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> &[u8] {
        let (taken, rest) = self.0.split_at(n);
        self.0 = rest;
        taken
    }

    fn u32(&mut self) -> u32 {
        u32::from_be_bytes(self.take(4).try_into().expect("four bytes"))
    }

    fn utf8(&mut self) -> String {
        let length = match self.u32() {
            // A null one.
            u32::MAX => 0,
            length => length as usize,
        };
        String::from_utf8(self.take(length).to_vec()).expect("utf8")
    }
}

/// Reads one datagram; one of another type than these three fails the test.
#[track_caller]
pub fn read(datagram: &[u8]) -> Given {
    let mut r = Reader(datagram);
    assert_eq!(r.u32(), MAGIC, "the magic number");
    let _schema = r.u32();
    let kind = r.u32();
    let id = r.utf8();
    match kind {
        STATUS => {
            let _dial_frequency = r.take(8);
            let _mode = r.utf8();
            Given::Status {
                id,
                dx_call: r.utf8(),
            }
        }
        QSO_LOGGED => {
            let _time_off = r.take(8 + 4 + 1);
            Given::QsoLogged {
                id,
                dx_call: r.utf8(),
            }
        }
        LOGGED_ADIF => Given::LoggedAdif { id, text: r.utf8() },
        other => panic!("a datagram of type {other}, which the UDPTarget does not select"),
    }
}

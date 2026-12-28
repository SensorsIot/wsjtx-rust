//! A reader of what an external log is given of a logged QSO, from WSJT-X's own description of its
//! UDP protocol (Network/NetworkMessage.hpp at the behaviour baseline): big endian; a header of the
//! magic number, the schema, the message type and the Id; utf8 a quint32 length and the bytes; a
//! QDateTime in UTC a qint64, a quint32 and a quint8.

const MAGIC: u32 = 0xadbc_cbda;
const QSO_LOGGED: u32 = 5;
const LOGGED_ADIF: u32 = 12;

/// One datagram, under the Id of its station.
#[derive(Debug, Clone, PartialEq)]
pub enum Given {
    QsoLogged { id: String, dx_call: String },
    LoggedAdif { id: String, text: String },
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
        let length = self.u32() as usize;
        String::from_utf8(self.take(length).to_vec()).expect("utf8")
    }
}

/// Reads one datagram; one of another type than these two fails the test.
#[track_caller]
pub fn read(datagram: &[u8]) -> Given {
    let mut r = Reader(datagram);
    assert_eq!(r.u32(), MAGIC, "the magic number");
    let _schema = r.u32();
    let kind = r.u32();
    let id = r.utf8();
    match kind {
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

//! PSK Reporter's collector, a socket of the test, with a reader of the reports of the tests' own,
//! by RFC 7011 and the elements PSK Reporter names: the layout of a record is that of the template
//! that came before it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};

/// The elements of PSK Reporter in a record of the receiver or of a sender.
const SENDER_CALLSIGN: u16 = 1;
const RECEIVER_CALLSIGN: u16 = 2;
const SENDER_LOCATOR: u16 = 3;
const FREQUENCY: u16 = 5;
const MODE: u16 = 10;
/// Marks an element of an enterprise, whose number follows.
const OF_ENTERPRISE: u16 = 0x8000;
const VARIABLE_LENGTH: usize = 0xFFFF;
const HEADER_BYTES: usize = 16;
const TEMPLATES: u16 = 2;
const OPTIONS_TEMPLATES: u16 = 3;

/// An OtherStation reported as heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// The callsign of the shack that reports it.
    pub receiver: String,
    pub callsign: String,
    pub grid: String,
    pub frequency_hz: u64,
    pub mode: String,
}

/// PSK Reporter as the shack reaches it.
pub struct Collector {
    socket: UdpSocket,
    reader: RefCell<Reader>,
    reported: RefCell<Vec<Heard>>,
}

impl Collector {
    pub fn new() -> Collector {
        let socket = UdpSocket::bind("127.0.0.1:0").expect("a free port");
        socket.set_nonblocking(true).expect("no waiting");
        Collector {
            socket,
            reader: RefCell::default(),
            reported: RefCell::default(),
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.socket.local_addr().expect("its address")
    }

    /// Every OtherStation reported so far, in order.
    pub fn reported(&self) -> Vec<Heard> {
        let mut datagram = [0; 65_536];
        while let Ok(length) = self.socket.recv(&mut datagram) {
            let heard = self.reader.borrow_mut().read(&datagram[..length]);
            self.reported.borrow_mut().extend(heard);
        }
        self.reported.borrow().clone()
    }

    pub fn callsigns(&self) -> Vec<String> {
        let reported = self.reported().into_iter();
        reported.map(|heard| heard.callsign).collect()
    }
}

/// The collector's end: it knows each template from the datagram that brought it on.
#[derive(Default)]
struct Reader {
    /// The elements with their lengths, by the id of the template.
    templates: HashMap<u16, Vec<(u16, usize)>>,
}

fn take<'a>(from: &mut &'a [u8], count: usize) -> &'a [u8] {
    let (taken, rest) = from.split_at(count);
    *from = rest;
    taken
}

fn number(from: &mut &[u8], bytes: usize) -> u64 {
    let taken = take(from, bytes).iter();
    taken.fold(0, |n, byte| n << 8 | u64::from(*byte))
}

impl Reader {
    /// The OtherStations a datagram reports, in order.
    fn read(&mut self, datagram: &[u8]) -> Vec<Heard> {
        let mut rest = datagram;
        let mut header = take(&mut rest, HEADER_BYTES);
        assert_eq!(number(&mut header, 2), 10, "the version of IPFIX");
        assert_eq!(number(&mut header, 2), datagram.len() as u64, "its length");
        let mut heard = Vec::new();
        let mut receiver = None;
        while !rest.is_empty() {
            let id = number(&mut rest, 2) as u16;
            let length = number(&mut rest, 2) as usize;
            let mut set = take(&mut rest, length - 4);
            if id == TEMPLATES || id == OPTIONS_TEMPLATES {
                self.template(&mut set, id == OPTIONS_TEMPLATES);
            } else if let Some(layout) = self.templates.get(&id) {
                // What is shorter fills the set up to a multiple of 4 bytes.
                while set.len() >= 4 {
                    let values = record(layout, &mut set);
                    if values.contains_key(&(OF_ENTERPRISE | RECEIVER_CALLSIGN)) {
                        receiver = Some(text(&values, RECEIVER_CALLSIGN));
                    } else {
                        heard.push(values);
                    }
                }
            }
        }
        let heard = heard.iter().map(|values| {
            let receiver = receiver.clone().expect("the receiver in the report");
            sender(receiver, values)
        });
        heard.collect()
    }

    /// Learns a template; one of options gives the number of its scope's elements before them.
    fn template(&mut self, set: &mut &[u8], of_options: bool) {
        let id = number(set, 2) as u16;
        let count = number(set, 2);
        if of_options {
            number(set, 2);
        }
        let layout = (0..count).map(|_| {
            let element = number(set, 2) as u16;
            let length = number(set, 2) as usize;
            if element & OF_ENTERPRISE != 0 {
                number(set, 4);
            }
            (element, length)
        });
        self.templates.insert(id, layout.collect());
    }
}

/// The values of a record, by their elements.
type Values<'a> = HashMap<u16, &'a [u8]>;

fn record<'a>(layout: &[(u16, usize)], set: &mut &'a [u8]) -> Values<'a> {
    let mut values = HashMap::new();
    for &(element, length) in layout {
        let length = match length {
            VARIABLE_LENGTH => number(set, 1) as usize,
            fixed => fixed,
        };
        values.insert(element, take(set, length));
    }
    values
}

fn text(values: &Values, element: u16) -> String {
    let value = values[&(OF_ENTERPRISE | element)];
    String::from_utf8(value.to_vec()).expect("UTF-8")
}

/// The OtherStation of a sender's record, reported by this receiver.
fn sender(receiver: String, values: &Values) -> Heard {
    let mut frequency = values[&(OF_ENTERPRISE | FREQUENCY)];
    let bytes = frequency.len();
    Heard {
        receiver,
        callsign: text(values, SENDER_CALLSIGN),
        grid: text(values, SENDER_LOCATOR),
        frequency_hz: number(&mut frequency, bytes),
        mode: text(values, MODE),
    }
}

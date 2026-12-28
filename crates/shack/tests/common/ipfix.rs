//! A reader of the reports to PSK Reporter of the tests' own, by RFC 7011 and the elements PSK
//! Reporter names: the layout of a record is that of the template that came before it.

use std::collections::HashMap;

/// The elements of PSK Reporter in a sender's record.
const SENDER_CALLSIGN: u16 = 1;
const SENDER_LOCATOR: u16 = 3;
const FREQUENCY: u16 = 5;
const MODE: u16 = 10;
/// Marks an element of an enterprise, whose number follows.
const OF_ENTERPRISE: u16 = 0x8000;
const VARIABLE_LENGTH: usize = 0xFFFF;
const HEADER_BYTES: usize = 16;
const TEMPLATES: u16 = 2;

/// A station reported as heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub callsign: String,
    pub grid: String,
    pub frequency_hz: u64,
    pub mode: String,
}

/// The collector's end: it knows each template from the datagram that brought it on.
#[derive(Default)]
pub struct Reader {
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
    /// The stations a datagram reports, in order.
    pub fn read(&mut self, datagram: &[u8]) -> Vec<Heard> {
        let mut rest = datagram;
        let mut header = take(&mut rest, HEADER_BYTES);
        assert_eq!(number(&mut header, 2), 10, "the version of IPFIX");
        assert_eq!(number(&mut header, 2), datagram.len() as u64, "its length");
        let mut heard = Vec::new();
        while !rest.is_empty() {
            let id = number(&mut rest, 2) as u16;
            let length = number(&mut rest, 2) as usize;
            let mut set = take(&mut rest, length - 4);
            if id == TEMPLATES {
                self.template(&mut set);
            } else if let Some(layout) = self.templates.get(&id) {
                // What is shorter fills the set up to a multiple of 4 bytes.
                while set.len() >= 4 {
                    heard.push(record(layout, &mut set));
                }
            }
        }
        heard
    }

    fn template(&mut self, set: &mut &[u8]) {
        let id = number(set, 2) as u16;
        let count = number(set, 2);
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

fn record(layout: &[(u16, usize)], set: &mut &[u8]) -> Heard {
    let mut values = HashMap::new();
    for &(element, length) in layout {
        let length = match length {
            VARIABLE_LENGTH => number(set, 1) as usize,
            fixed => fixed,
        };
        values.insert(element, take(set, length));
    }
    let of = |element: u16| values[&(OF_ENTERPRISE | element)];
    let text = |element| String::from_utf8(of(element).to_vec()).expect("UTF-8");
    let mut frequency = of(FREQUENCY);
    let bytes = frequency.len();
    Heard {
        callsign: text(SENDER_CALLSIGN),
        grid: text(SENDER_LOCATOR),
        frequency_hz: number(&mut frequency, bytes),
        mode: text(MODE),
    }
}

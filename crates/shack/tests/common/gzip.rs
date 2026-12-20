//! A reader of gzip (RFC 1952) with its deflate (RFC 1951), written for the tests, so that the
//! product's coding is judged by another.

/// The bytes a gzip file of one member holds; panics where it is none.
#[track_caller]
pub fn gunzip(file: &[u8]) -> Vec<u8> {
    assert_eq!(file[..3], [0x1F, 0x8B, 8], "gzip with deflate");
    let flags = file[3];
    let mut at = 10;
    if flags & 4 != 0 {
        at += 2 + usize::from(u16::from_le_bytes([file[at], file[at + 1]]));
    }
    for text in [8, 16] {
        if flags & text != 0 {
            at += file[at..].iter().position(|b| *b == 0).expect("its end") + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    let mut bits = Bits {
        bytes: file,
        at: at * 8,
    };
    let out = inflate(&mut bits);
    let end = bits.at.div_ceil(8);
    let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().expect("4 bytes"));
    assert_eq!(word(end), crc32(&out), "the CRC-32 of the content");
    assert_eq!(word(end + 4) as usize, out.len(), "the size of the content");
    assert_eq!(end + 8, file.len(), "nothing after the member");
    out
}

/// The bytes a zlib stream (RFC 1950) holds.
#[track_caller]
pub fn unzlib(stream: &[u8]) -> Vec<u8> {
    assert_eq!(stream[0] & 15, 8, "deflate");
    let mut bits = Bits {
        bytes: stream,
        at: 16,
    };
    let out = inflate(&mut bits);
    let end = bits.at.div_ceil(8);
    let (low, high) = out.iter().fold((1, 0), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % 65_521;
        (low, (high + low) % 65_521)
    });
    let adler = (high << 16 | low).to_be_bytes();
    assert_eq!(stream[end..], adler, "the Adler-32 of the content");
    out
}

/// CRC-32 of RFC 1952 section 8.
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            let low = crc & 1;
            (crc >> 1) ^ (0xEDB8_8320 * low)
        })
    })
}

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> usize {
        let bit = self.bytes[self.at / 8] >> (self.at % 8) & 1;
        self.at += 1;
        usize::from(bit)
    }

    /// `count` bits, the lowest first.
    fn number(&mut self, count: u8) -> usize {
        (0..count).map(|place| self.bit() << place).sum()
    }
}

/// A Huffman code by the lengths of its symbols (RFC 1951 section 3.2.2).
struct Code {
    /// How many symbols have each length.
    counts: [usize; 16],
    /// The symbols, by length and then by value.
    symbols: Vec<usize>,
}

impl Code {
    fn of(lengths: &[u8]) -> Self {
        let mut counts = [0; 16];
        for length in lengths.iter().filter(|length| **length > 0) {
            counts[usize::from(*length)] += 1;
        }
        let mut symbols: Vec<usize> = (0..lengths.len()).filter(|s| lengths[*s] > 0).collect();
        symbols.sort_by_key(|symbol| lengths[*symbol]);
        Code { counts, symbols }
    }

    fn symbol(&self, bits: &mut Bits) -> usize {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for count in &self.counts[1..] {
            code += bits.bit();
            if code < first + count {
                return self.symbols[index + code - first];
            }
            index += count;
            first = (first + count) * 2;
            code *= 2;
        }
        panic!("no symbol of the code");
    }
}

fn inflate(bits: &mut Bits) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let last = bits.bit() == 1;
        match bits.number(2) {
            0 => {
                bits.at = bits.at.next_multiple_of(8);
                let length = bits.number(16);
                assert_eq!(bits.number(16), !length & 0xFFFF, "a stored length");
                let from = bits.at / 8;
                out.extend_from_slice(&bits.bytes[from..from + length]);
                bits.at += length * 8;
            }
            1 => {
                let lengths: Vec<u8> = (0..288)
                    .map(|symbol| match symbol {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    })
                    .collect();
                block(bits, &Code::of(&lengths), &Code::of(&[5; 30]), &mut out);
            }
            2 => {
                let (literals, distances) = codes(bits);
                block(bits, &literals, &distances, &mut out);
            }
            _ => panic!("no kind of a block"),
        }
        if last {
            return out;
        }
    }
}

/// The two codes of a block that brings its own (section 3.2.7).
fn codes(bits: &mut Bits) -> (Code, Code) {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let (literals, distances) = (bits.number(5) + 257, bits.number(5) + 1);
    let mut of_lengths = [0; 19];
    for place in &ORDER[..bits.number(4) + 4] {
        of_lengths[*place] = bits.number(3) as u8;
    }
    let of_lengths = Code::of(&of_lengths);
    let mut lengths: Vec<u8> = Vec::new();
    while lengths.len() < literals + distances {
        let (length, times) = match of_lengths.symbol(bits) {
            16 => (
                *lengths.last().expect("a length before"),
                bits.number(2) + 3,
            ),
            17 => (0, bits.number(3) + 3),
            18 => (0, bits.number(7) + 11),
            length => (length as u8, 1),
        };
        lengths.extend(std::iter::repeat(length).take(times));
    }
    (
        Code::of(&lengths[..literals]),
        Code::of(&lengths[literals..]),
    )
}

fn block(bits: &mut Bits, literals: &Code, distances: &Code, out: &mut Vec<u8>) {
    loop {
        match literals.symbol(bits) {
            literal @ 0..=255 => out.push(literal as u8),
            256 => return,
            symbol => {
                let length = length_of(symbol, bits);
                let symbol = distances.symbol(bits);
                let distance = match symbol {
                    0..=3 => symbol + 1,
                    _ => {
                        let extra = symbol / 2 - 1;
                        ((2 + symbol % 2) << extra) + 1 + bits.number(extra as u8)
                    }
                };
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
        }
    }
}

fn length_of(symbol: usize, bits: &mut Bits) -> usize {
    match symbol {
        257..=264 => symbol - 254,
        285 => 258,
        _ => {
            let extra = (symbol - 261) / 4;
            ((4 + (symbol - 265) % 4) << extra) + 3 + bits.number(extra as u8)
        }
    }
}

//! The 77 bits of a message and the codings that its packer and its unpacker share (Protocol.md
//! 1.1 to 1.4).

/// The bits of a message.
pub const PAYLOAD_BITS: u32 = 77;

/// The numbers of a callsign field below those of the hashed callsigns.
pub const TOKENS: u32 = 2_063_592;

/// The number of a callsign field from which a CQ with three digits counts.
pub const CQ_DIGITS: u32 = 3;

/// The number of a callsign field from which a CQ with letters counts.
pub const CQ_LETTERS: u32 = 1003;

/// The numbers of a CQ with letters.
pub const CQ_LETTER_NUMBERS: u32 = 27 * 27 * 27 * 27;

/// The number of a callsign field from which a standard callsign counts: after the tokens and
/// the 22-bit hashes.
pub const STANDARD_CALLSIGNS: u32 = TOKENS + (1 << 22);

/// The numbers of the four-character grids, and the number from which a report counts.
pub const GRIDS: u32 = 32_400;

/// The first number of the six-character grids that stands for none.
pub const GRIDS_6: u32 = GRIDS * 576;

/// The number from which a state or province counts in the RTTY Roundup exchange.
pub const MULTIPLIER_BASE: u32 = 8000;

/// The first affix number of the WSPR messages that stands for a suffix.
pub const AFFIX_SUFFIXES: u32 = 36 * 36 * 36;

const BLANK_DIGITS_LETTERS_MARKS: &[u8; 42] = b" 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ+-./?";
const BLANK_DIGITS_LETTERS_SLASH: &[u8; 38] = b" 0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ/";
const BLANK_LETTERS: &[u8; 27] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The characters of free text, by their values.
pub const FREE_TEXT_ALPHABET: &[u8] = BLANK_DIGITS_LETTERS_MARKS;
/// The characters of a nonstandard callsign, by their values.
pub const CALLSIGN_ALPHABET: &[u8] = BLANK_DIGITS_LETTERS_SLASH;
/// The letters after the digit of a callsign and of a CQ, by their values.
pub const LETTER_ALPHABET: &[u8] = BLANK_LETTERS;

/// The message bits; bit 1 is the highest of the 77.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Payload(pub u128);

impl Payload {
    /// The field of `width` bits that begins at bit `first`, counted from 1.
    pub fn field(self, first: u32, width: u32) -> u32 {
        self.wide_field(first, width) as u32
    }

    /// A field of more than 32 bits.
    pub fn wide_field(self, first: u32, width: u32) -> u128 {
        let below = PAYLOAD_BITS + 1 - first - width;
        (self.0 >> below) & ((1 << width) - 1)
    }

    /// i3, the type of the message.
    pub fn i3(self) -> u32 {
        self.field(75, 3)
    }

    /// n3, the subtype of a message of type 0.
    pub fn n3(self) -> u32 {
        self.field(72, 3)
    }

    /// The bits one by one, bit 1 first.
    pub fn bits(self) -> [bool; PAYLOAD_BITS as usize] {
        std::array::from_fn(|i| self.0 >> (PAYLOAD_BITS as usize - 1 - i) & 1 == 1)
    }

    /// The message of 77 bits, bit 1 first.
    pub fn from_bits(bits: &[bool]) -> Self {
        Self(
            bits.iter()
                .take(PAYLOAD_BITS as usize)
                .fold(0, |value, &bit| value << 1 | u128::from(bit)),
        )
    }
}

/// Puts the fields of a message one after the other.
#[derive(Default)]
pub struct PayloadWriter {
    value: u128,
}

impl PayloadWriter {
    /// Adds a field of `width` bits.
    pub fn put(mut self, value: impl Into<u128>, width: u32) -> Self {
        self.value = self.value << width | value.into();
        self
    }

    /// The message of the fields put so far.
    pub fn done(self) -> Payload {
        Payload(self.value)
    }
}

/// The value of a character in an alphabet.
pub fn value_in(alphabet: &[u8], character: u8) -> Option<u32> {
    alphabet
        .iter()
        .position(|&c| c == character)
        .map(|position| position as u32)
}

/// The number of a text right-aligned in `places` places of an alphabet; None where a character
/// is not in it or the text is longer.
pub fn number_of(text: &str, alphabet: &[u8], places: usize) -> Option<u128> {
    if text.len() > places {
        return None;
    }
    text.bytes().try_fold(0u128, |number, c| {
        Some(number * alphabet.len() as u128 + u128::from(value_in(alphabet, c)?))
    })
}

/// The text of a number in `places` places of an alphabet, with its blanks at both ends taken
/// off. What is left of the number after them says nothing.
pub fn text_of(mut number: u128, alphabet: &[u8], places: usize) -> String {
    let radix = alphabet.len() as u128;
    let mut characters = vec![b' '; places];
    for place in characters.iter_mut().rev() {
        *place = alphabet[(number % radix) as usize];
        number /= radix;
    }
    let text: String = characters.into_iter().map(char::from).collect();
    text.trim_matches(' ').to_string()
}

/// Whether a text has the form of a standard callsign with `fewest` to 3 letters after its
/// call-area digit. The unpacker asks for one letter, the packer takes none too.
pub fn is_standard_callsign(text: &str, fewest_letters_after: usize) -> bool {
    let bytes = text.as_bytes();
    if !(3..=6).contains(&bytes.len()) || bytes[0] == b'Q' {
        return false;
    }
    let Some(digit) = bytes.iter().rposition(u8::is_ascii_digit) else {
        return false;
    };
    let (before, after) = (&bytes[..digit], &bytes[digit + 1..]);
    (1..=2).contains(&digit)
        && before
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && before.iter().any(u8::is_ascii_uppercase)
        && (fewest_letters_after..=3).contains(&after.len())
        && after.iter().all(u8::is_ascii_uppercase)
}

/// The number of a four-character grid; None where the text is none.
pub fn grid_number(text: &str) -> Option<u32> {
    let &[field_1, field_2, square_1, square_2] = text.as_bytes() else {
        return None;
    };
    let field = |c: u8| (b'A'..=b'R').contains(&c).then(|| u32::from(c - b'A'));
    let square = |c: u8| c.is_ascii_digit().then(|| u32::from(c - b'0'));
    Some(
        field(field_1)? * 1800 + field(field_2)? * 100 + square(square_1)? * 10 + square(square_2)?,
    )
}

/// The four-character grid of a number below [`GRIDS`].
pub fn grid_text(number: u32) -> String {
    let letter = |value: u32| char::from(b'A' + value as u8);
    format!(
        "{}{}{:02}",
        letter(number / 1800),
        letter(number % 1800 / 100),
        number % 100
    )
}

/// A signal report as a message shows it.
pub fn report_text(report_db: i32) -> String {
    if report_db >= 100 {
        report_db.to_string()
    } else {
        format!("{report_db:+03}")
    }
}

/// The power in dBm that a power number of the WSPR messages shows.
pub fn power_dbm(number: u32) -> u32 {
    (number * 10 + 1) / 3
}

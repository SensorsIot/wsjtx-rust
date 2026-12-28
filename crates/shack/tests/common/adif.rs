//! A reader of ADIF texts of the tests' own.

/// The fields of a record, the names in lower case.
pub type AdifRecord = Vec<(String, String)>;

/// The records of an ADIF text after its header.
pub fn adif_records(text: &str) -> Vec<AdifRecord> {
    let body = match text.to_ascii_lowercase().find("<eoh>") {
        Some(at) => &text[at + "<eoh>".len()..],
        None => text,
    };
    let mut records = Vec::new();
    let mut fields = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        let tag = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let mut parts = tag.split(':');
        let name = parts.next().unwrap_or_default().to_ascii_lowercase();
        match parts.next().and_then(|n| n.trim().parse::<usize>().ok()) {
            Some(length) => {
                let value = rest.get(..length).unwrap_or(rest);
                fields.push((name, value.to_owned()));
                rest = &rest[value.len()..];
            }
            None if name == "eor" => records.push(std::mem::take(&mut fields)),
            None => {}
        }
    }
    records
}

pub fn field<'a>(record: &'a [(String, String)], name: &str) -> Option<&'a str> {
    record
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// The ADIF mode of a record ('CL-010-04'): its submode in capitals when its mode is MFSK and it
/// has a submode, else its mode in capitals.
pub fn adif_mode(record: &[(String, String)]) -> Option<String> {
    let mode = field(record, "mode")?;
    match field(record, "submode") {
        Some(submode) if mode.eq_ignore_ascii_case("MFSK") => Some(submode.to_ascii_uppercase()),
        _ => Some(mode.to_ascii_uppercase()),
    }
}

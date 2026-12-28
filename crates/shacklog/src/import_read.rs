//! The reading of another log program's ADIF file for a log import ('CL-010-18'): its headers, its
//! records with the values taken, and the values corrected and left out, or why it is refused.

use std::collections::BTreeMap;
use std::ops::Range;

use wsjt_rust_ranking::shack_log::ShackLogRecord;

use crate::import_text::{FileText, Name, TagKind};
use crate::import_value::{is_space, judge, Judged};
use crate::port::{ADIFault, ADIFaultKind, ImportRefusalReason};
use crate::record::{self, FIELD_NAMES, PROGRAM_ID};

/// What defines a QSO, in the order a fault of it is named. A record must have exactly one value
/// of each, else the file is refused: two QSOs that ran together by a lost "<eor>" must never
/// become one, not even where their values are the same.
const THE_FOUR: [&str; 4] = ["call", "qso_date", "time_on", "mode"];

/// The programid of LoTW's report.
const LOTW: &str = "LoTW";

/// The fields LoTW's report names in its own way, with their names in ShackLogRecord: there
/// qsl_rcvd is LoTW's own confirmation and no paper card.
const NAMED_BY_LOTW: [(&str, &str); 2] =
    [("qsl_rcvd", "lotw_qsl_rcvd"), ("qslrdate", "lotw_qslrdate")];

/// The most characters of a call and a date an ADIFault gives.
const SHOWN_CHARACTERS_MAX: usize = 32;

/// A file that is taken.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ImportFile {
    /// Its records in their order; one without an 'app_wsjtrust_contact_id' has an empty one.
    pub(crate) records: Vec<ShackLogRecord>,
    pub(crate) faults: Vec<ADIFault>,
}

/// Whose log the records after a header are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Program {
    /// The shack log's own export.
    Own,
    LoTW,
    Other,
}

/// A value of a field of ShackLogRecord as the file gives it.
struct Given {
    /// The place of its field in FIELD_NAMES.
    field: usize,
    text: Range<usize>,
    /// The fault of its tag or its length.
    fault: Option<ADIFaultKind>,
}

/// What stands from behind an end tag to the next one.
struct Segment {
    /// The values that are not empty.
    values: Vec<Given>,
    /// The first programid.
    program: Option<Range<usize>>,
    has_tag: bool,
    /// The place of the end tag that ends it; none at the end of the file.
    end: Option<usize>,
}

/// Reads the file of a log import, or gives the first reason of notADIF, cutOff and qsoUnreadable
/// that refuses it.
pub(crate) fn read(bytes: &[u8]) -> Result<ImportFile, ImportRefusalReason> {
    let text = FileText::new(bytes);
    if !text.has_end_tag() {
        return Err(ImportRefusalReason::NotADIF);
    }
    let mut file = ImportFile::default();
    let mut unreadable = None;
    let mut program = Program::Other;
    let mut record_index = 0;
    let mut start = 0;
    // The whole file is read before a QSO that cannot be read refuses it: cutOff comes first.
    loop {
        let mut segment = read_segment(&text, start, program == Program::Own);
        let Some(end) = segment.end else {
            let rest = text.text(start..text.len());
            let is_open = rest
                .rfind('<')
                .is_some_and(|open| !rest[open..].contains('>'));
            if segment.has_tag || is_open {
                return Err(ImportRefusalReason::CutOff);
            }
            break;
        };
        let end_tag = text.tags[end];
        if end_tag.kind == TagKind::EndOfHeader {
            if program == Program::Own {
                // The counts of the own export are for its records alone.
                let as_header = read_segment(&text, start, false);
                if as_header.end == segment.end {
                    segment = as_header;
                }
            }
            let is_of_the_four = |given: &Given| THE_FOUR.contains(&FIELD_NAMES[given.field]);
            if segment.values.iter().any(is_of_the_four) {
                return Err(ImportRefusalReason::CutOff);
            }
            program = segment
                .program
                .map_or(Program::Other, |id| program_of(text.text(id)));
        } else if text.text(start..end_tag.start).contains(|c| !is_space(c)) {
            record_index += 1;
            if unreadable.is_none() {
                unreadable = take(&mut file, &text, &segment.values, record_index, program).err();
            }
        }
        start = end_tag.end;
    }
    match unreadable {
        Some(fault) => Err(ImportRefusalReason::QsoUnreadable(fault)),
        None => Ok(file),
    }
}

/// Reads from `start`, behind an end tag or at the start of the file, to the next end tag.
fn read_segment(text: &FileText<'_>, start: usize, is_own: bool) -> Segment {
    let mut segment = Segment {
        values: Vec::new(),
        program: None,
        has_tag: false,
        end: None,
    };
    let mut place = text.tag_from(start);
    while let Some(tag) = text.tags.get(place).copied() {
        let (name, value, fault, next) = match tag.kind {
            TagKind::EndOfHeader | TagKind::EndOfRecord => {
                segment.end = Some(place);
                break;
            }
            TagKind::Malformed(field) => (
                Name::OfRecord(field),
                text.text_behind(place),
                Some(ADIFaultKind::Malformed),
                place + 1,
            ),
            TagKind::Field { name, length } => match text.value_end(place, length, is_own) {
                Some(end) => {
                    let mut next = place + 1;
                    while text.tags.get(next).is_some_and(|tag| tag.start < end) {
                        next += 1;
                    }
                    (name, tag.end..end, None, next)
                }
                None => (
                    name,
                    text.text_behind(place),
                    Some(ADIFaultKind::LengthMismatch),
                    place + 1,
                ),
            },
        };
        segment.has_tag = true;
        match name {
            Name::OfRecord(field) if fault.is_some() || !value.is_empty() => {
                segment.values.push(Given {
                    field,
                    text: value,
                    fault,
                });
            }
            Name::ProgramId => {
                segment.program.get_or_insert(value);
            }
            Name::OfRecord(_) | Name::Other => {}
        }
        place = next;
    }
    segment
}

fn program_of(id: &str) -> Program {
    // No limit of a file is one of a programid, so that only its characters are corrected. White
    // space around it stays, so that " LoTW" is not LoTW: only what the program itself writes
    // has its records read in a way of their own.
    let id = judge("programid", id, None).reading.unwrap_or_default();
    // In capitals only, as the shack log writes it.
    if id == PROGRAM_ID {
        Program::Own
    } else if id.eq_ignore_ascii_case(LOTW) {
        Program::LoTW
    } else {
        Program::Other
    }
}

/// Takes the record of `values` with its entries, or gives the fault for which its QSO cannot be
/// read.
fn take(
    file: &mut ImportFile,
    text: &FileText<'_>,
    values: &[Given],
    record_index: usize,
    program: Program,
) -> Result<(), ADIFault> {
    let judged: Vec<(&str, Judged)> = values
        .iter()
        .map(|given| {
            let name = name_in(program, FIELD_NAMES[given.field]);
            let value = text.text(given.text.clone());
            (name, judge(name, value, given.fault))
        })
        .collect();
    let only_reading = |name: &str| {
        let mut of_name = judged.iter().filter(|(of, _)| *of == name);
        match (of_name.next(), of_name.next()) {
            (Some((_, only)), None) => only.reading.as_deref(),
            _ => None,
        }
    };
    // A value that cannot be read is named as the file first gives it.
    let shown = |name: &str| {
        let given = || {
            let of_name = values
                .iter()
                .zip(&judged)
                .filter(|(_, (of, _))| *of == name);
            of_name
                .map(|(given, _)| text.text(given.text.clone()))
                .find(|value| !value.is_empty())
        };
        let value = only_reading(name).or_else(given)?;
        Some(value.chars().take(SHOWN_CHARACTERS_MAX).collect::<String>())
    };
    let (call, qso_date) = (shown("call"), shown("qso_date"));
    let fault = |code: ADIFaultKind, field: &str, taken_value: Option<&String>| ADIFault {
        code,
        record_index,
        field: field.to_owned(),
        call: call.clone(),
        qso_date: qso_date.clone(),
        taken_value: taken_value.cloned(),
    };

    if let Some(name) = THE_FOUR.iter().find(|name| only_reading(name).is_none()) {
        let mut of_name = judged.iter().filter(|(of, _)| of == name).peekable();
        let code = if of_name.peek().is_none() {
            ADIFaultKind::MissingRequiredField
        } else {
            of_name
                .find(|(_, value)| value.reading.is_none())
                .and_then(|(_, value)| value.fault)
                .unwrap_or(ADIFaultKind::RepeatedField)
        };
        return Err(fault(code, name, None));
    }

    // Of each field the first value with a reading.
    let mut taken: BTreeMap<&str, &Judged> = BTreeMap::new();
    for (name, value) in judged.iter().filter(|(_, value)| value.reading.is_some()) {
        taken.entry(name).or_insert(value);
    }
    for (name, value) in &judged {
        let entry = match (&value.reading, value.fault) {
            (None, code) => code.map(|code| (code, None)),
            (Some(reading), code) => match taken.get(name).copied() {
                Some(first) if std::ptr::eq(first, value) => code.map(|code| (code, Some(reading))),
                // Compared exactly, so that '20M' after '20m' is named too: the operator sees
                // every value that is not taken as it stands.
                Some(first) if first.reading.as_ref() != Some(reading) => {
                    Some((ADIFaultKind::RepeatedField, None))
                }
                _ => None,
            },
        };
        if let Some((code, taken_value)) = entry {
            file.faults.push(fault(code, name, taken_value));
        }
    }
    let record = record::from_values(|name| {
        let value = taken.get(name).and_then(|value| value.reading.clone());
        value.or_else(|| match (name, program) {
            ("app_wsjtrust_contact_id", _) => Some(String::new()),
            // LoTW holds each QSO of its report.
            ("lotw_qsl_sent", Program::LoTW) => Some("Y".to_owned()),
            ("lotw_qsl_sent", _) => Some("N".to_owned()),
            _ => None,
        })
    });
    file.records
        .push(record.expect("the four have a reading and the other two a value without one"));
    Ok(())
}

/// The name in ShackLogRecord of the field `name` of a record of `program`.
fn name_in(program: Program, name: &'static str) -> &'static str {
    let by_lotw = NAMED_BY_LOTW.iter().find(|(own, _)| *own == name);
    match by_lotw {
        Some((_, in_record)) if program == Program::LoTW => in_record,
        _ => name,
    }
}

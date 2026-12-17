//! The shack log's kept file in its runDirectory ('CL-010-23'): its records in the form an export
//! writes them, after a header that holds what it keeps with them, contestSelections
//! ('CL-010-21') and lotwUploadFailure ('CL-010-33').
//!
//! A record is added at the end, by appending its line; every other change writes the whole file
//! under another name and puts it in the place of the kept one. A crash during an append leaves a
//! line without its end, which the read takes as not there. A second file marks that the shack
//! log has been kept in the directory, so that a kept file not found there is told from one never
//! kept.

use wstx_ranking::shack_log::ShackLogRecord;

use crate::adif_read::{self, AdifFile, Checks};
use crate::port::{LoTWUploadCause, LoTWUploadFailure};
use crate::record::{self, field, ADIF_VERSION, PROGRAM_ID};

/// The kept file.
pub(crate) const LOG_FILE: &str = "wstx-shacklog.adi";
/// The whole file written before it is put in the place of LOG_FILE.
pub(crate) const NEW_LOG_FILE: &str = "wstx-shacklog.adi.new";
/// The mark that the shack log has been kept in this directory.
pub(crate) const KEPT_MARK: &str = "wstx-shacklog.kept";
/// The content of KEPT_MARK.
pub(crate) const KEPT_MARK_TEXT: &[u8] = b"The shack log of WSTX-Rust is kept in this directory.\n";

/// The first line of the kept file.
const FIRST_LINE: &str = "WSTX-Rust shack log\n";

const SELECTION_CONTEST: &str = "app_wstxrust_selection_contest_id";
const SELECTION_LOGGED: &str = "app_wstxrust_selection_logged_contest_id";
const SELECTION_AT: &str = "app_wstxrust_selection_selected_at";
const FAILURE_CAUSE: &str = "app_wstxrust_lotw_failure_cause";
const FAILURE_EXIT_CODE: &str = "app_wstxrust_lotw_failure_exit_code";
const FAILURE_NOT_SENT: &str = "app_wstxrust_lotw_failure_not_sent";

/// WstxShackLog::ContestSelection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContestSelection {
    pub(crate) contest_id: String,
    pub(crate) logged_contest_id: String,
    pub(crate) selected_at: String,
}

/// What the kept file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) records: Vec<ShackLogRecord>,
    pub(crate) selections: Vec<ContestSelection>,
    pub(crate) failure: Option<LoTWUploadFailure>,
}

/// The kept file as read.
pub(crate) struct Read {
    pub(crate) kept: Kept,
    /// A line without its end stands after the last record.
    pub(crate) torn: bool,
}

/// The whole text of the kept file of `records`, `selections` and `failure`.
pub(crate) fn render(
    records: &[ShackLogRecord],
    selections: &[ContestSelection],
    failure: Option<&LoTWUploadFailure>,
) -> String {
    let mut text = String::from(FIRST_LINE);
    for (name, value) in [("adif_ver", ADIF_VERSION), ("programid", PROGRAM_ID)] {
        text.push_str(&field(name, value));
        text.push('\n');
    }
    for s in selections {
        text.push_str(&format!(
            "{} {} {}\n",
            field(SELECTION_CONTEST, &s.contest_id),
            field(SELECTION_LOGGED, &s.logged_contest_id),
            field(SELECTION_AT, &s.selected_at)
        ));
    }
    if let Some(failure) = failure {
        let (cause, exit_code) = match failure.cause {
            LoTWUploadCause::FileNotWritten => ("fileNotWritten", None),
            LoTWUploadCause::TqslNotFound => ("tqslNotFound", None),
            LoTWUploadCause::TqslFailed { exit_code } => ("tqslFailed", Some(exit_code)),
            LoTWUploadCause::TimeLimit => ("timeLimit", None),
        };
        text.push_str(&field(FAILURE_CAUSE, cause));
        if let Some(code) = exit_code {
            text.push(' ');
            text.push_str(&field(FAILURE_EXIT_CODE, &code.to_string()));
        }
        text.push(' ');
        text.push_str(&field(FAILURE_NOT_SENT, &failure.not_sent.to_string()));
        text.push('\n');
    }
    text.push_str("<eoh>\n");
    for r in records {
        text.push_str(&record::record_line(r));
    }
    text
}

/// The kept file of `bytes`; absent where it is not as the shack log keeps it.
pub(crate) fn parse(bytes: &[u8]) -> Option<Read> {
    if let Some(kept) = parse_whole(bytes) {
        return Some(Read { kept, torn: false });
    }
    // A crash during an append leaves the beginning of a line after the last whole record.
    let end = rfind(bytes, b"<eor>\n").map(|at| at + b"<eor>\n".len())?;
    parse_whole(&bytes[..end]).map(|kept| Read { kept, torn: true })
}

fn rfind(bytes: &[u8], pattern: &[u8]) -> Option<usize> {
    bytes.windows(pattern.len()).rposition(|w| w == pattern)
}

fn parse_whole(bytes: &[u8]) -> Option<Kept> {
    if !bytes.starts_with(FIRST_LINE.as_bytes()) {
        return None;
    }
    let file = adif_read::read(bytes, Checks::FormOnly).ok()?;
    let mut records: Vec<ShackLogRecord> = Vec::with_capacity(file.records.len());
    for fields in &file.records {
        let record = record::from_values(|name| AdifFile::value(fields, name).map(str::to_owned))?;
        if records
            .iter()
            .any(|r| r.app_wstxrust_contact_id == record.app_wstxrust_contact_id)
        {
            // A file with an 'app_wstxrust_contact_id' twice is not as it is kept.
            return None;
        }
        records.push(record);
    }
    let (selections, failure) = header_values(&file.header)?;
    Some(Kept {
        records,
        selections,
        failure,
    })
}

type HeaderValues = (Vec<ContestSelection>, Option<LoTWUploadFailure>);

fn header_values(header: &[(String, String)]) -> Option<HeaderValues> {
    let mut selections = Vec::new();
    let mut fields = header.iter();
    let mut cause = None;
    let mut exit_code = None;
    let mut not_sent = None;
    while let Some((name, value)) = fields.next() {
        match name.as_str() {
            SELECTION_CONTEST => {
                let (n1, logged) = fields.next()?;
                let (n2, at) = fields.next()?;
                if n1 != SELECTION_LOGGED || n2 != SELECTION_AT {
                    return None;
                }
                selections.push(ContestSelection {
                    contest_id: value.clone(),
                    logged_contest_id: logged.clone(),
                    selected_at: at.clone(),
                });
            }
            FAILURE_CAUSE => cause = Some(value.as_str()),
            FAILURE_EXIT_CODE => exit_code = Some(value.parse::<i32>().ok()?),
            FAILURE_NOT_SENT => not_sent = Some(value.parse::<usize>().ok()?),
            _ => {}
        }
    }
    let failure = match cause {
        None => None,
        Some(cause) => Some(LoTWUploadFailure {
            cause: match cause {
                "fileNotWritten" => LoTWUploadCause::FileNotWritten,
                "tqslNotFound" => LoTWUploadCause::TqslNotFound,
                "tqslFailed" => LoTWUploadCause::TqslFailed {
                    exit_code: exit_code?,
                },
                "timeLimit" => LoTWUploadCause::TimeLimit,
                _ => return None,
            },
            not_sent: not_sent?,
        }),
    };
    Some((selections, failure))
}

#[cfg(test)]
mod tests;

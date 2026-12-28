//! A log file of the shack log in its runDirectory ('CL-010-23'): its records in the form an
//! export writes them, in UTF-8 for the reason record.rs gives, after a header that holds what it
//! keeps with them: the contest selections ('CL-010-21'), the contest serial ('CL-085-03'), the
//! records TQSL could not sign and why the last upload to LoTW failed ('CL-010-33').
//!
//! Every change writes the whole file anew, in one step (StoreSeam), in the present form. A file of
//! an earlier version is converted here and nowhere else ('CL-010-39').

use std::collections::HashSet;

use wsjt_rust_ranking::shack_log::ShackLogRecord;

use crate::adif_read;
use crate::callsign_logs::is_sent;
use crate::port::LoTWUploadCause;
use crate::record::{self, field, ADIF_VERSION, PROGRAM_ID};

/// The first line of the kept file.
const FIRST_LINE: &str = "wsjt-rust shack log\n";

/// The present form number of LogFile. A form that differs from the one before it gets its
/// conversion in `parse`.
///
/// Form 3 is form 4 without the records TQSL could not sign, and its upload can also have failed
/// by EARLIER_CAUSE. Form 2 is form 3 in one file for every callsign. Form 1 is form 2 without the
/// form number.
const FORM_NUMBER: i64 = 4;
/// The form of a file without a form number.
const FIRST_FORM_NUMBER: i64 = 1;

const FORM: &str = "app_wsjtrust_form_number";
const SELECTION_CONTEST: &str = "app_wsjtrust_selection_contest_id";
const SELECTION_LOGGED: &str = "app_wsjtrust_selection_logged_contest_id";
const SELECTION_AT: &str = "app_wsjtrust_selection_selected_at";
const NEXT_SERIAL: &str = "app_wsjtrust_next_contest_serial";
const NOT_SIGNED: &str = "app_wsjtrust_lotw_not_signed_contact_id";
const FAILURE_CAUSE: &str = "app_wsjtrust_lotw_failure_cause";
const FAILURE_EXIT_CODE: &str = "app_wsjtrust_lotw_failure_exit_code";
const FAILURE_NOT_SENT: &str = "app_wsjtrust_lotw_failure_not_sent";

/// The cause of a failure that only the forms before the present one have.
const EARLIER_CAUSE: &str = "tqslSkippedQSOs";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContestSelection {
    pub(crate) contest_id: String,
    pub(crate) logged_contest_id: String,
    pub(crate) selected_at: String,
}

/// WsjtRustShackLog::LoTWUploadFailure, but for its callsign, which is that of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UploadFailure {
    pub(crate) cause: LoTWUploadCause,
    pub(crate) not_sent: usize,
}

/// What the kept file holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) records: Vec<ShackLogRecord>,
    pub(crate) selections: Vec<ContestSelection>,
    /// The contest serial next under this callsign; absent in a file that keeps none.
    pub(crate) next_contest_serial: Option<i64>,
    /// The mark not signed: the 'app_wsjtrust_contact_id' of each record that TQSL left out when it
    /// was last to sign it. It is no field of a record, so that no export and no external log gets
    /// it.
    pub(crate) not_signed: HashSet<String>,
    pub(crate) failure: Option<UploadFailure>,
}

impl Kept {
    /// Takes the failure away where no record is not yet sent.
    pub(crate) fn drop_failure_of_all_sent(&mut self) {
        if self.records.iter().all(is_sent) {
            self.failure = None;
        }
    }
}

/// The whole text of the kept file of `kept`.
pub(crate) fn render(kept: &Kept) -> String {
    let mut text = String::from(FIRST_LINE);
    for (name, value) in [
        ("adif_ver", ADIF_VERSION),
        ("programid", PROGRAM_ID),
        (FORM, &FORM_NUMBER.to_string()),
    ] {
        text.push_str(&field(name, value));
        text.push('\n');
    }
    for s in &kept.selections {
        text.push_str(&format!(
            "{} {} {}\n",
            field(SELECTION_CONTEST, &s.contest_id),
            field(SELECTION_LOGGED, &s.logged_contest_id),
            field(SELECTION_AT, &s.selected_at)
        ));
    }
    if let Some(serial) = kept.next_contest_serial {
        text.push_str(&field(NEXT_SERIAL, &serial.to_string()));
        text.push('\n');
    }
    for r in &kept.records {
        if kept.not_signed.contains(&r.app_wsjtrust_contact_id) {
            text.push_str(&field(NOT_SIGNED, &r.app_wsjtrust_contact_id));
            text.push('\n');
        }
    }
    if let Some(failure) = kept.failure {
        let (cause, exit_code) = match failure.cause {
            LoTWUploadCause::FileNotWritten => ("fileNotWritten", None),
            LoTWUploadCause::TqslNotFound => ("tqslNotFound", None),
            LoTWUploadCause::TqslFailed { exit_code } => ("tqslFailed", Some(exit_code)),
            LoTWUploadCause::SignedFileUnreadable => ("signedFileUnreadable", None),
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
    for r in &kept.records {
        text.push_str(&record::record_line(r));
    }
    text
}

/// What a kept file holds, and the form it is written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeptInForm {
    pub(crate) kept: Kept,
    /// Its form number where that is an earlier one than the present.
    pub(crate) earlier_form: Option<i64>,
}

/// The kept file of `bytes`, of the present form or of an earlier one; absent where it is not as
/// the shack log keeps it.
pub(crate) fn parse(bytes: &[u8]) -> Option<KeptInForm> {
    if !bytes.starts_with(FIRST_LINE.as_bytes()) {
        return None;
    }
    let file = adif_read::read(bytes)?;
    let form = form_number(&file.header)?;
    let is_earlier = form < FORM_NUMBER;
    let mut records: Vec<ShackLogRecord> = Vec::with_capacity(file.records.len());
    let mut ids = HashSet::new();
    for fields in &file.records {
        let record = record::from_values(|name| adif_read::value(fields, name).map(str::to_owned))?;
        if !ids.insert(record.app_wsjtrust_contact_id.clone()) {
            // A file with an 'app_wsjtrust_contact_id' twice is not as it is kept.
            return None;
        }
        records.push(record);
    }
    let mut kept = header_values(&file.header, records, is_earlier)?;
    if is_earlier {
        // Within a file the earlier forms differ from the present one only in these two.
        kept.not_signed.clear();
        kept.drop_failure_of_all_sent();
    }
    Some(KeptInForm {
        kept,
        earlier_form: is_earlier.then_some(form),
    })
}

/// The form number a header says; absent where it says none this version knows.
fn form_number(header: &[(String, String)]) -> Option<i64> {
    let mut numbers = header.iter().filter(|(name, _)| name == FORM);
    let form = match numbers.next() {
        Some((_, value)) => value.parse().ok()?,
        None => FIRST_FORM_NUMBER,
    };
    let known = (FIRST_FORM_NUMBER..=FORM_NUMBER).contains(&form);
    (known && numbers.next().is_none()).then_some(form)
}

/// What the kept file holds, of its header and its `records`; the file `is_earlier` where its form
/// is one before the present.
fn header_values(
    header: &[(String, String)],
    records: Vec<ShackLogRecord>,
    is_earlier: bool,
) -> Option<Kept> {
    let mut selections = Vec::new();
    let mut fields = header.iter();
    let mut next_contest_serial = None;
    let mut not_signed = HashSet::new();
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
            NEXT_SERIAL => {
                next_contest_serial = Some(value.parse::<i64>().ok().filter(|n| *n >= 1)?);
            }
            NOT_SIGNED => {
                not_signed.insert(value.clone());
            }
            FAILURE_CAUSE => cause = Some(value.as_str()),
            FAILURE_EXIT_CODE => exit_code = Some(value.parse::<i32>().ok()?),
            FAILURE_NOT_SENT => not_sent = Some(value.parse::<usize>().ok()?),
            _ => {}
        }
    }
    let failure = match cause {
        None => None,
        Some(EARLIER_CAUSE) if is_earlier => None,
        Some(cause) => Some(UploadFailure {
            cause: match cause {
                "fileNotWritten" => LoTWUploadCause::FileNotWritten,
                "tqslNotFound" => LoTWUploadCause::TqslNotFound,
                "tqslFailed" => LoTWUploadCause::TqslFailed {
                    exit_code: exit_code?,
                },
                "signedFileUnreadable" => LoTWUploadCause::SignedFileUnreadable,
                "timeLimit" => LoTWUploadCause::TimeLimit,
                _ => return None,
            },
            not_sent: not_sent?,
        }),
    };
    // A mark whose record the file does not hold counts for nothing, also once the record comes back.
    if !not_signed.is_empty() {
        let mut ids: HashSet<&str> = HashSet::new();
        ids.extend(records.iter().map(|r| r.app_wsjtrust_contact_id.as_str()));
        not_signed.retain(|id| ids.contains(id.as_str()));
    }
    Some(Kept {
        records,
        selections,
        next_contest_serial,
        not_signed,
        failure,
    })
}

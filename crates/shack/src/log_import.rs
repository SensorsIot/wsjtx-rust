//! The upload of a log file in parts ('CL-003-13'), which both links take: the operator link as
//! `POST /shack/log_import`, the agent link by its shackTool. The shack has one upload, so both
//! share one LogUpload.

use std::sync::Arc;

use wstx_settings::FaultyField;
use wstx_ui::{ActAnswer, Features};

use crate::operator_link::UisSeam;
use crate::shack::PassedTimeSeam;

/// The body of a log_import, after `v`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogImportRequest {
    /// id, as it came.
    pub id: String,
    /// total_bytes, an integer as it came.
    pub total_bytes: i64,
    /// The part; absent in a reservation.
    pub part: Option<LogImportPart>,
}

/// What the body of a part has beside that of a reservation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogImportPart {
    /// start: the bytes of the file before this part.
    pub start: i64,
    /// bytes: the part itself, read from its base64 text.
    pub bytes: Vec<u8>,
}

impl LogImportRequest {
    /// The request of a body, else its first fault (`invalidRequest`), as
    /// wstx_ui::ShackAct::read. A body with one of `start` and `bytes` lacks the other.
    pub fn read(body: Features) -> Result<Self, FaultyField> {
        todo!()
    }
}

/// The answer to a log_import.
#[derive(Debug, Clone, PartialEq)]
pub enum LogImportAnswer {
    /// A new reservation (201).
    Reserved(LogImportTaken),
    /// The upload's own id with its size, reserved again (200).
    ReservedAgain(LogImportTaken),
    /// A part that is not the last (202).
    PartTaken(LogImportTaken),
    /// The last part, or a reservation again after it: the shack log's answer, an ImportResult
    /// (201) or an ImportRefused, as a refusal.
    Imported(ActAnswer),
    /// A check failed.
    Refused(LogImportRefusal),
}

/// How far the upload is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogImportTaken {
    /// id.
    pub id: String,
    /// total_bytes.
    pub total_bytes: u64,
    /// taken: the bytes taken so far.
    pub taken: u64,
}

impl LogImportTaken {
    /// The features of the answer; without `v`, which the link adds.
    pub fn json(&self) -> Features {
        todo!()
    }
}

/// The code of the check of a log_import that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogImportRefusal {
    /// invalidRequest, with the field.
    InvalidRequest(FaultyField),
    /// outOfRange.
    OutOfRange,
    /// requestTooLarge.
    RequestTooLarge,
    /// stateConflict.
    StateConflict,
    /// busy.
    Busy,
    /// notFound.
    NotFound,
}

/// The way back of a log_import's answer. It is called once, or dropped where the shack has ended.
pub type LogImportAnswered = Box<dyn FnOnce(LogImportAnswer) + Send>;

/// The shack's one upload.
pub struct LogUpload {
    _uis: Arc<dyn UisSeam>,
    _passed_time: Arc<dyn PassedTimeSeam>,
}

impl LogUpload {
    /// No upload is reserved. The file goes whole to the ShackUI of `uis` as one
    /// wstx_ui::ShackAct::LogImport; UploadLimits counts `passed_time`.
    pub fn new(uis: Arc<dyn UisSeam>, passed_time: Arc<dyn PassedTimeSeam>) -> Self {
        todo!()
    }

    /// Takes a log_import, from any thread, and returns at once: it is answered at once, or, while
    /// the shack log takes the file, with the shack log's answer.
    pub fn request(&self, request: LogImportRequest, answered: LogImportAnswered) {
        todo!()
    }
}

//! The upload of a log file in parts ('CL-003-13'), which both links take: the operator link as
//! `POST /shack/log_import`, the agent link by its shackTool. The shack has one upload, so both
//! share one LogUpload.

use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use wsjt_rust_settings::{FaultyField, Json, ToJson};
use wsjt_rust_shacklog::LogImport;
use wsjt_rust_ui::{ActAnswer, Features, ShackAct};

use crate::limits::{link_limits, upload_limits};
use crate::operator_link::{UiAct, UisSeam};
use crate::shack::{PassedTimeMs, PassedTimeSeam};

pub(crate) mod base64;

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

/// The names of the features: those of every log_import, then those a part has beside them.
const FEATURES: [&str; 4] = ["id", "total_bytes", "start", "bytes"];
const OF_A_RESERVATION: usize = 2;

impl LogImportRequest {
    /// The request of a body, else its first fault (`invalidRequest`), as
    /// wsjt_rust_ui::ShackAct::read. A body with one of `start` and `bytes` lacks the other.
    pub fn read(body: Features) -> Result<Self, FaultyField> {
        let fault = |name: &str| FaultyField::default().in_member(name);
        let of = |name: &str| body.iter().find(|(member, _)| member == name);
        if let Some((unknown, _)) = body.iter().find(|(n, _)| !FEATURES.contains(&n.as_str())) {
            return Err(fault(unknown));
        }
        let of_a_part = &FEATURES[OF_A_RESERVATION..];
        let is_part = of_a_part.iter().any(|name| of(name).is_some());
        let due = if is_part {
            &FEATURES[..]
        } else {
            &FEATURES[..OF_A_RESERVATION]
        };
        if let Some(missing) = due.iter().find(|name| of(name).is_none()) {
            return Err(fault(missing));
        }

        let Some((_, Json::String(id))) = of("id") else {
            return Err(fault("id"));
        };
        let integer_of = |name: &str| match of(name) {
            Some((_, Json::Number(number))) => integer(number).ok_or_else(|| fault(name)),
            _ => Err(fault(name)),
        };
        // A reservation's id is checked before its total_bytes, also where both are at fault.
        let total_bytes = integer_of("total_bytes").map_err(|total_bytes| {
            if is_part || is_upload_id(id) {
                total_bytes
            } else {
                fault("id")
            }
        })?;
        let part = if is_part {
            let start = integer_of("start")?;
            let bytes = match of("bytes") {
                Some((_, Json::String(text))) => base64::decode(text),
                _ => None,
            };
            Some(LogImportPart {
                start,
                bytes: bytes.ok_or_else(|| fault("bytes"))?,
            })
        } else {
            None
        };
        Ok(LogImportRequest {
            id: id.clone(),
            total_bytes,
            part,
        })
    }
}

/// The integer of a JSON number without fraction and exponent; one beyond i64 is the nearest i64,
/// which is as far out of every range here.
fn integer(number: &str) -> Option<i64> {
    let digits = number.strip_prefix('-').unwrap_or(number);
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(
        number
            .parse()
            .unwrap_or(if digits == number { i64::MAX } else { i64::MIN }),
    )
}

/// Whether the text is a UUID of version 4 in lower case (RFC 9562 section 5.4).
fn is_upload_id(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            14 => byte == b'4',
            19 => matches!(byte, b'8' | b'9' | b'a' | b'b'),
            _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
        })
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
        vec![
            ("id".to_owned(), self.id.to_json()),
            (
                "total_bytes".to_owned(),
                Json::Number(self.total_bytes.to_string()),
            ),
            ("taken".to_owned(), Json::Number(self.taken.to_string())),
        ]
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
    uis: Arc<dyn UisSeam>,
    passed_time: Arc<dyn PassedTimeSeam>,
    upload: Arc<Mutex<Option<Upload>>>,
}

struct Upload {
    id: String,
    total_bytes: u64,
    progress: Progress,
}

enum Progress {
    /// uploading.
    Uploading {
        bytes: Vec<u8>,
        last_request: PassedTimeMs,
    },
    /// The shack log takes the file. The act's way back alone holds the requests that wait, so that
    /// they go with it where the shack ends.
    Importing(Weak<Waiting>),
    /// The shack log's answer.
    Imported(ActAnswer),
}

type Waiting = Mutex<Vec<(Verdict, LogImportAnswered)>>;

/// What a request that waits gets once the shack log has answered.
#[derive(Clone, Copy)]
enum Verdict {
    Answer,
    StateConflict,
}

/// What a request leads to.
enum Step {
    Answer(LogImportAnswer),
    Wait(Verdict),
    Import(Vec<u8>),
}

impl LogUpload {
    /// No upload is reserved. The file goes whole to the ShackUI of `uis` as one
    /// wsjt_rust_ui::ShackAct::LogImport; UploadLimits counts `passed_time`.
    pub fn new(uis: Arc<dyn UisSeam>, passed_time: Arc<dyn PassedTimeSeam>) -> Self {
        LogUpload {
            uis,
            passed_time,
            upload: Arc::default(),
        }
    }

    /// Takes a log_import, from any thread, and returns at once: it is answered at once, or, while
    /// the shack log takes the file, with the shack log's answer.
    pub fn request(&self, request: LogImportRequest, answered: LogImportAnswered) {
        let now = self.passed_time.read();
        let mut upload = lock(&self.upload);
        let step = match request.part {
            None => reserve(&mut upload, request.id, request.total_bytes, now),
            Some(part) => take(&mut upload, &request.id, request.total_bytes, part, now),
        };
        // No way back is called and no act is given while the upload is locked: either may come
        // back here at once.
        match step {
            Ok(Step::Answer(answer)) => {
                drop(upload);
                answered(answer);
            }
            Err(refusal) => {
                drop(upload);
                answered(LogImportAnswer::Refused(refusal));
            }
            Ok(Step::Wait(verdict)) => {
                if let Some(Progress::Importing(waiting)) = upload.as_ref().map(|u| &u.progress) {
                    if let Some(waiting) = waiting.upgrade() {
                        lock(&waiting).push((verdict, answered));
                    }
                }
            }
            Ok(Step::Import(file)) => {
                let waiting: Arc<Waiting> = Arc::new(Mutex::new(vec![(Verdict::Answer, answered)]));
                if let Some(upload) = upload.as_mut() {
                    upload.progress = Progress::Importing(Arc::downgrade(&waiting));
                }
                drop(upload);
                self.import(file, waiting);
            }
        }
    }

    fn import(&self, file: Vec<u8>, waiting: Arc<Waiting>) {
        let upload = Arc::clone(&self.upload);
        self.uis.act(
            UiAct::Shack(ShackAct::LogImport(LogImport { file })),
            Box::new(move |answer| {
                let mut upload = lock(&upload);
                if let Some(Upload { progress, .. }) = upload.as_mut() {
                    // Another upload can be reserved meanwhile; this answer is not its.
                    if matches!(progress, Progress::Importing(own)
                        if Weak::as_ptr(own) == Arc::as_ptr(&waiting))
                    {
                        *progress = Progress::Imported(answer.clone());
                    }
                }
                let waited = mem::take(&mut *lock(&waiting));
                drop(upload);
                for (verdict, answered) in waited {
                    answered(match verdict {
                        Verdict::Answer => LogImportAnswer::Imported(answer.clone()),
                        Verdict::StateConflict => {
                            LogImportAnswer::Refused(LogImportRefusal::StateConflict)
                        }
                    });
                }
            }),
        );
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn invalid(name: &str) -> LogImportRefusal {
    LogImportRefusal::InvalidRequest(FaultyField::default().in_member(name))
}

/// The checks of a reservation, in their order, and what it does.
fn reserve(
    upload: &mut Option<Upload>,
    id: String,
    total_bytes: i64,
    now: PassedTimeMs,
) -> Result<Step, LogImportRefusal> {
    if !is_upload_id(&id) {
        return Err(invalid("id"));
    }
    let total_bytes = match u64::try_from(total_bytes) {
        Err(_) | Ok(0) => return Err(LogImportRefusal::OutOfRange),
        Ok(total_bytes) if total_bytes > link_limits::UPLOAD_BYTES_MAX => {
            return Err(LogImportRefusal::RequestTooLarge);
        }
        Ok(total_bytes) => total_bytes,
    };
    match upload {
        Some(own) if own.id == id => {
            let same_size = own.total_bytes == total_bytes;
            match &mut own.progress {
                Progress::Importing(_) => {
                    return Ok(Step::Wait(if same_size {
                        Verdict::Answer
                    } else {
                        Verdict::StateConflict
                    }));
                }
                _ if !same_size => return Err(LogImportRefusal::StateConflict),
                Progress::Imported(answer) => {
                    return Ok(Step::Answer(LogImportAnswer::Imported(answer.clone())));
                }
                Progress::Uploading {
                    bytes,
                    last_request,
                } => {
                    *last_request = now;
                    return Ok(Step::Answer(LogImportAnswer::ReservedAgain(
                        LogImportTaken {
                            id,
                            total_bytes,
                            taken: bytes.len() as u64,
                        },
                    )));
                }
            }
        }
        Some(Upload {
            progress: Progress::Uploading { last_request, .. },
            ..
        }) if now.0.saturating_sub(last_request.0) < upload_limits::IDLE_SECONDS * 1000 => {
            return Err(LogImportRefusal::Busy);
        }
        _ => {}
    }
    *upload = Some(Upload {
        id: id.clone(),
        total_bytes,
        progress: Progress::Uploading {
            bytes: Vec::new(),
            last_request: now,
        },
    });
    Ok(Step::Answer(LogImportAnswer::Reserved(LogImportTaken {
        id,
        total_bytes,
        taken: 0,
    })))
}

/// The checks of a part, in their order, and what it does.
fn take(
    upload: &mut Option<Upload>,
    id: &str,
    total_bytes: i64,
    part: LogImportPart,
    now: PassedTimeMs,
) -> Result<Step, LogImportRefusal> {
    if part.bytes.is_empty() {
        return Err(invalid("bytes"));
    }
    if part.bytes.len() > link_limits::UPLOAD_CHUNK_BYTES {
        return Err(LogImportRefusal::RequestTooLarge);
    }
    let Some(own) = upload.as_mut().filter(|upload| upload.id == id) else {
        return Err(LogImportRefusal::NotFound);
    };
    let (bytes, last_request) = match &mut own.progress {
        Progress::Importing(_) => return Ok(Step::Wait(Verdict::StateConflict)),
        Progress::Imported(_) => return Err(LogImportRefusal::StateConflict),
        Progress::Uploading {
            bytes,
            last_request,
        } => (bytes, last_request),
    };
    let taken = bytes.len() as u64;
    let end = taken + part.bytes.len() as u64;
    if u64::try_from(total_bytes) != Ok(own.total_bytes)
        || u64::try_from(part.start) != Ok(taken)
        || end > own.total_bytes
    {
        return Err(LogImportRefusal::StateConflict);
    }
    bytes.extend_from_slice(&part.bytes);
    *last_request = now;
    if end == own.total_bytes {
        return Ok(Step::Import(mem::take(bytes)));
    }
    Ok(Step::Answer(LogImportAnswer::PartTaken(LogImportTaken {
        id: own.id.clone(),
        total_bytes: own.total_bytes,
        taken: end,
    })))
}

#[cfg(test)]
mod tests;

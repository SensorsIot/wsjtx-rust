//! The answers of both links: each with its status (WsjtRustShack::StatusRule), and a refusal with
//! its code, its field and its message ('CL-003-12').

use wsjt_rust_settings::{FaultyField, Json};
use wsjt_rust_ui::{ActAnswer, AnswerItem, Features};

use crate::log_import::{LogImportAnswer, LogImportRefusal};

pub(crate) const FORBIDDEN_ORIGIN: &str = "forbiddenOrigin";
pub(crate) const INVALID_JSON: &str = "invalidJSON";
pub(crate) const INVALID_REQUEST: &str = "invalidRequest";
pub(crate) const NOT_FOUND: &str = "notFound";
pub(crate) const REQUEST_TOO_LARGE: &str = "requestTooLarge";
pub(crate) const UNKNOWN_COMMAND: &str = "unknownCommand";
pub(crate) const UNSUPPORTED_MEDIA_TYPE: &str = "unsupportedMediaType";
pub(crate) const UNSUPPORTED_VERSION: &str = "unsupportedVersion";
const BUSY: &str = "busy";
const OUT_OF_RANGE: &str = "outOfRange";
const STATE_CONFLICT: &str = "stateConflict";

/// An answer as the operator link gives it and the agent link carries it on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LinkAnswer {
    /// The HTTP status.
    pub(crate) status: u16,
    /// The members of its one JSON object, without `v`.
    pub(crate) features: Features,
}

impl LinkAnswer {
    /// The refusal of a check of the links, with the field at fault where there is one.
    pub(crate) fn refusal(code: &'static str, field: Option<FaultyField>) -> Self {
        let mut features = vec![text("code", code)];
        if let Some(field) = field.filter(|field| !field.path.is_empty()) {
            features.push(text("field", &field.path));
        }
        features.push(text("message", message(code)));
        LinkAnswer {
            status: status(code),
            features,
        }
    }

    /// The answer of an act's owner.
    pub(crate) fn act(answer: ActAnswer) -> Self {
        Self::given(answer, 200)
    }

    /// The answer of a log_import ('CL-003-13').
    pub(crate) fn log_import(answer: LogImportAnswer) -> Self {
        let (status, taken) = match answer {
            LogImportAnswer::Reserved(taken) => (201, taken),
            LogImportAnswer::ReservedAgain(taken) => (200, taken),
            LogImportAnswer::PartTaken(taken) => (202, taken),
            LogImportAnswer::Imported(answer) => return Self::given(answer, 201),
            LogImportAnswer::Refused(refusal) => {
                let (code, field) = match refusal {
                    LogImportRefusal::InvalidRequest(field) => (INVALID_REQUEST, Some(field)),
                    LogImportRefusal::OutOfRange => (OUT_OF_RANGE, None),
                    LogImportRefusal::RequestTooLarge => (REQUEST_TOO_LARGE, None),
                    LogImportRefusal::StateConflict => (STATE_CONFLICT, None),
                    LogImportRefusal::Busy => (BUSY, None),
                    LogImportRefusal::NotFound => (NOT_FOUND, None),
                };
                return Self::refusal(code, field);
            }
        };
        LinkAnswer {
            status,
            features: taken.json(),
        }
    }

    fn given(answer: ActAnswer, taken: u16) -> Self {
        match answer {
            ActAnswer::Given => LinkAnswer {
                status: taken,
                features: Vec::new(),
            },
            ActAnswer::NotFound => Self::refusal(NOT_FOUND, None),
            ActAnswer::Item(item) => Self::item(&item, taken),
        }
    }

    fn item(item: &AnswerItem, taken: u16) -> Self {
        let Some(code) = item.code() else {
            return LinkAnswer {
                status: taken,
                features: item.json(),
            };
        };
        refused_item(
            &code,
            item.name().as_str(),
            item.json(),
            item.message().unwrap_or_default(),
        )
    }

    /// The body of the operator link's answer: `v` and the features.
    pub(crate) fn body(self) -> String {
        self.json().text()
    }

    /// The same body as JSON.
    pub(crate) fn json(self) -> Json {
        let mut members = vec![("v".to_owned(), Json::Number("1".to_owned()))];
        members.extend(self.features);
        Json::Object(members)
    }
}

/// The refusal or failure an owner's item is. The feature that became its code does not go twice; an
/// item without one has its own name as its code.
fn refused_item(code: &str, item: &str, features: Features, message: &str) -> LinkAnswer {
    let mut members = vec![text("code", code)];
    let named_by_itself = first_small(item) == code;
    members.extend(features.into_iter().filter(|(name, _)| {
        named_by_itself || !["code", "reason", "refusal_reason"].contains(&name.as_str())
    }));
    members.push(text("message", message));
    LinkAnswer {
        status: status(code),
        features: members,
    }
}

/// The item's name with a small first letter, from the one in snake case (`operatingModeRefused`).
fn first_small(snake: &str) -> String {
    let mut name = String::with_capacity(snake.len());
    for (at, word) in snake.split('_').enumerate() {
        let (first, rest) = word.split_at(word.len().min(1));
        if at == 0 {
            name.push_str(first);
        } else {
            name.push_str(&first.to_ascii_uppercase());
        }
        name.push_str(rest);
    }
    name
}

fn text(name: &str, value: &str) -> (String, Json) {
    (name.to_owned(), string(value))
}

/// A JSON object of these members.
pub(crate) fn object<const N: usize>(members: [(&str, Json); N]) -> Json {
    Json::Object(
        members
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

/// A JSON text.
pub(crate) fn string(value: &str) -> Json {
    Json::String(value.to_owned())
}

/// A JSON number.
pub(crate) fn number(value: impl std::fmt::Display) -> Json {
    Json::Number(value.to_string())
}

/// WsjtRustShack::StatusRule.
pub(crate) fn status(code: &str) -> u16 {
    match code {
        UNSUPPORTED_VERSION | OUT_OF_RANGE => 400,
        FORBIDDEN_ORIGIN => 403,
        NOT_FOUND => 404,
        REQUEST_TOO_LARGE => 413,
        UNSUPPORTED_MEDIA_TYPE => 415,
        "storageUnavailable" => 503,
        _ if code.starts_with("invalid") => 400,
        _ => 409,
    }
}

/// The one fixed text of a code of the links: the cause, and the next step where there is one.
pub(crate) fn message(code: &str) -> &'static str {
    match code {
        FORBIDDEN_ORIGIN => {
            "The request came from another address than the server's; open the page at the \
             server's own address."
        }
        INVALID_JSON => "The message is not JSON.",
        INVALID_REQUEST => {
            "The request is not of its form; correct the field named and give it again."
        }
        NOT_FOUND => {
            "There is nothing under this name now; look at what is shown and choose again."
        }
        REQUEST_TOO_LARGE => "The request is larger than the server takes; give less at once.",
        UNKNOWN_COMMAND => "The socket does not know this type of message.",
        UNSUPPORTED_MEDIA_TYPE => {
            "The request is not given as JSON; give it as application/json without a coding."
        }
        UNSUPPORTED_VERSION => {
            "The request is of another version than the server's; load the page again."
        }
        BUSY => "Another log file is being uploaded; wait until it has ended and try again.",
        OUT_OF_RANGE => "The file is empty; choose a file with QSOs in it.",
        STATE_CONFLICT => "The request does not fit how far the upload is; upload the file again.",
        _ => "The request was refused.",
    }
}

#[cfg(test)]
mod tests;

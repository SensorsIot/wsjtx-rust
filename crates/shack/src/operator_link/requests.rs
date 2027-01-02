//! An act as both links take it: its body read ('CL-003-08') and given to its owner.

use std::sync::Arc;

use wsjt_rust_settings::{FaultyField, FromJson, Json, StationLetter};
use wsjt_rust_ui::{BodyLimit, Features, ShackAct, ShackActName, StationAct, StationActName};

use super::answers::{LinkAnswer, INVALID_REQUEST, NOT_FOUND, UNSUPPORTED_VERSION};
use super::{UiAct, UisSeam};
use crate::limits::link_limits;
use crate::log_import::{LogImportRequest, LogUpload};

/// The act a request names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ActName {
    Shack(ShackActName),
    /// With the OwnStation as the request names it, which can be no letter of an OwnStation.
    OwnStation(String, StationActName),
}

impl ActName {
    /// The most bytes of its body.
    pub(crate) fn body_bytes_max(&self) -> usize {
        match match self {
            ActName::Shack(name) => name.body_limit(),
            ActName::OwnStation(_, name) => name.body_limit(),
        } {
            BodyLimit::Control => link_limits::CONTROL_BYTES,
            BodyLimit::Settings => link_limits::SETTINGS_BYTES,
            BodyLimit::Upload => link_limits::UPLOAD_BYTES_MAX as usize,
        }
    }
}

/// The way back of an answer to its request.
pub(crate) type LinkAnswered = Box<dyn FnOnce(LinkAnswer) + Send>;

/// Reads the body and gives the act to its owner; the answer comes at once or later.
pub(crate) fn give(
    uis: &Arc<dyn UisSeam>,
    log_upload: &LogUpload,
    name: ActName,
    body: Json,
    answered: LinkAnswered,
) {
    match read(uis, name, body) {
        Err(refusal) => answered(refusal),
        Ok(Act::LogImport(request)) => log_upload.request(
            request,
            Box::new(|answer| answered(LinkAnswer::log_import(answer))),
        ),
        Ok(Act::Ui(act)) => uis.act(act, Box::new(|answer| answered(LinkAnswer::act(answer)))),
    }
}

enum Act {
    LogImport(LogImportRequest),
    Ui(UiAct),
}

fn read(uis: &Arc<dyn UisSeam>, name: ActName, body: Json) -> Result<Act, LinkAnswer> {
    let body = features(body)?;
    let invalid = |field| LinkAnswer::refusal(INVALID_REQUEST, Some(field));
    match name {
        ActName::Shack(ShackActName::LogImport) => LogImportRequest::read(body)
            .map(Act::LogImport)
            .map_err(invalid),
        ActName::Shack(name) => ShackAct::read(name, body)
            .map(|act| Act::Ui(UiAct::Shack(act)))
            .map_err(invalid),
        ActName::OwnStation(own_station, name) => {
            // The form is checked before the OwnStation, so a body is read for an OwnStation that
            // cannot be too: as one for A, with the OwnStation it names standing for A.
            let letter = letter(&own_station);
            let body = match letter {
                Some(_) => body,
                None => as_for_a(&own_station, body),
            };
            let act = StationAct::read(name, letter.unwrap_or(StationLetter::A), body)
                .map_err(invalid)?;
            match letter.filter(|&letter| uis.has_station(letter)) {
                Some(letter) => Ok(Act::Ui(UiAct::OwnStation(letter, act))),
                None => Err(LinkAnswer::refusal(NOT_FOUND, None)),
            }
        }
    }
}

fn as_for_a(own_station: &str, mut body: Features) -> Features {
    for (name, value) in &mut body {
        if let ("station_letter", Json::String(given)) = (name.as_str(), value) {
            if given == own_station {
                *given = "A".to_owned();
            } else if given == "A" {
                *given = "B".to_owned();
            }
        }
    }
    body
}

/// The features of a body, whose `v` is the constant 1.
///
/// `v` is checked before the features, since a body of another version can have others.
fn features(body: Json) -> Result<Features, LinkAnswer> {
    let invalid = |field| LinkAnswer::refusal(INVALID_REQUEST, Some(field));
    let EachNameOnce(body) = EachNameOnce::from_json(body).map_err(invalid)?;
    let Json::Object(mut members) = body else {
        return Err(LinkAnswer::refusal(INVALID_REQUEST, None));
    };
    let v = || FaultyField::default().in_member("v");
    let Some(at) = members.iter().position(|(name, _)| name == "v") else {
        return Err(invalid(v()));
    };
    match members.remove(at).1 {
        Json::Number(number) if number == "1" => Ok(members),
        Json::Number(number) if is_integer(&number) => {
            Err(LinkAnswer::refusal(UNSUPPORTED_VERSION, Some(v())))
        }
        _ => Err(invalid(v())),
    }
}

/// A JSON value in which no object has one name twice.
struct EachNameOnce(Json);

impl FromJson for EachNameOnce {
    fn read(json: Json) -> Result<Self, FaultyField> {
        Ok(EachNameOnce(json))
    }
}

/// Whether a JSON number is written without fraction and exponent.
pub(crate) fn is_integer(number: &str) -> bool {
    number
        .strip_prefix('-')
        .unwrap_or(number)
        .bytes()
        .all(|byte| byte.is_ascii_digit())
}

/// The letter a text is, A to F.
pub(crate) fn letter(text: &str) -> Option<StationLetter> {
    LETTERS
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, letter)| *letter)
}

/// The text of a letter.
pub(crate) fn letter_text(letter: StationLetter) -> &'static str {
    match letter {
        StationLetter::A => "A",
        StationLetter::B => "B",
        StationLetter::C => "C",
        StationLetter::D => "D",
        StationLetter::E => "E",
        StationLetter::F => "F",
    }
}

/// Every letter, with its text.
pub(crate) const LETTERS: [(&str, StationLetter); 6] = [
    ("A", StationLetter::A),
    ("B", StationLetter::B),
    ("C", StationLetter::C),
    ("D", StationLetter::D),
    ("E", StationLetter::E),
    ("F", StationLetter::F),
];

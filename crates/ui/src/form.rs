//! The JSON of what crosses the links, as WstxSettings::SettingsFiles writes a value ('CL-003-08').
//!
//! A feature is a member under its name in snake case; an absent one has no member; one that can
//! have more than one value is an array. A frequency or an offset is its number of Hz, under the
//! name of its feature (`frequency`, not `frequency_hz`).

use crate::flows::{
    AnswerItem, ShackAct, ShackActName, ShackItem, ShackValue, StationAct, StationActName,
    StationItem, StationValue,
};
use serde_json::{Map, Value};

/// The features of an item, by their names; without `v`, which the link adds and checks.
pub type Features = Map<String, Value>;

/// A body that is not of the form of its act (`invalidRequest`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InvalidField {
    /// The path of the fault in the body, its names joined by "."; an unknown member first, then
    /// a missing one, then one of the wrong kind.
    pub path: String,
}

impl ShackAct {
    /// The act of a request's name and body; a member no feature has is a fault.
    pub fn read(name: ShackActName, body: Features) -> Result<Self, InvalidField> {
        todo!()
    }
}

impl StationAct {
    /// The act of a request's name and body; a member no feature has is a fault.
    pub fn read(name: StationActName, body: Features) -> Result<Self, InvalidField> {
        todo!()
    }
}

impl ShackValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Value {
        todo!()
    }
}

impl StationValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Value {
        todo!()
    }
}

impl ShackItem {
    /// The features of the item.
    pub fn json(&self) -> Features {
        todo!()
    }
}

impl StationItem {
    /// The features of the item. A RankedMessage in it stands for its decoded message by
    /// `message_number` alone, and a RankedList for each of its RankedMessages by
    /// `message_number` and `dxpedition_addressee`: the page has the messages themselves, each
    /// sent once.
    pub fn json(&self) -> Features {
        todo!()
    }
}

impl AnswerItem {
    /// The features of the item, the request it answers (its `ref item`) left out.
    pub fn json(&self) -> Features {
        todo!()
    }

    /// The code of a refusal or a failure: its item's code or reason, else the item's name with a
    /// small first letter (`operatingModeRefused`); absent for an item that is neither.
    pub fn code(&self) -> Option<String> {
        todo!()
    }

    /// The one fixed text of the refusal's or the failure's code and reason ('CL-003-12').
    pub fn message(&self) -> Option<&'static str> {
        todo!()
    }
}

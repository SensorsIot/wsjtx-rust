//! The JSON of what crosses the links, as WstxSettings::SettingsFiles writes a value ('CL-003-08').
//!
//! A feature is a member under its name in snake case; an absent one has no member; one that can
//! have more than one value is an array. A frequency or an offset is its number of Hz, under the
//! name of its feature (`frequency`, not `frequency_hz`). A value the settings keep has the form
//! wstx_settings::ToJson and wstx_settings::FromJson give it.

use crate::flows::{
    AnswerItem, ShackAct, ShackActName, ShackItem, ShackValue, StationAct, StationActName,
    StationValue,
};
use crate::part::SourcedItem;
use wstx_settings::{FaultyField, Json, StationLetter};

/// The features of an item, by their names; without `v`, which the link adds and checks.
pub type Features = Vec<(String, Json)>;

impl ShackAct {
    /// The act of a request's name and body, else the first fault (`invalidRequest`): a member no
    /// feature has, then a missing one, then one of the wrong kind.
    ///
    /// Not for `log_import`: the body of each of them is a part of the act, and the link gives the
    /// act with the file whole (WstxShack 'CL-003-13').
    pub fn read(name: ShackActName, body: Features) -> Result<Self, FaultyField> {
        todo!()
    }
}

impl StationAct {
    /// The act of a request's name and body at the station, else the first fault
    /// (`invalidRequest`), as ShackAct::read; after them a `station_letter` that is not `station`;
    /// and last, of a `set_log_fields`, a `tx_power` that is no positive decimal of at most 16
    /// characters, then a `propagation_mode` that is no value of the ADIF enumeration Propagation
    /// Mode, in capitals (WstxShack::OwnStation). An absent one of the two is no fault.
    pub fn read(
        name: StationActName,
        station: StationLetter,
        body: Features,
    ) -> Result<Self, FaultyField> {
        todo!()
    }
}

impl ShackValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Json {
        todo!()
    }
}

impl StationValue {
    /// The value; `null` where it is absent, so that a page drops the one it had.
    pub fn json(&self) -> Json {
        todo!()
    }
}

impl ShackItem {
    /// The features of the item.
    pub fn json(&self) -> Features {
        todo!()
    }
}

impl SourcedItem {
    /// The features of the item, with `source` where the item has one.
    ///
    /// A RankedMessage carries its decoded message whole, and a RankedList its PeriodDecoded. A
    /// RankedMessage inside a RankedList is shorter: `message_number`, `dxpedition_addressee`,
    /// `rank`, `result_kind`, `grey`, `why` and `contest_result`, and its `decoded_message` whole
    /// only where that names no other station, since ranking gives no other RankedMessage of it.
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

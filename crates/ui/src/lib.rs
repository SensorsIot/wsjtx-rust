//! WstxUI: the ShackUI, the StationUI of each station, and the BrowserPage that shows them.
//!
//! A UI here is what its owners gave it and what it asks of them. How that looks is the page's, in
//! `page/`; how it gets there is the links', in `wstx-shack`. The one list of what crosses
//! WstxUI::UIPort, with the name of each act, value and item, is `flows`.

#![forbid(unsafe_code)]
// The bodies are not written yet; this line goes with the last todo!().
#![allow(unused_variables)]

mod flows;
mod form;
mod limits;
mod neighbours;
mod page;
mod part;
mod port;

pub use flows::{
    AnswerItem, AnswerItemName, BodyLimit, ShackAct, ShackActName, ShackItem, ShackItemName,
    ShackValue, ShackValueName, StationAct, StationActName, StationItem, StationItemName,
    StationValue, StationValueName,
};
pub use form::Features;
pub use limits::rx_frequency_rows;
pub use neighbours::{
    OperatingModeRefused, SelectionEnd, SetLogFields, SetOperatingMode, SetSpecialActivity,
    SetStrategyOrContest, StrategySelectionRefused,
};
pub use page::{PageFile, BUILD_PLACE, INDEX, PAGE_FILES};
pub use part::{
    LinksSeam, ShackOwnersSeam, ShackUI, ShackUISeams, SourcedItem, StationOwnersSeam, StationUI,
    StationUISeams,
};
pub use port::{
    ActAnswer, ActId, EmergencyHaltRequest, MostWantedListDate, OffReason, PauseStations,
    RankedMessageRef, SetAuto, ShackCloseAnswer, ShackCloseQuestion, ShackCloseRequest,
    StartStations, StationChosen, TransmitCondition,
};

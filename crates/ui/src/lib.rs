//! WsjtRustUI: the ShackUI, the StationUI of each OwnStation, and the BrowserPage that shows them.
//!
//! A UI here is what its owners gave it and what it asks of them. How that looks is the page's, in
//! `page/`; how it gets there is the links', in `wsjt-rust-shack`. The one list of what crosses
//! WsjtRustUI::UIPort, with the name of each act, value and item, is `flows`.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
mod flows;
mod form;
mod limits;
mod neighbours;
mod page;
mod part;
mod port;

pub use flows::{
    AnswerItem, AnswerItemName, BodyLimit, RxFrequencyEmptied, ShackAct, ShackActName, ShackValue,
    ShackValueName, StationAct, StationActName, StationItem, StationItemName, StationValue,
    StationValueName,
};
pub use form::Features;
pub use limits::rx_frequency_rows;
pub use neighbours::{
    OperatingModeRefused, SetLogFields, SetOperatingMode, SetOperatingStrategy, SetSpecialActivity,
    StrategySelectionRefused,
};
pub use page::{browser_page, PageFile, BUILD_PLACE, INDEX, PAGE_FILES};
pub use part::{
    LinksSeam, ShackOwnersSeam, ShackUI, ShackUISeams, SourcedItem, StationLinksSeam,
    StationOwnersSeam, StationUI, StationUISeams,
};
pub use port::{
    ActAnswer, ActId, EmergencyHaltRequest, MostWantedListDate, OffReason, RankedMessageRef,
    SetAuto, ShackCloseAnswer, StationChosen, TransmitCondition,
};

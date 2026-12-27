//! The definitions that cross the ports of ManualSelector.

use wsjt_rust_ranking::RankedMessage;

#[derive(Debug, Clone, PartialEq)]
pub struct StationChosen {
    pub ranked_message: RankedMessage,
}

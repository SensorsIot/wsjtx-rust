//! WstxSettings: Club Log's MostWantedList and the items of mostWantedListPort.

use crate::country::AnswerBody;

/// WstxSettings::MostWantedList.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedList {
    /// date.
    pub date: String,
    /// rows.
    pub rows: Vec<MostWantedRow>,
    /// unmapped.
    pub unmapped: i64,
}

/// WstxSettings::MostWantedRow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MostWantedRow {
    /// mostWantedRank.
    pub most_wanted_rank: i64,
    /// adifNumber.
    pub adif_number: i64,
}

/// WstxSettings::MostWantedQuery.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedQuery {
    /// sourceUrl.
    pub source_url: String,
    /// answerMaxSeconds.
    pub answer_max_seconds: i64,
}

impl MostWantedQuery {
    /// sourceUrl.
    pub const SOURCE_URL: &str = "https://clublog.org/mostwanted.php?api=1";
    /// answerMaxSeconds.
    pub const ANSWER_MAX_SECONDS: i64 = 20;
}

/// WstxSettings::MostWantedDownload.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedDownload {
    /// status.
    pub status: Option<i64>,
    /// body.
    pub body: Option<AnswerBody>,
}

//! WstxSettings: Club Log's MostWantedList and the items of mostWantedListPort.

use std::collections::HashSet;

use crate::country::{dxcc_entity_numbers, AnswerBody};
use crate::json::{self, Json};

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

/// The identity of one MostWantedQuery, by which its MostWantedDownload names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MostWantedQueryId(pub u64);

/// WstxSettings::MostWantedQuery.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedQuery {
    /// The query's identity.
    pub query: MostWantedQueryId,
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

/// The failure detail of a download without a status of 200 and a body, the first that holds
/// ('CL-039-30', 'CL-055-06'); else its body.
pub(crate) fn download_body(
    status: Option<i64>,
    body: Option<&AnswerBody>,
) -> Result<&[u8], String> {
    match (status, body) {
        (None, None) => Err("no connection".to_owned()),
        (None, Some(_)) => Err("no status line".to_owned()),
        (Some(s), _) if s != 200 => Err(format!("status {s}")),
        (Some(_), None) => Err("no body".to_owned()),
        (Some(_), Some(b)) => Ok(&b.bytes),
    }
}

/// The detail of a fetch whose answer did not come in time.
pub(crate) const NO_ANSWER: &str = "no answer";

/// The detail of a body that is no MostWantedList.
pub(crate) const NOT_A_LIST: &str = "the reply is not a Most Wanted list";

/// The rows of Club Log's answer, in the order of their rank; `None` where it is no list.
pub(crate) fn read_most_wanted(body: &[u8]) -> Option<Vec<MostWantedRow>> {
    let text = std::str::from_utf8(body).ok()?;
    let Json::Object(members) = json::parse(text)? else {
        return None;
    };
    let mut rows = Vec::with_capacity(members.len());
    for (name, value) in &members {
        let rank = whole(name).filter(|r| *r >= 1)?;
        let adif = match value {
            Json::String(s) => whole(s),
            Json::Number(n) => whole(n),
            _ => None,
        }
        .filter(|a| (1..=9999).contains(a))?;
        rows.push(MostWantedRow {
            most_wanted_rank: rank,
            adif_number: adif,
        });
    }
    rows.sort_by_key(|r| r.most_wanted_rank);
    form_ok(&rows).then_some(rows)
}

/// A whole number written in decimal digits only: no sign, no leading 0, no fraction and no
/// exponent ('CL-039-30').
pub(crate) fn whole(text: &str) -> Option<i64> {
    if text.is_empty()
        || text.len() > 18
        || text.starts_with('0')
        || !text.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    text.parse().ok()
}

/// At least one row, in the order of their rank, each positive, no rank and no ADIF number
/// twice.
fn form_ok(rows: &[MostWantedRow]) -> bool {
    let mut numbers = HashSet::new();
    !rows.is_empty()
        && rows
            .windows(2)
            .all(|w| w[0].most_wanted_rank < w[1].most_wanted_rank)
        && rows.iter().all(|r| {
            r.most_wanted_rank >= 1
                && (1..=9999).contains(&r.adif_number)
                && numbers.insert(r.adif_number)
        })
}

/// The rows whose ADIF number no name of DXCCEntityNumbers carries.
pub(crate) fn unmapped(rows: &[MostWantedRow]) -> i64 {
    let numbers = dxcc_entity_numbers();
    rows.iter()
        .filter(|r| !numbers.iter().any(|&(_, n)| n == r.adif_number))
        .count() as i64
}

/// A kept MostWantedList held to its form, its unmapped counted anew; `None` where it is not
/// of its form.
pub(crate) fn kept_list(list: &MostWantedList) -> Option<MostWantedList> {
    let date_ok = list.date.len() == 10 && crate::rules::date_like(&list.date);
    (date_ok && form_ok(&list.rows)).then(|| MostWantedList {
        date: list.date.clone(),
        rows: list.rows.clone(),
        unmapped: unmapped(&list.rows),
    })
}

/// The UTC date of a moment in ms of UTC, YYYY-MM-DD.
pub(crate) fn utc_date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;

/// WstxSettings::MostWantedDownload.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MostWantedDownload {
    /// query.
    pub query: MostWantedQueryId,
    /// status.
    pub status: Option<i64>,
    /// body.
    pub body: Option<AnswerBody>,
}

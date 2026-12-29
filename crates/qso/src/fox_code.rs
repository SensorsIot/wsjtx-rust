//! The codes of Foxes and what the Fox verifier says of them ('CL-024-07').

use wsjt_rust_bandpicture::DecodedMessage;

use crate::port::{
    FoxCheckResult, FoxVerificationAnswer, FoxVerificationQuery, FoxVerificationResult,
};
use crate::utc;

/// The offset of a SuperFox's signal.
const SUPER_FOX_OFFSET_HZ: i64 = 750;

const CODE_DIGITS: usize = 6;

/// How long a query is remembered: longer than its answer may take, also when the shack time is
/// set meanwhile.
const REMEMBERED_MS: i64 = 60_000;

/// Twice the period of FT8, the only OperatingMode of a Hound.
const PERIODS_OF_BOTH_PARITIES_MS: i64 = 30_000;

/// A query sent, with the message its code came in.
#[derive(Debug)]
struct Open {
    query: FoxVerificationQuery,
    sent_ms: i64,
    period_start_ms: i64,
    offset_hz: i64,
    /// Its answer has come. It stays, so that the same message decoded again asks nothing.
    answered: bool,
}

/// The queries sent and the results kept.
#[derive(Debug, Default)]
pub struct FoxChecks {
    open: Vec<Open>,
    results: Vec<FoxVerificationResult>,
}

impl FoxChecks {
    /// The query for the code in a message, remembered until its answer comes.
    pub fn query_for(
        &mut self,
        message: &DecodedMessage,
        now_ms: i64,
    ) -> Option<FoxVerificationQuery> {
        let (fox_callsign, code, is_super_fox) = code_in(&message.content)?;
        self.open
            .retain(|open| (now_ms - open.sent_ms).abs() <= REMEMBERED_MS);
        if self.open.iter().any(|open| {
            open.period_start_ms == message.period_start_ms
                && open.query.fox_callsign == fox_callsign
                && open.query.code == code
        }) {
            return None;
        }
        let query = FoxVerificationQuery {
            fox_callsign,
            period_start_utc: utc::date_and_time(now_ms, message.period_start_ms),
            code,
        };
        self.open.push(Open {
            answered: false,
            query: query.clone(),
            sent_ms: now_ms,
            period_start_ms: message.period_start_ms,
            offset_hz: if is_super_fox {
                SUPER_FOX_OFFSET_HZ
            } else {
                message.frequency_hz.round() as i64
            },
        });
        Some(query)
    }

    /// The queries still open are forgotten.
    pub fn forget_queries(&mut self) {
        self.open.clear();
    }

    /// Takes an answer. True: it says verified.
    pub fn take(&mut self, answer: &FoxVerificationAnswer) -> bool {
        let Some(open) = self
            .open
            .iter_mut()
            .find(|open| !open.answered && open.query == answer.query)
        else {
            return false;
        };
        open.answered = true;
        if !(200..300).contains(&answer.status) {
            return false;
        }
        let result = if answer.body.ends_with(" VERIFIED") {
            FoxCheckResult::Verified
        } else if answer.body.ends_with(" INVALID") {
            FoxCheckResult::Invalid
        } else {
            return false;
        };
        let kept = FoxVerificationResult {
            result,
            fox_callsign: open.query.fox_callsign.clone(),
            period_start_ms: open.period_start_ms,
            offset_hz: open.offset_hz,
        };
        // WSJT-X writes a verification line to decoded text and ALL.TXT. Keep the result
        // separately so the page can associate it with the right decode without turning
        // a service response into a message heard on the band.
        self.keep(kept);
        result == FoxCheckResult::Verified
    }

    /// The results kept.
    pub fn results(&self) -> &[FoxVerificationResult] {
        &self.results
    }

    fn keep(&mut self, result: FoxVerificationResult) {
        let period = result.period_start_ms;
        let same_parity = |kept: &FoxVerificationResult| {
            (kept.period_start_ms - period) % PERIODS_OF_BOTH_PARITIES_MS == 0
        };
        if self
            .results
            .iter()
            .any(|kept| same_parity(kept) && kept.period_start_ms > period)
        {
            return;
        }
        self.results
            .retain(|kept| !same_parity(kept) || kept.period_start_ms == period);
        self.results.push(result);
    }
}

/// The callsign, the code and whether it is a SuperFox's; None for a message without a code or
/// with the code that says nothing.
fn code_in(content: &str) -> Option<(String, String, bool)> {
    let content = content.trim();
    let (callsign, code, is_super_fox) = if let Some(rest) = content.strip_prefix("$VERIFY$") {
        let mut words = rest.split_ascii_whitespace();
        let (callsign, code) = (words.next()?, words.next()?);
        if words.next().is_some() {
            return None;
        }
        (callsign.replace(['<', '>'], ""), code, true)
    } else {
        let (callsign, code) = content.split_once('.')?;
        (callsign.to_string(), code, false)
    };
    let longest = if is_super_fox { 13 } else { 6 };
    let is_callsign = (2..=longest).contains(&callsign.len())
        && callsign
            .bytes()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || (is_super_fox && c == b'/'));
    let is_code = code.len() == CODE_DIGITS
        && code.bytes().all(|c| c.is_ascii_digit())
        && code.bytes().any(|c| c != b'0');
    (is_callsign && is_code).then(|| (callsign, code.to_string(), is_super_fox))
}

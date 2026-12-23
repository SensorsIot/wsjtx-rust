use std::cmp::Ordering;

use wsjt_rust_ranking::{ContestRankingResult, RankedMessage, RankingResultKind};

use super::contest_order;
use crate::part::tests::{cq, ranked};

fn worth(
    kind: RankingResultKind,
    new_multiplier: bool,
    points: Option<u32>,
    snr_db: i32,
) -> RankedMessage {
    let mut result = ranked(cq("K1ABC", 0, 1000.0), 0);
    result.result_kind = Some(kind);
    result.contest_result = Some(ContestRankingResult {
        duplicate_qso: false,
        new_multiplier,
        points,
    });
    result.decoded_message.snr_db = snr_db;
    result
}

#[test]
fn each_key_of_the_contest_order_decides_before_the_next() {
    use RankingResultKind::{CallsOwnCallsign, Candidate, Wanted};
    let in_order = [
        worth(Wanted, false, None, -20),
        worth(CallsOwnCallsign, false, None, -20),
        worth(Candidate, true, None, -20),
        worth(Candidate, false, Some(2), -20),
        worth(Candidate, false, Some(1), 0),
        worth(Candidate, false, Some(1), -5),
        worth(Candidate, false, None, 10),
    ];
    for pair in in_order.windows(2) {
        assert_eq!(contest_order(&pair[0], &pair[1]), Ordering::Less);
    }
}

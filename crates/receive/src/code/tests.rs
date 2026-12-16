use super::*;
use crate::callsign_table::CallsignTable;
use crate::pack::pack;

/// The tables published with the protocol, apart from WSJT-X's copies.
const PUBLISHED_GENERATOR: &str =
    include_str!("../../../../fixtures/decoder/protocol-data/generator.dat");
const PUBLISHED_PARITY: &str =
    include_str!("../../../../fixtures/decoder/protocol-data/parity.dat");

const NOTHING_KNOWN: Codeword = [false; CODE_BITS];
const FULL_EFFORT: CodeEffort = CodeEffort::OrderedStatistics(2);

fn message(text: &str) -> Payload {
    pack(text, &CallsignTable::default())
        .expect("a text")
        .payload
}

fn bits(codeword: &[bool]) -> String {
    let digit = |&bit: &bool| if bit { '1' } else { '0' };
    codeword.iter().map(digit).collect()
}

/// Likelihoods of a codeword with errors at the given bits.
fn likelihoods(codeword: &Codeword, size: f32, wrong: &[usize], wrong_size: f32) -> Likelihoods {
    std::array::from_fn(|bit| {
        let sign = if codeword[bit] { 1.0 } else { -1.0 };
        // Sizes that differ from bit to bit order the bits by their reliability.
        let spread = 1.0 + (bit * 37 % 101) as f32 / 1000.0;
        if wrong.contains(&bit) {
            -sign * wrong_size * spread
        } else {
            sign * size * spread
        }
    })
}

#[test]
fn the_tables_are_the_published_ones() {
    let is_row =
        |line: &&str| line.len() == MESSAGE_BITS && !line.contains(|c| c != '0' && c != '1');
    let rows: Vec<u128> = PUBLISHED_GENERATOR
        .lines()
        .map(str::trim)
        .filter(is_row)
        .map(|line| u128::from_str_radix(line, 2).expect("a row") << 1)
        .collect();
    assert_eq!(rows, GENERATOR);

    let checks: Vec<Vec<u8>> = PUBLISHED_PARITY
        .lines()
        .filter_map(|line| line.split_whitespace().map(|n| n.parse().ok()).collect())
        .filter(|numbers: &Vec<u8>| numbers.len() == 3)
        .collect();
    assert_eq!(checks, CHECKS_OF_BIT);
}

#[test]
fn a_codeword_is_the_one_of_ft8code() {
    let codeword = encode(message("CQ K1ABC FN42"));
    assert_eq!(bits(&codeword[77..91]), "00101100101110");
    assert_eq!(
        bits(&codeword[91..]),
        "10101000001001000110111100001111000000111010010110111110100110100100001010010100110"
    );
}

#[test]
fn propagation_repairs_weak_errors() {
    let payload = message("K1ABC W9XYZ R-09");
    let codeword = encode(payload);
    let wrong = [3, 17, 40, 66, 90, 111, 140, 171];
    let received = likelihoods(&codeword, 3.0, &wrong, 1.0);
    let found = decode(&received, &NOTHING_KNOWN, CodeEffort::Propagation).expect("the message");
    assert_eq!(found.payload, payload);
    assert_eq!(found.hard_errors, 8);
    assert!((8.0..9.0).contains(&found.distance));
}

#[test]
fn ordered_statistics_repair_up_to_two_reliable_errors() {
    let payload = message("K1ABC W9XYZ R-09");
    let codeword = encode(payload);
    let known = [false; CODE_BITS];
    let clean = likelihoods(&codeword, 3.0, &[], 0.0);
    let by_size = |received: &Likelihoods| {
        let found = ordered_statistics(received, &known);
        (message_of(&found.0), found.1)
    };
    assert_eq!(by_size(&clean), (Some(payload), 0));
    let wrong = likelihoods(&codeword, 3.0, &[5, 120], 3.1);
    assert_eq!(by_size(&wrong), (Some(payload), 2));
}

#[test]
fn noise_and_a_wrong_checksum_give_no_message() {
    let noise: Likelihoods = std::array::from_fn(|bit| (bit * 7919 % 211) as f32 / 50.0 - 2.1);
    assert!(decode(&noise, &NOTHING_KNOWN, FULL_EFFORT).is_none());

    let payload = message("CQ K1ABC FN42");
    let wrong = payload.0 << CHECKSUM_BITS | u128::from(checksum(payload) ^ 1);
    let received = likelihoods(&encode_bits(wrong), 3.0, &[], 0.0);
    assert!(decode(&received, &NOTHING_KNOWN, FULL_EFFORT).is_none());
}

#[test]
fn a_known_bit_is_never_turned() {
    let codeword = encode(message("CQ K1ABC FN42"));
    let mut received = likelihoods(&codeword, 1.0, &[], 0.0);
    let mut known = NOTHING_KNOWN;
    for bit in 0..29 {
        known[bit] = true;
        received[bit] = if codeword[bit] { 9.0 } else { -9.0 };
    }
    for bit in (40..170).step_by(9) {
        received[bit] = -0.5 * received[bit];
    }
    let found = decode(&received, &known, FULL_EFFORT).expect("the message");
    assert_eq!(found.codeword[..], codeword[..]);
}

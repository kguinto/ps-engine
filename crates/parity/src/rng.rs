//! Showdown's two random number generators, and how it turns their numbers into
//! results.

use std::fmt;
use std::str::FromStr;

/// One of Showdown's generators, at some point in its sequence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Generator {
    /// The default: `ChaCha20`, in the way libsodium uses it.
    Sodium([u8; 32]),
    /// The one in the games from generation 5.
    Gen5(u64),
}

impl Generator {
    /// The next number.
    pub fn next_number(&mut self) -> u32 {
        match self {
            Self::Sodium(state) => {
                let block = chacha20_block(state, *b"LibsodiumDRG");
                state.copy_from_slice(&block[..32]);
                u32::from_be_bytes([block[32], block[33], block[34], block[35]])
            }
            Self::Gen5(state) => {
                *state = state
                    .wrapping_mul(0x5D58_8B65_6C07_8965)
                    .wrapping_add(0x0026_9EC3);
                (*state >> 32) as u32
            }
        }
    }

    /// A number from 0 up to, but not including, `n`. Showdown's `random(n)`.
    pub fn below(&mut self, n: u32) -> u32 {
        scale(self.next_number(), n)
    }

    /// Whether something with a chance of `numerator` in `denominator` happens.
    /// Showdown's `randomChance`.
    pub fn chance(&mut self, numerator: u32, denominator: u32) -> bool {
        self.below(denominator) < numerator
    }

    /// Puts a list in a random order, as Showdown does to break speed ties.
    ///
    /// # Panics
    ///
    /// If the list has more than 2³² items.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for start in 0..items.len().saturating_sub(1) {
            let left = u32::try_from(items.len() - start).expect("a short list");
            items.swap(start, start + self.below(left) as usize);
        }
    }
}

/// Turns a generator's number into a result from 0 up to, but not including, `n`.
#[must_use]
pub const fn scale(number: u32, n: u32) -> u32 {
    ((number as u64 * n as u64) >> 32) as u32
}

/// Text that isn't a seed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseSeedError(String);

impl fmt::Display for ParseSeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a seed: {:?}", self.0)
    }
}

impl std::error::Error for ParseSeedError {}

/// Reads a seed as Showdown writes it: `sodium,` or `gen5,` and some hex, or four
/// decimal numbers.
///
/// Showdown quietly turns anything it can't read into zeros. Here it's an error.
impl FromStr for Generator {
    type Err = ParseSeedError;

    fn from_str(seed: &str) -> Result<Self, Self::Err> {
        let error = || ParseSeedError(seed.to_owned());
        if let Some(hex) = seed.strip_prefix("sodium,") {
            if hex.len() > 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(error());
            }
            // A short seed is filled up with zeros on the right.
            let hex = format!("{hex:0<64}");
            let mut state = [0; 32];
            for (i, byte) in state.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| error())?;
            }
            Ok(Self::Sodium(state))
        } else if let Some(hex) = seed.strip_prefix("gen5,") {
            if hex.len() != 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(error());
            }
            u64::from_str_radix(hex, 16)
                .map(Self::Gen5)
                .map_err(|_| error())
        } else {
            let parts: Vec<u16> = seed
                .split(',')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| error())?;
            let [a, b, c, d] = parts[..] else {
                return Err(error());
            };
            let state = [a, b, c, d]
                .into_iter()
                .fold(0, |state, part| state << 16 | u64::from(part));
            Ok(Self::Gen5(state))
        }
    }
}

/// Writes the generator's state as the seed that would continue from it.
impl fmt::Display for Generator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sodium(state) => {
                f.write_str("sodium,")?;
                state.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
            }
            Self::Gen5(state) => {
                let part = |n: u32| state >> (n * 16) & 0xFFFF;
                write!(f, "{},{},{},{}", part(3), part(2), part(1), part(0))
            }
        }
    }
}

/// The first block of `ChaCha20`'s output (RFC 8439), with the counter at 0.
fn chacha20_block(key: &[u8; 32], nonce: [u8; 12]) -> [u8; 64] {
    let word = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
    let mut start = [0; 16];
    start[0] = 0x6170_7865;
    start[1] = 0x3320_646e;
    start[2] = 0x7962_2d32;
    start[3] = 0x6b20_6574;
    for (i, bytes) in key.chunks_exact(4).enumerate() {
        start[4 + i] = word(bytes);
    }
    for (i, bytes) in nonce.chunks_exact(4).enumerate() {
        start[13 + i] = word(bytes);
    }

    let mut state = start;
    for _ in 0..10 {
        for i in 0..4 {
            quarter_round(&mut state, [i, 4 + i, 8 + i, 12 + i]);
        }
        for i in 0..4 {
            let diagonal = [i, 4 + (i + 1) % 4, 8 + (i + 2) % 4, 12 + (i + 3) % 4];
            quarter_round(&mut state, diagonal);
        }
    }

    let mut out = [0; 64];
    for ((bytes, a), b) in out.chunks_exact_mut(4).zip(state).zip(start) {
        bytes.copy_from_slice(&a.wrapping_add(b).to_le_bytes());
    }
    out
}

fn quarter_round(state: &mut [u32; 16], [a, b, c, d]: [usize; 4]) {
    for (add_to, add, mix, by) in [(a, b, d, 16), (c, d, b, 12), (a, b, d, 8), (c, d, b, 7)] {
        state[add_to] = state[add_to].wrapping_add(state[add]);
        state[mix] = (state[mix] ^ state[add_to]).rotate_left(by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// Output from Showdown, written by `harness/src/rng-reference.ts`.
    #[derive(Deserialize)]
    struct Reference {
        generators: Vec<Sequence>,
        helpers: Vec<Helpers>,
    }

    #[derive(Deserialize)]
    struct Sequence {
        seed: String,
        /// The seed before any numbers, as Showdown writes it back.
        first: String,
        numbers: Vec<u32>,
        last: String,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Helpers {
        seed: String,
        random: Vec<u32>,
        range: Vec<u32>,
        chance: Vec<bool>,
        shuffle: Vec<Vec<u8>>,
        shuffle_part: Vec<Vec<u8>>,
    }

    fn reference() -> Reference {
        serde_json::from_str(include_str!("../../../parity/reference/rng.json")).unwrap()
    }

    #[test]
    fn numbers_match_showdowns() {
        let generators = reference().generators;
        assert!(!generators.is_empty());
        for expected in generators {
            let seed = &expected.seed;
            let mut generator: Generator = seed.parse().unwrap();
            assert_eq!(generator.to_string(), expected.first, "{seed}");
            for (i, number) in expected.numbers.into_iter().enumerate() {
                assert_eq!(generator.next_number(), number, "{seed}, number {i}");
            }
            assert_eq!(generator.to_string(), expected.last, "{seed}");
        }
    }

    #[test]
    fn results_match_showdowns() {
        let helpers = reference().helpers;
        assert!(!helpers.is_empty());
        for expected in helpers {
            let mut generator: Generator = expected.seed.parse().unwrap();
            for n in expected.random {
                assert_eq!(generator.below(100), n);
            }
            for n in expected.range {
                assert_eq!(85 + generator.below(16), n);
            }
            for yes in expected.chance {
                assert_eq!(generator.chance(1, 3), yes);
            }
            for items in expected.shuffle {
                let mut ours = [0, 1, 2, 3, 4, 5];
                generator.shuffle(&mut ours);
                assert_eq!(ours[..], items);
            }
            for items in expected.shuffle_part {
                let mut ours = [0, 1, 2, 3, 4, 5];
                generator.shuffle(&mut ours[1..4]);
                assert_eq!(ours[..], items);
            }
        }
    }

    #[test]
    fn a_seed_that_was_written_continues_the_sequence() {
        for seed in ["sodium,01", "gen5,0123456789abcdef"] {
            let mut generator: Generator = seed.parse().unwrap();
            generator.next_number();
            let mut copy: Generator = generator.to_string().parse().unwrap();
            assert_eq!(copy.next_number(), generator.next_number());
        }
    }

    #[test]
    fn other_text_isnt_a_seed() {
        for seed in [
            "",
            "sodium",
            "sodium,xyz",
            "gen5,123",
            "gen5,+123456789abcde",
            "1,2,3",
            "1,2,3,65536",
            "gen4,1",
        ] {
            assert!(seed.parse::<Generator>().is_err(), "{seed:?} was accepted");
        }
        assert!(
            format!("sodium,{}", "0".repeat(66))
                .parse::<Generator>()
                .is_err()
        );
    }

    #[test]
    fn scaling_covers_the_whole_range() {
        assert_eq!(scale(0, 100), 0);
        assert_eq!(scale(u32::MAX, 100), 99);
        assert_eq!(scale(u32::MAX, u32::MAX), u32::MAX - 1);
    }
}

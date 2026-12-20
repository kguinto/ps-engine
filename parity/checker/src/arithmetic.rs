//! How Showdown turns a random number into a result.
//!
//! Recordings hold the 32-bit numbers Showdown drew, so its random number
//! generators aren't needed here: only what it does with each number. Showdown
//! works in floating point; these use whole numbers and give the same results.
//! The tests compare them with `tests/arithmetic.json`, which Showdown wrote.

/// A result from 0 up to, but not including, `n`. Showdown's `random(n)`.
///
/// Showdown works this out in floating point, which is exact for `n` up to 2²¹.
/// A battle's rolls are far smaller than that.
#[must_use]
pub const fn random(number: u32, n: u32) -> u32 {
    ((number as u64 * n as u64) >> 32) as u32
}

/// A result from `from` up to, but not including, `to`. Showdown's `random(from, to)`.
///
/// # Panics
///
/// If `to` is less than `from`.
#[must_use]
pub const fn random_range(number: u32, from: u32, to: u32) -> u32 {
    assert!(from <= to, "a range can't end before it starts");
    from + random(number, to - from)
}

/// Whether something with a chance of `numerator` in `denominator` happens.
/// Showdown's `randomChance`.
#[must_use]
pub const fn chance(number: u32, numerator: u32, denominator: u32) -> bool {
    random(number, denominator) < numerator
}

/// One of `items`, or `None` if there aren't any. Showdown's `sample`.
#[must_use]
pub fn sample<T>(number: u32, items: &[T]) -> Option<&T> {
    let count = u32::try_from(items.len()).ok()?;
    items.get(random(number, count) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// Output from Showdown, written by `parity/harness/src/arithmetic-reference.ts`.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reference {
        random: Vec<Case<u32, u32>>,
        range: Vec<Case<[u32; 2], u32>>,
        chance: Vec<Case<[u32; 2], bool>>,
        sample: Vec<Case<Vec<String>, String>>,
    }

    /// What one call gave for each of several random numbers.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Case<A, R> {
        args: A,
        results: Vec<(u32, R)>,
    }

    fn reference() -> Reference {
        serde_json::from_str(include_str!("../tests/arithmetic.json")).unwrap()
    }

    /// Checks every result, and that there are some.
    fn check<A: std::fmt::Debug, R: PartialEq + std::fmt::Debug>(
        cases: Vec<Case<A, R>>,
        ours: impl Fn(u32, &A) -> R,
    ) {
        assert!(!cases.is_empty());
        for Case { args, results } in cases {
            assert!(!results.is_empty(), "{args:?}");
            for (number, expected) in results {
                assert_eq!(ours(number, &args), expected, "{args:?}, number {number}");
            }
        }
    }

    #[test]
    fn random_matches_showdowns() {
        check(reference().random, |number, &n| random(number, n));
    }

    #[test]
    fn random_range_matches_showdowns() {
        check(reference().range, |number, &[from, to]| {
            random_range(number, from, to)
        });
    }

    #[test]
    fn chance_matches_showdowns() {
        check(reference().chance, |number, &[numerator, denominator]| {
            chance(number, numerator, denominator)
        });
    }

    #[test]
    fn sample_matches_showdowns() {
        check(reference().sample, |number, items| {
            sample(number, items).unwrap().clone()
        });
    }

    #[test]
    fn nothing_can_be_picked_from_an_empty_list() {
        assert_eq!(sample::<u8>(0, &[]), None);
    }

    #[test]
    #[should_panic(expected = "a range can't end before it starts")]
    fn a_backwards_range_is_refused() {
        let _ = random_range(0, 5, 2);
    }
}

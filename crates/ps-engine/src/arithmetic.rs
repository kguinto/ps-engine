//! Showdown's arithmetic: how it turns random numbers into results, how it chains and
//! applies multipliers, and how it rounds a fraction of a value.
//!
//! **Random numbers.** The engine is given the 32-bit numbers Showdown would have drawn,
//! so only what Showdown does with each is needed: [`random`], [`random_range`],
//! [`chance`] and [`sample`]. The tests compare them with
//! `parity/checker/tests/arithmetic.json`, which `parity/harness` has Showdown write.
//!
//! **Multipliers.** Showdown keeps a multiplier as a fraction of 4096. Effects that
//! answer the same question chain theirs together, rounding to the nearest 4096th each
//! time (`chain` and `chainModify`), and the result is applied once, rounding halves down
//! (`modify`). Some effects apply theirs straight away instead, such as a sandstorm's
//! boost to Special Defense, which is rounded on its own before anything is chained.
//! That's [`Modifier`].
//!
//! **Fractions.** A fraction of a value is cut to a whole number in one of two ways:
//! [`trunc_fraction`] rounds down, as `trunc` and an integer division do, and
//! [`round_fraction`] to the nearest, halves up, as `Math.round` does. For a share of HP,
//! Showdown also makes sure a share that isn't 0 is at least 1 (`clampIntRange(x, 1)`),
//! which [`hp_share`] and [`hp_share_rounded`] do, naming the rounding at the call.
//!
//! Showdown works in floating point, but every value here is a whole number, or a
//! whole number of 4096ths, and these give the same results with whole numbers.

/// A multiplier, in 4096ths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Modifier(u32);

impl Modifier {
    /// No change.
    pub const ONE: Self = Self(4096);
    /// ×1.5.
    pub const ONE_AND_A_HALF: Self = Self(6144);
    /// ×0.5.
    pub const HALF: Self = Self(2048);
    /// ×2.
    pub const DOUBLE: Self = Self(8192);
    /// ×0.25, for Parental Bond's second hit.
    pub const QUARTER: Self = Self(1024);
    /// ×0.75, for a move that hits more than one target.
    pub const THREE_QUARTERS: Self = Self(3072);
    /// ×1.3, written by Showdown as 5325/4096: a terrain's boost.
    pub const TERRAIN: Self = Self(5325);
    /// ×1.3, written by Showdown as 5325/4096 too: a gem's boost. Its own name, so that a
    /// change to one doesn't change the other.
    pub const GEM: Self = Self(5325);
    /// ×1.2, written by Showdown as 4915/4096: the boost of items such as Charcoal to
    /// moves of their type.
    pub const TYPE_BOOST: Self = Self(4915);

    /// A multiplier of so many 4096ths, as Showdown writes some: `[5325, 4096]`.
    pub const fn of(in_4096ths: u32) -> Self {
        Self(in_4096ths)
    }

    /// The multiplier in 4096ths.
    pub const fn in_4096ths(self) -> u32 {
        self.0
    }

    /// This and another together, rounded to the nearest 4096th, halves up: Showdown's
    /// `chain` and `chainModify`.
    #[must_use]
    pub const fn chain(self, next: Self) -> Self {
        Self((self.0 * next.0 + 2048) >> 12)
    }

    /// A value times this, rounded to the nearest whole number, halves down:
    /// Showdown's `modify`.
    pub const fn apply(self, value: u32) -> u32 {
        // Showdown: trunc((trunc(value * modifier) + 2048 - 1) / 4096).
        let product = value as u64 * self.0 as u64;
        // A multiplier is at most a few times 4096, so the result fits.
        #[allow(clippy::cast_possible_truncation)]
        let result = ((product + 2047) / 4096) as u32;
        result
    }
}

/// A result from 0 up to, but not including, `n`. Showdown's `random(n)`.
///
/// Showdown works this out in floating point, which is exact for `n` up to 2²¹.
/// A battle's rolls are far smaller than that.
#[must_use]
pub(crate) const fn random(number: u32, n: u32) -> u32 {
    ((number as u64 * n as u64) >> 32) as u32
}

/// A result from `from` up to, but not including, `to`. Showdown's `random(from, to)`.
///
/// # Panics
///
/// If `to` is less than `from`.
#[must_use]
#[allow(
    dead_code,
    reason = "no roll draws from a range yet; the reference test checks it"
)]
pub(crate) const fn random_range(number: u32, from: u32, to: u32) -> u32 {
    assert!(from <= to, "a range can't end before it starts");
    from + random(number, to - from)
}

/// Whether something with a chance of `numerator` in `denominator` happens.
/// Showdown's `randomChance`.
#[must_use]
pub(crate) const fn chance(number: u32, numerator: u32, denominator: u32) -> bool {
    random(number, denominator) < numerator
}

/// One of `items`, or `None` if there aren't any. Showdown's `sample`.
#[must_use]
pub(crate) fn sample<T>(number: u32, items: &[T]) -> Option<&T> {
    let count = u32::try_from(items.len()).ok()?;
    items.get(random(number, count) as usize)
}

/// `value * numerator / denominator`, rounded down: Showdown's `trunc`, or an integer
/// division.
#[must_use]
pub(crate) const fn trunc_fraction(value: u32, numerator: u32, denominator: u32) -> u32 {
    let result = value as u64 * numerator as u64 / denominator as u64;
    // A fraction of at most one is the common case, and callers keep the rest in range.
    #[allow(clippy::cast_possible_truncation)]
    let result = result as u32;
    result
}

/// `value * numerator / denominator`, rounded to the nearest, halves up: Showdown's
/// `Math.round`.
#[must_use]
pub(crate) const fn round_fraction(value: u32, numerator: u32, denominator: u32) -> u32 {
    let result =
        (value as u64 * numerator as u64 * 2 + denominator as u64) / (denominator as u64 * 2);
    #[allow(clippy::cast_possible_truncation)]
    let result = result as u32;
    result
}

/// A share of a Pokémon's HP (or of a damage dealt), `numerator` over `denominator` of
/// `value`, rounded down and at least 1: Showdown's
/// `clampIntRange(value * numerator / denominator, 1)`, which it writes as a division such
/// as `maxhp / 16`. The result is 0 only when the share is exactly 0.
#[must_use]
pub(crate) fn hp_share(value: impl Into<u32>, numerator: u32, denominator: u32) -> u32 {
    let value = value.into();
    let amount = trunc_fraction(value, numerator, denominator);
    // A share that isn't exactly 0 is at least 1.
    if amount == 0 && value != 0 && numerator != 0 {
        1
    } else {
        amount
    }
}

/// As [`hp_share`], but rounded to the nearest, halves up, as Showdown does where it
/// writes `clampIntRange(Math.round(x), 1)`: recoil and Struggle's recoil. Where it
/// rounds without clamping (a drain, a move's `heal`), use [`round_fraction`]: a share
/// that rounds to 0 stays 0.
///
/// A `value` of 0 gives 1, which is fine: recoil follows damage dealt, so it's never asked
/// for after 0 damage, and Showdown's clamp gives 1 there too.
#[must_use]
pub(crate) fn hp_share_rounded(value: impl Into<u32>, numerator: u32, denominator: u32) -> u32 {
    round_fraction(value.into(), numerator, denominator).max(1)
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
        serde_json::from_str(include_str!(
            "../../../parity/checker/tests/arithmetic.json"
        ))
        .unwrap()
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

    #[test]
    fn a_share_of_hp_rounds_down_but_not_to_nothing() {
        assert_eq!(hp_share(100_u16, 1, 16), 6);
        assert_eq!(hp_share(8_u16, 1, 16), 1);
        assert_eq!(hp_share(0_u16, 1, 16), 0);
        assert_eq!(hp_share(100_u16, 0, 16), 0);
    }

    #[test]
    fn a_rounded_share_rounds_halves_up() {
        // 10 / 4 = 2.5, and 9 / 4 = 2.25.
        assert_eq!(hp_share_rounded(10_u16, 1, 4), 3);
        assert_eq!(hp_share_rounded(9_u16, 1, 4), 2);
        // Recoil is at least 1, a drain isn't.
        assert_eq!(hp_share_rounded(1_u16, 1, 4), 1);
        assert_eq!(round_fraction(1, 1, 4), 0);
        assert_eq!(round_fraction(7, 3, 2), 11);
        assert_eq!(trunc_fraction(7, 3, 2), 10);
    }

    #[test]
    fn halves_round_down_when_applied() {
        // 5 × 1.5 = 7.5.
        assert_eq!(Modifier::ONE_AND_A_HALF.apply(5), 7);
        // 7 × 1.5 = 10.5.
        assert_eq!(Modifier::ONE_AND_A_HALF.apply(7), 10);
        assert_eq!(Modifier::HALF.apply(3), 1);
        assert_eq!(Modifier::THREE_QUARTERS.apply(37), 28);
        assert_eq!(Modifier::ONE.apply(123), 123);
    }

    #[test]
    fn chains_round_halves_up() {
        assert_eq!(Modifier::ONE.chain(Modifier::TERRAIN), Modifier::TERRAIN);
        // 6144 × 5325 / 4096 = 7987.5.
        assert_eq!(
            Modifier::ONE_AND_A_HALF.chain(Modifier::TERRAIN),
            Modifier(7988)
        );
    }
}

//! Multipliers in 4096ths, rounded as Showdown rounds them.
//!
//! Showdown keeps a multiplier as a fraction of 4096. Effects that answer the same
//! question chain theirs together, rounding to the nearest 4096th each time (`chain`
//! and `chainModify`), and the result is applied once, rounding halves down (`modify`).
//! Some effects apply theirs straight away instead, such as a sandstorm's boost to
//! Special Defense, which is rounded on its own before anything is chained.
//!
//! Showdown works in floating point, but every value here is a whole number of 4096ths
//! or a whole number times one, so whole numbers give the same results.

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

#[cfg(test)]
mod tests {
    use super::*;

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

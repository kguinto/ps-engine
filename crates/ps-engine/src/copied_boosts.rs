//! Copying a foe's raises, as Mirror Herb and Opportunist do: the raises noted, and
//! when they're made.
//!
//! Each notes the raises in every change to a foe's stats, as Showdown's
//! `onFoeAfterBoost` (`after_boost.rs`), adding each stat's to what it already holds:
//! the change as capped and as the foe's effects left it, so a stat already at +6
//! adds nothing. A change made by either of them isn't noted, so two can't copy each
//! other back and forth. The raises wait in the effect's own state, Opportunist's in
//! its ability's ([`crate::AbilityState`]) and Mirror Herb's in its item's
//! ([`ItemState`]), in the order each stat was first noted, which is the order they're
//! made in. They're made at the next of these: when anyone comes in, after anyone's
//! move, after anyone Mega Evolves, and at the end of the turn, whichever comes first
//! (`effects/abilities/opportunist.rs`, `effects/items/mirrorherb.rs`).
//!
//! Leaving the field forgets them, as does losing the ability or item.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::stat_changes::Attempt;
use crate::{AbilityId, BoostStat, Effect, ItemId};

/// Raises copied from foes and waiting to be made, each stat once, in the order each was
/// first noted.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<(BoostStat, i8)>", into = "Vec<(BoostStat, i8)>")]
pub struct CopiedBoosts {
    len: u8,
    changes: [(BoostStat, i8); 7],
}

impl CopiedBoosts {
    /// None noted.
    pub const NONE: Self = Self {
        len: 0,
        changes: [(BoostStat::Atk, 0); 7],
    };

    /// The raises, in the order each stat was first noted.
    #[must_use]
    pub fn changes(&self) -> &[(BoostStat, i8)] {
        &self.changes[..usize::from(self.len)]
    }

    /// Whether none is noted.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Adds `by` to what's noted for `stat`.
    fn add(&mut self, stat: BoostStat, by: i8) {
        let len = usize::from(self.len);
        if let Some(entry) = self.changes[..len].iter_mut().find(|(s, _)| *s == stat) {
            entry.1 = entry.1.saturating_add(by);
        } else if len < self.changes.len() {
            self.changes[len] = (stat, by);
            self.len += 1;
        }
    }

    /// Notes the raises in a foe's change, as Showdown's `onFoeAfterBoost` for Mirror
    /// Herb and Opportunist. Says whether any was noted.
    pub(crate) fn note(&mut self, attempt: &Attempt) -> bool {
        let mut noted = false;
        for &(stat, change) in &attempt.changes {
            if change > 0 {
                self.add(stat, change);
                noted = true;
            }
        }
        noted
    }
}

// Only the raises noted, as the trace shows them, not the unused end of the array.
impl std::fmt::Debug for CopiedBoosts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.changes()).finish()
    }
}

impl Default for CopiedBoosts {
    fn default() -> Self {
        Self::NONE
    }
}

impl From<Vec<(BoostStat, i8)>> for CopiedBoosts {
    fn from(changes: Vec<(BoostStat, i8)>) -> Self {
        let mut copied = Self::NONE;
        for (stat, by) in changes {
            copied.add(stat, by);
        }
        copied
    }
}

impl From<CopiedBoosts> for Vec<(BoostStat, i8)> {
    fn from(copied: CopiedBoosts) -> Self {
        copied.changes().to_vec()
    }
}

/// What a Pokémon's item keeps of its own, as Showdown's `itemState`, for the items that
/// need it. Changing or losing the item, or leaving the field, clears it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemState {
    /// The raises Mirror Herb has copied from foes and not yet made: Showdown's `boosts`,
    /// with `ready` set while any is noted.
    #[serde(default)]
    pub copied: CopiedBoosts,
}

impl ItemState {
    /// Nothing kept, as an item starts.
    pub const NONE: Self = Self {
        copied: CopiedBoosts::NONE,
    };
}

/// Whether a change to a foe's stats is one to copy: not one made by Mirror Herb or
/// Opportunist themselves.
pub(crate) fn to_copy(attempt: &Attempt) -> bool {
    let copier = match attempt.effect {
        Effect::Ability(id) => id == AbilityId::new("opportunist").expect("an ability"),
        Effect::Item(id) => id == ItemId::new("mirrorherb").expect("an item"),
        Effect::Move(_) | Effect::Condition(_) => false,
    };
    !copier
}

impl Battle<'_> {
    /// Whether anything stops a Mirror Herb's copied raises being made as Showdown makes
    /// them. Showdown names as their cause whoever the event that made them was about,
    /// which the engine doesn't keep, and that only counts when Contrary turns them into
    /// drops and a Flower Veil beside the holder might keep them out.
    pub(crate) fn copied_drops_unsure(&self, holder: crate::PokemonId) -> bool {
        let contrary = AbilityId::new("contrary").expect("an ability");
        let flower_veil = AbilityId::new("flowerveil").expect("an ability");
        self.state.pokemon(holder).ability() == contrary
            && self
                .allies_and_self(holder)
                .into_iter()
                .any(|ally| self.state.pokemon(ally).ability() == flower_veil)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_to_a_stat_already_noted_and_keeps_first_order() {
        let mut copied = CopiedBoosts::NONE;
        copied.add(BoostStat::Spe, 1);
        copied.add(BoostStat::Atk, 2);
        copied.add(BoostStat::Spe, 1);
        assert_eq!(
            copied.changes(),
            &[(BoostStat::Spe, 2), (BoostStat::Atk, 2)]
        );
    }

    #[test]
    fn holds_every_stat_once() {
        let mut copied = CopiedBoosts::NONE;
        for stat in crate::Boosts::STATS.into_iter().chain(crate::Boosts::STATS) {
            copied.add(stat, 1);
        }
        assert_eq!(copied.changes().len(), crate::Boosts::STATS.len());
        assert!(copied.changes().iter().all(|&(_, by)| by == 2));
    }

    #[test]
    fn saves_as_a_list_in_order() {
        let copied = CopiedBoosts::from(vec![(BoostStat::Def, 1), (BoostStat::Spd, 1)]);
        let json = serde_json::to_string(&copied).expect("it serializes");
        assert_eq!(json, r#"[["def",1],["spd",1]]"#);
        let back: CopiedBoosts = serde_json::from_str(&json).expect("it deserializes");
        assert_eq!(back, copied);
        assert_eq!(CopiedBoosts::default(), CopiedBoosts::NONE);
    }
}

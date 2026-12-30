//! Whose effects an event on a Pokémon asks, as Showdown's `findEventHandlers` decides
//! before it looks at any effect.
//!
//! For an event on a Pokémon, with a source or without one, Showdown asks:
//!
//! - the Pokémon's own effects (`on…`), and its side's conditions, only while the
//!   Pokémon or the source is still on the field (`target.isActive || source?.isActive`,
//!   [`Battle::is_active`]). A Pokémon stops being on the field as its faint is told, not
//!   as its HP reaches 0, so one waiting to faint, as the user of Self-Destruct is, still
//!   counts, and one revived in its slot by Revival Blessing doesn't until it switches
//!   back in. Once neither is, as when Misty Explosion has knocked out its user and a
//!   target, that target's effects aren't asked at all, so they can't tie with anyone's.
//! - in the same case, the effects of its allies, itself among them, for allies and for
//!   anyone (`onAlly…`, `onAny…`), and of its foes, for foes and for anyone (`onFoe…`,
//!   `onAny…`), but only of those with HP left (`side.allies()`, `side.foes()`). A
//!   Pokémon at 0 HP is left out as soon as its HP reaches 0, even while it waits to
//!   faint: the user of Self-Destruct no longer has No Guard's `onAnyAccuracy`, and the
//!   user of Struggle that its recoil knocked out no longer has White Herb's
//!   `onAnyAfterMove`.
//! - the source's effects for a source (`onSource…`), whether or not either is on the
//!   field, and the field's.
//!
//! [`Battle::event_holders`] gives the first two, and every event that asks an
//! `onAny…`, `onAlly…` or `onFoe…` handler, or that asks the effects of several
//! targets at once, as `AfterMoveSecondary` does, collects its handlers through it, so
//! the rule is in one place. Once a handler's turn comes, the event runner
//! (`event_runner.rs`) still asks whether it acts (`effects::still_acts`), as Showdown's
//! `runEvent` does through `ignoringAbility` and `ignoringItem`: a holder that has fainted
//! by then ignores its ability, and its item for every event but `Start`, `SwitchIn` and
//! `TakeItem`, so a Mega Stone still can't be taken from it.
//!
//! Events Showdown runs with `fieldEvent`, such as `SwitchIn` and the end of the turn's,
//! aren't found this way: `fieldEvent` asks everyone on the field, whatever their HP,
//! and skips those that have fainted only as each runs (`switch_in.rs`, `end_of_turn.rs`).

use crate::battle::Battle;
use crate::{PokemonId, SideId};

/// Whose effects an event on a Pokémon asks, from [`Battle::event_holders`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EventHolders {
    /// Whether the Pokémon's own effects and its side's conditions are asked: whether the
    /// Pokémon or the event's source is still on the field.
    pub own: bool,
    /// The Pokémon on the field on its side with HP left, itself among them if it has
    /// any, from the left: whose `onAlly…` and `onAny…` handlers are asked. None unless
    /// `own`.
    pub allies: Vec<PokemonId>,
    /// Its foes on the field with HP left, from the left: whose `onFoe…` and `onAny…`
    /// handlers are asked. None unless `own`.
    pub foes: Vec<PokemonId>,
}

impl EventHolders {
    /// Everyone whose `onAny…` handlers are asked: the allies, then the foes, as Showdown
    /// finds them.
    pub(crate) fn anyone(&self) -> impl Iterator<Item = PokemonId> + '_ {
        self.allies.iter().chain(&self.foes).copied()
    }
}

impl Battle<'_> {
    /// Whose effects an event on `target` asks, with `source` as the event's source if it
    /// has one, as Showdown's `findEventHandlers` decides (see the module doc).
    pub(crate) fn event_holders(
        &self,
        target: PokemonId,
        source: Option<PokemonId>,
    ) -> EventHolders {
        let own = self.is_active(target) || source.is_some_and(|source| self.is_active(source));
        if !own {
            return EventHolders {
                own,
                allies: Vec::new(),
                foes: Vec::new(),
            };
        }
        EventHolders {
            own,
            allies: self.with_hp_left(target.side),
            foes: self.foes(target),
        }
    }

    /// The Pokémon on the field on a side with HP left, from the left: Showdown's
    /// `side.allies()`.
    pub(crate) fn with_hp_left(&self, side: SideId) -> Vec<PokemonId> {
        self.state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side == side && self.state.pokemon(*id).hp() > 0)
            .collect()
    }

    /// The Pokémon on the field on a Pokémon's side with HP left, itself among them:
    /// Showdown's `alliesAndSelf`.
    pub(crate) fn allies_and_self(&self, pokemon: PokemonId) -> Vec<PokemonId> {
        self.with_hp_left(pokemon.side)
    }

    /// The foes of a Pokémon that are on the field with HP left, from the left:
    /// Showdown's `foes`.
    pub(crate) fn foes(&self, pokemon: PokemonId) -> Vec<PokemonId> {
        self.with_hp_left(pokemon.side.foe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rolls, sample_battle};

    #[test]
    fn holders_drop_those_at_0_hp_and_everyone_once_target_and_source_have_fainted() {
        let (state, [p1a, p1b, p2a, p2b]) = sample_battle::at_speeds("leftovers", [1, 2, 3, 4]);
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let everyone = EventHolders {
            own: true,
            allies: vec![p1a, p1b],
            foes: vec![p2a, p2b],
        };
        assert_eq!(battle.event_holders(p1a, None), everyone);

        // At 0 HP but waiting to faint, as the user of Self-Destruct is, p1a is still on
        // the field, so its own effects are asked, but not among its allies'.
        battle.set_hp(p1a, 0);
        battle.queue_faint(p1a, Some(p1a), true);
        let waiting = battle.event_holders(p1a, None);
        assert!(waiting.own);
        assert_eq!(waiting.allies, vec![p1b]);
        assert_eq!(waiting.anyone().collect::<Vec<_>>(), vec![p1b, p2a, p2b]);

        // Once it has fainted, its effects are asked only while the source is on the
        // field.
        battle.faint_queue.clear();
        assert!(!battle.is_active(p1a));
        assert!(battle.event_holders(p1a, Some(p2a)).own);
        battle.set_hp(p2a, 0);
        let gone = battle.event_holders(p1a, Some(p2a));
        assert_eq!(
            gone,
            EventHolders {
                own: false,
                allies: Vec::new(),
                foes: Vec::new(),
            }
        );
    }
}

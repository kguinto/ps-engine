//! Quick Claw: sometimes lets its holder move before others with the same priority.
//!
//! Its `onFractionalPriority`, with priority -2 (after Stall's), rolls 1 in 5 for every
//! move as choices are made (`move_priority.rs`), and says so when it works, before the
//! turn's first line. Showdown rolls only if the fraction so far is at most 0, which it
//! always is: the event starts from 0, not the move's priority, and only Stall answers
//! before it. It rolls again for a move Instruct adds (`moves/instruct.rs`), the second
//! roll in the turn named `#2`. Its check for Mycelium Might is left out: that ability isn't ported, so a
//! battle with it stops as it comes in.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::move_priority::FractionalPriority;
use crate::{Arg, Effect, EffectMoment, ItemId, Moment, PokemonId, Question, RollId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    fractional_priority: Some(FractionalPriority {
        priority: -2,
        run: raise,
    }),
    ..Hooks::NONE
};

/// Raises the fraction to a tenth on a 1 in 5 roll, named after its holder and the item.
fn raise(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    fraction: i8,
) -> Result<Option<i8>, StepError> {
    if fraction > 0 {
        return Ok(None);
    }
    let quick_claw = ItemId::new("quickclaw").expect("an item");
    let user = battle
        .state
        .position(holder)
        .expect("a Pokémon choosing a move is on the field");
    let effect = Effect::Item(quick_claw).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user,
            effect,
            target: None,
            hit: None,
            stage: None,
        }),
        // A second roll in the turn, for the move Instruct adds, is `#2`.
        occurrence: battle.count_use(user, effect),
        question: Question::Activates,
    };
    if !battle.dice.chance(name, 1, 5)? {
        return Ok(None);
    }
    battle.add_activate(holder, Arg::Effect(Effect::Item(quick_claw)));
    Ok(Some(1))
}

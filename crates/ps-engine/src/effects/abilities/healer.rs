//! Healer: at the end of each turn, each ally next to its holder that has a status is
//! cured of it half the time.
//!
//! That's Champions' own `onResidual`, with a chance of 1 in 2 in place of the base
//! game's 3 in 10, in every patch checked; order 5 and sub-order 3 (`end_of_turn.rs`).
//! For each ally on the field with HP left and a status, it rolls, named after the
//! holder, the ability and the ally, `t3:p1a:healer:p1b:activates`; if it comes up, it
//! says `-activate|p1a: Audino|ability: Healer`, then cures the ally's status. Champions
//! battles have at most two Pokémon a side on the field, so every ally is next to it.

use crate::effects::{Hooks, Residual};
use crate::{AbilityId, Arg, Effect, Question};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 5,
        sub_order: 3,
        run: |battle, holder| {
            let ability = Effect::Ability(AbilityId::new("healer").expect("an ability"));
            for ally in battle.with_hp_left(holder.side) {
                if ally == holder || battle.state.pokemon(ally).status().is_none() {
                    continue;
                }
                let Some(name) = super::contact_status::roll_name(
                    battle,
                    holder,
                    ally,
                    ability,
                    Question::Activates,
                ) else {
                    continue;
                };
                if battle.dice.chance(name, 1, 2)? {
                    battle.add_activate(holder, Arg::Effect(ability));
                    battle.cure_status(ally);
                }
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

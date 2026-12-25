//! Shed Skin: at the end of each turn, a third of the time, its holder is cured of its
//! status.
//!
//! Showdown's `onResidual`, order 5 and sub-order 3 (`end_of_turn.rs`). If its holder has
//! HP and a status, it rolls 33 in 100, named after the holder and the ability,
//! `t3:p1a:shedskin:activates`; if it comes up, it says `-activate|p1a: Scrafty|ability:
//! Shed Skin`, then cures the status.

use crate::effects::{Hooks, Residual};
use crate::{AbilityId, Arg, Effect, EffectMoment, Moment, Question, RollId};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 5,
        sub_order: 3,
        run: |battle, holder| {
            let pokemon = battle.state.pokemon(holder);
            let Some(position) = battle.state.position(holder) else {
                return Ok(());
            };
            if pokemon.hp() == 0 || pokemon.status().is_none() {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("shedskin").expect("an ability"));
            let occurrence = battle.count_use(position, ability.name());
            let name = RollId {
                turn: battle.state.turn(),
                moment: Moment::Effect(EffectMoment {
                    user: position,
                    effect: ability.name(),
                    target: None,
                    hit: None,
                    stage: None,
                }),
                occurrence,
                question: Question::Activates,
            };
            if battle.dice.chance(name, 33, 100)? {
                battle.add_activate(holder, Arg::Effect(ability));
                battle.cure_status(holder);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

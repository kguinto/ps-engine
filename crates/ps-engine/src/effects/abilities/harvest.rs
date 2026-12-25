//! Harvest: at the end of each turn, its holder may grow back the berry it last ate:
//! always in sun, otherwise half the time.
//!
//! Showdown's `onResidual`, order 28 and sub-order 2 (`end_of_turn.rs`). Out of sun, it
//! rolls 1 in 2 first, whatever its holder holds, named after the holder and the ability,
//! `t3:p1a:harvest:activates`; in sun it rolls nothing. If that comes up, and its holder
//! has HP left, holds no item and its last item (`item_history.rs`) is a berry, the
//! holder gets that berry back, starting as it would as its holder came in
//! (`item_transfer.rs`), forgets it as its last item, and says
//! `-item|p1a: Trevenant|Cheri Berry|[from] ability: Harvest`. Showdown also counts
//! Desolate Land's sun, which isn't in Champions.

use super::sunny;
use crate::battle::Battle;
use crate::effects::{Hooks, Residual};
use crate::{
    AbilityId, Arg, Effect, EffectMoment, LineKind, Moment, PokemonId, Question, StepError,
};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run: harvest,
    }),
    ..Hooks::NONE
};

fn harvest(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let harvest = Effect::Ability(AbilityId::new("harvest").expect("an ability"));
    if !sunny(battle) {
        let Some(position) = battle.state.position(holder) else {
            return Ok(());
        };
        let moment = Moment::Effect(EffectMoment {
            user: position,
            effect: harvest.name(),
            target: None,
            hit: None,
            stage: None,
        });
        let name = battle.count_at(moment, Question::Activates);
        if !battle.dice.chance(name, 1, 2)? {
            return Ok(());
        }
    }
    let pokemon = battle.state.pokemon(holder);
    let Some(berry) = pokemon.last_item() else {
        return Ok(());
    };
    if pokemon.hp() == 0
        || pokemon.item().is_some()
        || battle.patch.items[berry.as_str()].is_berry != Some(true)
    {
        return Ok(());
    }
    battle.set_item(holder, berry)?;
    battle.update_item_history(holder, |history| history.last = None);
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(berry)),
        Arg::from_effect(harvest),
    ];
    battle.add(LineKind::Item, args);
    Ok(())
}

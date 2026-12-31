//! Battle Bond: the first time in a battle that Greninja's Battle Bond forme makes a
//! Pokémon faint with a move, its Attack, Special Attack and Speed go up by 1.
//!
//! Showdown's `onSourceAfterFaint`, run once the faint queue is resolved
//! (`after_faint.rs`), if a move made the last Pokémon in it faint. The holder has to be
//! Greninja-Bond, with HP left and a foe that hasn't fainted. It says
//! `-ability|p1a: Greninja|Battle Bond|boost` before the first stat that moves, a line
//! for each that does, then `-activate|p1a: Greninja|ability: Battle Bond`, even if none
//! moved. The holder keeps that it has acted for the rest of the battle, through
//! switching out (Showdown's `bondTriggered`), so it never acts again. A Pokémon that
//! takes the ability some other way isn't Greninja-Bond, so it gets nothing.
//!
//! Showdown's other handler, `onModifyMove`, makes Water Shuriken hit three times for
//! Greninja-Ash, which isn't in Champions: Greninja-Bond keeps its forme, so the move
//! hits as usual. A holder that has transformed into Greninja-Bond (`transform.rs`), which
//! copies the ability, gets nothing.

use crate::effects::Hooks;
use crate::{AbilityId, Arg, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    source_after_faint: Some(|battle, holder, _, by_move| {
        let pokemon = battle.state.pokemon(holder);
        if pokemon.per_battle_ability_state().battle_bond_used || !by_move {
            return Ok(());
        }
        if pokemon.species().as_str() != "greninjabond"
            || pokemon.transformed()
            || pokemon.hp() == 0
            || battle.left(holder.side.foe()) == 0
        {
            return Ok(());
        }
        let bond = Effect::Ability(AbilityId::new("battlebond").expect("an ability"));
        let raises = [
            (BoostStat::Atk, 1),
            (BoostStat::Spa, 1),
            (BoostStat::Spe, 1),
        ];
        battle.boost(holder, &raises, Some(holder), bond, false)?;
        battle.add_activate(holder, Arg::Effect(bond));
        battle.update_per_battle_ability_state(holder, |state| state.battle_bond_used = true);
        Ok(())
    }),
    ..Hooks::NONE
};

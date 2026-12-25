//! Receiver: as its holder's ally faints, its holder takes the ally's ability
//! (`ability_change.rs`).
//!
//! Showdown's `onAllyFaint`, in the `Faint` event (`faint.rs`), after the `faint` line and
//! before the fainted Pokémon's ability ends. It says `-ability|p1a: Passimian|Cursed
//! Body|Receiver|[from] ability: Receiver|[of] p1b: Gengar`, and the new ability starts,
//! as Psychic Surge sets its terrain. Nothing happens if its holder has no HP left, or the
//! ability can't be taken (`noreceiver`).

use ps_data::AbilityFlag;

use crate::effects::Hooks;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    ally_faint: Some(|battle, holder, fainted| {
        if battle.state.pokemon(holder).hp() == 0 {
            return Ok(());
        }
        let ability = battle.state.pokemon(fainted).ability();
        if battle.ability_has(ability, AbilityFlag::Noreceiver) {
            return Ok(());
        }
        let receiver = Effect::Ability(AbilityId::new("receiver").expect("an ability"));
        battle.set_ability(holder, ability, Some(fainted), receiver)?;
        Ok(())
    }),
    ..Hooks::NONE
};

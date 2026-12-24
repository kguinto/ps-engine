//! Focus Sash: used up to leave its holder with 1 HP when an attack would knock it out
//! from full HP. Damage from anything but an attack goes through. Showdown asks it after
//! the other effects that change damage taken (priority -40), such as Endure's.

use crate::battle::Battle;
use crate::effects::{Damage, Hooks};
use crate::{Effect, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: -40,
        run: |battle, holder, damage, cause| Some(hang_on(battle, holder, damage, cause)),
    }),
    ..Hooks::NONE
};

fn hang_on(battle: &mut Battle<'_>, holder: PokemonId, damage: u32, cause: Option<Effect>) -> u32 {
    let pokemon = battle.state.pokemon(holder);
    let hp = u32::from(pokemon.hp());
    if !crate::changes::by_move(cause)
        || hp != u32::from(pokemon.stats().hp)
        || damage < hp
        || !battle.use_item(holder)
    {
        return damage;
    }
    // The calculation this is in can't return an error.
    if let Err(error) = battle.use_up_item(holder) {
        battle.stop_later(error);
    }
    hp - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConditionId, MoveId, Rolls, SideId, sample_battle};

    const HOLDER: PokemonId = PokemonId {
        side: SideId::P1,
        index: 0,
    };

    /// The HP the holder has left after `cause` takes more than all of it.
    fn left_after(cause: Option<(Effect, PokemonId)>) -> u16 {
        let state = sample_battle::holding("focussash");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.damage(HOLDER, 10_000, cause);
        battle.state.pokemon(HOLDER).hp()
    }

    #[test]
    fn leaves_one_hp_after_an_attack_but_not_after_recoil_or_weather() {
        assert_eq!(left_after(None), 1);
        // Showdown's `effect.effectType === 'Move'` is false for these.
        for id in ["recoil", "sandstorm"] {
            let cause = Effect::Condition(ConditionId::new(id).expect("a condition"));
            assert_eq!(left_after(Some((cause, HOLDER))), 0, "{id}");
        }
        let hazard = Effect::Move(MoveId::new("stealthrock").expect("a move"));
        assert_eq!(left_after(Some((hazard, HOLDER))), 0);
    }
}

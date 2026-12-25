//! Fairy Aura: raises the power of everyone's Fairy attacks by about a third, shown when
//! its holder comes in.
//!
//! It acts on any attack aimed at someone other than its user, Showdown's
//! `onAnyBasePower`, at priority 20. With two on the field, only one boosts a move: the
//! first to act marks itself the move's `auraBooster`, for the rest of its use, on
//! every target and hit, and the others pass while that holder still has the ability
//! and is on the field (Showdown's `hasAbility`, which a move ignoring abilities doesn't
//! change). The mark is kept on the move being used (`broken_abilities.rs`). Aura Break
//! would turn it around, but isn't in Champions.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{BasePower, Hook, Hooks};
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            // Not shown when it comes in under a move that ignores abilities.
            if battle.suppressing_ability(holder) {
                return Ok(());
            }
            let fairy_aura = AbilityId::new("fairyaura").expect("an ability");
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(Effect::Ability(fairy_aura)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    any_base_power: Some(BasePower {
        priority: 20,
        run: |battle, holder, hit, _| {
            if hit.target == hit.user || hit.kind() != Some(TypeName::Fairy) {
                return Ok(None);
            }
            let Bearer::Pokemon(holder) = holder else {
                return Ok(None);
            };
            Ok(boosts(battle, holder).then_some(Modifier::of(5448)))
        },
    }),
    ..Hooks::NONE
};

/// Whether this holder's Fairy Aura is the one that boosts the move being used: it marks
/// itself the move's `auraBooster` unless the one marked still has Fairy Aura.
fn boosts(battle: &mut Battle<'_>, holder: PokemonId) -> bool {
    let state = &battle.state;
    // Every hit is of a move being used, or landing as Future Sight's does, so there is
    // always one to mark; with none, there is nothing to compare with.
    let Some(active) = battle.active_move.as_mut() else {
        return true;
    };
    let marked = active.aura_booster.filter(|&booster| {
        state.pokemon(booster).ability().as_str() == "fairyaura"
            && state.position(booster).is_some()
    });
    let booster = marked.unwrap_or(holder);
    active.aura_booster = Some(booster);
    booster == holder
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rolls, SideId};

    #[test]
    fn the_first_holder_boosts_the_move_until_it_loses_the_ability() {
        let state = crate::sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let first = PokemonId {
            side: SideId::P1,
            index: 0,
        };
        let second = PokemonId {
            side: SideId::P2,
            index: 0,
        };
        let fairy_aura = AbilityId::new("fairyaura").expect("an ability");
        battle.write_ability(first, fairy_aura);
        battle.write_ability(second, fairy_aura);
        let user = PokemonId {
            side: SideId::P1,
            index: 1,
        };
        battle.start_active_move(user, crate::MoveId::new("moonblast").expect("a move"));
        assert!(boosts(&mut battle, first));
        assert!(!boosts(&mut battle, second));
        // Still marked on the next target or hit, whichever acts first.
        assert!(!boosts(&mut battle, second));
        assert!(boosts(&mut battle, first));
        battle.write_ability(first, AbilityId::new("pressure").expect("an ability"));
        assert!(boosts(&mut battle, second));
        assert!(!boosts(&mut battle, first));
    }
}

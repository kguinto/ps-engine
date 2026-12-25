//! Leppa Berry: eaten once one of its holder's moves is out of PP, to give that move back
//! 10 PP, or 20 with Ripen, up to its maximum.
//!
//! Showdown checks whenever it checks for waiting effects (`onUpdate`), if its holder has
//! HP left. As it's eaten (`onEat`, run by
//! [`Battle::eat_berry`](crate::battle::Battle::eat_berry)), it picks the eater's first
//! move with no PP left, or failing that the first with any PP used, so a Pokémon that
//! eats it another way, as with Bug Bite, gets PP back for a move that has some left;
//! with every move at full PP it does nothing. The 20 PP with Ripen is the berry's own
//! check (Showdown's `onEat` asks `hasAbility('ripen')`), not Ripen's: Ripen has no PP
//! handler. Then it says `-activate|p1a:
//! Snorlax|item: Leppa Berry|Tackle|[consumed]`. Showdown's PP staleness, for its
//! endless-battle rule, isn't part of the engine.

use crate::effects::{Hook, Hooks};
use crate::{Arg, Effect, ItemId, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let pokemon = battle.state.pokemon(holder);
            if pokemon.hp() > 0 && pokemon.moves().iter().any(|slot| slot.pp == 0) {
                battle.eat_item(holder, holder)?;
            }
            Ok(())
        },
    }),
    eat: Some(|battle, eater, _, _| {
        let moves = battle.state.pokemon(eater).moves();
        let Some(slot) = moves
            .iter()
            .find(|slot| slot.pp == 0)
            .or_else(|| moves.iter().find(|slot| slot.pp < slot.max_pp))
            .copied()
        else {
            return Ok(());
        };
        let added = if battle.has_ability(eater, "ripen") {
            20
        } else {
            10
        };
        battle.set_pp(
            eater,
            slot.id,
            slot.pp.saturating_add(added).min(slot.max_pp),
        );
        let name = battle.patch.moves[slot.id.as_str()].name.clone();
        let leppa = Effect::Item(ItemId::new("leppaberry").expect("an item"));
        let args = vec![
            battle.pokemon_arg(eater),
            Arg::Effect(leppa),
            Arg::Text(name.into()),
            Arg::Text("[consumed]".into()),
        ];
        battle.add(LineKind::Activate, args);
        Ok(())
    }),
    ..Hooks::NONE
};

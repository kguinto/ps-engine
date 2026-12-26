//! Order Up: an attack that raises a stat of its user's, by the form of the Tatsugiri
//! inside its mouth through Commander (`conditions/commanding.rs`).
//!
//! Its `onAfterMoveSecondarySelf` (`after_move_secondary_self.rs`), as Champions changes
//! it, once the attack is done: if its user has a Tatsugiri inside, and that Tatsugiri is
//! still on the field, it raises its user's Defense by 1 for a Droopy Tatsugiri, Speed for
//! a Stretchy one and Attack for any other, as the move's own change:
//! `-boost|p1a: Dondozo|def|1`. Showdown reads the form of the Tatsugiri's base forme,
//! which a Mega Evolution would change, but a Tatsugiri inside a mouth can't Mega Evolve,
//! and a Mega Tatsugiri has no Commander. Without a Tatsugiri inside, or with one that has
//! fainted, the attack does nothing more. Sheer Force would take the event away
//! (`hasSheerForceBoost`), but no Pokémon that can learn the move has it.

use crate::after_move_secondary_self::AfterMoveSecondarySelf;
use crate::conditions::commanding;
use crate::effects::Hooks;
use crate::{BoostStat, Effect, MoveId};

/// What the move does once it has been used.
pub(crate) const EVENTS: Hooks = Hooks {
    after_move_secondary_self: Some(AfterMoveSecondarySelf {
        priority: 0,
        run: |battle, user, _| {
            let Some(tatsugiri) = commanding::commander_of(battle, user) else {
                return Ok(());
            };
            if battle.state.position(tatsugiri).is_none() || battle.fainted(tatsugiri) {
                return Ok(());
            }
            let id = battle.state.pokemon(tatsugiri).base_species();
            let species = &battle.patch.pokedex[id.data_id()];
            if species.base_species.as_deref().unwrap_or(&species.name) != "Tatsugiri" {
                return Ok(());
            }
            let stat = match species.forme.as_deref() {
                Some("Droopy") => BoostStat::Def,
                Some("Stretchy") => BoostStat::Spe,
                _ => BoostStat::Atk,
            };
            let order_up = Effect::Move(MoveId::new("orderup").expect("a move"));
            battle.boost(user, &[(stat, 1)], Some(user), order_up, false)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};

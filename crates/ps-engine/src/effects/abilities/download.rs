//! Download: as its holder comes in, it adds up the Defense and the Special Defense of
//! the foes on the field, and raises its holder's Special Attack by 1 if the Defense is
//! as high or higher, or its Attack otherwise. With no foe, nothing happens. It's
//! Showdown's `onStart`, run with the other abilities that act then, and the ability is
//! shown before the stat goes up: `-ability|p1a: Porygon-Z|Download|boost`, then
//! `-boost|p1a: Porygon-Z|spa|1`. A stat that can't go higher says nothing.
//!
//! Each stat is Showdown's `getStat` with stages but no other effects. Under Wonder Room
//! it reads the stat's own value with the other defending stat's stage, a quirk of how
//! Showdown leaves Wonder Room out there.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks};
use crate::moves::wonderroom;
use crate::speed::staged;
use crate::{AbilityId, BoostStat, Effect, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let (mut def, mut spd) = (0, 0);
            for foe in battle.foes(holder) {
                def += staged_defense(battle, foe, BoostStat::Def);
                spd += staged_defense(battle, foe, BoostStat::Spd);
            }
            let raised = if def > 0 && def >= spd {
                BoostStat::Spa
            } else if spd > 0 {
                BoostStat::Atk
            } else {
                return Ok(());
            };
            let download = Effect::Ability(AbilityId::new("download").expect("an ability"));
            battle.boost(holder, &[(raised, 1)], Some(holder), download, false)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// A foe's Defense or Special Defense at its stage, with the other's stage under Wonder
/// Room.
fn staged_defense(battle: &Battle<'_>, foe: PokemonId, stat: BoostStat) -> i32 {
    let pokemon = battle.state.pokemon(foe);
    let (value, other) = match stat {
        BoostStat::Def => (pokemon.stats().def, BoostStat::Spd),
        _ => (pokemon.stats().spd, BoostStat::Def),
    };
    let stage = if wonderroom::on(battle) {
        pokemon.boosts().get(other)
    } else {
        pokemon.boosts().get(stat)
    };
    staged(i32::from(value), i32::from(stage))
}

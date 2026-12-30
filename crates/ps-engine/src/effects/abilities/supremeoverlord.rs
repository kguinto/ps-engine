//! Supreme Overlord: raises the power of its holder's attacks by a tenth for each of its
//! side's Pokémon that had fainted as it came in, up to five.
//!
//! As its holder comes in, if any of its side's Pokémon have fainted in the battle
//! (`Side::total_fainted`, which Revival Blessing doesn't lower), it says so with
//! `-activate`, then silently `-start` with `fallen` and the count, up to 5, which it
//! keeps in the ability's state ([`CurrentAbilityState::SupremeOverlord`]), as Showdown
//! keeps it in `effectState`. The count is fixed then: a Pokémon fainting later doesn't
//! change it until its holder comes in again. Its holder's attacks have their power
//! multiplied at priority 21 (`onBasePower`) by Showdown's table, in 4096ths.
//!
//! As it ends because its holder faints or takes another ability, it says so silently,
//! `-end` with the same `fallen` (`onEnd`, `ability_end.rs`). Switching out ends it with
//! nothing said, as does ending with no count. The Showdown each patch before 2026.9.9
//! is checked against says it every time the ability ends, switching out too, and with
//! no count names it `fallenundefined`.

use std::borrow::Cow;

use crate::ability_end::Ending;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{BasePower, Hook, Hooks};
use crate::{AbilityId, Arg, CurrentAbilityState, Effect, LineKind, PatchId, PokemonId, Tag};

/// The power, in 4096ths, for each count of fallen Pokémon: Showdown's `powMod`.
const POWER: [u32; 6] = [4096, 4506, 4915, 5325, 5734, 6144];

/// The most fallen Pokémon it counts.
const MOST: u8 = 5;

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let total = battle.state.side(holder.side).total_fainted();
            if total == 0 {
                return Ok(());
            }
            let fallen = total.min(MOST);
            battle.add_activate(holder, Arg::Effect(supreme_overlord()));
            let args = vec![
                battle.pokemon_arg(holder),
                fallen_arg(fallen),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileStart, args);
            battle.write_ability_state(holder, CurrentAbilityState::SupremeOverlord { fallen });
            Ok(())
        },
    }),
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, holder, _, _| {
            let Some(holder) = holder.pokemon() else {
                return Ok(None);
            };
            let fallen = fallen(battle, holder);
            Ok((fallen > 0).then(|| Modifier::of(POWER[usize::from(fallen)])))
        },
    }),
    end: Some(|battle, holder, ending| {
        let fallen = fallen(battle, holder);
        let always = battle.state.patch() < QUIET_END_FROM;
        if !always && (ending == Ending::CalledBack || fallen == 0) {
            return Ok(());
        }
        let args = vec![
            battle.pokemon_arg(holder),
            fallen_arg(fallen),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileEnd, args);
        Ok(())
    }),
    ..Hooks::NONE
};

/// The first patch whose Showdown says nothing as the ability ends with its holder
/// switching out, or with no count.
const QUIET_END_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// How Showdown names the count in its log: `fallen` and the number, such as `fallen2`,
/// or `fallenundefined` with no count, which only the Showdown of patches before
/// [`QUIET_END_FROM`] writes.
fn fallen_arg(fallen: u8) -> Arg {
    if fallen == 0 {
        return Arg::Text(Cow::Borrowed("fallenundefined"));
    }
    Arg::Text(Cow::Owned(format!("fallen{fallen}")))
}

/// The count of fallen Pokémon the ability keeps: 0 with none.
fn fallen(battle: &Battle<'_>, holder: PokemonId) -> u8 {
    match battle.state.pokemon(holder).ability_state {
        CurrentAbilityState::SupremeOverlord { fallen } => fallen,
        _ => 0,
    }
}

fn supreme_overlord() -> Effect {
    Effect::Ability(AbilityId::new("supremeoverlord").expect("an ability"))
}

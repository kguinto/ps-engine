//! Supreme Overlord: raises the power of its holder's attacks by a tenth for each of its
//! side's Pokémon that had fainted as it came in, up to five.
//!
//! As its holder comes in, if any of its side's Pokémon have fainted in the battle
//! (`Side::total_fainted`, which Revival Blessing doesn't lower), it says so with
//! `-activate`, then silently `-start` with `fallen` and the count, up to 5, which it keeps
//! in the ability's state (`ability_state.fallen`), as Showdown keeps it in
//! `effectState`. The count is fixed then: a Pokémon fainting later doesn't change it
//! until its holder comes in again. Its holder's attacks have their power multiplied at
//! priority 21 (`onBasePower`) by Showdown's table, in 4096ths.
//!
//! As it ends because its holder faints or takes another ability, it says so silently,
//! `-end` with the same `fallen` (`onEnd`, `ability_end.rs`). Switching out ends it with
//! nothing said.

use std::borrow::Cow;

use crate::ability_end::Ending;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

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
            battle.update_ability_state(holder, |state| state.fallen = fallen);
            Ok(())
        },
    }),
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, holder, _, _| {
            let Some(holder) = holder.pokemon() else {
                return Ok(None);
            };
            let fallen = battle.state.pokemon(holder).ability_state.fallen;
            Ok((fallen > 0).then(|| Modifier::of(POWER[usize::from(fallen)])))
        },
    }),
    end: Some(|battle, holder, ending| {
        let fallen = battle.state.pokemon(holder).ability_state.fallen;
        if ending == Ending::CalledBack || fallen == 0 {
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

/// How Showdown names the count in its log: `fallen` and the number, such as `fallen2`.
fn fallen_arg(fallen: u8) -> Arg {
    Arg::Text(Cow::Owned(format!("fallen{fallen}")))
}

fn supreme_overlord() -> Effect {
    Effect::Ability(AbilityId::new("supremeoverlord").expect("an ability"))
}

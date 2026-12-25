//! Natural Cure: its holder's status is cured as it switches out.
//!
//! Champions' `onSwitchOut`, run by the event runner as its holder is about to leave
//! the field with HP left (`switch_out.rs`), writes
//! `-curestatus|p1a: Starmie|par|[from] ability: Natural Cure|[silent]` and clears the
//! status, before the ability ends and the Pokémon coming in is shown.
//!
//! Champions drops the main games' `onCheckShow`, which in doubles can write a
//! `-message` saying how many Pokémon of a side were cured, so nothing is said as a
//! Pokémon with a status chooses to switch out.

use crate::effects::Hooks;
use crate::id::status_condition;
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    switch_out: Some(|battle, holder| {
        let Some(status) = battle.state.pokemon(holder).status() else {
            return Ok(());
        };
        let ability = AbilityId::new("naturalcure").expect("an ability");
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Text(status_condition(status).as_str().into()),
            Arg::from_effect(Effect::Ability(ability)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::CureStatus, args);
        battle.clear_status(holder);
        Ok(())
    }),
    ..Hooks::NONE
};

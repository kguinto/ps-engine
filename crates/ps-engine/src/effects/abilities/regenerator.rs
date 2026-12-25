//! Regenerator: its holder gets back a third of its maximum HP, rounded down, as it
//! switches out.
//!
//! Champions' `onSwitchOut`, run by the event runner as its holder is about to leave
//! the field with HP left (`switch_out.rs`). It heals with Showdown's `Pokemon.heal`,
//! which asks no effects (`TryHeal`) and writes nothing, then, if that healed anything,
//! writes `-heal|p1a: Slowbro|…|[from] ability: Regenerator|[silent]`. At full HP it
//! does nothing.

use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    switch_out: Some(|battle, holder| {
        let pokemon = battle.state.pokemon(holder);
        let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
        let amount = max / 3;
        if hp == 0 || amount == 0 || hp >= max {
            return Ok(());
        }
        battle.set_hp(holder, hp.saturating_add(amount).min(max));
        let ability = AbilityId::new("regenerator").expect("an ability");
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Hp(battle.hp_info(holder)),
            Arg::from_effect(Effect::Ability(ability)),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add_with_hp(holder, LineKind::Heal, args);
        Ok(())
    }),
    ..Hooks::NONE
};

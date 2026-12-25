//! Liquid Ooze: a Pokémon that drains its holder's HP loses that HP instead.
//!
//! Showdown's `onSourceTryHeal` answers when its holder is the source of a heal by
//! draining (`drain_and_recoil.rs`), and would for Leech Seed's and Strength Sap's, which
//! aren't ported. It takes the HP the heal would give, before any multiplier such as Big
//! Root's, from the Pokémon to be healed, `[from] ability: Liquid Ooze|[of]` its holder,
//! and heals nothing (`try_heal.rs`). It does so even when that Pokémon is at full HP, and
//! even after its holder has been knocked out by the hit that drained it, since the
//! holder hasn't fainted yet.

use crate::effects::{Hooks, TryHeal};
use crate::try_heal::HealChange;
use crate::{AbilityId, Effect};

/// What Showdown lets Liquid Ooze turn back: draining, Leech Seed and Strength Sap.
const OOZES: [&str; 3] = ["drain", "leechseed", "strengthsap"];

pub(super) const HOOKS: Hooks = Hooks {
    source_try_heal: Some(TryHeal {
        priority: 0,
        run: |battle, holder, healing| {
            if !OOZES.contains(&healing.by.effect().name().as_str()) {
                return Ok(None);
            }
            let ooze = Effect::Ability(AbilityId::new("liquidooze").expect("an ability"));
            battle.damage(healing.target, healing.amount, Some((ooze, holder)))?;
            Ok(Some(HealChange::Nothing))
        },
    }),
    ..Hooks::NONE
};

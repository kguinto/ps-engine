//! Suction Cups: its holder can't be forced out by a move such as Roar or Dragon Tail.
//!
//! It says so, with `-activate`, and the move doesn't fail (`drag.rs`).

use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    drag_out: Some(|battle, holder| {
        let suction_cups = AbilityId::new("suctioncups").expect("an ability");
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(Effect::Ability(suction_cups)),
        ];
        battle.add(LineKind::Activate, args);
        false
    }),
    ..Hooks::NONE
};

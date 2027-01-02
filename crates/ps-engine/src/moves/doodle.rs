//! Doodle: its user and its ally copy its target's ability (`ability_change.rs`).
//!
//! Each of them on the field with HP left, from the left, takes the target's ability,
//! unless it has it already or has one that can't be suppressed, each saying
//! `-ability|p1a: Grafaiai|Rough Skin|Honey Gather|[from] move: Doodle`. Nothing is
//! copied from a target whose ability can't be (`failroleplay`). If nobody took it, it
//! fails, `-fail` with `[still]`, but only as Showdown's `NOT_FAIL`: the move still
//! counts as having worked, though the target keeps no record of it (`attacked_by.rs`).
//! Protect doesn't stop it, as its data has no flags.
//!
//! Showdown's code also tells a refusal by the `SetAbility` event apart, saying nothing
//! then; only the item Ability Shield refuses, and Champions doesn't have it.

use crate::moves::HitOutcome;
use ps_data::AbilityFlag;

use super::MoveHooks;
use crate::{Effect, MoveId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let ability = battle.state.pokemon(target).ability();
        let effect = Effect::Move(MoveId::new("doodle").expect("a move"));
        let mut copied = false;
        if !battle.ability_has(ability, AbilityFlag::Failroleplay) {
            for pokemon in battle.with_hp_left(user.side) {
                let has = battle.state.pokemon(pokemon).ability();
                if has == ability || battle.ability_has(has, AbilityFlag::Cantsuppress) {
                    continue;
                }
                copied |= battle.set_ability(pokemon, ability, None, effect)?;
            }
        }
        if !copied {
            battle.add_fail(user);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(HitOutcome::NotFail);
        }
        Ok(HitOutcome::Did)
    },
};

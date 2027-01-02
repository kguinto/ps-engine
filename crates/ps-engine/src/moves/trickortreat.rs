//! Trick-or-Treat and Forest's Curse: add a type to the target's, Ghost or Grass.
//!
//! Each move's `onHit` fails, `-fail` at its user with `[still]`, against a target that
//! has the type already, an added one included. Otherwise it adds the type, in place
//! of any added before (`set_type.rs`), and says so:
//! `-start|p2a: Snorlax|typeadd|Ghost|[from] move: Trick-or-Treat`. Trick-or-Treat then,
//! in a battle with two Pokémon on each side, turns a target in its side's second slot
//! that's still to use Curse this turn on its partner (`curse_glitch.rs`); Forest's Curse
//! doesn't.

use super::MoveHooks;
use crate::battle::Battle;
use crate::curse_glitch;
use crate::moves::HitOutcome;
use crate::{Effect, MoveId, PokemonId, TypeName};

pub(super) const TRICK_OR_TREAT: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let added = add(battle, target, "trickortreat", TypeName::Ghost);
        if added {
            curse_glitch::aim_at_partner(battle, target);
        }
        Ok(HitOutcome::from(added))
    },
};

pub(super) const FORESTS_CURSE: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        Ok(HitOutcome::from(add(
            battle,
            target,
            "forestscurse",
            TypeName::Grass,
        )))
    },
};

/// Adds `kind` to the target's types, unless it has it. Says whether it did.
fn add(battle: &mut Battle<'_>, target: PokemonId, id: &str, kind: TypeName) -> bool {
    if battle.state.pokemon(target).types().contains(&kind) {
        return false;
    }
    battle.add_type(target, kind);
    let effect = Effect::Move(MoveId::new(id).expect("a move"));
    battle.say_type_added(target, kind, effect);
    true
}

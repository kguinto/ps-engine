//! Psych Up: its user copies its target's stat stages, and Dragon Cheer's raise of the
//! critical-hit stage.
//!
//! Its `onHit` sets each of the user's stages to the target's, with no line for each and
//! no event, so nothing can stop it. Then it takes away the user's own Dragon Cheer
//! condition, silently, and if the target has one, starts it on the user, saying
//! `-start|p1a: Alakazam|move: Dragon Cheer|[silent]`, keeping whether the target was a
//! Dragon type when its own started (`moves/dragoncheer.rs`). Last it says
//! `-copyboost|p1a: Alakazam|p2a: Dragonite|[from] move: Psych Up`. Showdown copies Focus
//! Energy's condition the same way, which a battle stops before (`effects.rs`), and two
//! conditions that aren't in Champions.

use super::MoveHooks;
use super::dragoncheer::DragonCheer;
use crate::boosts::Boosts;
use crate::conditions::{At, Volatile};
use crate::{Arg, Effect, LineKind, MoveId, Tag};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let boosts = *battle.state.pokemon(target).boosts();
        for stat in Boosts::STATS {
            battle.set_boost(user, stat, boosts.get(stat));
        }
        battle.remove_condition(At::Volatile(user, "dragoncheer"));
        let cheer = battle
            .state
            .pokemon(target)
            .volatiles()
            .get::<DragonCheer>()
            .copied();
        if let Some(cheer) = cheer {
            battle.start_volatile(user, Volatile::DragonCheer(cheer), None);
            let dragon_cheer = Effect::Move(MoveId::new("dragoncheer").expect("a move"));
            let args = vec![
                battle.pokemon_arg(user),
                Arg::Effect(dragon_cheer),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileStart, args);
        }
        let psych_up = Effect::Move(MoveId::new("psychup").expect("a move"));
        let args = vec![
            battle.pokemon_arg(user),
            battle.pokemon_arg(target),
            Arg::from_effect(psych_up),
        ];
        battle.add(LineKind::CopyBoost, args);
        Ok(true)
    },
};

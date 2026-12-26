//! Costar: as its holder comes in, it takes on its ally's stat stages and the conditions
//! that raise the ally's critical-hit stage, then says so: `-copyboost|p1a: Flamigo|p1b:
//! Salamence|[from] ability: Costar`. With no ally on the field, nothing happens. It's
//! Showdown's `onStart`, run at priority -2, after the abilities that act at 0.
//!
//! Every stage is set to the ally's, those at 0 too. Showdown copies four conditions:
//! Dragon Cheer's, Focus Energy's, Laser Focus's and G-Max Chi Strike's. It takes all
//! four away from the holder first, silently, then starts on it each the ally has, which
//! for Dragon Cheer says `-start|p1a: Flamigo|move: Dragon Cheer|[silent]` and keeps the
//! ally's record of being a Dragon type. Each starts as Showdown's `addVolatile` does,
//! asking the effects that keep conditions off (`status_guards.rs`). Of the four, only
//! Dragon Cheer and Focus Energy are in Champions.

use crate::conditions::{At, DragonCheer, Volatile};
use crate::effects::{Hook, Hooks};
use crate::moves::focusenergy;
use crate::{AbilityId, Arg, Boosts, Effect, LineKind, MoveId, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: -2,
        run: |battle, holder| {
            let Some(ally) = battle
                .allies_and_self(holder)
                .into_iter()
                .find(|id| *id != holder)
            else {
                return Ok(());
            };
            let boosts = *battle.state.pokemon(ally).boosts();
            for stat in Boosts::STATS {
                battle.set_boost(holder, stat, boosts.get(stat));
            }
            battle.remove_condition(At::Volatile(holder, "dragoncheer"));
            battle.remove_condition(At::Volatile(holder, focusenergy::ID));
            let costar = Effect::Ability(AbilityId::new("costar").expect("an ability"));
            let cheer = battle
                .state
                .pokemon(ally)
                .volatiles()
                .get::<DragonCheer>()
                .copied();
            if let Some(cheer) = cheer
                && battle
                    .volatile_refused(holder, "dragoncheer", holder, costar)?
                    .is_none()
            {
                battle.start_volatile(holder, Volatile::DragonCheer(cheer), None);
                let args = vec![
                    battle.pokemon_arg(holder),
                    Arg::Effect(Effect::Move(MoveId::new("dragoncheer").expect("a move"))),
                    Arg::Tag(Tag::Silent, None),
                ];
                battle.add(LineKind::VolatileStart, args);
            }
            if focusenergy::has(battle, ally)
                && battle
                    .volatile_refused(holder, focusenergy::ID, holder, costar)?
                    .is_none()
            {
                focusenergy::start(battle, holder, true);
            }
            let args = vec![
                battle.pokemon_arg(holder),
                battle.pokemon_arg(ally),
                Arg::from_effect(costar),
            ];
            battle.add(LineKind::CopyBoost, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

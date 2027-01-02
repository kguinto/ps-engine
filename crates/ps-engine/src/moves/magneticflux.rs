//! Magnetic Flux: raises the Defense and Special Defense of each Pokémon on its user's
//! side with Plus or Minus.
//!
//! It's aimed at its user's side, and its code is the side's `onHitSide`: it picks the
//! Pokémon on the field on that side with HP left whose Plus or Minus acts (Showdown's
//! `hasAbility`, which Mold Breaker doesn't stop), its user among them, from the left,
//! and fails if there are none. Each gets its raises as part of what the move does
//! itself (`isSelf`), so a stat already at +6 says nothing. The move fails too if none
//! of them changed anything. Max Guard, which Showdown also checks for, isn't in
//! Champions.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{BoostStat, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let targets: Vec<_> = battle
            .with_hp_left(user.side)
            .into_iter()
            .filter(|&ally| {
                battle.ability_works(ally, "plus") || battle.ability_works(ally, "minus")
            })
            .collect();
        let magnetic_flux = Effect::Move(MoveId::new("magneticflux").expect("a move"));
        let mut did_something = false;
        for target in targets {
            let changes = [(BoostStat::Def, 1), (BoostStat::Spd, 1)];
            did_something |= battle.boost_as_self(target, &changes, user, magnetic_flux)?;
        }
        Ok(HitOutcome::from(did_something))
    },
};

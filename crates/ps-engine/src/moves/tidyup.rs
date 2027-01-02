//! Tidy Up: ends every substitute on the field and clears the hazards off both sides,
//! then raises its user's Attack and Speed.
//!
//! As Showdown's `onHit`, in this order: each substitute ends, in the order of the field,
//! with its `-end` line; the hazards go from its user's side, then the foes', each with
//! a `-sideend` line naming nothing more (`moves/hazard_clearing.rs`); if any of that
//! happened, an `-activate` line names the move; then its user's Attack and Speed rise
//! by 1, as a change the user causes itself, so a stat that can't go any higher gets no
//! line (`stat_changes.rs`). The move worked if anything was cleared or a stat rose.

use super::MoveHooks;
use super::hazard_clearing;
use crate::battle::Battle;
use crate::conditions::At;
use crate::moves::HitOutcome;
use crate::{Arg, BoostStat, Effect, LineKind, MoveId, PokemonId, StepError};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| hit(battle, user).map(HitOutcome::from),
};

fn hit(battle: &mut Battle<'_>, user: PokemonId) -> Result<bool, StepError> {
    let tidy_up = Effect::Move(MoveId::new("tidyup").expect("a move"));
    let substitute = Effect::Move(MoveId::new("substitute").expect("a move"));
    let mut success = false;
    for (_, pokemon) in battle.state.active() {
        if battle.end_condition(At::Volatile(pokemon, "substitute")) {
            let args = vec![battle.pokemon_arg(pokemon), Arg::BareEffect(substitute)];
            battle.add(LineKind::VolatileEnd, args);
            success = true;
        }
    }
    for side in [user.side, user.side.foe()] {
        if hazard_clearing::clear(battle, side, None) {
            success = true;
        }
    }
    if success {
        let args = vec![battle.pokemon_arg(user), Arg::KindedEffect(tidy_up)];
        battle.add(LineKind::Activate, args);
    }
    let changes = [(BoostStat::Atk, 1), (BoostStat::Spe, 1)];
    let raised = battle.boost_as_self(user, &changes, user, tidy_up)?;
    Ok(raised || success)
}

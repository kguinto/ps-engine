//! Imprison: while its user is on the field, its foes can't use any move it knows.
//!
//! Using it starts a condition on the user, which fails if it's already there. The
//! condition does two things, both to the user's foes on the field:
//!
//! - As each turn starts, it disables their moves that the user knows, out of sight:
//!   the last Pokémon on its side's field isn't told which, only that a move might be
//!   disabled (`options.rs`), until its player picks one (`reveal.rs`). Showdown's
//!   `onFoeDisableMove`, in the `DisableMove` event (`disable_move.rs`), where it can
//!   tie with the foe's own conditions if the two have the same Speed.
//! - Before one of them uses such a move anyway, chosen before Imprison was used, it
//!   stops it: `cant|p1a: Snorlax|move: Imprison|Nasty Plot`. No PP is taken. Showdown's
//!   `onFoeBeforeMove`, at priority 4, before paralysis (1), run by the event runner
//!   (`move_checks.rs`).
//!
//! Struggle is never blocked. A user that has fainted blocks nothing, as Showdown's
//! `foes()` leaves it out. With two foes that have used it, each blocks the moves it
//! knows. Their `BeforeMove` handlers are sorted by Speed, and two of the same Speed tie:
//! Showdown shuffles them, and the roll `t3:p1a:nastyplot:before-move:effect-order`
//! settles it. The order can't change what's seen, as whichever blocks the move writes
//! the same line and stops the move, but it uses a random number.
//!
//! It also holds the state struct [`Imprison`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};
use serde::{Deserialize, Serialize};

/// What the condition does beyond blocking moves: it lasts while its user is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it disables out of sight each foe's moves that its holder knows, and it stops a foe
/// using one anyway (`onFoeBeforeMove`, priority 4).
pub(crate) const EVENTS: Hooks = Hooks {
    foe_before_move: Some(crate::move_checks::BeforeMove {
        priority: 4,
        run: |battle, holder, user, id| Ok(!stops_move(battle, holder, user, id)),
    }),
    foe_disable_move: Some(|battle, holder, _, disabled| {
        if let Bearer::Pokemon(holder) = holder {
            for slot in battle.state.pokemon(holder).moves() {
                if slot.id.as_str() != "struggle" {
                    disabled.disable_hidden(slot.id);
                }
            }
            disabled.maybe_disabled = true;
        }
        Ok(())
    }),
    ..Hooks::NONE
};

fn imprison() -> MoveId {
    MoveId::new("imprison").expect("Imprison is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<Imprison>()
            .is_some()
        {
            return Ok(HitOutcome::Failed);
        }
        battle.start_volatile(user, Volatile::Imprison(Imprison {}), None);
        battle.add_start(user, Arg::Effect(Effect::Move(imprison())));
        Ok(HitOutcome::Did)
    },
};

/// Stops a move its holder knows as a foe is about to use it, and says so. Says whether
/// it did.
fn stops_move(battle: &mut Battle<'_>, holder: Bearer, user: PokemonId, id: MoveId) -> bool {
    let Bearer::Pokemon(holder) = holder else {
        return false;
    };
    let knows = battle
        .state
        .pokemon(holder)
        .moves()
        .iter()
        .any(|slot| slot.id == id);
    if id.as_str() == "struggle" || !knows {
        return false;
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(imprison())),
        Arg::Effect(Effect::Move(id)),
    ];
    battle.add(LineKind::Cant, args);
    true
}

/// Imprison's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Imprison {}

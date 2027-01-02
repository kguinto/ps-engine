//! Yawn: makes its target drowsy, so that it falls asleep at the end of the next turn.
//!
//! It fails if its target has a status already. Insomnia, Sweet Veil, Electric Terrain
//! and Safeguard keep the drowsiness off, each saying so (`status_guards.rs`), and then
//! nothing more is said. It also fails on a target that's drowsy already.
//!
//! Otherwise it starts a condition on its target, `-start|p2a: Snorlax|move: Yawn|[of]
//! p1a: Slowbro`, which lasts 2 turns, counting the one it starts in. It counts down in
//! step 23 of the end of the turn (`end_of_turn.rs`), and as it runs out it says
//! `-end|p2a: Snorlax|move: Yawn|[silent]`, then puts its holder to sleep as Showdown's
//! `trySetStatus`, from Yawn's user ([`Volatile::ran_out`]). That can still be stopped,
//! by a status its holder has got since, which keeps it quiet, or by the effects that
//! keep sleep off: Electric and Misty Terrain say so, and Safeguard lets it through
//! (`set_status.rs`). Baton Pass leaves the condition behind (`noCopy`).
//!
//! It also holds the state struct [`Yawn`], which the matching variant of [`Volatile`]
//! wraps.

use super::{MoveHooks, OwnTryHit};
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Volatile};
use crate::moves::HitOutcome;
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StatusId, StepError, Tag, Visibility};
use serde::{Deserialize, Serialize};

/// Its id, which its condition shares.
const ID: &str = "yawn";

/// How many turns the drowsiness lasts, counting the one it starts in.
const TURNS: u8 = 2;

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Yawn is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        battle.state.pokemon(target).status().is_none()
    })),
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        // Showdown's `addVolatile` fails, loudly, on a Pokémon that's drowsy already.
        if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) = battle.volatile_refused(target, ID, user, effect())? {
            return Ok(refusal.into());
        }
        let state = Yawn { source: user };
        battle.start_volatile(target, Volatile::Yawn(state), Some(TURNS));
        let of = battle.pokemon_arg(user);
        let args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(effect()),
            Arg::of(of),
        ];
        battle.add(LineKind::VolatileStart, args);
        Ok(HitOutcome::Did)
    },
};

/// What the condition does: it counts down at the end of the turn, and says so quietly
/// as it runs out.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(23),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(effect()),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

/// Puts the holder of the condition to sleep, once it has run out, as its `onEnd` does
/// after its line: Showdown's `trySetStatus`, from Yawn's user.
///
/// # Errors
///
/// If something that would stop the sleep returns one, or a roll can't be made.
pub(crate) fn ran_out(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    state: Yawn,
) -> Result<(), StepError> {
    battle.try_set_status_by_code(holder, StatusId::Slp, state.source, effect())?;
    Ok(())
}

/// Yawn's state, which Showdown keeps on its `effectState`: who made its holder drowsy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Yawn {
    /// The Pokémon that used Yawn.
    pub source: PokemonId,
}

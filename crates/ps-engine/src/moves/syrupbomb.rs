//! Syrup Bomb: an attack that covers its target in syrup, lowering its Speed at the end
//! of each of the next three turns.
//!
//! Its side effect, sure to happen, starts a condition on the target (`syrupbomb`), as
//! Showdown's `addVolatile` (`side_effects.rs`): not on a Pokémon with no HP left or that
//! has it already, which says nothing, nor where effects that keep conditions off stop
//! it (`status_guards.rs`). It notes the move's user, and says
//! `-start|p2a: Snorlax|Syrup Bomb`. Champions makes the move 90% accurate.
//!
//! It lasts 4 turns, counting the one it starts in, and counts down at the end of each
//! turn, in step 14 (`end_of_turn.rs`). While it's still there then, it lowers its
//! holder's Speed by a stage, caused by the move's user, as Showdown's `boost` with the
//! condition as the effect: `-unboost|p2a: Snorlax|spe|1`, so Clear Body says it kept
//! the drop out, as for a drop that isn't a side effect (`stat_changes.rs`). So the
//! Speed drops three times, and the condition ends on the fourth turn instead.
//!
//! As soon as the move's user isn't on the field any more, having switched out or
//! fainted, it ends at the next check for waiting effects (`onUpdate`,
//! `effects/update.rs`). Either way it ends saying `-end|p2a: Snorlax|Syrup
//! Bomb|[silent]`. Baton Pass leaves it behind (`noCopy`).
//!
//! It also holds the state struct [`SyrupBomb`], which the matching variant of
//! [`Volatile`] wraps.

use serde::{Deserialize, Serialize};

use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::{Hook, Hooks};
use crate::trace::Bearer;
use crate::{Arg, BoostStat, Effect, LineKind, MoveId, PokemonId, StepError, Tag, Visibility};

/// Its id, which its condition shares.
pub(crate) const ID: &str = "syrupbomb";

/// How many turns it lasts, counting the one it starts in.
const TURNS: u8 = 4;

fn id() -> MoveId {
    MoveId::new(ID).expect("Syrup Bomb is a move")
}

/// Starts the condition on the target of a hit, noting the move's user, as the move's
/// side effect does.
///
/// # Errors
///
/// If something that would keep it off returns one.
pub(crate) fn start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().get::<SyrupBomb>().is_some() {
        return Ok(());
    }
    if battle
        .volatile_refused(target, ID, source, Effect::Move(id()))?
        .is_some()
    {
        return Ok(());
    }
    battle.start_volatile(
        target,
        Volatile::SyrupBomb(SyrupBomb { source }),
        Some(TURNS),
    );
    battle.add_start(target, Arg::BareEffect(Effect::Move(id())));
    Ok(())
}

/// The move's user noted by a Pokémon's condition, if it has one.
fn source(battle: &Battle<'_>, holder: PokemonId) -> Option<PokemonId> {
    battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<SyrupBomb>()
        .map(|state| state.source)
}

/// What the condition does at the end of the turn, and as it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(14),
        sub_order: 2,
        run: Some(|battle, bearer| {
            if let Bearer::Pokemon(holder) = bearer
                && let Some(source) = source(battle, holder)
            {
                battle.boost_by_move_condition(holder, &[(BoostStat::Spe, -1)], source, id())?;
            }
            Ok(())
        }),
        unported: None,
    }),
    end: Some(|battle, bearer, effect| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::BareEffect(effect),
                Arg::Tag(Tag::Silent, None),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: true,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it ends once the
/// move's user has left the field.
pub(crate) const EVENTS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if let Some(source) = source(battle, holder)
                && !on_field(battle, source)
            {
                battle.end_condition(At::Volatile(holder, ID));
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Whether the move's user is still on the field: Showdown's `isActive`, which a
/// Pokémon loses as it faints.
fn on_field(battle: &Battle<'_>, source: PokemonId) -> bool {
    battle.state.position(source).is_some() && !battle.fainted(source)
}

/// Syrup Bomb's state: the move's user, which the Speed drops are caused by, and whose
/// leaving the field ends it (Showdown's `source`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SyrupBomb {
    /// The Pokémon that used the move.
    pub source: PokemonId,
}

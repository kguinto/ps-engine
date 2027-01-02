//! Destiny Bond: until its user moves again, a foe whose move knocks the user out faints
//! too.
//!
//! Using it starts a condition on its user, saying `-singlemove|p1a: Gengar|Destiny
//! Bond`. Used again while the condition is there, as on the next turn, it fails: its own
//! `onPrepareHit` ends the condition, silently, and the move fails with `-fail` and
//! `[still]` (`prepare_hit.rs`), so it can't be kept up two turns running.
//!
//! The condition ends, with no line, as its holder goes to use any other move, in the
//! `BeforeMove` event at priority -1 (`move_checks.rs`), after what can stop the move, and
//! once a move of its holder's is stopped before it's used, as by sleep or a flinch
//! (`MoveAborted`, `move_aborted.rs`). Otherwise it lasts while its holder is on the
//! field, through the end of the turn. Baton Pass leaves it behind (`noCopy`).
//!
//! As its holder faints, in the `Faint` event (`faint.rs`), it takes down whoever made
//! its holder faint, if that was a foe's move, not one that strikes later as Future Sight
//! does, and the foe still has HP: `-activate|p2a: Gengar|move: Destiny Bond`, then the
//! foe goes straight to 0 HP, as Showdown's `faint`, and faints in the same resolution
//! of the faint queue, with no cause of its own. A partner's move, the holder's own, or
//! damage that isn't a move's, such as poison's at the end of the turn, does nothing.
//! In the Showdown each patch before 2026.9.9 is checked against, a foe already at 0 HP,
//! as one that used Explosion, gets the `-activate` line too, though it can't faint
//! twice.
//!
//! It also holds the state struct [`DestinyBond`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, Usable};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::move_aborted::MoveAborted;
use crate::move_checks::BeforeMove;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PatchId, PokemonId, StepError};
use serde::{Deserialize, Serialize};

/// The first patch whose Showdown passes over a foe already at 0 HP as its holder
/// faints.
const SPENT_FOE_SPARED_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Its id, which its condition shares.
const ID: &str = "destinybond";

fn id() -> MoveId {
    MoveId::new(ID).expect("Destiny Bond is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if has(battle, user) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) = battle.volatile_refused(user, ID, user, effect())? {
            return Ok(refusal.into());
        }
        battle.start_volatile(user, Volatile::DestinyBond(DestinyBond {}), None);
        let args = vec![battle.pokemon_arg(user), Arg::BareEffect(effect())];
        battle.add(LineKind::SingleMove, args);
        Ok(HitOutcome::Did)
    },
};

/// Its own check as it gets ready to hit, Showdown's `onPrepareHit`: it ends the
/// condition if its user has it, and then fails.
#[allow(clippy::unnecessary_wraps, reason = "every check has this signature")]
pub(crate) fn prepare_hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    _: &mut Usable,
    _: Option<PokemonId>,
    _: u8,
) -> Result<bool, StepError> {
    Ok(!battle.end_condition(At::Volatile(user, ID)))
}

/// What the condition does beyond the moments the event runner runs: it lasts while its
/// holder is on the field, and Baton Pass leaves it behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it ends as its holder
/// goes to use another move or has one stopped, and takes down a foe that knocks its
/// holder out.
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: -1,
        run: |battle, _, user, used| {
            if used != id() {
                battle.end_condition(At::Volatile(user, ID));
            }
            Ok(true)
        },
    }),
    move_aborted: Some(MoveAborted {
        priority: 0,
        run: |battle, _, user, _| {
            battle.end_condition(At::Volatile(user, ID));
            Ok(())
        },
    }),
    faint: Some(|battle, holder, cause| {
        let Some(source) = cause.source else {
            return Ok(());
        };
        // Showdown's `onFaint` starts with `!source?.hp`, so a foe already at 0 HP, as
        // one fainting from its own recoil, gets no `-activate` line. Before
        // `SPENT_FOE_SPARED_FROM` it starts with `!source`, and the line is written.
        let spent = battle.state.pokemon(source).hp() == 0;
        if (spent && battle.state.patch() >= SPENT_FOE_SPARED_FROM) || source.side == holder.side {
            return Ok(());
        }
        if !cause.by_move || cause.future_move {
            return Ok(());
        }
        battle.add_activate(holder, Arg::Effect(effect()));
        // Showdown's `faint` does nothing to a Pokémon already fainted or queued to.
        if spent {
            return Ok(());
        }
        battle.set_hp(source, 0);
        battle.queue_faint(source, None, false);
        Ok(())
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon has the condition.
fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<DestinyBond>()
        .is_some()
}

/// Destiny Bond's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DestinyBond {}

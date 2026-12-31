//! A move sent back by Magic Bounce: its holder uses the move it was hit with against
//! the move's user, as Showdown's `useMove`, called from the ability's `onTryHit` or
//! `onAllyTryHitSide` (`effects/abilities/magicbounce.rs`).
//!
//! The move is used afresh, through the same steps as a chosen move from its `ModifyMove`
//! on (`use_move::use_inner`), as a move used from inside another is (`called_move.rs`),
//! with these differences, all from Showdown's `useMove` taking the ability as the move's
//! source:
//!
//! - its `move` line ends `[from] ability: Magic Bounce`;
//! - it takes no PP, and a foe's Pressure takes none either, as an ability has none;
//! - it's marked as bounced ([`Bounced`], Showdown's `hasBounced`), so another Magic
//!   Bounce doesn't send it back again;
//! - Prankster never boosts it, as Showdown clears `pranksterBoosted`, though its new
//!   user can't have Prankster anyway while its Magic Bounce works;
//! - it has the priority of the move it bounced, as Showdown copies it from the active
//!   move, which Armor Tail and Psychic Terrain read (`move_priority::of_use`);
//! - it's aimed at the user of the move it bounced, Showdown's `target` option: a move
//!   aimed at one Pokémon is aimed at it, though Lightning Rod may still draw it
//!   (`move_drawing.rs`), a spread move hits everyone next to the holder as usual, its
//!   `move` line naming that user without a roll, and a move aimed at the foes' side is
//!   set on that user's side.
//!
//! As for a called move, how it went is its user's result for the turn
//! (`move_result.rs`), and it becomes Showdown's active move, so the move it bounced ends
//! with the `AfterMove` event about it (`after_move.rs`). It isn't the holder's last
//! move, and sets no Choice lock: Showdown's lock refuses to start for a bounced move,
//! though its state takes a number first.
//!
//! Its rolls are named after its new user and the move, as any other use:
//! `t1:p2a:thunderwave:p1a:accuracy`.

use crate::battle::Battle;
use crate::conditions::choicelock;
use crate::move_drawing::Undrawn;
use crate::move_priority;
use crate::move_result;
use crate::moves::{self, Usable};
use crate::spread_target;
use crate::targets::{self, Aim};
use crate::use_move;
use crate::{AbilityId, Effect, MoveId, MoveTarget, PokemonId, StepError};

/// The effect a bounced move's `move` line says it's from.
pub(crate) fn by() -> Effect {
    Effect::Ability(AbilityId::new("magicbounce").expect("an ability"))
}

/// The mark on a move Magic Bounce sent back: Showdown's `hasBounced`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounced {
    /// The priority it's used with: that of the move it bounced.
    pub priority: i8,
}

/// Has `holder` send `usable`, which `user` is using, back at `user`.
///
/// # Errors
///
/// If the engine can't use the move, naming it, or anything it does fails.
pub(crate) fn bounce(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    usable: &Usable,
) -> Result<(), StepError> {
    let Some(position) = battle.state.position(holder) else {
        return Ok(());
    };
    let id = usable.id;
    let priority = move_priority::of_use(battle, user, usable);
    let mut bounced = moves::usable(battle, id)?;
    bounced.bounced = Some(Bounced { priority });
    bounced.prankster_boosted = Some(false);
    // Showdown's `useMove` starts the holder's result for the turn again.
    move_result::begin(battle, holder);
    battle.start_active_move(holder, id);
    // A Choice item's `onModifyMove` adds its lock, which refuses to start for a bounced
    // move, but Showdown has numbered its state by then (`numbering.rs`).
    if choicelock::would_lock(battle, holder) {
        battle.take_start_order(true);
    }
    let aim = aim(battle, holder, id, user);
    let (bounced, _) = use_move::use_inner(battle, bounced, holder, position, aim, false)?;
    battle.used_inside = Some(bounced);
    Ok(())
}

/// Whom `holder` aims the move `id` at as it sends it back at `user`: Showdown's
/// `useMove` with `user` as its target.
fn aim(battle: &Battle<'_>, holder: PokemonId, id: MoveId, user: PokemonId) -> Aim {
    let kind = moves::target_type(battle.patch, battle.state.pokemon(holder), id);
    if targets::spread(kind) {
        return spread_target::aim_naming(battle, holder, kind, user);
    }
    if targets::at_field_or_side(kind) {
        // A move aimed at the foes' side is set on the side of the Pokémon it's aimed at.
        return Aim::at(if kind == MoveTarget::FoeSide {
            user
        } else {
            holder
        });
    }
    let mut aim = targets::land(battle, Some(user));
    aim.undrawn = Some(Undrawn::at(kind, user));
    aim
}

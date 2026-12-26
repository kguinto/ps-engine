//! Whom a move reaches once it's sure to be used, and what it does to them
//! (`use_move.rs`): Showdown's `trySpreadMoveHit`, or `tryMoveHit` for a move aimed at the
//! whole field or a side, from `PrepareHit` on.
//!
//! The move gets ready to hit first (`prepare_hit.rs`), then a move aimed at the field or
//! a side reaches everyone it's aimed at, once a move aimed at a side has asked the
//! `TryHitSide` event (`try_hit_side.rs`), unless that stopped it, and any other reaches
//! those that pass the steps of a hit (`hit_steps.rs`). An attack then hits them
//! (`attack.rs`), or a status move acts on them (`status_move.rs`). How the move went is
//! kept as it gets as far as it will (`move_result.rs`): one that reached nobody failed,
//! unless only Protect stopped it; an attack worked if a hit affected a target.

use ps_data::MoveCategory;

use crate::attack::{self, Attack};
use crate::battle::Battle;
use crate::hit_steps;
use crate::move_result;
use crate::moves::Usable;
use crate::prepare_hit;
use crate::status_move;
use crate::targets;
use crate::try_hit_side;
use crate::use_move;
use crate::{
    Effect, Moment, MoveResult, MoveTarget, PokemonId, Position, Question, RollId, Stage, StepError,
};

/// Finds whom a move reaches of those it's aimed at, and hits them, in the move's
/// `occurrence`th use this turn.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    position: Position,
    aim: &targets::Aim,
    occurrence: u8,
) -> Result<(), StepError> {
    let reach = reach(battle, usable, user, position, aim, occurrence)?;
    // Showdown's `target` once the targets are known is the last of them.
    let aimed_at = aim.targets.last().copied().or(aim.shown).unwrap_or(user);
    hit(battle, usable, user, position, reach, aimed_at, occurrence)
}

/// Hits the targets a move reached: an attack hits them, or a status move acts on them.
/// Then how the move went is kept (`move_result.rs`). `aimed_at` is Showdown's `target`
/// once the targets are known, the last of them.
fn hit(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    position: Position,
    reach: Reach,
    aimed_at: PokemonId,
    occurrence: u8,
) -> Result<(), StepError> {
    let Reach {
        prepared,
        reached,
        none_reached,
        spread,
        smart,
    } = reach;
    if reached.is_empty() {
        move_result::finish(battle, user, none_reached);
    }
    if usable.category == MoveCategory::Status {
        // Showdown's `useMove` keeps what the move gave only if nothing it did set the
        // result first, as a move it calls does (`called_move.rs`).
        if !reached.is_empty() {
            move_result::finish(battle, user, MoveResult::None);
        }
        let hit = status_move::run(battle, usable, user, position, &reached, spread, occurrence)?;
        let unset = battle.state.pokemon(user).turn_history().move_this_turn == MoveResult::None;
        if !reached.is_empty() && unset {
            // It worked once it counted as hitting anyone.
            let result = if hit.is_empty() {
                MoveResult::Failed
            } else {
                MoveResult::Worked
            };
            move_result::finish(battle, user, result);
        }
        if spread && prepared {
            attack::mark_spread(battle, &hit)?;
        }
        if !reached.is_empty() {
            battle.resolve_hit_faints(user)?;
        }
        return Ok(());
    }
    if prepared {
        battle.hit_targets = Some(reached.clone());
    }
    let attack = Attack {
        usable,
        user,
        position,
        targets: reached,
        // With no targets, the attack reaches nobody, and it isn't used.
        aimed_at,
        spread,
        smart,
        occurrence,
    };
    let hit_any = attack::run(battle, &attack)?;
    if !attack.targets.is_empty() {
        let result = if hit_any {
            MoveResult::Worked
        } else {
            MoveResult::Failed
        };
        move_result::finish(battle, user, result);
    }
    Ok(())
}

/// Whom a move reaches of those it's aimed at, and how it hits them.
struct Reach {
    /// Whether the move got ready to hit, as Showdown's `PrepareHit`.
    prepared: bool,
    reached: Vec<PokemonId>,
    /// How the move went if it reached nobody (`move_result.rs`).
    none_reached: MoveResult,
    /// Whether it's a spread move, which Showdown decides before any target is checked.
    spread: bool,
    /// Whether it hits each target once, as Dragon Darts can (`smart_target.rs`).
    smart: bool,
}

/// Whom a move reaches, once it's ready to hit: everyone it's aimed at for a move aimed
/// at the field or a side, otherwise those that pass the steps of a hit
/// (`hit_steps.rs`).
fn reach(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    position: Position,
    aim: &targets::Aim,
    occurrence: u8,
) -> Result<Reach, StepError> {
    // Dragon Darts aimed at two isn't a spread move.
    let spread = aim.targets.len() > 1 && !aim.smart;
    let mut smart = aim.smart;
    let name = Effect::Move(usable.id).name();
    let accuracy = |battle: &Battle<'_>, target| RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(attack::moment(battle, position, name, user, target, None)),
        occurrence,
        question: Question::Accuracy,
    };
    let first = aim.targets.first().copied();
    let prepared = prepare_hit::run(battle, usable, user, first, spread, occurrence)?;
    let (reached, failed_somewhere) = if !prepared {
        (Vec::new(), true)
    } else if targets::at_field_or_side(usable.data.target) {
        // A move aimed at a side or a team, not the whole field, asks `TryHitSide` of the
        // side it's aimed at, which may stop it, as Magic Bounce does.
        let goes_on = match (first, usable.data.target == MoveTarget::All) {
            (Some(first), false) => {
                let name =
                    use_move::stage_name(battle, position, name, occurrence, Stage::TryHitSide);
                try_hit_side::run(battle, usable, user, first.side, name)?
            }
            _ => true,
        };
        if goes_on {
            (aim.targets.clone(), false)
        } else {
            (Vec::new(), true)
        }
    } else {
        let targets = &aim.targets;
        let reach =
            hit_steps::reached(battle, usable, user, targets, spread, &mut smart, accuracy)?;
        (reach.targets, reach.failed_somewhere)
    };
    Ok(Reach {
        prepared,
        reached,
        // A move that wasn't ready to hit failed.
        none_reached: move_result::reached_none(failed_somewhere),
        spread,
        smart,
    })
}

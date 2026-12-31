//! Whom a move aimed at one chosen Pokémon is aimed at, and whom such a move hits:
//! the chosen target, a foe picked at random if that one has fainted, or for a partner
//! that has fainted, nobody, as Showdown's `getTarget` and `getMoveTargets` in
//! Champions. A move that lands in a later turn, as Future Sight does, keeps a target
//! that has fainted. The rest of aiming is in `targets.rs`, which explains each case.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::move_drawing::Undrawn;
use crate::moves;
use crate::random_target::random_target;
use crate::targets::Aim;
use crate::{GameType, MoveId, MoveTarget, PokemonId, Position, RollId, StepError};

/// Whom a move aimed at one chosen Pokémon is aimed at: `Ok` with the target, before any
/// ability draws it, or `Err` with the whole aim when that's settled already.
pub(crate) fn aimed(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    kind: MoveTarget,
    position: Position,
    chosen: Option<Position>,
    name: RollId,
) -> Result<Result<Option<PokemonId>, Aim>, StepError> {
    let aimed = match chosen {
        // A swap, as Ally Switch makes, can leave a move aimed at its user's own place.
        Some(at) if at == position && aimed_at_self_fails(battle, user, kind) => {
            let future = battle.patch.moves[id.as_str()]
                .flags
                .contains(&MoveFlag::Futuremove);
            return Ok(Err(if future {
                Aim::at(user)
            } else {
                Aim::nobody(None)
            }));
        }
        Some(at) if moves::valid_target(kind, position, at) => battle.state.at(at),
        Some(_) => None,
        // A move left without a target whose action noted the foes it could be picked
        // from (`MoveAction::picked_from`) is aimed at its first pick instead
        // (`first_pick.rs`), so this is reached only with no foes noted: a move used
        // from inside another, as Sleep Talk's, which Showdown aims once, with
        // `getRandomTarget` in `useMove`; one aimed at its user or a partner, such as
        // Acupressure, or Helping Hand with its partner fainted as the choice was made,
        // which `getRandomTarget` aims at its user or among partners alone, both then
        // and now, so its earlier pick can't differ; or one whose user had no foe to
        // pick from as the choice was made, which Showdown aimed at the fainted foe on
        // the left with no roll, so the pick it makes again now is the only roll.
        None if battle.state.game_type() == GameType::Doubles => None,
        None => {
            return random_target(battle, user, kind, name)
                .map(|target| Err(land_aimed(battle, id, target)));
        }
    };
    Ok(match aimed {
        Some(target) if !commanding::out_of_reach(battle, target) => Ok(Some(target)),
        // A partner that has fainted stays the target, so the move fails, unless
        // Lightning Rod or Storm Drain draws it (`move_drawing.rs`), or it lands in a
        // later turn, on the partner's slot.
        Some(target) if target.side == user.side => {
            let mut aim = if kind == MoveTarget::AdjacentAllyOrSelf {
                Aim::at(user)
            } else {
                land_aimed(battle, id, Some(target))
            };
            aim.undrawn = Some(Undrawn {
                aimed: kind,
                target,
                fainted_partner: true,
                smart: false,
            });
            Err(aim)
        }
        _ => Ok(random_target(battle, user, kind, name)?),
    })
}

/// Whether a move aimed this way (`kind`) at its user's own place fails, as it can be once
/// a swap has put its user where its target was: Showdown's `getTarget` aims it at nobody
/// if it's aimed at one Pokémon other than its user, unless it's a two-turn move's strike.
fn aimed_at_self_fails(battle: &Battle<'_>, user: PokemonId, kind: MoveTarget) -> bool {
    matches!(
        kind,
        MoveTarget::AdjacentAlly | MoveTarget::Any | MoveTarget::Normal
    ) && !battle
        .state
        .pokemon(user)
        .volatiles()
        .contains("twoturnmove")
}

/// Who the move `id`, aimed at one Pokémon, hits: as [`land`], except that a move that
/// lands in a later turn, as Future Sight does, keeps a target that has fainted, as
/// Showdown's `getMoveTargets` does for a move with the `futuremove` flag.
pub(crate) fn land_aimed(battle: &Battle<'_>, id: MoveId, target: Option<PokemonId>) -> Aim {
    let future = battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Futuremove);
    match target {
        Some(target) if future => Aim::at(target),
        target => land(battle, target),
    }
}

/// Who a move aimed at one Pokémon hits: nobody if it's aimed at nobody, or at a
/// Pokémon that has fainted, as Showdown's `getMoveTargets`.
pub(crate) fn land(battle: &Battle<'_>, target: Option<PokemonId>) -> Aim {
    match target {
        Some(target) if !commanding::out_of_reach(battle, target) => Aim::at(target),
        shown => Aim::nobody(shown),
    }
}

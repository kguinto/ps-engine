//! Dragon Darts' targeting: Showdown's `smartTarget`, as Champions has it.
//!
//! Dragon Darts hits twice. Aimed at a Pokémon whose partner can be hit too, it hits
//! each of them once, the one aimed at first, and isn't a spread move: no damage is
//! taken off for hitting two. Otherwise it hits its one target twice. Showdown keeps
//! this as a flag on the move being used, which starts on and goes off for good once the
//! move can only hit one Pokémon. The engine keeps it in [`Aim::smart`] while the move
//! is aimed and passes it through the steps that decide whom it reaches
//! (`hit_steps.rs`), which can turn it off.
//!
//! When it's aimed, as Showdown's `getTarget` and `getSmartTargets`: the chosen Pokémon,
//! or a foe at random if that one has fainted, even a partner, or if none was chosen, as
//! the automatic choice leaves it in doubles (the roll `t1:p1a:dragondarts:target`). If
//! Lightning Rod or Storm Drain would draw it, even to the Pokémon already aimed at, it
//! hits that one only. Then it hits the target and its partner, unless the partner is
//! gone, out of HP or the user itself; a target already out of HP but not yet fainted
//! leaves only its partner. Champions treats a Pokémon inside its partner's mouth through
//! Commander as gone (`conditions/commanding.rs`).
//!
//! While it's on, the steps that check each target say nothing when one stops it: a
//! miss, a dodge in the middle of Bounce, Protect, or a type immunity, as against a
//! Fairy type. A miss, a dodge or Protect turns it off at once, so if the second target
//! is stopped the same way, that's told as usual. Type immunity is checked quietly for
//! every target, and turns it off only after. Psychic Terrain and abilities that stop a
//! move, such as Volt Absorb, still say so, and turn it off after their step. The other
//! target then takes both hits.
//!
//! As it hits (`attack.rs`), the first hit makes the `move` line name the Pokémon it
//! hits, and the second writes an `-anim` line naming its own. It never writes how many
//! times it hit. These happen whether the move is still smart or not.

use ps_data::Move;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::targets::random_target;
use crate::{MoveTarget, PokemonId, Position, RollId, StepError};

#[cfg(doc)]
use crate::targets::Aim;

/// Whether a move aims itself as Dragon Darts does.
pub(crate) fn is(data: &Move) -> bool {
    data.smart_target == Some(true)
}

/// Whom a move such as Dragon Darts aimed at `target` hits, and whether it hits each of
/// them once, as Showdown's `getSmartTargets`.
pub(crate) fn targets(
    battle: &Battle<'_>,
    user: PokemonId,
    target: PokemonId,
) -> (Vec<PokemonId>, bool) {
    // Showdown's `adjacentAllies` finds nobody for a Pokémon that has fainted, and only
    // partners with HP left.
    let partner = if battle.fainted(target) {
        None
    } else {
        battle
            .state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .find(|&id| id.side == target.side && id != target && battle.state.pokemon(id).hp() > 0)
    };
    // Champions leaves out a Pokémon inside its partner's mouth through Commander.
    let partner = partner.filter(|&partner| !commanding::is_commanding(battle, partner));
    match partner {
        Some(partner) if partner != user => {
            if battle.state.pokemon(target).hp() == 0 || commanding::is_commanding(battle, target) {
                (vec![partner], false)
            } else {
                (vec![target, partner], true)
            }
        }
        _ => (vec![target], false),
    }
}

/// Whom a move such as Dragon Darts is aimed at, as Showdown's `getTarget` for it: the
/// Pokémon chosen, unless it has fainted, even a partner; otherwise, or with none chosen,
/// a foe at random.
///
/// # Errors
///
/// If the roll can't be made.
pub(crate) fn aimed_at(
    battle: &mut Battle<'_>,
    user: PokemonId,
    kind: MoveTarget,
    chosen: Option<Position>,
    name: RollId,
) -> Result<Option<PokemonId>, StepError> {
    match chosen.and_then(|at| battle.state.at(at)) {
        Some(target) if !commanding::out_of_reach(battle, target) => Ok(Some(target)),
        // With no target, as the automatic choice leaves it in doubles, Showdown aims it
        // at random as the choice is made, and again if that one has fainted: picking
        // once, here, gives the same result (`targets.rs`).
        _ => random_target(battle, user, kind, name),
    }
}

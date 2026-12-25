//! The steps that decide whether a move reaches each of its targets: Showdown's
//! `hitStepInvulnerabilityEvent`, `hitStepTryHitEvent`, `hitStepTypeImmunity`,
//! `hitStepAccuracy` and `hitStepBreakProtect`, in that order.
//!
//! First, a target in the middle of a two-turn move, such as Bounce, dodges most moves
//! (`two_turn.rs`), unless No Guard lets the move through: Showdown's `Invulnerability`
//! event (`invulnerability.rs`). A dodge is written as a miss, as for accuracy below.
//! Helping Hand always reaches its target, as does Toxic used by a Poison type: Showdown
//! checks both by id before asking the event.
//!
//! Each step goes through every target before the next starts, so a spread move's
//! `-immune` lines all come before its accuracy rolls. A status move's own check that it
//! can hit, as Helping Hand's and Disable's, isn't one of these steps: Showdown runs it
//! as the move hits, after accuracy (`use_move.rs`).
//!
//! Target by target, Psychic Terrain stops a move with raised priority at a grounded foe,
//! then Protect stops a move with its flag, each saying so with `-activate`, then the
//! targets' effects can stop it (Sturdy's, Volt Absorb's), as Showdown's `TryHit`
//! handlers at priorities 4, 3 and 0. Then the target's types can make it immune, then a
//! Grass type is immune to a powder move such as Spore, then the move's own check can
//! make it immune, as Mean Look's for a Ghost type, then a Dark type to a move made
//! faster by Prankster (`hit_immunity.rs`), and then accuracy is rolled for each target
//! (`accuracy.rs`), unless the move can't miss, as it can't once a target's Flash Fire
//! has taken it. A one-hit knockout move's own immunity comes just before its accuracy. A
//! miss is written as `-miss`; a move aimed at one Pokémon also gets `[miss]` on its
//! `move` line. Last, a move such as Feint ends its targets' Protect.
//!
//! While Dragon Darts is to hit each of two targets once, a miss, a dodge, Protect or a
//! type immunity stops it at one of them without saying so, and it then hits the other
//! twice (`smart_target.rs`).

use std::borrow::Cow;

use ps_data::MoveFlag;

use crate::Handler;
use crate::accuracy::accuracy;
use crate::battle::Battle;
use crate::conditions::{At, Protect, Terrain};
use crate::effects;
use crate::grounded::Grounded;
use crate::hit_immunity;
use crate::invulnerability;
use crate::move_priority;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{
    AbilityId, Arg, Effect, LineKind, MoveId, MoveTarget, PokemonId, RollId, StepError, Tag,
    TypeName,
};

/// Whether a target dodges a move aimed at it, as Showdown's
/// `hitStepInvulnerabilityEvent`. The caller writes the miss.
fn dodges(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    let id = usable.id.as_str();
    let poison_toxic = id == "toxic"
        && battle
            .state
            .pokemon(user)
            .types()
            .contains(&TypeName::Poison);
    if id == "helpinghand" || poison_toxic {
        return Ok(false);
    }
    invulnerability::dodges(battle, usable.id, user, target)
}

/// The targets the move reaches, in order, writing why it didn't reach the others.
/// `name` names the accuracy roll for a target. `smart` says whether the move is to hit
/// each of its targets once, as Dragon Darts can, and is turned off once a step stops it
/// at one of them.
///
/// # Errors
///
/// If a roll can't be made, or a step needs something that isn't ported.
pub(crate) fn reached(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    targets: &[PokemonId],
    spread: bool,
    smart: &mut bool,
    name: impl Fn(&Battle<'_>, PokemonId) -> RollId,
) -> Result<Vec<PokemonId>, StepError> {
    let mut in_reach = Vec::new();
    for &target in targets {
        if dodges(battle, usable, user, target)? {
            miss(battle, user, target, spread, smart)?;
        } else {
            in_reach.push(target);
        }
    }
    let targets = &in_reach[..];
    // Showdown's `TryHit` event, target by target: Psychic Terrain at priority 4, then
    // Protect at 3, then the targets' effects, as Sturdy does for a one-hit knockout move.
    let mut tried = Vec::new();
    // Once Flash Fire takes the move, it can't miss any other target.
    let mut sure = false;
    for &target in targets {
        if psychic_terrain_stops(battle, usable, user, target)
            || protect_stops(battle, usable, user, target, smart)?
        {
            continue;
        }
        if try_hit_effects(battle, usable, user, target)? {
            tried.push(target);
        } else {
            sure |= effects::flash_fire_took(battle, usable, user, target);
        }
    }
    // Showdown turns Dragon Darts' targeting off after each step that stopped it at a
    // target.
    *smart &= tried.len() == targets.len();
    let targets = &tried[..];
    let mut left = Vec::new();
    // Dragon Darts' type immunity says nothing, for every target, until the step is over.
    let say = !*smart;
    for &target in targets {
        if hit_immunity::immunity(battle, usable, target, say) {
            left.push(target);
        }
    }
    *smart &= left.len() == targets.len();
    let mut affected = Vec::new();
    for &target in &left {
        if hit_immunity::powder_affects(battle, usable, user, target)
            && hit_immunity::own_check_affects(battle, usable, user, target)?
            && hit_immunity::prankster_affects(battle, usable, user, target)
        {
            affected.push(target);
        }
    }
    *smart &= affected.len() == left.len();
    let mut reached = Vec::new();
    for target in affected {
        if !hit_immunity::ohko_affects(battle, usable, target) {
            *smart = false;
            continue;
        }
        let id = name(battle, target);
        let accuracy = if sure {
            None
        } else {
            accuracy(battle, usable, user, target, id)?
        };
        let Some(accuracy) = accuracy else {
            reached.push(target);
            continue;
        };
        if battle.dice.chance(id, accuracy, 100)? {
            reached.push(target);
            continue;
        }
        miss(battle, user, target, spread, smart)?;
    }
    if usable.data.breaks_protect == Some(true) {
        break_protection(battle, usable, &reached)?;
    }
    Ok(reached)
}

/// Writes that the move missed a target: `[miss]` on its `move` line, unless it's a
/// spread move, then `-miss`. Dragon Darts, while it's to hit each of its targets once,
/// says nothing, and is to hit only the other from now on.
fn miss(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    spread: bool,
    smart: &mut bool,
) -> Result<(), StepError> {
    if std::mem::take(smart) {
        return Ok(());
    }
    if !spread {
        battle.attr_last_move(Tag::Miss, None)?;
    }
    let args = vec![battle.pokemon_arg(user), battle.pokemon_arg(target)];
    battle.add(LineKind::Miss, args);
    Ok(())
}

/// Whether Psychic Terrain stops the move at a target, as its `onTryHit`, and says so if
/// it does: a move with raised priority, not aimed at its user, at a foe on the ground.
/// A foe off the ground isn't protected, and Showdown hints at that if the move's own
/// priority is raised.
fn psychic_terrain_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    if !battle.state.field().terrain_is(Terrain::PsychicTerrain)
        || move_priority::as_used(battle, user, usable.data) <= 0
        || usable.data.target == MoveTarget::Self_
        || user.side == target.side
    {
        return false;
    }
    let terrain = Effect::Move(MoveId::new("psychicterrain").expect("a move"));
    battle.trace_handler(terrain, Bearer::Field, Handler::TryHit);
    if battle.grounded(target) != Grounded::Yes {
        if usable.data.priority > 0 {
            let hint = "Psychic Terrain doesn't affect airborne Pokémon.";
            battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
        }
        return false;
    }
    battle.add_activate(target, Arg::Effect(terrain));
    true
}

/// Whether the target's Protect stops the move, as its `onTryHit`, and says so if it
/// does: a move with Protect's flag, which most moves aimed at others have. Dragon
/// Darts, while it's to hit each of its targets once, is stopped without a word, and is
/// to hit only the other from now on.
///
/// # Errors
///
/// If the user's ability lets the move through, as Unseen Fist does for a contact move,
/// which isn't ported.
fn protect_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    smart: &mut bool,
) -> Result<bool, StepError> {
    let protected = battle
        .state
        .pokemon(target)
        .volatiles()
        .get::<Protect>()
        .is_some();
    if !protected || !usable.data.flags.contains(&MoveFlag::Protect) {
        return Ok(false);
    }
    // Champions' Unseen Fist lets a contact move through Protect, at reduced damage.
    if battle.state.pokemon(user).ability() == AbilityId::new("unseenfist").expect("an ability")
        && usable.data.flags.contains(&MoveFlag::Contact)
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Unseen Fist through Protect, as Champions has it",
        )));
    }
    let protect = Effect::Move(MoveId::new("protect").expect("a move"));
    battle.trace_handler(protect, Bearer::Pokemon(target), Handler::TryHit);
    if std::mem::take(smart) {
        return Ok(true);
    }
    battle.add_activate(target, Arg::Effect(protect));
    Ok(true)
}

/// Showdown's `hitStepBreakProtect`, for a move such as Feint: it ends its targets'
/// Protect and their Protect counter, saying `-activate|p2a: Snorlax|move: Feint`, or
/// `move: <name>|[broken]` for another such move. The other moves and side conditions it
/// would end aren't ported, so a target with one would stop the battle.
fn break_protection(
    battle: &mut Battle<'_>,
    usable: &Usable,
    targets: &[PokemonId],
) -> Result<(), StepError> {
    const OWN: [&str; 6] = [
        "banefulbunker",
        "burningbulwark",
        "kingsshield",
        "obstruct",
        "silktrap",
        "spikyshield",
    ];
    const SIDE: [&str; 4] = ["craftyshield", "matblock", "quickguard", "wideguard"];
    for &target in targets {
        let volatiles = battle.state.pokemon(target).volatiles();
        let side = battle.state.side(target.side);
        if OWN.iter().any(|id| volatiles.contains(id))
            || SIDE.iter().any(|id| side.conditions().contains(id))
        {
            return Err(StepError::Unported(Cow::Borrowed("breaking protection")));
        }
        if volatiles.get::<Protect>().is_none() {
            continue;
        }
        battle.remove_condition(At::Volatile(target, "protect"));
        let mut args = vec![
            battle.pokemon_arg(target),
            Arg::Effect(Effect::Move(usable.id)),
        ];
        if usable.id.as_str() != "feint" {
            args.push(Arg::Tag(Tag::Broken, None));
        }
        battle.add(LineKind::Activate, args);
        battle.remove_condition(At::Volatile(target, "stall"));
    }
    Ok(())
}

/// Whether Showdown's `TryHit` event, run on its own, stops a move at a target, having
/// said why: Psychic Terrain, then Protect, then the target's effects, as in the steps
/// above. Perish Song runs it for each Pokémon on the field (`moves/perishsong.rs`).
pub(crate) fn try_hit_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    Ok(psychic_terrain_stops(battle, usable, user, target)
        || protect_stops(battle, usable, user, target, &mut false)?
        || !try_hit_effects(battle, usable, user, target)?)
}

/// Whether the target's effects let a move go on to hit it: Showdown's `onTryHit` on
/// the target, by priority.
fn try_hit_effects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    for (effect, hooks) in effects::of(battle, target) {
        if let Some(try_hit) = hooks.try_hit {
            battle.trace_handler(effect, Bearer::Pokemon(target), Handler::TryHit);
            if !try_hit(battle, target, usable, user)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

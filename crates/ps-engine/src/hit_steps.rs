//! The steps that decide whether a move reaches each of its targets: Showdown's
//! `hitStepInvulnerabilityEvent`, `hitStepTryHitEvent`, `hitStepTypeImmunity`,
//! `hitStepAccuracy` and `hitStepBreakProtect`, in that order.
//!
//! First, a target in the middle of a two-turn move, such as Bounce, dodges most moves
//! (`semi_invulnerable.rs`), unless No Guard lets the move through: Showdown's `Invulnerability`
//! event (`invulnerability.rs`). A dodge is written as a miss, as for accuracy below.
//! Helping Hand always reaches its target, as does Toxic used by a Poison type: Showdown
//! checks both by id before asking the event. Between the two, Champions makes a target
//! inside its partner's mouth through Commander dodge (`conditions/commanding.rs`).
//!
//! Each step goes through every target before the next starts, so a spread move's
//! `-immune` lines all come before its accuracy rolls. A status move's own check that it
//! can hit, as Helping Hand's and Disable's, isn't one of these steps: Showdown runs it
//! as the move hits, after accuracy (`use_move.rs`).
//!
//! Then Showdown's `TryHit` event can stop the move at each target (`try_hit.rs`): Psychic
//! Terrain for a move with raised priority at a grounded foe, Protect and the rest of its
//! family, such as Quick Guard, for a move they guard against, each saying so with
//! `-activate`, and the targets' abilities, as Sturdy's and Volt Absorb's. Then the
//! target's types can make it immune, then a Grass type is immune to a powder move such
//! as Spore, then the move's own check can make it immune, as Mean Look's for a Ghost
//! type, then a Dark type to a move made faster by Prankster (`hit_immunity.rs`), and
//! then accuracy is rolled for each target (`accuracy.rs`), unless the move can't miss,
//! as it can't once a target's Flash Fire has taken it. A one-hit knockout move's own
//! immunity comes just before its accuracy. A miss is written as `-miss`; a move aimed
//! at one Pokémon also gets `[miss]` on its `move` line. Last, a move such as Feint ends
//! its targets' protections and the guards on their side.
//!
//! Besides the targets reached, the steps say whether any of them failed at a target it
//! didn't reach. Every stop is Showdown's `false` except the Protect family's, whose
//! `onTryHit` gives `NOT_FAIL`, so a move that reaches nobody fails, or is only skipped
//! when those alone stopped it (`move_result.rs`).
//!
//! While Dragon Darts is to hit each of two targets once, a miss, a dodge, Protect or a
//! type immunity stops it at one of them without saying so, and it then hits the other
//! twice (`smart_target.rs`).

use crate::accuracy::accuracy;
use crate::battle::Battle;
use crate::conditions::At;
use crate::conditions::commanding;
use crate::effects;
use crate::hit_immunity;
use crate::invulnerability;
use crate::moves::{self, Usable};
use crate::try_hit;
use crate::{Arg, Effect, LineKind, PokemonId, RollId, StepError, Tag, TypeName};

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
    if id == "helpinghand" {
        return Ok(false);
    }
    // Champions checks Commander before anything else can let the move through.
    if commanding::is_commanding(battle, target) {
        return Ok(true);
    }
    if poison_toxic {
        return Ok(false);
    }
    invulnerability::dodges(battle, usable.id, user, target)
}

/// The targets a move reaches, and whether a step failed at any of the others.
pub(crate) struct Reached {
    /// The targets it reaches, in order.
    pub targets: Vec<PokemonId>,
    /// Whether a step failed at any target it didn't reach: Showdown's `false`, from all
    /// but Protect, whose `onTryHit` gives `NOT_FAIL` (`move_result.rs`).
    pub failed_somewhere: bool,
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
) -> Result<Reached, StepError> {
    let aimed = targets.len();
    let mut in_reach = Vec::new();
    for &target in targets {
        if dodges(battle, usable, user, target)? {
            miss(battle, user, target, spread, smart)?;
        } else {
            in_reach.push(target);
        }
    }
    let targets = &in_reach[..];
    let stopped_by = try_hit::run(battle, usable, user, targets, smart)?;
    let mut tried = Vec::new();
    // Once Flash Fire takes the move, it can't miss any other target.
    let mut sure = false;
    let mut protected = 0;
    for (&target, stopped_by) in targets.iter().zip(stopped_by) {
        match stopped_by {
            None => tried.push(target),
            Some(effect) if moves::protect::blocked(effect) => protected += 1,
            // A Pokémon has one ability, so one that stopped the move is Flash Fire if
            // it has it.
            Some(Effect::Ability(_)) => {
                sure |= effects::flash_fire_took(battle, usable, user, target);
            }
            Some(_) => {}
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
        break_protection(battle, usable, &reached);
    }
    let failed_somewhere = reached.len() + protected < aimed;
    Ok(Reached {
        targets: reached,
        failed_somewhere,
    })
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

/// Showdown's `hitStepBreakProtect`, for a move such as Feint: it ends its targets'
/// protections of the Protect family and the guards on their side, and if it ended any,
/// their Protect counter, saying `-activate|p2a: Snorlax|move: Feint`, or `move:
/// <name>|[broken]` for another such move.
fn break_protection(battle: &mut Battle<'_>, usable: &Usable, targets: &[PokemonId]) {
    const OWN: [&str; 7] = [
        "banefulbunker",
        "burningbulwark",
        "kingsshield",
        "obstruct",
        "protect",
        "silktrap",
        "spikyshield",
    ];
    const SIDE: [&str; 4] = ["craftyshield", "matblock", "quickguard", "wideguard"];
    for &target in targets {
        let mut broke = false;
        for id in OWN {
            if battle.state.pokemon(target).volatiles().contains(id) {
                battle.remove_condition(At::Volatile(target, id));
                broke = true;
            }
        }
        for id in SIDE {
            if battle.state.side(target.side).conditions().contains(id) {
                battle.remove_condition(At::Side(target.side, id));
                broke = true;
            }
        }
        if !broke {
            continue;
        }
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
}

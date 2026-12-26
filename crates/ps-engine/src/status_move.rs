//! What a status move does to the Pokémon it reached, once the steps of a hit have
//! decided which those are (`use_move.rs`): Showdown's `spreadMoveHit` for a status move.
//!
//! First the move's own check that it can hit (`onTryHit`), at the first target only,
//! as Showdown does: no spread move has one. Then Showdown's `TryPrimaryHit` event runs
//! for each target (`try_primary_hit.rs`): a target behind a substitute that the move
//! doesn't get past is taken out, with a `-fail` for each (`moves/substitute.rs`).
//! Only then does the move act on each target left, in order: it changes stats, heals,
//! gives a status, forces the target out, or does what its code does. So a spread move
//! such as Sweet Scent says it failed against a substitute before it lowers the other
//! target's evasion. A move aimed at the field or a side acts once.
//!
//! A spread status move that forces anyone out or makes its user faint stops the battle
//! instead (`moves.rs`): Showdown forces targets out only after it has acted on all of
//! them, which this doesn't do. One with code, such as Corrosive Gas, runs it for each
//! target in turn.
//!
//! Then, unless the move is aimed at the field or a side, Showdown's `EmergencyExit`
//! event runs for every target with HP left, as after an attack (`emergency_exit.rs`),
//! counting the HP before as what it was left with the last time it lost any this turn.
//! So a Pokémon hurt earlier in the turn can leave once Pain Split or Belly Drum takes
//! it to half its HP.

use std::borrow::Cow;

use crate::arithmetic::round_fraction;
use crate::attack;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::drag;
use crate::emergency_exit;
use crate::moves::Usable;
use crate::set_status::Outcome;
use crate::targets;
use crate::trace::Bearer;
use crate::try_primary_hit::{self, Struck};
use crate::{Arg, Effect, Handler, LineKind, PokemonId, Position, StepError, Tag};

/// What a status move does to the targets it reached, in the move's `occurrence`th use
/// this turn. It fails if its own check that it can hit says no, as Showdown's
/// `onTryHit` for it, which runs as the move hits, after accuracy.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    position: Position,
    reached: &[PokemonId],
    spread: bool,
    occurrence: u8,
) -> Result<(), StepError> {
    let Some(&first) = reached.first() else {
        return Ok(());
    };
    if let Some(try_hit) = usable.hooks.and_then(|hooks| hooks.try_hit) {
        // Showdown's `singleEvent('TryHit')`, not its `TryHit` event (`try_hit.rs`).
        let effect = Effect::Move(usable.id);
        let holder = Bearer::Pokemon(user);
        let hits = battle.run_single_event(effect, holder, Handler::TryHit, |battle| {
            Ok(try_hit(battle, user, first))
        })?;
        if !hits {
            fail(battle, user)?;
            return Ok(());
        }
    }
    if targets::at_field_or_side(usable.data.target) {
        return apply(battle, usable, user, first, occurrence);
    }
    // Showdown's `TryPrimaryHit`, target by target, where a substitute makes the move
    // fail at its holder.
    let effect = Effect::Move(usable.id).name();
    let mut hit = Vec::with_capacity(reached.len());
    for &target in reached {
        let event = Hit {
            usable,
            user,
            target,
            spread,
            bond_again: false,
            moment: attack::moment(battle, position, effect, user, target, None),
            occurrence,
            earlier_damage: 0,
            smart: false,
        };
        match try_primary_hit::run(battle, &event)? {
            Struck::Target => hit.push(target),
            Struck::Failed => {}
            Struck::Substitute => {
                return Err(StepError::Unported(Cow::Borrowed(
                    "a status move that hits a substitute in `TryPrimaryHit`",
                )));
            }
        }
    }
    // Showdown's hits end at once, with no `EmergencyExit` event, when the move did
    // nothing to any target.
    if hit.is_empty() {
        return Ok(());
    }
    for target in hit {
        apply(battle, usable, user, target, occurrence)?;
    }
    // Showdown's `hitStepMoveHitLoop` runs the `EmergencyExit` event for every target
    // with HP, even of a status move, counting it as having taken no HP, and even one
    // its `TryPrimaryHit` left out: it asks its own list of targets, not the hit's.
    let exits: Vec<(PokemonId, u32)> = reached.iter().map(|&target| (target, 0)).collect();
    emergency_exit::after_hits(battle, &exits)
}

/// Says the move failed: `-fail`, and `[still]` on its `move` line, as when it fails at
/// a substitute (`moves/substitute.rs`).
pub(crate) fn fail(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    battle.add_fail(user);
    battle.attr_last_move(Tag::Still, None)
}

/// What a move does on hitting, as Showdown's `runMoveEffects` for one target, then
/// its forcing the target out, in the move's `occurrence`th use this turn.
fn apply(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    occurrence: u8,
) -> Result<(), StepError> {
    let id = usable.id;
    if !usable.boosts.is_empty() {
        battle.boost(target, &usable.boosts, Some(user), Effect::Move(id), false)?;
    }
    if let Some((numerator, denominator)) = usable.data.heal {
        let pokemon = battle.state.pokemon(target);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        if hp >= max {
            let args = vec![battle.pokemon_arg(target), Arg::Text("heal".into())];
            battle.add(LineKind::Fail, args);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(());
        }
        // Showdown rounds to the nearest, halves up, and doesn't clamp.
        let amount = round_fraction(max, numerator, denominator);
        let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
        battle.set_hp(target, healed);
        let line = vec![battle.pokemon_arg(target), Arg::Hp(battle.hp_info(target))];
        battle.add_with_hp(target, LineKind::Heal, line);
    }
    // A status that can't start stops the rest of what the move does, saying nothing
    // more.
    if let Some(status) = usable.data.status
        && battle.try_set_status(target, status, user, Effect::Move(id))? != Outcome::Started
    {
        return Ok(());
    }
    // Roar fails if there's no one to bring in. Nothing ported forces a switch and does
    // anything else.
    if usable.data.force_switch == Some(true) {
        if !battle.can_bring_in(target.side) {
            battle.add_fail(user);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(());
        }
        let position = battle
            .state
            .position(user)
            .expect("its user is on the field");
        let name = Effect::Move(usable.id).name();
        let moment = attack::moment(battle, position, name, user, target, None);
        let dragged_in = drag::roll_name(battle, moment, occurrence);
        battle.force_out(user, target, dragged_in)?;
    }
    let hit = usable.hooks.map(|hooks| hooks.hit);
    if hit.is_some() {
        battle.trace_handler(Effect::Move(id), Bearer::Pokemon(user), Handler::Hit);
    }
    if let Some(hit) = hit
        && !hit(battle, user, target)?
    {
        battle.add_fail(user);
        battle.attr_last_move(Tag::Still, None)?;
    }
    // Memento makes its user faint once it has hit, as Showdown's `faint`: straight to
    // 0 HP, with no line until the faint is told.
    if usable.data.selfdestruct == Some(ps_data::SelfDestruct::IfHit) {
        battle.set_hp(user, 0);
        battle.queue_faint(user, Some(user), true);
    }
    Ok(())
}

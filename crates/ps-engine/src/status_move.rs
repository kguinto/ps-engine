//! What a status move does to the Pokémon it reached, once the steps of a hit have
//! decided which those are (`use_move.rs`): Showdown's `spreadMoveHit` for a status move.
//!
//! First the move's own check that it can hit (`onTryHit`), at the first target only,
//! as Showdown does: no spread move has one. If it says no, the move fails, with `-fail`
//! for Showdown's `false`, or with nothing more for `null` or `NOT_FAIL`, once the
//! check has said why itself, as a second Substitute does. Then Showdown's
//! `TryPrimaryHit` event runs for each target (`try_primary_hit.rs`): a target behind a
//! substitute that the move doesn't get past is taken out, with a `-fail` for each
//! (`moves/substitute.rs`). Only then does the move act on each target left, in order:
//! it changes stats, heals, gives a status, confuses the target, as Confuse Ray does
//! (`conditions/confusion.rs`), or does what its code does; then the target's effects
//! react to the hit (Showdown's `Hit` event, `one_hit.rs`), as Own Tempo says it can't be
//! confused; then the move forces the target out, as Roar does. So a spread move such as
//! Sweet Scent says it failed against a substitute before it lowers the other target's
//! evasion. A move aimed at the field or a side acts once, and nothing reacts to it.
//!
//! A Pokémon revived in its slot that waits there to switch back in isn't active, and
//! Showdown refuses to change its stats, which makes a move such as Charm fail loudly
//! there, to heal it, or to give it a status, but a condition such as Yawn's starts on
//! it, unnumbered (`conditions/lifecycle.rs`), until it switches in. A move such as Roar
//! forces it out as any target, so another is dragged in to its slot in its place
//! (`drag.rs`).
//!
//! A move fails, `-fail`, once it has acted on every target, if it failed loudly at one
//! and did nothing at any: its confusion failed, as at a target confused already, or its
//! code gave Showdown's `false` ([`HitOutcome`]). Flatter that raised its target's
//! Special Attack hasn't failed. A quiet failure, Showdown's `null`, as when Sweet Veil
//! stops Rest's sleep or Vital Spirit refuses Yawn's drowsiness, says nothing more, but
//! the move still failed at that target: it isn't counted as hitting it, and fails for
//! Stomping Tantrum if it did nothing anywhere (`move_result.rs`).
//!
//! A spread status move that forces anyone out or makes its user faint stops the battle
//! instead (`moves.rs`): Showdown forces targets out only after it has acted on all of
//! them, which this doesn't do. One with code, such as Corrosive Gas, runs it for each
//! target in turn.
//!
//! Unless the move is aimed at the field or a side, what follows is Showdown's
//! `hitStepMoveHitLoop`, as after an attack's hits, and it gives up at once if the move
//! failed at every target, loudly or quietly. A substitute that made it fail isn't a
//! failure there, nor is code that gives Showdown's `NOT_FAIL`, as Heal Pulse at full
//! HP. First comes a check for effects waiting to act (`Update`), as a Persim
//! Berry to eat, named as a hit of a move that hits once (`t1:p1a:swagger:effect-order`),
//! then the knockouts, as Memento's user's, are told. Each target the move did
//! something to, other than its user, then keeps a record of it, with no damage
//! (`attacked_by.rs`), which makes its types known to its foes as the next turn starts
//! (`set_type.rs`). Then comes a second check, named `after-hits`, and last Showdown's
//! `EmergencyExit` event for every target with HP left (`emergency_exit.rs`), counting
//! the HP before as what it was left with the last time it lost any this turn. So a
//! Pokémon hurt earlier in the turn can leave once Pain Split or Belly Drum takes it to
//! half its HP.

use std::borrow::Cow;

use crate::arithmetic::round_fraction;
use crate::attack;
use crate::battle::Battle;
use crate::conditions::confusion;
use crate::damage::Hit;
use crate::drag;
use crate::emergency_exit;
use crate::moves::{HitOutcome, OwnTryHit, Usable};
use crate::one_hit;
use crate::set_status::Outcome;
use crate::status_guards::Refusal;
use crate::targets;
use crate::trace::Bearer;
use crate::try_primary_hit::{self, Struck};
use crate::{Arg, Effect, Handler, LineKind, PokemonId, Position, Stage, StepError, Tag};

/// What a status move does to the targets it reached, in the move's `occurrence`th use
/// this turn. It fails if its own check that it can hit says no, as Showdown's
/// `onTryHit` for it, which runs as the move hits, after accuracy.
///
/// Gives back the targets a spread move's `[spread]` names: all it reached, unless it
/// did nothing to any, as Showdown's `hitStepMoveHitLoop` counts every target as hit
/// once one hit counts, and none if all failed. A target whose substitute made the move
/// fail counts, as Showdown's `null` isn't a failure there. A move aimed at the field or
/// a side gives back the Pokémon it's aimed at if it did something, and nobody if not.
/// It gives back nobody, too, if the move's own check ([`OwnTryHit`]) said no, loudly or
/// quietly. So the move worked if it gives back anyone (`move_result.rs`).
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    position: Position,
    reached: &[PokemonId],
    spread: bool,
    occurrence: u8,
) -> Result<Vec<PokemonId>, StepError> {
    let Some(&first) = reached.first() else {
        return Ok(Vec::new());
    };
    if let Some(try_hit) = usable.hooks.and_then(|hooks| hooks.try_hit) {
        // Showdown's `singleEvent('TryHit')`, not its `TryHit` event (`try_hit.rs`).
        let effect = Effect::Move(usable.id);
        let holder = Bearer::Pokemon(user);
        let refused =
            battle.run_single_event(effect, holder, Handler::TryHit, |battle| match try_hit {
                OwnTryHit::Check(check) => {
                    Ok((!check(battle, user, first)).then_some(Refusal::Loud))
                }
                OwnTryHit::Act(act) => act(battle, user, first),
            })?;
        // Showdown's `spreadMoveHit` writes `-fail` only for `false`, but the move fails
        // either way.
        if let Some(refusal) = refused {
            if refusal == Refusal::Loud {
                fail(battle, user)?;
            }
            return Ok(Vec::new());
        }
    }
    if targets::at_field_or_side(usable.data.target) {
        let applied = apply(battle, usable, user, first, occurrence, None)?;
        if applied == Applied::Failed {
            fail(battle, user)?;
        }
        return Ok(if applied.counts() {
            reached.to_vec()
        } else {
            Vec::new()
        });
    }
    let effect = Effect::Move(usable.id).name();
    let at = |battle: &Battle<'_>, target| Hit {
        usable,
        user,
        target,
        spread,
        bond_again: false,
        moment: attack::moment(battle, position, effect, user, target, None),
        occurrence,
        earlier_damage: 0,
        smart: false,
        effectiveness: None,
    };
    // Showdown's `TryPrimaryHit`, target by target, where a substitute makes the move
    // fail at its holder.
    let mut hit = Vec::with_capacity(reached.len());
    for &target in reached {
        let event = at(battle, target);
        match try_primary_hit::run(battle, &event)? {
            Struck::Target => hit.push(target),
            Struck::Failed => {}
            // Unreachable: Showdown's Substitute takes no hit from a status move, which
            // gets no damage from `getDamage` and fails there (`moves/substitute.rs`).
            Struck::Substitute => {
                return Err(StepError::Unported(Cow::Borrowed(
                    "a status move that hits a substitute in `TryPrimaryHit`",
                )));
            }
        }
    }
    let hit_count = hit.len();
    let mut applied = Vec::with_capacity(hit_count);
    for target in hit {
        let event = at(battle, target);
        let result = apply(battle, usable, user, target, occurrence, Some(&event))?;
        applied.push((target, result));
    }
    // Showdown says the move failed once it has acted on every target, if it failed
    // loudly at one and did nothing at any.
    let did = |&(_, result): &(PokemonId, Applied)| result == Applied::Did;
    if applied.iter().any(|&(_, result)| result == Applied::Failed) && !applied.iter().any(did) {
        fail(battle, user)?;
    }
    // Showdown's `hitStepMoveHitLoop` gives up at once, as for an attack, if the move
    // failed at every target, quietly or loudly: `runMoveEffects` turns `null` into
    // `false`. A substitute's `null` in `TryPrimaryHit` isn't turned, so it counts.
    let counted = hit_count < reached.len() || applied.iter().any(|&(_, result)| result.counts());
    if !counted {
        return Ok(Vec::new());
    }
    let this_use = (position, usable.id, occurrence);
    battle.check_waiting_in_use(this_use, None, None)?;
    battle.resolve_hit_faints(user)?;
    // Then each target the move did something to, other than its user, keeps a record of
    // it (`attacked_by.rs`), even an ally: Showdown's `gotAttacked`, for each target
    // `spreadMoveHit` didn't drop, which drops `NOT_FAIL` too.
    for &(target, result) in &applied {
        if result == Applied::Did && target != user {
            battle.record_status_move(target, user);
        }
    }
    battle.check_waiting_in_use(this_use, None, Some(Stage::AfterHits))?;
    // Showdown's `hitStepMoveHitLoop` runs the `EmergencyExit` event for every target
    // with HP, even of a status move, counting it as having taken no HP, and even one
    // its `TryPrimaryHit` left out: it asks its own list of targets, not the hit's.
    let exits: Vec<(PokemonId, u32)> = reached.iter().map(|&target| (target, 0)).collect();
    emergency_exit::after_hits(battle, &exits)?;
    Ok(reached.to_vec())
}

/// Says the move failed: `-fail`, and `[still]` on its `move` line, as when it fails at
/// a substitute (`moves/substitute.rs`).
pub(crate) fn fail(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    battle.add_fail(user);
    battle.attr_last_move(Tag::Still, None)
}

/// How what a status move did to a target counts towards whether it failed: Showdown's
/// `didSomething` for the target. Either failure makes the move fail at the target
/// ([`HitOutcome`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Applied {
    /// It did something: `true`, or it tried nothing (`undefined`).
    Did,
    /// It did nothing, and said why, but the move doesn't fail: `NOT_FAIL`. It counts as
    /// hitting the target, but the target keeps no record of it.
    NotFail,
    /// It did nothing, and said why, or nothing more is to be said: `null`, as when an
    /// ability refuses the condition the move would start, or a failure it has already
    /// written.
    Quiet,
    /// It did nothing, and the move fails loudly, with `-fail` and `[still]`, unless it
    /// did something to another target: `false`.
    Failed,
}

impl Applied {
    /// Whether it counts as hitting the target, for whether the move worked and for
    /// Showdown's `hitStepMoveHitLoop` to go on: anything but `false`, which
    /// `runMoveEffects` makes of `null` too.
    fn counts(self) -> bool {
        matches!(self, Self::Did | Self::NotFail)
    }
}

/// What a target's result is once the move's own code has given back `hit`, after the
/// rest of what the move did gave `earlier`, or `None` if it tried nothing else:
/// Showdown's `combineResults`, in which something done outweighs a loud failure, that
/// a quiet one, and that `NOT_FAIL`, and code that gives back nothing leaves the result
/// as it was.
fn combine(earlier: Option<Applied>, hit: HitOutcome) -> Option<Applied> {
    let hit = match hit {
        HitOutcome::Nothing => return earlier,
        HitOutcome::Did => Applied::Did,
        HitOutcome::NotFail => Applied::NotFail,
        HitOutcome::Quiet => Applied::Quiet,
        HitOutcome::Failed => Applied::Failed,
    };
    Some(match (earlier, hit) {
        (None, hit) => hit,
        (Some(Applied::Did), _) | (_, Applied::Did) => Applied::Did,
        (Some(Applied::Failed), _) | (_, Applied::Failed) => Applied::Failed,
        (Some(Applied::Quiet), _) | (_, Applied::Quiet) => Applied::Quiet,
        (Some(Applied::NotFail), Applied::NotFail) => Applied::NotFail,
    })
}

/// What a move does on hitting, as Showdown's `runMoveEffects` for one target, with the
/// target's effects' reactions (`Hit`) if the move hit it as `event`, then its forcing
/// the target out, in the move's `occurrence`th use this turn.
fn apply(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    occurrence: u8,
    event: Option<&Hit<'_>>,
) -> Result<Applied, StepError> {
    let id = usable.id;
    // Showdown's `boost` gives `null` when no stat changed, which counts as having done
    // nothing unless the move does something else, but `false` for a Pokémon revived in
    // its slot that waits there to switch back in, which isn't active, and the move then
    // fails loudly.
    let boosts = !usable.boosts.is_empty();
    let waiting = battle.inactive_in_slot.contains(&target);
    let boosted =
        boosts && battle.boost(target, &usable.boosts, Some(user), Effect::Move(id), false)?;
    // Something that changes counts as having done something, whatever else did nothing.
    let mut did = boosted;
    if let Some((numerator, denominator)) = usable.data.heal {
        let pokemon = battle.state.pokemon(target);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        if hp >= max {
            let args = vec![battle.pokemon_arg(target), Arg::Text("heal".into())];
            battle.add(LineKind::Fail, args);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(Applied::Quiet);
        }
        // Showdown rounds to the nearest, halves up, and doesn't clamp. Effects may stop
        // the heal, as Heal Block does (`try_heal.rs`), and the move then fails, as it
        // does at a Pokémon waiting in its slot, which Showdown's `heal` refuses after
        // its effects have been asked.
        let amount = round_fraction(max, numerator, denominator);
        let amount = battle.try_heal(target, Some(user), Effect::Move(id).into(), amount)?;
        if amount == 0 || waiting {
            fail(battle, user)?;
            return Ok(Applied::Quiet);
        }
        let healed = u16::try_from((hp + amount).min(max)).expect("it's at most the maximum");
        battle.set_hp(target, healed);
        let line = vec![battle.pokemon_arg(target), Arg::Hp(battle.hp_info(target))];
        battle.add_with_hp(target, LineKind::Heal, line);
        did = true;
    }
    // A status that can't start stops the rest of what the move does, saying nothing
    // more.
    if let Some(status) = usable.data.status {
        if battle.try_set_status(target, status, user, Effect::Move(id))? != Outcome::Started {
            return Ok(Applied::Quiet);
        }
        did = true;
    }
    // `None` while the move has tried nothing, Showdown's `undefined`, which counts as
    // having done something unless its code says otherwise.
    let mut applied = if did {
        Some(Applied::Did)
    } else if boosts && waiting {
        Some(Applied::Failed)
    } else if boosts {
        Some(Applied::Quiet)
    } else {
        None
    };
    // Confusion from the move's data, as Confuse Ray's and Flatter's. A ported move's
    // code starts its own condition.
    if usable.hooks.is_none() && usable.data.volatile_status.as_deref() == Some("confusion") {
        applied = Some(
            match confusion::try_start(battle, target, user, Effect::Move(id))? {
                _ if boosted => Applied::Did,
                Outcome::Started => Applied::Did,
                Outcome::Stopped => Applied::Quiet,
                Outcome::Failed => Applied::Failed,
            },
        );
    }
    // Roar fails if there's no one to bring in. Nothing ported forces a switch and does
    // anything else.
    let force_switch = usable.data.force_switch == Some(true);
    if force_switch && !battle.can_bring_in(target.side) {
        battle.add_fail(user);
        battle.attr_last_move(Tag::Still, None)?;
        return Ok(Applied::Quiet);
    }
    let hit = usable.hooks.map(|hooks| hooks.hit);
    if hit.is_some() {
        battle.trace_handler(Effect::Move(id), Bearer::Pokemon(user), Handler::Hit);
    }
    if let Some(hit) = hit {
        applied = combine(applied, hit(battle, user, target)?);
    }
    // Showdown's `Hit` event for the target's effects, as Own Tempo's says it can't be
    // confused, before Showdown forces the target out.
    if let Some(event) = event {
        one_hit::react_to_hit(battle, event, false)?;
    }
    if force_switch {
        let position = battle
            .state
            .position(user)
            .expect("its user is on the field");
        let name = Effect::Move(usable.id).name();
        let moment = attack::moment(battle, position, name, user, target, None);
        let dragged_in = drag::roll_name(battle, moment, occurrence);
        // Commander's conditions refuse outright, which Showdown's `forceSwitch` makes a
        // failure of a status move.
        if battle.force_out(user, target, dragged_in)? {
            battle.add_fail(user);
            battle.attr_last_move(Tag::Still, None)?;
            applied = Some(Applied::Quiet);
        }
    }
    // Memento makes its user faint once it has hit, as Showdown's `faint`: straight to
    // 0 HP, with no line until the faint is told.
    if usable.data.selfdestruct == Some(ps_data::SelfDestruct::IfHit) {
        battle.set_hp(user, 0);
        battle.queue_faint(user, Some(user), true);
    }
    Ok(applied.unwrap_or(Applied::Did))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::usable;
    use crate::{LogEntry, MoveId, Rolls, sample_battle};

    /// Life Dew from p1a on p1b, which has 1 HP left and may wait in its slot to switch
    /// back in: what it did there, p1b's HP after, and the kinds of lines written.
    fn life_dew_on_the_partner(waiting: bool) -> (Applied, u16, Vec<LineKind>) {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let at = |position| state.at(position).expect("on the field");
        let (user, partner) = (at(Position::P1A), at(Position::P1B));
        battle.set_hp(partner, 1);
        if waiting {
            battle.inactive_in_slot = vec![partner];
        }
        let life_dew = usable(&battle, MoveId::new("lifedew").expect("a move")).unwrap();
        let applied = apply(&mut battle, &life_dew, user, partner, 1, None).unwrap();
        let hp = battle.state.pokemon(partner).hp();
        let kinds = battle
            .finish()
            .log
            .into_iter()
            .map(|entry| match entry {
                LogEntry::Line(line) | LogEntry::Split { secret: line, .. } => line.kind,
            })
            .collect();
        (applied, hp, kinds)
    }

    // Showdown's `combineResults` for what a move's code gives back after the rest of
    // what the move did.
    #[test]
    fn a_moves_code_combines_with_the_rest_as_showdown_does() {
        use Applied::{Did, Failed, NotFail, Quiet};
        let cases = [
            (None, HitOutcome::Nothing, None),
            (None, HitOutcome::Quiet, Some(Quiet)),
            (Some(Quiet), HitOutcome::Nothing, Some(Quiet)),
            (Some(Quiet), HitOutcome::Did, Some(Did)),
            (Some(Quiet), HitOutcome::Failed, Some(Failed)),
            (Some(Failed), HitOutcome::Quiet, Some(Failed)),
            (Some(Did), HitOutcome::Failed, Some(Did)),
            (Some(Did), HitOutcome::Quiet, Some(Did)),
            (None, HitOutcome::NotFail, Some(NotFail)),
            (Some(NotFail), HitOutcome::Quiet, Some(Quiet)),
            (Some(Quiet), HitOutcome::NotFail, Some(Quiet)),
            (Some(Failed), HitOutcome::NotFail, Some(Failed)),
            (Some(NotFail), HitOutcome::Did, Some(Did)),
        ];
        for (earlier, hit, combined) in cases {
            assert_eq!(combine(earlier, hit), combined, "{earlier:?} then {hit:?}");
        }
    }

    // No Champions battle can show this: Life Dew is the only move with a heal in its
    // data aimed at anyone but its user, and only at its user's side, where the waiting
    // Pokémon's ally is the one that revived it, and has moved.
    #[test]
    fn a_heal_fails_at_a_pokemon_waiting_in_its_slot() {
        let (applied, hp, kinds) = life_dew_on_the_partner(false);
        assert_eq!(applied, Applied::Did);
        assert!(hp > 1);
        assert!(kinds.contains(&LineKind::Heal));
        let (applied, hp, kinds) = life_dew_on_the_partner(true);
        assert_eq!(applied, Applied::Quiet);
        assert_eq!(hp, 1);
        assert_eq!(kinds, vec![LineKind::Fail]);
    }
}

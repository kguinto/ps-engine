//! Raising and lowering stats: Showdown's `boost`, with the effects that can turn, stop
//! or react to a change.
//!
//! First the target's own effects may turn or double the change as asked, as Showdown's
//! `ChangeBoost` event: Contrary turns raises into drops and drops into raises, and
//! Simple doubles them. Then each change is capped to what the stat can still move by,
//! so a stat at -6 asks to drop by 0. Then the target's own effects may change the list,
//! as Showdown's `TryBoost` event: Clear Body takes out drops, and Mirror Armor takes
//! them out and makes them on whoever caused them (`effects/abilities/`). The target's
//! allies' effects may too, as Flower Veil does. The event runner runs them
//! (`event_runner.rs`), in Showdown's order, and settles a tie with a roll named after
//! the target and what caused the change: the order can change what's said, as when
//! Clear Body and a Flower Veil beside it both keep a drop out and only the first says
//! so.
//!
//! What's left changes the stats, each with its line, and after each stat that moved,
//! the target's effects are told of it (`AfterEachBoost`), as Defiant raises its
//! holder's Attack after a foe lowers a stat, before the next stat changes. A stat that
//! couldn't move still gets a line, unless the change came with something else, such as
//! a move's side effect or Intimidate (Showdown's `isSecondary`), or, for an ability's,
//! unless it's neither that nor the holder's own change, as Defiant's is (`isSelf`).
//! Last, the target's effects, and its foes', are told of the change as made
//! (`AfterBoost`, `after_boost.rs`), as Rattled is of Intimidate's. If anything changed,
//! the target notes whether the change, as capped, asked to raise or lower any stat, for
//! the rest of the turn (`turn_history.rs`), as Lash Out asks. Whether anything changed
//! is given back, which Parting Shot needs.
//! Belly Drum's and Anger Point's changes say `-setboost` instead, with the stage the
//! stat ends at (`moves/bellydrum.rs`).

use std::borrow::Cow;
use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{Hooks, TryBoost};
use crate::event_runner;
use crate::{
    Arg, BoostStat, Effect, EffectMoment, Handler, LineKind, Moment, MoveId, PokemonId, Question,
    Stage, StepError,
};

/// A change to stats that the target's effects may alter before it's made.
pub(crate) struct Attempt {
    /// Whose stats change.
    pub target: PokemonId,
    /// The stats to change and by how much, in order, each already capped.
    pub changes: Vec<(BoostStat, i8)>,
    /// Who caused it, if anyone: the user of a move, or the holder of an ability.
    pub source: Option<PokemonId>,
    /// What caused it.
    pub effect: Effect,
    /// Whether it's the condition of the move `effect` names that causes it, as Syrup
    /// Bomb's, rather than the move itself: Showdown's effect is then the condition, which
    /// has no side effects.
    pub by_condition: bool,
}

impl Attempt {
    /// Whether the change comes from a move with side effects, as Showdown's check for
    /// `secondaries` on the effect: Clear Body says nothing of the drops it stops then.
    pub(crate) fn by_move_with_side_effects(&self, battle: &Battle<'_>) -> bool {
        let Effect::Move(id) = self.effect else {
            return false;
        };
        if self.by_condition {
            return false;
        }
        let data = battle.patch.moves[id.as_str()];
        data.secondary.is_some() || data.secondaries.is_some()
    }
}

/// When a stat that can't go any further still gets a line: Showdown's `isSecondary`
/// and `isSelf`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    /// Unless the change comes from an ability.
    Plain,
    /// Only for an ability's change, for one that comes with something else, such as a
    /// move's side effect or Intimidate's. An ability isn't shown then.
    Secondary,
    /// Only for an ability's change, for one that's part of what its cause does
    /// itself, as Defiant's or Strength Sap's.
    Own,
}

/// Whether a change says the stage each stat ends at, `-setboost`, rather than how far it
/// moved: Belly Drum's (`moves/bellydrum.rs`) and Anger Point's.
fn sets_boost(effect: Effect) -> bool {
    crate::moves::bellydrum::sets_boost(effect)
        || matches!(effect, Effect::Ability(id) if id.as_str() == "angerpoint")
}

impl Battle<'_> {
    /// Raises or lowers stats, as Showdown's `boost`, and says whether any changed.
    /// `source` caused it, through `effect`. `secondary` is for a change that comes with
    /// something else, such as a move's side effect or Intimidate's, which says nothing
    /// of a stat that can't go any further.
    pub(crate) fn boost(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        source: Option<PokemonId>,
        effect: Effect,
        secondary: bool,
    ) -> Result<bool, StepError> {
        let said = if secondary {
            Said::Secondary
        } else {
            Said::Plain
        };
        self.boost_as(target, changes, source, effect, said, false)
    }

    /// Raises or lowers a Pokémon's stats through its own ability, which it causes
    /// itself, as Defiant does: Showdown's `boost` with `isSelf`. The ability is shown
    /// before a stat that moves, and a stat that can't go any further still gets a line.
    pub(crate) fn boost_by_own_ability(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        effect: Effect,
    ) -> Result<bool, StepError> {
        self.boost_as(target, changes, Some(target), effect, Said::Own, false)
    }

    /// Raises or lowers stats as a change `source` causes to `target` as part of what
    /// it does itself, as Strength Sap's drop and Magnetic Flux's raises are: Showdown's
    /// `boost` with `isSelf`. A stat that can't go any further gets no line, unless the
    /// change comes from an ability.
    pub(crate) fn boost_as_self(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        source: PokemonId,
        effect: Effect,
    ) -> Result<bool, StepError> {
        self.boost_as(target, changes, Some(source), effect, Said::Own, false)
    }

    /// Raises or lowers stats as a move's condition does on its own, caused by `source`,
    /// as Syrup Bomb's lowers its holder's Speed at the end of each turn: Showdown's
    /// `boost` with the condition as the effect. A stat that can't go any further still
    /// gets a line, and Clear Body says it kept a drop out.
    ///
    /// # Errors
    ///
    /// As [`Battle::boost`].
    pub(crate) fn boost_by_move_condition(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        source: PokemonId,
        id: MoveId,
    ) -> Result<bool, StepError> {
        let effect = Effect::Move(id);
        self.boost_as(target, changes, Some(source), effect, Said::Plain, true)
    }

    fn boost_as(
        &mut self,
        target: PokemonId,
        changes: &[(BoostStat, i8)],
        source: Option<PokemonId>,
        effect: Effect,
        said: Said,
        by_condition: bool,
    ) -> Result<bool, StepError> {
        if self.state.pokemon(target).hp() == 0
            || self.state.position(target).is_none()
            || self.inactive_in_slot.contains(&target)
        {
            return Ok(false);
        }
        // Showdown's `foePokemonLeft` counts a foe out of HP until it has fainted, so a
        // move that knocks out the last foe still changes its user's stats.
        let foe = target.side.foe();
        let foe_left = self
            .state
            .side(foe)
            .lineup()
            .iter()
            .any(|&index| !self.fainted(PokemonId { side: foe, index }));
        if !foe_left {
            return Ok(false);
        }
        let mut attempt = Attempt {
            target,
            changes: changes.to_vec(),
            source,
            effect,
            by_condition,
        };
        change_boost(self, target, &mut attempt)?;
        // Showdown's `getCappedBoost` leaves out a change of 0 as asked, and caps the rest
        // to what each stat can still move by.
        let boosts = *self.state.pokemon(target).boosts();
        attempt.changes = attempt
            .changes
            .iter()
            .filter(|&&(_, change)| change != 0)
            .map(|&(stat, change)| {
                let before = boosts.get(stat);
                (stat, (before + change).clamp(-6, 6) - before)
            })
            .collect();
        try_boost(self, target, &mut attempt)?;
        let mut success = false;
        // Whether the ability has been shown.
        let mut shown = said == Said::Secondary;
        for &(stat, change) in &attempt.changes {
            let before = self.state.pokemon(target).boosts().get(stat);
            let after = before + change;
            self.set_boost(target, stat, after);
            let (kind, by) = if change < 0 || after == -6 {
                (LineKind::Unboost, -change)
            } else {
                (LineKind::Boost, change)
            };
            let line = |battle: &Self| {
                vec![
                    battle.pokemon_arg(target),
                    Arg::Stat(stat),
                    Arg::Number(i32::from(by)),
                ]
            };
            if change != 0 {
                success = true;
                if sets_boost(effect) {
                    // Showdown names the stage the stat ends at, whatever the change,
                    // checking for Belly Drum and Anger Point by their ids in `boost`, not
                    // through an event.
                    let args = vec![
                        self.pokemon_arg(target),
                        Arg::Stat(stat),
                        Arg::Number(i32::from(after)),
                        Arg::from_effect(effect),
                    ];
                    self.add(LineKind::SetBoost, args);
                } else {
                    match effect {
                        Effect::Move(_) => self.add(kind, line(self)),
                        Effect::Item(_) => {
                            let mut args = line(self);
                            args.push(Arg::from_effect(effect));
                            self.add(kind, args);
                        }
                        Effect::Ability(_) | Effect::Condition(_) => {
                            if matches!(effect, Effect::Ability(_)) && !shown {
                                let args = vec![
                                    self.pokemon_arg(target),
                                    Arg::Effect(effect),
                                    Arg::Text("boost".into()),
                                ];
                                self.add(LineKind::Ability, args);
                                shown = true;
                            }
                            self.add(kind, line(self));
                        }
                    }
                }
                after_each_boost(self, target, &attempt, (stat, change))?;
            } else if matches!(effect, Effect::Ability(_)) == (said != Said::Plain) {
                // Nothing changed. An ability's side effect, or its holder's own change,
                // still says so, and so does any other change that's neither.
                self.add(kind, line(self));
            }
        }
        crate::after_boost::run(self, &attempt)?;
        if success {
            // Showdown notes what was asked, once capped, not what moved.
            let raised = attempt.changes.iter().any(|&(_, change)| change > 0);
            let lowered = attempt.changes.iter().any(|&(_, change)| change < 0);
            self.update_turn_history(target, |history| {
                history.stats_raised |= raised;
                history.stats_lowered |= lowered;
            });
        }
        Ok(success)
    }

    /// Sets a stat stage, with no line.
    pub(crate) fn set_boost(&mut self, pokemon: PokemonId, stat: BoostStat, to: i8) {
        self.write_boost(pokemon, stat, to);
    }
}

/// Lets the target's effects change a change to its stats, and its allies', Flower
/// Veil's among them: Showdown's `TryBoost`, with `onTryBoost` and `onAllyTryBoost`
/// handlers, run by the event runner (`event_runner.rs`). A tie is settled by the roll
/// named after the target and what caused the change, counted each time in the turn:
/// `t3:p2a:charm:try-boost:effect-order`.
fn try_boost(
    battle: &mut Battle<'_>,
    target: PokemonId,
    attempt: &mut Attempt,
) -> Result<(), StepError> {
    // Showdown's `boost` would do nothing (`!target.isActive`), but no Champions battle
    // gets here: stats change only for Pokémon on the field (a move's user or targets,
    // an ability's holder or the foes beside it, one coming in), and a Pokémon forced out
    // in the middle of a move leaves only once the move is over.
    let Some(position) = battle.state.position(target) else {
        return Err(StepError::Unported(Cow::Borrowed(
            "stats changing on a Pokémon not on the field",
        )));
    };
    // Each handler is called with the Pokémon whose effects it was found among, which a
    // slot's condition doesn't carry as its holder.
    let pick = |owner: PokemonId, which: fn(&Hooks) -> Option<TryBoost>| {
        move |hooks: &Hooks| which(hooks).map(|hook| (hook.priority, (hook, owner)))
    };
    let holders = battle.event_holders(target, attempt.source);
    let mut found = Vec::new();
    if holders.own {
        found = event_runner::on_pokemon(
            battle,
            target,
            Handler::TryBoost,
            pick(target, |hooks| hooks.try_boost),
        );
    }
    // Showdown's allies include the target itself.
    for &holder in &holders.allies {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AllyTryBoost,
            pick(holder, |hooks| hooks.ally_try_boost),
        ));
    }
    // Showdown asks the target's side and the field too, but no side or field condition
    // in Champions has an `onTryBoost` (Mist isn't in Champions), and none has an
    // `onFoeTryBoost`, `onAnyTryBoost` or `onSourceTryBoost`, so no battle reaches the
    // error below.
    let elsewhere = |hooks: &Hooks| hooks.try_boost.map(|hook| (hook.priority, ()));
    let side = event_runner::on_side(&battle.state, target.side, Handler::TryBoost, elsewhere);
    if !side.is_empty()
        || !event_runner::on_field(&battle.state, Handler::TryBoost, elsewhere).is_empty()
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "a side's or the field's `onTryBoost`",
        )));
    }
    let moment = Moment::Effect(EffectMoment {
        user: position,
        effect: attempt.effect.name(),
        target: None,
        hit: None,
        stage: Some(Stage::TryBoost),
    });
    let name = battle.count_at(moment, Question::EffectOrder);
    battle.run_event(name, found, |battle, handler| {
        let (hook, owner) = handler.hook;
        (hook.run)(battle, owner, attempt)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// Lets the target's effects turn or double a change to its stats before it's capped,
/// as Contrary and Simple do: Showdown's `ChangeBoost`, with its `onChangeBoost`
/// handlers, run by the event runner (`event_runner.rs`). Only abilities have one in
/// Champions (Ripen's is for berries that change stats, none of them ported), so a
/// Pokémon's own can't tie, and no roll is named.
fn change_boost(
    battle: &mut Battle<'_>,
    target: PokemonId,
    attempt: &mut Attempt,
) -> Result<(), StepError> {
    let found = event_runner::on_pokemon(battle, target, Handler::ChangeBoost, |hooks| {
        hooks.change_boost.map(|hook| (0, hook))
    });
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, target, attempt)?;
        Ok(ControlFlow::Continue(()))
    })
}

/// Tells the target's effects that one of its stats has just moved, as Defiant reacts to
/// a drop: Showdown's `AfterEachBoost`, with its `onAfterEachBoost` handlers, run by the
/// event runner (`event_runner.rs`) after the stat's line and before the next stat
/// changes. Only abilities have one, so no roll is named.
fn after_each_boost(
    battle: &mut Battle<'_>,
    target: PokemonId,
    attempt: &Attempt,
    moved: (BoostStat, i8),
) -> Result<(), StepError> {
    let found = event_runner::on_pokemon(battle, target, Handler::AfterEachBoost, |hooks| {
        hooks.after_each_boost.map(|hook| (0, hook))
    });
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, target, attempt, moved)?;
        Ok(ControlFlow::Continue(()))
    })
}

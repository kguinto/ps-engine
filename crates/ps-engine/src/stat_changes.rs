//! Raising and lowering stats: Showdown's `boost`, with the effects that can stop or
//! turn back a change first.
//!
//! Each change is first capped to what the stat can still move by, so a stat at -6 asks
//! to drop by 0. Then the target's own effects may change the list, as Showdown's
//! `TryBoost` event: Clear Body takes out drops, and Mirror Armor takes them out and
//! makes them on whoever caused them (`effects/abilities/`). The target's allies' effects
//! may too, as Flower Veil does. The event runner runs them (`event_runner.rs`), in
//! Showdown's order, and settles a tie with a roll named after the target and what
//! caused the change: the order can change what's said, as when Clear Body and a Flower
//! Veil beside it both keep a drop out and only the first says so. Showdown's
//! `ChangeBoost`, which comes before the cap, and `AfterEachBoost`, which comes after,
//! have handlers only in effects that aren't ported (`effects.rs`). Last, the target's
//! effects are told of the change as made (`AfterBoost`), as Rattled is of Intimidate's.
//!
//! What's left changes the stats, each with its line. A stat that couldn't move still
//! gets a line, unless the change came with something else, such as a move's side effect
//! or Intimidate: Showdown's `isSecondary`. Whether anything changed is given back, which
//! Parting Shot needs. Belly Drum's change says `-setboost` instead, with the stage the
//! stat ends at (`moves/bellydrum.rs`).

use std::borrow::Cow;
use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{Hooks, TryBoost};
use crate::event_runner;
use crate::{
    Arg, BoostStat, Effect, EffectMoment, Handler, LineKind, Moment, PokemonId, Question, Stage,
    StepError,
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
}

impl Attempt {
    /// Whether the change comes from a move with side effects, as Showdown's check for
    /// `secondaries` on the effect: Clear Body says nothing of the drops it stops then.
    pub(crate) fn by_move_with_side_effects(&self, battle: &Battle<'_>) -> bool {
        let Effect::Move(id) = self.effect else {
            return false;
        };
        let data = battle.patch.moves[id.as_str()];
        data.secondary.is_some() || data.secondaries.is_some()
    }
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
        if self.state.pokemon(target).hp() == 0 || self.state.position(target).is_none() {
            return Ok(false);
        }
        let foe = target.side.foe();
        let foe_left = self
            .state
            .side(foe)
            .lineup()
            .iter()
            .any(|&index| self.state.pokemon(PokemonId { side: foe, index }).hp() > 0);
        if !foe_left {
            return Ok(false);
        }
        let boosts = *self.state.pokemon(target).boosts();
        let capped = changes
            .iter()
            .map(|&(stat, change)| {
                let before = boosts.get(stat);
                (stat, (before + change).clamp(-6, 6) - before)
            })
            .collect();
        let mut attempt = Attempt {
            target,
            changes: capped,
            source,
            effect,
        };
        try_boost(self, target, &mut attempt)?;
        let mut success = false;
        // Whether the ability has been shown.
        let mut shown = secondary;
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
                match effect {
                    // Showdown names the stage the stat ends at, whatever the change,
                    // checking for Belly Drum by its id in `boost`, not through an event.
                    Effect::Move(_) if crate::moves::bellydrum::sets_boost(effect) => {
                        let args = vec![
                            self.pokemon_arg(target),
                            Arg::Stat(stat),
                            Arg::Number(i32::from(after)),
                            Arg::from_effect(effect),
                        ];
                        self.add(LineKind::SetBoost, args);
                    }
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
            } else if matches!(effect, Effect::Ability(_)) == secondary {
                // Nothing changed. An ability's side effect still says so, and so does
                // any other change that isn't a side effect.
                self.add(kind, line(self));
            }
        }
        after_boost(self, target, &attempt)?;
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
    let mut found = event_runner::on_pokemon(
        battle,
        target,
        Handler::TryBoost,
        pick(target, |hooks| hooks.try_boost),
    );
    // Showdown's allies include the target itself.
    for holder in battle.allies_and_self(target) {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AllyTryBoost,
            pick(holder, |hooks| hooks.ally_try_boost),
        ));
    }
    // Showdown asks the target's side and the field too, but no side or field condition
    // in Champions has an `onTryBoost` (Mist isn't in Champions), and none has an
    // `onFoeTryBoost`, `onAnyTryBoost` or `onSourceTryBoost`.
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

/// Tells the target's effects of the change as made, whatever it changed: Showdown's
/// `AfterBoost`, with its `onAfterBoost` handlers, run by the event runner
/// (`event_runner.rs`), as Rattled raises its holder's Speed after Intimidate. Only
/// abilities and items have one, so a Pokémon's own can't tie, and no roll is named.
/// Showdown asks foes' `onFoeAfterBoost` too, as Opportunist and Mirror Herb have, but
/// neither is ported.
fn after_boost(
    battle: &mut Battle<'_>,
    target: PokemonId,
    attempt: &Attempt,
) -> Result<(), StepError> {
    let found = event_runner::on_pokemon(battle, target, Handler::AfterBoost, |hooks| {
        hooks.after_boost.map(|hook| (0, hook))
    });
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, target, attempt)?;
        Ok(ControlFlow::Continue(()))
    })
}

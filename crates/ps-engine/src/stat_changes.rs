//! Raising and lowering stats: Showdown's `boost`, with the effects that can stop or
//! turn back a change first.
//!
//! Each change is first capped to what the stat can still move by, so a stat at -6 asks
//! to drop by 0. Then the target's own effects may change the list, as Showdown's
//! `TryBoost` event: Clear Body takes out drops, and Mirror Armor takes them out and
//! makes them on whoever caused them (`effects/abilities/`). The target's allies' effects
//! may too, as Flower Veil does. The effects with a handler for it go by Showdown's
//! priority for it, then their holders' recorded speed, then ability before item. A tie
//! of priority and speed between different holders stops the battle: Showdown settles it
//! at random, and the harness doesn't name it. Showdown's
//! `ChangeBoost`, which comes before the cap, and `AfterEachBoost` and `AfterBoost`,
//! which come after, have handlers only in effects that aren't ported (`effects.rs`).
//!
//! What's left changes the stats, each with its line. A stat that couldn't move still
//! gets a line, unless the change came with something else, such as a move's side effect
//! or Intimidate: Showdown's `isSecondary`. Whether anything changed is given back, which
//! Parting Shot needs.
//! Belly Drum's change says `-setboost` instead, with the stage the stat ends at
//! (`moves/bellydrum.rs`).

use std::borrow::Cow;

use crate::Handler;
use crate::battle::Battle;
use crate::effects;
use crate::trace::Holding;
use crate::{Arg, BoostStat, Change, Effect, LineKind, PokemonId, StepError, Tag};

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
        for (stat, change) in attempt.changes {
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
                    Arg::Pokemon(battle.pokemon_ref(target)),
                    Arg::Stat(stat),
                    Arg::Number(i32::from(by)),
                ]
            };
            if change != 0 {
                success = true;
                match effect {
                    // Showdown names the stage the stat ends at, whatever the change.
                    Effect::Move(_) if crate::moves::bellydrum::sets_boost(effect) => {
                        let args = vec![
                            Arg::Pokemon(self.pokemon_ref(target)),
                            Arg::Stat(stat),
                            Arg::Number(i32::from(after)),
                            Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))),
                        ];
                        self.add(LineKind::SetBoost, args);
                    }
                    Effect::Move(_) => self.add(kind, line(self)),
                    Effect::Item(_) => {
                        let mut args = line(self);
                        args.push(Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(effect)))));
                        self.add(kind, args);
                    }
                    Effect::Ability(_) | Effect::Condition(_) => {
                        if matches!(effect, Effect::Ability(_)) && !shown {
                            let args = vec![
                                Arg::Pokemon(self.pokemon_ref(target)),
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
        Ok(success)
    }

    /// Sets a stat stage, with no line.
    pub(crate) fn set_boost(&mut self, pokemon: PokemonId, stat: BoostStat, to: i8) {
        let boosts = self.state.pokemon_mut(pokemon).boosts_mut();
        let from = boosts.get(stat);
        boosts.set(stat, to);
        if from != to {
            self.trace_change(|battle| Change::Boost {
                pokemon: battle.pokemon_ref(pokemon),
                stat,
                from,
                to,
            });
        }
    }
}

/// Lets the target's effects change a change to its stats, and its allies', Flower
/// Veil's among them: Showdown's `TryBoost`, with `onTryBoost` and `onAllyTryBoost`
/// handlers. They go by priority, then their holders' recorded speed, then ability
/// before item.
fn try_boost(
    battle: &mut Battle<'_>,
    target: PokemonId,
    attempt: &mut Attempt,
) -> Result<(), StepError> {
    let mut hooks = Vec::new();
    // Showdown's allies include the target itself.
    let allies = battle
        .state
        .active()
        .into_iter()
        .map(|(_, id)| id)
        .filter(|id| id.side == target.side && !battle.fainted(*id));
    for holder in allies {
        let speed = battle.state.pokemon(holder).recorded_speed();
        for (effect, hooks_of) in effects::of(battle, holder) {
            let own = hooks_of.try_boost.filter(|_| holder == target);
            for (hook, handler) in [
                (own, Handler::TryBoost),
                (hooks_of.ally_try_boost, Handler::AllyTryBoost),
            ] {
                if let Some(hook) = hook {
                    hooks.push((hook.priority, speed, holder, effect, hook, handler));
                }
            }
        }
    }
    // Stable, so an ability stays before its holder's item.
    hooks.sort_by_key(|&(priority, speed, ..)| (-priority, -speed));
    // Showdown orders a tie of priority and speed between different holders at random,
    // and the harness doesn't name that tie. The order can change what's said, as when
    // Clear Body and a Flower Veil beside it both keep a drop out and only the first
    // says so, so the engine doesn't choose one.
    let tied = hooks
        .windows(2)
        .any(|pair| (pair[0].0, pair[0].1) == (pair[1].0, pair[1].1) && pair[0].2 != pair[1].2);
    if tied {
        return Err(StepError::Unported(Cow::Borrowed(
            "a tie between effects that stop stat changes",
        )));
    }
    for (_, _, holder, effect, hook, handler) in hooks {
        battle.trace_handler(effect, Holding::Pokemon(holder), handler);
        (hook.run)(battle, holder, attempt)?;
    }
    Ok(())
}

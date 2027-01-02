//! Moves that force their target out, such as Roar and Dragon Tail: Showdown's
//! `forceSwitch` and `dragIn`.
//!
//! A move that hits marks its target to be forced out, if the target and the user both
//! still have HP and the target's side has a Pokémon to bring in. A status move such as
//! Roar fails, with `-fail`, if there's no one to bring in. Before marking it, Showdown's
//! `DragOut` event (`forceSwitch`'s `runEvent('DragOut', target, source, move)`) asks the
//! target's effects, through the event runner (`event_runner.rs`): each answers
//! [`Hooks::drag_out`] from its own file, with Showdown's priority. Suction Cups and
//! Guard Dog, at priority 1, then Ingrain's condition (`moves/ingrain.rs`), at 0, say so
//! and stop it, without the move failing; the first to stop it ends the event. Commander's
//! conditions (`conditions/commanding.rs`), at 2, stop it saying nothing, and make a
//! status move such as Roar fail, `-fail`, as their handler gives `false` where the
//! others give `null`. Showdown asks again just before dragging the target out
//! (`dragIn`), once it has picked who comes in: the target may have taken an ability that stops it since, as
//! Wandering Spirit's swap after the hit can give it Guard Dog.
//!
//! No two ported handlers can tie: a Pokémon has one ability, no item in Champions
//! answers the event, and Ingrain is the only condition that does, at a priority of its
//! own. So the event runs with no roll name ([`Battle::run_untied_event`]), and the
//! harness names none either (`names.ts`). No side's or field's condition answers it in
//! Champions, and Showdown's `onFoeDragOut`, `onAllyDragOut`, `onSourceDragOut` and
//! `onAnyDragOut` aren't given by any effect, so only the target's own handlers are
//! collected.
//!
//! Once the move's action is over, before anyone faints, each Pokémon marked that still
//! has HP is dragged out, each side's field from the left. Who comes in is picked at
//! random from the side's Pokémon off the field that haven't fainted, in the order of
//! its lineup: the roll `t1:p1a:roar:p2a:dragged-in`, named after the move's use. The
//! one coming in is written as `drag`, and its effects on coming in run straight away
//! (`switch_in.rs`). The Pokémon dragged out loses what lasts only on the field, as one
//! switching out does, and its move this turn, if it hasn't moved, is canceled.
//!
//! A Pokémon revived with Revival Blessing where it fainted, waiting in its slot to switch
//! back in (`Battle::inactive_in_slot`), can be marked too, as Showdown's `forceSwitch`
//! asks only that it has HP: it's in its side's `active` list, though not active. It's
//! dragged out like any other, but as it isn't active, its ability and item do nothing
//! except its ability's `End`, which Showdown never suppresses. It goes to the bench with
//! the HP its revival gave it. Showdown's `switchIn` cancels its actions as it leaves,
//! its queued switch back in (`instaswitch`) among them, so it doesn't come back.
//!
//! A Red Card marks the attacker of its holder the same way, with its own roll name
//! (`effects/items/redcard.rs`). Future Sight can hit a Red Card's holder at the end of
//! the turn, so the Pokémon marked then are dragged out once the end of the turn is over,
//! after `upkeep` and before anyone faints, as Showdown drags out after its `residual`
//! action too: before the switch back in of a Pokémon revived where it fainted
//! (`switch_back.rs`), and even when a later effect of the end of the turn has won the
//! battle, as Showdown's phazing comes before its check for a battle that's over. For
//! the same reason, a battle won by one Pokémon's coming in doesn't stop the next being
//! dragged out.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::send_out::{self, SwitchAction};
use crate::trace::Change;
use crate::{
    EffectMoment, Handler, Moment, Pick, PokemonId, Question, RollId, RollValue, StepError,
    switch_in,
};

/// What an effect does when a move is about to force its holder out, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct DragOut {
    /// Showdown's `onDragOutPriority`.
    pub priority: i8,
    /// Whether stopping it makes a status move fail, as Commander's conditions do:
    /// Showdown's `false`, where the others' `null` stops it without that.
    pub refuses: bool,
    /// Called with the holder. It says whether the holder may be forced out, having said
    /// why not.
    pub run: fn(&mut Battle<'_>, PokemonId) -> bool,
}

/// The name of the roll for who comes in for a Pokémon forced out by a move, at the
/// moment of the move's hit on it, in the move's `occurrence`th use this turn.
pub(crate) fn roll_name(battle: &Battle<'_>, moment: EffectMoment, occurrence: u8) -> RollId {
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(moment),
        occurrence,
        question: Question::DraggedIn,
    }
}

impl Battle<'_> {
    /// Whether a Pokémon has been marked to be forced out after this action: Showdown's
    /// `forceSwitchFlag`.
    pub(crate) fn forced_out(&self, pokemon: PokemonId) -> bool {
        self.forced_out.iter().any(|(id, _)| *id == pokemon)
    }

    /// Marks a move's target to be forced out once the move's action is over, as
    /// Showdown's `forceSwitch`, if it and the move's user still have HP and its side has
    /// someone to bring in. `name` names the roll for who comes in. Says whether an
    /// effect refused outright, which makes a status move fail.
    ///
    /// # Errors
    ///
    /// As [`may_drag_out`].
    pub(crate) fn force_out(
        &mut self,
        user: PokemonId,
        target: PokemonId,
        name: RollId,
    ) -> Result<bool, StepError> {
        let able = self.state.pokemon(target).hp() > 0
            && self.state.pokemon(user).hp() > 0
            && self.can_bring_in(target.side);
        if !able {
            return Ok(false);
        }
        match may_drag_out(self, target)? {
            Answer::May => {
                if !self.forced_out.iter().any(|(id, _)| *id == target) {
                    self.forced_out.push((target, name));
                }
                Ok(false)
            }
            Answer::Stopped => Ok(false),
            Answer::Refused => Ok(true),
        }
    }
}

/// Whether the target's effects let it be forced out: Showdown's `DragOut` event, run by
/// the event runner.
///
/// # Errors
///
/// If a handler returns one, or two handlers tie, which no ported ones can.
fn may_drag_out(battle: &mut Battle<'_>, target: PokemonId) -> Result<Answer, StepError> {
    let hook = |hooks: &Hooks| hooks.drag_out.map(|hook| (hook.priority, hook));
    let found = event_runner::on_pokemon(battle, target, Handler::DragOut, hook);
    let mut answer = Answer::May;
    battle.run_untied_event(found, |battle, handler| {
        if (handler.hook.run)(battle, target) {
            return Ok(ControlFlow::Continue(()));
        }
        answer = if handler.hook.refuses {
            Answer::Refused
        } else {
            Answer::Stopped
        };
        Ok(ControlFlow::Break(()))
    })?;
    Ok(answer)
}

/// What the target's effects answer as a move is about to force it out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// It may be forced out.
    May,
    /// An effect stopped it: Showdown's `null`.
    Stopped,
    /// An effect refused outright: Showdown's `false`, which makes a status move fail.
    Refused,
}

/// Drags out each Pokémon a move forced out, and brings in another at random, as
/// Showdown does after each action, the end of the turn among them.
pub(crate) fn run(battle: &mut Battle<'_>) -> Result<(), StepError> {
    if battle.forced_out.is_empty() {
        return Ok(());
    }
    let mut forced = std::mem::take(&mut battle.forced_out);
    forced.sort_by_key(|(id, _)| battle.state.position(*id));
    let moment = battle.moment;
    for (out, name) in forced {
        if battle.state.pokemon(out).hp() == 0 || battle.state.position(out).is_none() {
            continue;
        }
        let bench = bench(battle, out);
        if bench.is_empty() {
            continue;
        }
        let list: Vec<RollValue> = bench
            .iter()
            .map(|id| RollValue::Pick(Pick::TeamMember(id.index)))
            .collect();
        let RollValue::Pick(Pick::TeamMember(index)) = battle.dice.sample(name, &list)? else {
            unreachable!("only team members are listed");
        };
        let target = PokemonId {
            side: out.side,
            index,
        };
        if may_drag_out(battle, out)? != Answer::May {
            continue;
        }
        battle.pending.retain(|id| *id != out);
        let shown = battle.pokemon_ref(out);
        send_out::drag(battle, SwitchAction { user: out, target })?;
        // Off the field now, its switch back in canceled.
        battle.inactive_in_slot.retain(|id| *id != out);
        if battle.inactive_in_slot.is_empty() {
            battle.inactive_sorted_ahead = false;
        }
        battle.trace_change(|battle| Change::Dragged {
            out: shown,
            came_in: battle.pokemon_ref(target),
        });
        switch_in::run_effects(battle, &[target])?;
    }
    battle.moment = moment;
    Ok(())
}

/// The Pokémon that could be dragged in for one on the field: those of its side off the
/// field that haven't fainted, in the order of the lineup, as Showdown's
/// `possibleSwitches`.
fn bench(battle: &Battle<'_>, out: PokemonId) -> Vec<PokemonId> {
    battle
        .state
        .side(out.side)
        .lineup()
        .iter()
        .skip(battle.state.active_per_side())
        .map(|&index| PokemonId {
            side: out.side,
            index,
        })
        .filter(|&id| !battle.fainted(id))
        .collect()
}

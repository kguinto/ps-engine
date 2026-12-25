//! Moves that force their target out, such as Roar and Dragon Tail: Showdown's
//! `forceSwitch` and `dragIn`.
//!
//! A move that hits marks its target to be forced out, if the target and the user both
//! still have HP and the target's side has a Pokémon to bring in. A status move such as
//! Roar fails, with `-fail`, if there's no one to bring in. Before marking it, Showdown's
//! `DragOut` event asks the target's effects: Suction Cups and Guard Dog, at priority 1,
//! then Ingrain (`moves/ingrain.rs`), at 0, say so and stop it, without the move
//! failing. Commander would too, but isn't ported, so nothing that has it can be on the
//! field. Showdown asks again just before dragging the target out, but nothing can have
//! changed by then.
//!
//! Once the move's action is over, before anyone faints, each Pokémon marked that still
//! has HP is dragged out, each side's field from the left. Who comes in is picked at
//! random from the side's Pokémon off the field that haven't fainted, in the order of
//! its lineup: the roll `t1:p1a:roar:p2a:dragged-in`, named after the move's use. The
//! one coming in is written as `drag`, and its effects on coming in run straight away
//! (`switch_in.rs`). The Pokémon dragged out loses what lasts only on the field, as one
//! switching out does, and its move this turn, if it hasn't moved, is canceled.

use crate::battle::Battle;
use crate::effects;
use crate::send_out::{self, SwitchAction};
use crate::trace::{Bearer, Change};
use crate::{
    EffectMoment, Handler, Moment, Pick, PokemonId, Question, RollId, RollValue, StepError,
    switch_in,
};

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
    /// someone to bring in. `name` names the roll for who comes in.
    pub(crate) fn force_out(&mut self, user: PokemonId, target: PokemonId, name: RollId) {
        let able = self.state.pokemon(target).hp() > 0
            && self.state.pokemon(user).hp() > 0
            && self.can_bring_in(target.side);
        if able
            && may_drag_out(self, target)
            && !self.forced_out.iter().any(|(id, _)| *id == target)
        {
            self.forced_out.push((target, name));
        }
    }
}

/// Whether the target's effects let it be forced out: Showdown's `DragOut` event. Its
/// ability's and item's handlers come first, at a higher priority than Ingrain's
/// condition. Commanding's would be higher than both, which isn't ported yet.
fn may_drag_out(battle: &mut Battle<'_>, target: PokemonId) -> bool {
    let handlers = effects::of(battle, target)
        .into_iter()
        .filter_map(|(effect, hooks)| hooks.drag_out.map(|drag_out| (effect, drag_out)))
        .chain(battle.drag_out_volatiles(target));
    for (effect, drag_out) in handlers.collect::<Vec<_>>() {
        battle.trace_handler(effect, Bearer::Pokemon(target), Handler::DragOut);
        if !drag_out(battle, target) {
            return false;
        }
    }
    true
}

/// Drags out each Pokémon a move forced out, and brings in another at random, as
/// Showdown does after each action.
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
        battle.pending.retain(|id| *id != out);
        let shown = battle.pokemon_ref(out);
        send_out::drag(battle, SwitchAction { user: out, target })?;
        battle.trace_change(|battle| Change::Dragged {
            out: shown,
            came_in: battle.pokemon_ref(target),
        });
        switch_in::run_effects(battle, &[target])?;
        if battle.state.ended() {
            break;
        }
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

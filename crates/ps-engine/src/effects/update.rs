//! Showdown's `Update`: the check for effects waiting to act, such as a berry its holder
//! can now eat, made on everyone on the field after each action and at set points in a
//! turn. Unlike most moments it isn't run by the event runner, since Showdown runs it
//! with `eachEvent`, as `run_on_field` explains.

use std::borrow::Cow;

use super::{Hook, Hooks, of, still_has, sub_order};
use crate::battle::Battle;
use crate::conditions::ConditionKind;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, Handler, Question, RollId, StepError};

/// Runs the effects waiting to act: Showdown's `Update`, which it runs on everyone on the
/// field after each action. They go by priority, then recorded speed, an ability before
/// an item, with ties settled by the roll `name`.
pub(crate) fn update(battle: &mut Battle<'_>, name: RollId) -> Result<(), StepError> {
    run_on_field(battle, name, Handler::Update, |hooks| hooks.update)
}

impl Battle<'_> {
    /// Showdown's check for effects waiting to act (`Update`), made after each action
    /// and at set points in a turn: a moment, counted whether or not anything acts, then
    /// the effects that act at it.
    pub(crate) fn check_waiting(&mut self) -> Result<(), StepError> {
        let name = self.count_moment(Question::EffectOrder);
        update(self, name)
    }
}

/// Runs one hook of everyone on the field, by priority, then recorded speed, then
/// sub-order, with ties settled by the roll `name`.
///
/// This is Showdown's `eachEvent`, not one `runEvent`: it sorts the Pokémon on the field
/// by recorded speed with `speedSort`, which the harness names as a sort of Pokémon, and
/// then runs the event on each in turn, sorting that Pokémon's own handlers. So it's
/// sorted here as Pokémon are, rather than by the event runner. Each Pokémon's own
/// handlers are its conditions', its ability's and its item's, and every ported hook has
/// priority 0, so sorting them all together comes to the same order. Two of its
/// conditions can tie (a condition's sub-order is 2, an ability's 7, an item's 8), as
/// Attract and Fling's do: an order of positions can't tell them apart, so that tie is
/// settled by effect, under the same name, as the harness names Showdown's shuffle of one
/// Pokémon's handlers.
///
/// Where Pokémon on the field also tie on Speed, Showdown shuffles them first under that
/// name, as an order of positions, so the name can't also settle one Pokémon's own
/// effects. That's unported until the harness gives the second shuffle a name of its own.
fn run_on_field(
    battle: &mut Battle<'_>,
    name: RollId,
    handler: Handler,
    which: fn(&Hooks) -> Option<Hook>,
) -> Result<(), StepError> {
    let mut waiting = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let speed = battle.state.pokemon(holder).recorded_speed();
        // Its conditions' first, as Showdown gives a condition sub-order 2, as Fling's
        // (`moves/fling.rs`) is.
        for state in battle.state.pokemon(holder).volatiles().iter() {
            let condition = state.condition();
            if let Some(hook) = which(condition.events()) {
                let precedence = Precedence::speed(speed)
                    .priority(hook.priority)
                    .sub_order(2);
                let held = Held::Condition(condition.id(), condition.effect());
                waiting.push((precedence, position, holder, held, hook));
            }
        }
        for (effect, hooks) in of(battle, holder) {
            if let Some(hook) = which(&hooks) {
                let precedence = Precedence::speed(speed)
                    .priority(hook.priority)
                    .sub_order(sub_order(effect));
                waiting.push((precedence, position, holder, Held::Effect(effect), hook));
            }
        }
    }
    waiting.sort_by_key(|w| (w.0, w.1));
    let ranked: Vec<Ranked> = waiting
        .iter()
        .map(|w| Ranked::new(w.0, w.1).of(w.3.effect()))
        .collect();
    // Showdown runs `Update` on everyone on the field, sorted by recorded speed, so it
    // meets a tie between them even where nothing that acts is tied, and nothing is
    // rolled.
    if handler == Handler::Update && !speed::has_tie(&ranked) {
        battle.trace_field_ties(name);
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let order: Vec<usize> = if holder_ties_itself(&ranked) {
        if pokemon_tie_on_speed(battle) {
            return Err(StepError::Unported(Cow::Borrowed(
                "a tie between one Pokémon's own effects in the check for waiting effects \
                 (`Update`) while Pokémon on the field tie on Speed",
            )));
        }
        battle.speed_sort_effects(ranked, &[], name)?
    } else {
        // A holder with two effects is in the order twice: each time, its next one acts.
        let mut done = vec![false; waiting.len()];
        battle
            .speed_sort(ranked, name)?
            .into_iter()
            .filter_map(|position| {
                let next = (0..waiting.len()).find(|&i| !done[i] && waiting[i].1 == position)?;
                done[next] = true;
                Some(next)
            })
            .collect()
    };
    for i in order {
        let (_, _, holder, held, hook) = waiting[i];
        let still_held = match held {
            Held::Effect(effect) => still_has(battle, holder, effect),
            Held::Condition(id, _) => {
                !battle.fainted(holder) && battle.state.pokemon(holder).volatiles().contains(id)
            }
        };
        if still_held {
            let effect = held.effect();
            battle.trace_handler(effect, Bearer::Pokemon(holder), handler);
            (hook.run)(battle, holder)?;
        }
    }
    Ok(())
}

/// Whether two of one holder's effects are tied, which only an order of effects settles.
/// Otherwise a tie is between holders, which the harness names as Showdown's sort of the
/// Pokémon on the field, in an order of positions.
fn holder_ties_itself(ranked: &[Ranked]) -> bool {
    ranked.iter().enumerate().any(|(i, item)| {
        ranked[i + 1..]
            .iter()
            .any(|other| other.precedence == item.precedence && other.position == item.position)
    })
}

/// Whether two Pokémon on the field have the same recorded speed, so that Showdown's sort
/// of them, as the check starts, ties.
///
/// `speed::has_tie` can't tell this: it asks about the handlers' sort, where one
/// Pokémon's own handlers can tie, while this asks about Showdown's sort of the Pokémon.
fn pokemon_tie_on_speed(battle: &Battle<'_>) -> bool {
    let speeds: Vec<i32> = battle
        .state
        .active()
        .into_iter()
        .filter(|&(_, id)| !battle.fainted(id))
        .map(|(_, id)| battle.state.pokemon(id).recorded_speed())
        .collect();
    speeds
        .iter()
        .enumerate()
        .any(|(i, speed)| speeds[i + 1..].contains(speed))
}

/// Whose a waiting hook is: a Pokémon's ability or item, or one of its conditions, by
/// its id, with the effect it's of.
#[derive(Clone, Copy)]
enum Held {
    Effect(Effect),
    Condition(&'static str, Effect),
}

impl Held {
    /// The effect it's of.
    const fn effect(self) -> Effect {
        match self {
            Self::Effect(effect) | Self::Condition(_, effect) => effect,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::conditions::Volatile;
    use crate::moves::attract::Attract;
    use crate::moves::fling::Fling;
    use crate::trace::{Holder, TraceEvent};
    use crate::{
        EffectName, ItemId, MoveId, PokemonId, Position, RollValue, Rolls, SideId, Slot,
        sample_battle,
    };

    fn volatile(id: &str) -> Effect {
        Effect::Move(MoveId::new(id).unwrap())
    }

    fn named(side: SideId, id: &str) -> (Position, EffectName) {
        (Position::new(side, Slot::A), volatile(id).name())
    }

    #[test]
    fn two_pokemon_s_own_ties_are_settled_by_one_value() {
        // Two Pokémon, each with Attract and Fling's condition, at different speeds, as
        // the harness merges their two shuffles into one value.
        let state = sample_battle::holding("leftovers");
        let name: RollId = "t1:p1a:fling:effect-order".parse().unwrap();
        let chosen = BTreeMap::from([(
            name,
            RollValue::EffectOrder(vec![
                named(SideId::P1, "fling"),
                named(SideId::P1, "attract"),
                named(SideId::P2, "fling"),
                named(SideId::P2, "attract"),
            ]),
        )]);
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(&state, rolls, false);
        let item = |side: SideId, speed: i32, id: &str| {
            let precedence = Precedence::speed(speed).priority(0).sub_order(2);
            Ranked::new(precedence, Position::new(side, Slot::A)).of(volatile(id))
        };
        let ranked = vec![
            item(SideId::P1, 100, "attract"),
            item(SideId::P1, 100, "fling"),
            item(SideId::P2, 50, "attract"),
            item(SideId::P2, 50, "fling"),
        ];
        assert!(holder_ties_itself(&ranked));
        let order = battle.speed_sort_effects(ranked, &[], name).unwrap();
        assert_eq!(order, vec![1, 0, 3, 2]);
        let [record] = battle.dice.records() else {
            panic!("one roll");
        };
        assert!(record.chosen);
    }

    #[test]
    fn update_runs_two_pokemon_s_own_tied_handlers_in_the_order_set_by_name() {
        // Both sides lead with Snorlax and Garchomp: give each its own recorded speed, so
        // that only one Pokémon's own handlers tie, and both Snorlax Attract and Fling's
        // condition.
        let mut state = sample_battle::holding("ironball");
        let item = ItemId::new("ironball").unwrap();
        let active = state.active();
        let at = |side, slot| {
            active
                .iter()
                .find(|(position, _)| *position == Position::new(side, slot))
                .unwrap()
                .1
        };
        let (holder, foe) = (at(SideId::P1, Slot::A), at(SideId::P2, Slot::A));
        let speeds = [
            (holder, 100),
            (foe, 50),
            (at(SideId::P1, Slot::B), 200),
            (at(SideId::P2, Slot::B), 150),
        ];
        for (id, speed) in speeds {
            state.pokemon_for_test(id).set_recorded_speed(speed);
        }
        state.pokemon_for_test(foe).set_item(Some(item));
        let started = |rolls| {
            let mut battle = Battle::new(&state, rolls, true);
            for (pokemon, source) in [(holder, foe), (foe, holder)] {
                battle.start_volatile(pokemon, Volatile::Attract(Attract { source }), None);
                battle.start_volatile(pokemon, Volatile::Fling(Fling { item }), None);
            }
            battle
        };
        let name = started(Rolls::likeliest()).count_moment(Question::EffectOrder);
        let chosen = BTreeMap::from([(
            name,
            RollValue::EffectOrder(vec![
                named(SideId::P1, "fling"),
                named(SideId::P1, "attract"),
                named(SideId::P2, "fling"),
                named(SideId::P2, "attract"),
            ]),
        )]);
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = started(rolls);
        assert_eq!(battle.count_moment(Question::EffectOrder), name);
        update(&mut battle, name).unwrap();
        let [record] = battle.dice.records() else {
            panic!("one roll");
        };
        assert!(record.chosen);
        let ran: Vec<(PokemonId, Effect)> = std::mem::take(&mut battle.recorder)
            .finish()
            .into_iter()
            .filter_map(|event| match event {
                TraceEvent::Handler {
                    effect,
                    holder: Holder::Pokemon(pokemon),
                    handler: Handler::Update,
                    ..
                } => Some((pokemon.id, effect)),
                _ => None,
            })
            .collect();
        assert_eq!(
            ran,
            vec![
                (holder, volatile("fling")),
                (holder, volatile("attract")),
                (foe, volatile("fling")),
                (foe, volatile("attract")),
            ]
        );
    }

    #[test]
    fn holders_tied_with_each_other_are_not_a_holder_tied_with_itself() {
        let item = |side: SideId, id: &str| {
            let precedence = Precedence::speed(50).priority(0).sub_order(2);
            Ranked::new(precedence, Position::new(side, Slot::A)).of(volatile(id))
        };
        assert!(!holder_ties_itself(&[
            item(SideId::P1, "attract"),
            item(SideId::P2, "attract"),
        ]));
    }

    #[test]
    fn own_tie_while_pokemon_tie_on_speed_is_unported() {
        // Both sides lead with the same Snorlax, so they tie on Speed.
        let state = sample_battle::holding("ironball");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let snorlax = |side| {
            let (_, id) = battle
                .state
                .active()
                .into_iter()
                .find(|(position, _)| *position == Position::new(side, Slot::A))
                .unwrap();
            id
        };
        let (holder, foe) = (snorlax(SideId::P1), snorlax(SideId::P2));
        battle.start_volatile(holder, Volatile::Attract(Attract { source: foe }), None);
        let item = ItemId::new("ironball").unwrap();
        battle.start_volatile(holder, Volatile::Fling(Fling { item }), None);
        let name = battle.count_moment(Question::EffectOrder);
        let result = update(&mut battle, name);
        assert!(
            matches!(&result, Err(StepError::Unported(why)) if why.contains("`Update`")),
            "{result:?}"
        );
    }
}

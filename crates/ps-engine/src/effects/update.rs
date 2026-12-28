//! Showdown's `Update`: the check for effects waiting to act, such as a berry its holder
//! can now eat, made on everyone on the field after each action and at set points in a
//! turn. Unlike most moments it isn't run by the event runner, since Showdown runs it
//! with `eachEvent`, as `run_on_field` explains.

use super::{Hook, Hooks, of, still_has, sub_order};
use crate::battle::Battle;
use crate::conditions::ConditionKind;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, Handler, Question, RollId, StepError};

/// Runs the effects waiting to act: Showdown's `Update`, which it runs on everyone on the
/// field after each action. They go by Pokémon, by recorded speed, then by priority, a
/// condition before an ability before an item, with ties settled by the roll `name` and
/// the one named after it, as `run_on_field` explains.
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

/// Runs one hook of everyone on the field: the Pokémon by recorded speed, with ties
/// settled by the roll `name`, then each one's own hooks by priority and sub-order, with
/// ties settled by the roll named as `name` is but asking [`Question::OwnEffectOrder`].
///
/// This is Showdown's `eachEvent`, not one `runEvent`: it sorts the Pokémon on the field
/// by recorded speed with `speedSort`, which the harness names as an order of positions,
/// and then runs the event on each in turn, sorting that Pokémon's own handlers with
/// another `speedSort`. So it's sorted here as Pokémon are, rather than by the event
/// runner, and all of one Pokémon's hooks run before the next Pokémon's, even where the
/// two tie on Speed. A Pokémon's own handlers are its conditions', its ability's and its
/// item's, and two of its conditions can tie (a condition's sub-order is 2, an ability's
/// 7, an item's 8), as Attract and Fling's do: an order of positions can't tell them
/// apart, so that tie is an order of effects, as the harness names Showdown's shuffle of
/// one Pokémon's handlers. Both shuffles can happen in one check, so each has its own
/// name.
fn run_on_field(
    battle: &mut Battle<'_>,
    name: RollId,
    handler: Handler,
    which: fn(&Hooks) -> Option<Hook>,
) -> Result<(), StepError> {
    let mut waiting = Vec::new();
    // One for each Pokémon with a hook, by recorded speed alone.
    let mut holders = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let speed = battle.state.pokemon(holder).recorded_speed();
        let before = waiting.len();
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
        if waiting.len() > before {
            holders.push(Ranked::new(Precedence::speed(speed), position));
        }
    }
    // Showdown runs `Update` on everyone on the field, sorted by recorded speed, so it
    // meets a tie between them even where no two that have something to run are tied,
    // and nothing is rolled.
    if handler == Handler::Update && !speed::has_tie(&holders) {
        battle.trace_field_ties(name);
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let holders = battle.speed_sort(holders, name)?;
    // Each Pokémon's own hooks, in its place among the Pokémon: an action's order is
    // compared first, so only one Pokémon's own hooks can tie.
    let ranked: Vec<Ranked> = waiting
        .iter()
        .map(|w| {
            let place = holders
                .iter()
                .position(|&position| position == w.1)
                .expect("every holder is in the order");
            let place = u8::try_from(place).expect("a few Pokémon are on the field");
            Ranked::new(w.0.order(place), w.1).of(w.3.effect())
        })
        .collect();
    let own = RollId {
        question: Question::OwnEffectOrder,
        ..name
    };
    for i in battle.speed_sort_effects(ranked, &[], own)? {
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
    use crate::state::BattleState;
    use crate::trace::{Holder, TraceEvent};
    use crate::{
        EffectName, ItemId, MoveId, PokemonId, Position, RollValue, Rolls, SideId, Slot,
        sample_battle,
    };

    fn volatile(id: &str) -> Effect {
        Effect::Move(MoveId::new(id).unwrap())
    }

    fn item(id: &str) -> Effect {
        Effect::Item(ItemId::new(id).unwrap())
    }

    fn named(side: SideId, effect: Effect) -> (Position, EffectName) {
        (Position::new(side, Slot::A), effect.name())
    }

    /// The sample battle, with both sides' Snorlax given the recorded speeds `speeds` and
    /// the Garchomps faster, at speeds of their own, so that only the Snorlax can tie.
    fn snorlax_at(item: &str, speeds: [i32; 2]) -> (BattleState, PokemonId, PokemonId) {
        let mut state = sample_battle::holding(item);
        let active = state.active();
        let at = |side, slot| {
            active
                .iter()
                .find(|(position, _)| *position == Position::new(side, slot))
                .unwrap()
                .1
        };
        let (p1, p2) = (at(SideId::P1, Slot::A), at(SideId::P2, Slot::A));
        let speeds = [
            (p1, speeds[0]),
            (p2, speeds[1]),
            (at(SideId::P1, Slot::B), 200),
            (at(SideId::P2, Slot::B), 150),
        ];
        for (id, speed) in speeds {
            state.pokemon_for_test(id).set_recorded_speed(speed);
        }
        (state, p1, p2)
    }

    /// The Update handlers that ran, in order.
    fn ran(battle: &mut Battle<'_>) -> Vec<(PokemonId, Effect)> {
        std::mem::take(&mut battle.recorder)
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
            .collect()
    }

    /// Runs one check on `state`, once `setup` has run, with the values `chosen`, and
    /// gives back the handlers that ran and how many rolls were taken, each as set.
    fn run(
        state: &BattleState,
        setup: impl Fn(&mut Battle<'_>),
        chosen: impl FnOnce(RollId, RollId) -> BTreeMap<RollId, RollValue>,
    ) -> (Vec<(PokemonId, Effect)>, usize) {
        let name =
            Battle::new(state, Rolls::likeliest(), false).count_moment(Question::EffectOrder);
        let own = RollId {
            question: Question::OwnEffectOrder,
            ..name
        };
        let chosen = chosen(name, own);
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(state, rolls, true);
        setup(&mut battle);
        assert_eq!(battle.count_moment(Question::EffectOrder), name);
        update(&mut battle, name).unwrap();
        assert!(battle.dice.records().iter().all(|record| record.chosen));
        let rolled = battle.dice.records().len();
        (ran(&mut battle), rolled)
    }

    #[test]
    fn update_runs_two_pokemon_s_own_tied_handlers_in_the_order_set_by_name() {
        // Two Snorlax at different recorded speeds, each with Attract and Fling's
        // condition, as the harness merges their two shuffles into one value.
        let (mut state, holder, foe) = snorlax_at("ironball", [100, 50]);
        let ironball = ItemId::new("ironball").unwrap();
        state.pokemon_for_test(foe).set_item(Some(ironball));
        let setup = |battle: &mut Battle<'_>| {
            for (pokemon, source) in [(holder, foe), (foe, holder)] {
                battle.start_volatile(pokemon, Volatile::Attract(Attract { source }), None);
                let fling = Fling { item: ironball };
                battle.start_volatile(pokemon, Volatile::Fling(fling), None);
            }
        };
        let (ran, rolled) = run(&state, setup, |_, own| {
            BTreeMap::from([(
                own,
                RollValue::EffectOrder(vec![
                    named(SideId::P1, volatile("fling")),
                    named(SideId::P1, volatile("attract")),
                    named(SideId::P2, volatile("fling")),
                    named(SideId::P2, volatile("attract")),
                ]),
            )])
        });
        assert_eq!(rolled, 1);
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
    fn own_ties_and_a_tie_on_speed_are_settled_under_their_own_names() {
        // Both Snorlax tie on Speed, and each has Attract and Fling's condition: Showdown
        // shuffles the two Pokémon, then each one's own handlers.
        let (mut state, holder, foe) = snorlax_at("ironball", [100, 100]);
        let ironball = ItemId::new("ironball").unwrap();
        state.pokemon_for_test(foe).set_item(Some(ironball));
        let setup = |battle: &mut Battle<'_>| {
            for (pokemon, source) in [(holder, foe), (foe, holder)] {
                battle.start_volatile(pokemon, Volatile::Attract(Attract { source }), None);
                let fling = Fling { item: ironball };
                battle.start_volatile(pokemon, Volatile::Fling(fling), None);
            }
        };
        let (ran, rolled) = run(&state, setup, |name, own| {
            BTreeMap::from([
                (
                    name,
                    RollValue::Order(vec![
                        Position::new(SideId::P2, Slot::A),
                        Position::new(SideId::P1, Slot::A),
                    ]),
                ),
                (
                    own,
                    RollValue::EffectOrder(vec![
                        named(SideId::P2, volatile("fling")),
                        named(SideId::P2, volatile("attract")),
                        named(SideId::P1, volatile("fling")),
                        named(SideId::P1, volatile("attract")),
                    ]),
                ),
            ])
        });
        assert_eq!(rolled, 2);
        assert_eq!(
            ran,
            vec![
                (foe, volatile("fling")),
                (foe, volatile("attract")),
                (holder, volatile("fling")),
                (holder, volatile("attract")),
            ]
        );
    }

    #[test]
    fn pokemon_tied_on_speed_each_run_all_their_own_handlers_in_turn() {
        // Both Snorlax tie on Speed and hold a Cheri Berry, and p1's is infatuated too:
        // with p2 first, its berry goes before p1's Attract, though Attract's sub-order is
        // lower, as Showdown runs the event on one Pokémon at a time.
        let (mut state, holder, foe) = snorlax_at("cheriberry", [100, 100]);
        let cheri = ItemId::new("cheriberry").unwrap();
        state.pokemon_for_test(foe).set_item(Some(cheri));
        let setup = |battle: &mut Battle<'_>| {
            let attract = Volatile::Attract(Attract { source: foe });
            battle.start_volatile(holder, attract, None);
        };
        let (ran, rolled) = run(&state, setup, |name, _| {
            BTreeMap::from([(
                name,
                RollValue::Order(vec![
                    Position::new(SideId::P2, Slot::A),
                    Position::new(SideId::P1, Slot::A),
                ]),
            )])
        });
        assert_eq!(rolled, 1);
        assert_eq!(
            ran,
            vec![
                (foe, item("cheriberry")),
                (holder, volatile("attract")),
                (holder, item("cheriberry")),
            ]
        );
    }
}

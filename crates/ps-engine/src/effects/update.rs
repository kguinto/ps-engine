//! Showdown's `Update`: the check for effects waiting to act, such as a berry its holder
//! can now eat, made on everyone on the field after each action and at set points in a
//! turn. Unlike most moments it isn't run by the event runner, since Showdown runs it
//! with `eachEvent`, as `run_on_field` explains.

use super::{Hook, Hooks, of, still_has, sub_order};
use crate::battle::Battle;
use crate::conditions::ConditionKind;
use crate::speed::{Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, Handler, Position, Question, RollId, StepError};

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
///
/// Showdown sorts every active Pokémon that hasn't fainted, whether or not it has
/// anything to run, so once anything is waiting they're all sorted here too: the roll
/// then lists every order of each tied group, with Showdown's odds, and takes as many
/// numbers from a list as Showdown's shuffle does, though where a Pokémon with nothing
/// waiting goes changes nothing, so the roll says it matters only if two with something
/// waiting are tied together. With nothing waiting at all, no order can change
/// anything, so the tie is only traced, as other events run on everyone on the field
/// trace theirs.
fn run_on_field(
    battle: &mut Battle<'_>,
    name: RollId,
    handler: Handler,
    which: fn(&Hooks) -> Option<Hook>,
) -> Result<(), StepError> {
    let mut waiting = Vec::new();
    // Everyone on the field, by recorded speed alone, as Showdown sorts them.
    let mut field = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let speed = battle.state.pokemon(holder).recorded_speed();
        field.push(Ranked::new(Precedence::speed(speed), position));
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
    if waiting.is_empty() {
        battle.trace_field_ties(name);
        return Ok(());
    }
    let mut reacting: Vec<Position> = waiting.iter().map(|w| w.1).collect();
    reacting.dedup();
    let holders = battle.speed_sort_field(field, &reacting, name)?;
    // Each Pokémon's own hooks, in its place among the Pokémon: an action's order is
    // compared first, so only one Pokémon's own hooks can tie.
    let ranked: Vec<Ranked> = waiting
        .iter()
        .map(|w| {
            let place = holders
                .iter()
                .position(|&position| position == w.1)
                .expect("every holder is on the field");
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
        EffectName, ItemId, MoveId, Odds, PokemonId, Position, RollRecord, RollValue, Rolls,
        SideId, Slot, sample_battle,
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
        let (state, [p1, _, p2, _]) =
            sample_battle::at_speeds(item, [speeds[0], 200, speeds[1], 150]);
        (state, p1, p2)
    }

    /// The position of `side` and `slot`.
    fn at(side: SideId, slot: Slot) -> Position {
        Position::new(side, slot)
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
    /// gives back the handlers that ran and the rolls taken, each as set.
    fn run(
        state: &BattleState,
        setup: impl Fn(&mut Battle<'_>),
        chosen: impl FnOnce(RollId, RollId) -> BTreeMap<RollId, RollValue>,
    ) -> (Vec<(PokemonId, Effect)>, Vec<RollRecord>) {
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
        let rolled = battle.dice.records().to_vec();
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
        assert_eq!(rolled.len(), 1);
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
        assert_eq!(rolled.len(), 2);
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
        assert_eq!(rolled.len(), 1);
        assert_eq!(
            ran,
            vec![
                (foe, item("cheriberry")),
                (holder, volatile("attract")),
                (holder, item("cheriberry")),
            ]
        );
    }

    #[test]
    fn every_pokemon_on_the_field_is_sorted_though_only_some_have_something_waiting() {
        // All four tie on Speed, and only p1a and p2b hold a Cheri Berry: Showdown
        // shuffles all four, so the roll lists every order of the four, and the order set
        // by name puts p2b's berry first.
        let (mut state, [p1a, _, _, p2b]) = sample_battle::at_speeds("cheriberry", [100; 4]);
        let cheri = ItemId::new("cheriberry").unwrap();
        state.pokemon_for_test(p2b).set_item(Some(cheri));
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
        ];
        let chosen = RollValue::Order(order.clone());
        let (ran, rolled) = run(&state, |_| {}, |name, _| BTreeMap::from([(name, chosen)]));
        assert_eq!(
            ran,
            vec![(p2b, item("cheriberry")), (p1a, item("cheriberry"))]
        );
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(record.matters);
        assert_eq!(
            record.default,
            RollValue::Order(vec![
                at(SideId::P1, Slot::A),
                at(SideId::P1, Slot::B),
                at(SideId::P2, Slot::A),
                at(SideId::P2, Slot::B),
            ])
        );
        assert_eq!(record.options.len(), 24);
        let odds = Odds {
            numerator: 1,
            denominator: 24,
        };
        assert!(record.options.iter().all(|option| option.odds == odds));
        // One number for each place but the last, as Showdown's shuffle of four takes.
        assert_eq!(record.numbers.len(), 3);
    }

    #[test]
    fn one_pokemon_with_something_waiting_is_shuffled_with_those_it_ties_with() {
        // p1a, p1b and p2a tie on Speed and only p1a holds a Cheri Berry: no two with
        // something waiting tie, but Showdown still shuffles the three, so the roll is
        // made, with every order of the three, and a value naming them all is taken.
        let (state, [p1a, ..]) = sample_battle::at_speeds("cheriberry", [100, 100, 100, 50]);
        let order = vec![
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
        ];
        let chosen = RollValue::Order(order.clone());
        let (ran, rolled) = run(&state, |_| {}, |name, _| BTreeMap::from([(name, chosen)]));
        assert_eq!(ran, vec![(p1a, item("cheriberry"))]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
    }

    #[test]
    fn two_with_something_waiting_in_different_ties_cannot_change_anything() {
        // p1a and p1b tie, and so do p2a and p2b, and only p1a and p2a hold a Cheri Berry:
        // the two with something waiting aren't tied together, so every order of both
        // pairs is listed, but no order can change anything.
        let (mut state, [p1a, _, p2a, _]) =
            sample_battle::at_speeds("cheriberry", [100, 100, 50, 50]);
        let cheri = ItemId::new("cheriberry").unwrap();
        state.pokemon_for_test(p2a).set_item(Some(cheri));
        let order = vec![
            at(SideId::P1, Slot::B),
            at(SideId::P1, Slot::A),
            at(SideId::P2, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        let chosen = RollValue::Order(order.clone());
        let (ran, rolled) = run(&state, |_| {}, |name, _| BTreeMap::from([(name, chosen)]));
        assert_eq!(
            ran,
            vec![(p1a, item("cheriberry")), (p2a, item("cheriberry"))]
        );
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 4);
        assert_eq!(record.numbers.len(), 2);
    }

    #[test]
    fn a_tie_only_among_pokemon_with_nothing_waiting_is_rolled_too() {
        // p1a holds a Cheri Berry and is fastest; the other three tie on Speed with
        // nothing waiting: no order of theirs can change anything, but Showdown still
        // shuffles the three, so the roll is made, with every order of the three, and a
        // value naming them all is taken.
        let (state, [p1a, ..]) = sample_battle::at_speeds("cheriberry", [200, 100, 100, 100]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        let chosen = RollValue::Order(order.clone());
        let (ran, rolled) = run(&state, |_| {}, |name, _| BTreeMap::from([(name, chosen)]));
        assert_eq!(ran, vec![(p1a, item("cheriberry"))]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(
            record.default,
            RollValue::Order(vec![
                at(SideId::P1, Slot::B),
                at(SideId::P2, Slot::A),
                at(SideId::P2, Slot::B),
            ])
        );
        assert_eq!(record.options.len(), 6);
        let odds = Odds {
            numerator: 1,
            denominator: 6,
        };
        assert!(record.options.iter().all(|option| option.odds == odds));
        assert_eq!(record.numbers.len(), 2);
    }

    #[test]
    fn a_tie_with_nothing_waiting_is_not_rolled() {
        // All four tie on Speed and nothing has an Update handler: no order can change
        // anything, so the tie is only traced.
        let (state, _) = sample_battle::at_speeds("leftovers", [100; 4]);
        let (ran, rolled) = run(&state, |_| {}, |_, _| BTreeMap::new());
        assert!(ran.is_empty());
        assert!(rolled.is_empty());
    }
}

//! The `TerrainChange` event, and clearing the terrain.
//!
//! Showdown runs `TerrainChange` on everyone on the field each time the terrain starts,
//! is replaced or ends (`setTerrain` and `clearTerrain`), with `eachEvent`: it sorts the
//! Pokémon on the field by recorded speed with `speedSort`, a sort of Pokémon rather than
//! of handlers, then runs the event on each in turn. So it's sorted here as Pokémon are,
//! not by the event runner, as the weather's `Weather` event is
//! (`conditions/weather.rs`). Ties are settled by the roll `…:terrain-order`. Once
//! anyone reacts, everyone on the field that hasn't fainted is sorted, as Showdown sorts
//! them all: the roll then lists every order of each tied group, with Showdown's odds,
//! and takes as many numbers from a list as Showdown's shuffle does, though where a
//! Pokémon that doesn't react goes changes nothing, so the roll says it matters only if
//! two that react are tied together. When nobody reacts, no order can change anything,
//! so the ties are only traced.
//!
//! Only the terrain seeds (`effects/items/terrainseeds.rs`) and Mimicry
//! (`effects/abilities/mimicry.rs`) react in Champions. A seed its holder ignores, as
//! under Klutz or Magic Room, doesn't, as Showdown's `runEvent` leaves it out
//! (`ignored_items.rs`).
//!
//! Clearing the terrain, as Ice Spinner and Steel Roller do, ends it as running out does
//! (`conditions/terrain.rs` writes the `-fieldend` line), then runs the event. Nothing
//! happens if there's no terrain.

use crate::battle::Battle;
use crate::conditions::At;
use crate::effects;
use crate::speed::{Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, EffectMoment, Handler, Moment, PokemonId, Question, RollId, Stage, StepError};

/// How an effect reacts to the terrain changing, called with its holder.
pub(crate) type TerrainChange = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

impl Battle<'_> {
    /// Showdown's `eachEvent('TerrainChange')`: everyone on the field reacts to the
    /// terrain having started, changed or ended, fastest first.
    ///
    /// # Errors
    ///
    /// If a roll for their order can't be made, or an effect that reacts returns one.
    pub(crate) fn terrain_changed(&mut self) -> Result<(), StepError> {
        let name = self.field_order_name(Question::TerrainOrder);
        // Everyone on the field that hasn't fainted, by recorded speed, as Showdown
        // sorts them whether or not they react.
        let mut reacting = Vec::new();
        let mut field = Vec::new();
        for (position, id) in self.state.active() {
            if self.fainted(id) {
                continue;
            }
            if !hooks(self, id).is_empty() {
                reacting.push(position);
            }
            let speed = self.state.pokemon(id).recorded_speed();
            field.push(Ranked::new(Precedence::speed(speed), position));
        }
        if reacting.is_empty() {
            self.trace_field_ties(name);
            return Ok(());
        }
        // `reacting` is fixed here, before the sort, while each Pokémon's hooks are read
        // again on its turn below. One that gained a hook partway through wouldn't count
        // toward whether the order's roll matters. Nothing in Champions gains one before its
        // turn: only the terrain seeds and Mimicry react to the terrain. Mimicry changes
        // only its holder's types, which gives no one a hook, and Symbiosis gives a new
        // item only to the ally that has just used its seed, whose turn is over.
        for position in self.speed_sort_field(field, &reacting, name)? {
            let Some(id) = self.state.at(position) else {
                continue;
            };
            for (effect, run) in hooks(self, id) {
                if effects::still_has(self, id, effect) {
                    self.trace_handler(effect, Bearer::Pokemon(id), Handler::TerrainChange);
                    run(self, id)?;
                }
            }
        }
        Ok(())
    }

    /// The name of the roll for the order of everyone on the field as they react to a
    /// change of the terrain or the weather (`question`): after the use of the move being
    /// used, if there is one, as the harness names it then
    /// (`t1:p1a:mistyterrain:terrain-order`), and otherwise after the moment, counted
    /// (`t1:switch-in:terrain-order`). Showdown sorts the field again for each change, so
    /// a later change of the same kind in one use is counted in the stage's place, as the
    /// harness counts it: Skill Swap moving Cloud Nine ends its suppression and starts it
    /// again, `t1:p1b:skillswap:weather-order` then `t1:p1b:skillswap:change2:weather-order`.
    /// Every change is counted, tied or not, so a tie doesn't rename a later one.
    ///
    /// A Pokémon coming in names it after the switch-in even while a move is still
    /// active, as one Whirlwind drags in is: Showdown drags it in once the move's use is
    /// over, before it clears the active move (`drag.rs`), so the harness names an
    /// ability it brings in, such as Grassy Surge, `t1:switch-in:terrain-order`.
    pub(crate) fn field_order_name(&mut self, question: Question) -> RollId {
        if self.moment == Moment::SwitchIn {
            return self.count_moment(question);
        }
        let using = self.active_move.and_then(|active| {
            let position = self.state.position(active.user)?;
            Some((position, Effect::Move(active.id).name()))
        });
        let Some((user, effect)) = using else {
            return self.count_moment(question);
        };
        let first = RollId {
            turn: self.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user,
                effect,
                target: None,
                hit: None,
                stage: None,
            }),
            // The use was counted as it started.
            occurrence: self.next_use(user, effect) - 1,
            question,
        };
        let changes = self.field_changes.entry(first).or_insert(0);
        *changes = changes.saturating_add(1);
        let n = *changes;
        if n == 1 {
            return first;
        }
        RollId {
            moment: Moment::Effect(EffectMoment {
                user,
                effect,
                target: None,
                hit: None,
                stage: Some(Stage::Change(n)),
            }),
            ..first
        }
    }

    /// Ends the terrain, if there is one, as Showdown's `clearTerrain`: its end says so,
    /// then everyone reacts to the change. Says whether there was one.
    ///
    /// # Errors
    ///
    /// As [`Battle::terrain_changed`].
    pub(crate) fn clear_terrain(&mut self) -> Result<bool, StepError> {
        if !self.end_condition(At::Terrain) {
            return Ok(false);
        }
        self.terrain_changed()?;
        Ok(true)
    }
}

/// A Pokémon's effects that react to the terrain changing, with their hooks, leaving
/// out an item it ignores.
fn hooks(battle: &Battle<'_>, id: PokemonId) -> Vec<(Effect, TerrainChange)> {
    effects::of(battle, id)
        .into_iter()
        .filter_map(|(effect, hooks)| hooks.terrain_change.map(|run| (effect, run)))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::conditions::Terrain;
    use crate::state::BattleState;
    use crate::trace::{Holder, TraceEvent};
    use crate::{
        ItemId, MoveId, Odds, Position, RollRecord, RollValue, Rolls, SideId, Slot, sample_battle,
    };

    /// The sample battle, with p1a, p1b, p2a and p2b given the recorded speeds `speeds`,
    /// in that order, p1a holding `item` and each of `holders` holding it too, and the
    /// ids of the Pokémon in those places.
    fn field_at(item: &str, speeds: [i32; 4], holders: &[usize]) -> (BattleState, [PokemonId; 4]) {
        let (mut state, ids) = sample_battle::at_speeds(item, speeds);
        let item = ItemId::new(item).unwrap();
        for &holder in holders {
            state.pokemon_for_test(ids[holder]).set_item(Some(item));
        }
        (state, ids)
    }

    /// The position of `side` and `slot`.
    fn at(side: SideId, slot: Slot) -> Position {
        Position::new(side, slot)
    }

    /// A tie traced: the groups tied, and whether it was rolled.
    type Tie = (Vec<Vec<Position>>, bool);

    /// Starts Misty Terrain on `state` and runs the event, with the order of everyone on
    /// the field set to `chosen`, if given. Gives back the Pokémon whose handlers ran, in
    /// order, the rolls taken and the ties traced, each with whether it was rolled.
    fn misty_terrain_starts(
        state: &BattleState,
        chosen: Option<RollValue>,
    ) -> (Vec<PokemonId>, Vec<RollRecord>, Vec<Tie>) {
        let name =
            Battle::new(state, Rolls::likeliest(), false).field_order_name(Question::TerrainOrder);
        let chosen: BTreeMap<_, _> = chosen.map(|value| (name, value)).into_iter().collect();
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(state, rolls, true);
        battle.start_terrain(Terrain::MistyTerrain, 5);
        battle.terrain_changed().unwrap();
        assert!(battle.dice.records().iter().all(|record| record.chosen));
        let rolled = battle.dice.records().to_vec();
        let mut ran = Vec::new();
        let mut ties = Vec::new();
        for event in std::mem::take(&mut battle.recorder).finish() {
            match event {
                TraceEvent::Handler {
                    holder: Holder::Pokemon(pokemon),
                    handler: Handler::TerrainChange,
                    ..
                } => ran.push(pokemon.id),
                TraceEvent::Tie {
                    name: tied_at,
                    tied,
                    rolled,
                    ..
                } if tied_at == name => ties.push((tied, rolled)),
                _ => {}
            }
        }
        (ran, rolled, ties)
    }

    #[test]
    fn everyone_on_the_field_is_sorted_though_only_some_react() {
        // All four tie on Speed, and only p1a and p2b hold a Misty Seed: Showdown
        // shuffles all four, so the roll lists every order of the four, and the order set
        // by name puts p2b first.
        let (state, [p1a, _, _, p2b]) = field_at("mistyseed", [100; 4], &[3]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
        ];
        let (ran, rolled, _) = misty_terrain_starts(&state, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p2b, p1a]);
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
    fn one_that_reacts_is_shuffled_with_those_it_ties_with() {
        // p1a, p1b and p2a tie on Speed and only p1a holds a Misty Seed: no two that
        // react tie, but Showdown still shuffles the three, so the roll is made, with
        // every order of the three, and a value naming them all is taken.
        let (state, [p1a, ..]) = field_at("mistyseed", [100, 100, 100, 50], &[]);
        let order = vec![
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
        ];
        let (ran, rolled, _) = misty_terrain_starts(&state, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
    }

    #[test]
    fn a_tie_with_nobody_reacting_is_traced_but_not_rolled() {
        // All four tie on Speed and nobody holds a seed: no order can change anything, so
        // the tie is only traced.
        let (state, _) = field_at("leftovers", [100; 4], &[]);
        let (ran, rolled, ties) = misty_terrain_starts(&state, None);
        assert!(ran.is_empty());
        assert!(rolled.is_empty());
        let everyone = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        assert_eq!(ties, vec![(vec![everyone], false)]);
    }

    #[test]
    fn a_pokemon_dragged_in_names_the_order_after_the_switch_in() {
        // Whirlwind is still active as the Pokémon it drags in comes in.
        let (state, ids) = field_at("leftovers", [100; 4], &[]);
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.moment = Moment::After(at(SideId::P2, Slot::B));
        battle.start_active_move(ids[3], MoveId::new("whirlwind").unwrap());
        battle.count_use(
            at(SideId::P2, Slot::B),
            Effect::Move(MoveId::new("whirlwind").unwrap()).name(),
        );
        let during = battle.field_order_name(Question::TerrainOrder);
        assert_eq!(during.to_string(), "t1:p2b:whirlwind:terrain-order");
        battle.moment = Moment::SwitchIn;
        let dragged_in = battle.field_order_name(Question::TerrainOrder);
        assert_eq!(dragged_in.to_string(), "t1:switch-in:terrain-order");
    }

    #[test]
    fn a_later_change_in_one_use_is_counted_and_a_new_use_starts_again() {
        // As Skill Swap moving Cloud Nine changes the weather twice in one use.
        let (state, ids) = field_at("leftovers", [100; 4], &[]);
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let user = at(SideId::P1, Slot::B);
        let skill_swap = MoveId::new("skillswap").unwrap();
        battle.moment = Moment::After(user);
        battle.start_active_move(ids[1], skill_swap);
        battle.count_use(user, Effect::Move(skill_swap).name());
        let names =
            |battle: &mut Battle<'_>, question| battle.field_order_name(question).to_string();
        assert_eq!(
            names(&mut battle, Question::WeatherOrder),
            "t1:p1b:skillswap:weather-order"
        );
        // The terrain is counted apart from the weather.
        assert_eq!(
            names(&mut battle, Question::TerrainOrder),
            "t1:p1b:skillswap:terrain-order"
        );
        assert_eq!(
            names(&mut battle, Question::WeatherOrder),
            "t1:p1b:skillswap:change2:weather-order"
        );
        assert_eq!(
            names(&mut battle, Question::WeatherOrder),
            "t1:p1b:skillswap:change3:weather-order"
        );
        // A second use in the turn, as through Instruct, counts from 1 again.
        battle.count_use(user, Effect::Move(skill_swap).name());
        assert_eq!(
            names(&mut battle, Question::WeatherOrder),
            "t1:p1b:skillswap#2:weather-order"
        );
    }
}

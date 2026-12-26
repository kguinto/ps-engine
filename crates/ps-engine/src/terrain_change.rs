//! The `TerrainChange` event, and clearing the terrain.
//!
//! Showdown runs `TerrainChange` on everyone on the field each time the terrain starts,
//! is replaced or ends (`setTerrain` and `clearTerrain`), with `eachEvent`: it sorts the
//! Pokémon on the field by recorded speed with `speedSort`, a sort of Pokémon rather than
//! of handlers, then runs the event on each in turn. So it's sorted here as Pokémon are,
//! not by the event runner, as the weather's `Weather` event is
//! (`conditions/weather.rs`). Ties are settled by the roll `…:terrain-order`, which the
//! engine traces for everyone on the field even when nobody reacts, as Showdown sorts
//! them all.
//!
//! Only the terrain seeds react in Champions (`effects/items/terrainseeds.rs`). An item
//! its holder ignores, as under Klutz or Magic Room, doesn't, as Showdown's `runEvent`
//! leaves it out (`ignored_items.rs`).
//!
//! Clearing the terrain, as Ice Spinner and Steel Roller do, ends it as running out does
//! (`conditions/terrain.rs` writes the `-fieldend` line), then runs the event. Nothing
//! happens if there's no terrain.

use crate::battle::Battle;
use crate::conditions::At;
use crate::effects;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, EffectMoment, Handler, Moment, PokemonId, Question, RollId, StepError};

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
        let reacting: Vec<Ranked> = self
            .state
            .active()
            .into_iter()
            .filter(|(_, id)| !self.fainted(*id) && !hooks(self, *id).is_empty())
            .map(|(position, id)| {
                let speed = self.state.pokemon(id).recorded_speed();
                Ranked::new(Precedence::speed(speed), position)
            })
            .collect();
        // Showdown sorts everyone on the field, so it meets ties between those that
        // don't react too.
        if !speed::has_tie(&reacting) {
            self.trace_field_ties(name);
        }
        for position in self.speed_sort(reacting, name)? {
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
    /// (`t1:switch-in:terrain-order`). A second change in the same use, which Showdown
    /// leaves unnamed, would share the first's name.
    pub(crate) fn field_order_name(&mut self, question: Question) -> RollId {
        let using = self.active_move.and_then(|active| {
            let position = self.state.position(active.user)?;
            Some((position, Effect::Move(active.id).name()))
        });
        let Some((user, effect)) = using else {
            return self.count_moment(question);
        };
        RollId {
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

//! The ways effects change a battle: HP, PP, stat stages, abilities, weather and
//! terrain. HP is taken in `hp_loss.rs`, statuses are given and cured in
//! `set_status.rs`, items used up in `held_items.rs`, and taken or given in
//! `item_transfer.rs`.
//!
//! Effects never change the state themselves; they call these, which change it and write
//! the log lines, as Showdown's `heal`, `setAbility`, `setWeather` and `setTerrain` do.
//! Stats are changed in `stat_changes.rs`, where effects such as Clear Body are asked
//! first, and statuses in `set_status.rs`. Showdown also asks other effects whether each
//! of these changes may happen, and tells them afterwards; a battle stops before one that
//! isn't ported can come in (`effects.rs`).
//!
//! Some are only the change itself, with no line of their own, such as [`Battle::set_hp`]:
//! their callers write the line. Weather and terrain, like every condition, start
//! through `conditions/lifecycle.rs`; states that Showdown numbers are numbered as
//! `numbering.rs` says. Each change to the state is made, and recorded in the step's
//! trace, by the writes in `state/writes/`.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::Handler;
use crate::battle::Battle;
use crate::conditions::{ConditionKind, Terrain, Weather};
use crate::effects;
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, ItemId, LineKind, MoveId, PokemonId, Question, StepError};

/// How long weather and terrain last, unless their setter holds the item that makes
/// them last longer.
const TURNS: u8 = 5;
const LONGER_TURNS: u8 = 8;

/// What heals a Pokémon, as a heal's line names it.
#[derive(Clone, Copy)]
pub(crate) enum HealedBy {
    /// A move, ability or item: `[from] item: Sitrus Berry`.
    Effect(Effect),
    /// A move's condition, which Showdown names as the move alone: `[from] Ingrain`.
    MoveCondition(MoveId),
}

impl From<Effect> for HealedBy {
    fn from(effect: Effect) -> Self {
        Self::Effect(effect)
    }
}

impl Battle<'_> {
    /// The foes of a Pokémon that are on the field and haven't fainted, from the left.
    pub(crate) fn foes(&self, pokemon: PokemonId) -> Vec<PokemonId> {
        self.state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side != pokemon.side && self.state.pokemon(*id).hp() > 0)
            .collect()
    }

    /// Gives a Pokémon HP, as Showdown's `heal`, and writes the `-heal` line, returning
    /// the HP it gave. `cause` is what heals and who it's from: the line names it, and
    /// who it's from if that's someone else. Nothing is healed at full HP or with none
    /// left. Showdown heals at least 1 for a share that isn't 0; the amount is a whole
    /// number here, so a share rounded down to 0 can't be told from none, and
    /// `hp_share` gives it that 1.
    ///
    /// Effects are asked first, before the HP is checked (`try_heal.rs`): Ripen doubles
    /// what a berry heals, and says so as Leftovers heals.
    ///
    /// # Errors
    ///
    /// If one of those effects returns one.
    pub(crate) fn heal(
        &mut self,
        target: PokemonId,
        amount: u32,
        cause: (impl Into<HealedBy>, PokemonId),
    ) -> Result<u32, StepError> {
        let (by, source) = (cause.0.into(), cause.1);
        let amount = self.try_heal(target, Some(source), by, amount)?;
        let pokemon = self.state.pokemon(target);
        let (hp, max) = (u32::from(pokemon.hp()), u32::from(pokemon.stats().hp));
        if amount == 0 || hp == 0 || hp >= max || self.state.position(target).is_none() {
            return Ok(0);
        }
        let healed = (hp + amount).min(max);
        self.set_hp(
            target,
            u16::try_from(healed).expect("it's at most the maximum"),
        );
        let from = match by {
            HealedBy::Effect(effect) => Arg::Effect(effect),
            HealedBy::MoveCondition(id) => Arg::MoveCondition(id),
        };
        let mut args = vec![self.pokemon_arg(target), Arg::Hp(self.hp_info(target))];
        args.extend(self.cause_tags(from, source, target, false));
        self.add_with_hp(target, LineKind::Heal, args);
        Ok(healed - hp)
    }

    /// Sets a Pokémon's HP, with no line.
    pub(crate) fn set_hp(&mut self, pokemon: PokemonId, to: u16) {
        let from = self.write_hp(pokemon, to);
        if from != to {
            self.note_hp_change(pokemon, from, to);
        }
    }

    /// Sets the PP of one of a Pokémon's moves, with no line.
    pub(crate) fn set_pp(&mut self, pokemon: PokemonId, id: MoveId, to: u8) {
        self.write_pp(pokemon, id, to);
    }

    /// Sets the weather, as Showdown's `setWeather` for weather from an ability or a
    /// move, and says whether it did: not if the same weather is already there.
    pub(crate) fn set_weather(
        &mut self,
        weather: Weather,
        source: PokemonId,
        effect: Effect,
    ) -> bool {
        if self.state.field.weather_is(weather) {
            return false;
        }
        let rock = match weather {
            Weather::RainDance => "damprock",
            Weather::SunnyDay => "heatrock",
            Weather::Sandstorm => "smoothrock",
            Weather::Snowscape => "icyrock",
        };
        let turns = self.lasting(source, rock);
        self.start_weather(weather, turns);
        let args = self.started_by(Arg::Effect(weather.effect()), source, effect);
        self.add(LineKind::Weather, args);
        // Showdown runs `WeatherChange` on everyone on the field. Nothing ported reacts.
        let name = self.count_moment(Question::WeatherOrder);
        self.trace_field_ties(name);
        true
    }

    /// Gives a Pokémon another Pokémon's ability through an ability of its own, as Trace
    /// does, with Showdown's `setAbility`. Its new ability then starts: only what it does
    /// when its holder comes in runs (Showdown's `Start`), not what it does when anyone
    /// does. One that acts at `Update` acts at the next one. Nothing happens if it has
    /// fainted, or either ability can't be suppressed. The old ability ends first
    /// (`ability_end.rs`).
    ///
    /// # Errors
    ///
    /// If the new ability isn't ported.
    pub(crate) fn set_ability(
        &mut self,
        pokemon: PokemonId,
        ability: AbilityId,
        source: PokemonId,
        effect: Effect,
    ) -> Result<(), StepError> {
        let old = self.state.pokemon(pokemon).ability();
        let cant_suppress = |id: AbilityId| {
            self.patch.abilities[id.as_str()]
                .flags
                .contains(&AbilityFlag::Cantsuppress)
        };
        if self.state.pokemon(pokemon).hp() == 0 || cant_suppress(ability) || cant_suppress(old) {
            return Ok(());
        }
        let Some(hooks) = effects::ability(ability) else {
            let name = &self.patch.abilities[ability.as_str()].name;
            return Err(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
        };
        self.end_ability(pokemon);
        let args = vec![
            self.pokemon_arg(pokemon),
            Arg::Effect(Effect::Ability(ability)),
            Arg::Effect(Effect::Ability(old)),
            Arg::from_effect(effect),
            Arg::of(self.pokemon_arg(source)),
        ];
        self.add(LineKind::Ability, args);
        self.write_ability(pokemon, ability);
        self.number_ability(pokemon);
        match hooks.switch_in {
            Some(start) => {
                let effect = Effect::Ability(ability);
                self.trace_handler(effect, Bearer::Pokemon(pokemon), Handler::Start);
                (start.run)(self, pokemon)
            }
            None => Ok(()),
        }
    }

    /// Sets the terrain, as Showdown's `setTerrain`, from an ability or a move.
    pub(crate) fn set_terrain(&mut self, terrain: Terrain, source: PokemonId, effect: Effect) {
        if self.state.field.terrain_is(terrain) {
            return;
        }
        let turns = self.lasting(source, "terrainextender");
        self.start_terrain(terrain, turns);
        let args = self.started_by(Arg::Effect(terrain.effect()), source, effect);
        self.add(LineKind::FieldStart, args);
        // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
        let name = self.count_moment(Question::TerrainOrder);
        self.trace_field_ties(name);
    }

    fn lasting(&self, source: PokemonId, item: &str) -> u8 {
        let holds = self.state.pokemon(source).item() == ItemId::new(item);
        if holds { LONGER_TURNS } else { TURNS }
    }

    /// A field effect's line, saying which ability started it and whose it was.
    fn started_by(&self, what: Arg, source: PokemonId, effect: Effect) -> Vec<Arg> {
        let mut args = vec![what];
        if matches!(effect, Effect::Ability(_)) {
            args.push(Arg::from_effect(effect));
            args.push(Arg::of(self.pokemon_arg(source)));
        }
        args
    }
}
